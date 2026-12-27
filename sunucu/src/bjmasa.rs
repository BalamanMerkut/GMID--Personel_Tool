// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Blackjack masası: en çok 4 kişi aynı krupiyeye karşı, herkes kendi bahsiyle oynar (birbirlerine karşı değil).
//!
//! Akış: ilk bahis gelince 15 sn bahis süresi (bahsi olan herkes "Hazırım" derse beklenmez) → kartlar dağılır →
//! koltuk sırasıyla herkes 20 sn içinde kart çeker, durur ya da ikiye katlar (süre dolarsa durur) → krupiye 17'ye kadar
//! çeker → sonuç gösterilir → yeni tur. Kurallar tek kişilik Blackjack'le aynı: 3'e 2, krupiye 17'de durur.
//! Kart sayısı ve değerleri `salon.rs`'te. Bahis koymadan oturan o turu izler.

use crate::db::Kullanici;
use crate::istatistik::Bitis;
use crate::salon::{blackjack_mi, el_degeri, zar, El};
use crate::salon_oda::{koltugu, Bekleyen, Koltuk, Odeme, Oyun, Sonucu, IADE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const KOLTUK: usize = 4;
const BAHIS_MS: i64 = 15_000;
const SIRA_MS: i64 = 20_000;
/// Kartlar ekranda dağılırken ilk sıradakinin süresinden yemesin.
const DAGITMA_MS: i64 = 2_500;
const SONUC_MS: i64 = 7_000;
/// Krupiyenin çektiği her kart ekranda sırayla açılır.
const KART_MS: i64 = 700;
const EN_AZ: i64 = 10;
const EN_COK: i64 = 100_000;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Asama {
    Bahis,
    Oyun,
    Sonuc,
}

/// Bir kişinin bu turdaki bahsi ve eli. Kişi masadan kalksa da el burada kalır, sonucu ona ödenir.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Oynayan {
    pub kullanici: String,
    pub ad: String,
    pub bahis: i64,
    pub hazir: bool,
    pub kartlar: Vec<u8>,
    /// Durdu, 21 yaptı ya da battı: sırası geçti.
    pub bitti: bool,
    pub sonuc: Option<String>,
    pub odeme: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Masa {
    pub sahip: String,
    pub koltuklar: Vec<Option<Koltuk>>,
    /// Koltuğa göre bu turun elleri.
    pub eller: Vec<Option<Oynayan>>,
    pub kurpiyer: Vec<u8>,
    pub deste: Vec<u8>,
    pub asama: Asama,
    /// Aşamanın (oyunda sıranın) bittiği an; bahis aşamasında 0 = ilk bahis bekleniyor.
    pub bitis: i64,
    pub sira: usize,
    pub tur: u64,
    /// Kişinin bir önceki turdaki bahsi ("Aynı bahis" için) ve masadaki toplam kârı.
    pub onceki: BTreeMap<String, i64>,
    pub net: BTreeMap<String, i64>,
}

/// İki deste karışık: dört kişi ve krupiyeye her durumda yeter.
fn yeni_deste() -> Vec<u8> {
    let mut d: Vec<u8> = (0..104).map(|k| k % 52).collect();
    for i in (1..d.len()).rev() {
        d.swap(i, zar(i as u32 + 1) as usize);
    }
    d
}

impl Masa {
    pub fn yeni(sahip: &str, _ayar: &Value, _t: i64) -> Result<Masa, &'static str> {
        Ok(Masa {
            sahip: sahip.to_string(),
            koltuklar: vec![None; KOLTUK],
            eller: vec![None; KOLTUK],
            kurpiyer: Vec::new(),
            deste: Vec::new(),
            asama: Asama::Bahis,
            bitis: 0,
            sira: 0,
            tur: 1,
            onceki: BTreeMap::new(),
            net: BTreeMap::new(),
        })
    }

    fn cek(&mut self) -> u8 {
        self.deste.pop().unwrap_or(0)
    }

    /// Oturan herkes bahsini koyup hazır dedi.
    fn herkes_hazir(&self) -> bool {
        self.eller.iter().any(Option::is_some)
            && (0..KOLTUK).all(|i| {
                self.koltuklar[i].is_none() || self.eller[i].as_ref().is_some_and(|e| e.hazir)
            })
    }

    fn bahis_kalmadi(&mut self) {
        if self.eller.iter().all(Option::is_none) {
            self.bitis = 0;
        }
    }

    fn kartlari_dagit(&mut self, t: i64, deste: Vec<u8>) -> Vec<Odeme> {
        self.deste = deste;
        for _ in 0..2 {
            for i in 0..KOLTUK {
                if self.eller[i].is_some() {
                    let k = self.cek();
                    self.eller[i].as_mut().unwrap().kartlar.push(k);
                }
            }
            let k = self.cek();
            self.kurpiyer.push(k);
        }
        self.onceki = BTreeMap::new();
        for e in self.eller.iter_mut().flatten() {
            self.onceki.insert(e.kullanici.clone(), e.bahis);
            e.bitti = blackjack_mi(&e.kartlar);
        }
        self.asama = Asama::Oyun;
        // Krupiyede blackjack varsa kimse oynamaz.
        if blackjack_mi(&self.kurpiyer) {
            return self.bitir(t);
        }
        self.sira = 0;
        self.siradaki(t, DAGITMA_MS)
    }

    /// `sira`dan başlayarak eli bitmemiş ilk kişiye geçer; kalmadıysa krupiye oynar.
    fn siradaki(&mut self, t: i64, ek: i64) -> Vec<Odeme> {
        while self.sira < KOLTUK {
            if self.eller[self.sira].as_ref().is_some_and(|e| !e.bitti) {
                self.bitis = t + SIRA_MS + ek;
                return vec![];
            }
            self.sira += 1;
        }
        self.bitir(t)
    }

    fn bitir(&mut self, t: i64) -> Vec<Odeme> {
        // Karşısında yarışan el kalmadıysa (hepsi battı ya da blackjack yaptı) krupiye kart çekmez.
        let yarisan = self
            .eller
            .iter()
            .flatten()
            .any(|e| el_degeri(&e.kartlar) <= 21 && !blackjack_mi(&e.kartlar));
        if yarisan {
            while el_degeri(&self.kurpiyer) < 17 {
                let k = self.cek();
                self.kurpiyer.push(k);
            }
        }
        let mut odeme = Vec::new();
        for e in self.eller.iter_mut().flatten() {
            let mut el = El {
                deste: vec![],
                oyuncu: e.kartlar.clone(),
                kurpiyer: self.kurpiyer.clone(),
                bahis: e.bahis,
                sonuc: None,
                odeme: 0,
            };
            el.bitir();
            let net = el.odeme - el.bahis;
            let neden = match el.sonuc.as_deref() {
                Some("blackjack") => "Blackjack!",
                Some("berabere") => "Blackjack berabere",
                _ => "Blackjack kazandın",
            };
            if el.odeme > 0 {
                odeme.push(Odeme::yeni(&e.kullanici, el.odeme, neden));
            }
            odeme.push(Odeme::sonuc(
                &e.kullanici,
                "blackjack",
                net,
                Bitis::netten(net),
            ));
            *self.net.entry(e.kullanici.clone()).or_default() += net;
            e.bitti = true;
            e.sonuc = el.sonuc;
            e.odeme = el.odeme;
        }
        self.asama = Asama::Sonuc;
        self.bitis = t + SONUC_MS + KART_MS * (self.kurpiyer.len() as i64 - 1);
        self.sira = KOLTUK;
        odeme
    }

    fn ilerle(&mut self, t: i64, deste: &mut dyn FnMut() -> Vec<u8>) -> Vec<Odeme> {
        let mut odeme = Vec::new();
        while self.bitis > 0 && t >= self.bitis {
            let an = self.bitis;
            match self.asama {
                Asama::Bahis => odeme.extend(self.kartlari_dagit(an, deste())),
                Asama::Oyun => {
                    if let Some(e) = self.eller.get_mut(self.sira).and_then(Option::as_mut) {
                        e.bitti = true;
                    }
                    odeme.extend(self.siradaki(an, 0));
                }
                Asama::Sonuc => {
                    self.asama = Asama::Bahis;
                    self.eller = vec![None; KOLTUK];
                    self.kurpiyer.clear();
                    self.deste.clear();
                    self.sira = 0;
                    self.bitis = 0;
                    self.tur += 1;
                    let oturan: Vec<&str> = self
                        .koltuklar
                        .iter()
                        .flatten()
                        .filter_map(|k| k.kullanici.as_deref())
                        .collect();
                    self.net.retain(|k, _| oturan.contains(&k.as_str()));
                }
            }
        }
        odeme
    }

    fn oneri(&self, e: &Oynayan) -> &'static str {
        El {
            deste: vec![],
            oyuncu: e.kartlar.clone(),
            kurpiyer: self.kurpiyer.clone(),
            bahis: e.bahis,
            sonuc: None,
            odeme: 0,
        }
        .oneri()
    }

    fn hamle_yap(
        &mut self,
        kim: &str,
        e: &Value,
        bakiye: i64,
        t: i64,
        deste: &mut dyn FnMut() -> Vec<u8>,
    ) -> Sonucu {
        let i = koltugu(&self.koltuklar, kim).ok_or("Önce masaya otur")?;
        let eylem = e["eylem"].as_str().unwrap_or("");
        match eylem {
            // Bahse fiş ekler; "yerine" bahsi baştan yazar (aradaki fark ödenir ya da geri döner).
            "bahis" => {
                if self.asama != Asama::Bahis {
                    return Err("Bu el sürüyor; bahsini sonraki elde koyarsın");
                }
                let miktar = e["miktar"].as_i64().unwrap_or(0);
                let simdiki = self.eller[i].as_ref().map_or(0, |x| x.bahis);
                let yeni = if e["yerine"] == true {
                    miktar
                } else {
                    simdiki.saturating_add(miktar)
                };
                if miktar < EN_AZ || !(EN_AZ..=EN_COK).contains(&yeni) {
                    return Err("Bahis 10 ile 100.000 altın arasında olmalı");
                }
                let fark = yeni - simdiki;
                if fark > bakiye {
                    return Err("Yeterli altının yok");
                }
                let ad = self.koltuklar[i]
                    .as_ref()
                    .map_or(String::new(), |k| k.ad.clone());
                self.eller[i] = Some(Oynayan {
                    kullanici: kim.to_string(),
                    ad,
                    bahis: yeni,
                    hazir: false,
                    kartlar: vec![],
                    bitti: false,
                    sonuc: None,
                    odeme: 0,
                });
                if self.bitis == 0 {
                    self.bitis = t + BAHIS_MS;
                }
                Ok(match fark {
                    0 => vec![],
                    f if f > 0 => vec![Odeme::yeni(kim, -f, "Blackjack bahsi")],
                    f => vec![Odeme::yeni(kim, -f, "Blackjack bahsi geri alındı")],
                })
            }
            "geri_al" => {
                if self.asama != Asama::Bahis {
                    return Err("Kartlar dağıtıldı");
                }
                let o = self.eller[i].take().ok_or("Masada bahsin yok")?;
                self.bahis_kalmadi();
                Ok(vec![Odeme::yeni(
                    kim,
                    o.bahis,
                    "Blackjack bahsi geri alındı",
                )])
            }
            "hazir" => {
                if self.asama != Asama::Bahis {
                    return Ok(vec![]);
                }
                self.eller[i].as_mut().ok_or("Önce bahsini koy")?.hazir = true;
                if self.herkes_hazir() {
                    return Ok(self.kartlari_dagit(t, deste()));
                }
                Ok(vec![])
            }
            "kart" | "dur" | "ikiye" => {
                if self.asama != Asama::Oyun || self.sira != i {
                    return Err("Sıra sende değil");
                }
                let mut odeme = Vec::new();
                if eylem == "ikiye" {
                    let x = self.eller[i].as_mut().ok_or("Bu elde değilsin")?;
                    if x.kartlar.len() != 2 {
                        return Err("Yalnız ilk iki kartta ikiye katlanır");
                    }
                    if x.bahis > bakiye {
                        return Err("Yeterli altının yok");
                    }
                    odeme.push(Odeme::yeni(kim, -x.bahis, "Blackjack ikiye katla"));
                    x.bahis *= 2;
                }
                let k = (eylem != "dur").then(|| self.cek());
                let x = self.eller[i].as_mut().ok_or("Bu elde değilsin")?;
                x.kartlar.extend(k);
                x.bitti = eylem != "kart" || el_degeri(&x.kartlar) >= 21;
                // Kart çektikçe süre yenilenir.
                odeme.extend(self.siradaki(t, 0));
                Ok(odeme)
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

    fn otur(&mut self, ben: &Kullanici, yer: Option<usize>, _bakiye: i64, t: i64) -> Sonucu {
        if koltugu(&self.koltuklar, &ben.id).is_some() {
            return Ok(vec![]);
        }
        // Kalkanın eli sürerken koltuğuna başkası oturamaz (kendisi dönebilir).
        let bos = |i: usize| {
            self.koltuklar[i].is_none()
                && self.eller[i].as_ref().is_none_or(|e| e.kullanici == ben.id)
        };
        let eski = (0..KOLTUK).find(|&i| bos(i) && self.eller[i].is_some());
        let i = match (eski, yer) {
            (Some(i), _) => i,
            (None, Some(i)) if i < KOLTUK && bos(i) => i,
            (None, Some(_)) => return Err("Bu koltuk şu an dolu"),
            (None, None) => (0..KOLTUK).find(|&i| bos(i)).ok_or("Masa dolu")?,
        };
        self.koltuklar[i] = Some(Koltuk::insan(ben, t));
        Ok(vec![])
    }

    fn kalk(&mut self, kim: &str, t: i64) -> Vec<Odeme> {
        let Some(i) = koltugu(&self.koltuklar, kim) else {
            return vec![];
        };
        self.koltuklar[i] = None;
        if self.sahip == kim {
            if let Some(k) = self
                .koltuklar
                .iter()
                .flatten()
                .find_map(|k| k.kullanici.clone())
            {
                self.sahip = k;
            }
        }
        match self.asama {
            // Kart dağılmadan kalkanın bahsi geri döner.
            Asama::Bahis => {
                let o = self.eller[i].take();
                self.bahis_kalmadi();
                o.map(|o| Odeme::yeni(kim, o.bahis, "Blackjack bahsi geri alındı"))
                    .into_iter()
                    .collect()
            }
            // Oyunda kalkan elinde durmuş sayılır; sonucu yine ona ödenir. Son kişiyse oda silinecek: el hemen biter.
            Asama::Oyun => {
                if let Some(e) = &mut self.eller[i] {
                    e.bitti = true;
                }
                if self.koltuklar.iter().all(Option::is_none) {
                    return self.bitir(t);
                }
                if self.sira == i {
                    return self.siradaki(t, 0);
                }
                vec![]
            }
            Asama::Sonuc => vec![],
        }
    }

    fn ertele(&mut self, ms: i64) {
        if self.bitis > 0 {
            self.bitis += ms;
        }
    }

    /// Sonucu ödenmemiş bahisler geri verilir.
    fn dagit(&mut self) -> Vec<Odeme> {
        if self.asama == Asama::Sonuc {
            return vec![];
        }
        std::mem::take(&mut self.eller)
            .into_iter()
            .flatten()
            .map(|e| Odeme::yeni(&e.kullanici, e.bahis, IADE))
            .collect()
    }

    fn zaman(&mut self, t: i64, _bakiye: &dyn Fn(&str) -> i64) -> Vec<Odeme> {
        self.ilerle(t, &mut yeni_deste)
    }

    fn hamle(&mut self, kim: &str, e: &Value, bakiye: i64, t: i64) -> Sonucu {
        self.hamle_yap(kim, e, bakiye, t, &mut yeni_deste)
    }

    fn gorunum(&self, ben: Option<&str>, t: i64) -> Value {
        let benim = ben.and_then(|b| koltugu(&self.koltuklar, b));
        let acik = self.asama == Asama::Sonuc;
        let kurpiyer: Vec<Value> = self
            .kurpiyer
            .iter()
            .enumerate()
            .map(|(i, k)| {
                if acik || i == 0 {
                    json!(k)
                } else {
                    Value::Null
                }
            })
            .collect();
        let gorunen = &self.kurpiyer[..if acik {
            self.kurpiyer.len()
        } else {
            self.kurpiyer.len().min(1)
        }];
        let oyuncular: Vec<Value> = (0..KOLTUK)
            .map(|i| {
                let e = self.eller[i].as_ref();
                json!({
                    "koltuk": self.koltuklar[i].as_ref().map(|k| k.json(ben)),
                    "net": self.koltuklar[i].as_ref().and_then(|k| k.kullanici.as_ref()).and_then(|k| self.net.get(k)),
                    "el": e.map(|e| json!({
                        "ad": e.ad, "bahis": e.bahis, "hazir": e.hazir, "kartlar": e.kartlar, "deger": el_degeri(&e.kartlar),
                        "bitti": e.bitti, "sonuc": e.sonuc, "odeme": e.odeme,
                    })),
                })
            })
            .collect();
        let sirada = benim
            .filter(|&i| self.asama == Asama::Oyun && self.sira == i)
            .and_then(|i| self.eller[i].as_ref());
        json!({
            "asama": match self.asama { Asama::Bahis => "bahis", Asama::Oyun => "oyun", Asama::Sonuc => "sonuc" },
            "kalan": if self.bitis > 0 { (self.bitis - t).max(0) } else { -1 },
            "sure": match self.asama { Asama::Bahis => BAHIS_MS, Asama::Oyun => SIRA_MS, Asama::Sonuc => SONUC_MS },
            "ben": benim,
            "sira": (self.asama == Asama::Oyun).then_some(self.sira),
            "kurpiyer": kurpiyer,
            "kurpiyer_deger": el_degeri(gorunen),
            "oyuncular": oyuncular,
            "oneri": sirada.map(|e| self.oneri(e)),
            "ikiye": sirada.is_some_and(|e| e.kartlar.len() == 2),
            "onceki": ben.and_then(|b| self.onceki.get(b)),
            "tur": self.tur,
        })
    }

    fn ozet(&self) -> Value {
        let oturan = self.koltuklar.iter().flatten().count();
        json!({
            "alt": "Ortak krupiye · herkes kendi bahsiyle",
            "durum": match self.asama {
                Asama::Bahis if self.bitis > 0 => "Bahisler açık".to_string(),
                Asama::Bahis => format!("{oturan} kişi masada"),
                Asama::Oyun => "El sürüyor".to_string(),
                Asama::Sonuc => "El bitti".to_string(),
            },
            "oynaniyor": self.asama != Asama::Bahis,
        })
    }

    fn bekleyen(&self) -> Option<Bekleyen> {
        (self.asama == Asama::Oyun && self.sira < KOLTUK).then_some(Bekleyen::Sira(self.sira))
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
    fn masa(n: usize) -> Masa {
        let mut m = Masa::yeni("a", &json!({}), 0).unwrap();
        for k in &["a", "b", "c", "d"][..n] {
            m.otur(&kisi(k), None, 1000, 0).unwrap();
        }
        m
    }
    /// Sırayla çekilecek kartlar (değer: 0 = As, 8 = 9, 9 = 10).
    fn deste(k: &[u8]) -> Vec<u8> {
        k.iter().rev().copied().collect()
    }
    fn yap(m: &mut Masa, kim: &str, e: &str, t: i64, d: &[u8]) -> Sonucu {
        let e = if let Some(n) = e.strip_prefix("bahis ") {
            json!({"eylem": "bahis", "miktar": n.parse::<i64>().unwrap()})
        } else {
            json!({ "eylem": e })
        };
        m.hamle_yap(kim, &e, 1000, t, &mut || deste(d))
    }

    #[test]
    fn dort_kisi_ayni_krupiyeye_karsi() {
        let mut m = masa(4);
        // a: 10+9=19, b: 10+6=16, c: As+K=blackjack, d bahis koymaz. Krupiye 9+8=17.
        let d = [9, 9, 0, 8, 8, 5, 12, 7, 9, 3];
        assert_eq!(
            yap(&mut m, "a", "bahis 100", 1, &d).unwrap(),
            vec![Odeme::yeni("a", -100, "Blackjack bahsi")]
        );
        yap(&mut m, "a", "bahis 50", 2, &d).unwrap();
        yap(&mut m, "b", "bahis 100", 3, &d).unwrap();
        yap(&mut m, "c", "bahis 100", 4, &d).unwrap();
        for k in ["a", "b", "c"] {
            assert!(yap(&mut m, k, "hazir", 5, &d).unwrap().is_empty());
        }
        // d otururken bahis koymadı: süre beklenir, sonra onsuz dağılır.
        assert_eq!(m.asama, Asama::Bahis);
        assert!(m.ilerle(1 + BAHIS_MS, &mut || deste(&d)).is_empty());
        assert_eq!((m.asama, m.sira), (Asama::Oyun, 0));
        let g = m.gorunum(Some("a"), 20_000);
        assert_eq!(
            (g["kurpiyer"][1].is_null(), g["kurpiyer_deger"].as_u64()),
            (true, Some(9))
        );
        assert_eq!(g["oneri"], "dur");
        assert!(yap(&mut m, "b", "kart", 20_000, &d).is_err());
        assert!(yap(&mut m, "d", "bahis 10", 20_000, &d).is_err());
        yap(&mut m, "a", "dur", 20_000, &d).unwrap();
        assert_eq!(m.sira, 1);
        // b 10 çeker, batar; c blackjack olduğu için sıra ona gelmez, el biter.
        let o = yap(&mut m, "b", "kart", 21_000, &d).unwrap();
        assert_eq!(
            o,
            vec![
                Odeme::yeni("a", 300, "Blackjack kazandın"),
                Odeme::sonuc("a", "blackjack", 150, Bitis::Kazandi),
                Odeme::sonuc("b", "blackjack", -100, Bitis::Kaybetti),
                Odeme::yeni("c", 250, "Blackjack!"),
                Odeme::sonuc("c", "blackjack", 150, Bitis::Kazandi),
            ]
        );
        m.ilerle(60_000, &mut Vec::new);
        assert_eq!((m.asama, m.tur, m.bitis), (Asama::Bahis, 2, 0));
        assert_eq!(m.gorunum(Some("a"), 60_000)["onceki"], 150);
        assert_eq!(m.net["b"], -100);
    }

    #[test]
    fn ikiye_sure_ve_kalkma() {
        let mut m = masa(2);
        // a: 5+6=11, b: 10+3=13, krupiye 10+6=16; a katlar 10 → 21; b süresi dolar; krupiye 10 çeker batar.
        let d = [4, 9, 9, 5, 2, 5, 9, 9];
        yap(&mut m, "a", "bahis 100", 1, &d).unwrap();
        yap(&mut m, "a", "hazir", 2, &d).unwrap();
        yap(&mut m, "b", "bahis 40", 3, &d).unwrap();
        yap(&mut m, "b", "hazir", 4, &d).unwrap();
        assert_eq!(m.asama, Asama::Oyun);
        let o = yap(&mut m, "a", "ikiye", 5, &d).unwrap();
        assert_eq!(o, vec![Odeme::yeni("a", -100, "Blackjack ikiye katla")]);
        // a sırası geçince kalkar: el ona ödenir. Koltuğuna el bitmeden başkası oturamaz.
        assert!(m.kalk("a", 6).is_empty());
        assert_eq!(m.sahip, "b");
        assert!(m.otur(&kisi("c"), Some(0), 1000, 7).is_err());
        m.otur(&kisi("c"), None, 1000, 7).unwrap();
        assert_eq!(koltugu(&m.koltuklar, "c"), Some(2));
        let o = m.ilerle(5 + SIRA_MS, &mut Vec::new);
        assert_eq!(o[0], Odeme::yeni("a", 400, "Blackjack kazandın"));
        assert_eq!(o[2], Odeme::yeni("b", 80, "Blackjack kazandın"));
        assert_eq!(m.asama, Asama::Sonuc);
        assert!(m.dagit().is_empty());
    }

    #[test]
    fn bahis_geri_donusleri() {
        let mut m = masa(2);
        yap(&mut m, "a", "bahis 100", 1, &[]).unwrap();
        // Bahis baştan yazılınca fark geri döner.
        let o = m
            .hamle_yap(
                "a",
                &json!({"eylem":"bahis","miktar":30,"yerine":true}),
                0,
                2,
                &mut Vec::new,
            )
            .unwrap();
        assert_eq!(o[0].miktar, 70);
        assert!(yap(&mut m, "b", "bahis 5000", 2, &[]).is_err());
        assert!(yap(&mut m, "b", "bahis -50", 2, &[]).is_err());
        assert_eq!(yap(&mut m, "a", "geri_al", 3, &[]).unwrap()[0].miktar, 30);
        assert_eq!(m.bitis, 0);
        yap(&mut m, "a", "bahis 60", 4, &[]).unwrap();
        assert_eq!(m.kalk("a", 5)[0].miktar, 60);
        yap(&mut m, "b", "bahis 80", 6, &[]).unwrap();
        assert_eq!(m.dagit()[0].miktar, 80);
        // Son kişi el ortasında kalkarsa el oracıkta biter ve ödenir (oda siliniyor).
        let mut m = masa(1);
        yap(&mut m, "a", "bahis 100", 1, &[]).unwrap();
        yap(&mut m, "a", "hazir", 2, &[9, 9, 9, 7]).unwrap();
        assert_eq!(m.kalk("a", 3)[0].miktar, 200);
    }

    #[test]
    fn altin_uydurulmaz() {
        // Rastgele oynanan çok sayıda elde ödenen, bahse ve sonuca birebir uyar; masa hiç takılmaz.
        let mut m = masa(4);
        let (mut t, mut kasa) = (1, 0i64);
        for _ in 0..400 {
            for k in ["a", "b", "c", "d"] {
                kasa += m
                    .hamle(k, &json!({"eylem":"bahis","miktar":100}), 9999, t)
                    .unwrap()
                    .iter()
                    .map(|o| o.miktar)
                    .sum::<i64>();
                kasa += m
                    .hamle(k, &json!({"eylem":"hazir"}), 9999, t)
                    .unwrap()
                    .iter()
                    .map(|o| o.miktar)
                    .sum::<i64>();
            }
            while m.asama == Asama::Oyun {
                let k = ["a", "b", "c", "d"][m.sira];
                let e = m.gorunum(Some(k), t)["oneri"].clone();
                kasa += m
                    .hamle(k, &json!({ "eylem": e }), 9999, t)
                    .unwrap()
                    .iter()
                    .map(|o| o.miktar)
                    .sum::<i64>();
                t += 100;
            }
            assert_eq!(m.asama, Asama::Sonuc);
            t = m.bitis;
            m.ilerle(t, &mut Vec::new);
        }
        assert_eq!(kasa, m.net.values().sum::<i64>());
        // Kitaba göre oynayan ortalama başa baş gider (kasa kenarı küçük).
        assert!((kasa as f64 / 160_000.0).abs() < 0.2, "{kasa}");
    }
}
