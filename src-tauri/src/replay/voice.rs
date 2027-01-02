// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Tuşsuz sesli komutlar: "Bana haset getir, sana kaset getirdim" (klip), "hesapla …", "çizim tahtası",
//! Altın Salonu'nun "özür dilerim" sayacı ve kullanıcının kendi cümleleri.
//!
//! Hepsini Whisper dinler, tamamen bilgisayarda (internete ses gitmez). Whisper ağırdır, sürekli çalıştırılmaz:
//! 1. `Ayirici` mikrofonu ses seviyesinden izler, konuşmanın başını ve sonunu bulur (işlemciye yükü yok gibi).
//! 2. `bakilir`: komut olamayacak kadar uzun ya da kısa konuşmalar atılır. Hiç susmadan süren konuşma (arkada
//!    video, telsizde sohbet) parça parça bakılır ama arada bir ve yalnız komutun kendisi duyulursa.
//! 3. Kalan parçayı Whisper yazıya döker (`dictation::komut_duy`), `coz` yazıda komut arar: Türkçe ekler
//!    ("müziği açar mısın") ve küçük yazım farkları sayılır.
//!
//! Konuşulanlar günlüğe yazılmaz; son duyulan yalnız ayar ekranında görünsün diye bellekte durur.

#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

use super::{save_clip, settings, tani, usak, Replay};
use crate::dictation::{calc, engine::Heard, Dictation};
use crate::paths::DataDir;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// Söylenince klip kaydedilen cümle.
pub const PHRASE: &str = "bana haset getir sana kaset getirdim";
const CIZIM: &str = "çizim tahtası";

/// Ayar ekranında gösterilen durum ("Dinliyor…", "İndiriliyor %40", hata).
static STATE: Mutex<Option<String>> = Mutex::new(None);

fn set(s: Option<String>) {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = s;
}

pub fn state() -> Option<String> {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Altın Salonu özür cezası: açıkken mikrofonda "özür dilerim" sayılır (uygulama sayacı okuyup sunucuya bildirir).
static OZUR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static OZUR_SAYI: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Özür dinlemeyi açar/kapatır; açılınca sayaç sıfırlanır.
pub fn ozur_ac(acik: bool) {
    use std::sync::atomic::Ordering;
    if acik && !OZUR.load(Ordering::Relaxed) {
        OZUR_SAYI.store(0, Ordering::Relaxed);
    }
    OZUR.store(acik, Ordering::Relaxed);
}

/// Açıldığından beri duyulan "özür dilerim" sayısı ve dinleyicinin durumu.
pub fn ozur_durum() -> (u32, Option<String>) {
    (
        OZUR_SAYI.load(std::sync::atomic::Ordering::Relaxed),
        state(),
    )
}

/// Dinleyicinin şu anki hâli (ayar ekranındaki ses çubuğu).
struct Canli {
    an: Instant,
    mikrofon: String,
    seviye: f32,
    konusuyor: bool,
}

static CANLI: Mutex<Option<Canli>> = Mutex::new(None);

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanliDurum {
    pub durum: Option<String>,
    /// Dinlenen mikrofonun Windows'taki adı; dinlenmiyorsa `None`.
    pub mikrofon: Option<String>,
    /// 0..1
    pub seviye: f32,
    /// Gelen ses konuşma sayılıyor.
    pub konusuyor: bool,
}

pub fn canli() -> CanliDurum {
    let g = CANLI.lock().unwrap_or_else(|e| e.into_inner());
    let c = g
        .as_ref()
        .filter(|c| c.an.elapsed() < Duration::from_secs(2));
    CanliDurum {
        durum: state(),
        mikrofon: c.map(|c| c.mikrofon.clone()),
        seviye: c.map_or(0.0, |c| c.seviye),
        konusuyor: c.is_some_and(|c| c.konusuyor),
    }
}

/// Ses seviyesi çubukta: −60 dB boş, −10 dB dolu (kulağın duyduğu gibi logaritmik).
fn cubuk(rms: f64) -> f32 {
    ((20.0 * (rms.max(1.0) / 32_768.0).log10() + 60.0) / 50.0).clamp(0.0, 1.0) as f32
}

/// Mikrofon yeniden açılmalı mı: kullanıcı başka mikrofona geçti; akış durdu (bilgisayar uyudu, sürücü takıldı);
/// uzun süredir tam sessizlik geliyor. Süreler: son paketten, son sesten ve son açılıştan beri.
pub fn yeniden_ac(
    degisti: bool,
    paket: Duration,
    ses: Duration,
    acilis: Duration,
) -> Option<&'static str> {
    if degisti {
        Some("varsayılan mikrofon değişti")
    } else if paket.min(acilis) > Duration::from_secs(3) {
        Some("mikrofondan veri gelmiyor")
    } else if ses.min(acilis) > Duration::from_secs(30) {
        Some("mikrofon tam sessiz")
    } else {
        None
    }
}

/// 16 kHz'de 30 ms.
const KARE: usize = 480;
const SN: usize = 16_000;
/// Konuşmanın bittiği bu kadar sessizlikten anlaşılır (18 kare: 0,54 sn).
const BITIS: usize = 18;
/// Sessizlikteki tek bir ses (klavye, tık) saymayı baştan başlatmaz, bu kadar geri alır; hece ise birkaç karedir.
const GERI: usize = 3;
/// Uzun konuşma bölününce sonraki parça bu kadar geriden başlar (2 sn): araya denk gelen komut bölünmesin.
const BINDIRME: usize = 67 * KARE;
/// Konuşmanın tepesinin bu kadarından (−14 dB) alçak ses, konuşma değil odadır: dalgalanan oda sesi, müzik ve
/// klavye yüzünden cümlenin sonu kaçmasın.
const TEPE_PAYI: f64 = 0.2;
/// Konuşma sayılması için gereken sesli kare (0,24 sn): tık, nefes, klavye elensin.
const EN_AZ_SESLI: usize = 8;
/// Konuşmanın başına eklenen önceki ses (0,3 sn): ilk hece kesilmesin.
const ON_PAY: usize = 10;

/// Bitmiş bir konuşma parçası.
pub struct Parca {
    pub ses: Vec<i16>,
    /// Konuşmanın süresi (saniye; başındaki pay ve sonundaki sessizlik hariç).
    pub sn: f64,
    /// Susmadan süren uzun bir konuşmanın parçası.
    pub uzun: bool,
    /// Konuşma bununla bitti.
    pub son: bool,
}

/// Mikrofon akışını konuşma parçalarına böler. Eşik ortama uyar: son 10 saniyenin sessiz yerlerinin 2,2 katı.
pub struct Ayirici {
    /// Bundan uzun konuşma bölünerek verilir.
    en_cok: usize,
    /// Parçalar birbirinin üstüne binmez (özür sayacı: aynı söz iki kez sayılmasın).
    ayrik: bool,
    artik: Vec<i16>,
    seviye: VecDeque<f64>,
    on: VecDeque<i16>,
    ses: Vec<i16>,
    /// `ses`in karelerinin seviyesi.
    duzey: Vec<f64>,
    /// Bu konuşmanın en yüksek yeri (peş peşe üç karenin en alçağı: tek tık sayılmaz).
    tepe: f64,
    konusuyor: bool,
    uzun: bool,
    sesli: usize,
    sessiz: usize,
}

impl Ayirici {
    pub fn new(en_cok_sn: f64, ayrik: bool) -> Ayirici {
        Ayirici {
            en_cok: (en_cok_sn * SN as f64) as usize,
            ayrik,
            artik: Vec::new(),
            seviye: VecDeque::new(),
            on: VecDeque::new(),
            ses: Vec::new(),
            duzey: Vec::new(),
            tepe: 0.0,
            konusuyor: false,
            uzun: false,
            sesli: 0,
            sessiz: 0,
        }
    }

    /// Süren sesin konuşma olduğu belli (tık değil).
    pub fn konusuyor(&self) -> bool {
        self.konusuyor && self.sesli >= EN_AZ_SESLI
    }

    /// Süren konuşmanın şu ana kadarki sesi.
    pub fn suren(&self) -> &[i16] {
        &self.ses
    }

    /// Süren konuşmayı unutur (sesle yazma başladı).
    pub fn birak(&mut self) {
        self.artik.clear();
        self.on.clear();
        self.sifirla();
    }

    fn sifirla(&mut self) {
        self.ses.clear();
        self.duzey.clear();
        self.tepe = 0.0;
        self.konusuyor = false;
        self.uzun = false;
        self.sesli = 0;
        self.sessiz = 0;
    }

    fn esik(&self) -> f64 {
        let mut v: Vec<f64> = self.seviye.iter().copied().collect();
        v.sort_by(|a, b| a.total_cmp(b));
        // Sürekli uğultu (fan) taban sayılır, konuşma onun üstünde aranır. En az 60: sessiz odada mikrofonun
        // cızırtısı konuşma sayılmasın ama sesle yazmanın duyduğu kısık mikrofon da kaçmasın.
        v.get(v.len() / 6)
            .map_or(f64::MAX, |taban| (taban * 2.2).max(60.0))
    }

    /// Süren konuşmada bundan alçağı sessizliktir. Alçak heceler de konuşmadır: başlama eşiğinden düşük.
    fn sessizlik(&self) -> f64 {
        (self.esik() * 0.6).max(self.tepe * TEPE_PAYI)
    }

    /// Konuşmadan önce birikmiş oda sesi atılır (0,3 sn pay kalır): komut "fazla uzun" sayılmasın.
    fn basini_kirp(&mut self) {
        let t = self.sessizlik();
        // Tek tık baş sayılmaz: üç karenin ikisi sesli olmalı.
        let bas = self
            .duzey
            .windows(3)
            .position(|w| w[0] > t && w[1..].iter().any(|v| *v > t))
            .unwrap_or(0)
            .saturating_sub(ON_PAY);
        self.ses.drain(..bas * KARE);
        self.duzey.drain(..bas);
    }

    pub fn ver(&mut self, s: &[i16]) -> Vec<Parca> {
        self.artik.extend_from_slice(s);
        let mut cikan = Vec::new();
        let tam = self.artik.len() / KARE * KARE;
        let kareler: Vec<i16> = self.artik.drain(..tam).collect();
        for k in kareler.chunks(KARE) {
            cikan.extend(self.kare(k));
        }
        cikan
    }

