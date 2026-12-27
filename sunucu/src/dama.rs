// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Türk daması kuralları. 8x8 tahta, ikinci ve üçüncü sıralarda 16'şar taş; beyaz başlar.
//!
//! - Taş ileri, sağa ya da sola bir kare gider (çapraz ve geri yok); son sıraya varınca dama olur.
//! - Dama düz ve yan yönde istediği kadar gider, uzaktan vurup arkasındaki boş karelerden birine iner.
//! - Vuruş zorunludur ve en çok taşı alan yol oynanır. Alınan taş hemen kalkar; dama iki vuruş arasında geri dönemez.
//! - Hamlesi ya da taşı kalmayan kaybeder. Tarafların birer taşı kalmış ve en az biri damaysa berabere.
//!
//! Kareler satrançtaki gibi 0 = a8 … 63 = h1; beyaz yukarı oynar.

use crate::satranc::kare_adi;
use crate::tahta_ara::{karma, Kural};
use serde::{Deserialize, Serialize};

/// Sırasıyla yukarı, aşağı, sol, sağ (karşı yön: `^ 1`).
const YON: [(i8, i8); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
/// Taş alınmadan ve taş ilerlemeden bu kadar yarım hamle geçerse berabere.
const SESSIZ: u16 = 60;

#[derive(Clone, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Tahta {
    /// 1 taş, 2 dama; siyahınki eksi.
    t: [i8; 64],
    pub beyazda: bool,
    yarim: u16,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Hamle {
    /// Başlangıç karesi ve sırayla inilen kareler.
    pub yol: Vec<u8>,
    pub alinan: Vec<u8>,
}

fn kay(k: u8, y: usize) -> Option<u8> {
    let (r, c) = (k as i8 / 8 + YON[y].0, k as i8 % 8 + YON[y].1);
    ((0..8).contains(&r) && (0..8).contains(&c)).then_some((r * 8 + c) as u8)
}

impl From<Tahta> for String {
    fn from(t: Tahta) -> String {
        format!(
            "{} {} {}",
            t.harfler(),
            if t.beyazda { 'w' } else { 'b' },
            t.yarim
        )
    }
}
impl TryFrom<String> for Tahta {
    type Error = String;
    fn try_from(s: String) -> Result<Tahta, String> {
        Tahta::oku(&s).ok_or_else(|| format!("Tahta okunamadı: {s}"))
    }
}

impl Tahta {
    pub fn dizilis() -> Tahta {
        let mut t = [0i8; 64];
        t[8..24].fill(-1);
        t[40..56].fill(1);
        Tahta {
            t,
            beyazda: true,
            yarim: 0,
        }
    }

    fn oku(s: &str) -> Option<Tahta> {
        let mut b = s.split(' ');
        let h = b.next()?;
        let mut t = [0i8; 64];
        if h.len() != 64 {
            return None;
        }
        for (x, c) in t.iter_mut().zip(h.chars()) {
            *x = match c {
                'M' => 1,
                'D' => 2,
                'm' => -1,
                'd' => -2,
                _ => 0,
            };
        }
        Some(Tahta {
            t,
            beyazda: b.next()? == "w",
            yarim: b.next()?.parse().ok()?,
        })
    }

    /// Ekrana giden 64 harf (M taş, D dama; siyah küçük, boş kare nokta).
    pub fn harfler(&self) -> String {
        self.t
            .iter()
            .map(|p| match p {
                1 => 'M',
                2 => 'D',
                -1 => 'm',
                -2 => 'd',
                _ => '.',
            })
            .collect()
    }

    fn taraf(&self) -> i8 {
        if self.beyazda {
            1
        } else {
            -1
        }
    }
    /// Taşın gidemediği yön (geri).
    fn geri(&self) -> usize {
        usize::from(self.beyazda)
    }

    /// `k`deki taşın vuruşlarını (aldığı taş, indiği kare, yön) verir.
    fn vuruslar(&self, k: u8, dama: bool, son: Option<usize>, mut f: impl FnMut(u8, u8, usize)) {
        let kim = self.taraf();
        for y in 0..4 {
            if son.is_some_and(|s| s ^ 1 == y) || (!dama && y == self.geri()) {
                continue;
            }
            let mut x = kay(k, y);
            while let Some(b) = x.filter(|b| dama && self.t[*b as usize] == 0) {
                x = kay(b, y);
            }
            let Some(a) = x.filter(|a| self.t[*a as usize] * kim < 0) else {
                continue;
            };
            let mut v = kay(a, y);
            while let Some(b) = v.filter(|b| self.t[*b as usize] == 0) {
                f(a, b, y);
                v = if dama { kay(b, y) } else { None };
            }
        }
    }

    fn zincir(&self, k: u8, son: Option<usize>, h: &mut Hamle, en: &mut Vec<Hamle>) {
        let dama = self.t[k as usize].abs() == 2;
        let mut devam = false;
        self.vuruslar(k, dama, son, |a, v, y| {
            devam = true;
            let mut t = self.clone();
            t.t[v as usize] = t.t[k as usize];
            t.t[k as usize] = 0;
            t.t[a as usize] = 0;
            h.yol.push(v);
            h.alinan.push(a);
            t.zincir(v, Some(y), h, en);
            h.yol.pop();
            h.alinan.pop();
        });
        if !devam && !h.alinan.is_empty() {
            let n = en.first().map_or(0, |x| x.alinan.len());
            if h.alinan.len() > n {
                en.clear();
            }
            if h.alinan.len() >= n {
                en.push(h.clone());
            }
        }
    }

    fn benim(&self) -> impl Iterator<Item = (u8, bool)> + '_ {
        let kim = self.taraf();
        (0..64u8).filter_map(move |k| match self.t[k as usize] * kim {
            1 => Some((k, false)),
            2 => Some((k, true)),
            _ => None,
        })
    }

    fn vurus_var(&self) -> bool {
        self.benim().any(|(k, dama)| {
            let mut v = false;
            self.vuruslar(k, dama, None, |_, _, _| v = true);
            v
        })
    }

    /// "a3-a4", "c3xc5xe5".
    pub fn yaz(&self, h: &Hamle) -> String {
        let ayrac = if h.alinan.is_empty() { "-" } else { "x" };
        let l: Vec<String> = h.yol.iter().map(|k| kare_adi(*k)).collect();
        l.join(ayrac)
    }

    pub fn tek_tasa_kaldi(&self) -> bool {
        let say = |kim: i8| self.t.iter().filter(|p| **p * kim > 0).count();
        say(1) == 1 && say(-1) == 1 && self.t.iter().any(|p| p.abs() == 2) && !self.vurus_var()
    }
}

