// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Rulet (Avrupa, tek sıfır): aynı odadaki herkes bahsini koyar, çark herkes için birlikte döner.
//!
//! Akış: ilk bahis gelince 20 sn bahis süresi başlar → çark 7 sn döner (sonuç kriptografik zarla bu anda
//! belirlenir, uygulama çarkı o sayıya döndürür) → 5 sn sonuç gösterilir → yeni tur. Bahis konunca altın
//! hemen düşer; kazanç bahis dahil geri ödenir (sayı 36 kat, düzine/sütun 3 kat, renk/tek-çift/yarı 2 kat).
//! Sayıların arasına konan fiş (`n:1-2` gibi) kapsadığı sayıların hepsine oynar: ikili 18, üçlü 12, dörtlü 9,
//! altılı 6 kat.

use crate::db::Kullanici;
use crate::istatistik::Bitis;
use crate::salon::zar;
use crate::salon_oda::{koltugu, koltuk_json, Koltuk, Odeme, Oyun, Sonucu, IADE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const KOLTUK: usize = 8;
pub const BAHIS_MS: i64 = 20_000;
pub const DONUS_MS: i64 = 7_000;
pub const SONUC_MS: i64 = 5_000;
pub const EN_AZ: i64 = 10;
pub const TUR_SINIRI: i64 = 100_000;
pub const KIRMIZI: [u8; 18] = [
    1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36,
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Bahis {
    pub kullanici: String,
    pub alan: String,
    pub miktar: i64,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Asama {
    Bahis,
    Donuyor,
    Sonuc,
}

#[derive(Serialize, Deserialize)]
pub struct Masa {
    pub sahip: String,
    pub koltuklar: Vec<Option<Koltuk>>,
    pub bahisler: Vec<Bahis>,
    pub asama: Asama,
    /// Aşamanın bittiği an; bahis aşamasında 0 = ilk bahis bekleniyor.
    pub bitis: i64,
    pub sonuc: Option<u8>,
    pub gecmis: Vec<u8>,
    /// Son turda (ad, net kazanç); kayıplar eksi.
    pub kazananlar: Vec<(String, i64)>,
    /// Kişinin bir önceki turdaki bahisleri ("Tekrarla" için).
    pub onceki: BTreeMap<String, Vec<(String, i64)>>,
    /// Bu turda kişinin adımları (bir adımda konan alan ve fişler): "Geri al" sondan bir adım siler.
    #[serde(default)]
    pub adimlar: BTreeMap<String, Vec<Vec<(String, i64)>>>,
    pub tur: u64,
}

pub fn kirmizi_mi(n: u8) -> bool {
    KIRMIZI.contains(&n)
}

/// Sayıların arasına konan fişin kapsadığı sayılar (`n:1-2-4-5`, küçükten büyüğe). Tahtada yan yana olmayan
/// ya da farklı yazılmış birleşimler geçersizdir.
fn ara(alan: &str) -> Option<Vec<u8>> {
    let n: Vec<u8> = alan
        .strip_prefix("n:")?
        .split('-')
        .map(|x| x.parse::<u8>().ok().filter(|n| n.to_string() == x))
        .collect::<Option<_>>()?;
    let a = *n.first()?;
    // Tahtada her sıra üç sayıdır (1-2-3, 4-5-6 …); `sira_ustu`: sayının aynı sırada bir üstü var.
    let sira_ustu = !a.is_multiple_of(3);
    let sira_basi = a % 3 == 1;
    let gecerli = match n.as_slice() {
        [0, b] => (1..=3).contains(b),
        [0, 1, 2] | [0, 2, 3] | [0, 1, 2, 3] => true,
        [0, ..] => false,
        [_, b] => (*b == a + 1 && sira_ustu) || (*b == a + 3),
        [_, b, c] => sira_basi && *b == a + 1 && *c == a + 2,
        [_, b, c, d] => sira_ustu && *b == a + 1 && *c == a + 3 && *d == a + 4,
        [_, _, _, _, _, _] => sira_basi && n.windows(2).all(|w| w[1] == w[0] + 1),
        _ => false,
    };
    (gecerli && n.iter().all(|x| *x <= 36)).then_some(n)
}

/// Kazanınca bahis dahil kaç katı döner; geçersiz alan için None.
pub fn kat(alan: &str) -> Option<i64> {
    if alan.starts_with("n:") {
        return ara(alan).map(|n| 36 / n.len() as i64);
    }
    if let Some(n) = alan.strip_prefix("s:") {
        return n.parse::<u8>().ok().filter(|n| *n <= 36).map(|_| 36);
    }
    match alan {
        "kirmizi" | "siyah" | "tek" | "cift" | "dusuk" | "yuksek" => Some(2),
        "d1" | "d2" | "d3" | "k1" | "k2" | "k3" => Some(3),
        _ => None,
    }
}

pub fn kazanir(alan: &str, n: u8) -> bool {
    if alan.starts_with("n:") {
        return ara(alan).is_some_and(|s| s.contains(&n));
    }
    if let Some(s) = alan.strip_prefix("s:") {
        return s.parse::<u8>().ok() == Some(n);
    }
    if n == 0 {
        return false;
    }
    match alan {
        "kirmizi" => kirmizi_mi(n),
        "siyah" => !kirmizi_mi(n),
        "tek" => n % 2 == 1,
        "cift" => n.is_multiple_of(2),
        "dusuk" => n <= 18,
        "yuksek" => n >= 19,
        "d1" => n <= 12,
        "d2" => (13..=24).contains(&n),
        "d3" => n >= 25,
        "k1" => n % 3 == 1,
        "k2" => n % 3 == 2,
        "k3" => n.is_multiple_of(3),
        _ => false,
    }
}

impl Masa {
    pub fn yeni(sahip: &str, _ayar: &Value, _t: i64) -> Result<Masa, &'static str> {
        Ok(Masa {
            sahip: sahip.to_string(),
            koltuklar: vec![None; KOLTUK],
            bahisler: Vec::new(),
            asama: Asama::Bahis,
            bitis: 0,
            sonuc: None,
            gecmis: Vec::new(),
            kazananlar: Vec::new(),
            onceki: BTreeMap::new(),
            adimlar: BTreeMap::new(),
            tur: 1,
        })
    }

    fn benim_toplam(&self, kim: &str) -> i64 {
        self.bahisler
            .iter()
            .filter(|b| b.kullanici == kim)
            .map(|b| b.miktar)
            .sum()
    }

    fn koy(&mut self, kim: &str, alan: &str, miktar: i64, t: i64) {
        match self
            .bahisler
            .iter_mut()
            .find(|b| b.kullanici == kim && b.alan == alan)
        {
            Some(b) => b.miktar += miktar,
            None => self.bahisler.push(Bahis {
                kullanici: kim.to_string(),
                alan: alan.to_string(),
                miktar,
            }),
        }
        if self.bitis == 0 {
            self.bitis = t + BAHIS_MS;
        }
    }

    /// Son adımı geri alır (bir fiş, bir "×2" ya da bir "Tekrarla").
    fn adim_geri(&mut self, kim: &str) -> Vec<Odeme> {
        let Some(adim) = self.adimlar.get_mut(kim).and_then(Vec::pop) else {
            // Adımı bilinmeyen (sunucu güncellenirken masada duran) fişler topluca döner.
            return self.geri_al(kim);
        };
        let mut toplam = 0;
        for (alan, m) in adim {
            if let Some(b) = self
                .bahisler
                .iter_mut()
                .find(|b| b.kullanici == kim && b.alan == alan)
            {
                let m = m.min(b.miktar);
                b.miktar -= m;
                toplam += m;
            }
        }
        self.bahisler.retain(|b| b.miktar > 0);
        if self.bahisler.is_empty() {
            self.bitis = 0;
        }
        if toplam > 0 {
            vec![Odeme::yeni(kim, toplam, "Rulet bahsi geri alındı")]
        } else {
            vec![]
        }
    }

    /// Kişinin masadaki bütün fişlerini geri alır (masadan kalkınca).
    fn geri_al(&mut self, kim: &str) -> Vec<Odeme> {
        let toplam = self.benim_toplam(kim);
        self.adimlar.remove(kim);
        self.bahisler.retain(|b| b.kullanici != kim);
        if self.bahisler.is_empty() {
            self.bitis = 0;
        }
        if toplam > 0 {
            vec![Odeme::yeni(kim, toplam, "Rulet bahsi geri alındı")]
        } else {
            vec![]
        }
    }

    /// Bahis aşaması bitince çarkı döndürür, dönüş bitince öder.
    fn ilerle(&mut self, t: i64, sayi: &mut dyn FnMut() -> u8) -> Vec<Odeme> {
        let mut odeme = Vec::new();
        loop {
            match self.asama {
                Asama::Bahis if self.bitis > 0 && t >= self.bitis => {
                    self.sonuc = Some(sayi());
                    self.asama = Asama::Donuyor;
                    self.bitis += DONUS_MS;
                }
                Asama::Donuyor if t >= self.bitis => {
                    let n = self.sonuc.unwrap_or(0);
                    let mut net: BTreeMap<String, i64> = BTreeMap::new();
                    let mut onceki: BTreeMap<String, Vec<(String, i64)>> = BTreeMap::new();
                    for b in &self.bahisler {
                        let kazanc = if kazanir(&b.alan, n) {
                            b.miktar * kat(&b.alan).unwrap_or(0)
                        } else {
                            0
                        };
                        if kazanc > 0 {
                            odeme.push(Odeme::yeni(&b.kullanici, kazanc, "Rulet kazancı"));
                        }
                        *net.entry(b.kullanici.clone()).or_default() += kazanc - b.miktar;
                        onceki
                            .entry(b.kullanici.clone())
                            .or_default()
                            .push((b.alan.clone(), b.miktar));
                    }
                    odeme.extend(
                        net.iter()
                            .map(|(k, n)| Odeme::sonuc(k, "rulet", *n, Bitis::netten(*n))),
                    );
                    self.kazananlar = net.into_iter().map(|(k, v)| (self.ad(&k), v)).collect();
                    self.kazananlar.sort_by_key(|x| std::cmp::Reverse(x.1));
                    self.onceki = onceki;
                    self.bahisler.clear();
                    self.adimlar.clear();
                    self.gecmis.push(n);
                    if self.gecmis.len() > 60 {
                        self.gecmis.remove(0);
                    }
                    self.asama = Asama::Sonuc;
                    self.bitis += SONUC_MS;
                }
                Asama::Sonuc if t >= self.bitis => {
                    self.asama = Asama::Bahis;
                    self.bitis = 0;
                    self.tur += 1;
                }
                _ => break,
            }
        }
        odeme
    }

    fn ad(&self, kim: &str) -> String {
        self.koltuklar
            .iter()
            .flatten()
            .find(|k| k.bu_mu(kim))
            .map(|k| k.ad.clone())
            .unwrap_or_else(|| "Ayrılan oyuncu".into())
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
        let i = match yer {
            Some(i) if i < KOLTUK && self.koltuklar[i].is_none() => i,
            Some(_) => return Err("Bu koltuk dolu"),
            None => self
                .koltuklar
                .iter()
                .position(|k| k.is_none())
                .ok_or("Masa dolu")?,
        };
        self.koltuklar[i] = Some(Koltuk::insan(ben, t));
        Ok(vec![])
    }

    fn kalk(&mut self, kim: &str, _t: i64) -> Vec<Odeme> {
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
        // Çark dönmeden çıkanın bahsi geri döner; dönüyorsa sonuç yine ona ödenir.
        if self.asama == Asama::Bahis {
            self.geri_al(kim)
        } else {
            vec![]
        }
    }

    fn ertele(&mut self, ms: i64) {
        if self.bitis > 0 {
            self.bitis += ms;
        }
    }

    /// Çark dönüyorsa sonuç zaten belli: o ödenir. Dönmediyse bahisler geri verilir.
    fn dagit(&mut self) -> Vec<Odeme> {
        if self.asama != Asama::Bahis {
            return self.ilerle(self.bitis, &mut || zar(37) as u8);
        }
        std::mem::take(&mut self.bahisler)
            .into_iter()
            .map(|b| Odeme::yeni(&b.kullanici, b.miktar, IADE))
            .collect()
    }

    fn zaman(&mut self, t: i64, _bakiye: &dyn Fn(&str) -> i64) -> Vec<Odeme> {
        self.ilerle(t, &mut || zar(37) as u8)
    }

    fn hamle(&mut self, kim: &str, e: &Value, bakiye: i64, t: i64) -> Sonucu {
        if koltugu(&self.koltuklar, kim).is_none() {
            return Err("Önce masaya otur");
        }
        let eylem = e["eylem"].as_str().unwrap_or("");
        if self.asama != Asama::Bahis {
            return Err("Bahisler kapandı, çark dönüyor");
        }
        let simdiki = self.benim_toplam(kim);
        match eylem {
            "bahis" => {
                let alan = e["alan"].as_str().unwrap_or("");
                let miktar = e["miktar"].as_i64().unwrap_or(0);
                if kat(alan).is_none() {
                    return Err("Geçersiz bahis alanı");
                }
                if miktar < EN_AZ {
                    return Err("En az 10 altınlık fiş konur");
                }
                if simdiki + miktar > TUR_SINIRI {
                    return Err("Bir turda en çok 100.000 altın bahis konur");
                }
                if miktar > bakiye {
                    return Err("Yeterli altının yok");
                }
                self.koy(kim, alan, miktar, t);
                self.adimlar
                    .entry(kim.to_string())
                    .or_default()
                    .push(vec![(alan.to_string(), miktar)]);
                Ok(vec![Odeme::yeni(kim, -miktar, "Rulet bahsi")])
            }
            "geri_al" => Ok(self.adim_geri(kim)),
            // Masadaki fişini sürükleyen: başka alana taşır, masanın dışına bırakırsa geri alır.
            "tasi" => {
                let alan = e["alan"].as_str().unwrap_or("");
                let yeni = e["yeni"].as_str();
                if yeni.is_some_and(|y| kat(y).is_none()) {
                    return Err("Geçersiz bahis alanı");
                }
                let i = self
                    .bahisler
                    .iter()
                    .position(|b| b.kullanici == kim && b.alan == alan)
                    .ok_or("Bu alanda fişin yok")?;
                let miktar = self.bahisler.remove(i).miktar;
                // Adımlar da fişle birlikte taşınır; masadan alınan fişin adımı kalmaz.
                if let Some(a) = self.adimlar.get_mut(kim) {
                    for adim in a.iter_mut() {
                        match yeni {
                            Some(y) => adim
                                .iter_mut()
                                .filter(|x| x.0 == alan)
                                .for_each(|x| x.0 = y.to_string()),
                            None => adim.retain(|x| x.0 != alan),
                        }
                    }
                    a.retain(|adim| !adim.is_empty());
                }
                if let Some(y) = yeni {
                    self.koy(kim, y, miktar, t);
                    return Ok(vec![]);
                }
                if self.bahisler.is_empty() {
                    self.bitis = 0;
                }
                Ok(vec![Odeme::yeni(kim, miktar, "Rulet bahsi geri alındı")])
            }
            "tekrarla" | "ikiye" => {
                let liste: Vec<(String, i64)> = if eylem == "ikiye" {
                    self.bahisler
                        .iter()
                        .filter(|b| b.kullanici == kim)
                        .map(|b| (b.alan.clone(), b.miktar))
                        .collect()
                } else {
                    self.onceki.get(kim).cloned().unwrap_or_default()
                };
                let toplam: i64 = liste.iter().map(|x| x.1).sum();
                if toplam == 0 {
                    return Err(if eylem == "ikiye" {
                        "Masada fişin yok"
                    } else {
                        "Önceki turda bahsin yok"
                    });
                }
                if simdiki + toplam > TUR_SINIRI {
                    return Err("Bir turda en çok 100.000 altın bahis konur");
                }
                if toplam > bakiye {
                    return Err("Yeterli altının yok");
                }
                for (alan, m) in &liste {
                    self.koy(kim, alan, *m, t);
                }
                self.adimlar.entry(kim.to_string()).or_default().push(liste);
                Ok(vec![Odeme::yeni(kim, -toplam, "Rulet bahsi")])
            }
            _ => Err("Bilinmeyen hamle"),
        }
    }

    fn gorunum(&self, ben: Option<&str>, t: i64) -> Value {
        let mut alanlar: BTreeMap<&str, (i64, i64, Vec<String>)> = BTreeMap::new();
        for b in &self.bahisler {
            let a = alanlar.entry(b.alan.as_str()).or_default();
            a.0 += b.miktar;
            if Some(b.kullanici.as_str()) == ben {
                a.1 += b.miktar;
            } else {
                let ad = self.ad(&b.kullanici);
                if !a.2.contains(&ad) {
                    a.2.push(ad);
                }
            }
        }
        let bahisler: Vec<Value> = alanlar
            .into_iter()
            .map(|(alan, (toplam, benim, kisiler))| json!({ "alan": alan, "toplam": toplam, "benim": benim, "kisiler": kisiler }))
            .collect();
        let son = &self.gecmis[self.gecmis.len().saturating_sub(60)..];
        let kirmizi = son.iter().filter(|n| kirmizi_mi(**n)).count();
        let sifir = son.iter().filter(|n| **n == 0).count();
        let asama = match self.asama {
            Asama::Bahis => "bahis",
            Asama::Donuyor => "donuyor",
            Asama::Sonuc => "sonuc",
        };
        json!({
            "asama": asama,
            "kalan": if self.bitis > 0 { (self.bitis - t).max(0) } else { -1 },
            "sonuc": self.sonuc,
            "gecmis": self.gecmis.iter().rev().take(16).collect::<Vec<_>>(),
            "istatistik": { "kirmizi": kirmizi, "siyah": son.len() - kirmizi - sifir, "sifir": sifir, "toplam": son.len() },
            "bahisler": bahisler,
            "benim_toplam": ben.map_or(0, |b| self.benim_toplam(b)),
            "onceki_var": ben.is_some_and(|b| self.onceki.contains_key(b)),
            "kazananlar": self.kazananlar.iter().map(|(ad, n)| json!({ "ad": ad, "net": n })).collect::<Vec<_>>(),
            "koltuklar": koltuk_json(&self.koltuklar, ben),
            "oturdum": ben.is_some_and(|b| koltugu(&self.koltuklar, b).is_some()),
            "tur": self.tur,
        })
    }

    fn ozet(&self) -> Value {
        let (durum, oynaniyor) = match self.asama {
            Asama::Bahis if self.bitis == 0 => ("İlk bahis bekleniyor", false),
            Asama::Bahis => ("Bahisler açık", true),
            Asama::Donuyor => ("Çark dönüyor", true),
            Asama::Sonuc => ("Sonuç", true),
        };
        json!({ "alt": "Fiş 10 – 100.000 altın", "durum": durum, "oynaniyor": oynaniyor,
                "son": self.gecmis.last() })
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

    #[test]
    fn alanlar_ve_odemeler() {
        assert_eq!(kat("s:0"), Some(36));
        assert_eq!(kat("s:37"), None);
        assert_eq!(kat("d2"), Some(3));
        assert_eq!(kat("mor"), None);
        assert!(kazanir("kirmizi", 1) && !kazanir("kirmizi", 2) && !kazanir("siyah", 0));
        assert!(kazanir("k3", 36) && kazanir("k1", 34) && kazanir("d3", 25));
        assert!(!kazanir("tek", 0) && kazanir("s:0", 0));
    }

    #[test]
    fn araya_konan_fisler() {
        for (alan, k) in [
            ("n:1-2", 18),
            ("n:2-5", 18),
            ("n:33-36", 18),
            ("n:0-3", 18),
            ("n:34-35-36", 12),
            ("n:0-2-3", 12),
            ("n:1-2-4-5", 9),
            ("n:0-1-2-3", 9),
            ("n:31-32-33-34-35-36", 6),
        ] {
            assert_eq!(kat(alan), Some(k), "{alan}");
        }
        for alan in [
            "n:",
            "n:5",
            "n:3-4",
            "n:2-1",
            "n:1-5",
            "n:0-4",
            "n:36-39",
            "n:35-38",
            "n:01-2",
            "n:2-3-4",
            "n:3-4-6-7",
            "n:2-3-4-5-6-7",
            "n:1-2-3-4-5",
            "n:34-35-36-37-38-39",
            "n:0-1-3",
            "n:1-+2",
        ] {
            assert_eq!(kat(alan), None, "{alan}");
        }
        assert!(kazanir("n:1-2-4-5", 4) && !kazanir("n:1-2-4-5", 3) && kazanir("n:0-1", 0));
        // Bütün geçerli birleşimlerin sayısı: 60 ikili, 14 üçlü, 23 dörtlü, 11 altılı. Hepsinin payı aynı (36/37).
        let mut say = [0; 7];
        for a in 0..=36u32 {
            for maske in 0..64u32 {
                let mut v = vec![a];
                v.extend((0..6).filter(|i| maske >> i & 1 == 1).map(|i| a + i + 1));
                let alan = format!(
                    "n:{}",
                    v.iter().map(u32::to_string).collect::<Vec<_>>().join("-")
                );
                if let Some(k) = kat(&alan) {
                    say[v.len()] += 1;
                    let tutan = (0..=36).filter(|n| kazanir(&alan, *n)).count() as i64;
                    assert_eq!(k * tutan, 36, "{alan}");
                }
            }
        }
        assert_eq!(say, [0, 0, 60, 14, 23, 0, 11]);
    }

    #[test]
    fn fis_tasima() {
        let mut m = Masa::yeni("a", &Value::Null, 0).unwrap();
        m.otur(&kisi("a"), None, 1000, 0).unwrap();
        let mut h = |e: Value| m.hamle("a", &e, 1000, 1_000);
        h(json!({"eylem":"bahis","alan":"n:1-2","miktar":100})).unwrap();
        h(json!({"eylem":"bahis","alan":"tek","miktar":50})).unwrap();
        assert_eq!(
            h(json!({"eylem":"tasi","alan":"tek","yeni":"n:1-2"})).unwrap(),
            vec![]
        );
        assert!(h(json!({"eylem":"tasi","alan":"tek"})).is_err());
        assert!(h(json!({"eylem":"tasi","alan":"n:1-2","yeni":"n:1-9"})).is_err());
        assert_eq!(
            h(json!({"eylem":"tasi","alan":"n:1-2"})).unwrap(),
            vec![Odeme::yeni("a", 150, "Rulet bahsi geri alındı")]
        );
        assert_eq!((m.bahisler.len(), m.bitis), (0, 0));
    }

    #[test]
    fn tur_akisi() {
        let mut m = Masa::yeni("a", &Value::Null, 0).unwrap();
        m.otur(&kisi("a"), None, 1000, 0).unwrap();
        m.otur(&kisi("b"), Some(3), 1000, 0).unwrap();
        assert!(m.otur(&kisi("c"), Some(3), 1000, 0).is_err());
        // Bahis yokken çark dönmez.
        assert!(m.ilerle(100_000, &mut || 7).is_empty());
        assert_eq!(m.asama, Asama::Bahis);
        let o = m
            .hamle(
                "a",
                &json!({"eylem":"bahis","alan":"s:7","miktar":100}),
                1000,
                1_000,
            )
            .unwrap();
        assert_eq!(o, vec![Odeme::yeni("a", -100, "Rulet bahsi")]);
        m.hamle(
            "b",
            &json!({"eylem":"bahis","alan":"siyah","miktar":50}),
            1000,
            2_000,
        )
        .unwrap();
        assert!(m
            .hamle(
                "b",
                &json!({"eylem":"bahis","alan":"siyah","miktar":5000}),
                1000,
                2_000
            )
            .is_err());
        m.ilerle(1_000 + BAHIS_MS, &mut || 7);
        assert_eq!(m.asama, Asama::Donuyor);
        assert!(m
            .hamle("a", &json!({"eylem":"geri_al"}), 1000, 1_000 + BAHIS_MS)
            .is_err());
        let o = m.ilerle(1_000 + BAHIS_MS + DONUS_MS, &mut || 0);
        assert_eq!(
            o,
            vec![
                Odeme::yeni("a", 3600, "Rulet kazancı"),
                Odeme::sonuc("a", "rulet", 3500, Bitis::Kazandi),
                Odeme::sonuc("b", "rulet", -50, Bitis::Kaybetti),
            ]
        );
        assert_eq!(m.kazananlar, vec![("A".into(), 3500), ("B".into(), -50)]);
        m.ilerle(1_000 + BAHIS_MS + DONUS_MS + SONUC_MS, &mut || 0);
        assert_eq!(
            (m.asama, m.tur, m.gecmis.clone()),
            (Asama::Bahis, 2, vec![7])
        );
        // Tekrarla önceki bahsi koyar.
        let o = m
            .hamle("a", &json!({"eylem":"tekrarla"}), 1000, 40_000)
            .unwrap();
        assert_eq!(o[0].miktar, -100);
        // Bahis aşamasında kalkan geri alır.
        assert_eq!(m.kalk("a", 41_000)[0].miktar, 100);
        assert_eq!(m.sahip, "b");
    }

    #[test]
    fn geri_al_adim_adim() {
        let mut m = Masa::yeni("a", &json!({}), 0).unwrap();
        m.otur(&kisi("a"), None, 1000, 0).unwrap();
        let mut h = |e: Value| m.hamle("a", &e, 10_000, 1_000).unwrap();
        let koy = |alan: &str| json!({"eylem":"bahis","alan":alan,"miktar":100});
        let geri = |n| vec![Odeme::yeni("a", n, "Rulet bahsi geri alındı")];
        h(koy("s:7"));
        h(koy("s:7"));
        h(json!({"eylem":"ikiye"}));
        assert_eq!(h(json!({"eylem":"geri_al"})), geri(200));
        assert_eq!(h(json!({"eylem":"geri_al"})), geri(100));
        // Taşınan fiş yeni yerinden geri alınır; masadan çekilen fiş ikinci kez ödenmez.
        h(koy("siyah"));
        h(json!({"eylem":"tasi","alan":"siyah","yeni":"tek"}));
        assert_eq!(h(json!({"eylem":"tasi","alan":"tek"})), geri(100));
        assert_eq!(h(json!({"eylem":"geri_al"})), geri(100));
        assert!(h(json!({"eylem":"geri_al"})).is_empty());
        assert_eq!((m.bahisler.len(), m.bitis), (0, 0));
    }
}
