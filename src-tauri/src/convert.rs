// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Dönüştürücü: video, ses ve görsel dosyalarını FFmpeg ile başka biçime çevirir.
//! İşler sırayla, tek tek yapılır (FFmpeg zaten bütün çekirdekleri kullanır).
//! Çıktı, kaynağın yanına aynı adla yazılır; ad doluysa sonuna " (1)" eklenir.

use crate::util;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

pub const VIDEO_TARGETS: &[&str] = &["mp4", "mkv", "webm", "mov", "avi", "gif"];
pub const AUDIO_TARGETS: &[&str] = &["mp3", "m4a", "wav", "flac", "ogg", "opus"];
pub const IMAGE_TARGETS: &[&str] = &["png", "jpg", "webp", "bmp", "ico", "tiff"];
const IMAGE_EXT: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "ico", "tif", "tiff", "jfif", "avif", "heic", "tga",
];

#[derive(Serialize, Clone, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    pub path: String,
    pub name: String,
    pub size: u64,
    /// "video" | "audio" | "image" | "unknown"
    pub kind: String,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub vcodec: String,
    pub acodec: String,
    /// Şarkının kapak resmi var (JPEG ya da PNG).
    #[serde(skip)]
    kapak: bool,
    /// Resmin saydam yerleri olabilir.
    #[serde(skip)]
    saydam: bool,
    /// Altyazılar düz yazı mı (resim olarak duranlar başka biçime çevrilemez).
    #[serde(skip)]
    yazi_altyazi: bool,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub path: String,
    pub target: String,
    /// "high" | "medium" | "small"
    pub quality: String,
    /// Video için en fazla bu yükseklik (0: kaynağınki).
    #[serde(default)]
    pub height: u32,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub input: String,
    pub name: String,
    pub output: String,
    pub target: String,
    /// "queued" | "running" | "done" | "error" | "cancelled"
    pub status: String,
    pub progress: f32,
    /// Yeniden kodlamadan, yalnız kabı değiştirerek (çok hızlı).
    pub fast: bool,
    pub error: String,
    pub size: u64,
    #[serde(skip)]
    item: Option<Item>,
    #[serde(skip)]
    probe: Probe,
    #[serde(skip)]
    pid: Option<u32>,
}

#[derive(Default, Clone)]
pub struct Converter {
    jobs: Arc<Mutex<Vec<Job>>>,
    busy: Arc<Mutex<bool>>,
}

/// `ffmpeg -i` çıktısından süre, çözünürlük ve kodekleri okur.
pub fn parse_probe(path: &Path, stderr: &str) -> Probe {
    let mut p = Probe {
        path: path.to_string_lossy().into_owned(),
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        size: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
        ..Default::default()
    };
    let mut video = false;
    let mut audio = false;
    for line in stderr.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("Duration: ") {
            let t = rest.split(',').next().unwrap_or("");
            let parts: Vec<f64> = t.split(':').filter_map(|x| x.parse().ok()).collect();
            if parts.len() == 3 {
                p.duration = parts[0] * 3600.0 + parts[1] * 60.0 + parts[2];
            }
        } else if line.starts_with("Stream #") {
            if let Some(i) = line.find(": Video: ") {
                let rest = &line[i + 9..];
                if line.contains("(attached pic)") {
                    p.kapak |= rest.starts_with("mjpeg") || rest.starts_with("png");
                    continue;
                }
                if video {
                    continue;
                }
                video = true;
                p.saydam = [
                    "rgba", "bgra", "argb", "abgr", "yuva", "gbrap", "ya8", "ya16", "pal8",
                ]
                .iter()
                .any(|k| rest.contains(k));
                p.vcodec = rest.split([' ', ',']).next().unwrap_or("").to_string();
                // "…, 1920x1080 [SAR …" ya da "…, 1920x1080, …"
                for tok in rest.split([',', ' ']) {
                    if let Some((w, h)) = tok.split_once('x') {
                        if let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) {
                            if w > 0 && h > 0 {
                                p.width = w;
                                p.height = h;
                                break;
                            }
                        }
                    }
                }
            } else if let Some(i) = line.find(": Subtitle: ") {
                let ad = line[i + 12..].split([' ', ',']).next().unwrap_or("");
                p.yazi_altyazi |= matches!(
                    ad,
                    "mov_text" | "subrip" | "ass" | "ssa" | "webvtt" | "text"
                );
            } else if let Some(i) = line.find(": Audio: ") {
                if audio {
                    continue;
                }
                audio = true;
                p.acodec = line[i + 9..]
                    .split([' ', ','])
                    .next()
                    .unwrap_or("")
                    .to_string();
            }
        }
    }
    let ext = ext_of(path);
    p.kind = if video && (IMAGE_EXT.contains(&ext.as_str()) || p.duration == 0.0 && !audio) {
        "image"
    } else if video {
        "video"
    } else if audio {
        "audio"
    } else {
        "unknown"
    }
    .into();
    p
}