impl Kural for Tahta {
    type H = Hamle;

    fn yasal(&self) -> Vec<Hamle> {
        let mut en = Vec::new();
        for (k, _) in self.benim() {
            let mut h = Hamle {
                yol: vec![k],
                alinan: vec![],
            };
            self.zincir(k, None, &mut h, &mut en);
        }
        if !en.is_empty() {
            return en;
        }
        for (k, dama) in self.benim() {
            for y in (0..4).filter(|y| dama || *y != self.geri()) {
                let mut x = kay(k, y);
                while let Some(v) = x.filter(|v| self.t[*v as usize] == 0) {
                    en.push(Hamle {
                        yol: vec![k, v],
                        alinan: vec![],
                    });
                    x = if dama { kay(v, y) } else { None };
                }
            }
        }
        en
    }

    fn oyna(&self, h: &Hamle) -> Tahta {
        let mut y = self.clone();
        let (n, v) = (h.yol[0] as usize, h.yol[h.yol.len() - 1] as usize);
        let p = self.t[n];
        y.t[n] = 0;
        for a in &h.alinan {
            y.t[*a as usize] = 0;
        }
        let son = if self.beyazda { v < 8 } else { v > 55 };
        y.t[v] = if son { 2 * p.signum() } else { p };
        let ilerledi = p.abs() == 1 && n / 8 != v / 8;
        y.yarim = if ilerledi || !h.alinan.is_empty() {
            0
        } else {
            self.yarim + 1
        };
        y.beyazda = !self.beyazda;
        y
    }

    fn deger(&self) -> i32 {
        let mut v = 0;
        let mut say = [0i32; 2];
        for (k, &p) in self.t.iter().enumerate() {
            if p == 0 {
                continue;
            }
            let r = if p > 0 { 7 - k / 8 } else { k / 8 } as i32;
            let c = (k % 8) as i32;
            say[usize::from(p < 0)] += 1;
            v += p.signum() as i32
                * if p.abs() == 2 {
                    420
                } else {
                    // İlerleyen taş değerlenir; kenardaki daha güvendedir.
                    100 + [0, 0, 2, 5, 9, 15, 26, 0][r as usize]
                        + if c == 0 || c == 7 { 4 } else { 0 }
                };
        }
        // Öndeyken taş değişmek iyidir.
        v += (say[0] - say[1]) * 60 / (say[0] + say[1]).max(1);
        v * self.taraf() as i32
    }

