// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Diktenin sesi: Whisper'a gitmeden önce temizlenir (uğultu, uzun boşluk, kısık ses) ve mikrofonun
//! gözle görülür bir derdi varsa (çok kısık, patlıyor, gürültülü) kişiye söylenecek ipucu çıkarılır.

/// 30 ms (16 kHz).
const FRAME: usize = 480;

pub fn rms(samples: &[i16]) -> f64 {
    let sum: f64 = samples.iter().map(|s| (*s as f64).powi(2)).sum();
    (sum / samples.len().max(1) as f64).sqrt()
}

/// Pencerelerin seviyesi ve "ses" eşiği: gürültü tabanının 3 katı (sürekli konuşmada taban da yüksek olur:
/// o zaman tepenin dörtte biri), ama en az 80 (sessiz odada mikrofon cızırtısı ses sayılmasın; kısık
/// mikrofonda konuşma kaçmasın).
fn levels(samples: &[i16]) -> Option<(Vec<f64>, f64)> {
    let frames: Vec<f64> = samples.chunks(FRAME).map(rms).collect();
    let mut sorted = frames.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let (floor, peak) = (*sorted.get(sorted.len() / 5)?, *sorted.last()?);
    Some((frames, (floor * 3.0).min(peak * 0.25).max(80.0)))
}

/// Kaydın konuşma içeren bölümü (örnek aralığı). Eşiği aşan pencereler toplam ~0,2 sn'den azsa (tık, nefes,
/// sessizlik) konuşma yok. Bulunan aralığın iki yanına 0,3 sn pay bırakılır (sözcüğün başı/sonu kesilmesin).
pub fn speech_span(samples: &[i16]) -> Option<(usize, usize)> {
    const PAD: usize = 10;
    let (frames, thr) = levels(samples)?;
    let loud: Vec<usize> = (0..frames.len()).filter(|&i| frames[i] > thr).collect();
    if loud.len() < 7 {
        return None;
    }
    let a = loud[0].saturating_sub(PAD) * FRAME;
    let b = ((loud[loud.len() - 1] + 1 + PAD) * FRAME).min(samples.len());
    Some((a, b))
}

/// Whisper'a gidecek ses: 70 Hz altı (fan, masa titreşimi) süzülür, düşünürken verilen uzun aralar kısaltılır
/// (Whisper uzun boşlukta uydurur ya da sonrasını atlar), kısık ses duyulur seviyeye getirilir.
pub fn prepare(samples: &[i16]) -> Vec<i16> {
    crate::lecture::normalize(&squeeze_pauses(&highpass(samples)))
}

/// İkinci derece Butterworth yüksek geçiren süzgeç, 70 Hz (en kalın erkek sesinin temeli ~85 Hz).
fn highpass(s: &[i16]) -> Vec<i16> {
    let k = (std::f64::consts::PI * 70.0 / 16_000.0).tan();
    let norm = 1.0 / (1.0 + std::f64::consts::SQRT_2 * k + k * k);
    let (a1, a2) = (
        2.0 * (k * k - 1.0) * norm,
        (1.0 - std::f64::consts::SQRT_2 * k + k * k) * norm,
    );
    // İlk örnek geçmiş sayılır: sabit kayma (DC) baştaki bir "tık"a dönüşmesin.
    let first = s.first().map_or(0.0, |v| *v as f64);
    let (mut x1, mut x2, mut y1, mut y2) = (first, first, 0.0, 0.0);
    s.iter()
        .map(|v| {
            let x = *v as f64;
            let y = (x - 2.0 * x1 + x2) * norm - a1 * y1 - a2 * y2;
            (x2, x1, y2, y1) = (x1, x, y1, y);
            y.clamp(-32767.0, 32767.0) as i16
        })
        .collect()
}

/// 1,5 sn'den uzun aralar 0,8 sn'ye iner. Eşiğin epey altı "ara" sayılır: alçak sesle söylenen söz kesilmesin.
fn squeeze_pauses(s: &[i16]) -> Vec<i16> {
    const LONG: usize = 50;
    const KEEP: usize = 13;
    let Some((frames, thr)) = levels(s) else {
        return s.to_vec();
    };
    let quiet = thr * 0.6;
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < frames.len() {
        let run = frames[i..].iter().take_while(|f| **f < quiet).count();
        let at = |f: usize| (f * FRAME).min(s.len());
        if run >= LONG {
            out.extend_from_slice(&s[at(i)..at(i + KEEP)]);
            out.extend_from_slice(&s[at(i + run - KEEP)..at(i + run)]);
        } else {
            out.extend_from_slice(&s[at(i)..at(i + run.max(1))]);
        }
        i += run.max(1);
    }
    out
}