fn ext_of(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Bu tür bir dosya hangi biçimlere çevrilebilir.
pub fn targets_for(kind: &str) -> Vec<&'static str> {
    match kind {
        "video" => [VIDEO_TARGETS, AUDIO_TARGETS].concat(),
        "audio" => AUDIO_TARGETS.to_vec(),
        "image" => IMAGE_TARGETS.to_vec(),
        _ => vec![],
    }
}

/// Kaynak dosyanın yanında, olmayan bir çıktı adı seçer: `ad.mp3`, `ad (1).mp3`…
pub fn output_path(input: &Path, target: &str) -> PathBuf {
    let dir = input.parent().unwrap_or(Path::new("."));
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "dosya".into());
    let first = dir.join(format!("{stem}.{target}"));
    if !first.exists() && first != input {
        return first;
    }
    (1..)
        .map(|n| dir.join(format!("{stem} ({n}).{target}")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

/// FFmpeg argümanları (giriş ve çıkış dahil). İkinci değer: yeniden kodlamadan mı.
pub fn build_args(
    input: &Path,
    output: &Path,
    probe: &Probe,
    item: &Item,
) -> Result<(Vec<String>, bool), String> {
    let t = item.target.as_str();
    let q = match item.quality.as_str() {
        "high" => 0,
        "small" => 2,
        _ => 1,
    };
    let pick = |v: [&str; 3]| v[q].to_string();
    let mut a: Vec<String> = ["-hide_banner", "-nostdin", "-loglevel", "error", "-y"]
        .map(String::from)
        .to_vec();
    a.extend(["-progress".into(), "pipe:1".into(), "-nostats".into()]);
    a.extend(["-i".into(), input.to_string_lossy().into_owned()]);
    let mut fast = false;
    // "720p" kısa kenardır: dik çekilmiş telefon videosu (üstelik dosyada yan yazar) avuç içi kadar kalmasın.
    let resize = item.height > 0 && probe.height.min(probe.width) > item.height;
    let scale = |h: u32| format!("scale='if(gt(iw,ih),-2,{h})':'if(gt(iw,ih),{h},-2)'");
    let v = probe.vcodec.as_str();
    let ac = probe.acodec.as_str();

    let audio_args = |a: &mut Vec<String>| -> bool {
        // Ses zaten istenen biçimdeyse yeniden kodlama.
        let same = matches!(
            (t, ac),
            ("mp3", "mp3")
                | ("m4a", "aac")
                | ("flac", "flac")
                | ("opus", "opus")
                | ("ogg", "vorbis")
        );
        if same {
            a.extend(["-c:a".into(), "copy".into()]);
            return true;
        }
        match t {
            "mp3" => a.extend([
                "-c:a".into(),
                "libmp3lame".into(),
                "-b:a".into(),
                pick(["320k", "192k", "128k"]),
            ]),
            "m4a" => a.extend([
                "-c:a".into(),
                "aac".into(),
                "-b:a".into(),
                pick(["256k", "192k", "128k"]),
            ]),
            "wav" => a.extend(["-c:a".into(), "pcm_s16le".into()]),
            "flac" => a.extend(["-c:a".into(), "flac".into()]),
            "ogg" => a.extend([
                "-c:a".into(),
                "libvorbis".into(),
                "-q:a".into(),
                pick(["7", "5", "3"]),
            ]),
            "opus" => a.extend([
                "-c:a".into(),
                "libopus".into(),
                "-b:a".into(),
                pick(["192k", "128k", "96k"]),
            ]),
            _ => {}
        }
        false
    };

    match probe.kind.as_str() {
        "image" => {
            if !IMAGE_TARGETS.contains(&t) {
                return Err(format!("Görsel {t} biçimine çevrilemez."));
            }
            a.extend(["-frames:v".into(), "1".into()]);
            // JPG saydamlık tutmaz: saydam yerler beyaz olsun (yoksa altta kalan rastgele renk görünür).
            if t == "jpg" && probe.saydam && probe.width > 0 && probe.height > 0 {
                a.extend([
                    "-filter_complex".into(),
                    format!(
                        "color=white:s={}x{},format=rgba[z];[0:v]format=rgba[r];[z][r]overlay=shortest=1:format=rgb",
                        probe.width, probe.height
                    ),
                ]);
            }
            match t {
                "jpg" => a.extend(["-q:v".into(), pick(["2", "4", "8"])]),
                "webp" => a.extend([
                    "-c:v".into(),
                    "libwebp".into(),
                    "-quality".into(),
                    pick(["92", "80", "60"]),
                ]),
                "ico" => a.extend([
                    "-vf".into(),
                    "scale='min(256,iw)':'min(256,ih)':force_original_aspect_ratio=decrease".into(),
                ]),
                _ => {}
            }
        }
        "audio" | "video" if AUDIO_TARGETS.contains(&t) => {
            if probe.acodec.is_empty() {
                return Err("Bu dosyada ses yok.".into());
            }
            a.extend(["-map".into(), "0:a:0".into()]);
            // Albüm kapağı, tutabilen biçimlere taşınır.
            if probe.kapak && matches!(t, "mp3" | "m4a" | "flac") {
                a.extend(
                    [
                        "-map",
                        "0:v:0",
                        "-c:v",
                        "copy",
                        "-disposition:v",
                        "attached_pic",
                    ]
                    .map(String::from),
                );
            } else {
                a.push("-vn".into());
            }
            fast = audio_args(&mut a);
            if t == "opus" && !fast {
                a.extend(OPUS_KANAL.map(String::from));
            }
        }
        "video" if t == "gif" => {
            let h = if item.height > 0 {
                item.height
            } else {
                pick_u(q, [480, 360, 240])
            };
            let h = if probe.height > 0 {
                h.min(probe.height)
            } else {
                h
            };
            let fps = pick(["15", "12", "10"]);
            a.extend([
                "-vf".into(),
                format!("fps={fps},scale=-2:{h}:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5"),
                "-loop".into(),
                "0".into(),
            ]);
        }
        "video" if VIDEO_TARGETS.contains(&t) => {
            let copy_ok = !resize
                && match t {
                    "mkv" => true,
                    "mp4" | "mov" => {
                        matches!(v, "h264" | "hevc") && matches!(ac, "" | "aac" | "mp3" | "ac3")
                    }
                    "webm" => {
                        matches!(v, "vp8" | "vp9" | "av1") && matches!(ac, "" | "opus" | "vorbis")
                    }
                    _ => false,
                };
            if copy_ok {
                fast = true;
                a.extend(["-map".into(), "0:v:0".into(), "-map".into(), "0:a?".into()]);
                // MKV altyazıyı da taşır; MP4'ün altyazı biçimini tanımadığı için yazıya çevrilir.
                let kapsayici = ext_of(input);
                let mp4_ailesi = matches!(kapsayici.as_str(), "mp4" | "m4v" | "mov" | "3gp");
                let altyazi = t == "mkv" && (!mp4_ailesi || probe.yazi_altyazi);
                if altyazi {
                    a.extend(["-map".into(), "0:s?".into()]);
                }
                a.extend(["-c".into(), "copy".into()]);
                if altyazi && mp4_ailesi {
                    a.extend(["-c:s".into(), "srt".into()]);
                }
                // iPhone ve QuickTime, H.265'i yalnız bu etiketle açar.
                if t != "mkv" && v == "hevc" {
                    a.extend(["-tag:v".into(), "hvc1".into()]);
                }
                if t == "mp4" || t == "mov" {
                    a.extend(["-movflags".into(), "+faststart".into()]);
                }
            } else {
                a.extend([
                    "-map".into(),
                    "0:v:0".into(),
                    "-map".into(),
                    "0:a:0?".into(),
                ]);
                if resize {
                    a.extend(["-vf".into(), scale(item.height)]);
                }
                match t {
                    "webm" => a.extend(
                        [
                            "-c:v",
                            "libvpx-vp9",
                            "-b:v",
                            "0",
                            "-row-mt",
                            "1",
                            "-deadline",
                            "good",
                            "-cpu-used",
                            "4",
                            "-crf",
                        ]
                        .map(String::from)
                        .into_iter()
                        .chain([
                            pick(["30", "34", "40"]),
                            "-c:a".into(),
                            "libopus".into(),
                            "-b:a".into(),
                            pick(["160k", "128k", "96k"]),
                        ])
                        .chain(OPUS_KANAL.map(String::from)),
                    ),
                    "avi" => a.extend([
                        "-c:v".into(),
                        "mpeg4".into(),
                        "-q:v".into(),
                        pick(["3", "5", "8"]),
                        "-c:a".into(),
                        "libmp3lame".into(),
                        "-b:a".into(),
                        "192k".into(),
                    ]),
                    _ => {
                        a.extend(
                            [
                                "-c:v", "libx264", "-preset", "medium", "-pix_fmt", "yuv420p",
                                "-crf",
                            ]
                            .map(String::from),
                        );
                        a.push(pick(["18", "23", "28"]));
                        a.extend([
                            "-c:a".into(),
                            "aac".into(),
                            "-b:a".into(),
                            pick(["192k", "160k", "128k"]),
                        ]);
                        if t != "mkv" {
                            a.extend(["-movflags".into(), "+faststart".into()]);
                        }
                    }
                }
            }
        }
        _ => return Err(format!("Bu dosya {t} biçimine çevrilemez.")),
    }
    a.push(output.to_string_lossy().into_owned());
    Ok((a, fast))
}

/// Opus, filmlerdeki "5.1(side)" ses düzenini kabul etmez; en yakın bildiği düzene çevrilir.
const OPUS_KANAL: [&str; 2] = [
    "-af",
    "aformat=channel_layouts=7.1|5.1|quad|3.0|stereo|mono",
];

fn pick_u(q: usize, v: [u32; 3]) -> u32 {
    v[q]
}

impl Converter {
    pub fn probe(&self, ffmpeg: &Path, path: &Path) -> Probe {
        let mut cmd = Command::new(ffmpeg);
        cmd.args(["-hide_banner", "-nostdin", "-i"]).arg(path);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        util::hide_console(&mut cmd);
        let err = cmd
            .output()
            .map(|o| String::from_utf8_lossy(&o.stderr).into_owned())
            .unwrap_or_default();
        parse_probe(path, &err)
    }

    pub fn list(&self) -> Vec<Job> {
        self.jobs.lock().unwrap().clone()
    }

    fn emit(&self, app: &AppHandle) {
        let _ = app.emit("convert-progress", self.list());
    }

    pub fn enqueue(&self, app: &AppHandle, ffmpeg: PathBuf, items: Vec<Item>) -> Vec<String> {
        let mut ids = vec![];
        {
            let mut jobs = self.jobs.lock().unwrap();
            for it in items {
                let input = PathBuf::from(&it.path);
                let probe = self.probe(&ffmpeg, &input);
                let id = util::new_id();
                let mut job = Job {
                    id: id.clone(),
                    input: it.path.clone(),
                    name: probe.name.clone(),
                    output: String::new(),
                    target: it.target.clone(),
                    status: "queued".into(),
                    progress: 0.0,
                    fast: false,
                    error: String::new(),
                    size: 0,
                    item: Some(it),
                    probe,
                    pid: None,
                };
                if job.probe.kind == "unknown" {
                    job.status = "error".into();
                    job.error = "Dosya okunamadı ya da desteklenmiyor.".into();
                }
                jobs.push(job);
                ids.push(id);
            }
        }
        self.emit(app);
        self.kick(app, ffmpeg);
        ids
    }

    fn kick(&self, app: &AppHandle, ffmpeg: PathBuf) {
        {
            let mut busy = self.busy.lock().unwrap();
            if *busy {
                return;
            }
            *busy = true;
        }
        let me = self.clone();
        let app = app.clone();
        std::thread::spawn(move || {
            loop {
                let next = {
                    let mut jobs = me.jobs.lock().unwrap();
                    jobs.iter_mut().find(|j| j.status == "queued").map(|j| {
                        j.status = "running".into();
                        j.clone()
                    })
                };
                let Some(job) = next else { break };
                me.emit(&app);
                me.run(&app, &ffmpeg, job);
                me.emit(&app);
            }
            *me.busy.lock().unwrap() = false;
        });
    }

    fn update(&self, id: &str, f: impl FnOnce(&mut Job)) {
        if let Some(j) = self.jobs.lock().unwrap().iter_mut().find(|j| j.id == id) {
            f(j);
        }
    }

    fn run(&self, app: &AppHandle, ffmpeg: &Path, job: Job) {
        let Some(item) = job.item.clone() else { return };
        let input = PathBuf::from(&job.input);
        let output = output_path(&input, &item.target);
        let (args, fast) = match build_args(&input, &output, &job.probe, &item) {
            Ok(x) => x,
            Err(e) => {
                self.update(&job.id, |j| {
                    j.status = "error".into();
                    j.error = e;
                });
                return;
            }
        };
        let out_s = output.to_string_lossy().into_owned();
        self.update(&job.id, |j| {
            j.output = out_s.clone();
            j.fast = fast;
        });
        let mut cmd = Command::new(ffmpeg);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        util::background_process(&mut cmd);
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                self.update(&job.id, |j| {
                    j.status = "error".into();
                    j.error = format!("FFmpeg başlatılamadı: {e}");
                });
                return;
            }
        };
        let pid = child.id();
        self.update(&job.id, |j| j.pid = Some(pid));
        let mut stderr = child.stderr.take();
        let err_reader = std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(e) = stderr.as_mut() {
                let _ = e.read_to_string(&mut s);
            }
            s
        });
        let total = job.probe.duration.max(0.001);
        let mut last = std::time::Instant::now();
        if let Some(out) = child.stdout.take() {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if let Some(us) = line
                    .strip_prefix("out_time_us=")
                    .or_else(|| line.strip_prefix("out_time_ms="))
                {
                    if let Ok(us) = us.trim().parse::<f64>() {
                        let p = ((us / 1_000_000.0) / total).clamp(0.0, 0.99) as f32;
                        self.update(&job.id, |j| j.progress = p);
                        if last.elapsed().as_millis() > 400 {
                            last = std::time::Instant::now();
                            self.emit(app);
                        }
                    }
                }
            }
        }
        let ok = child.wait().map(|s| s.success()).unwrap_or(false);
        let err = err_reader.join().unwrap_or_default();
        let cancelled = self
            .jobs
            .lock()
            .unwrap()
            .iter()
            .any(|j| j.id == job.id && j.status == "cancelled");
        if cancelled || !ok {
            let _ = std::fs::remove_file(&output);
        }
        if cancelled {
            return;
        }
        let size = std::fs::metadata(&output).map(|m| m.len()).unwrap_or(0);
        self.update(&job.id, |j| {
            j.pid = None;
            if ok && size > 0 {
                j.status = "done".into();
                j.progress = 1.0;
                j.size = size;
            } else {
                j.status = "error".into();
                j.error = friendly_error(&err);
            }
        });
        if ok && size > 0 {
            crate::log::write(&format!("Dönüştürücü: {} → {}", job.name, out_s));
        }
    }

    pub fn cancel(&self, app: &AppHandle, id: &str) {
        let pid = {
            let mut jobs = self.jobs.lock().unwrap();
            let Some(j) = jobs.iter_mut().find(|j| j.id == id) else {
                return;
            };
            if !matches!(j.status.as_str(), "queued" | "running") {
                return;
            }
            j.status = "cancelled".into();
            j.pid.take()
        };
        if let Some(pid) = pid {
            util::kill_tree(pid);
        }
        self.emit(app);
    }

    /// Bitmiş, hatalı ve iptal edilmiş işleri listeden kaldırır (dosyalara dokunmaz).
    pub fn clear(&self, app: &AppHandle) {
        self.jobs
            .lock()
            .unwrap()
            .retain(|j| matches!(j.status.as_str(), "queued" | "running"));
        self.emit(app);
    }

    /// Tamamlanmış bir işin çıktı yolu (yalnız bu oturumda üretilen dosyalar).
    pub fn output_of(&self, id: &str) -> Option<PathBuf> {
        self.jobs
            .lock()
            .unwrap()
            .iter()
            .find(|j| j.id == id && j.status == "done")
            .map(|j| PathBuf::from(&j.output))
    }
}

