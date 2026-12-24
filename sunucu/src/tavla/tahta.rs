// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Tavla tahtası: kurallar ve bilgisayarın hamle seçimi (saf kod, zamanla ve altınla ilgisi yok).
//!
//! Yerler oyuncunun kendi gözünden sayılır: 1-6 evi, 24 en uzak kapı, 25 kırık, 0 toplanan. 0 numaralı oyuncu
//! 24'ten 1'e, 1 numaralı ters yönde gider.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const KIRIK: u8 = 25;

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Tahta {
    /// Artı: 0. oyuncunun pulları, eksi: 1. oyuncunun.
    pub kapi: [i8; 24],
    pub kirik: [u8; 2],
    pub toplanan: [u8; 2],
}

/// Bir pulun tek zarla gidişi (oyuncunun gözünden yerler).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Adim {
    pub nerden: u8,
    pub zar: u8,
    pub nereye: u8,
}

fn sira(i: usize, p: u8) -> usize {
    if i == 0 {
        p as usize - 1
    } else {
        24 - p as usize
    }
}

impl Tahta {
    pub fn dizilis() -> Tahta {
        let mut t = Tahta {
            kapi: [0; 24],
            kirik: [0; 2],
            toplanan: [0; 2],
        };
        for (p, n) in [(24u8, 2i8), (13, 5), (8, 3), (6, 5)] {
            t.kapi[sira(0, p)] += n;
            t.kapi[sira(1, p)] -= n;
        }
        t
    }

    /// `i` oyuncusunun `p` yerindeki pul sayısı; rakibinki eksi.
    pub fn say(&self, i: usize, p: u8) -> i8 {
        let n = self.kapi[sira(i, p)];
        if i == 0 {
            n
        } else {
            -n
        }
    }

    fn koy(&mut self, i: usize, p: u8, n: i8) {
        self.kapi[sira(i, p)] += if i == 0 { n } else { -n };
    }

    /// Bitirmek için gereken toplam sayı.
    pub fn uzaklik(&self, i: usize) -> i32 {
        i32::from(self.kirik[i]) * 25
            + (1..=24)
                .map(|p| i32::from(self.say(i, p).max(0)) * i32::from(p))
                .sum::<i32>()
    }

    /// En gerideki pul (kırık 25); hepsi toplandıysa 0.
    fn en_geri(&self, i: usize) -> u8 {
        if self.kirik[i] > 0 {
            return KIRIK;
        }
        (1..=24).rev().find(|&p| self.say(i, p) > 0).unwrap_or(0)
    }

    /// Bu pul bu zarla nereye gider; gidemiyorsa `None`.
    pub fn gider(&self, i: usize, nerden: u8, zar: u8) -> Option<Adim> {
        let var = match nerden {
            KIRIK => self.kirik[i] > 0,
            1..=24 => self.kirik[i] == 0 && self.say(i, nerden) > 0,
            _ => false,
        };
        if !var {
            return None;
        }
        let nereye = if nerden > zar {
            let p = nerden - zar;
            if self.say(i, p) < -1 {
                return None;
            }
            p
        } else {
            // Toplama: bütün pullar evde; zar büyükse yalnız en gerideki pul.
            let geri = self.en_geri(i);
            if geri > 6 || (nerden != zar && nerden != geri) {
                return None;
            }
            0
        };
        Some(Adim {
            nerden,
            zar,
            nereye,
        })
    }

    /// Pulu oynatır; rakibin açık pulunu kırdıysa `true`.
    pub fn oynat(&mut self, i: usize, a: Adim) -> bool {
        if a.nerden == KIRIK {
            self.kirik[i] -= 1;
        } else {
            self.koy(i, a.nerden, -1);
        }
        if a.nereye == 0 {
            self.toplanan[i] += 1;
            return false;
        }
        let kirdi = self.say(i, a.nereye) == -1;
        if kirdi {
            self.koy(i, a.nereye, 1);
            self.kirik[1 - i] += 1;
        }
        self.koy(i, a.nereye, 1);
        kirdi
    }

    fn adimlar(&self, i: usize, zarlar: &[u8]) -> Vec<Adim> {
        let mut l = Vec::new();
        for (k, &z) in zarlar.iter().enumerate() {
            if zarlar[..k].contains(&z) {
                continue;
            }
            l.extend((1..=KIRIK).rev().filter_map(|p| self.gider(i, p, z)));
        }
        l
    }

    /// Bu zarlarla en çok kaç zar oynanabilir.
    fn en_cok(&self, i: usize, zarlar: &[u8]) -> usize {
        let mut en = 0;
        for a in self.adimlar(i, zarlar) {
            let mut t = self.clone();
            t.oynat(i, a);
            en = en.max(1 + t.en_cok(i, &eksilt(zarlar, a.zar)));
            if en == zarlar.len() {
                break;
            }
        }
        en
    }