    fn kare(&mut self, k: &[i16]) -> Option<Parca> {
        let r = crate::dictation::sound::rms(k);
        self.seviye.push_back(r);
        if self.seviye.len() > 330 {
            self.seviye.pop_front();
        }
        let esik = self.esik();
        if !self.konusuyor {
            self.on.extend(k);
            let fazla = self.on.len().saturating_sub((ON_PAY + 1) * KARE);
            self.on.drain(..fazla);
            if r > esik {
                self.ses = self.on.drain(..).collect();
                self.duzey = self
                    .ses
                    .chunks(KARE)
                    .map(crate::dictation::sound::rms)
                    .collect();
                self.konusuyor = true;
                self.sesli = 1;
                self.sessiz = 0;
            }
            return None;
        }
        self.ses.extend_from_slice(k);
        self.duzey.push(r);
        let son3 = self.duzey[self.duzey.len().saturating_sub(3)..].iter();
        self.tepe = self.tepe.max(son3.copied().fold(f64::MAX, f64::min));
        if r > self.sessizlik() {
            self.sesli += 1;
            self.sessiz = self.sessiz.saturating_sub(GERI);
        } else {
            self.sessiz += 1;
        }
        if self.sessiz >= BITIS {
            if !self.uzun {
                self.basini_kirp();
            }
            let t = self.sessizlik();
            let yeter = self.uzun || self.duzey.iter().filter(|v| **v > t).count() >= EN_AZ_SESLI;
            let p = (yeter && self.sesli >= EN_AZ_SESLI).then(|| self.parca(self.sessiz, true));
            self.sifirla();
            return p;
        }
        if self.ses.len() >= self.en_cok && !self.uzun {
            self.basini_kirp();
        }
        if self.ses.len() >= self.en_cok {
            self.uzun = true;
            // Ara vermeden sayılan sözler: son saniyenin en sessiz yerinden bölünür, kelime ortadan kesilmesin.
            let n = self.ses.len() / KARE;
            let yer = (n.saturating_sub(33)..n)
                .min_by(|a, b| {
                    let v = |i: &usize| {
                        crate::dictation::sound::rms(&self.ses[i * KARE..(i + 1) * KARE])
                    };
                    v(a).total_cmp(&v(b))
                })
                .unwrap_or(n);
            let geri = if self.ayrik { 0 } else { BINDIRME };
            let kalan = self.ses[(yer * KARE).saturating_sub(geri)..].to_vec();
            self.ses.truncate(yer * KARE);
            let p = self.parca(0, false);
            self.ses = kalan;
            self.duzey = self
                .ses
                .chunks(KARE)
                .map(crate::dictation::sound::rms)
                .collect();
            // Yalnız bindirme payı kaldıysa (konuşma tam burada bitti) aynı ses bir daha verilmez.
            self.sesli = (self.ses.len() - geri.min(self.ses.len())) / KARE;
            self.sessiz = 0;
            return Some(p);
        }
        None
    }

    fn parca(&mut self, sessiz: usize, son: bool) -> Parca {
        let ses = std::mem::take(&mut self.ses);
        let sn = (ses.len() / KARE).saturating_sub(ON_PAY + sessiz) as f64 * 0.03;
        Parca {
            ses,
            sn,
            uzun: self.uzun,
            son,
        }
    }
}

/// Dinleme kipi: klip, hesap makinesi, çizim tahtası, özür sayacı ve kullanıcının kendi komutları.
#[derive(Clone, PartialEq, Default)]
pub struct Mode {
    pub clip: bool,
    pub calc: bool,
    pub draw: bool,
    pub ozur: bool,
    /// Uşağın adı ("Edgar, bilgisayarı kapat"); kapalıysa `None`.
    pub usak: Option<String>,
    /// Uşağın öğretilmiş adı: duyulmadan Whisper çalışmaz.
    pub ad_izi: Option<Arc<tani::Tanima>>,
    /// Öğretilmişse klip cümlesi de önce burada aranır.
    pub klip_izi: Option<Arc<tani::Tanima>>,
    pub custom: Vec<Custom>,
}

impl Mode {
    fn any(&self) -> bool {
        self.clip
            || self.calc
            || self.draw
            || self.ozur
            || self.usak.is_some()
            || !self.custom.is_empty()
    }
}

/// Kullanıcının kendi sesli komutu: cümleyi duyunca bağlantıyı ya da programı açar
/// (ayar `dictation.voiceCommands`; açık/kapalı `dictation.voiceCustom`).
#[derive(Clone, PartialEq, serde::Deserialize)]
pub struct Custom {
    pub phrase: String,
    /// Cümlenin kullanıcının yazdığı hâli (Whisper'a ipucu, ekranda gösterilen).
    #[serde(skip)]
    pub soz: String,
    /// "url" ya da "app".
    pub kind: String,
    pub target: String,
    #[serde(default = "yes")]
    pub on: bool,
}

fn yes() -> bool {
    true
}

/// Komut cümlesini tanımanın biçimine getirir: Türkçe küçük harf, yalnız harf/rakam, tek boşluk.
pub fn normalize(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'İ' => 'i',
            'I' => 'ı',
            c if c.is_alphanumeric() => c.to_lowercase().next().unwrap_or(c),
            _ => ' ',
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Kayıtlı komutlardan dinlenecek olanlar: açık, cümlesi ve hedefi dolu.
fn custom_commands(db: &crate::db::Db) -> Vec<Custom> {
    db.setting_json::<Vec<Custom>>("dictation.voiceCommands")
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c.on && !c.target.trim().is_empty())
        .map(|c| Custom {
            phrase: normalize(&c.phrase),
            soz: c.phrase.trim().to_string(),
            ..c
        })
        .filter(|c| c.phrase.split(' ').any(|w| w.chars().count() > 1))
        .take(30)
        .collect()
}

/// Karşılaştırma biçimi: `normalize` ve Türkçe harflerin sadesi ("müzik aç" ile "muzik ac" aynı sayılır).
pub(super) fn sade(s: &str) -> String {
    normalize(s)
        .chars()
        .map(|c| match c {
            'ç' => 'c',
            'ğ' => 'g',
            'ı' => 'i',
            'ö' => 'o',
            'ş' => 's',
            'ü' => 'u',
            'â' => 'a',
            'î' => 'i',
            'û' => 'u',
            c => c,
        })
        .collect()
}

/// Kısa sözcüklerin (çoğu fiil: "aç", "gir") alabileceği ekler; "aç" ile "açık", "acaba" karışmasın.
const KISA_EK: [&str; 21] = [
    "ar", "er", "ir", "ar misin", "sana", "sene", "sin", "in", "un", "iver", "ver", "abilir",
    "ebilir", "alim", "elim", "i", "u", "yi", "yu", "a", "e",
];

/// Duyulan sözcük, komutun sözcüğü mü (ek almış ya da bir harfi değişmiş olabilir)?
pub(super) fn sozcuk(duyulan: &str, istenen: &str) -> bool {
    if duyulan == istenen {
        return true;
    }
    if istenen.chars().count() < 4 {
        return duyulan
            .strip_prefix(istenen)
            .is_some_and(|ek| KISA_EK.contains(&ek));
    }
    let fark = duyulan.chars().count() as i32 - istenen.chars().count() as i32;
    // "müzik" → "müziği": son harf yumuşar.
    let kok: String = istenen.chars().take(istenen.chars().count() - 1).collect();
    (duyulan.starts_with(istenen) && fark <= 6)
        || (duyulan.starts_with(&kok) && (0..=4).contains(&fark))
        || benzerlik(duyulan, istenen) >= 0.75
}

/// Duyulan yazıda komut cümlesi ne kadar geçiyor (0..1). Sözcükler sırayla (araya bir sözcük girebilir) geçiyorsa
/// 1; değilse cümleyle aynı boydaki en benzer parçanın harf benzerliği (0,95'i geçmez).
pub fn uyum(duyulan: &str, cumle: &str) -> f64 {
    let (d, c) = (sade(duyulan), sade(cumle));
    let dw: Vec<&str> = d.split(' ').filter(|w| !w.is_empty()).collect();
    // "YouTube'u aç" → "youtube u aç": tek harflik ekler aranmaz.
    let cw: Vec<&str> = c.split(' ').filter(|w| w.len() > 1).collect();
    if dw.is_empty() || cw.is_empty() {
        return 0.0;
    }
    if format!(" {d} ").contains(&format!(" {c} ")) {
        return 1.0;
    }
    let sirayla = (0..dw.len()).any(|bas| {
        let mut i = bas;
        cw.iter().all(|w| {
            let yer = (i..(i + 2).min(dw.len())).find(|&j| sozcuk(dw[j], w));
            yer.map(|j| i = j + 1).is_some()
        })
    });
    if sirayla {
        return 0.98;
    }
    // Kısa cümlede fiil de duyulmuş olmalı: "YouTube'da izledim", "YouTube'u aç"a harf harf çok benziyor.
    if cw.len() <= 3 && !dw.iter().any(|w| sozcuk(w, cw[cw.len() - 1])) {
        return 0.0;
    }
    // Birleşik ya da ayrı yazılabilir ("you tube"): boşluklar sayılmaz.
    let hedef = cw.concat();
    let dw: Vec<&str> = dw.into_iter().filter(|w| w.len() > 1).collect();
    let n = cw.len();
    (n.saturating_sub(1).max(1)..=n + 1)
        .filter(|&k| k <= dw.len())
        .flat_map(|k| dw.windows(k).map(|w| w.concat()).collect::<Vec<_>>())
        .map(|w| benzerlik(&w, &hedef))
        .fold(0.0, f64::max)
        .min(0.95)
}

/// Uzun konuşmada komut sözcüğü sözcüğüne geçmeli: sohbette benzeyen bir söz site açmasın.
const UYUM_UZUN: f64 = 0.98;
/// Komut sayılması için gereken uyum. Klip cümlesi uzun ve benzersiz: "hasret", "kasete" gibi duyulsa da olur.
const UYUM: f64 = 0.8;
const UYUM_KLIP: f64 = 0.68;

/// Duyulan yazıdaki komut.
#[derive(Debug, PartialEq, Clone)]
pub enum Is {
    Klip,
    Cizim,
    /// `Mode::custom` içindeki sırası.
    Ozel(usize),
    /// İfade ve sonucu.
    Hesap(String, String),
    /// "hesapla" deyip durdu: işlem sonraki konuşmada.
    HesapBekle,
    HesapAnlasilmadi(String),
    /// Uşağa adıyla verilen iş.
    Usak(usak::Emir),
}

/// Ne istendiği anlaşıldı: yalnız adı duyulup gerisi çözülemeyen söz, gürültü de olabilir.
fn belli(is: &Is) -> bool {
    *is != Is::Usak(usak::Emir::Anlasilmadi)
}

/// Az önce söylenenden kalan: "hesapla" ya da uşağın adı denip durulmuş, bilgisayar kapanmak üzere.
#[derive(Clone, Copy, Default)]
struct Bekleyen {
    hesap: bool,
    usak: bool,
    geri_sayim: bool,
}

/// Tek kelimelik komut (kesme işaretli tek harf ek sayılmaz).
fn tek(c: &Custom) -> bool {
    c.phrase
        .split(' ')
        .filter(|w| w.chars().count() > 1)
        .count()
        < 2
}