fn friendly_error(err: &str) -> String {
    if util::disk_dolu(err) {
        return util::DISK_DOLU.into();
    }
    let last = err
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or("")
        .to_string();
    if last.is_empty() {
        "Dönüştürme başarısız oldu.".into()
    } else {
        format!(
            "Dönüştürme başarısız: {}",
            last.chars().take(200).collect::<String>()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIDEO: &str = "Input #0, mov,mp4,m4a,3gp,3g2,mj2, from 'a.mp4':\n  Duration: 00:01:14.50, start: 0.000000, bitrate: 5000 kb/s\n  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709, progressive), 1920x1080 [SAR 1:1 DAR 16:9], 4800 kb/s, 60 fps\n  Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706D), 48000 Hz, stereo, fltp, 128 kb/s\n";
    const MP3: &str = "Input #0, mp3, from 'a.mp3':\n  Duration: 00:03:00.00, start: 0.025057, bitrate: 320 kb/s\n  Stream #0:0: Audio: mp3 (mp3float), 44100 Hz, stereo, fltp, 320 kb/s\n  Stream #0:1: Video: mjpeg (Baseline), yuvj420p(pc), 500x500, 90k tbr, 90k tbn (attached pic)\n";
    const PNG: &str = "Input #0, png_pipe, from 'a.png':\n  Duration: N/A, bitrate: N/A\n  Stream #0:0: Video: png, rgba(pc), 800x600, 25 tbr, 25 tbn\n";

    fn item(t: &str) -> Item {
        Item {
            path: "a".into(),
            target: t.into(),
            quality: "medium".into(),
            height: 0,
        }
    }

    #[test]
    fn probes_are_parsed() {
        let v = parse_probe(Path::new("a.mp4"), VIDEO);
        assert_eq!(
            (
                v.kind.as_str(),
                v.width,
                v.height,
                v.vcodec.as_str(),
                v.acodec.as_str()
            ),
            ("video", 1920, 1080, "h264", "aac")
        );
        assert!((v.duration - 74.5).abs() < 0.01);
        let a = parse_probe(Path::new("a.mp3"), MP3);
        assert_eq!(
            (a.kind.as_str(), a.acodec.as_str(), a.vcodec.as_str()),
            ("audio", "mp3", "")
        );
        let i = parse_probe(Path::new("a.png"), PNG);
        assert_eq!((i.kind.as_str(), i.width), ("image", 800));
    }

    #[test]
    fn args_choose_copy_or_encode() {
        let v = parse_probe(Path::new("a.mp4"), VIDEO);
        let (a, fast) =
            build_args(Path::new("a.mp4"), Path::new("a.mkv"), &v, &item("mkv")).unwrap();
        assert!(fast && a.contains(&"copy".to_string()));
        let mut small = item("mp4");
        small.height = 720;
        let (a, fast) = build_args(Path::new("a.mp4"), Path::new("b.mp4"), &v, &small).unwrap();
        assert!(
            !fast
                && a.iter()
                    .any(|x| x.starts_with("scale=") && x.contains("-2,720"))
                && a.contains(&"libx264".to_string())
        );
        let (a, fast) =
            build_args(Path::new("a.mp4"), Path::new("a.m4a"), &v, &item("m4a")).unwrap();
        assert!(fast && a.contains(&"-vn".to_string()));
        let (a, _) = build_args(Path::new("a.mp4"), Path::new("a.mp3"), &v, &item("mp3")).unwrap();
        assert!(a.contains(&"libmp3lame".to_string()));
        let (a, _) = build_args(Path::new("a.mp4"), Path::new("a.gif"), &v, &item("gif")).unwrap();
        assert!(a.iter().any(|x| x.contains("palettegen")));
        let i = parse_probe(Path::new("a.png"), PNG);
        assert!(build_args(Path::new("a.png"), Path::new("a.mp3"), &i, &item("mp3")).is_err());
        assert!(build_args(Path::new("a.png"), Path::new("a.webp"), &i, &item("webp")).is_ok());
    }

    #[test]
    fn output_names_do_not_collide() {
        let dir = std::env::temp_dir().join(format!("gmid-conv-{}", util::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("film.mp4");
        std::fs::write(&src, b"x").unwrap();
        assert_eq!(output_path(&src, "mkv"), dir.join("film.mkv"));
        assert_eq!(output_path(&src, "mp4"), dir.join("film (1).mp4"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
