// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Tahta oyunlarının (satranç, dama) bilgisayar oyuncusu: iki oyunun ortak yüzü (`Kural`) ve en iyi hamle araması.
//!
//! Arama alfa-beta, derinliği adım adım artar; bakılan konum sayısı ve süre sınırlıdır çünkü masa işlenirken çalışır.

use crate::salon::zar;
use std::time::{Duration, Instant};

pub const MAT: i32 = 30_000;

pub trait Kural: Clone {
    type H: Clone + PartialEq;
    /// Sırası gelenin bütün yasal hamleleri.
    fn yasal(&self) -> Vec<Self::H>;
    fn oyna(&self, h: &Self::H) -> Self;
    /// Konumun sırası gelene göre değeri (bir piyon / taş = 100).
    fn deger(&self) -> i32;
    /// Taş alan hamlenin ağırlığı; 0: sessiz hamle.
    fn vurus(&self, h: &Self::H) -> i32;
    /// Bu konumda durup değer biçilemez: şah çekilmiş ya da vuruş zorunlu.
    fn zorda(&self) -> bool;
    /// Hamlesi kalmayan kaybeder mi (satrançta yalnız şah altındaysa).
    fn hamlesiz_kaybeder(&self) -> bool;
    /// Hamlelere bakmadan berabere sayılan konum.
    fn berabere(&self) -> bool;
    /// Konumun kimliği (aynı konumun tekrarını anlamak için).
    fn imza(&self) -> u64;
}

struct Arama {
    dugum: u32,
    sinir: u32,
    son: Instant,
    bitti: bool,
}

impl Arama {
    fn say(&mut self) -> bool {
        self.dugum += 1;
        if self.dugum >= self.sinir || (self.dugum & 1023 == 0 && Instant::now() >= self.son) {
            self.bitti = true;
        }
        self.bitti
    }
}

fn sirala<T: Kural>(t: &T, l: &mut [T::H]) {
    l.sort_by_cached_key(|h| -t.vurus(h));
}

fn ara<T: Kural>(a: &mut Arama, t: &T, d: i32, mut alfa: i32, beta: i32, kat: i32) -> i32 {
    if a.say() || t.berabere() {
        return 0;
    }
    let zorda = t.zorda();
    let sakin = d <= 0 && (!zorda || kat > 24);
    if sakin {
        // Taş alışverişi bitmeden değer biçilmez.
        let v = t.deger();
        if v >= beta || kat > 24 {
            return v;
        }
        alfa = alfa.max(v);
    }
    let mut l = t.yasal();
    if l.is_empty() {
        return if t.hamlesiz_kaybeder() { kat - MAT } else { 0 };
    }
    if sakin {
        l.retain(|h| t.vurus(h) > 0);
    }
    sirala(t, &mut l);
    for h in &l {
        let v = -ara(a, &t.oyna(h), d - 1, -beta, -alfa, kat + 1);
        if a.bitti {
            return 0;
        }
        if v >= beta {
            return v;
        }
        alfa = alfa.max(v);
    }
    alfa
}

/// Bilgisayarın hamlesi. `seviye` 0 kolay, 1 orta, 2 zor; `gorulen` oyunda geçmiş konumlar (öndeyken tekrar etmesin).
pub fn sec<T: Kural>(t: &T, seviye: u8, gorulen: &[u64]) -> Option<T::H> {
    let mut l = t.yasal();
    // Eşit hamleler arasında her oyunda başka seçim yapılsın.
    for i in (1..l.len()).rev() {
        l.swap(i, zar(i as u32 + 1) as usize);
    }
    sirala(t, &mut l);
    if l.len() < 2 {
        return l.pop();
    }
    let (derin, sinir, oynama) = match seviye {
        0 => (1, 20_000, 160),
        1 => (2, 60_000, 24),
        _ => (12, 160_000, 0),
    };
    let mut a = Arama {
        dugum: 0,
        sinir,
        son: Instant::now() + Duration::from_millis(220),
        bitti: false,
    };
    let mut secim = l[0].clone();
    for d in 1..=derin {
        let mut en = (-MAT * 2, None);
        for h in &l {
            let y = t.oyna(h);
            // Kolay ve ortada her hamlenin tam değeri gerekir (üstüne şaşma payı eklenir).
            let alt = if oynama > 0 { -MAT * 2 } else { en.0 };
            let mut v = -ara(&mut a, &y, d - 1, -MAT * 2, -alt, 1);
            if a.bitti {
                break;
            }
            if v > 60 && gorulen.contains(&y.imza()) {
                v = 0;
            }
            if oynama > 0 {
                v += zar(oynama * 2) as i32 - oynama as i32;
            }
            if v > en.0 {
                en = (v, Some(h.clone()));
            }
        }
        // Yarım kalan derinlikte ilk bakılan bir öncekinin en iyisidir: bulunan ondan kötü olamaz.
        if let Some(h) = en.1 {
            l.retain(|x| *x != h);
            l.insert(0, h.clone());
            secim = h;
        }
        if a.bitti || en.0 > MAT - 100 {
            break;
        }
    }
    Some(secim)
}

/// Konum kimliği için basit karma.
pub fn karma(b: impl Iterator<Item = u8>) -> u64 {
    b.fold(0xcbf2_9ce4_8422_2325, |h, x| {
        (h ^ x as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod testler {
    use super::*;

    /// Seviyelerin gücü (elle çalıştırılır): güçlünün galibiyet, beraberlik, yenilgi sayısı ve en uzun düşünmesi.
    fn turnuva<T: Kural>(bas: &T, guclu: u8, zayif: u8, n: usize) -> ([u32; 3], u128) {
        let mut s = [0; 3];
        let mut uzun = 0;
        for i in 0..n {
            let (mut t, mut gorulen, mut el) = (bas.clone(), vec![bas.imza()], 0);
            let k = loop {
                let sira = el % 2 == i % 2;
                if t.yasal().is_empty() {
                    break match t.hamlesiz_kaybeder() {
                        true if sira => 2,
                        true => 0,
                        false => 1,
                    };
                }
                if t.berabere()
                    || el > 400
                    || gorulen.iter().filter(|g| **g == t.imza()).count() > 2
                {
                    break 1;
                }
                let bas = Instant::now();
                t = t.oyna(&sec(&t, if sira { guclu } else { zayif }, &gorulen).unwrap());
                uzun = uzun.max(bas.elapsed().as_millis());
                gorulen.push(t.imza());
                el += 1;
            };
            s[k] += 1;
        }
        (s, uzun)
    }

    /// Orta seviye kolayı yener (tek oyunda şans olabilir; çoğuna bakılır).
    #[test]
    fn orta_kolayi_yener() {
        let s = crate::satranc::Tahta::oku(crate::satranc::BAS).unwrap();
        let (y, _) = turnuva(&s, 1, 0, 3);
        assert!(y[0] >= 2, "satranç {y:?}");
        let (y, _) = turnuva(&crate::dama::Tahta::dizilis(), 1, 0, 5);
        assert!(y[0] >= 3, "dama {y:?}");
    }

    #[test]
    #[ignore = "ölçüm"]
    fn seviye_gucu() {
        let s = crate::satranc::Tahta::oku(crate::satranc::BAS).unwrap();
        let d = crate::dama::Tahta::dizilis();
        println!("satranç orta-kolay {:?}", turnuva(&s, 1, 0, 40));
        println!("dama orta-kolay {:?}", turnuva(&d, 1, 0, 40));
        println!("satranç zor-orta {:?}", turnuva(&s, 2, 1, 6));
        println!("dama zor-orta {:?}", turnuva(&d, 2, 1, 6));
    }
}
