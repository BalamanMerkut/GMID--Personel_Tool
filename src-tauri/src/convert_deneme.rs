// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Dönüştürücünün gerçek FFmpeg ile denemesi: gündelik hayatta rastlanan zor dosyalar üretilir, desteklenen her
//! biçime çevrilir, çıkan dosya açılıp ölçülür. `cargo test convert_deneme -- --ignored --nocapture`.

use crate::convert::{build_args, output_path, targets_for, Converter, Item, Probe};
use std::path::{Path, PathBuf};
use std::process::Command;

fn uret(d: &Path, ad: &str, args: &str) -> PathBuf {
    let o = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-y"])
        .args(args.split_whitespace())
        .arg(ad)
        .current_dir(d)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "{ad}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    d.join(ad)
}

fn cevir(k: &Path, t: &str, h: u32) -> Result<(PathBuf, Probe), String> {
    let ff = Path::new("ffmpeg");
    let c = Converter::default();
    let p = c.probe(ff, k);
    let item = Item {
        path: k.to_string_lossy().into_owned(),
        target: t.into(),
        quality: "small".into(),
        height: h,
    };
    let out = output_path(k, t);
    let (a, _) = build_args(k, &out, &p, &item)?;
    let o = Command::new(ff).args(&a).output().unwrap();
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr)
            .lines()
            .take(3)
            .collect::<Vec<_>>()
            .join(" / "));
    }
    let y = c.probe(ff, &out);
    Ok((out, y))
}

/// Resmin sol üst pikseli (R, G, B).
fn piksel(f: &Path) -> Vec<u8> {
    Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-i"])
        .arg(f)
        .args([
            "-vf",
            "crop=2:2:0:0",
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-",
        ])
        .output()
        .unwrap()
        .stdout[..3]
        .to_vec()
}

#[test]
#[ignore]
fn convert_deneme() {
    let d = std::env::temp_dir().join(format!("gmid-cevir-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let x = "-c:v libx264 -preset ultrafast -pix_fmt yuv420p";
    std::fs::write(
        d.join("a.srt"),
        "1\n00:00:00,000 --> 00:00:01,000\nMerhaba\n",
    )
    .unwrap();
    uret(
        &d,
        "duz.mp4",
        &format!("-f lavfi -i testsrc2=s=640x360:d=1 -f lavfi -i sine=d=1 {x} -c:a aac"),
    );
    uret(&d, "kapaksiz.flac", "-f lavfi -i sine=d=1");
    uret(
        &d,
        "kapak.jpg",
        "-f lavfi -i testsrc2=s=300x300 -frames:v 1",
    );
    let kaynak = [
        d.join("duz.mp4"),
        uret(&d, "tek-olcu.gif", "-f lavfi -i testsrc2=s=333x251:d=1:r=10"),
        uret(&d, "tek-olcu.mkv", "-f lavfi -i testsrc2=s=333x251:d=1 -c:v ffv1"),
        uret(&d, "altyazili.mp4", "-i duz.mp4 -i a.srt -map 0 -map 1 -c copy -c:s mov_text"),
        uret(&d, "veri-izli.mov", "-i duz.mp4 -map 0 -c copy -timecode 01:00:00:00"),
        uret(&d, "cok-kanalli.mkv", &format!("-f lavfi -i testsrc2=s=320x180:d=1 -f lavfi -i anoisesrc=d=1:a=0.1 -af pan=5.1(side)|c0=c0|c1=c0|c2=c0|c3=c0|c4=c0|c5=c0 {x} -c:a ac3")),
        uret(&d, "sessiz.webm", "-f lavfi -i testsrc2=s=320x180:d=1 -c:v libvpx-vp9 -deadline realtime"),
        uret(&d, "hevc.mkv", "-f lavfi -i testsrc2=s=320x180:d=1 -f lavfi -i sine=d=1 -c:v libx265 -preset ultrafast -x265-params log-level=none -c:a aac"),
        uret(&d, "eski.avi", "-f lavfi -i testsrc2=s=320x240:d=1 -f lavfi -i sine=d=1 -c:v mpeg4 -c:a mp3"),
uret(&d, "sarki.flac", "-i kapaksiz.flac -i kapak.jpg -map 0 -map 1 -c copy -disposition:v attached_pic"),
        uret(&d, "ses.mp3", "-f lavfi -i sine=d=1"),
        uret(&d, "saydam.png", "-f lavfi -i color=red@0.0:s=101x77,format=rgba -frames:v 1"),
        uret(&d, "buyuk.jpg", "-f lavfi -i testsrc2=s=1281x721 -frames:v 1"),
    ];
    let mut kusur = Vec::new();
    for k in &kaynak {
        let ad = k.file_name().unwrap().to_string_lossy().into_owned();
        let c = Converter::default().probe(Path::new("ffmpeg"), k);
        for t in targets_for(&c.kind) {
            match cevir(k, t, 0) {
                Ok((o, y)) => {
                    let ses_hedef = ["mp3", "m4a", "wav", "flac", "ogg", "opus"].contains(&t);
                    let sorun = if c.kind != "image" && (y.duration < 0.8 || y.duration > 1.5) {
                        format!("süre {}", y.duration)
                    } else if ses_hedef && y.acodec.is_empty() {
                        "ses yok".into()
                    } else if c.kind == "video"
                        && !ses_hedef
                        && t != "gif"
                        && y.acodec.is_empty() != c.acodec.is_empty()
                    {
                        "ses kayboldu".into()
                    } else if c.kind == "image"
                        && t != "ico"
                        && (y.width, y.height) != (c.width, c.height)
                    {
                        format!("ölçü {}x{}", y.width, y.height)
                    } else {
                        String::new()
                    };
                    if !sorun.is_empty() {
                        kusur.push(format!("{ad} → {t}: {sorun}"));
                    }
                    if ad == "saydam.png" && t == "jpg" && piksel(&o) != [255, 255, 255] {
                        kusur.push(format!("saydam yer beyaz değil: {:?}", piksel(&o)));
                    }
                    let _ = std::fs::remove_file(o);
                }
                Err(e) => {
                    if e != "Bu dosyada ses yok." {
                        kusur.push(format!("{ad} → {t}: {e}"));
                    }
                }
            }
        }
    }
    // Dik çekilmiş video: kısa kenar 360 olmalı.
    let dik = uret(
        &d,
        "dik.mp4",
        &format!("-f lavfi -i testsrc2=s=720x1280:d=1 {x}"),
    );
    let y = cevir(&dik, "mp4", 360).unwrap().1;
    if (y.width, y.height) != (360, 640) {
        kusur.push(format!("dik video {}x{}", y.width, y.height));
    }
    let kapak = |f: &Path| {
        let o = Command::new("ffmpeg").arg("-i").arg(f).output().unwrap();
        String::from_utf8_lossy(&o.stderr).contains("attached pic")
    };
    for t in ["mp3", "m4a", "flac"] {
        match cevir(&d.join("sarki.flac"), t, 0) {
            Ok((o, _)) if kapak(&o) => {}
            x => kusur.push(format!("sarki.flac → {t}: kapak yok ({:?})", x.err())),
        }
    }
    let _ = std::fs::remove_dir_all(&d);
    assert!(kusur.is_empty(), "{kusur:#?}");
}
