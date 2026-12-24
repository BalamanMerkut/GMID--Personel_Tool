// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! ffmpeg ile küçük resim ve süre; klip kırpma ve "Discord'a sığdır" (seçilen boyuta sığan kopya).

use crate::util::hide_console;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// "Duration: 00:01:02.50," → 62.5
pub fn parse_duration(stderr: &str) -> Option<f64> {
    let i = stderr.find("Duration: ")?;
    let t = stderr[i + 10..].split(',').next()?.trim();
    let mut parts = t.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let s: f64 = parts.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + s)
}

/// "Stream #0:0: Video: h264 …, 1920x1080 [SAR …" → (1920, 1080)
pub fn parse_size(stderr: &str) -> Option<(i64, i64)> {
    let line = stderr.lines().find(|l| l.contains("Video:"))?;
    line.split([',', ' '])
        .filter_map(|tok| {
            let (w, h) = tok.split_once('x')?;
            Some((w.parse::<i64>().ok()?, h.parse::<i64>().ok()?))
        })
        .find(|(w, h)| *w >= 16 && *h >= 16)
}

pub struct Probe {
    pub duration: Option<f64>,
    pub size: Option<(i64, i64)>,
}

/// Küçük resmi (480 px genişlik) yazar; süre ve çözünürlüğü döndürür.
///
/// Videolarda kare, sürenin %20–%60'ı arasından rastgele seçilir (başlangıçtaki siyah ekran ya da yükleme
/// görüntüsü kapak olmasın). Çıkan kare neredeyse tek renkse (JPEG çok küçük) başka bir yer denenir.
pub fn thumbnail(ffmpeg: &Path, input: &Path, out: &Path, video: bool) -> Result<Probe, String> {
    if let Some(d) = out.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let (duration, size) = if video {
        let (d, s, _) = probe(ffmpeg, input);
        (d, s)
    } else {
        (None, None)
    };
    let positions: Vec<Option<f64>> = match duration {
        Some(d) if video && d > 3.0 => (0..3)
            .map(|k| Some(d * frame_spot(k)))
            .chain([Some(0.5_f64.min(d / 2.0)), None])
            .collect(),
        _ if video => vec![Some(0.5), None],
        _ => vec![None],
    };
    let mut last_err = String::new();
    let mut best: Option<(u64, PathBuf)> = None;
    for (k, at) in positions.iter().enumerate() {
        let tmp = out.with_extension(format!("{k}.jpg"));
        match grab(ffmpeg, input, &tmp, *at) {
            Ok(len) => {
                if !best.as_ref().is_some_and(|(l, _)| len <= *l) {
                    if let Some((_, old)) = best.take() {
                        let _ = std::fs::remove_file(old);
                    }
                    best = Some((len, tmp));
                } else {
                    let _ = std::fs::remove_file(&tmp);
                }
                // 480 px genişlikte ~6 KB'tan büyük bir JPEG: içinde görüntü var.
                if len >= 6_000 {
                    break;
                }
            }
            Err(e) => last_err = e,
        }
    }
    let Some((_, tmp)) = best else {
        return Err(if last_err.is_empty() {
            "küçük resim çıkarılamadı".into()
        } else {
            last_err
        });
    };
    std::fs::rename(&tmp, out)
        .or_else(|_| std::fs::copy(&tmp, out).map(|_| ()))
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&tmp);
    let size = size.or_else(|| {
        // Görsellerde (ekran görüntüsü) çözünürlük çıkarırken yazılan çıktıdan.
        let (_, s, _) = probe(ffmpeg, input);
        s
    });
    Ok(Probe { duration, size })
}

/// Kapak karesinin yeri (sürenin oranı): %20–%60 arası, her denemede farklı.
fn frame_spot(attempt: u32) -> f64 {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0)
        .wrapping_add(attempt.wrapping_mul(2_654_435_761));
    0.2 + 0.4 * ((seed % 1000) as f64 / 1000.0)
}