    /// Kurala uyan ilk adımlar: oynanabilen en çok zar oynanır; ikisinden yalnız biri oynanabiliyorsa büyüğü.
    pub fn yasal(&self, i: usize, zarlar: &[u8]) -> Vec<Adim> {
        let l = self.adimlar(i, zarlar);
        if l.is_empty() || zarlar.len() < 2 {
            return l;
        }
        let deger: Vec<usize> = l
            .iter()
            .map(|&a| {
                let mut t = self.clone();
                t.oynat(i, a);
                1 + t.en_cok(i, &eksilt(zarlar, a.zar))
            })
            .collect();
        let en = deger.iter().copied().max().unwrap_or(0);
        let mut uygun: Vec<Adim> = l
            .iter()
            .zip(&deger)
            .filter(|(_, &d)| d == en)
            .map(|(a, _)| *a)
            .collect();
        if en == 1 {
            let buyuk = uygun.iter().map(|a| a.zar).max().unwrap_or(0);
            uygun.retain(|a| a.zar == buyuk);
        }
        uygun
    }

    /// Tek pulla yapılabilecek bütün gidişler: tek zarla ya da aynı pulla art arda birkaç zarla.
    pub fn gidisler(&self, i: usize, zarlar: &[u8]) -> Vec<(u8, u8, Vec<u8>)> {
        // (nerden, nereye, zarlar, kırılan)
        let mut l: Vec<(u8, u8, Vec<u8>, u8)> = Vec::new();
        for a in self.yasal(i, zarlar) {
            self.zincir(i, a, a.nerden, zarlar, Vec::new(), 0, &mut l);
        }
        l.into_iter().map(|(n, m, z, _)| (n, m, z)).collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn zincir(
        &self,
        i: usize,
        a: Adim,
        bas: u8,
        zarlar: &[u8],
        mut yol: Vec<u8>,
        mut kirilan: u8,
        l: &mut Vec<(u8, u8, Vec<u8>, u8)>,
    ) {
        let mut t = self.clone();
        kirilan += u8::from(t.oynat(i, a));
        yol.push(a.zar);
        match l.iter_mut().find(|x| x.0 == bas && x.1 == a.nereye) {
            // Aynı yere iki yoldan gidiliyorsa az zarlı olan, eşitse çok kıran.
            Some(x) if (yol.len(), 9 - kirilan) < (x.2.len(), 9 - x.3) => {
                *x = (bas, a.nereye, yol.clone(), kirilan)
            }
            Some(_) => {}
            None => l.push((bas, a.nereye, yol.clone(), kirilan)),
        }
        let kalan = eksilt(zarlar, a.zar);
        if a.nereye == 0 || kalan.is_empty() {
            return;
        }
        for b in t.yasal(i, &kalan) {
            if b.nerden == a.nereye {
                t.zincir(i, b, bas, &kalan, yol.clone(), kirilan, l);
            }
        }
    }

    /// Bilgisayarın seçtiği adımlar (oynanamıyorsa boş).
    pub fn sec(&self, i: usize, zarlar: &[u8]) -> Vec<Adim> {
        let mut gorulen = HashSet::new();
        let mut en: Option<(f64, Vec<Adim>)> = None;
        self.tara(i, zarlar, &mut Vec::new(), &mut gorulen, &mut en);
        en.map(|x| x.1).unwrap_or_default()
    }

    fn tara(
        &self,
        i: usize,
        zarlar: &[u8],
        yol: &mut Vec<Adim>,
        gorulen: &mut HashSet<(Tahta, Vec<u8>)>,
        en: &mut Option<(f64, Vec<Adim>)>,
    ) {
        if !gorulen.insert((self.clone(), zarlar.to_vec())) {
            return;
        }
        let l = self.yasal(i, zarlar);
        if l.is_empty() {
            if !yol.is_empty() {
                let d = self.deger(i);
                if en.as_ref().is_none_or(|e| d > e.0) {
                    *en = Some((d, yol.clone()));
                }
            }
            return;
        }
        for a in l {
            let mut t = self.clone();
            t.oynat(i, a);
            yol.push(a);
            t.tara(i, &eksilt(zarlar, a.zar), yol, gorulen, en);
            yol.pop();
        }
    }

    /// Tahtanın `i` için değeri: yarış farkı, açık pulların kırılma tehlikesi, kapılar ve art arda kapı (duvar).
    fn deger(&self, i: usize) -> f64 {
        /// 36 zardan kaçı bu uzaklıktaki açık pulu kırar.
        const VURUS: [f64; 25] = [
            0., 11., 12., 14., 15., 15., 17., 6., 6., 5., 3., 2., 3., 0., 0., 1., 1., 0., 1., 0.,
            1., 0., 0., 0., 1.,
        ];
        /// Kapının değeri (kendi evinden uzağa).
        const KAPI: [f64; 25] = [
            0., 1., 2.5, 5., 7., 8., 6.5, 6., 4., 2.5, 2., 2., 1.5, 1., 1., 1., 1., 1.5, 4., 4.,
            5.5, 5.5, 4., 2., 1.,
        ];
        let r = 1 - i;
        let mut d = f64::from(self.uzaklik(r) - self.uzaklik(i)) + f64::from(self.toplanan[i]) * 2.;
        let bende = |p: u8| self.say(i, p).max(0);
        // Rakibin en gerideki pulu, benim gözümden (kırık 0).
        let rakip_geri = 25 - self.en_geri(r);
        let temas = self.toplanan[r] < 15 && rakip_geri < self.en_geri(i);
        if !temas {
            // Yarış: eve girmek ve toplamak; evde boş kapı bırakmamak.
            for p in 1..=24u8 {
                if p > 6 {
                    d -= f64::from(bende(p)) * 1.5;
                }
            }
            d -= f64::from(bende(1)) * 0.6 + f64::from(bende(2)) * 0.3;
            return d;
        }
        let ev_kapisi = (1..=6).filter(|&p| self.say(r, p) >= 2).count() as f64;
        let evim = (1..=6).filter(|&p| bende(p) >= 2).count() as f64;
        let mut dizi = 0;
        for p in 1..=24u8 {
            let n = bende(p);
            if n >= 2 {
                d += KAPI[p as usize];
                // Yığılma boşa giden puldur.
                d -= f64::from((n - 3).max(0)) * 1.5;
                dizi += 1;
                if dizi >= 3 && rakip_geri < p {
                    d += f64::from(dizi) * 2.;
                }
            } else {
                dizi = 0;
            }
            if n == 1 {
                let mut kurtul = 1.0;
                if self.kirik[r] > 0 && p < 25 {
                    kurtul *= 1. - VURUS[p as usize] / 36.;
                }
                for q in 1..p {
                    if self.say(i, q) < 0 {
                        kurtul *= 1. - VURUS[(p - q) as usize] / 36.;
                    }
                }
                d -= (1. - kurtul) * (f64::from(25 - p) + 6. + ev_kapisi * 5.);
            }
        }
        d += f64::from(self.kirik[r]) * (4. + evim * 5.);
        d -= f64::from(self.kirik[i]) * (4. + ev_kapisi * 5.);
        d
    }
}

pub fn eksilt(zarlar: &[u8], z: u8) -> Vec<u8> {
    let mut l = zarlar.to_vec();
    if let Some(k) = l.iter().position(|&x| x == z) {
        l.remove(k);
    }
    l
}

#[cfg(test)]
mod testler {
    use super::*;