/// Önce uşağın adı aranır, yoksa öteki komutlar. Uşağın bilmediği ya da bir şey açıp kapattığı sözde
/// kullanıcının kendi cümlesi önce gelir ("Edgar, müzik listemi aç").
fn anla(yazi: &str, mode: &Mode, b: Bekleyen, uzun: bool) -> Option<Is> {
    use usak::Emir;
    // Uşak dinlenirken kullanıcının kendi cümleleri de adıyla söylenir.
    let sessiz = mode
        .usak
        .as_deref()
        .is_some_and(|ad| !b.usak && !usak::adla_baslar(yazi, ad));
    let soz = match mode.usak.as_deref() {
        Some(ad) => usak::adsiz(yazi, ad),
        None => yazi.to_string(),
    };
    let is = || coz(&soz, mode, b.hesap, uzun).filter(|i| !(sessiz && matches!(i, Is::Ozel(_))));
    let emir = mode
        .usak
        .as_deref()
        .and_then(|ad| usak::coz(yazi, ad, b.usak, b.geri_sayim));
    match emir {
        None => is(),
        Some(
            e @ (Emir::Ac(_) | Emir::Kapat(_) | Emir::Ara(..) | Emir::Medya(_) | Emir::Anlasilmadi),
        ) => is().or(Some(Is::Usak(e))),
        Some(e @ (Emir::Not(_) | Emir::Vazgec)) => Some(Is::Usak(e)),
        // Tek kelimelik komut sözün tamamıdır: uşağın aynı sözcükle bildiği işten önce gelir.
        Some(e) => is()
            .filter(|i| matches!(i, Is::Ozel(n) if tek(&mode.custom[*n])))
            .or(Some(Is::Usak(e))),
    }
}

/// Yazıda dinlenen komutlardan biri var mı. `bekleyen`: az önce yalnız "hesapla" dendi. `uzun`: susmadan süren
/// konuşmanın parçası.
pub fn coz(yazi: &str, mode: &Mode, bekleyen: bool, uzun: bool) -> Option<Is> {
    let gereken = if uzun { UYUM_UZUN } else { UYUM };
    if mode.clip && uyum(yazi, PHRASE) >= UYUM_KLIP {
        return Some(Is::Klip);
    }
    let ozel = mode
        .custom
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let u = if tek(c) {
                f64::from(u8::from(usak::tek_kelime(yazi, &c.phrase)))
            } else {
                uyum(yazi, &c.phrase)
            };
            (i, u, c.phrase.len())
        })
        .filter(|(_, u, _)| *u >= gereken)
        .max_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)));
    if let Some((i, _, _)) = ozel {
        return Some(Is::Ozel(i));
    }
    if mode.draw && uyum(yazi, CIZIM) >= gereken {
        return Some(Is::Cizim);
    }
    if !mode.calc || uzun {
        return None;
    }
    let kucuk = yazi.to_lowercase();
    let islem = match hesapla_yeri(&kucuk) {
        Some(i) => &kucuk[i..],
        None if bekleyen => kucuk.as_str(),
        None => return None,
    };
    if !islem.chars().any(char::is_alphanumeric) {
        return Some(Is::HesapBekle);
    }
    if let Some((ifade, sonuc)) = calc::command(&format!("hesapla {islem}")) {
        return Some(Is::Hesap(ifade, sonuc));
    }
    // Sohbette geçen "hesapla bakalım" için uyarı çıkmasın: yalnız sayı söylendiyse.
    sayi_var(islem).then(|| Is::HesapAnlasilmadi(yazi.trim().to_string()))
}

/// Yazıdaki (küçük harfli) "hesapla" sözcüğünün bittiği yer. Whisper bazen ayrı yazar.
fn hesapla_yeri(s: &str) -> Option<usize> {
    ["hesapla", "hesap la", "hesaplar mısın"]
        .iter()
        .find_map(|t| {
            s.match_indices(t).find_map(|(i, _)| {
                let sinir = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
                let son = i + t.len();
                (sinir(s[..i].chars().last()) && sinir(s[son..].chars().next())).then_some(son)
            })
        })
}

fn sayi_var(s: &str) -> bool {
    const SAYI: [&str; 14] = [
        "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz", "on", "yirmi", "otuz",
        "elli", "yüz", "bin",
    ];
    s.chars().any(|c| c.is_ascii_digit()) || normalize(s).split(' ').any(|w| SAYI.contains(&w))
}

/// Yazıda kaç kez "özür dilerim" denmiş. Whisper tekrarları bazen uydurur: süreye sığandan fazlası sayılmaz.
pub fn ozur_say(yazi: &str, sn: f64) -> u32 {
    let s = sade(yazi);
    let w: Vec<&str> = s.split(' ').collect();
    let n = w
        .windows(2)
        .filter(|p| benzerlik(p[0], "ozur") >= 0.7 && p[1].starts_with("diler"))
        .count() as u32;
    n.min((sn / 0.5).ceil() as u32)
}

/// Bir cümle yaklaşık kaç saniyede söylenir: (en hızlı, en yavaş).
fn soyleme_suresi(cumle: &str) -> (f64, f64) {
    let harf = cumle.chars().count() as f64;
    (harf * 0.035, harf * 0.13 + 0.5)
}

/// Bu uzunlukta bir konuşma dinlenen komutlardan biri olabilir mi? Olamazsa Whisper hiç çalışmaz. Oyunda pay dar:
/// takım konuşmasının çoğu Whisper'a gitmez, oyun yavaşlamaz.
pub fn sure_uygun(sn: f64, mode: &Mode, oyunda: bool, bekleyen: bool) -> bool {
    if mode.ozur || (bekleyen && sn < 10.0) {
        return true;
    }
    let pay = if oyunda { 0.5 } else { 2.0 };
    let olur = |cumle: &str| {
        let (az, cok) = soyleme_suresi(cumle);
        (az * 0.8..=cok + pay).contains(&sn)
    };
    (mode.clip && olur(PHRASE))
        || (mode.draw && olur(CIZIM))
        || (mode.calc && (0.4..=if oyunda { 6.0 } else { 10.0 }).contains(&sn))
        || (mode.usak.is_some() && (0.25..=if oyunda { 5.0 } else { 10.0 }).contains(&sn))
        || mode.custom.iter().any(|c| olur(&c.phrase))
}

/// Bu parça Whisper'a verilir mi, verilirse ne kadarı? Susmadan süren konuşma oyun dışında bakılır; oyunda
/// yalnız klip cümlesi için, sonundaki birkaç saniye (heyecanla konuşurken söylenen cümle kaçmasın).
pub fn bakilir(p: &Parca, mode: &Mode, oyunda: bool, bekleyen: bool) -> Option<usize> {
    if !p.uzun || mode.ozur {
        return sure_uygun(p.sn, mode, oyunda, bekleyen).then_some(p.ses.len());
    }
    match (oyunda, mode.clip && p.son) {
        (false, _) => Some(p.ses.len()),
        (true, true) => Some(p.ses.len().min(SN * 11 / 2)),
        (true, false) => None,
    }
}

/// Whisper'ın yazdığına neden güvenilmez? Gürültüde ipucundaki cümleyi olduğu gibi yazabiliyor: o sürede
/// söylenemeyecek kadar uzun ya da kendisinin de hiç emin olmadığı yazı komut sayılmaz. `komut`: yazıda komut
/// geçiyor; "haset getir" gibi alışılmadık sözlerden Whisper doğru yazsa da az emin olur.
pub fn guvensiz(h: &Heard, sn: f64, komut: bool) -> Option<&'static str> {
    if h.text.chars().count() as f64 * 0.033 > sn + 0.15 {
        return Some("gürültü sandım");
    }
    let n = h.words.len();
    let en_az = if komut { 0.18 } else { 0.35 };
    (n > 0 && h.words.iter().map(|w| w.1).sum::<f32>() / (n as f32) < en_az)
        .then_some("emin olamadım, biraz daha yüksek söyle")
}

/// Whisper'a ipucu: dinlenen cümleler ("YouTube" gibi adlar doğru yazılsın).
fn ipucu(mode: &Mode) -> String {
    let mut p: Vec<String> = Vec::new();
    if mode.ozur {
        p.push("Özür dilerim.".into());
    }
    if mode.clip {
        p.push("Bana haset getir, sana kaset getirdim.".into());
    }
    if mode.draw {
        p.push("Çizim tahtası.".into());
    }
    if mode.calc {
        // Örnek işlem yazma: Whisper belirsiz seste örneği kopyalıyordu ("bölü" → "+").
        p.push("Hesapla. Artı, eksi, çarpı, bölü, yüzde, karekök, kaçtır.".into());
    }
    if let Some(ad) = &mode.usak {
        // Örnek komut yazma: gürültüde olduğu gibi kopyalanıp çalışmasın. Bu sözcükler tek başına iş yaptırmaz.
        p.push(format!(
            "{ad}. Bilgisayar, müzik, ses, mikrofon, klip, sayaç, YouTube."
        ));
    }
    p.extend(mode.custom.iter().map(|c| format!("{}.", c.soz)));
    p.join(" ")
}

/// Karakter düzeyinde benzerlik: 1 − düzenleme uzaklığı / uzun olanın uzunluğu.
pub(super) fn benzerlik(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let n = a.len().max(b.len());
    if n == 0 {
        return 1.0;
    }
    let mut onceki: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut simdi = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            simdi[j + 1] = (onceki[j] + usize::from(ca != cb))
                .min(onceki[j + 1] + 1)
                .min(simdi[j] + 1);
        }
        onceki = simdi;
    }
    1.0 - onceki[b.len()] as f64 / n as f64
}

/// Komutun hedefini açar: bağlantı (yalnız http/https) ya da kullanıcının seçtiği program/dosya.
pub fn run_custom(kind: &str, target: &str) -> Result<(), String> {
    let t = target.trim();
    match kind {
        "url" => {
            let l = t.to_ascii_lowercase();
            if !(l.starts_with("https://") || l.starts_with("http://")) {
                return Err("Bağlantı http:// ya da https:// ile başlamalı".into());
            }
            tauri_plugin_opener::open_url(t, None::<&str>).map_err(|e| e.to_string())
        }
        "app" => {
            if !Path::new(t).exists() {
                return Err(format!("Bulunamadı: {t}"));
            }
            tauri_plugin_opener::open_path(t, None::<&str>).map_err(|e| e.to_string())
        }
        _ => Err("Bilinmeyen komut türü".into()),
    }
}

/// Kullanıcının öğrettiği sözün izi (ayar `dictation.iz.ad` / `dictation.iz.klip`). Ses değil, yalnız ölçüleri
/// durur; hesaba da gönderilmez.
#[derive(serde::Serialize, serde::Deserialize)]
struct Ogretilen {
    /// Öğretildiği andaki ad: ad değişince yeniden öğretilir.
    ad: String,
    iz: Vec<Vec<i32>>,
}

/// Son okunan ayar ve ondan kurulan tanıma: saniyede bir yeniden hesaplanmasın.
type Kurulan = (String, String, Option<Arc<tani::Tanima>>);

fn ogretilen(db: &crate::db::Db, ne: &str) -> Option<Arc<tani::Tanima>> {
    static SON: Mutex<Vec<Kurulan>> = Mutex::new(Vec::new());
    let ham = db.setting(&format!("dictation.iz.{ne}")).ok().flatten()?;
    let o: Ogretilen = serde_json::from_str(&ham).ok()?;
    if ne == "ad" && o.ad != usak::ad(db) {
        return None;
    }
    let mut g = SON.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, _, t)) = g.iter().find(|(n, h, _)| n == ne && *h == ham) {
        return t.clone();
    }
    let t = tani::Tanima::yeni(o.iz.iter().map(|i| tani::geri(i)).collect()).map(Arc::new);
    g.retain(|(n, _, _)| n != ne);
    g.push((ne.into(), ham, t.clone()));
    t
}

