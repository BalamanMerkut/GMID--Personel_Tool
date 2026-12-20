// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Görüntü ve ses ayrı ffmpeg'lerde kaydedilir (aynı ffmpeg'de ses geride kalınca görüntüyü bekletiyor,
//! klip kesik kesik oluyordu). Kaydederken ikisi duvar saatine göre hizalanır:
//! - görüntünün 0. saniyesinin anı, ffmpeg'in ilerleme akışından (o an yazılmış süre) çıkar;
//! - sesin 0. saniyesi, ses yazıcılarının başladığı andır;
//! - her parçanın kendi zamanındaki başlangıcı `-segment_list` (csv) dosyasından okunur.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// ffmpeg ilerleme akışından çıkanlar.
#[derive(Default)]
pub struct Progress {
    /// Görüntünün 0. saniyesine denk gelen an (en erken tahmin: gecikmeler hep geç gösterir).
    pub zero: Option<Instant>,
    /// Ölçülen kare hızı.
    pub fps: Option<u32>,
    sample: Option<(u64, Instant)>,
}

pub type SharedProgress = Arc<Mutex<Progress>>;

impl Progress {
    /// Bir ilerleme bloğu (`now`: geldiği an).
    pub fn feed(&mut self, now: Instant, frame: Option<u64>, out_us: Option<i64>) {
        if let Some(us) = out_us.filter(|&u| u > 0) {
            if let Some(z) = now.checked_sub(Duration::from_micros(us as u64)) {
                if self.zero.map_or(true, |old| z < old) {
                    self.zero = Some(z);
                }
            }
        }
        if let Some(f) = frame {
            match self.sample {
                Some((f0, t0)) if now.duration_since(t0) >= Duration::from_secs(2) => {
                    let dt = now.duration_since(t0).as_secs_f64();
                    self.fps = Some((f.saturating_sub(f0) as f64 / dt).round() as u32);
                    self.sample = Some((f, now));
                }
                None => self.sample = Some((f, now)),
                _ => {}
            }
        }
    }
}

/// ffmpeg'in `-progress` ile bağlanacağı yerel bağlantı noktası ve adresi.
pub fn listen() -> Result<(std::net::TcpListener, String), String> {
    let l = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = l.local_addr().map_err(|e| e.to_string())?.port();
    Ok((l, super::audio::url(port)))
}

/// İlerleme akışını ffmpeg kapanana kadar okur (arka planda).
pub fn read(l: std::net::TcpListener, p: SharedProgress) {
    std::thread::spawn(move || {
        let Some(c) = super::audio::accept(&l, &AtomicBool::new(false)) else {
            return;
        };
        let (mut frame, mut out) = (None, None);
        for line in BufReader::new(c).lines() {
            let Ok(line) = line else { break };
            if let Some(v) = line.strip_prefix("frame=") {
                frame = v.trim().parse().ok();
            } else if let Some(v) = line.strip_prefix("out_time_us=") {
                out = v.trim().parse().ok();
            } else if line.starts_with("progress=") {
                p.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .feed(Instant::now(), frame, out);
            }
        }
    });
}

/// `-segment_list` csv satırları: (ad, başlangıç sn, bitiş sn), eskiden yeniye.
pub fn parse_list(s: &str) -> Vec<(String, f64, f64)> {
    s.lines()
        .filter_map(|l| {
            let mut it = l.trim().rsplitn(3, ',');
            let end = it.next()?.parse().ok()?;
            let start = it.next()?.parse().ok()?;
            Some((it.next()?.to_string(), start, end))
        })
        .collect()
}

/// Halkadaki parçalar, eskiden yeniye, kendi zamanlarındaki başlangıçlarıyla. Bitmişler listeden, şu an
/// yazılan (en yeni) parçanın başlangıcı listedeki son bitişten. `segs`: diskteki dolu parçalar.
pub fn ring(segs: &[(PathBuf, SystemTime)], list: &[(String, f64, f64)]) -> Vec<(PathBuf, f64)> {
    let Some((cur, _)) = segs.iter().max_by_key(|(_, t)| *t) else {
        return Vec::new();
    };
    let dir = cur.parent().unwrap_or(Path::new("."));
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    let cur_name = name(cur).unwrap_or_default();
    let exists = |n: &str| segs.iter().any(|(p, _)| name(p).as_deref() == Some(n));
    // Parça tam bitip yenisi henüz boşken: en yeni dolu parça listenin sonuncusudur.
    if list.last().is_some_and(|(n, _, _)| *n == cur_name) {
        return list
            .iter()
            .filter(|(n, _, _)| exists(n))
            .map(|(n, s, _)| (dir.join(n), *s))
            .collect();
    }
    let mut out: Vec<(PathBuf, f64)> = list
        .iter()
        .filter(|(n, _, _)| *n != cur_name && exists(n))
        .map(|(n, s, _)| (dir.join(n), *s))
        .collect();
    out.push((cur.clone(), list.last().map_or(0.0, |(_, _, e)| *e)));
    out
}

