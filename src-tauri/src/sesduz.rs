// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Ses düzenleyici yardımcıları (ffmpeg). Düzenleme arayüzde (Web Audio) yapılır; burada yalnız
//! dosyayı WAV'a açma, ses inceltme/kalınlaştırma ve hız (kaliteli zaman esnetme) ile kaydetme var.

use crate::util;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Açılan sesin en uzun süresi (bellek: 20 dk stereo 48 kHz ≈ 460 MB çalışma alanı).
pub const MAX_SECS: u32 = 20 * 60;
pub const RATE: u32 = 48_000;

pub const SAVE_FORMATS: &[&str] = &["mp3", "wav", "m4a", "ogg"];

fn run(cmd: &mut Command) -> Result<std::process::Output, String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    util::hide_console(cmd);
    cmd.output().map_err(|e| e.to_string())
}

fn last_err(o: &std::process::Output) -> String {
    String::from_utf8_lossy(&o.stderr)
        .lines()
        .last()
        .unwrap_or("")
        .to_string()
}

/// Herhangi bir ses/video dosyasını 16 bit WAV olarak açar (en çok iki kanal, 48 kHz, ilk 20 dk).
/// `iz`: dosyanın kaçıncı ses izi (yoksa ffmpeg seçer).
pub fn load(ff: &Path, input: &Path, iz: Option<u32>) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new(ff);
    cmd.args(["-hide_banner", "-nostdin", "-loglevel", "error", "-i"])
        .arg(input)
        .args(["-vn", "-t", &MAX_SECS.to_string()]);
    if let Some(n) = iz {
        cmd.args(["-map", &format!("0:a:{n}")]);
    }
    cmd.args(["-ac", "2", "-ar", &RATE.to_string()])
        .args(["-c:a", "pcm_s16le", "-f", "wav", "-"]);
    let o = run(&mut cmd)?;
    if o.stdout.len() <= 44 + 4 {
        return Err(format!("Dosyada ses bulunamadı. {}", last_err(&o)));
    }
    Ok(o.stdout)
}

/// atempo zinciri (her biri 0,5–2 arası).
fn atempo(mut t: f64) -> Vec<String> {
    let mut v = vec![];
    while t > 2.0 {
        v.push("atempo=2".to_string());
        t /= 2.0;
    }
    while t < 0.5 {
        v.push("atempo=0.5".to_string());
        t /= 0.5;
    }
    if (t - 1.0).abs() > 1e-4 {
        v.push(format!("atempo={t:.6}"));
    }
    v
}

/// Ses inceltme/kalınlaştırma (`semitones`, süre değişmez) ve hız (`tempo`, ses perdesi değişmez).
pub fn filter(semitones: f64, tempo: f64) -> String {
    let k = 2f64.powf(semitones.clamp(-12.0, 12.0) / 12.0);
    let mut f = vec![];
    if (k - 1.0).abs() > 1e-4 {
        f.push(format!("asetrate={:.3}", RATE as f64 * k));
        f.push(format!("aresample={RATE}"));
    }
    f.extend(atempo(tempo.clamp(0.25, 4.0) / k));
    if f.is_empty() {
        f.push("anull".into());
    }
    f.join(",")
}

fn tmp(ext: &str) -> PathBuf {
    std::env::temp_dir().join(format!("gmid-ses-{}.{ext}", util::new_id()))
}

/// Dosya silinsin diye.
struct Gone(PathBuf);
impl Drop for Gone {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// WAV baytlarına perde/hız uygular, WAV döner.
pub fn fx(ff: &Path, wav: &[u8], semitones: f64, tempo: f64) -> Result<Vec<u8>, String> {
    let input = Gone(tmp("wav"));
    std::fs::write(&input.0, wav).map_err(|e| e.to_string())?;
    let mut cmd = Command::new(ff);
    cmd.args(["-hide_banner", "-nostdin", "-loglevel", "error", "-i"])
        .arg(&input.0)
        .args(["-af", &filter(semitones, tempo)])
        .args([
            "-ar",
            &RATE.to_string(),
            "-c:a",
            "pcm_s16le",
            "-f",
            "wav",
            "-",
        ]);
    let o = run(&mut cmd)?;
    if o.stdout.len() <= 48 {
        return Err(format!("Efekt uygulanamadı. {}", last_err(&o)));
    }
    Ok(o.stdout)
}

/// WAV baytlarını seçilen biçimde kaydeder.
pub fn save(ff: &Path, wav: &[u8], out: &Path) -> Result<(), String> {
    let ext = out
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !SAVE_FORMATS.contains(&ext.as_str()) {
        return Err("Yalnız MP3, WAV, M4A ya da OGG kaydedilebilir.".into());
    }
    if !out.parent().is_some_and(|d| d.is_dir()) {
        return Err("Klasör bulunamadı.".into());
    }
    if ext == "wav" {
        return std::fs::write(out, wav).map_err(|e| e.to_string());
    }
    let input = Gone(tmp("wav"));
    std::fs::write(&input.0, wav).map_err(|e| e.to_string())?;
    // Önce geçici adla yazılır; yarım kalırsa var olan dosya bozulmaz.
    let part = out.with_extension(format!("gmid-part.{ext}"));
    let codec: &[&str] = match ext.as_str() {
        "mp3" => &["-c:a", "libmp3lame", "-b:a", "192k"],
        "m4a" => &["-c:a", "aac", "-b:a", "192k"],
        _ => &["-c:a", "libvorbis", "-q:a", "6"],
    };
    let mut cmd = Command::new(ff);
    cmd.args(["-hide_banner", "-nostdin", "-loglevel", "error", "-y", "-i"])
        .arg(&input.0)
        .args(codec)
        .arg(&part);
    let o = run(&mut cmd)?;
    if !o.status.success() || !part.is_file() {
        let _ = std::fs::remove_file(&part);
        return Err(format!("Kaydedilemedi. {}", last_err(&o)));
    }
    std::fs::rename(&part, out).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        e.to_string()
    })
}