/// Tek kare yazar; dosyanın boyutunu döner.
fn grab(ffmpeg: &Path, input: &Path, out: &Path, at: Option<f64>) -> Result<u64, String> {
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-y"]);
    if let Some(t) = at {
        cmd.args(["-ss", &format!("{t:.2}")]);
    }
    cmd.arg("-i")
        .arg(input)
        .args(["-frames:v", "1", "-vf", "scale=480:-2", "-q:v", "5"])
        .arg(out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    hide_console(&mut cmd);
    let o = cmd.output().map_err(|e| e.to_string())?;
    match std::fs::metadata(out) {
        Ok(m) if m.len() > 0 => Ok(m.len()),
        _ => Err(String::from_utf8_lossy(&o.stderr)
            .lines()
            .last()
            .unwrap_or("küçük resim çıkarılamadı")
            .to_string()),
    }
}

/// Discord'un ücretsiz yükleme sınırı (testlerde kullanılır; asıl sınır ayardan gelir).
#[cfg(test)]
pub const DISCORD_LIMIT: u64 = 10 * 1000 * 1000;

/// "…, 59.94 fps, …" → 59.94
pub fn parse_fps(stderr: &str) -> Option<f64> {
    let line = stderr.lines().find(|l| l.contains("Video:"))?;
    line.split(',')
        .map(str::trim)
        .find_map(|t| t.strip_suffix(" fps")?.trim().parse::<f64>().ok())
        .filter(|f| *f > 1.0)
}

/// Süre, çözünürlük ve kare hızı (`ffmpeg -i` çıktısından; dosyaya bir şey yazılmaz).
pub fn probe(ffmpeg: &Path, input: &Path) -> (Option<f64>, Option<(i64, i64)>, Option<f64>) {
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-i"])
        .arg(input)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    hide_console(&mut cmd);
    let err = cmd
        .output()
        .map(|o| String::from_utf8_lossy(&o.stderr).into_owned())
        .unwrap_or_default();
    (parse_duration(&err), parse_size(&err), parse_fps(&err))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Codec {
    /// Aynı boyutta belirgin şekilde daha net (Discord masaüstü, tarayıcı, yeni telefonlar oynatır).
    #[default]
    Av1,
    /// Her yerde oynar.
    H264,
}

impl Codec {
    /// Bu kodek için "iyi görünür" en düşük piksel başına bit (ölçümle seçildi: aynı boyutta AV1 1080p,
    /// H.264 480p'den daha net çıktı).
    fn min_bpp(self) -> f64 {
        match self {
            Codec::Av1 => 0.022,
            Codec::H264 => 0.065,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub video: u32,
    pub audio: u32,
    pub height: u32,
    pub fps: u32,
    /// great | good | ok | poor
    pub quality: &'static str,
}

const HEIGHTS: &[u32] = &[1440, 1080, 900, 720, 540, 480, 360];

/// Hedef boyuta göre bit hızı, çözünürlük ve kare hızı. Önce netlik: 720p60 yerine 1080p30 seçilir.
#[cfg(test)]
pub fn plan(
    duration: f64,
    limit: u64,
    src: (u32, u32),
    src_fps: f64,
    codec: Codec,
    factor: f64,
) -> Plan {
    plan_with(
        duration,
        limit,
        src,
        src_fps,
        codec,
        factor,
        Prefer::default(),
    )
}

/// Ne korunsun.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prefer {
    /// Kaynağın kare hızı (ör. 60) korunur, gerekirse çözünürlük düşer ("akıcı").
    pub smooth: bool,
    /// Kaynağın çözünürlüğü korunur, gerekirse kare hızı 30'a iner; bit çok az kalırsa (görüntü kare kare
    /// dağılacaksa) yine de küçültülür.
    pub keep: bool,
}

/// Çözünürlük korunurken inilebilecek en düşük piksel başına bit (kodeğin "iyi" eşiğinin oranı). Ölçümle
/// seçildi: bunun altında aynı boyutta bir alt çözünürlük belirgin şekilde daha net.
const KEEP_FLOOR: f64 = 0.8;

pub fn plan_with(
    duration: f64,
    limit: u64,
    src: (u32, u32),
    src_fps: f64,
    codec: Codec,
    factor: f64,
    prefer: Prefer,
) -> Plan {
    let smooth = prefer.smooth;
    let total_kbps = (limit as f64 * 0.94 * 8.0 / 1000.0 / duration.max(1.0) * factor) as u32;
    let audio = match total_kbps {
        k if k < 1600 => 64,
        k if k < 3000 => 96,
        _ => 128,
    };
    let video = total_kbps.saturating_sub(audio).max(60);
    let (sw, sh) = (src.0.max(16), src.1.max(16));
    let aspect = sw as f64 / sh as f64;
    let src_fps = src_fps.clamp(1.0, 60.0).round() as u32;
    let bpp =
        |h: u32, fps: u32| video as f64 * 1000.0 / (h as f64 * aspect * h as f64 * fps as f64);
    if prefer.keep {
        // Çözünürlük aynı kalır; 60 kare sığmıyorsa 30.
        let h = sh.min(2160);
        let fps = if bpp(h, src_fps) >= codec.min_bpp() * KEEP_FLOOR * 1.4 {
            src_fps
        } else {
            src_fps.min(30)
        };
        let ratio = bpp(h, fps) / codec.min_bpp();
        if ratio >= KEEP_FLOOR {
            let quality = match ratio {
                r if r >= 1.0 => "great",
                r if r >= 0.75 => "good",
                _ => "ok",
            };
            return Plan {
                video,
                audio,
                height: h,
                fps,
                quality,
            };
        }
    }
    // Netlik tercihinde 720p'nin altına inilmez (görüntü anlaşılmaz oluyordu): önce kare hızı 30'a, sonra 24'e
    // düşer; o da yetmezse 720p'de kalınır (biraz bloklanır ama okunur).
    let floor = if smooth { 0 } else { sh.min(720) };
    let mut pick = None;
    'outer: for &h in HEIGHTS.iter().filter(|&&h| h <= sh && h >= floor) {
        let rates = if smooth {
            vec![src_fps]
        } else {
            vec![src_fps, src_fps.min(30), src_fps.min(24)]
        };
        for fps in rates {
            if bpp(h, fps) >= codec.min_bpp() {
                pick = Some((h, fps));
                break 'outer;
            }
        }
    }
    let (height, fps) = pick.unwrap_or(if smooth {
        (sh.min(360), src_fps)
    } else {
        (floor.max(sh.min(360)), src_fps.min(24))
    });
    let quality = match (pick.is_some(), height) {
        (false, _) => "poor",
        (true, h) if h >= 1080 || h >= sh => "great",
        (true, h) if h >= 720 => "good",
        (true, h) if h >= 480 => "ok",
        _ => "poor",
    };
    Plan {
        video,
        audio,
        height,
        fps,
        quality,
    }
}

pub struct Job {
    pub start: f64,
    pub end: f64,
    /// `None`: boyut sınırı yok, kırpılmış yüksek kaliteli kopya.
    pub limit: Option<u64>,
    pub codec: Codec,
    pub src: (u32, u32),
    pub src_fps: f64,
    /// Kare hızı / çözünürlük tercihi.
    pub prefer: Prefer,
}

fn null_sink() -> &'static str {
    if cfg!(windows) {
        "NUL"
    } else {
        "/dev/null"
    }
}

/// ffmpeg'i çalıştırır; `-progress` çıktısından `done(0..1)`.
fn run(mut cmd: Command, duration: f64, done: &dyn Fn(f32)) -> Result<(), String> {
    cmd.args(["-progress", "pipe:1", "-nostats"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_console(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("ffmpeg açılamadı: {e}"))?;
    // stderr dolup ffmpeg takılmasın.
    let stderr = child.stderr.take();
    let err_reader = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(mut e) = stderr {
            let _ = std::io::Read::read_to_string(&mut e, &mut s);
        }
        s
    });
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(us) = line.strip_prefix("out_time_us=") {
                if let Ok(us) = us.trim().parse::<f64>() {
                    done((us / 1e6 / duration.max(0.1)).clamp(0.0, 1.0) as f32);
                }
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let err = err_reader.join().unwrap_or_default();
    if status.success() {
        Ok(())
    } else if crate::util::disk_dolu(&err) {
        Err(crate::util::DISK_DOLU.into())
    } else {
        Err(err
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty() && !l.starts_with("Svt[info]"))
            .unwrap_or("ffmpeg hata verdi")
            .to_string())
    }
}

fn base(ffmpeg: &Path, input: &Path, job: &Job) -> Command {
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-y", "-loglevel", "error"]);
    // Girişten önce -ss: hızlı ve (yeniden kodlandığı için) kare doğruluğunda.
    if job.start > 0.05 {
        cmd.args(["-ss", &format!("{:.3}", job.start)]);
    }
    cmd.arg("-i").arg(input);
    cmd.args(["-t", &format!("{:.3}", (job.end - job.start).max(0.1))]);
    cmd.args(["-map", "0:v:0", "-map", "0:a:0?", "-pix_fmt", "yuv420p"]);
    cmd
}

/// Klibi kırpar ve (sınır varsa) o boyuta sığdırır. `progress(0..1)`.
pub fn encode(
    ffmpeg: &Path,
    input: &Path,
    out: &Path,
    job: &Job,
    progress: &dyn Fn(f32),
) -> Result<Plan, String> {
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let duration = (job.end - job.start).max(0.1);
    let Some(limit) = job.limit else {
        // Yalnız kırpma: neredeyse kayıpsız.
        let mut cmd = base(ffmpeg, input, job);
        cmd.args(["-c:v", "libx264", "-preset", "fast", "-crf", "18"])
            .args(["-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"])
            .arg(out);
        run(cmd, duration, progress)?;
        return Ok(Plan {
            video: 0,
            audio: 192,
            height: job.src.1,
            fps: job.src_fps.round() as u32,
            quality: "great",
        });
    };
    // Her iş kendi dosyası: aynı anda iki kodlama (Discord + Sosyal) birbirinin istatistiğini ezmesin.
    static SIRA: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let passlog = std::env::temp_dir().join(format!(
        "gmid-pass-{}-{}",
        std::process::id(),
        SIRA.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    // SVT-AV1'in bit hızı denetimi biraz taşabiliyor: baştan küçük bir pay (yeniden kodlamayı önler).
    let mut factor = if job.codec == Codec::Av1 { 0.93 } else { 1.0 };
    let mut last = None;
    for attempt in 0..3 {
        let p = plan_with(
            duration,
            limit,
            job.src,
            job.src_fps,
            job.codec,
            factor,
            job.prefer,
        );
        last = Some(p);
        // Önce kare hızı (daha az kare işlenir), sonra keskin (lanczos) küçültme. Bit az kaldığında hafif gürültü
        // temizliği: oyun görüntüsündeki kum/gren bitleri yemez, aynı boyutta bloklanma belirgin azalır.
        let denoise = if p.quality == "great" {
            ""
        } else {
            ",hqdn3d=1.5:1.5:4:4"
        };
        let vf = format!("fps={},scale=-2:{}:flags=lanczos{denoise}", p.fps, p.height);
        // Anahtar kare 10 sn'de bir: sık anahtar kare kısa klipte bitin önemli kısmını yiyor.
        let gop = (p.fps.max(1) * 10).to_string();
        let rate = |cmd: &mut Command| {
            cmd.args(["-b:v", &format!("{}k", p.video), "-g", &gop]);
        };
        // Kısa kliplerde daha yavaş (daha net) ön ayar; uzunlarda bekleme uzamasın.
        let x264_preset = if duration <= 90.0 { "slow" } else { "medium" };
        // Her deneme ilerlemenin bir dilimi; deneme tekrarlanırsa çubuk geri gitmesin.
        let slice = |a: f32, b: f32| {
            let lo = attempt as f32 / (attempt as f32 + 1.0);
            move |x: f32| progress(lo + (1.0 - lo) * (a + (b - a) * x))
        };
        match job.codec {
            Codec::H264 => {
                // İki geçiş: aynı boyutta tek geçişten daha net, hedef boyuta da daha sadık.
                let mut p1 = base(ffmpeg, input, job);
                p1.args(["-c:v", "libx264", "-preset", x264_preset, "-vf", &vf]);
                rate(&mut p1);
                p1.args(["-pass", "1", "-passlogfile"]).arg(&passlog).args([
                    "-an",
                    "-f",
                    "null",
                    null_sink(),
                ]);
                run(p1, duration, &slice(0.0, 0.45))?;
                let mut p2 = base(ffmpeg, input, job);
                p2.args(["-c:v", "libx264", "-preset", x264_preset, "-vf", &vf]);
                rate(&mut p2);
                p2.args(["-pass", "2", "-passlogfile"]).arg(&passlog);
                p2.args(["-c:a", "aac", "-b:a", &format!("{}k", p.audio), "-ac", "2"])
                    .args(["-movflags", "+faststart"])
                    .arg(out);
                run(p2, duration, &slice(0.45, 1.0))?;
            }
            Codec::Av1 => {
                let mut c = base(ffmpeg, input, job);
                // Kısa kliplerde yavaş ve net ön ayar (5), uzunlarda daha hızlı.
                let preset = match duration {
                    d if d <= 45.0 => "5",
                    d if d <= 120.0 => "6",
                    _ => "8",
                };
                c.args([
                    "-c:v",
                    "libsvtav1",
                    "-preset",
                    preset,
                    "-svtav1-params",
                    // tune=0: görsel kalite (ölçümde aynı boyutta biraz daha net, kenarlar daha keskin).
                    "rc=1:tune=0",
                ])
                .args(["-vf", &vf]);
                rate(&mut c);
                c.args(["-c:a", "aac", "-b:a", &format!("{}k", p.audio), "-ac", "2"])
                    .args(["-movflags", "+faststart"])
                    .arg(out);
                run(c, duration, &slice(0.0, 1.0))?;
            }
        }
        for ext in ["-0.log", "-0.log.mbtree", ".log", ".log.mbtree"] {
            let _ = std::fs::remove_file(format!("{}{ext}", passlog.display()));
        }
        let size = std::fs::metadata(out).map(|m| m.len()).unwrap_or(u64::MAX);
        if size <= limit {
            progress(1.0);
            return Ok(p);
        }
        // Biraz taştı: bit hızını oranla düşürüp yeniden.
        factor *= limit as f64 / size as f64 * 0.95;
    }
    let _ = last;
    Err(format!(
        "Klip {} MB'a sığdırılamadı; seçimi kısaltmayı dene",
        limit / 1_000_000
    ))
}

/// Sıkıştır: boyut sınırı yok, görüntü gözle fark edilmeyecek kalitede. Çözünürlük, kare hızı ve sesler
/// (bütün ses kanalları, yeniden kodlanmadan) aynen kalır; yalnız görüntü AV1 ile, sabit kalitede (CRF)
/// yeniden kodlanır. Oyun kayıtlarının (NVIDIA, OBS…) çok yüksek bit hızı genelde onda bire yakın iner.
pub fn compress(
    ffmpeg: &Path,
    input: &Path,
    out: &Path,
    duration: f64,
    progress: &dyn Fn(f32),
) -> Result<(), String> {
    // Uzun kayıtlarda daha hızlı ön ayar: 20 dk'lık kayıt saatlerce sürmesin.
    let preset = if duration <= 600.0 { "8" } else { "10" };
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-y", "-loglevel", "error", "-i"])
        .arg(input)
        .args(["-map", "0:v:0", "-map", "0:a?", "-map_metadata", "0"])
        .args(["-c:v", "libsvtav1", "-preset", preset, "-crf", "28"])
        .args(["-svtav1-params", "tune=0", "-pix_fmt", "yuv420p"])
        .args(["-c:a", "copy", "-movflags", "+faststart"])
        .arg(out);
    run(cmd, duration.max(0.1), progress)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffmpeg_output_is_parsed() {
        let err = "Input #0, mov,mp4, from 'a.mp4':\n  Duration: 00:01:02.50, start: 0.000000, bitrate: 50000 kb/s\n  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709), 2560x1440 [SAR 1:1 DAR 16:9], 49000 kb/s, 60 fps";
        assert_eq!(parse_duration(err), Some(62.5));
        assert_eq!(parse_size(err), Some((2560, 1440)));
    }

    #[test]
    fn smooth_keeps_frame_rate() {
        let p = |smooth, keep| Prefer { smooth, keep };
        let sharp = plan_with(
            60.0,
            DISCORD_LIMIT,
            (1920, 1080),
            60.0,
            Codec::Av1,
            1.0,
            p(false, false),
        );
        let smooth = plan_with(
            60.0,
            DISCORD_LIMIT,
            (1920, 1080),
            60.0,
            Codec::Av1,
            1.0,
            p(true, false),
        );
        // Netlik: çözünürlük önce, kare hızı 24'e kadar iner.
        assert_eq!((sharp.height, sharp.fps), (1080, 24), "{sharp:?}");
        assert_eq!(smooth.fps, 60, "{smooth:?}");
        assert!(smooth.height < sharp.height, "{smooth:?} {sharp:?}");
        // Çözünürlüğü koru: 60 sn 1080p 10 MB'ta 1080p30.
        let keep = plan_with(
            60.0,
            DISCORD_LIMIT,
            (1920, 1080),
            60.0,
            Codec::Av1,
            1.0,
            p(false, true),
        );
        assert_eq!((keep.height, keep.fps), (1080, 30), "{keep:?}");
        // Kısa klipte 60 kare de kalır.
        let short = plan_with(
            10.0,
            DISCORD_LIMIT,
            (1920, 1080),
            60.0,
            Codec::Av1,
            1.0,
            p(false, true),
        );
        assert_eq!(
            (short.height, short.fps, short.quality),
            (1080, 60, "great")
        );
        // 5 dakika 10 MB'a 1440p: korunamaz, küçültülür.
        let long = plan_with(
            300.0,
            DISCORD_LIMIT,
            (2560, 1440),
            60.0,
            Codec::Av1,
            1.0,
            p(false, true),
        );
        assert!(long.height < 1440, "{long:?}");
    }

    #[test]
    fn plan_prefers_sharpness_and_av1_keeps_resolution() {
        let src = (2560, 1440);
        // 30 sn, 10 MB: AV1 1080p'yi korur, H.264 küçültür.
        let av1 = plan(30.0, DISCORD_LIMIT, src, 60.0, Codec::Av1, 1.0);
        let h264 = plan(30.0, DISCORD_LIMIT, src, 60.0, Codec::H264, 1.0);
        assert!(av1.height >= 1080, "{av1:?}");
        assert!(h264.height < av1.height, "{h264:?}");
        assert!((2000..2600).contains(&(av1.video + av1.audio)), "{av1:?}");
        // Kısa klip: 60 kare korunur.
        let short = plan(8.0, DISCORD_LIMIT, (1920, 1080), 60.0, Codec::Av1, 1.0);
        assert_eq!(
            (short.height, short.fps, short.quality),
            (1080, 60, "great")
        );
        // Çok uzun klip 10 MB'a: bulanık uyarısı.
        let long = plan(600.0, DISCORD_LIMIT, (1920, 1080), 60.0, Codec::H264, 1.0);
        assert_eq!(long.quality, "poor");
        // Nitro (500 MB): 5 dakikalık klip bile 1080p60.
        let nitro = plan(
            300.0,
            500 * 1000 * 1000,
            (1920, 1080),
            60.0,
            Codec::H264,
            1.0,
        );
        assert_eq!((nitro.height, nitro.fps), (1080, 60));
        // Kaynaktan büyük çözünürlüğe çıkılmaz.
        assert!(plan(5.0, DISCORD_LIMIT, (1280, 720), 30.0, Codec::Av1, 1.0).height <= 720);
    }

    #[test]
    fn fps_is_parsed() {
        let err = "  Stream #0:0: Video: h264 (High), yuv420p, 1920x1080, 49000 kb/s, 59.94 fps, 59.94 tbr";
        assert_eq!(parse_fps(err), Some(59.94));
    }
}

#[cfg(test)]
mod real_ffmpeg {
    use super::*;

    /// `cargo test -- --ignored real_ffmpeg` (sistemde ffmpeg varsa): büyük bir klibi gerçekten sığdırır.
    /// Başı siyah bir klipte kapak siyah kare olmamalı (gerçek ffmpeg gerekir).
    #[test]
    #[ignore]
    fn thumbnail_skips_black_intro() {
        let ff = Path::new("ffmpeg");
        let dir = std::env::temp_dir().join(format!("gmid-thumb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("siyah basli.mp4");
        let st = Command::new(ff)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=1280x720:d=2:r=30",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=1280x720:d=8:r=30",
                "-filter_complex",
                "[0][1]concat=n=2:v=1:a=0",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
            ])
            .arg(&src)
            .status()
            .unwrap();
        assert!(st.success());
        let out = dir.join("t.jpg");
        let p = thumbnail(ff, &src, &out, true).unwrap();
        assert_eq!(p.size, Some((1280, 720)));
        assert!((9.0..11.0).contains(&p.duration.unwrap()));
        let len = std::fs::metadata(&out).unwrap().len();
        assert!(len > 6_000, "kapak siyah kare gibi: {len} bayt");
        // Geçici kareler kalmamalı.
        let left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name())
            .collect();
        assert_eq!(left.len(), 2, "{left:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore]
    fn fits_a_big_clip() {
        let ff = Path::new("ffmpeg");
        let dir = std::env::temp_dir().join("gmid-fit");
        let _ = std::fs::create_dir_all(&dir);
        let src = dir.join("Valorant 2024.10.11 - 21.33.12.02.DVR.mp4");
        let st = Command::new(ff)
            .args([
                "-y",
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
            ])
            .arg("testsrc2=size=1920x1080:rate=60:duration=40,noise=alls=40:allf=t")
            .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=40"])
            .args([
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-b:v",
                "12M",
                "-c:a",
                "aac",
                "-shortest",
            ])
            .arg(&src)
            .status()
            .unwrap();
        assert!(st.success());
        assert!(std::fs::metadata(&src).unwrap().len() > DISCORD_LIMIT);
        let p = thumbnail(ff, &src, &dir.join("t.jpg"), true).unwrap();
        assert_eq!(p.size, Some((1920, 1080)));
        let d = p.duration.unwrap();
        assert!((39.0..41.0).contains(&d), "{d}");
        for codec in [Codec::H264, Codec::Av1] {
            let out = dir.join(format!("out {codec:?} (Discord).mp4"));
            let last = std::sync::Mutex::new(0.0f32);
            let job = Job {
                start: 5.0,
                end: d,
                limit: Some(DISCORD_LIMIT),
                codec,
                src: (1920, 1080),
                src_fps: 60.0,
                prefer: Prefer::default(),
            };
            let p = encode(ff, &src, &out, &job, &|x| *last.lock().unwrap() = x).unwrap();
            let size = std::fs::metadata(&out).unwrap().len();
            println!(
                "{codec:?}: {size} bayt, {p:?}, son ilerleme {}",
                last.lock().unwrap()
            );
            assert!(size <= DISCORD_LIMIT && size > DISCORD_LIMIT / 3);
            let (dur, _, _) = probe(ff, &out);
            assert!((34.0..36.0).contains(&dur.unwrap()), "{dur:?}");
        }
    }
}
