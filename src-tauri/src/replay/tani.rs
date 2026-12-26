// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Uşağın adını (ve klip cümlesini) Whisper'sız tanıma. Kullanıcı sözü birkaç kez söyler, o söyleyişin ses izi saklanır; her sözün
//! başı bu izlerle karşılaştırılır (MFCC + zaman bükmeli eşleme). Bir sözün işi milisaniyeler sürer: her konuşma
//! yazıya dökülmez, Whisper yalnız ad duyulunca çalışır ve son sözü o söyler. Bu yüzden eşik cömerttir: yanlış
//! kabul bir kez boşuna yazı demektir, kaçırılan ad ise kullanıcının tekrar söylemesi.

use rustfft::{num_complex::Complex, Fft, FftPlanner};
use std::sync::Arc;

const SN: usize = 16_000;
const PENCERE: usize = 400;
const ADIM: usize = 160;
const FFT: usize = 512;
const MEL: usize = 24;
const KATSAYI: usize = 12;
/// Katsayılar ve değişimleri.
pub const BOY: usize = KATSAYI * 2;

pub type Iz = Vec<[f32; BOY]>;

/// Söz adla başlıyor olmalı: ad en geç bu kadar kare sonra başlar ("Hey Edgar" da olsun).
pub const BASTA: usize = 55;

fn mel(hz: f32) -> f32 {
    1127.0 * (1.0 + hz / 700.0).ln()
}

struct Cozumleyici {
    fft: Arc<dyn Fft<f32>>,
    hamming: Vec<f32>,
    suzgec: Vec<Vec<(usize, f32)>>,
}

impl Cozumleyici {
    fn new() -> Self {
        let (alt, ust) = (mel(120.0), mel(7000.0));
        let merkez = |i: usize| alt + (ust - alt) * i as f32 / (MEL + 1) as f32;
        let suzgec = (1..=MEL)
            .map(|i| {
                let (a, b, c) = (merkez(i - 1), merkez(i), merkez(i + 1));
                (1..FFT / 2)
                    .filter_map(|k| {
                        let m = mel(k as f32 * SN as f32 / FFT as f32);
                        let v = ((m - a) / (b - a)).min((c - m) / (c - b));
                        (v > 0.0).then_some((k, v))
                    })
                    .collect()
            })
            .collect();
        Self {
            fft: FftPlanner::new().plan_fft_forward(FFT),
            hamming: (0..PENCERE)
                .map(|i| {
                    let t = std::f32::consts::TAU * i as f32 / (PENCERE - 1) as f32;
                    0.54 - 0.46 * t.cos()
                })
                .collect(),
            suzgec,
        }
    }

    fn kare(&self, s: &[i16]) -> [f32; KATSAYI] {
        let mut b = vec![Complex::new(0.0f32, 0.0); FFT];
        for i in 0..PENCERE {
            let once = if i == 0 { s[0] } else { s[i - 1] };
            b[i].re = (s[i] as f32 - 0.97 * once as f32) * self.hamming[i];
        }
        self.fft.process(&mut b);
        let e: Vec<f32> = self
            .suzgec
            .iter()
            .map(|f| {
                let t: f32 = f.iter().map(|(k, v)| b[*k].norm_sqr() * v).sum();
                (t + 1e4).ln()
            })
            .collect();
        std::array::from_fn(|k| {
            let w = std::f32::consts::PI * (k + 1) as f32 / MEL as f32;
            let c: f32 = e
                .iter()
                .enumerate()
                .map(|(i, v)| v * (w * (i as f32 + 0.5)).cos())
                .sum();
            // Yüksek katsayılar küçüktür: hepsi benzer ağırlıkta olsun.
            c * (1.0 + 11.0 * (std::f32::consts::PI * (k + 1) as f32 / 22.0).sin()) / MEL as f32
        })
    }
}

/// Sesin izi: 10 ms'de bir kare.
pub fn iz(ses: &[i16]) -> Iz {
    thread_local!(static C: Cozumleyici = Cozumleyici::new());
    let c: Vec<[f32; KATSAYI]> = C.with(|c| {
        (0..(ses.len() + ADIM).saturating_sub(PENCERE) / ADIM)
            .map(|i| c.kare(&ses[i * ADIM..i * ADIM + PENCERE]))
            .collect()
    });
    degisimli(&c)
}