/// GMID klibinin yanındaki ayrı ses dosyaları (Discord.m4a, Mikrofon.m4a, Masaüstü.m4a).
pub fn side_tracks(clip: &Path) -> Vec<(String, String)> {
    let Some(dir) = clip.parent() else {
        return vec![];
    };
    if dir.file_name() != clip.file_stem() {
        return vec![];
    }
    let mut v: Vec<(String, String)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("m4a")))
        .filter(|p| std::fs::metadata(p).is_ok_and(|m| m.len() > 1024))
        .map(|p| {
            (
                p.file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                p.to_string_lossy().into_owned(),
            )
        })
        .collect();
    v.sort();
    v
}

/// Videonun içindeki ayrı ses izleri: [(ad, sıra)]. NVIDIA, OBS ve eski GMID klipleri sesleri böyle tutabilir.
/// Tek iz varsa boş döner.
pub fn inner_tracks(ff: &Path, clip: &Path) -> Vec<(String, u32)> {
    let mut cmd = Command::new(ff);
    cmd.args(["-hide_banner", "-nostdin", "-i"]).arg(clip);
    // Çıkış verilmediği için ffmpeg hata koduyla biter; bilgi stderr'dedir.
    match run(&mut cmd) {
        Ok(o) => inner_names(&String::from_utf8_lossy(&o.stderr)),
        Err(_) => vec![],
    }
}

fn inner_names(info: &str) -> Vec<(String, u32)> {
    let mut v: Vec<(String, u32)> = vec![];
    let mut sesde = false;
    for l in info.lines().map(str::trim) {
        if l.starts_with("Stream #") {
            sesde = l.contains(": Audio:");
            if sesde {
                let n = v.len() as u32;
                v.push((format!("{}. ses izi", n + 1), n));
            }
        } else if sesde {
            // Kaydedicinin verdiği ad ("title : Mikrofon"); "SoundHandler" gibi genel adlar sayılmaz.
            let ad = l
                .split_once(':')
                .filter(|(k, _)| k.trim() == "title")
                .map(|(_, a)| a.trim());
            if let (Some(a), Some(son)) = (ad.filter(|a| !a.is_empty()), v.last_mut()) {
                son.0 = a.to_string();
            }
        }
    }
    if v.len() < 2 {
        v.clear();
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inner_track_names() {
        let v = inner_names(
            "  Stream #0:0[0x1](und): Video: h264\n    Metadata:\n      title : Ekran\n  Stream #0:1: Audio: aac\n    Metadata:\n      handler_name : SoundHandler\n  Stream #0:2: Audio: aac\n    Metadata:\n      title           : Mikrofon\n",
        );
        assert_eq!(
            v,
            [("1. ses izi".to_string(), 0), ("Mikrofon".to_string(), 1)]
        );
        assert!(inner_names("  Stream #0:1: Audio: aac").is_empty());
    }

    #[test]
    fn filters() {
        assert_eq!(filter(0.0, 1.0), "anull");
        assert_eq!(filter(0.0, 1.5), "atempo=1.500000");
        assert_eq!(filter(0.0, 3.0), "atempo=2,atempo=1.500000");
        // +12 yarım ton: iki kat hızlı çal, sonra yarı hıza esnet (süre aynı).
        assert_eq!(
            filter(12.0, 1.0),
            "asetrate=96000.000,aresample=48000,atempo=0.500000"
        );
    }

    /// Sistemde ffmpeg varsa uçtan uca: aç → perde/hız → kaydet.
    #[test]
    fn roundtrip_with_ffmpeg() {
        let ff = Path::new("/usr/bin/ffmpeg");
        if !ff.is_file() {
            return;
        }
        let src = tmp("mp3");
        let _g = Gone(src.clone());
        let ok = Command::new(ff)
            .args([
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=3",
            ])
            .arg(&src)
            .status()
            .unwrap()
            .success();
        assert!(ok);
        let wav = load(ff, &src, None).unwrap();
        let secs = |w: &[u8]| (w.len() - 44) as f64 / (RATE as f64 * 4.0);
        assert!((secs(&wav) - 3.0).abs() < 0.1, "{}", secs(&wav));
        let up = fx(ff, &wav, 5.0, 1.0).unwrap();
        assert!((secs(&up) - 3.0).abs() < 0.15, "{}", secs(&up));
        let fast = fx(ff, &wav, 0.0, 1.5).unwrap();
        assert!((secs(&fast) - 2.0).abs() < 0.15, "{}", secs(&fast));
        let out = tmp("m4a");
        let _o = Gone(out.clone());
        save(ff, &fast, &out).unwrap();
        assert!(std::fs::metadata(&out).unwrap().len() > 1000);
        assert!(save(ff, &fast, Path::new("/yok/klasor/x.mp3")).is_err());
    }
}