    fn bos() -> Tahta {
        Tahta {
            kapi: [0; 24],
            kirik: [0; 2],
            toplanan: [0; 2],
        }
    }
    /// (yer, sayı) listesiyle kurar; kalan pullar toplanmış sayılır.
    fn kur(a: &[(u8, i8)], b: &[(u8, i8)]) -> Tahta {
        let mut t = bos();
        for (i, l) in [a, b].into_iter().enumerate() {
            let mut n = 0;
            for &(p, k) in l {
                if p == KIRIK {
                    t.kirik[i] = k as u8;
                } else {
                    t.koy(i, p, k);
                }
                n += k;
            }
            t.toplanan[i] = 15 - n as u8;
        }
        t
    }
    fn pul(t: &Tahta, i: usize) -> i32 {
        (1..=24).map(|p| i32::from(t.say(i, p).max(0))).sum::<i32>()
            + i32::from(t.kirik[i])
            + i32::from(t.toplanan[i])
    }

    #[test]
    fn dizilis_167() {
        let t = Tahta::dizilis();
        for i in 0..2 {
            assert_eq!((t.uzaklik(i), pul(&t, i)), (167, 15));
            assert_eq!(t.say(i, 6), 5);
            assert_eq!(t.say(1 - i, 6), 5);
        }
        // Rakibin 24'ü benim 1'im.
        assert_eq!(t.say(0, 1), -2);
    }

    #[test]
    fn kapali_kapi_ve_kirma() {
        let mut t = kur(&[(8, 2), (6, 1)], &[(25 - 4, 2), (25 - 5, 1)]);
        assert!(t.gider(0, 8, 4).is_none()); // 4 numarada iki pul var
        let a = t.gider(0, 8, 3).unwrap();
        assert!(t.oynat(0, a));
        assert_eq!((t.say(0, 5), t.kirik[1]), (1, 1));
        // Kırığı olan önce onu sokar: 1. oyuncu yalnız 25'ten.
        assert!(t.yasal(1, &[3, 2]).iter().all(|x| x.nerden == KIRIK));
    }