/// Katsayılara zaman içindeki değişimlerini ekler.
fn degisimli(c: &[[f32; KATSAYI]]) -> Iz {
    let al = |i: i32, k: usize| c[i.clamp(0, c.len() as i32 - 1) as usize][k];
    (0..c.len() as i32)
        .map(|i| {
            std::array::from_fn(|k| {
                if k < KATSAYI {
                    return c[i as usize][k];
                }
                let k = k - KATSAYI;
                (al(i + 1, k) - al(i - 1, k) + 2.0 * (al(i + 2, k) - al(i - 2, k))) * 0.3
            })
        })
        .collect()
}

/// Mikrofonun ve odanın rengi çıkarılır: katsayıların bu parçadaki ortalaması.
fn sadelestir(p: &[[f32; BOY]]) -> Iz {
    let mut o = [0.0f32; BOY];
    for k in p {
        for i in 0..KATSAYI {
            o[i] += k[i] / p.len() as f32;
        }
    }
    p.iter()
        .map(|k| std::array::from_fn(|i| k[i] - o[i]))
        .collect()
}

/// Örnek `a` ile parça `b`nin başı arasındaki uzaklık; `b`nin sonu serbesttir (ad daha hızlı ya da yavaş
/// söylenmiş olabilir). `gecme`: bundan büyükse sonuç önemsiz, erken bırakılır.
fn dtw(a: &[[f32; BOY]], b: &[[f32; BOY]], gecme: f32) -> f32 {
    let (n, m) = (a.len(), b.len());
    let bant = (n / 4).max(6) as i32;
    let mut onceki = vec![f32::MAX; m + 1];
    onceki[0] = 0.0;
    let mut en = f32::MAX;
    for i in 1..=n {
        let mut simdi = vec![f32::MAX; m + 1];
        let mut satir = f32::MAX;
        let alt = (i as i32 - bant).max(1) as usize;
        for j in alt..=(i + bant as usize).min(m) {
            let u: f32 = a[i - 1]
                .iter()
                .zip(&b[j - 1])
                .map(|(x, y)| (x - y) * (x - y))
                .sum::<f32>()
                .sqrt();
            let e = (onceki[j - 1] + 2.0 * u)
                .min(onceki[j] + u * 1.2)
                .min(simdi[j - 1] + u * 1.2);
            simdi[j] = e;
            satir = satir.min(e);
        }
        if satir / (2 * n) as f32 > gecme {
            return f32::MAX;
        }
        onceki = simdi;
    }
    for (j, v) in onceki.iter().enumerate().skip(1) {
        en = en.min(v / (n + j) as f32);
    }
    en
}

/// Bir kişinin adı söyleyişleri arasındaki olağan uzaklık (gerçek konuşmacılarda ölçüldü).
const OLAGAN: f32 = 5.7;
/// Kabul payı: 19 konuşmacıda üç örnekle iki heceli ad 100'de 95 duyuldu, başka sözlerin 100'de 4-6'sı geçti.
const PAY: f32 = 1.2;

/// Öğretilmiş ad.
#[derive(Clone, Default, PartialEq)]
pub struct Tanima {
    ornek: Vec<Iz>,
    esik: f32,
}

impl Tanima {
    /// Örnekler yalnız adı içerir (baş ve son sessizliği kırpılmış). Birbirine benzemiyorlarsa `None`.
    pub fn yeni(ornek: Vec<Iz>) -> Option<Tanima> {
        let mut u: Vec<f32> = (0..ornek.len())
            .map(|i| {
                let oteki: Vec<&Iz> = (0..ornek.len())
                    .filter(|j| *j != i)
                    .map(|j| &ornek[j])
                    .collect();
                en_yakin(&oteki, &ornek[i], BASTA)
            })
            .collect();
        u.sort_by(f32::total_cmp);
        let orta = *u.get(u.len() / 2)?;
        (orta < OLAGAN * 1.7).then(|| Tanima {
            esik: (orta.clamp(4.5, 7.5) + OLAGAN) / 2.0 * PAY,
            ornek,
        })
    }

    /// Öğretilen söz seste geçiyor mu? `en_gec`: en geç kaçıncı karede (10 ms) başlayabilir.
    pub fn duydu(&self, ses: &[i16], en_gec: usize) -> bool {
        // Sözün başlayabileceği yer ve en uzun örnek: gerisine bakılmaz.
        let en = self.ornek.iter().map(Vec::len).max().unwrap_or(0) * 5 / 4 + 8;
        let son = en_gec.saturating_add(en).saturating_mul(ADIM);
        let s = iz(&ses[..ses.len().min(son.saturating_add(PENCERE))]);
        en_yakin(&self.ornek.iter().collect::<Vec<_>>(), &s, en_gec) <= self.esik
    }
}