/// Mikrofonla ilgili, yazıyı bozacak kadar belirgin bir dert (ham kayıttan). Emin olunamazsa `None`.
pub fn mic_hint(samples: &[i16]) -> Option<&'static str> {
    let (frames, thr) = levels(samples)?;
    let clipped = samples
        .iter()
        .filter(|v| v.unsigned_abs() >= 32_600)
        .count();
    if clipped * 500 > samples.len() {
        return Some("Ses patlıyor: mikrofonu biraz uzaklaştır ya da seviyesini düşür.");
    }
    let mut loud: Vec<f64> = frames.iter().copied().filter(|f| *f > thr).collect();
    if loud.len() < 7 {
        return None;
    }
    loud.sort_by(|a, b| a.total_cmp(b));
    let speech = loud[loud.len() / 2];
    if speech < 260.0 {
        return Some(
            "Mikrofon çok kısık: yaklaş ya da Ayarlar → Ses ve mikrofon'dan seviyesini yükselt.",
        );
    }
    // Gürültü: kaydın en sessiz yerleri bile yüksek ve konuşmaya yakın. Arada belirgin bir seviye farkı
    // yoksa (kesintisiz ses) gürültü ölçülemez, bir şey söylenmez.
    let mut all = frames;
    all.sort_by(|a, b| a.total_cmp(b));
    let (noise, voice) = (all[all.len() / 10], all[all.len() * 9 / 10]);
    if noise > 250.0 && voice > noise * 1.8 && voice < noise * 5.0 {
        return Some("Arka plan gürültülü: fan, müzik ya da hoparlör sesi karışıyor.");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(n: usize, amp: f64, hz: f64) -> Vec<i16> {
        (0..n)
            .map(|i| (amp * (i as f64 * hz * std::f64::consts::TAU / 16_000.0).sin()) as i16)
            .collect()
    }

    #[test]
    fn ugultu_suzulur_konusma_kalir() {
        assert!(rms(&highpass(&tone(32_000, 5000.0, 20.0))[8_000..]) < 400.0);
        assert!(rms(&highpass(&tone(32_000, 5000.0, 200.0))[8_000..]) > 3300.0);
        // Sabit kayma sıfıra iner, başta sıçrama olmaz.
        assert!(highpass(&[4000; 1000]).iter().all(|v| v.abs() < 5));
    }

    #[test]
    fn uzun_ara_kisalir_kisa_ara_kalir() {
        let mut v = tone(16_000, 3000.0, 200.0);
        v.extend(vec![0i16; 16_000 * 5]);
        v.extend(tone(16_000, 3000.0, 200.0));
        let k = squeeze_pauses(&v);
        let ara = k.len() as f64 / 16_000.0 - 2.0;
        assert!((0.7..0.9).contains(&ara), "{ara}");
        // Alçak sesle söylenen söz (eşiğin hemen altı) ve 1 sn'lik ara dokunulmadan kalır.
        let mut v = tone(16_000, 3000.0, 200.0);
        v.extend(tone(32_000, 800.0, 200.0));
        v.extend(vec![0i16; 16_000]);
        v.extend(tone(16_000, 3000.0, 200.0));
        assert_eq!(squeeze_pauses(&v), v);
        assert!(squeeze_pauses(&[]).is_empty());
    }

    #[test]
    fn mikrofon_ipuclari() {
        let ile = |amp: f64, gurultu: f64| {
            let mut v = tone(16_000, gurultu, 300.0);
            v.extend(tone(16_000, amp, 200.0));
            mic_hint(&v)
        };
        assert_eq!(ile(5000.0, 20.0), None);
        assert!(ile(200.0, 10.0).unwrap().contains("kısık"));
        assert!(ile(60_000.0, 10.0).unwrap().contains("patlıyor"));
        assert!(ile(3500.0, 900.0).unwrap().contains("gürültülü"));
        // Baştan sona konuşma: gürültü ölçülemez, bir şey söylenmez.
        assert_eq!(mic_hint(&tone(48_000, 4000.0, 200.0)), None);
    }
}
