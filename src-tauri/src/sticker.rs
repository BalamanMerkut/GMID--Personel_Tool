// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Sticker yapıcı: arka plan silen yapay zekâ modelinin ilk kullanımda indirilmesi, videodan kare çıkarma ve kesilmiş karelerden hareketli GIF/WEBP/WEBM yapma.
//! Model arayüzde (WebGPU, yoksa işlemci) çalışır; fotoğraflar bilgisayardan çıkmaz.

use crate::util;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tauri::{AppHandle, Emitter};

pub struct Asset {
    pub id: &'static str,
    file: &'static str,
    urls: &'static [&'static str],
    sha256: &'static str,
    pub size: u64,
}

/// Modeller rembg sürümlerinden: silueta (U²-Net tabanlı, Apache-2.0), IS-Net genel (Apache-2.0). `motor` onları
/// çalıştıran onnxruntime-web'in (MIT) WebAssembly dosyası; `package.json`daki sürümle aynı olmalı, `vite.config.ts` denetler.
pub const ASSETS: &[Asset] = &[
    Asset {
        id: "motor",
        file: "ort-1.31.1.wasm",
        urls: &[
            "https://cdn.jsdelivr.net/npm/onnxruntime-web@1.31.1/dist/ort-wasm-simd-threaded.asyncify.wasm",
            "https://unpkg.com/onnxruntime-web@1.31.1/dist/ort-wasm-simd-threaded.asyncify.wasm",
        ],
        sha256: "ca319e9539cd0f1e291cf56074760121eaf39650f5dbf84b6e52c07f4b2944ec",
        size: 28_747_738,
    },
    Asset {
        id: "fast",
        file: "silueta.onnx",
        urls: &["https://github.com/danielgatis/rembg/releases/download/v0.0.0/silueta.onnx"],
        sha256: "75da6c8d2f8096ec743d071951be73b4a8bc7b3e51d9a6625d63644f90ffeedb",
        size: 44_173_029,
    },
    Asset {
        id: "quality",
        file: "isnet-general-use.onnx",
        urls: &[
            "https://github.com/danielgatis/rembg/releases/download/v0.0.0/isnet-general-use.onnx",
        ],
        sha256: "60920e99c45464f2ba57bee2ad08c919a52bbf852739e96947fbb4358c0d964a",
        size: 178_648_008,
    },
];

pub fn dir(root: &Path) -> PathBuf {
    crate::downloader::tools::dir(root).join("sticker")
}

fn asset(id: &str) -> Result<&'static Asset, String> {
    ASSETS
        .iter()
        .find(|a| a.id == id)
        .ok_or_else(|| "Bilinmeyen dosya".into())
}

pub fn ready(root: &Path, id: &str) -> bool {
    asset(id)
        .map(|a| std::fs::metadata(dir(root).join(a.file)).is_ok_and(|m| m.len() == a.size))
        .unwrap_or(false)
}

fn sha_file(p: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Eksik dosyaları indirir ve özetini doğrular. İlerleme: `sticker-download` {id, done, total}.
pub fn download(app: &AppHandle, root: &Path, ids: &[String]) -> Result<(), String> {
    let d = dir(root);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    for id in ids {
        let a = asset(id)?;
        if ready(root, id) {
            continue;
        }
        let dest = d.join(a.file);
        let part = d.join(format!("{}.part", a.file));
        let mut last_err = String::new();
        let mut ok = false;
        for url in a.urls {
            let r = crate::downloader::tools::download(url, &part, |done, _| {
                // Boyut sunucudan değil buradan: sıkıştırılmış gönderimde sunucunun söylediği daha küçük.
                let _ = app.emit(
                    "sticker-download",
                    serde_json::json!({ "id": a.id, "done": done, "total": a.size }),
                );
            });
            match r.and_then(|_| sha_file(&part)) {
                Ok(sum) if sum == a.sha256 => {
                    ok = true;
                    break;
                }
                Ok(_) => last_err = "İndirilen dosya bozuk (doğrulama tutmadı).".into(),
                Err(e) => last_err = e,
            }
            let _ = std::fs::remove_file(&part);
        }
        if !ok {
            let _ = std::fs::remove_file(&part);
            return Err(last_err);
        }
        std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
        crate::log::write(&format!("Sticker: {} indirildi", a.file));
    }
    Ok(())
}

pub fn read(root: &Path, id: &str) -> Result<Vec<u8>, String> {
    let a = asset(id)?;
    if !ready(root, id) {
        return Err("Model indirilmemiş.".into());
    }
    std::fs::read(dir(root).join(a.file)).map_err(|e| e.to_string())
}

pub fn tmp_root(root: &Path) -> PathBuf {
    root.join("tmp")
}

/// Yalnız bu modülün açtığı geçici klasörler (tmp/sticker-…).
pub fn work_dir(root: &Path, d: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(d);
    let ok = p.parent() == Some(tmp_root(root).as_path())
        && p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("sticker-") && !n.contains(".."));
    if ok && p.is_dir() {
        Ok(p)
    } else {
        Err("Geçersiz klasör".into())
    }
}