/// `t` (sesin zamanında) hangi ses parçasına düşüyor: (sıra, parçanın başından uzaklık sn; eksiyse ses
/// görüntüden sonra başlamış).
pub fn align(t: f64, parts: &[(PathBuf, f64)]) -> (usize, f64) {
    let i = parts.iter().rposition(|(_, s)| *s <= t).unwrap_or(0);
    (i, t - parts.get(i).map_or(0.0, |(_, s)| *s))
}

/// `a - b` saniye (eksi olabilir).
pub fn secs_between(a: Instant, b: Instant) -> f64 {
    if a >= b {
        (a - b).as_secs_f64()
    } else {
        -(b - a).as_secs_f64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_finds_zero_and_fps() {
        let t = Instant::now();
        let mut p = Progress::default();
        p.feed(t + Duration::from_secs(3), Some(0), Some(2_900_000));
        p.feed(t + Duration::from_secs(5), Some(288), Some(4_950_000));
        // En erken tahmin kalır (geç gelen blok gecikmeyi büyütür).
        assert_eq!(p.zero, Some(t + Duration::from_millis(50)));
        assert_eq!(p.fps, Some(144));
        p.feed(t + Duration::from_secs(6), Some(400), Some(-5));
        assert_eq!(p.zero, Some(t + Duration::from_millis(50)));
    }

    #[test]
    fn ring_uses_list_times_and_current_part() {
        let list =
            parse_list("parca002.ts,10.000000,15.000000\nparca000.ts,15.000000,20.000000\nbozuk\n");
        assert_eq!(list.len(), 2);
        let t = SystemTime::UNIX_EPOCH;
        let seg = |n: &str, s: u64| (PathBuf::from("d").join(n), t + Duration::from_secs(s));
        // Şu an parca001 yazılıyor (listede yok), başlangıcı listenin son bitişi.
        let segs = vec![
            seg("parca002.ts", 15),
            seg("parca000.ts", 20),
            seg("parca001.ts", 22),
        ];
        let r = ring(&segs, &list);
        let starts: Vec<f64> = r.iter().map(|(_, s)| *s).collect();
        assert_eq!(starts, vec![10.0, 15.0, 20.0]);
        assert!(r[2].0.ends_with("parca001.ts"));
        // Halka başa sardı: yazılan parçanın eski kaydı listede olsa da atılır.
        let list2 = parse_list("parca001.ts,5,10\nparca002.ts,10,15\nparca000.ts,15,20\n");
        assert_eq!(ring(&segs, &list2).len(), 3);
        // Yeni parça henüz boş: en yeni dolu parça listenin sonuncusu.
        let segs3 = vec![seg("parca002.ts", 15), seg("parca000.ts", 20)];
        let r3 = ring(&segs3, &list);
        assert_eq!(
            r3.iter().map(|(_, s)| *s).collect::<Vec<_>>(),
            vec![10.0, 15.0]
        );
        // Liste yok (ilk parça): tek parça, 0'dan.
        assert_eq!(ring(&segs3[..1], &[])[0].1, 0.0);
    }

    #[test]
    fn audio_is_aligned_to_video_start() {
        let p = |s: f64| (PathBuf::from("a"), s);
        let parts = vec![p(0.0), p(10.0), p(20.0)];
        let (i, off) = align(12.5, &parts);
        assert_eq!(i, 1);
        assert!((off - 2.5).abs() < 1e-9);
        // Ses görüntüden sonra başladı.
        let (i, off) = align(-0.3, &parts);
        assert_eq!(i, 0);
        assert!((off + 0.3).abs() < 1e-9);
        let t = Instant::now();
        assert!((secs_between(t, t + Duration::from_millis(250)) + 0.25).abs() < 1e-9);
    }
}
