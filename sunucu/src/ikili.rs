// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Satranç ve dama masası: iki kişi ya da bilgisayara karşı. Kurallar `satranc.rs` ve `dama.rs`'te, bilgisayar `tahta_ara.rs`'te.
//!
//! - Her oyuncunun kendi süresi vardır, yalnız sırası gelince akar; süresi biten kaybeder.
//! - Giriş oyun başında iki taraftan alınır, kazanan ikisini de alır, berabere kalınca geri döner. Bilgisayara karşı oyun
//!   her zaman altınsızdır (kolay seviyeyi yenerek altın kazanılmasın) ve hamle geri alınabilir.
//! - Renkler her oyunda yer değiştirir; beyazı (fildişi) ilk oyunda kura belirler.

use crate::dama;
use crate::db::Kullanici;
use crate::istatistik::Bitis;
use crate::okey::{BOT_ADLARI, GIRISLER};
use crate::salon::zar;
use crate::salon_oda::{koltugu, koltuk_json, Bekleyen, Koltuk, Odeme, Oyun, Sonucu, IADE};
use crate::satranc;
use crate::tahta_ara::{sec, Kural};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const SURELER: [i64; 4] = [5, 10, 20, 60];
const BASLA_MS: i64 = 5_000;
const BOT_MS: i64 = 900;
/// İki beraberlik teklifi arasında geçmesi gereken yarım hamle.
const TEKLIF_ARA: usize = 8;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tur {
    Satranc,
    Dama,
}