/// Öğretme sürüyor: o sırada komut dinlenmez.
static OGRENIYOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Öğretme: mikrofondan tek bir söz bekler ve izini döner.
#[cfg(windows)]
pub fn ornek_al(ne: &str) -> Result<Vec<i32>, String> {
    use std::sync::atomic::Ordering;
    struct Birak;
    impl Drop for Birak {
        fn drop(&mut self) {
            OGRENIYOR.store(false, Ordering::SeqCst);
        }
    }
    if OGRENIYOR.swap(true, Ordering::SeqCst) {
        return Err("Zaten dinliyorum".into());
    }
    let _b = Birak;
    let mic = super::audio::Mic::open()?;
    let mut a = Ayirici::new(8.0, false);
    let (mut buf, basla) = (Vec::new(), Instant::now());
    while basla.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(30));
        if !mic.read(&mut buf) {
            return Err("Mikrofon koptu, bir daha dene".into());
        }
        if let Some(p) = a.ver(&buf).pop() {
            return ornek(&p, ne);
        }
        buf.clear();
    }
    Err("Ses duymadım. Mikrofonun açık mı?".into())
}

#[cfg(not(windows))]
pub fn ornek_al(_ne: &str) -> Result<Vec<i32>, String> {
    Err("yalnız Windows".into())
}

fn ornek(p: &Parca, ne: &str) -> Result<Vec<i32>, String> {
    let s = tani::kirp(&p.ses);
    let sn = s.len() as f64 / SN as f64;
    let (az, cok) = if ne == "klip" {
        (1.0, 5.0)
    } else {
        (0.25, 1.4)
    };
    if p.uzun || sn > cok {
        return Err("Fazla uzun oldu, yalnız yazanı söyle".into());
    }
    if sn < az {
        return Err("Çok kısa duydum, bir daha söyle".into());
    }
    Ok(tani::sakla(s))
}

/// Alınan örnekleri saklar. Birbirine benzemiyorsa hata: baştan söylenmeli.
pub fn ogret(db: &crate::db::Db, ne: &str, iz: Vec<Vec<i32>>) -> Result<(), String> {
    if !["ad", "klip"].contains(&ne) {
        return Err("Bilinmeyen söz".into());
    }
    if iz.len() < 3 || tani::Tanima::yeni(iz.iter().map(|i| tani::geri(i)).collect()).is_none() {
        return Err(
            "Söyleyişlerin birbirinden çok farklı çıktı. Sessiz bir anda baştan dene".into(),
        );
    }
    let ad = usak::ad(db);
    let s = serde_json::to_string(&Ogretilen { ad, iz }).map_err(|e| e.to_string())?;
    db.set_setting(&format!("dictation.iz.{ne}"), &s)
        .map_err(|e| e.to_string())
}

/// Bu parça için Whisper çalışsın mı? Öğretilmiş söz duyulmadan çalışmaz. Az önce yalnız adı söylendiyse
/// ("Edgar… sesi kıs") ya da geri sayımda kısa bir söz ("vazgeç") duyulduysa ada bakılmaz.
fn yazilsin(p: &Parca, mode: &Mode, oyunda: bool, b: Bekleyen) -> bool {
    let adi = |t: &Arc<tani::Tanima>| t.duydu(&p.ses, tani::BASTA);
    if mode.ozur || b.hesap || b.usak || (b.geri_sayim && p.sn < 2.0) {
        return true;
    }
    let klip = Mode {
        clip: mode.clip,
        ..Mode::default()
    };
    if mode.clip && bakilir(p, &klip, oyunda, false).is_some() {
        let Some(t) = &mode.klip_izi else {
            return true;
        };
        if t.duydu(&p.ses, usize::MAX) {
            return true;
        }
    }
    let baska = mode.calc || mode.draw || (mode.usak.is_none() && !mode.custom.is_empty());
    baska || mode.ad_izi.as_ref().is_some_and(adi)
}

/// Hangi sesli komutlar dinlenmeli: (klip: sesli komut açık ve kayıt sürüyor, hesap makinesi, çizim tahtası,
/// Altın Salonu özür cezası).
fn wanted(app: &AppHandle) -> Mode {
    // FPS testinin "GMID uykuda" ölçümü: mikrofon da dinlenmez.
    if crate::uyku::durgun() {
        return Mode::default();
    }
    let db = app.state::<crate::db::Db>();
    // Klip cümlesi de yalnız öğretildiyse dinlenir: öğretilmeden her konuşma Whisper'dan geçiyordu (oyunda ölçüldü:
    // işlemcinin %12'si).
    let klip_izi = if settings(app).voice {
        ogretilen(&db, "klip")
    } else {
        None
    };
    let clip = klip_izi.is_some() && app.state::<Replay>().lock().child.is_some();
    // "Oyunda en hafif": yalnız kullanıcının oyunda bilerek başlattığı özür dinlemesi sürer.
    let hafif = crate::oyunda::etkin();
    let on = |k: &str| !hafif && db.setting_json::<bool>(k).unwrap_or(false);
    // Tuşsuz yalnız uşak dinlenir, o da adını bu bilgisayarda öğrendiyse: her konuşma yazıya dökülmesin.
    let ad_izi = on("dictation.voiceUsak")
        .then(|| ogretilen(&db, "ad"))
        .flatten();
    Mode {
        clip,
        calc: false,
        draw: false,
        ozur: OZUR.load(std::sync::atomic::Ordering::Relaxed),
        custom: if ad_izi.is_some() {
            custom_commands(&db)
        } else {
            Vec::new()
        },
        usak: ad_izi.is_some().then(|| usak::ad(&db)),
        ad_izi,
        klip_izi: klip_izi.filter(|_| clip),
    }
}

/// Ayar ekranındaki durum satırı: neyi dinlediği ve son duyduğu.
fn dinliyor(mode: &Mode, son: Option<&str>) -> String {
    let benim = (!mode.custom.is_empty()).then(|| format!("{} kendi komutun", mode.custom.len()));
    let usak = mode
        .usak
        .as_ref()
        .map(|ad| format!("\u{201c}{ad}, \u{2026}\u{201d}"));
    let mut adlar: Vec<&str> = usak.as_deref().into_iter().collect();
    adlar.extend(
        [
            (
                mode.clip,
                "\u{201c}Bana haset getir, sana kaset getirdim\u{201d}",
            ),
            (mode.calc, "\u{201c}hesapla \u{2026}\u{201d}"),
            (mode.draw, "\u{201c}çizim tahtası\u{201d}"),
            (mode.ozur, "\u{201c}özür dilerim\u{201d}"),
        ]
        .into_iter()
        .filter_map(|(on, n)| on.then_some(n)),
    );
    adlar.extend(benim.as_deref());
    format!(
        "Dinliyor: {}{}",
        adlar.join(", "),
        son.map(|s| format!(" \u{b7} {s}")).unwrap_or_default()
    )
}

/// Whisper yavaş kaldığında bekleyen söz bu kadar eskidiyse ve ardından yenisi geldiyse bırakılır.
const BAYAT: Duration = Duration::from_secs(5);
/// Sözün üstünden bu kadar geçtiyse komut yapılmaz: vazgeçilmiş işler sonradan açılmasın. Klip hariç: kayıt
/// geçmişi zaten tutar, geç de olsa alınır.
const GEC: Duration = Duration::from_secs(10);

/// Sırada yalnız işe yarayacak sözler kalır: birikenler Whisper yetişince peş peşe çalışmasın, son söylenen
/// eskilerin bitmesini beklemesin. Bir söz, ardından komut olabilecek (`aday`) yenisi geldiyse ve eskidiyse ya
/// da ardında üç aday varsa bırakılır; en yeni aday hiç atılmaz. Kaç söz bırakıldığını döner.
fn ayikla<T>(
    sira: &mut VecDeque<(Instant, T)>,
    simdi: Instant,
    aday: impl Fn(&T) -> bool,
) -> usize {
    let ilk = sira.len();
    let mut yeni = 0;
    let mut kalan = VecDeque::with_capacity(ilk);
    while let Some((an, p)) = sira.pop_back() {
        let eski = simdi.saturating_duration_since(an) > BAYAT;
        if yeni >= 3 || (yeni > 0 && eski) {
            continue;
        }
        yeni += usize::from(aday(&p));
        kalan.push_front((an, p));
    }
    *sira = kalan;
    ilk - sira.len()
}

/// Bu komut az önce yapılanın tekrarı mı? `an`: sözün bittiği an. Öncekinin sonucu görülmeden söylendiyse
/// sabırsızlıkla tekrarlanmıştır. Uzun konuşmanın parçaları üst üste bindiği için 4 sn içinde de bir kez yapılır;
/// ses ve şarkı değiştirme ise art arda istenebilir.
fn tekrar(is: &Is, an: Instant, simdi: Instant, son: Option<&(Is, Instant)>) -> bool {
    use usak::Emir;
    let art_arda = matches!(is, Is::Usak(Emir::Ses(_) | Emir::Medya("next" | "prev")));
    son.is_some_and(|(i, t)| {
        i == is
            && (an <= *t
                || (!art_arda && simdi.saturating_duration_since(*t) < Duration::from_secs(4)))
    })
}

