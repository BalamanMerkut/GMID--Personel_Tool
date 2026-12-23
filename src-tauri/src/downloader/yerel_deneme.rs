// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! İndiricinin gerçek yt-dlp ve FFmpeg ile baştan sona denemesi: videolar burada üretilir, küçük bir yerel
//! site onları film sitelerinin verdiği biçimlerde (ayrı sesli HLS, dublaj, DASH, doğrudan dosya) sunar.
//! PATH'te `yt-dlp` ve `ffmpeg` ister: `cargo test yerel_deneme -- --ignored --nocapture`.

use super::ytdlp::{self, Context, Parsed, QualityOption};
use super::{eksik_ses, finalize, find_finished, medya_mi, subs, tools, Downloader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn bul(ad: &str) -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|d| d.join(ad))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("{ad} PATH'te yok"))
}

fn ffmpeg(dir: &Path, args: &str) {
    let o = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-y"])
        .args(args.split_whitespace())
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "{args}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

struct Site {
    kok: PathBuf,
    adres: String,
}

/// Videoları üretir ve sunar.
fn site(kok: &Path) -> Site {
    let s = kok.join("site");
    std::fs::create_dir_all(&s).unwrap();
    let yaz = |ad: &str, m: &str| std::fs::write(s.join(ad), m).unwrap();
    let v = "-f lavfi -i testsrc2=size=640x360:rate=25:duration=6";
    let x264 = "-c:v libx264 -preset ultrafast -g 25 -pix_fmt yuv420p";
    ffmpeg(
        &s,
        &format!("{v} -f lavfi -i sine=frequency=440:duration=6 {x264} -c:a aac tam.mp4"),
    );
    ffmpeg(&s, &format!("{v} {x264} -an sessiz.mp4"));
    ffmpeg(
        &s,
        "-f lavfi -i sine=frequency=300:duration=6 -c:a aac tr.m4a",
    );
    ffmpeg(
        &s,
        "-f lavfi -i sine=frequency=900:duration=6 -c:a aac en.m4a",
    );
    let hls = "-c copy -f hls -hls_time 2 -hls_playlist_type vod";
    ffmpeg(&s, &format!("-i sessiz.mp4 {hls} v.m3u8"));
    ffmpeg(&s, &format!("-i tam.mp4 {hls} tam.m3u8"));
    ffmpeg(&s, &format!("-i tr.m4a {hls} tr.m3u8"));
    ffmpeg(&s, &format!("-i en.m4a {hls} en.m3u8"));
    ffmpeg(
        &s,
        "-i sessiz.mp4 -i tr.m4a -map 0:v -map 1:a -c copy -f dash -seg_duration 2 dash.mpd",
    );
    yaz("tr.vtt", "WEBVTT\n\n00:00.000 --> 00:02.000\nMerhaba\n");
    yaz("altyazi.m3u8", "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXTINF:6,\ntr.vtt\n#EXT-X-ENDLIST\n");
    // Ayrı ses, türü yazmıyor (film sitelerinin çoğu böyle).
    yaz("ayri.m3u8", "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"Ses\",DEFAULT=YES,URI=\"tr.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360,AUDIO=\"a\"\nv.m3u8\n");
    // Ayrı ses; yalnız görüntünün türü yazıyor.
    yaz("yarim.m3u8", "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"Ses\",DEFAULT=YES,URI=\"tr.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360,CODECS=\"avc1.42c01e\",AUDIO=\"a\"\nv.m3u8\n");
    // Ses görüntünün içinde ama tür satırında yalnız görüntü var.
    yaz("ic.m3u8", "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360,CODECS=\"avc1.42c01e\"\ntam.m3u8\n");
    // Çözünürlük yazmıyor.
    yaz("olcusuz.m3u8", "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"Ses\",DEFAULT=YES,URI=\"tr.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=800000,AUDIO=\"a\"\nv.m3u8\n");
    // İki dublaj ve altyazı.
    yaz("dublaj.m3u8", "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"Türkçe\",LANGUAGE=\"tr\",DEFAULT=YES,URI=\"tr.m3u8\"\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"English\",LANGUAGE=\"en\",URI=\"en.m3u8\"\n#EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID=\"s\",NAME=\"Türkçe\",LANGUAGE=\"tr\",URI=\"altyazi.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360,CODECS=\"avc1.42c01e,mp4a.40.2\",AUDIO=\"a\",SUBTITLES=\"s\"\nv.m3u8\n");
    yaz("bos.mp4", "");
    yaz("sahte.mp4", "<html>Bulunamadı</html>");
    yaz("sayfa.html", "<html><head><title>Akşam Filmi izle</title></head><body><video><source src=\"tam.mp4\" type=\"video/mp4\"></video></body></html>");
    yaz("iki.html", "<html><head><title>İki parça</title></head><body><video src=\"tam.mp4\"></video><video src=\"sessiz.mp4\"></video></body></html>");

    let sunucu = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let adres = format!("http://{}", sunucu.server_addr().to_ip().unwrap());
    let kok = s.clone();
    std::thread::spawn(move || {
        for r in sunucu.incoming_requests() {
            let yol = r.url().split('?').next().unwrap().trim_start_matches('/');
            let tur = match yol.rsplit('.').next().unwrap() {
                "m3u8" => "application/vnd.apple.mpegurl",
                "mpd" => "application/dash+xml",
                "mp4" => "video/mp4",
                "html" => "text/html; charset=utf-8",
                "vtt" => "text/vtt",
                _ => "application/octet-stream",
            };
            let _ = match std::fs::read(kok.join(yol)) {
                Ok(b) => r.respond(
                    tiny_http::Response::from_data(b)
                        .with_header(tiny_http::Header::from_bytes("Content-Type", tur).unwrap()),
                ),
                Err(_) => r.respond(tiny_http::Response::empty(404)),
            };
        }
    });
    Site { kok: s, adres }
}

/// (görüntü sayısı, ses sayısı)
fn akis(f: &Path) -> (usize, usize) {
    let o = Command::new("ffmpeg")
        .args(["-hide_banner", "-nostdin", "-i"])
        .arg(f)
        .output()
        .unwrap();
    let t = String::from_utf8_lossy(&o.stderr).into_owned();
    let say = |k: &str| {
        t.lines()
            .filter(|l| l.contains("Stream #0:") && l.contains(k))
            .count()
    };
    (say(": Video:"), say(": Audio:"))
}

fn dosyalar(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

/// Uygulamadaki sırayla indirir: komut, dosya bulma, son işlem, altyazı ve dublajlar.
fn indir(
    kok: &Path,
    ad: &str,
    url: &str,
    o: &QualityOption,
    ctx: &Context,
    id: &str,
) -> Result<(PathBuf, Vec<String>), String> {
    let (dir, th) = (kok.join("inen").join(ad), kok.join("resim"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&th).unwrap();
    let c = tools::ytdlp(kok)
        .args(ytdlp::download_args(url, o, &dir, &th, None, ctx, id))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let hata = String::from_utf8_lossy(&c.stderr).into_owned();
    if !c.status.success() {
        return Err(format!(
            "{} | kalan: {:?}",
            ytdlp::friendly_error(&hata),
            dosyalar(&dir)
        ));
    }
    let f = String::from_utf8_lossy(&c.stdout)
        .lines()
        .find_map(|l| match ytdlp::parse_line(l) {
            ytdlp::Line::File(f) => Some(f),
            _ => None,
        })
        .filter(|f| Path::new(f).is_file())
        .or_else(|| find_finished(&dir, id, o.audio_only))
        .ok_or_else(|| format!("dosya yok: {hata}"))?;
    if !medya_mi(kok, Path::new(&f)) {
        let _ = std::fs::remove_file(&f);
        return Err("video değil".into());
    }
    if !o.audio_only {
        eksik_ses(kok, url, Path::new(&f), None, ctx);
    }
    let f = PathBuf::from(finalize(kok, &f, &ytdlp::dub_plan(ctx).1));
    subs::fetch_after(
        kok.to_path_buf(),
        url.into(),
        f.clone(),
        ctx.clone(),
        o.audio_only,
    );
    if !ctx.sub_langs.is_empty() || !ctx.extra_audio.is_empty() {
        std::thread::sleep(std::time::Duration::from_secs(4));
    }
    Ok((f, dosyalar(&dir)))
}

#[test]
#[ignore]
fn yerel_deneme() {
    let kok = std::env::temp_dir().join(format!("gmid-indirici-{}", std::process::id()));
    let arac = tools::dir(&kok).join("ffmpeg");
    std::fs::create_dir_all(&arac).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(bul("yt-dlp"), tools::ytdlp_path(&kok)).unwrap();
        symlink(bul("ffmpeg"), arac.join("ffmpeg")).unwrap();
        symlink(bul("ffprobe"), arac.join("ffprobe")).unwrap();
    }
    let s = site(&kok);
    let d = Downloader::default();
    let film = Context {
        referer: Some(format!("{}/sayfa.html", s.adres)),
        title: Some("Akşam Filmi: 1. Bölüm".into()),
        ..Default::default()
    };
    let mut kusur = Vec::new();
    for (yol, ek, ses) in [
        ("tam.mp4", Context::default(), 1),
        ("ayri.m3u8", Context::default(), 1),
        ("yarim.m3u8", Context::default(), 1),
        ("ic.m3u8", Context::default(), 1),
        ("olcusuz.m3u8", Context::default(), 1),
        ("dash.mpd", Context::default(), 1),
        ("sayfa.html", Context::default(), 1),
        (
            "dublaj.m3u8",
            Context {
                sub_langs: vec!["tr".into()],
                extra_audio: vec!["tr".into(), "en".into()],
                ..Default::default()
            },
            1,
        ),
    ] {
        let url = format!("{}/{yol}", s.adres);
        let ctx = Context {
            sub_langs: ek.sub_langs,
            extra_audio: ek.extra_audio,
            ..film.clone()
        };
        let p = match d.probe(&kok, &url, &ctx, false) {
            Ok(Parsed::Video(p)) => p,
            x => {
                kusur.push(format!("{yol}: çözümlenemedi {x:?}"));
                continue;
            }
        };
        println!(
            "{yol}: {} | {:?} | ses {:?} altyazı {:?}",
            p.video_id,
            p.options
                .iter()
                .map(|o| (&o.id, &o.format))
                .collect::<Vec<_>>(),
            p.audio_langs,
            p.subtitles
        );
        for o in p.options.iter().filter(|o| o.recommended || o.audio_only) {
            let ad = format!("{yol}-{}", o.id);
            match indir(&kok, &ad, &p.url, o, &ctx, &p.video_id) {
                Ok((f, hepsi)) => {
                    let a = akis(&f);
                    println!("  {} {a:?} {hepsi:?}", o.id);
                    if a != (if o.audio_only { 0 } else { 1 }, ses) {
                        kusur.push(format!("{ad}: akışlar {a:?}"));
                    }
                    if hepsi.len()
                        != if yol == "dublaj.m3u8" && !o.audio_only {
                            3
                        } else {
                            1
                        }
                    {
                        kusur.push(format!("{ad}: dosyalar {hepsi:?}"));
                    }
                }
                Err(e) => kusur.push(format!("{ad}: {e}")),
            }
        }
    }
    for yol in ["bos.mp4", "sahte.mp4", "yok.mp4"] {
        let r = d.probe(&kok, &format!("{}/{yol}", s.adres), &film, false);
        println!(
            "{yol}: {:?}",
            r.as_ref().map(|p| match p {
                Parsed::Video(p) => p.options.len(),
                _ => 0,
            })
        );
        if let Ok(Parsed::Video(p)) = r {
            let i = indir(&kok, yol, &p.url, &p.options[0], &film, &p.video_id);
            println!("  {i:?}");
            if i.is_ok() {
                kusur.push(format!("{yol}: bozuk dosya indi sayıldı"));
            }
        }
    }
    match d.probe(
        &kok,
        &format!("{}/iki.html", s.adres),
        &Context::default(),
        false,
    ) {
        Ok(Parsed::Playlist(l)) => {
            println!(
                "iki.html: {:?}",
                l.entries
                    .iter()
                    .map(|e| (&e.title, &e.url))
                    .collect::<Vec<_>>()
            );
            if l.entries.iter().any(|e| e.url.contains("youtube.com")) {
                kusur.push("iki.html: YouTube adresi uyduruldu".into());
            }
        }
        x => println!("iki.html: {x:?}"),
    }
    let _ = &s.kok;
    let _ = std::fs::remove_dir_all(&kok);
    assert!(kusur.is_empty(), "{kusur:#?}");
}