impl Tur {
    fn ad(self) -> &'static str {
        match self {
            Tur::Satranc => "satranc",
            Tur::Dama => "dama",
        }
    }
    fn nedenler(self) -> [&'static str; 3] {
        match self {
            Tur::Satranc => ["Satranç girişi", "Satranç kazancı", "Satranç beraberliği"],
            Tur::Dama => ["Dama girişi", "Dama kazancı", "Dama beraberliği"],
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tahta {
    Satranc(satranc::Tahta),
    Dama(dama::Tahta),
}

/// Bir hamle: kareler, alınan taşların yeri, terfi (satranç: 2-5).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Hamle {
    pub yol: Vec<u8>,
    pub alinan: Vec<u8>,
    pub terfi: u8,
}

impl Tahta {
    fn yeni(t: Tur) -> Tahta {
        match t {
            Tur::Satranc => {
                Tahta::Satranc(satranc::Tahta::oku(satranc::BAS).expect("ilk diziliş geçerli"))
            }
            Tur::Dama => Tahta::Dama(dama::Tahta::dizilis()),
        }
    }
    fn beyazda(&self) -> bool {
        match self {
            Tahta::Satranc(t) => t.beyazda,
            Tahta::Dama(t) => t.beyazda,
        }
    }
    fn yasal(&self) -> Vec<Hamle> {
        match self {
            Tahta::Satranc(t) => t.yasal().iter().map(|h| satranc_hamlesi(t, h)).collect(),
            Tahta::Dama(t) => t.yasal().into_iter().map(dama_hamlesi).collect(),
        }
    }
    /// Hamle yasalsa oynar: (hamle, yazılışı).
    fn oyna(&mut self, yol: &[u8], terfi: u8) -> Option<(Hamle, String)> {
        match self {
            Tahta::Satranc(t) => {
                let h = t
                    .yasal()
                    .into_iter()
                    .find(|h| yol == [h.n, h.v] && h.t == terfi)?;
                let s = (satranc_hamlesi(t, &h), t.yaz(&h));
                *t = t.oyna(&h);
                Some(s)
            }
            Tahta::Dama(t) => {
                let h = t.yasal().into_iter().find(|h| h.yol == yol)?;
                let y = t.yaz(&h);
                *t = t.oyna(&h);
                Some((dama_hamlesi(h), y))
            }
        }
    }
    fn sec(&self, seviye: u8, gorulen: &[u64]) -> Option<Hamle> {
        match self {
            Tahta::Satranc(t) => sec(t, seviye, gorulen).map(|h| satranc_hamlesi(t, &h)),
            Tahta::Dama(t) => sec(t, seviye, gorulen).map(dama_hamlesi),
        }
    }
    fn imza(&self) -> u64 {
        match self {
            Tahta::Satranc(t) => t.imza(),
            Tahta::Dama(t) => t.imza(),
        }
    }
    fn deger(&self) -> i32 {
        match self {
            Tahta::Satranc(t) => t.deger(),
            Tahta::Dama(t) => t.deger(),
        }
    }
    fn harfler(&self) -> String {
        match self {
            Tahta::Satranc(t) => t.harfler(),
            Tahta::Dama(t) => t.harfler(),
        }
    }
    fn sah(&self) -> Option<u8> {
        match self {
            Tahta::Satranc(t) => t.sah(),
            Tahta::Dama(_) => None,
        }
    }
    /// Oyun bu konumda bittiyse: (sırası gelen kaybetti mi, neden).
    fn bitti(&self) -> Option<(bool, &'static str)> {
        match self {
            Tahta::Satranc(t) => {
                if t.yasal().is_empty() {
                    let mat = t.sah().is_some();
                    return Some((mat, if mat { "mat" } else { "pat" }));
                }
                t.berabere()
                    .then(|| (false, if t.elli_hamle() { "elli" } else { "malzeme" }))
            }
            Tahta::Dama(t) => {
                if t.yasal().is_empty() {
                    let kac = if t.beyazda { 'M' } else { 'm' };
                    let dama = if t.beyazda { 'D' } else { 'd' };
                    let var = t.harfler().contains([kac, dama]);
                    return Some((true, if var { "kapandi" } else { "tukendi" }));
                }
                t.berabere().then(|| {
                    (
                        false,
                        if t.tek_tasa_kaldi() {
                            "teketek"
                        } else {
                            "sessiz"
                        },
                    )
                })
            }
        }
    }
    /// Rakibin süresi bitince bu taraf kazanabilir mi (satrançta mat edecek taşı yoksa berabere).
    fn kazanabilir(&self, beyaz: bool) -> bool {
        match self {
            Tahta::Satranc(t) => t.matlayabilir(beyaz),
            Tahta::Dama(_) => true,
        }
    }
}

fn satranc_hamlesi(t: &satranc::Tahta, h: &satranc::Hamle) -> Hamle {
    Hamle {
        yol: vec![h.n, h.v],
        alinan: t.alinan(h).into_iter().collect(),
        terfi: h.t,
    }
}
fn dama_hamlesi(h: dama::Hamle) -> Hamle {
    Hamle {
        yol: h.yol,
        alinan: h.alinan,
        terfi: 0,
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Asama {
    Bekliyor,
    Oyun,
    Bitti,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OyunSonu {
    /// Yoksa berabere.
    pub kazanan: Option<usize>,
    pub neden: String,
    pub kazanc: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Masa {
    pub sahip: String,
    pub koltuklar: Vec<Option<Koltuk>>,
    pub tur: Tur,
    pub giris: i64,
    pub dakika: i64,
    /// Bilgisayarın gücü: 0 kolay, 1 orta, 2 zor.
    pub seviye: u8,
    pub asama: Asama,
    pub tahta: Tahta,
    /// Beyaz oynayan koltuk.
    pub beyaz: usize,
    pub hamleler: Vec<Hamle>,
    pub notlar: Vec<String>,
    /// Bu oyunda geçen konumlar (taş alınınca ve piyon oynanınca eskileri düşer).
    gorulen: Vec<u64>,
    /// Sıra başında kalan süreler, koltuk sırasıyla.
    saat: [i64; 2],
    pub bitis: i64,
    pub teklif: Option<usize>,
    /// Koltukların son beraberlik teklifindeki hamle sayısı.
    son_teklif: [Option<usize>; 2],
    geri_aldi: bool,
    pub sonuc: Option<OyunSonu>,
    pub hazir: [bool; 2],
    pub odedi: [bool; 2],
    pub galibiyet: [u32; 2],
    pub olaylar: Vec<String>,
}

impl Masa {
    pub fn yeni(tur: Tur, sahip: &str, ayar: &Value) -> Result<Masa, &'static str> {
        let giris = ayar["giris"].as_i64().unwrap_or(0);
        if !GIRISLER.contains(&giris) {
            return Err("Geçersiz masa girişi");
        }
        let dakika = ayar["dakika"].as_i64().unwrap_or(10);
        if !SURELER.contains(&dakika) {
            return Err("Geçersiz süre");
        }
        Ok(Masa {
            sahip: sahip.into(),
            koltuklar: vec![None; 2],
            tur,
            giris,
            dakika,
            seviye: ayar["seviye"].as_u64().unwrap_or(1).min(2) as u8,
            asama: Asama::Bekliyor,
            tahta: Tahta::yeni(tur),
            beyaz: 0,
            hamleler: vec![],
            notlar: vec![],
            gorulen: vec![],
            saat: [dakika * 60_000; 2],
            bitis: 0,
            teklif: None,
            son_teklif: [None; 2],
            geri_aldi: false,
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
    fn botlu(&self) -> bool {
        self.bot_mu(0) || self.bot_mu(1)
    }
    fn insan(&self, i: usize) -> Option<&str> {
        self.koltuklar[i].as_ref()?.kullanici.as_deref()
    }
    fn dolu(&self) -> bool {
        self.koltuklar.iter().all(Option::is_some)
    }
    fn ucret(&self) -> i64 {
        if self.botlu() {
            0
        } else {
            self.giris
        }
    }
    /// Hamle sırası gelen koltuk.
    pub fn sira(&self) -> usize {
        if self.tahta.beyazda() {
            self.beyaz
        } else {
            1 - self.beyaz
        }
    }

    fn bekle(&mut self, t: i64) {
        self.asama = Asama::Bekliyor;
        self.sonuc = None;
        self.hazir = [false; 2];
        self.sifirla();
        self.bitis = if self.dolu() { t + BASLA_MS } else { 0 };
    }

    fn sifirla(&mut self) {
        self.tahta = Tahta::yeni(self.tur);
        self.hamleler.clear();
        self.notlar.clear();
        self.gorulen = vec![self.tahta.imza()];
        self.saat = [self.dakika * 60_000; 2];
        self.teklif = None;
        self.son_teklif = [None; 2];
        self.geri_aldi = false;
    }

    fn basla(&mut self, x: i64, bakiye: &dyn Fn(&str) -> i64) -> Vec<Odeme> {
        let ucret = self.ucret();
        for i in 0..2 {
            if self.insan(i).is_some_and(|k| bakiye(k) < ucret) {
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
                if ucret > 0 {
                    odeme.push(Odeme::yeni(&k, -ucret, self.tur.nedenler()[0]));
                }
            }
        }
        self.sifirla();
        self.sonuc = None;
        self.hazir = [false; 2];
        self.asama = Asama::Oyun;
        self.sira_ver(x);
        let ad = self.ad(self.beyaz);
        self.olay(format!("Oyun başladı: fildişi {ad}"));
        odeme
    }

    /// Sıradakinin saati akmaya başlar (bilgisayarın saati işlemez).
    fn sira_ver(&mut self, x: i64) {
        let i = self.sira();
        self.bitis = x + if self.bot_mu(i) {
            BOT_MS + zar(700) as i64
        } else {
            self.saat[i]
        };
    }

    fn oyna(&mut self, yol: &[u8], terfi: u8, x: i64) -> Sonucu {
        let i = self.sira();
        let (h, yazi) = self.tahta.oyna(yol, terfi).ok_or("Bu hamle yapılamaz")?;
        if !self.bot_mu(i) {
            self.saat[i] = (self.bitis - x).max(0);
        }
        self.hamleler.push(h);
        self.notlar.push(yazi);
        // Teklife cevap vermeden oynamak, istememektir.
        if self.teklif.is_some_and(|k| k != i) {
            self.teklif = None;
        }
        let z = self.tahta.imza();
        self.gorulen.push(z);
        if let Some((kaybetti, neden)) = self.tahta.bitti() {
            return Ok(self.bitir(kaybetti.then_some(i), neden));
        }
        if self.gorulen.iter().filter(|g| **g == z).count() >= 3 {
            return Ok(self.bitir(None, "tekrar"));
        }
        self.sira_ver(x);
        Ok(vec![])
    }

    fn bitir(&mut self, kazanan: Option<usize>, neden: &str) -> Vec<Odeme> {
        self.asama = Asama::Bitti;
        self.bitis = 0;
        self.teklif = None;
        self.hazir = [self.bot_mu(0), self.bot_mu(1)];
        let ucret = self.ucret();
        let [_, kazandi, berabere] = self.tur.nedenler();
        let mut odeme = vec![];
        for j in 0..2 {
            let Some(k) = self.insan(j).map(String::from).filter(|_| self.odedi[j]) else {
                continue;
            };
            let (gelen, neden, net, b) = match kazanan {
                None => (ucret, berabere, 0, Bitis::Berabere),
                Some(i) if i == j => (ucret * 2, kazandi, ucret, Bitis::Kazandi),
                _ => (0, "", -ucret, Bitis::Kaybetti),
            };
            if gelen > 0 {
                odeme.push(Odeme::yeni(&k, gelen, neden));
            }
            // Hamle geri alınan alıştırma oyunu istatistiğe girmez.
            if !self.geri_aldi {
                odeme.push(Odeme::sonuc(&k, self.tur.ad(), net, b));
            }
        }
        if let Some(i) = kazanan {
            self.galibiyet[i] += 1;
        }
        self.olay(match kazanan {
            Some(i) => format!("👑 {} kazandı", self.ad(i)),
            None => "Oyun berabere bitti".into(),
        });
        self.sonuc = Some(OyunSonu {
            kazanan,
            neden: neden.into(),
            kazanc: if kazanan.is_some() { ucret * 2 } else { 0 },
        });
        self.odedi = [false; 2];
        odeme
    }

    /// Bilgisayara karşı: oyuncunun son hamlesinden öncesine döner.
    fn geri_al(&mut self, i: usize, x: i64) -> Sonucu {
        let benim = |n: usize| (n % 2 == 0) == (self.beyaz == i);
        let n = (0..self.hamleler.len())
            .rev()
            .find(|n| benim(*n))
            .ok_or("Geri alınacak hamlen yok")?;
        let l: Vec<Hamle> = self.hamleler.drain(..).take(n).collect();
        let saat = self.saat;
        self.sifirla();
        self.saat = saat;
        for h in l {
            if let Some((h, yazi)) = self.tahta.oyna(&h.yol, h.terfi) {
                self.hamleler.push(h);
                self.notlar.push(yazi);
                self.gorulen.push(self.tahta.imza());
            }
        }
        self.geri_aldi = true;
        self.sira_ver(x);
        Ok(vec![])
    }

    fn oyun_hamlesi(&mut self, i: usize, eylem: &str, e: &Value, t: i64) -> Sonucu {
        match eylem {
            "oyna" => {
                if self.sira() != i {
                    return Err("Sıra sende değil");
                }
                let yol: Vec<u8> = e["yol"]
                    .as_array()
                    .ok_or("Kare seçilmedi")?
                    .iter()
                    .filter_map(|x| x.as_u64().and_then(|x| u8::try_from(x).ok()))
                    .collect();
                let terfi = e["terfi"].as_u64().unwrap_or(0).min(9) as u8;
                self.oyna(&yol, terfi, t)
            }
            "pes" => Ok(self.bitir(Some(1 - i), "pes")),
            "berabere" => {
                let n = self.hamleler.len();
                if self.teklif == Some(1 - i) {
                    return Ok(self.bitir(None, "anlasma"));
                }
                if self.son_teklif[i].is_some_and(|s| n < s + TEKLIF_ARA) {
                    return Err("Az önce teklif ettin, birkaç hamle sonra yine edebilirsin");
                }
                self.son_teklif[i] = Some(n);
                if self.bot_mu(1 - i) {
                    // Bilgisayar ancak uzamış ve denk oyunda kabul eder.
                    if n >= 60 && self.tahta.deger().abs() < 60 {
                        return Ok(self.bitir(None, "anlasma"));
                    }
                    return Err("Bilgisayar beraberliği kabul etmedi");
                }
                self.teklif = Some(i);
                let ad = self.ad(i);
                self.olay(format!("{ad} beraberlik teklif etti"));
                Ok(vec![])
            }
            "ret" => {
                if self.teklif != Some(1 - i) {
                    return Err("Bekleyen teklif yok");
                }
                self.teklif = None;
                let ad = self.ad(i);
                self.olay(format!("{ad} beraberliği kabul etmedi"));
                Ok(vec![])
            }
            "geri_al" => {
                if !self.bot_mu(1 - i) {
                    return Err("Hamle yalnız bilgisayara karşı geri alınır");
                }
                self.geri_al(i, t)
            }
            _ => Err("Bilinmeyen hamle"),
        }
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
        (self.asama == Asama::Oyun).then(|| Bekleyen::Sira(self.sira()))
    }

    fn otur(&mut self, ben: &Kullanici, yer: Option<usize>, bakiye: i64, t: i64) -> Sonucu {
        if koltugu(&self.koltuklar, &ben.id).is_some() {
            return Ok(vec![]);
        }
        if self.asama == Asama::Oyun {
            return Err("Oyun sürüyor; bitince oturabilirsin");
        }
        if bakiye < self.giris {
            return Err("Altının bu masanın girişine yetmiyor");
        }
        // Oyun yokken bilgisayarın yerine de oturulur.
        let uygun = |k: &Option<Koltuk>| k.as_ref().is_none_or(|k| k.bot);
        let l = &self.koltuklar;
        let i = match yer {
            Some(i) if i < 2 && uygun(&l[i]) => i,
            Some(_) => return Err("Bu koltuk dolu"),
            None => l
                .iter()
                .position(Option::is_none)
                .or_else(|| l.iter().position(uygun))
                .ok_or("Masa dolu")?,
        };
        self.koltuklar[i] = Some(Koltuk::insan(ben, t));
        self.galibiyet = [0; 2];
        self.beyaz = zar(2) as usize;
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
        if self.asama == Asama::Oyun {
            odeme = self.bitir(Some(1 - i), "kalkti");
            self.olay(format!("{ad} oyunu bıraktı"));
        } else {
            self.olay(format!("{ad} masadan kalktı"));
        }
        self.koltuklar[i] = None;
        self.galibiyet = [0; 2];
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
        let ucret = self.ucret();
        if self.asama != Asama::Oyun || ucret == 0 {
            return vec![];
        }
        (0..2)
            .filter(|&i| self.odedi[i])
            .filter_map(|i| self.insan(i))
            .map(|k| Odeme::yeni(k, ucret, IADE))
            .collect()
    }

    fn zaman(&mut self, t: i64, bakiye: &dyn Fn(&str) -> i64) -> Vec<Odeme> {
        let mut odeme = vec![];
        for _ in 0..8 {
            let x = self.bitis;
            if x == 0 || t < x {
                break;
            }
            match self.asama {
                Asama::Bekliyor => odeme.extend(self.basla(x, bakiye)),
                Asama::Bitti => break,
                Asama::Oyun => {
                    let i = self.sira();
                    if self.bot_mu(i) {
                        // İnsanın saati, hamleyi gördüğü andan başlar.
                        match self.tahta.sec(self.seviye, &self.gorulen) {
                            Some(h) => {
                                odeme.extend(self.oyna(&h.yol, h.terfi, t).unwrap_or_default())
                            }
                            None => odeme.extend(self.bitir(None, "pat")),
                        }
                        continue;
                    }
                    self.saat[i] = 0;
                    let kazanir = self.tahta.kazanabilir(1 - i == self.beyaz);
                    odeme.extend(self.bitir(kazanir.then_some(1 - i), "sure"));
                }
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
                if let Some(s) = e["seviye"].as_u64() {
                    self.seviye = s.min(2) as u8;
                }
                let ad = BOT_ADLARI[zar(BOT_ADLARI.len() as u32) as usize];
                self.koltuklar[1 - i] = Some(Koltuk::bot(ad));
                self.beyaz = zar(2) as usize;
                self.olay(format!("{ad} (bilgisayar) masaya oturdu"));
                self.bekle(t);
                self.bitis = t + 600;
                Ok(vec![])
            }
            "basla" => {
                if self.asama != Asama::Bekliyor || !self.dolu() {
                    return Err("Rakip bekleniyor");
                }
                self.bitis = t;
                Ok(vec![])
            }
            "tekrar" => {
                if self.asama != Asama::Bitti || !self.dolu() {
                    return Err("Rakip masadan kalkmış");
                }
                if bakiye < self.ucret() {
                    return Err("Altının bu masanın girişine yetmiyor");
                }
                if let Some(s) = e["seviye"].as_u64().filter(|_| self.botlu()) {
                    self.seviye = s.min(2) as u8;
                }
                self.hazir[i] = true;
                if self.hazir == [true; 2] {
                    self.beyaz = 1 - self.beyaz;
                    self.bekle(t);
                    self.bitis = t;
                }
                Ok(vec![])
            }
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
                self.bekle(t);
                Ok(vec![])
            }
            _ if self.asama != Asama::Oyun => Err("Oyun başlamadı"),
            _ => self.oyun_hamlesi(i, eylem, e, t),
        }
    }

    fn gorunum(&self, ben: Option<&str>, t: i64) -> Value {
        let me = ben.and_then(|b| koltugu(&self.koltuklar, b));
        let oyunda = self.asama == Asama::Oyun;
        let sira = self.sira();
        let yasal = if oyunda && me == Some(sira) {
            self.tahta.yasal()
        } else {
            vec![]
        };
        let mut saat = self.saat;
        if oyunda && !self.bot_mu(sira) {
            saat[sira] = (self.bitis - t).max(0);
        }
        json!({
            "asama": self.asama, "giris": self.ucret(), "dakika": self.dakika, "seviye": self.seviye,
            "ben": me, "sira": sira, "beyaz": self.beyaz, "tahta": self.tahta.harfler(),
            "yasal": yasal.iter().map(|h| json!({ "y": h.yol, "a": h.alinan })).collect::<Vec<_>>(),
            "son": self.hamleler.last().map(|h| json!({ "y": h.yol, "a": h.alinan })),
            "sah": self.tahta.sah(), "hamle_no": self.hamleler.len(), "notlar": self.notlar,
            "saat": saat, "teklif": self.teklif,
            "geri_al": oyunda && me.is_some_and(|i| self.bot_mu(1 - i)) && self.hamleler.len() > usize::from(me != Some(self.beyaz)),
            "kalan": if self.bitis > 0 { (self.bitis - t).max(0) } else { -1 },
            "oyuncular": koltuk_json(&self.koltuklar, ben), "koltuklar": koltuk_json(&self.koltuklar, ben),
            "galibiyet": self.galibiyet, "hazir": self.hazir, "sonuc": self.sonuc,
            "olaylar": self.olaylar.iter().rev().take(6).collect::<Vec<_>>(),
            "bot_var": self.botlu(), "bos_var": !self.dolu(),
        })
    }

    fn ozet(&self) -> Value {
        let giris = match self.ucret() {
            0 => "altınsız".to_string(),
            g => format!("giriş {g} altın"),
        };
        let durum = match self.asama {
            Asama::Bekliyor => "Rakip bekleniyor".to_string(),
            Asama::Oyun => format!("{}. hamle", self.hamleler.len() / 2 + 1),
            Asama::Bitti => "Oyun bitti".into(),
        };
        json!({ "alt": format!("{} dk · {giris}", self.dakika), "durum": durum, "oynaniyor": self.asama == Asama::Oyun })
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
    /// a beyaz, b siyah; oyun 1. anda başlamış.
    fn masa(tur: Tur, giris: i64) -> Masa {
        let mut m = Masa::yeni(tur, "a", &json!({"giris": giris, "dakika": 5})).unwrap();
        m.otur(&kisi("a"), None, 5_000, 0).unwrap();
        m.otur(&kisi("b"), None, 5_000, 0).unwrap();
        m.beyaz = 0;
        m.hamle("b", &json!({"eylem": "basla"}), 0, 1).unwrap();
        let o = m.zaman(1, &|_| 5_000);
        assert_eq!(o.len(), if giris > 0 { 2 } else { 0 });
        assert_eq!(m.asama, Asama::Oyun);
        m
    }
    fn k(s: &str) -> u8 {
        let b = s.as_bytes();
        (b'8' - b[1]) * 8 + b[0] - b'a'
    }
    fn oyna(m: &mut Masa, kim: &str, a: &str, b: &str, t: i64) -> Sonucu {
        m.hamle(kim, &json!({"eylem": "oyna", "yol": [k(a), k(b)]}), 0, t)
    }

    #[test]
    fn coban_mati_ve_odeme() {
        let mut m = masa(Tur::Satranc, 100);
        assert!(oyna(&mut m, "b", "e7", "e5", 2).is_err());
        assert!(oyna(&mut m, "a", "e2", "e5", 2).is_err());
        let mut o = vec![];
        for (kim, a, b) in [
            ("a", "e2", "e4"),
            ("b", "e7", "e5"),
            ("a", "f1", "c4"),
            ("b", "b8", "c6"),
            ("a", "d1", "h5"),
            ("b", "g8", "f6"),
            ("a", "h5", "f7"),
        ] {
            o = oyna(&mut m, kim, a, b, 1_000).unwrap();
        }
        assert_eq!(
            o,
            vec![
                Odeme::yeni("a", 200, "Satranç kazancı"),
                Odeme::sonuc("a", "satranc", 100, Bitis::Kazandi),
                Odeme::sonuc("b", "satranc", -100, Bitis::Kaybetti),
            ]
        );
        assert_eq!(m.sonuc.as_ref().unwrap().neden, "mat");
        assert_eq!(m.notlar.last().unwrap(), "Vxf7#");
        // Kayıttan okununca aynı masa; yeni oyunda renkler değişir.
        let mut m: Masa = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
        m.hamle("a", &json!({"eylem": "tekrar"}), 500, 2_000)
            .unwrap();
        m.hamle("b", &json!({"eylem": "tekrar"}), 500, 2_000)
            .unwrap();
        assert_eq!(m.zaman(2_000, &|_| 500).len(), 2);
        assert_eq!((m.beyaz, m.sira(), m.hamleler.len()), (1, 1, 0));
    }

    #[test]
    fn saat_isler() {
        let mut m = masa(Tur::Satranc, 50);
        oyna(&mut m, "a", "e2", "e4", 60_001).unwrap();
        assert_eq!(m.saat, [240_000, 300_000]);
        // Sunucu kapalıyken süre akmaz.
        m.ertele(1_000_000);
        assert!(m.zaman(1_300_000, &|_| 0).is_empty());
        let o = m.zaman(1_360_001, &|_| 0);
        assert_eq!(m.sonuc.as_ref().unwrap().neden, "sure");
        assert_eq!(o[0], Odeme::yeni("a", 100, "Satranç kazancı"));
    }

    #[test]
    fn beraberlik_ve_pes() {
        let mut m = masa(Tur::Dama, 100);
        let h = |m: &mut Masa, kim: &str, e: &str| m.hamle(kim, &json!({"eylem": e}), 0, 5);
        h(&mut m, "a", "berabere").unwrap();
        assert!(h(&mut m, "a", "berabere").is_err());
        h(&mut m, "b", "ret").unwrap();
        assert!(h(&mut m, "a", "berabere").is_err());
        h(&mut m, "b", "berabere").unwrap();
        // Karşılık olarak beraberlik istemek kabul etmektir; girişler döner.
        let o = h(&mut m, "a", "berabere").unwrap();
        assert_eq!(o[0], Odeme::yeni("a", 100, "Dama beraberliği"));
        assert_eq!(o[1], Odeme::sonuc("a", "dama", 0, Bitis::Berabere));
        assert_eq!(o.len(), 4);
        let mut m = masa(Tur::Dama, 0);
        h(&mut m, "a", "pes").unwrap();
        assert_eq!(m.sonuc.as_ref().unwrap().kazanan, Some(1));
        let mut m = masa(Tur::Dama, 100);
        assert_eq!(m.dagit().len(), 2);
        let o = m.kalk("b", 9);
        assert_eq!(o[0], Odeme::yeni("a", 200, "Dama kazancı"));
        assert!(m.koltuklar[1].is_none());
    }

    #[test]
    fn tekrar_eden_konum_berabere() {
        let mut m = masa(Tur::Satranc, 0);
        for i in 0..2 {
            for (kim, a, b) in [
                ("a", "g1", "f3"),
                ("b", "g8", "f6"),
                ("a", "f3", "g1"),
                ("b", "f6", "g8"),
            ] {
                assert_eq!(m.asama, Asama::Oyun, "{i}");
                oyna(&mut m, kim, a, b, 9).unwrap();
            }
        }
        assert_eq!(m.sonuc.as_ref().unwrap().neden, "tekrar");
    }

    #[test]
    fn bilgisayara_karsi() {
        for tur in [Tur::Satranc, Tur::Dama] {
            let mut m = Masa::yeni(tur, "a", &json!({"giris": 500, "seviye": 0})).unwrap();
            m.otur(&kisi("a"), None, 900, 0).unwrap();
            m.hamle("a", &json!({"eylem": "bot_ekle"}), 0, 0).unwrap();
            m.beyaz = 1;
            // Altınlı masada da bilgisayarla oyun altınsız.
            assert!(m.zaman(600, &|_| 900).is_empty());
            assert_eq!(m.asama, Asama::Oyun);
            m.zaman(5_000, &|_| 900);
            assert_eq!((m.hamleler.len(), m.sira()), (1, 0));
            assert_eq!(m.gorunum(Some("a"), 5_000)["geri_al"], false);
            let h = m.tahta.yasal()[0].clone();
            let e = json!({"eylem": "oyna", "yol": h.yol, "terfi": h.terfi});
            m.hamle("a", &e, 0, 6_000).unwrap();
            m.zaman(20_000, &|_| 900);
            assert_eq!(m.hamleler.len(), 3);
            m.hamle("a", &json!({"eylem": "geri_al"}), 0, 21_000)
                .unwrap();
            assert_eq!((m.hamleler.len(), m.sira(), m.notlar.len()), (1, 0, 1));
            assert!(m
                .hamle("a", &json!({"eylem": "geri_al"}), 0, 21_000)
                .is_err());
            // Baştan sona oynanır, biter; geri alınan oyun istatistiğe yazılmaz.
            let mut t = 21_000;
            let mut o = vec![];
            while m.asama == Asama::Oyun {
                assert!(m.hamleler.len() < 700);
                t += 3_000;
                if m.sira() == 0 {
                    let h = m.tahta.sec(0, &[]).unwrap();
                    let e = json!({"eylem": "oyna", "yol": h.yol, "terfi": h.terfi});
                    m.bitis = t + 60_000;
                    o = m.hamle("a", &e, 0, t).unwrap();
                } else {
                    o = m.zaman(t, &|_| 900);
                }
            }
            assert!(o.is_empty() && m.sonuc.is_some());
        }
    }
}