/// Konuşma parçalarını sırayla Whisper'a verir ve bulduğu komutu çalıştırır (dinlemeyi bekletmemek için ayrı
/// iş parçacığında). Dinleyici kapanınca biter. Her sözün sonucu ayar ekranında yazar: komut çalışmadıysa
/// neden çalışmadığı görülsün.
fn yazici(app: &AppHandle, mode: &Mode, gelen: &Receiver<(Instant, Parca)>) {
    // Dinleyicinin kendisi değil yalnız bu iş işlemciyi oyundan sonra alır: ses kopmasın.
    crate::oncelik::is_parcacigini_dusur();
    let ipucu = ipucu(mode);
    let mut bekleyen: Option<Instant> = None;
    let mut usak_bekleyen: Option<Instant> = None;
    let mut son_is: Option<(Is, Instant)> = None;
    // Uzun konuşmaya arada bir bakılır: en çok zamanın dörtte biri kadar iş.
    let mut uzuna_bak = Instant::now();
    let soyle = |s: &str| set(Some(dinliyor(mode, Some(s))));
    let mut sira: VecDeque<(Instant, Parca)> = VecDeque::new();
    loop {
        if sira.is_empty() {
            match gelen.recv() {
                Ok(x) => sira.push_back(x),
                Err(_) => return,
            }
        }
        sira.extend(gelen.try_iter());
        if !mode.ozur {
            let oyunda = crate::panel::oyun_acik(app);
            let n = ayikla(&mut sira, Instant::now(), |p| {
                !p.uzun && sure_uygun(p.sn, mode, oyunda, false)
            });
            if n > 0 {
                crate::log!("Sesli komut: Whisper yetişemedi, bekleyen {n} eski söz bırakıldı");
            }
        }
        let Some((an, p)) = sira.pop_front() else {
            continue;
        };
        // Whisper yetişemediyse eski sözler atlanır: dakikalar sonra klip alınmasın.
        if !mode.ozur && an.elapsed() > GEC {
            soyle("Whisper yetişemedi, bir daha söyle");
            continue;
        }
        let taze = |t: Option<Instant>| t.is_some_and(|t| t.elapsed() < Duration::from_secs(10));
        let b = Bekleyen {
            hesap: taze(bekleyen),
            usak: taze(usak_bekleyen),
            geri_sayim: app.state::<crate::power::Power>().status().is_some(),
        };
        let oyunda = crate::panel::oyun_acik(app);
        let Some(n) = bakilir(&p, mode, oyunda, b.hesap || b.usak) else {
            if !p.uzun {
                soyle(&format!(
                    "Ses duydum ({} sn), komut için fazla {}",
                    format!("{:.1}", p.sn).replace('.', ","),
                    if p.sn < 1.0 { "kısa" } else { "uzun" }
                ));
            }
            continue;
        };
        if !yazilsin(&p, mode, oyunda, b) {
            if !p.uzun {
                soyle(if mode.usak.is_some() {
                    "Konuşma duydum, adımı duymadım"
                } else {
                    "Konuşma duydum, klip cümlesi değildi"
                });
            }
            continue;
        }
        let uzun = p.uzun && !mode.ozur;
        if uzun && Instant::now() < uzuna_bak {
            continue;
        }
        let ses = &p.ses[p.ses.len() - n..];
        let sn = p.sn.min(n as f64 / SN as f64);
        let coz = |yazi: &str| anla(yazi, mode, b, uzun);
        let basla = Instant::now();
        if !uzun {
            soyle("Duydum, yazıya döküyorum\u{2026}");
        }
        let olur = |h: &Heard| {
            // Zaten geç kalındıysa ikinci kez yazdırılmaz.
            if an.elapsed() > BAYAT {
                return true;
            }
            !h.text.trim().is_empty()
                && guvensiz(h, sn, coz(&h.text).is_some_and(|i| belli(&i))).is_none()
        };
        let r = crate::dictation::komut_duy(app, ses, &ipucu, uzun, &olur);
        if uzun {
            uzuna_bak = Instant::now() + basla.elapsed() * 3;
        }
        let h = match r {
            Ok(Some(h)) => h,
            Ok(None) => {
                soyle("Ses çok kısık geldi, biraz daha yüksek söyle");
                continue;
            }
            Err(e) => {
                crate::log!("Sesli komut: Whisper yazamadı: {e}");
                if !uzun {
                    soyle("Whisper yanıt vermedi, bir daha söyle");
                }
                continue;
            }
        };
        let yazi = h.text.trim();
        if yazi.is_empty() {
            if !uzun {
                soyle("Ses duydum ama söz anlaşılmadı");
            }
            continue;
        }
        let is = coz(yazi);
        let kisa: String = yazi.chars().take(70).collect();
        if let Some(neden) = guvensiz(&h, sn, is.as_ref().is_some_and(belli)) {
            crate::log!(
                "Sesli komut: elendi ({neden}; {sn:.1} sn, komut: {})",
                is.is_some()
            );
            if !uzun {
                soyle(&format!(
                    "Son duyduğum: \u{201c}{kisa}\u{201d} \u{2192} {neden}"
                ));
            }
            continue;
        }
        if mode.ozur {
            let n = ozur_say(yazi, sn);
            OZUR_SAYI.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
        }
        let gecikme = an.elapsed();
        let ne = match &is {
            None => String::new(),
            Some(i) if gecikme > GEC && *i != Is::Klip => {
                crate::overlay::show_toast(
                    app,
                    "mic",
                    "Geç anladım",
                    "Bilgisayar yoğundu, komutu yapmadım. Bir daha söyle.",
                );
                "geç anlaşıldı, yapılmadı".into()
            }
            Some(i) => yap(app, mode, i, an, &mut son_is),
        };
        bekleyen = matches!(is, Some(Is::HesapBekle)).then(Instant::now);
        usak_bekleyen = matches!(is, Some(Is::Usak(usak::Emir::Bekle))).then(Instant::now);
        if is.is_some() {
            // Komut kullanılıyor: sesle yazmanın ekran kartındaki modeli (açıksa) bellekte kalsın.
            app.state::<Dictation>().engine.touch();
            crate::log!(
                "Sesli komut: {ne} ({sn:.1} sn ses, {:.1} sn'de yazıldı, söz biteli {:.1} sn)",
                basla.elapsed().as_secs_f64(),
                gecikme.as_secs_f64()
            );
        }
        // Arkadaki videonun sözleri ekranı doldurmasın.
        if !uzun || is.is_some() {
            soyle(&format!(
                "Son duyduğum: \u{201c}{kisa}\u{201d} \u{2192} {} ({} sn'de anladım)",
                if ne.is_empty() { "komut değil" } else { &ne },
                format!("{:.1}", gecikme.as_secs_f64()).replace('.', ",")
            ));
        } else {
            soyle("Arkada sürekli ses var; komutu duyarsam yaparım");
        }
    }
}

/// Sesle yazma tuşuyla söylenen söz uşağa mı ("Edgar, çizim tahtası")? Öyleyse işi yapar, yazı yazılmaz. Tuşa
/// basılmadan hiçbir şey dinlenmez: bilgisayarı yormayan yol bu (ayar `dictation.usakTus`, hazır açık).
/// Kullanıcının kendi cümleleri de adıyla söylenince çalışır.
pub fn tusla(app: &AppHandle, yazi: &str) -> bool {
    static BEKLE: Mutex<Option<Instant>> = Mutex::new(None);
    let db = app.state::<crate::db::Db>();
    if !db.setting_json::<bool>("dictation.usakTus").unwrap_or(true) {
        return false;
    }
    let ad = usak::ad(&db);
    let mode = Mode {
        custom: custom_commands(&db),
        ..Mode::default()
    };
    let bekleyen = {
        let mut g = BEKLE.lock().unwrap_or_else(|e| e.into_inner());
        g.take()
            .is_some_and(|t| t.elapsed() < Duration::from_secs(15))
    };
    let geri_sayim = app.state::<crate::power::Power>().status().is_some();
    let Some(is) = tusla_coz(yazi, &ad, &mode, bekleyen, geri_sayim) else {
        return false;
    };
    if is == Is::Usak(usak::Emir::Bekle) {
        *BEKLE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    }
    yap(app, &mode, &is, Instant::now(), &mut None);
    crate::log!("Sesle yazma: uşağa söylendi, iş yapıldı, yazı yazılmadı");
    true
}

fn tusla_coz(yazi: &str, ad: &str, mode: &Mode, bekleyen: bool, geri_sayim: bool) -> Option<Is> {
    use usak::Emir;
    let ozel = || {
        (bekleyen || usak::adla_baslar(yazi, ad))
            .then(|| coz(&usak::adsiz(yazi, ad), mode, false, false))
            .flatten()
    };
    match usak::tusla(yazi, ad, bekleyen, geri_sayim) {
        None => ozel(),
        Some(e @ (Emir::Not(_) | Emir::Vazgec)) => Some(Is::Usak(e)),
        Some(e) => ozel().or(Some(Is::Usak(e))),
    }
}

/// Komutu çalıştırır; ne yapıldığını döner (durum satırı ve günlük).
/// `an`: sözün bittiği an.
fn yap(
    app: &AppHandle,
    mode: &Mode,
    is: &Is,
    an: Instant,
    son: &mut Option<(Is, Instant)>,
) -> String {
    let bildir = |simge: &str, baslik: &str, yazi: String| {
        crate::overlay::show_toast(app, simge, baslik, yazi);
    };
    let usagin_adi = || usak::ad(&app.state::<crate::db::Db>());
    if matches!(is, Is::Klip | Is::Cizim | Is::Ozel(_) | Is::Usak(_)) {
        if tekrar(is, an, Instant::now(), son.as_ref()) {
            return "az önce yapıldı".into();
        }
        *son = Some((is.clone(), Instant::now()));
    }
    match is {
        Is::Klip => {
            save_clip(app);
            "klip alındı".into()
        }
        Is::Cizim => {
            crate::window::open_draw(app);
            "çizim tahtası açıldı".into()
        }
        Is::Ozel(i) => {
            let c = &mode.custom[*i];
            let ad = format!("\u{201c}{}\u{201d}", c.soz);
            match run_custom(&c.kind, &c.target) {
                Ok(()) => {
                    bildir("usak", &usagin_adi(), format!("{ad} açılıyor."));
                    super::usak_ses::kendi_komutu(app, true);
                    format!("{ad} açıldı")
                }
                Err(e) => {
                    bildir("usak", &usagin_adi(), format!("{ad} açılamadı: {e}"));
                    super::usak_ses::kendi_komutu(app, false);
                    format!("{ad} açılamadı: {e}")
                }
            }
        }
        Is::Usak(e) => usak::yap(app, e),
        Is::Hesap(ifade, sonuc) => {
            bildir("calc", &format!("{ifade} ="), sonuc.clone());
            format!("{ifade} = {sonuc}")
        }
        Is::HesapBekle => "işlemi söyle".into(),
        Is::HesapAnlasilmadi(yazi) => {
            let yazi: String = yazi.chars().take(80).collect();
            bildir(
                "calc",
                "Anlaşılmadı",
                format!("\u{201c}{yazi}\u{201d} — tekrar dene"),
            );
            "anlaşılmadı".into()
        }
    }
}

/// Komutları önceki sürümlerde dinleyen programın dosyaları (`<veri>\Vosk`) silinir. Yalnız GMID'in indirdikleri:
/// klasöre başka bir şey konduysa o kalır.
fn eski_dinleyiciyi_sil(kok: &Path) {
    let d = kok.join("Vosk");
    if !d.is_dir() {
        return;
    }
    for f in [
        "libvosk.dll",
        "libgcc_s_seh-1.dll",
        "libstdc++-6.dll",
        "libwinpthread-1.dll",
        "vosk.zip",
        "model.zip",
    ] {
        let _ = std::fs::remove_file(d.join(f));
    }
    for k in ["model", "acilan"] {
        let _ = std::fs::remove_dir_all(d.join(k));
    }
    let _ = std::fs::remove_dir(&d);
    crate::log!(
        "Sesli komut: eski dinleyicinin dosyaları {}",
        if d.exists() {
            "kısmen silindi"
        } else {
            "silindi"
        }
    );
}

/// Edgar yalnız sesle yazma tuşuyla çağrılır; eski sürümlerden açık kalan tuşsuz dinleme bir kez kapatılır.
/// İsteyen Ayarlar → Uşak ve komutlar'dan yeniden açar.
pub fn tussuz_kapat(db: &crate::db::Db) {
    const YAPILDI: &str = "dictation.tussuzKapandi";
    if db.setting_json::<bool>(YAPILDI).unwrap_or(false) {
        return;
    }
    let _ = db.set_setting("dictation.voiceUsak", "false");
    let _ = db.set_setting(YAPILDI, "true");
}

/// Arka planda: açık bir sesli komut varken mikrofonu dinler.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("sesli-komut".into())
        .spawn(move || {
            eski_dinleyiciyi_sil(app.state::<DataDir>().root());
            loop {
                // Beklenmedik bir hata iş parçacığını sessizce öldürmesin: ekranda görünsün.
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&app)));
                if let Err(p) = r {
                    let msg = p
                        .downcast_ref::<&str>()
                        .map(|s| s.to_string())
                        .or_else(|| p.downcast_ref::<String>().cloned())
                        .unwrap_or_default();
                    crate::log!("Sesli komut çöktü: {msg}");
                    set(Some(format!(
                        "Sesli komut çöktü: {msg} (10 dk sonra yeniden denenecek)"
                    )));
                    std::thread::sleep(Duration::from_secs(600));
                }
            }
        });
}