    #[test]
    fn gele() {
        let t = kur(
            &[(KIRIK, 1), (6, 2)],
            &[(6, 2), (5, 2), (4, 2), (3, 2), (2, 2), (1, 2)],
        );
        for z in 1..=6 {
            assert!(t.yasal(0, &[z, z, z, z]).is_empty());
        }
        assert!(t.sec(0, &[6, 5]).is_empty());
    }

    #[test]
    fn toplama() {
        let t = kur(&[(5, 1), (3, 2), (1, 1)], &[(24, 2)]);
        let c = |z| -> Vec<(u8, u8)> {
            t.yasal(0, &[z])
                .iter()
                .map(|a| (a.nerden, a.nereye))
                .collect()
        };
        assert_eq!(c(6), [(5, 0)]); // büyük zar en gerideki pulu toplar
        assert_eq!(c(4), [(5, 1)]); // küçük zar evde oynanır
        assert_eq!(c(3), [(5, 2), (3, 0)]);
        // Dışarıda pul varken toplanmaz.
        let t = kur(&[(7, 1), (2, 2)], &[(24, 2)]);
        assert_eq!(t.yasal(0, &[2]).len(), 1);
    }

    #[test]
    fn en_cok_zar_ve_buyuk_zar_kurali() {
        // Tek pul: 6 ya da 5 oynanır ama ikisi birden olmaz → 6.
        let t = kur(&[(20, 1)], &[(25 - 9, 2), (25 - 3, 2)]);
        assert!(t.gider(0, 20, 6).is_some() && t.gider(0, 20, 5).is_some());
        let l = t.yasal(0, &[6, 5]);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].zar, 6);
        // İki zarı da oynatan yol varken tek zarda kalan yol yasak: 20→14 (6) sonra 13 kapalı olsa da 5 başka
        // pulla oynanabiliyorsa zorunludur.
        let t = kur(&[(20, 1), (4, 1)], &[(25 - 18, 2), (25 - 2, 2)]);
        for a in t.yasal(0, &[2, 1]) {
            let mut u = t.clone();
            u.oynat(0, a);
            assert!(!u.yasal(0, &eksilt(&[2, 1], a.zar)).is_empty());
        }
    }

    #[test]
    fn ayni_pulla_iki_zar() {
        let t = Tahta::dizilis();
        let g = t.gidisler(0, &[6, 5]);
        assert!(g.contains(&(24, 13, vec![6, 5])));
        assert!(g.contains(&(13, 7, vec![6])));
        // 24→19 kapalı: 5'le başlayan zincir yok.
        assert!(!g.iter().any(|x| x.0 == 24 && x.1 == 19));
        // Çiftte aynı pul dört kez gider.
        let g = t.gidisler(0, &[2, 2, 2, 2]);
        assert!(g.contains(&(13, 5, vec![2, 2, 2, 2])));
    }

    /// Rastgele yasal hamle.
    fn rastgele(t: &Tahta, i: usize, zarlar: &[u8], r: &mut crate::poker::Rng) -> Tahta {
        let (mut t, mut z) = (t.clone(), zarlar.to_vec());
        loop {
            let l = t.yasal(i, &z);
            if l.is_empty() {
                return t;
            }
            let a = l[r.alt(l.len())];
            t.oynat(i, a);
            z = eksilt(&z, a.zar);
        }
    }

    #[test]
    fn bilgisayar_rastgeleyi_ezer_pul_kaybolmaz() {
        let mut r = crate::poker::Rng::tohum(7);
        let mut kazandi = 0;
        for n in 0..60 {
            let mut t = Tahta::dizilis();
            let mut i = n % 2;
            for tur in 0.. {
                assert!(tur < 2000);
                let (a, b) = (r.alt(6) as u8 + 1, r.alt(6) as u8 + 1);
                let z = if a == b { vec![a; 4] } else { vec![a, b] };
                if i == 0 {
                    for a in t.clone().sec(0, &z) {
                        assert!(t.gider(0, a.nerden, a.zar) == Some(a));
                        t.oynat(0, a);
                    }
                } else {
                    t = rastgele(&t, 1, &z, &mut r);
                }
                assert_eq!((pul(&t, 0), pul(&t, 1)), (15, 15));
                if t.toplanan[i] == 15 {
                    kazandi += usize::from(i == 0);
                    break;
                }
                i = 1 - i;
            }
        }
        assert!(kazandi >= 55, "{kazandi}/60");
    }
}
