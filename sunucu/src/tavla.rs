// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Tavla masası: iki kişi (ya da bilgisayara karşı), 1, 3 ya da 5 sayıya kadar. Tahtanın kuralları `tahta.rs`de.
//!
//! - İkinci kişi oturunca oyun kendiliğinden birkaç saniye içinde başlar. İlk zarı birer zar atıp büyük atan alır;
//!   sonraki elleri önceki eli kazanan başlatır.
//! - Sırası gelen zar atar, pullarını oynar. Son puldan sonra birkaç saniye geri alabilir ("tamam"la beklemez).
//!   Oynanacak yer yoksa geledir, sıra geçer. Süresi dolanın yerine bilgisayar oynar.
//! - Rakip hiç pul toplayamadan biten el marstır, iki sayı eder. Hedefe varan bütün girişi alır.
//! - Oyun sürerken kalkan kaybeder.

use crate::bot::bakiye::binlik;
use crate::db::Kullanici;
use crate::ekler::yonelme;
use crate::istatistik::Bitis;
use crate::salon::zar;
use crate::salon_oda::{koltugu, koltuk_json, Bekleyen, Koltuk, Odeme, Oyun, Sonucu, IADE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

mod tahta;
use tahta::{eksilt, Adim, Tahta};

pub const GIRISLER: [i64; 6] = [0, 50, 100, 250, 500, 1_000];
pub const HEDEFLER: [u8; 3] = [1, 3, 5];
const ZAR_MS: i64 = 20_000;
const OYNA_MS: i64 = 60_000;
/// Zarını süresinde atmayan büyük olasılıkla masada değil: rakibi bir dakika daha beklemesin.
const GEC_OYNA_MS: i64 = 20_000;
/// Son puldan sonra geri alma payı.
const ONAY_MS: i64 = 4_000;
const GELE_MS: i64 = 2_600;
const BOT_ZAR_MS: i64 = 1_300;
const BOT_PUL_MS: i64 = 900;
const BASLA_MS: i64 = 5_000;
const ACILIS_MS: i64 = 3_200;
/// Aynı maçın iki eli arası.
const ARA_MS: i64 = 8_000;
const BOT_ADLARI: [&str; 6] = [
    "Kahveci Nuri",
    "Tavlacı Hayri",
    "Emekli Saffet",
    "Berber Kenan",
    "Kaptan Rıza",
    "Naciye Hanım",
];

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Asama {
    Bekliyor,
    Oyun,
    /// El bitti, maçın sıradaki eli geliyor.
    Ara,
    Bitti,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Faz {
    /// Kim başlayacak: birer zar atıldı, gösteriliyor.
    Acilis,
    Zar,
    Oyna,
    /// Pullar oynandı; geri alma payı.
    Onay,
    Gele,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ElSonucu {
    pub kazanan: usize,
    pub mars: bool,
    /// Rakip masadan kalktı.
    pub hukmen: bool,
    /// Maç da bitti mi.
    pub mac: bool,
    pub kazanc: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Masa {
    pub sahip: String,
    pub koltuklar: Vec<Option<Koltuk>>,
    pub giris: i64,
    pub hedef: u8,
    pub asama: Asama,
    pub faz: Faz,
    tahta: Tahta,
    pub sira: usize,
    pub zar: [u8; 2],
    /// Oynanmamış zarlar.
    pub kalan_zar: Vec<u8>,
    /// Bu sıranın başındaki tahta (geri almak için).
    basi: Option<Tahta>,
    /// Bilgisayarın oynayacağı adımlar (nerden, zar).
    plan: Vec<(u8, u8)>,
    /// Bu sıradaki hamleler: (nerden, nereye), oynayanın gözünden.
    pub hamleler: Vec<(u8, u8)>,
    pub bitis: i64,
    pub skor: [u8; 2],
    pub el_no: u32,
    /// Sıradaki eli kim başlatır (açılışı kazanan ya da önceki elin galibi).
    pub baslayan: Option<usize>,
    pub sonuc: Option<ElSonucu>,
    /// Yeniden oynamayı isteyenler.
    pub hazir: [bool; 2],
    pub odedi: [bool; 2],
    /// Masadaki galibiyetler (oturum boyunca).
    pub galibiyet: [u32; 2],
    pub olaylar: Vec<String>,
}

fn at() -> u8 {
    zar(6) as u8 + 1
}

impl Masa {
    pub fn yeni(sahip: &str, ayar: &Value, _t: i64) -> Result<Masa, &'static str> {
        let giris = ayar["giris"].as_i64().unwrap_or(100);
        if !GIRISLER.contains(&giris) {
            return Err("Geçersiz masa girişi");
        }
        let hedef = ayar["hedef"].as_u64().unwrap_or(3) as u8;
        if !HEDEFLER.contains(&hedef) {
            return Err("Oyun 1, 3 ya da 5 sayıya kadar oynanır");
        }
        Ok(Masa {
            sahip: sahip.into(),
            koltuklar: vec![None; 2],
            giris,
            hedef,
            asama: Asama::Bekliyor,
            faz: Faz::Zar,
            tahta: Tahta::dizilis(),
            sira: 0,
            zar: [0; 2],
            kalan_zar: vec![],
            basi: None,
            plan: vec![],
            hamleler: vec![],
            bitis: 0,
            skor: [0; 2],
            el_no: 0,
            baslayan: None,
            sonuc: None,
            hazir: [false; 2],
            odedi: [false; 2],
            galibiyet: [0; 2],
            olaylar: vec![],
        })
    }

    fn ad(&self, i: usize) -> String {
        self.koltuklar[i]
            .as_ref()
            .map_or_else(|| "Oyuncu".into(), |k| k.ad.clone())
    }

    fn olay(&mut self, s: String) {
        self.olaylar.push(s);
        if self.olaylar.len() > 20 {
            self.olaylar.remove(0);
        }
    }

    fn bot_mu(&self, i: usize) -> bool {
        self.koltuklar[i].as_ref().is_some_and(|k| k.bot)
    }

    fn insan(&self, i: usize) -> Option<&str> {
        self.koltuklar[i].as_ref()?.kullanici.as_deref()
    }

    fn dolu(&self) -> bool {
        self.koltuklar.iter().all(|k| k.is_some())
    }

    fn suren(&self) -> bool {
        matches!(self.asama, Asama::Oyun | Asama::Ara)
    }

    /// Masayı "rakip bekleniyor"a alır; iki koltuk doluysa geri sayım başlar.
    fn bekle(&mut self, t: i64) {
        self.asama = Asama::Bekliyor;
        self.sonuc = None;
        self.skor = [0; 2];
        self.hazir = [false; 2];
        self.tahta = Tahta::dizilis();
        self.zar = [0; 2];
        self.hamleler.clear();
        self.bitis = if self.dolu() { t + BASLA_MS } else { 0 };
    }

    fn mac_baslat(&mut self, x: i64, bakiye: &dyn Fn(&str) -> i64) -> Vec<Odeme> {
        for i in 0..2 {
            if self.insan(i).is_some_and(|k| bakiye(k) < self.giris) {
                let ad = self.ad(i);
                self.koltuklar[i] = None;
                self.olay(format!("{ad} masadan kalktı (altını girişe yetmedi)"));
            }
        }
        if !self.dolu() {
            self.bekle(x);
            return vec![];
        }
        let mut odeme = vec![];
        for i in 0..2 {
            self.odedi[i] = false;
            if let Some(k) = self.insan(i).map(String::from) {
                self.odedi[i] = true;
                if self.giris > 0 {
                    odeme.push(Odeme::yeni(&k, -self.giris, "Tavla girişi"));
                }
            }
        }
        self.skor = [0; 2];
        self.el_no = 0;
        self.hazir = [false; 2];
        self.el_baslat(x);
        odeme
    }

    fn el_baslat(&mut self, x: i64) {
        self.tahta = Tahta::dizilis();
        self.asama = Asama::Oyun;
        self.sonuc = None;
        self.el_no += 1;
        self.kalan_zar.clear();
        self.hamleler.clear();
        self.plan.clear();
        self.basi = None;
        match self.baslayan {
            Some(i) => self.sira_ver(i, x),
            None => {
                let (a, b) = loop {
                    let (a, b) = (at(), at());
                    if a != b {
                        break (a, b);
                    }
                };
                self.zar = [a, b];
                self.sira = usize::from(b > a);
                self.faz = Faz::Acilis;
                self.bitis = x + ACILIS_MS;
                let ad = self.ad(self.sira);
                self.olay(format!("Birer zar: {a} - {b}, {ad} başlıyor"));
            }
        }
    }

    fn sira_ver(&mut self, i: usize, x: i64) {
        self.sira = i;
        self.faz = Faz::Zar;
        self.kalan_zar.clear();
        self.plan.clear();
        self.basi = None;
        self.bitis = x + if self.bot_mu(i) { BOT_ZAR_MS } else { ZAR_MS };
    }

    fn zar_at(&mut self, x: i64) {
        self.zar_isle([at(), at()], x);
    }

    fn zar_isle(&mut self, z: [u8; 2], x: i64) {
        let i = self.sira;
        self.zar = z;
        self.kalan_zar = if z[0] == z[1] {
            vec![z[0]; 4]
        } else {
            z.to_vec()
        };
        self.hamleler.clear();
        self.basi = Some(self.tahta.clone());
        if self.tahta.yasal(i, &self.kalan_zar).is_empty() {
            self.faz = Faz::Gele;
            self.bitis = x + GELE_MS;
            let ad = self.ad(i);
            self.olay(format!("{ad} {}-{} attı: gele", z[0], z[1]));
            return;
        }
        self.faz = Faz::Oyna;
        self.bitis = x + if self.bot_mu(i) { BOT_PUL_MS } else { OYNA_MS };
    }

    /// Tek adım. El bittiyse ödemeleri döndürür.
    fn adim(&mut self, a: Adim, x: i64) -> Vec<Odeme> {
        let i = self.sira;
        if self.tahta.oynat(i, a) {
            let (ben, o) = (self.ad(i), self.ad(1 - i));
            self.olay(format!("{ben}, {o} oyuncusunun pulunu kırdı"));
        }
        self.kalan_zar = eksilt(&self.kalan_zar, a.zar);
        self.hamleler.push((a.nerden, a.nereye));
        if self.tahta.toplanan[i] == 15 {
            let mars = self.tahta.toplanan[1 - i] == 0;
            return self.el_bitti(i, mars, false, x);
        }
        if self.tahta.yasal(i, &self.kalan_zar).is_empty() {
            self.faz = Faz::Onay;
            self.bitis = x + if self.bot_mu(i) { 0 } else { ONAY_MS };
        } else if self.bot_mu(i) {
            self.bitis = x + BOT_PUL_MS;
        }
        vec![]
    }

    /// Süresi dolan insanın ya da bilgisayarın yerine oynar. `hepsi`: kalan bütün pullar birden.
    fn oto_oyna(&mut self, hepsi: bool, x: i64) -> Vec<Odeme> {
        loop {
            if self.plan.is_empty() {
                self.plan = self
                    .tahta
                    .sec(self.sira, &self.kalan_zar)
                    .iter()
                    .map(|a| (a.nerden, a.zar))
                    .collect();
            }
            let a = (!self.plan.is_empty())
                .then(|| self.plan.remove(0))
                .and_then(|(n, z)| self.tahta.gider(self.sira, n, z));
            let Some(a) = a else {
                self.faz = Faz::Onay;
                self.bitis = x;
                return vec![];
            };
            let o = self.adim(a, x);
            if !hepsi || self.asama != Asama::Oyun || self.faz != Faz::Oyna {
                return o;
            }
        }
    }

    fn el_bitti(&mut self, i: usize, mars: bool, hukmen: bool, x: i64) -> Vec<Odeme> {
        let puan = if mars { 2 } else { 1 };
        self.skor[i] = (self.skor[i] + puan).min(self.hedef);
        if hukmen {
            self.skor[i] = self.hedef;
        }
        let mac = self.skor[i] >= self.hedef;
        self.baslayan = Some(i);
        self.basi = None;
        self.plan.clear();
        self.kalan_zar.clear();
        let ad = self.ad(i);
        let kazanc = if mac { self.giris * 2 } else { 0 };
        self.sonuc = Some(ElSonucu {
            kazanan: i,
            mars,
            hukmen,
            mac,
            kazanc,
        });
        let m = if mars { " marsla" } else { "" };
        if !mac {
            self.asama = Asama::Ara;
            self.bitis = x + ARA_MS;
            self.olay(format!(
                "{ad} eli{m} aldı: {} - {}",
                self.skor[0], self.skor[1]
            ));
            return vec![];
        }
        self.asama = Asama::Bitti;
        self.bitis = 0;
        self.galibiyet[i] += 1;
        self.hazir = [self.bot_mu(0), self.bot_mu(1)];
        self.olay(if kazanc > 0 {
            format!("👑 {ad} oyunu{m} kazandı (+{} altın)", binlik(kazanc))
        } else {
            format!("👑 {ad} oyunu{m} kazandı")
        });
        let mut odeme = vec![];
        for j in 0..2 {
            let Some(k) = self.insan(j).map(String::from) else {
                continue;
            };
            if !self.odedi[j] {
                continue;
            }
            if j == i {
                if kazanc > 0 {
                    odeme.push(Odeme::yeni(&k, kazanc, "Tavla kazancı"));
                }
                odeme.push(Odeme::sonuc(&k, "tavla", self.giris, Bitis::Kazandi));
            } else {
                odeme.push(Odeme::sonuc(&k, "tavla", -self.giris, Bitis::Kaybetti));
            }
        }
        self.odedi = [false; 2];
        odeme
    }

    fn bilgisayar_otur(&mut self) {
        let Some(j) = self.koltuklar.iter().position(|k| k.is_none()) else {
            return;
        };
        let ad = BOT_ADLARI[zar(BOT_ADLARI.len() as u32) as usize];
        self.koltuklar[j] = Some(Koltuk::bot(ad));
    }
}

impl Oyun for Masa {
    fn koltuklar(&self) -> &[Option<Koltuk>] {
        &self.koltuklar
    }
    fn koltuklar_mut(&mut self) -> &mut [Option<Koltuk>] {
        &mut self.koltuklar
    }
    fn sahip(&self) -> &str {
        &self.sahip
    }
    fn bekleyen(&self) -> Option<Bekleyen> {
        (self.asama == Asama::Oyun && matches!(self.faz, Faz::Zar | Faz::Oyna))
            .then_some(Bekleyen::Sira(self.sira))
    }

    fn otur(&mut self, ben: &Kullanici, yer: Option<usize>, bakiye: i64, t: i64) -> Sonucu {
        if koltugu(&self.koltuklar, &ben.id).is_some() {
            return Ok(vec![]);
        }
        if self.suren() {
            return Err("Oyun sürüyor; bitince oturabilirsin");
        }
        if bakiye < self.giris {
            return Err("Altının bu masanın girişine yetmiyor");
        }
        // Oyun yokken bilgisayarın yerine de oturulur.
        let uygun = |k: &Option<Koltuk>| k.as_ref().is_none_or(|k| k.bot);
        let i = match yer {
            Some(i) if i < 2 && uygun(&self.koltuklar[i]) => i,
            Some(_) => return Err("Bu koltuk dolu"),
            None => self
                .koltuklar
                .iter()
                .position(|k| k.is_none())
                .or_else(|| self.koltuklar.iter().position(uygun))
                .ok_or("Masa dolu")?,
        };
        self.koltuklar[i] = Some(Koltuk::insan(ben, t));
        self.galibiyet = [0; 2];
        self.baslayan = None;
        self.olay(format!("{} masaya oturdu", ben.ad));
        self.bekle(t);
        Ok(vec![])
    }

    fn kalk(&mut self, kim: &str, t: i64) -> Vec<Odeme> {
        let Some(i) = koltugu(&self.koltuklar, kim) else {
            return vec![];
        };
        let ad = self.ad(i);
        let mut odeme = vec![];
        if self.suren() {
            odeme = self.el_bitti(1 - i, false, true, t);
            self.olay(format!("{ad} oyunu bıraktı"));
        } else {
            self.olay(format!("{ad} masadan kalktı"));
        }
        self.koltuklar[i] = None;
        self.galibiyet = [0; 2];
        self.baslayan = None;
        if self.sahip == kim {
            if let Some(k) = self.insan(1 - i).map(String::from) {
                self.sahip = k;
            }
        }
        if self.asama == Asama::Bekliyor {
            self.bekle(t);
        }
        odeme
    }

    fn ertele(&mut self, ms: i64) {
        if self.bitis > 0 {
            self.bitis += ms;
        }
    }

    fn dagit(&mut self) -> Vec<Odeme> {
        if !self.suren() || self.giris == 0 {
            return vec![];
        }
        (0..2)
            .filter(|&i| self.odedi[i])
            .filter_map(|i| self.insan(i))
            .map(|k| Odeme::yeni(k, self.giris, IADE))
            .collect()
    }

    fn zaman(&mut self, t: i64, bakiye: &dyn Fn(&str) -> i64) -> Vec<Odeme> {
        let mut odeme = vec![];
        for _ in 0..64 {
            let x = self.bitis;
            if x == 0 || t < x {
                break;
            }
            let bot = self.bot_mu(self.sira);
            match (self.asama, self.faz) {
                (Asama::Bekliyor, _) => odeme.extend(self.mac_baslat(x, bakiye)),
                (Asama::Ara, _) => self.el_baslat(x),
                (Asama::Bitti, _) => break,
                (Asama::Oyun, Faz::Acilis) => self.sira_ver(self.sira, x),
                (Asama::Oyun, Faz::Zar) => {
                    self.zar_at(x);
                    if !bot && self.faz == Faz::Oyna {
                        self.bitis = x + GEC_OYNA_MS;
                    }
                }
                (Asama::Oyun, Faz::Oyna) => odeme.extend(self.oto_oyna(!bot, x)),
                (Asama::Oyun, Faz::Onay | Faz::Gele) => self.sira_ver(1 - self.sira, x),
            }
        }
        odeme
    }

    fn hamle(&mut self, kim: &str, e: &Value, bakiye: i64, t: i64) -> Sonucu {
        let i = koltugu(&self.koltuklar, kim).ok_or("Önce masaya otur")?;
        let eylem = e["eylem"].as_str().unwrap_or("");
        match eylem {
            "bot_ekle" => {
                if self.asama != Asama::Bekliyor || self.dolu() {
                    return Err("Masada boş yer yok");
                }
                self.bilgisayar_otur();
                self.bitis = t + 600;
                return Ok(vec![]);
            }
            "basla" => {
                if self.asama != Asama::Bekliyor || !self.dolu() {
                    return Err("Rakip bekleniyor");
                }
                self.bitis = t;
                return Ok(vec![]);
            }
            "tekrar" => {
                if self.asama != Asama::Bitti || !self.dolu() {
                    return Err("Rakip masadan kalkmış");
                }
                if bakiye < self.giris {
                    return Err("Altının bu masanın girişine yetmiyor");
                }
                self.hazir[i] = true;
                if self.hazir == [true; 2] {
                    self.bekle(t);
                    self.bitis = t;
                }
                return Ok(vec![]);
            }
            // Rakip kalktıktan sonra yeni rakip aramak için.
            "yeni_rakip" => {
                if self.asama != Asama::Bitti {
                    return Err("Oyun sürüyor");
                }
                if self.bot_mu(1 - i) {
                    self.koltuklar[1 - i] = None;
                }
                if self.dolu() {
                    return Err("Rakibin hâlâ masada");
                }
                self.baslayan = None;
                self.bekle(t);
                return Ok(vec![]);
            }
            _ => {}
        }
        if self.asama != Asama::Oyun {
            return Err("Oyun başlamadı");
        }
        if self.sira != i {
            return Err("Sıra sende değil");
        }
        match (eylem, self.faz) {
            ("zar", Faz::Zar) => self.zar_at(t),
            ("oyna", Faz::Oyna) => {
                let nerden = e["nerden"].as_u64().ok_or("Pul seçilmedi")? as u8;
                let nereye = e["nereye"].as_u64().ok_or("Yer seçilmedi")? as u8;
                let (_, _, zarlar) = self
                    .tahta
                    .gidisler(i, &self.kalan_zar)
                    .into_iter()
                    .find(|g| g.0 == nerden && g.1 == nereye)
                    .ok_or("Bu pul oraya gidemez")?;
                let mut p = nerden;
                let mut odeme = vec![];
                for z in zarlar {
                    let a = self.tahta.gider(i, p, z).ok_or("Bu pul oraya gidemez")?;
                    p = a.nereye;
                    odeme.extend(self.adim(a, t));
                }
                return Ok(odeme);
            }
            ("geri_al", Faz::Oyna | Faz::Onay) => {
                let b = self.basi.clone().filter(|_| !self.hamleler.is_empty());
                self.tahta = b.ok_or("Geri alınacak hamle yok")?;
                let z = self.zar;
                self.kalan_zar = if z[0] == z[1] {
                    vec![z[0]; 4]
                } else {
                    z.to_vec()
                };
                self.hamleler.clear();
                // Süre baştan verilmez, yoksa geri ala ala oyun uzatılır.
                if self.faz == Faz::Onay {
                    self.bitis = t + OYNA_MS / 2;
                }
                self.faz = Faz::Oyna;
            }
            ("tamam", Faz::Onay) => self.sira_ver(1 - i, t),
            ("zar", _) => return Err("Zar zaten atıldı"),
            _ => return Err("Bu hamle şimdi yapılamaz"),
        }
        Ok(vec![])
    }

    fn gorunum(&self, ben: Option<&str>, t: i64) -> Value {
        let me = ben.and_then(|b| koltugu(&self.koltuklar, b));
        let oyunda = self.asama == Asama::Oyun;
        let siram = oyunda && me == Some(self.sira);
        let gidis = if siram && self.faz == Faz::Oyna {
            self.tahta.gidisler(self.sira, &self.kalan_zar)
        } else {
            vec![]
        };
        json!({
            "asama": self.asama, "faz": self.faz, "giris": self.giris, "hedef": self.hedef,
            "ben": me, "sira": self.sira, "el_no": self.el_no, "skor": self.skor,
            "kapi": self.tahta.kapi, "kirik": self.tahta.kirik, "toplanan": self.tahta.toplanan,
            "uzaklik": [self.tahta.uzaklik(0), self.tahta.uzaklik(1)],
            "zar": self.zar, "kalan_zar": self.kalan_zar,
            "hamleler": self.hamleler,
            "gidis": gidis.iter().map(|g| json!([g.0, g.1])).collect::<Vec<_>>(),
            "geri_al": siram && matches!(self.faz, Faz::Oyna | Faz::Onay) && !self.hamleler.is_empty(),
            "kalan": if self.bitis > 0 { (self.bitis - t).max(0) } else { -1 },
            "sure": match self.faz { Faz::Zar => ZAR_MS, Faz::Oyna => OYNA_MS, _ => ONAY_MS },
            "oyuncular": self.koltuklar.iter().map(|k| k.as_ref().map(|k| k.json(ben))).collect::<Vec<_>>(),
            "koltuklar": koltuk_json(&self.koltuklar, ben),
            "galibiyet": self.galibiyet, "hazir": self.hazir,
            "sonuc": self.sonuc.as_ref().map(|s| json!({
                "kazanan": s.kazanan, "mars": s.mars, "hukmen": s.hukmen, "mac": s.mac, "kazanc": s.kazanc })),
            "olaylar": self.olaylar.iter().rev().take(6).collect::<Vec<_>>(),
            "bot_var": self.koltuklar.iter().flatten().any(|k| k.bot),
            "bos_var": !self.dolu(),
        })
    }

    fn ozet(&self) -> Value {
        let sayi = if self.hedef == 1 {
            "Tek el".to_string()
        } else {
            format!("{} kadar", yonelme(&self.hedef.to_string()))
        };
        let alt = if self.giris > 0 {
            format!("{sayi} · giriş {} altın", binlik(self.giris))
        } else {
            format!("{sayi} · altınsız")
        };
        let durum = match self.asama {
            Asama::Bekliyor => "Rakip bekleniyor".to_string(),
            Asama::Oyun | Asama::Ara if self.hedef == 1 => "Oynanıyor".into(),
            Asama::Oyun | Asama::Ara => {
                format!("Oynanıyor · {} - {}", self.skor[0], self.skor[1])
            }
            Asama::Bitti => "Oyun bitti".into(),
        };
        json!({ "alt": alt, "durum": durum, "oynaniyor": self.suren() })
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn kisi(id: &str) -> Kullanici {
        Kullanici {
            id: id.into(),
            ad: id.to_uppercase(),
            avatar: None,
        }
    }
    fn ikili(giris: i64, hedef: u8) -> Masa {
        let mut m = Masa::yeni("a", &json!({"giris": giris, "hedef": hedef}), 0).unwrap();
        m.otur(&kisi("a"), Some(0), 1000, 1).unwrap();
        assert_eq!(m.bitis, 0);
        m.otur(&kisi("b"), None, 1000, 1).unwrap();
        m
    }

    #[test]
    fn ikinci_oturunca_kendiliginden_baslar() {
        let mut m = ikili(100, 3);
        assert!(m.zaman(1000, &|_| 1000).is_empty());
        let o = m.zaman(1 + BASLA_MS, &|_| 1000);
        assert_eq!(
            o,
            [
                Odeme::yeni("a", -100, "Tavla girişi"),
                Odeme::yeni("b", -100, "Tavla girişi")
            ]
        );
        assert_eq!((m.asama, m.faz), (Asama::Oyun, Faz::Acilis));
        assert_ne!(m.zar[0], m.zar[1]);
        assert_eq!(m.sira, usize::from(m.zar[1] > m.zar[0]));
        // Sunucu dağıtırsa girişler döner.
        assert_eq!(m.dagit().len(), 2);
    }

    #[test]
    fn oyna_geri_al_tamam() {
        let mut m = ikili(0, 1);
        m.zaman(1 + BASLA_MS + ACILIS_MS, &|_| 0);
        let (i, t) = (m.sira, 20_000);
        let k = ["a", "b"];
        assert_eq!(m.faz, Faz::Zar);
        assert!(m.hamle(k[1 - i], &json!({"eylem": "zar"}), 0, t).is_err());
        m.zar_isle([3, 1], t);
        m.hamle(
            k[i],
            &json!({"eylem": "oyna", "nerden": 8, "nereye": 5}),
            0,
            t,
        )
        .unwrap();
        assert_eq!(m.kalan_zar, [1]);
        assert!(m
            .hamle(
                k[i],
                &json!({"eylem": "oyna", "nerden": 13, "nereye": 10}),
                0,
                t
            )
            .is_err());
        m.hamle(
            k[i],
            &json!({"eylem": "oyna", "nerden": 6, "nereye": 5}),
            0,
            t,
        )
        .unwrap();
        assert_eq!(m.faz, Faz::Onay);
        m.hamle(k[i], &json!({"eylem": "geri_al"}), 0, t).unwrap();
        assert_eq!((m.faz, m.kalan_zar.as_slice()), (Faz::Oyna, &[3, 1][..]));
        assert_eq!(m.tahta, Tahta::dizilis());
        // Aynı pulla iki zar birden.
        m.hamle(
            k[i],
            &json!({"eylem": "oyna", "nerden": 24, "nereye": 20}),
            0,
            t,
        )
        .unwrap();
        m.hamle(k[i], &json!({"eylem": "tamam"}), 0, t).unwrap();
        assert_eq!((m.sira, m.faz), (1 - i, Faz::Zar));
    }

    #[test]
    fn kalkan_kaybeder_rakip_girisleri_alir() {
        let mut m = ikili(100, 5);
        m.zaman(1 + BASLA_MS, &|_| 1000);
        let o = m.kalk("a", 9_000);
        assert!(o.contains(&Odeme::yeni("b", 200, "Tavla kazancı")));
        assert!(o.contains(&Odeme::sonuc("a", "tavla", -100, Bitis::Kaybetti)));
        assert_eq!((m.asama, m.sahip.as_str()), (Asama::Bitti, "b"));
        assert!(m
            .hamle("b", &json!({"eylem": "tekrar"}), 900, 9_000)
            .is_err());
        m.hamle("b", &json!({"eylem": "yeni_rakip"}), 900, 9_000)
            .unwrap();
        assert_eq!(m.asama, Asama::Bekliyor);
    }

    /// Kimse dokunmasa da maç biter; altın ne artar ne eksilir; yeniden oynamak iki tarafın da onayını ister.
    #[test]
    fn mac_kendiliginden_biter() {
        for hedef in HEDEFLER {
            let mut m = ikili(100, hedef);
            let mut toplam = 0;
            let mut t = 0;
            while m.asama != Asama::Bitti {
                t += 1_000;
                assert!(t < 60 * 3_600_000);
                toplam += m.zaman(t, &|_| 1000).iter().map(|o| o.miktar).sum::<i64>();
            }
            assert_eq!(toplam, 0);
            let k = m.sonuc.clone().unwrap().kazanan;
            assert_eq!(m.skor[k], hedef);
            assert!(m.skor[1 - k] < hedef);
            m.hamle("a", &json!({"eylem": "tekrar"}), 900, t).unwrap();
            assert_eq!(m.asama, Asama::Bitti);
            m.hamle("b", &json!({"eylem": "tekrar"}), 900, t).unwrap();
            m.zaman(t, &|_| 900);
            assert_eq!((m.asama, m.faz, m.sira), (Asama::Oyun, Faz::Zar, k));
        }
    }

    #[test]
    fn bilgisayara_karsi() {
        let mut m = Masa::yeni("a", &json!({"giris": 0, "hedef": 1}), 0).unwrap();
        m.otur(&kisi("a"), None, 0, 1).unwrap();
        m.hamle("a", &json!({"eylem": "bot_ekle"}), 0, 1).unwrap();
        let mut t = 0;
        while m.asama != Asama::Bitti {
            t += 700;
            m.zaman(t, &|_| 0);
        }
        // Bilgisayar her zaman yeniden oynamaya hazırdır; yerine arkadaş da oturabilir.
        assert_eq!(m.hazir, [false, true]);
        m.otur(&kisi("b"), None, 0, t).unwrap();
        assert!(!m.bot_mu(1) && m.asama == Asama::Bekliyor);
    }
}