    fn vurus(&self, h: &Hamle) -> i32 {
        h.alinan
            .iter()
            .map(|a| 100 * self.t[*a as usize].abs() as i32)
            .sum()
    }
    fn zorda(&self) -> bool {
        self.vurus_var()
    }
    fn hamlesiz_kaybeder(&self) -> bool {
        true
    }
    fn berabere(&self) -> bool {
        self.yarim >= SESSIZ || self.tek_tasa_kaldi()
    }
    fn imza(&self) -> u64 {
        karma(
            self.t
                .iter()
                .map(|p| *p as u8)
                .chain([u8::from(self.beyazda)]),
        )
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn kur(l: &[(&str, i8)], beyazda: bool) -> Tahta {
        let mut t = Tahta::dizilis();
        t.t = [0; 64];
        t.beyazda = beyazda;
        for (k, p) in l {
            let b = k.as_bytes();
            t.t[((b'8' - b[1]) * 8 + b[0] - b'a') as usize] = *p;
        }
        t
    }
    fn yazilar(t: &Tahta) -> Vec<String> {
        let mut l: Vec<String> = t.yasal().iter().map(|h| t.yaz(h)).collect();
        l.sort();
        l
    }

    #[test]
    fn dizilis_ve_ilk_hamleler() {
        let t = Tahta::dizilis();
        // Yalnız öndeki sıra bir kare ilerleyebilir.
        assert_eq!(yazilar(&t).len(), 8);
        assert!(yazilar(&t).contains(&"a3-a4".to_string()));
        let y: Tahta = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!(y.imza(), t.imza());
    }

    #[test]
    fn tas_kurallari() {
        // Taş geri ve çapraz gitmez.
        let t = kur(&[("d4", 1), ("a8", -2)], true);
        assert_eq!(yazilar(&t), ["d4-c4", "d4-d5", "d4-e4"]);
        // Vuruş zorunlu, geri vurulmaz.
        let t = kur(&[("d4", 1), ("d5", -1), ("d3", -1), ("h1", 1)], true);
        assert_eq!(yazilar(&t), ["d4xd6"]);
        // En çok taşı alan yol zorunlu.
        let t = kur(
            &[("d4", 1), ("d5", -1), ("c6", -1), ("e4", -1), ("a1", 1)],
            true,
        );
        assert_eq!(yazilar(&t), ["d4xd6xb6"]);
        let y = t.oyna(&t.yasal()[0]);
        assert_eq!(y.t.iter().filter(|p| **p < 0).count(), 1);
        // Son sırada dama olur; siyah aşağı oynar.
        let t = kur(&[("a2", -1), ("h8", 1)], false);
        let y = t.oyna(t.yasal().iter().find(|h| t.yaz(h) == "a2-a1").unwrap());
        assert_eq!(y.t[56], -2);
    }

    #[test]
    fn dama_kurallari() {
        // Uzaktan vurur, arkasındaki her boş kareye iner.
        let t = kur(&[("a1", 2), ("a4", -1), ("h8", -1)], true);
        assert_eq!(yazilar(&t), ["a1xa5", "a1xa6", "a1xa7", "a1xa8"]);
        // Arka arkaya duran iki taş vurulmaz.
        let t = kur(&[("a1", 2), ("a4", -1), ("a5", -1)], true);
        assert!(t.yasal().iter().all(|h| h.alinan.is_empty()));
        // İki vuruş arasında geri dönülmez: a4'ten sonra aynı hattan aşağı inip a2'yi alamaz.
        let t = kur(&[("b3", 2), ("d3", -1), ("a3", -1)], true);
        assert!(t.yasal().iter().all(|h| h.alinan.len() == 1));
        // Alınan taş hemen kalktığı için aynı hattan yeniden geçilir.
        let t = kur(
            &[("d1", 2), ("d3", -1), ("e5", -1), ("g4", -1), ("e2", -1)],
            true,
        );
        assert!(
            t.yasal().iter().all(|h| h.alinan.len() >= 3),
            "{:?}",
            yazilar(&t)
        );
    }

    #[test]
    fn bitisler() {
        let t = kur(&[("a8", 2), ("h1", -2)], true);
        assert!(t.berabere());
        // Birer taş kalsa da vuruş varsa oyun sürer.
        assert!(!kur(&[("a8", 2), ("a3", -2)], true).berabere());
        assert!(!kur(&[("a3", 1), ("h6", -1)], true).berabere());
        // Kapalı kalan kaybeder.
        let t = kur(&[("a7", 1), ("a8", -2), ("b7", -2), ("c7", -2)], true);
        assert!(t.yasal().is_empty() && t.hamlesiz_kaybeder());
    }
}