/// Komutların küçük Whisper modeli sorulmadan insin mi? Klip cümlesi varsayılan açık: Whisper'ı hiç kurmamış
/// kişiye onun için 190 MB inmez.
fn indirilir(app: &AppHandle, mode: &Mode) -> bool {
    mode.calc
        || mode.draw
        || mode.ozur
        || mode.usak.is_some()
        || !mode.custom.is_empty()
        || crate::dictation::whisper_kullaniliyor(app)
}

fn run(app: &AppHandle) {
    loop {
        let mode = wanted(app);
        if !mode.any() {
            app.state::<Dictation>().engine.komut_kapat();
            set(crate::oyunda::etkin().then(|| {
                format!(
                    "{} açık: \u{201c}En hafif\u{201d} seçili olduğu için sesli komutlar dinlenmiyor (Araçlar → Bilgisayar → Oyun Modu)",
                    crate::oyunda::oyun_adi(app)
                )
            }));
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        if !crate::dictation::komut_hazir(app) {
            let istendi = indirilir(app, &mode);
            if istendi {
                crate::dictation::hizli_model(app);
            }
            set(Some(
                if let Some(e) = crate::dictation::hizli_model_hatasi() {
                    format!("Whisper inemedi, birkaç dakikada bir yeniden denenecek: {e}")
                } else if istendi {
                    "Hazırlanıyor: Whisper iniyor (190 MB, bir kez)".into()
                } else {
                    "Whisper kurulu değil: Ayarlar → Ses ve mikrofon → Sesle yazma ekranından kur"
                        .into()
                },
            ));
            std::thread::sleep(Duration::from_secs(3));
            continue;
        }
        // Şu an ekran kartındaki büyük model yazabiliyor ama o bellekten atılınca (boşta, oyunda) komutlar
        // susmasın: küçük model de insin.
        if !crate::dictation::engine::komut_modeli(app.state::<DataDir>().root()).is_some()
            && indirilir(app, &mode)
        {
            crate::dictation::hizli_model(app);
        }
        if let Err(e) = listen(app, &mode) {
            set(Some(e));
            std::thread::sleep(Duration::from_secs(3));
        }
    }
}

/// Dinlenecekler değişene kadar mikrofonu izler.
#[cfg(windows)]
fn listen(app: &AppHandle, mode: &Mode) -> Result<(), String> {
    let mic = super::audio::Mic::open()?;
    crate::log!(
        "Sesli komut dinliyor (mikrofon: {}, klip: {}, hesap: {}, çizim: {}, özür: {}, kendi komutları: {})",
        mic.ad,
        mode.clip,
        mode.calc,
        mode.draw,
        mode.ozur,
        mode.custom.len()
    );
    set(Some(dinliyor(mode, None)));
    // Yetişemeyince eskiler `ayikla` ile düşer; kuyruk dolup en yeni söz kaybolmasın.
    let (ver, al) = sync_channel(16);
    let (app2, mode2) = (app.clone(), mode.clone());
    let is = std::thread::Builder::new()
        .name("sesli-komut-yazici".into())
        .spawn(move || yazici(&app2, &mode2, &al))
        .map_err(|e| e.to_string())?;
    let r = dinle(app, mode, mic, &ver);
    drop(ver);
    // Süren yazı bitsin: yeni dinleyicinin durum satırının üstüne yazmasın.
    let _ = is.join();
    r
}

#[cfg(windows)]
fn dinle(
    app: &AppHandle,
    mode: &Mode,
    mut mic: super::audio::Mic,
    ver: &SyncSender<(Instant, Parca)>,
) -> Result<(), String> {
    let d = app.state::<Dictation>();
    let mut ayirici = Ayirici::new(
        if mode.calc || mode.usak.is_some() {
            11.0
        } else {
            8.0
        },
        mode.ozur,
    );
    let mut buf: Vec<i16> = Vec::new();
    let mut bakildi = Instant::now();
    let (mut son_paket, mut son_ses, mut acilis) = (bakildi, bakildi, bakildi);
    let (mut sessiz, mut sessiz_yazildi) = (false, false);
    // Sesle yazma ne zamandır sürüyor. Takılı kalırsa komutlar sonsuza dek susmasın.
    let mut yaziyor: Option<Instant> = None;
    let mut isitildi = false;
    loop {
        std::thread::sleep(Duration::from_millis(50));
        if bakildi.elapsed() >= Duration::from_secs(1) {
            bakildi = Instant::now();
            // Yazacak model kalmadıysa (silindi ya da ekran kartındaki kapandı) dinlemek boşuna: baştan bakılır.
            if wanted(app) != *mode || !crate::dictation::komut_hazir(app) {
                return Ok(());
            }
            // Çalışan mikrofon hiç tam sessiz olmaz: kapalı ya da yanlış mikrofon seçili.
            if !sessiz && son_ses.elapsed() > Duration::from_secs(20) {
                sessiz = true;
                crate::log!("Sesli komut: mikrofondan hiç ses gelmiyor ({})", mic.ad);
                set(Some(format!(
                    "\u{201c}{}\u{201d} hiç ses vermiyor: kapalı olabilir ya da Windows'ta başka bir mikrofon seçili olmalı",
                    mic.ad
                )));
            }
            if let Some(neden) = yeniden_ac(
                mic.degisti(),
                son_paket.elapsed(),
                son_ses.elapsed(),
                acilis.elapsed(),
            ) {
                mic = super::audio::Mic::open()?;
                // Kapalı kulaklık saatlerce 30 sn'de bir yeniden denenir; günlüğe bir kez yazılır.
                if !(sessiz && std::mem::replace(&mut sessiz_yazildi, true)) {
                    crate::log!("Sesli komut: {neden}, şimdi dinlenen: {}", mic.ad);
                }
                acilis = Instant::now();
                ayirici.birak();
            }
            d.engine.komut_bossa_kapat();
        }
        if !mic.read(&mut buf) {
            return Err("Mikrofon koptu, yeniden bağlanıyor".into());
        }
        if buf.is_empty() {
            continue;
        }
        son_paket = Instant::now();
        if buf.iter().any(|v| v.unsigned_abs() > 2) {
            son_ses = Instant::now();
            sessiz_yazildi = false;
            if std::mem::take(&mut sessiz) {
                set(Some(dinliyor(mode, None)));
            }
        }
        // Tuşa basılı tutarak yazdırılan söz komut değildir ("hesapla" yazılmak istenmiş olabilir).
        yaziyor = d.mesgul().then(|| yaziyor.unwrap_or_else(Instant::now));
        if yaziyor.is_some_and(|t| t.elapsed() < Duration::from_secs(600))
            || OGRENIYOR.load(std::sync::atomic::Ordering::SeqCst)
            || super::usak_ses::konusuyor()
        {
            ayirici.birak();
        } else {
            for p in ayirici.ver(&buf) {
                let _ = ver.try_send((Instant::now(), p));
            }
        }
        // Konuşma sürerken model yüklenmeye başlasın: ilk komut, söz bittikten sonra beklenmesin.
        // Öğretilmiş söz varsa önce onun duyulması beklenir (ilk 1,2 saniye).
        let konusuyor = ayirici.konusuyor();
        if konusuyor && !isitildi {
            let gereksiz = !mode.ozur && (!mode.clip || mode.klip_izi.is_some());
            match &mode.ad_izi {
                Some(t) if gereksiz => {
                    let s = ayirici.suren();
                    if s.len() >= SN * 6 / 5 {
                        isitildi = true;
                        if t.duydu(s, tani::BASTA) {
                            crate::dictation::komut_isit(app);
                        }
                    }
                }
                None if gereksiz => {}
                _ => {
                    isitildi = true;
                    crate::dictation::komut_isit(app);
                }
            }
        }
        isitildi &= konusuyor;
        *CANLI.lock().unwrap_or_else(|e| e.into_inner()) = Some(Canli {
            an: Instant::now(),
            mikrofon: mic.ad.clone(),
            seviye: cubuk(crate::dictation::sound::rms(&buf)),
            konusuyor,
        });
        buf.clear();
    }
}

#[cfg(not(windows))]
fn listen(_app: &AppHandle, _mode: &Mode) -> Result<(), String> {
    Err("yalnız Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ozel(c: &[&str]) -> Mode {
        Mode {
            custom: c
                .iter()
                .map(|p| Custom {
                    phrase: normalize(p),
                    soz: p.to_string(),
                    kind: "url".into(),
                    target: "https://ornek.com".into(),
                    on: true,
                })
                .collect(),
            ..Mode::default()
        }
    }

    fn ton(n: usize, g: f64) -> Vec<i16> {
        (0..n)
            .map(|i| (g * (i as f64 * 0.09).sin()) as i16)
            .collect()
    }

    #[test]
    fn birikenler_pes_pese_calismaz() {
        let t = Instant::now();
        let sn = |n: f64| t + Duration::from_secs_f64(n);
        let sira =
            |l: &[f64]| -> VecDeque<(Instant, f64)> { l.iter().map(|n| (sn(*n), *n)).collect() };
        // Whisper 8 sn takıldı: 5 sn'den eskiler bırakılır, yeniler sırasıyla kalır.
        let mut s = sira(&[0.0, 2.0, 5.0, 7.0]);
        assert_eq!(ayikla(&mut s, sn(8.0), |_| true), 2);
        assert_eq!(s, sira(&[5.0, 7.0]));
        // Tek söz geç de olsa durur; çok birikirse son üçü.
        let mut s = sira(&[0.0]);
        assert_eq!(ayikla(&mut s, sn(9.0), |_| true), 0);
        let mut s = sira(&[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(ayikla(&mut s, sn(4.5), |_| true), 1);
        // Komut olamayacak uzunluktaki yeni söz, bekleyen komutu düşürmez.
        let mut s = sira(&[1.0, 7.0]);
        assert_eq!(ayikla(&mut s, sn(8.0), |n| *n < 5.0), 0);

        // 1. saniyede söylenen komut 6. saniyede yapıldı; 3. saniyedeki tekrar açılmaz, 11.deki açılır.
        let son = Some((Is::Ozel(0), sn(6.0)));
        assert!(tekrar(&Is::Ozel(0), sn(3.0), sn(9.5), son.as_ref()));
        assert!(!tekrar(&Is::Ozel(0), sn(11.0), sn(11.5), son.as_ref()));
        assert!(tekrar(&Is::Ozel(0), sn(7.0), sn(7.5), son.as_ref()));
        assert!(!tekrar(&Is::Ozel(1), sn(3.0), sn(9.5), son.as_ref()));
        // Sesi iki kez kısmak istenebilir, ama birikmiş tekrarı değil.
        let kis = Is::Usak(usak::Emir::Ses(-10));
        let son = Some((kis.clone(), sn(6.0)));
        assert!(!tekrar(&kis, sn(7.0), sn(7.5), son.as_ref()));
        assert!(tekrar(&kis, sn(5.0), sn(7.5), son.as_ref()));
    }

    #[test]
    fn tusla_kendi_komutun_adiyla_acilir() {
        let mode = Mode {
            custom: vec![Custom {
                phrase: "müzik listemi aç".into(),
                soz: "müzik listemi aç".into(),
                kind: "url".into(),
                target: "https://a".into(),
                on: true,
            }],
            ..Mode::default()
        };
        let t = |s: &str| tusla_coz(s, "Edgar", &mode, false, false);
        assert_eq!(t("Edgar, müzik listemi aç."), Some(Is::Ozel(0)));
        assert_eq!(t("Müzik listemi aç."), None);
        assert_eq!(t("Bana haset getir, sana kaset getirdim."), None);
        assert_eq!(t("Edgar, çizim tahtası"), Some(Is::Usak(usak::Emir::Cizim)));
    }

    #[test]
    fn tek_kelimelik_komut_yalniz_soylenince_acilir() {
        use usak::Emir;
        let m = Mode {
            usak: Some("Edgar".into()),
            ..ozel(&["Müzik", "Spotify", "müzik listemi aç", "uyku", "CS"])
        };
        let tus = Mode {
            usak: None,
            ..m.clone()
        };
        let a = |s: &str| anla(s, &m, Bekleyen::default(), false);
        let t = |s: &str| tusla_coz(s, "Edgar", &tus, false, false);
        for (s, i) in [
            ("Edgar, müzik.", 0),
            ("Edgar müzik", 0),
            ("Hey Edgar, müziği açar mısın?", 0),
            ("Ed Gar, müzik aç", 0),
            ("Edgar, Spotify'ı aç.", 1),
            ("Edgar, spotfy", 1),
            ("Edgar, spoti fy", 1),
            ("Edgar, müzik listemi aç", 2),
            ("Edgar, uyku.", 3),
            ("Edgar, CS aç", 4),
        ] {
            assert_eq!(a(s), Some(Is::Ozel(i)), "tuşsuz: {s}");
            assert_eq!(t(s), Some(Is::Ozel(i)), "tuşla: {s}");
        }
        // Yalnız adı söylendi, sonra komut.
        let b = Bekleyen {
            usak: true,
            ..Bekleyen::default()
        };
        assert_eq!(anla("Müzik.", &m, b, false), Some(Is::Ozel(0)));
        assert_eq!(
            tusla_coz("Müzik.", "Edgar", &tus, true, false),
            Some(Is::Ozel(0))
        );
        // Adı söylenmeden ya da başka sözün içinde açılmaz.
        for s in [
            "Müzik.",
            "Spotify aç",
            "Edgar, dün müzik dinledim",
            "Edgar, bu müzik çok güzel",
            "Edgar, Spotify'ı sildim",
            "Edgar, uykum var",
            "Edgar",
        ] {
            assert!(!matches!(a(s), Some(Is::Ozel(_))), "tuşsuz: {s}");
            assert!(!matches!(t(s), Some(Is::Ozel(_))), "tuşla: {s}");
        }
        assert_eq!(a("Edgar, müziği kapat"), Some(Is::Usak(Emir::Medya("dur"))));
        assert_eq!(a("Edgar, vazgeç"), Some(Is::Usak(Emir::Vazgec)));
    }

    #[test]
    fn whisper_yalniz_gerekince_calisir() {
        let p = |sn: f64, uzun: bool| Parca {
            ses: vec![0; (sn * SN as f64) as usize],
            sn,
            uzun,
            son: true,
        };
        let sus = Bekleyen::default();
        let usak = Mode {
            usak: Some("Edgar".into()),
            ad_izi: Some(Arc::default()),
            ..Mode::default()
        };
        // Ad duyulmadı: kısa da uzun da olsa yazıya dökülmez.
        assert!(!yazilsin(&p(1.5, false), &usak, false, sus));
        assert!(!yazilsin(&p(11.0, true), &usak, false, sus));
        let ad = Bekleyen { usak: true, ..sus };
        assert!(yazilsin(&p(1.5, false), &usak, false, ad));
        let say = Bekleyen {
            geri_sayim: true,
            ..sus
        };
        assert!(yazilsin(&p(0.6, false), &usak, false, say));
        assert!(!yazilsin(&p(4.0, false), &usak, false, say));
        // Klip cümlesi öğretilmediyse uzunluğu tutan sözlere eskisi gibi bakılır; öğretildiyse izi aranır.
        let klip = Mode {
            clip: true,
            ..usak.clone()
        };
        assert!(yazilsin(&p(3.0, false), &klip, true, sus));
        assert!(!yazilsin(&p(0.6, false), &klip, true, sus));
        let klip = Mode {
            klip_izi: Some(Arc::default()),
            ..klip
        };
        assert!(!yazilsin(&p(3.0, false), &klip, true, sus));
    }

    #[test]
    fn usak_oteki_komutlari_bozmaz() {
        use usak::Emir;
        let m = Mode {
            clip: true,
            calc: true,
            usak: Some("Edgar".into()),
            ..ozel(&["müzik listemi aç"])
        };
        let a = |s: &str| anla(s, &m, Bekleyen::default(), false);
        assert_eq!(a("Bana haset getir, sana kaset getirdim"), Some(Is::Klip));
        assert_eq!(a("müzik listemi aç"), None);
        assert_eq!(a("Edgar, müzik listemi aç"), Some(Is::Ozel(0)));
        assert!(matches!(a("hesapla iki artı iki"), Some(Is::Hesap(..))));
        assert_eq!(a("bilgisayarı kapat"), None);
        let kapat = Some(Is::Usak(Emir::Guc("shutdown", None)));
        assert_eq!(a("Edgar, bilgisayarı kapat"), kapat);
        assert!(sure_uygun(0.4, &m, true, false));
        assert!(!sure_uygun(9.0, &m, true, false));
    }

    #[test]
    fn klip_cumlesi() {
        let m = Mode {
            clip: true,
            ..Mode::default()
        };
        for s in [
            "Bana haset getir, sana kaset getirdim.",
            "Bana hasret getir sana kaset getirdim",
            "bana haset getir, sana kasette getirdim!",
            "Off, bana haset getir sana kaset getirdim.",
            "Bana aset getir sana kaset getirdim",
        ] {
            assert_eq!(coz(s, &m, false, false), Some(Is::Klip), "{s}");
        }
        for s in [
            "Bana su getir.",
            "sana kahve getirdim",
            "Kaset getirdim.",
            "Bana bir tane mermi getir sana can vereyim",
            "",
        ] {
            assert_eq!(coz(s, &m, false, false), None, "{s}");
        }
    }

    #[test]
    fn kendi_komutlari() {
        assert_eq!(normalize("  YouTube'u   AÇ! "), "youtube u aç");
        assert_eq!(normalize("İnternet IŞIK"), "internet ışık");
        let m = ozel(&[
            "müzik aç",
            "YouTube'u aç",
            "oyun müziği aç",
            "müziği kapat",
            "video sitesini aç",
        ]);
        let ne = |s: &str| match coz(s, &m, false, false) {
            Some(Is::Ozel(i)) => Some(m.custom[i].soz.as_str()),
            _ => None,
        };
        for (s, k) in [
            ("Müzik aç.", "müzik aç"),
            ("Müziği aç.", "müzik aç"),
            ("Müziği açar mısın?", "müzik aç"),
            ("muzik ac", "müzik aç"),
            ("Tamam, müzik açsana.", "müzik aç"),
            ("YouTube'u aç.", "YouTube'u aç"),
            ("YouTube aç", "YouTube'u aç"),
            ("You Tube'u aç", "YouTube'u aç"),
            ("Oyun müziğini aç.", "oyun müziği aç"),
            ("Müziği kapat.", "müziği kapat"),
            ("Müziği kapatır mısın?", "müziği kapat"),
            ("Video sitesini açar mısın", "video sitesini aç"),
        ] {
            assert_eq!(ne(s), Some(k), "{s}");
        }
        for s in [
            "Müzik çok güzel.",
            "Bugün hava çok güzel.",
            "Müzik açık kalsın.",
            "Kapıyı aç.",
            "YouTube'da izledim.",
            "Aç.",
        ] {
            assert_eq!(ne(s), None, "{s}");
        }
        assert!(run_custom("url", "javascript:alert(1)").is_err());
        assert!(run_custom("url", "file:///c:/x").is_err());
        assert!(run_custom("app", "/yok/boyle/bir/dosya.exe").is_err());
        assert!(run_custom("komut", "x").is_err());
    }

    #[test]
    fn cizim_ve_hesap() {
        let m = Mode {
            draw: true,
            calc: true,
            ..Mode::default()
        };
        assert_eq!(coz("Çizim tahtası.", &m, false, false), Some(Is::Cizim));
        assert_eq!(
            coz("Çizim tahtasını aç.", &m, false, false),
            Some(Is::Cizim)
        );
        assert_eq!(coz("Tahtayı sil", &m, false, false), None);
        let sonuc = |s: &str, b: bool| match coz(s, &m, b, false) {
            Some(Is::Hesap(_, r)) => Some(r),
            _ => None,
        };
        assert_eq!(
            sonuc("Hesapla, yirmi artı yirmi.", false).as_deref(),
            Some("40")
        );
        assert_eq!(sonuc("Şey, HESAPLA 20 x 3", false).as_deref(), Some("60"));
        assert_eq!(coz("Hesapla.", &m, false, false), Some(Is::HesapBekle));
        assert_eq!(sonuc("120 bölü 4", true).as_deref(), Some("30"));
        assert_eq!(sonuc("120 bölü 4", false), None);
        assert_eq!(coz("Hesapla bakalım ne tutuyor", &m, false, false), None);
        assert_eq!(coz("Hesapladım ben onu, 20 lira", &m, false, false), None);
        assert!(matches!(
            coz("Hesapla 20 elma", &m, false, false),
            Some(Is::HesapAnlasilmadi(_))
        ));
        // Kapalı komut dinlenmez.
        assert_eq!(coz("Çizim tahtası", &Mode::default(), false, false), None);
    }

    #[test]
    fn ozur_sayilir() {
        assert_eq!(
            ozur_say("Özür dilerim, özür dilerim. Özür dilerim!", 3.0),
            3
        );
        assert_eq!(ozur_say("Özür dilerim", 1.0), 1);
        assert_eq!(ozur_say("Dilerim iyisindir", 1.0), 0);
        // Whisper'ın uydurduğu tekrar süreye sığmaz.
        assert_eq!(ozur_say(&"özür dilerim ".repeat(40), 2.0), 4);
    }

    #[test]
    fn uydurma_yazi_elenir() {
        let iyi = |h: &Heard, sn: f64| guvensiz(h, sn, false).is_none();
        let h = |t: &str, g: f32| Heard {
            text: t.into(),
            words: t.split(' ').map(|w| (w.to_string(), g)).collect(),
        };
        assert!(iyi(&h("müzik aç", 0.8), 0.7));
        // Komut geçiyorsa az emin olması yeter.
        assert_eq!(guvensiz(&h("müzik aç", 0.2), 0.7, true), None);
        assert!(guvensiz(&h("müzik aç", 0.1), 0.7, true).is_some());
        assert!(!iyi(&h("müzik aç", 0.2), 0.7));
        // 0,4 sn'lik bir gürültüye ipucunun tamamı yazılmış.
        assert!(!iyi(&h("bana haset getir sana kaset getirdim", 0.9), 0.4));
        assert!(iyi(&h("bana haset getir sana kaset getirdim", 0.9), 1.6));
    }

    #[test]
    fn uzun_sohbet_whispera_gitmez() {
        let k = Mode {
            clip: true,
            ..Mode::default()
        };
        assert!(sure_uygun(2.2, &k, true, false));
        assert!(!sure_uygun(0.6, &k, true, false));
        assert!(!sure_uygun(7.0, &k, true, false));
        let m = ozel(&["müzik aç"]);
        assert!(sure_uygun(0.8, &m, true, false));
        assert!(!sure_uygun(3.0, &m, true, false));
        assert!(sure_uygun(3.0, &m, false, false));
        assert!(sure_uygun(3.0, &Mode::default(), true, true));
    }

    #[test]
    fn konusma_ayrilir() {
        // Hafif cızırtılı oda: konuşma yok.
        let oda =
            |n: usize| -> Vec<i16> { (0..n).map(|i| ((i * 7919 % 61) as i16) - 30).collect() };
        let mut a = Ayirici::new(6.0, false);
        assert!(a.ver(&oda(SN * 3)).is_empty());
        // 1,2 sn konuşma, sonra sessizlik: tek parça, süresi doğru, başında pay var.
        let mut s = ton(SN * 12 / 10, 3000.0);
        s.extend(oda(SN));
        let p = a.ver(&s);
        assert_eq!(p.len(), 1);
        assert!((1.0..1.5).contains(&p[0].sn), "{}", p[0].sn);
        assert!(p[0].ses.len() > SN * 14 / 10);
        // Kısık mikrofon ve iki ayrı söz; aradaki 0,3 sn'lik duraksama bölmez.
        let mut s = ton(SN / 2, 300.0);
        s.extend(oda(SN * 3 / 10));
        s.extend(ton(SN / 2, 300.0));
        s.extend(oda(SN));
        s.extend(ton(SN / 2, 300.0));
        s.extend(oda(SN));
        // Akış küçük parçalarla da aynı sonucu verir.
        let mut a = Ayirici::new(6.0, false);
        a.ver(&oda(SN * 2));
        let p: Vec<Parca> = s.chunks(777).flat_map(|c| a.ver(c)).collect();
        assert_eq!(p.len(), 2);
        assert!((1.1..1.6).contains(&p[0].sn), "{}", p[0].sn);
        // Sürekli uğultulu mikrofon: uğultu konuşma sayılmaz, üstüne söylenen duyulur.
        let ugultu = |n: usize| -> Vec<i16> {
            let mut x = 12345u32;
            (0..n)
                .map(|_| {
                    x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    ((x >> 16) % 900) as i16 - 450
                })
                .collect()
        };
        let mut g = Ayirici::new(6.0, false);
        assert!(g.ver(&ugultu(SN * 15)).is_empty());
        let mut s: Vec<i16> = ton(SN, 3000.0)
            .iter()
            .zip(ugultu(SN))
            .map(|(a, b)| a + b)
            .collect();
        s.extend(ugultu(SN));
        let p = g.ver(&s);
        assert_eq!(p.len(), 1);
        assert!((0.8..1.3).contains(&p[0].sn), "{}", p[0].sn);
        // Tık: konuşma değil.
        let mut s = ton(1000, 9000.0);
        s.extend(oda(SN));
        assert!(a.ver(&s).is_empty());
    }

    #[test]
    fn uzun_konusma_bolunur() {
        // Heceler: 0,25 sn ses, 0,1 sn ara.
        let hece = |n: usize| -> Vec<i16> {
            (0..n)
                .flat_map(|_| {
                    let mut v = ton(SN / 4, 3000.0);
                    v.extend(vec![0i16; SN / 10]);
                    v
                })
                .collect()
        };
        let mut s = vec![0i16; SN * 2];
        s.extend(hece(40));
        s.extend(vec![0i16; SN]);
        let mut a = Ayirici::new(6.0, false);
        let p = a.ver(&s);
        assert!(p.len() >= 3 && p.iter().all(|p| p.uzun), "{}", p.len());
        assert!(p.iter().rev().skip(1).all(|p| !p.son) && p[p.len() - 1].son);
        // Parçalar birbirinin üstüne biner: araya denk gelen komut bölünmez.
        let toplam: usize = p.iter().map(|p| p.ses.len()).sum();
        assert!(toplam > SN * 16, "{toplam}");
        let (klip, m) = (
            Mode {
                clip: true,
                ..Mode::default()
            },
            ozel(&["müzik aç"]),
        );
        let (bas, son) = (&p[0], &p[p.len() - 1]);
        assert_eq!(bakilir(bas, &m, false, false), Some(bas.ses.len()));
        assert_eq!(bakilir(bas, &klip, true, false), None);
        assert_eq!(bakilir(son, &m, true, false), None);
        assert!(bakilir(son, &klip, true, false).is_some_and(|n| n <= SN * 11 / 2));
        // Uzun konuşmada yalnız komutun kendisi.
        assert_eq!(
            coz("neyse şimdi müzik aç da dinleyelim", &m, false, true),
            Some(Is::Ozel(0))
        );
        assert_eq!(coz("müsik as da dinleyelim", &m, false, true), None);
        // Sonraki kısa söz yine duyulur.
        let mut t = hece(4);
        t.extend(vec![0i16; SN]);
        let p = a.ver(&t);
        assert!(p.len() == 1 && !p[0].uzun);
        // Söz bitince basılan tuşlar (0,03 sn'lik tıklar) sözü uzatmaz.
        let mut t = hece(4);
        for _ in 0..12 {
            t.extend(vec![0i16; SN * 3 / 10]);
            t.extend(ton(KARE, 3000.0));
        }
        let p = a.ver(&t);
        assert!(
            !p.is_empty() && p[0].sn < 2.8,
            "{:?}",
            p.first().map(|p| p.sn)
        );
        let mut a = Ayirici::new(6.0, true);
        let p = a.ver(&s);
        assert_eq!(p.len(), 3);
        let toplam: usize = p.iter().map(|p| p.ses.len()).sum();
        assert!(toplam >= SN * 14, "{toplam}");
        // Bölünen yer hecelerin arası.
        let uc = &p[0].ses[p[0].ses.len() - KARE / 4..];
        assert!(uc.iter().all(|v| v.abs() < 3000));
    }

    #[test]
    fn eski_dosyalar_silinir_baskasi_kalir() {
        let kok = std::env::temp_dir().join(format!("gmid-eskises-{}", std::process::id()));
        let d = kok.join("Vosk");
        std::fs::create_dir_all(d.join("model").join("am")).unwrap();
        std::fs::write(d.join("libvosk.dll"), b"x").unwrap();
        eski_dinleyiciyi_sil(&kok);
        assert!(!d.exists());
        std::fs::create_dir_all(d.join("model")).unwrap();
        std::fs::write(d.join("notum.txt"), b"x").unwrap();
        eski_dinleyiciyi_sil(&kok);
        assert!(d.join("notum.txt").exists() && !d.join("model").exists());
        let _ = std::fs::remove_dir_all(&kok);
    }

    #[test]
    fn mikrofon_yeniden_acilir() {
        let sn = Duration::from_secs;
        assert_eq!(yeniden_ac(false, sn(0), sn(5), sn(900)), None);
        // Kulaklık takıldı: eski mikrofon ses vermeyi sürdürse de geçilir.
        assert!(yeniden_ac(true, sn(0), sn(0), sn(900)).is_some());
        // Uykudan sonra akış durdu; yeni açılan mikrofona ise süre tanınır.
        assert!(yeniden_ac(false, sn(4), sn(4), sn(900)).is_some());
        assert_eq!(yeniden_ac(false, sn(4), sn(4), sn(1)), None);
        // Tam sessiz mikrofon yarım dakikada bir denenir.
        assert!(yeniden_ac(false, sn(0), sn(40), sn(31)).is_some());
        assert_eq!(yeniden_ac(false, sn(0), sn(40), sn(20)), None);
        assert_eq!(cubuk(0.0), 0.0);
        assert!(cubuk(100.0) > 0.1 && cubuk(3000.0) > 0.7 && cubuk(32_000.0) == 1.0);
    }

    #[test]
    fn kisik_mikrofon_duyulur() {
        // Sesle yazmanın duyduğu en kısık ses (kare seviyesi ~85) burada da konuşma sayılır.
        let mut s = vec![0i16; SN * 2];
        s.extend(ton(SN, 120.0));
        assert!(crate::dictation::sound::speech_span(&s).is_some());
        let mut a = Ayirici::new(6.0, false);
        a.ver(&s);
        assert!(a.konusuyor());
        assert_eq!(a.ver(&vec![0i16; SN]).len(), 1);
        assert!(!a.konusuyor());
    }

    /// Oda sesi dalgalanırken (±5 dB; fan, sokak, mikrofonun kendi ayarı) ve tuşa basılırken de sözün sonu hemen
    /// bulunur. Eskiden komut 8-10 sn'lik bir parçanın içinde kayboluyordu.
    #[test]
    fn dalgali_odada_sozun_sonu_bulunur() {
        for tohum in 1..=12u32 {
            let mut x = tohum * 7919;
            let mut rast = move || {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                x as f64 / u32::MAX as f64 * 2.0 - 1.0
            };
            let (bas, son) = (SN * 5, SN * 5 + SN * 14 / 10);
            let (mut kat, mut dalga, mut tik) = (1.0, 0.0, 0.0);
            let s: Vec<i16> = (0..son + SN * 5)
                .map(|i| {
                    if i % 1600 == 0 {
                        dalga = dalga * 0.5 + rast() * 5.0;
                        kat = 10f64.powf(dalga / 20.0);
                    }
                    if tohum % 3 == 0 && i % 4800 == 0 {
                        tik = 900.0;
                    }
                    tik *= 0.99;
                    // Heceler: 0,2 sn ses, 0,08 sn ara.
                    let hece = (bas..son).contains(&i) && (i - bas) % 4480 < 3200;
                    let ses = if hece {
                        3000.0 * (i as f64 * 0.09).sin()
                    } else {
                        0.0
                    };
                    (ses + rast() * (200.0 * kat + tik)) as i16
                })
                .collect();
            let mut a = Ayirici::new(8.0, false);
            let mut bulundu = None;
            for (j, c) in s.chunks(800).enumerate() {
                let an = (j + 1) * 800;
                for p in a.ver(c) {
                    if an > son && bulundu.is_none() {
                        bulundu = Some((p.sn, p.uzun, (an - son) as f64 / SN as f64));
                    }
                }
            }
            let (sn, uzun, gecikme) = bulundu.expect("söz hiç bulunmadı");
            assert!(
                !uzun && (0.9..2.2).contains(&sn) && gecikme < 1.2,
                "{tohum}: {sn} sn, uzun {uzun}, {gecikme} sn sonra"
            );
        }
    }
}
