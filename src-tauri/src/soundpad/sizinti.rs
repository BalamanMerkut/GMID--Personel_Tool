// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Kabloya yazılan konuşma başka yerden de duyuluyor mu? Klip kaydı ve Discord'un tam ekran yayını, programların
//! **bütün** aygıtlara çaldığı sesi toplar; kabloya paylaşımlı yazılan konuşma da masaüstü sesi sayılır ve
//! mikrofonla birlikte iki kere gider. Motor bu yüzden kabloyu yalnız kendine ayırır (özel kullanım) ve gerçekten
//! karışmadığını kendi yazdığını yakalananla karşılaştırarak denetler.

use super::RATE;

/// Karşılaştırılan süre (sn).
pub const SURE: usize = 2;
const BOLEN: usize = 12;
const SN: usize = RATE as usize / BOLEN;

/// 4 kHz'e indirilmiş, ortalaması çıkarılmış son `SURE` saniye.
fn indir(s: &[f32]) -> Vec<f32> {
    let n = SURE * RATE as usize;
    let s = &s[s.len().saturating_sub(n)..];
    let mut v: Vec<f32> = s
        .chunks_exact(BOLEN)
        .map(|c| c.iter().sum::<f32>() / BOLEN as f32)
        .collect();
    let ort = v.iter().sum::<f32>() / v.len().max(1) as f32;
    v.iter_mut().for_each(|x| *x -= ort);
    v
}

/// Etkin seviye (0–1).
pub fn seviye(s: &[f32]) -> f32 {
    (s.iter().map(|v| v * v).sum::<f32>() / s.len().max(1) as f32).sqrt()
}

/// İki sesin sonları aynı an iken `yazilan`ın ortasındaki 1 sn, `duyulan`da ±0,45 sn içinde ne kadar aynen var
/// (0–1). Araya başka ses karışsa da konuşmanın payı kadar benzer çıkar.
pub fn benzerlik(yazilan: &[f32], duyulan: &[f32]) -> f32 {
    let (a, b) = (indir(yazilan), indir(duyulan));
    if a.len() < SURE * SN || b.len() < SURE * SN {
        return 0.0;
    }
    let kalip = &a[SN / 2..SN / 2 + SN];
    let ka: f32 = kalip.iter().map(|v| v * v).sum();
    let pay = SN * 45 / 100;
    (SN / 2 - pay..=SN / 2 + pay)
        .map(|i| {
            let p = &b[i..i + SN];
            let (mut ab, mut bb) = (0.0f32, 0.0f32);
            for (x, y) in kalip.iter().zip(p) {
                ab += x * y;
                bb += y * y;
            }
            ab.abs() / (ka * bb).sqrt().max(1e-9)
        })
        .fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Konuşmaya benzer: hece hece değişen, tizi kısılmış gürültü.
    fn konusma(tohum: u32, n: usize) -> Vec<f32> {
        let (mut x, mut y) = (tohum, 0.0f32);
        (0..n)
            .map(|i| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                y += 0.05 * ((x >> 8) as f32 / 8_388_608.0 - 1.0 - y);
                y * (i as f32 / 9000.0).sin().max(0.1)
            })
            .collect()
    }

    #[test]
    fn karisan_ses_yakalanir_baskasi_yakalanmaz() {
        let n = RATE as usize * 3;
        let a = konusma(1, n);
        let baska = konusma(77, n);
        // 180 ms gecikmeli, kısılmış ve üstüne kısık müzik binmiş.
        let gec = RATE as usize * 18 / 100;
        let karisik: Vec<f32> = (0..n)
            .map(|i| if i < gec { 0.0 } else { a[i - gec] * 0.4 } + baska[i] * 0.2)
            .collect();
        assert!(benzerlik(&a, &karisik) > 0.7);
        assert!(benzerlik(&a, &baska) < 0.3);
        assert_eq!(benzerlik(&a, &vec![0.0; n]), 0.0);
        assert_eq!(benzerlik(&a, &a[..1000]), 0.0);
        assert!(seviye(&a) > 0.0 && seviye(&[]) == 0.0);
    }
}