fn en_yakin(ornek: &[&Iz], s: &Iz, en_gec: usize) -> f32 {
    let mut en = f32::MAX;
    for o in ornek {
        let a = sadelestir(o);
        for bas in (0..=en_gec.min(s.len())).step_by(2) {
            if bas + o.len() * 3 / 5 > s.len() {
                break;
            }
            let b = sadelestir(&s[bas..(bas + o.len() * 5 / 4).min(s.len())]);
            en = en.min(dtw(&a, &b, en));
        }
    }
    en
}

/// Kaydın başındaki ve sonundaki sessizlik atılır.
pub fn kirp(s: &[i16]) -> &[i16] {
    let d: Vec<f64> = s.chunks(ADIM).map(crate::dictation::sound::rms).collect();
    let esik = d.iter().copied().fold(0.0, f64::max) * 0.08;
    let bas = d.iter().position(|v| *v > esik).unwrap_or(0);
    let son = d.iter().rposition(|v| *v > esik).unwrap_or(0) + 4;
    &s[bas.saturating_sub(3) * ADIM..(son * ADIM).min(s.len())]
}

/// Saklanan hâli: karelerin katsayıları peş peşe, yüzde bir duyarlıkla (değişimler yeniden hesaplanır). Sesin
/// kendisi saklanmaz.
pub fn sakla(ses: &[i16]) -> Vec<i32> {
    iz(ses)
        .iter()
        .flat_map(|k| k[..KATSAYI].iter().map(|v| (v * 100.0).round() as i32))
        .collect()
}

pub fn geri(s: &[i32]) -> Iz {
    let c: Vec<[f32; KATSAYI]> = s
        .chunks_exact(KATSAYI)
        .map(|k| std::array::from_fn(|i| k[i] as f32 / 100.0))
        .collect();
    degisimli(&c)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hece hece değişen, sese benzeyen bir işaret: her hecede başka iki tını.
    fn soz(heceler: &[(f32, f32)], hiz: f32, perde: f32) -> Vec<i16> {
        let n = (2400.0 / hiz) as usize;
        let (mut cikan, mut faz) = (Vec::new(), 0.0f32);
        for (f1, f2) in heceler {
            for i in 0..n {
                faz += perde / SN as f32;
                let zarf = (std::f32::consts::PI * i as f32 / n as f32).sin();
                let v: f32 = (1..40)
                    .map(|h| {
                        let f = h as f32 * perde;
                        let guc = |m: f32| (-((f - m) / 160.0).powi(2)).exp();
                        (guc(*f1) + 0.6 * guc(*f2) + 0.01)
                            * (std::f32::consts::TAU * faz * h as f32).sin()
                    })
                    .sum();
                cikan.push((v * zarf * 4000.0) as i16);
            }
        }
        cikan
    }

    const AD: [(f32, f32); 2] = [(450.0, 1900.0), (750.0, 1200.0)];

    #[test]
    fn ogretilen_ad_duyulur_baskasi_duyulmaz() {
        let ornek = |h: f32, p: f32| geri(&sakla(kirp(&soz(&AD, h, p))));
        let t = Tanima::yeni(vec![
            ornek(1.0, 120.0),
            ornek(1.1, 126.0),
            ornek(0.93, 115.0),
        ])
        .expect("örnekler benzer");
        let devam = [(300.0, 2300.0), (400.0, 800.0), (650.0, 1700.0)];
        let mut s = vec![0; 3200];
        s.extend(soz(&AD, 1.04, 122.0));
        s.extend(soz(&devam, 1.0, 122.0));
        assert!(t.duydu(&s, BASTA));
        assert!(!t.duydu(&soz(&devam, 1.0, 122.0), BASTA));
        // Adı sonda geçen söz yalnız aranan yer genişse bulunur.
        let mut s = soz(&[devam, devam].concat(), 1.0, 120.0);
        s.extend(soz(&AD, 1.0, 120.0));
        assert!(!t.duydu(&s, BASTA));
        assert!(t.duydu(&s, usize::MAX));
        assert!(!t.duydu(&[], BASTA));
    }

    #[test]
    fn birbirine_benzemeyen_ornek_ogretilmez() {
        let k = |h: &[(f32, f32)]| iz(&soz(h, 1.0, 120.0));
        let baska = [(300.0, 2300.0), (300.0, 800.0)];
        let ucuncu = [(800.0, 1100.0), (350.0, 2600.0)];
        assert!(Tanima::yeni(vec![k(&AD), k(&baska), k(&ucuncu)]).is_none());
        assert!(Tanima::yeni(vec![]).is_none());
        assert!(Tanima::yeni(vec![k(&AD)]).is_none());
    }
}