/// Eski oturumlardan kalan geçici klasörleri siler.
pub fn clean_old(root: &Path) {
    if let Ok(rd) = std::fs::read_dir(tmp_root(root)) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("sticker-") {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Frames {
    pub dir: String,
    pub count: usize,
}

/// Videonun [start, start+dur] aralığından `fps` hızında, uzun kenarı en çok `max` px kareler çıkarır.
pub fn frames(
    ff: &Path,
    root: &Path,
    video: &Path,
    start: f64,
    dur: f64,
    fps: u32,
    max: u32,
) -> Result<Frames, String> {
    let d = tmp_root(root).join(format!("sticker-{}", util::new_id()));
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let mut cmd = Command::new(ff);
    cmd.args(["-hide_banner", "-nostdin", "-loglevel", "error", "-ss"])
        .arg(format!("{:.3}", start.max(0.0)))
        .arg("-t")
        .arg(format!("{:.3}", dur.clamp(0.2, 15.0)))
        .arg("-i")
        .arg(video)
        .arg("-vf")
        .arg(format!(
            "fps={},scale={max}:{max}:force_original_aspect_ratio=decrease",
            fps.clamp(4, 30)
        ))
        .arg(d.join("f%04d.png"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    util::hide_console(&mut cmd);
    let out = cmd.output().map_err(|e| e.to_string())?;
    let count = std::fs::read_dir(&d)
        .map(|r| {
            r.flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with('f'))
                .count()
        })
        .unwrap_or(0);
    if count == 0 {
        let _ = std::fs::remove_dir_all(&d);
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "Videodan kare alınamadı. {}",
            err.lines().last().unwrap_or("")
        ));
    }
    Ok(Frames {
        dir: d.to_string_lossy().into_owned(),
        count,
    })
}

/// Kesilmiş kareleri (o0001.png…) hareketli dosyaya çevirir. Biçim: gif, webp, webm.
pub fn encode(
    ff: &Path,
    work: &Path,
    fps: u32,
    fmt: &str,
    quality: u8,
    out: &Path,
) -> Result<u64, String> {
    let fps = fps.clamp(4, 30).to_string();
    let input = work.join("o%04d.png");
    let mut cmd = Command::new(ff);
    cmd.args([
        "-hide_banner",
        "-nostdin",
        "-loglevel",
        "error",
        "-y",
        "-framerate",
        &fps,
        "-i",
    ])
    .arg(&input);
    match fmt {
        "gif" => {
            cmd.args([
                "-filter_complex",
                "split[a][b];[a]palettegen=reserve_transparent=1:stats_mode=diff[p];[b][p]paletteuse=alpha_threshold=128:dither=bayer:bayer_scale=4",
                "-loop",
                "0",
            ]);
        }
        "webp" => {
            cmd.args([
                "-c:v",
                "libwebp_anim",
                "-pix_fmt",
                "yuva420p",
                "-loop",
                "0",
                "-q:v",
            ])
            .arg(quality.clamp(10, 100).to_string());
        }
        "webm" => {
            cmd.args([
                "-c:v",
                "libvpx-vp9",
                "-pix_fmt",
                "yuva420p",
                "-b:v",
                "0",
                "-an",
                "-crf",
            ])
            .arg((63 - (quality.clamp(10, 100) as u32 * 40 / 100)).to_string());
        }
        _ => return Err("Desteklenmeyen biçim".into()),
    }
    cmd.arg(out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    util::hide_console(&mut cmd);
    let o = cmd.output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        let err = String::from_utf8_lossy(&o.stderr);
        return Err(format!(
            "Hareketli dosya yapılamadı. {}",
            err.lines().last().unwrap_or("")
        ));
    }
    std::fs::metadata(out)
        .map(|m| m.len())
        .map_err(|e| e.to_string())
}

/// Videonun `t` saniyesindeki tek kare (PNG baytları; asıl çözünürlük). Klibi düzenleyicide açmak için.
pub fn still(ff: &Path, video: &Path, t: f64) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new(ff);
    cmd.args(["-hide_banner", "-nostdin", "-loglevel", "error", "-ss"])
        .arg(format!("{:.3}", t.max(0.0)))
        .arg("-i")
        .arg(video)
        .args(["-frames:v", "1", "-f", "image2pipe", "-vcodec", "png", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    util::hide_console(&mut cmd);
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.stdout.len() < 100 {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "Videodan kare alınamadı. {}",
            err.lines().last().unwrap_or("")
        ));
    }
    Ok(out.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_dir_only_accepts_sticker_temp_folders() {
        let root = std::env::temp_dir().join(format!("gmid-st-{}", util::new_id()));
        let ok = tmp_root(&root).join("sticker-abc");
        std::fs::create_dir_all(&ok).unwrap();
        assert!(work_dir(&root, ok.to_str().unwrap()).is_ok());
        assert!(work_dir(&root, root.to_str().unwrap()).is_err());
        assert!(work_dir(&root, tmp_root(&root).join("baska").to_str().unwrap()).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
