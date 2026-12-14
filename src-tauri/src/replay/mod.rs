//! Anlık tekrar (Medal / ShadowPlay gibi "son X dakikayı kaydet").
//!
//! Ekran Windows'un masaüstü kopyalamasıyla (ffmpeg `ddagrab`, oyuna hiçbir şey sokulmaz) alınır, ekran
//! kartının video çipinde (NVENC / AMF / Quick Sync) sıkıştırılır; görüntü ekran kartından hiç çıkmaz,
//! işlemciye yük binmez. Kayıt diskte 10 sn'lik parçalardan bir halkada tutulur (en eskisinin üzerine
//! yazılır). "Kaydet" son N dakikanın parçalarını yeniden sıkıştırmadan klibin kendi klasöründe tek MP4'te birleştirir (sesler yanında ayrı dosya) (~1 sn).
//! Klip `Videolar\GMID\<oyun>` klasörüne gider, Kliplerim'de görünür.

mod audio;

use crate::db::Db;
use crate::paths::DataDir;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};
use tauri::{AppHandle, Emitter, Manager};

pub const SETTINGS_KEY: &str = "replay.settings";
/// Halkadaki parçaların süresi (sn).
const SEG: u32 = 10;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Kaydedilecek süre (sn).
    pub seconds: u32,
    pub fps: u32,
    /// "low" | "normal" | "high"
    pub quality: String,
    /// Oyun açılınca kendiliğinden başlar, kapanınca durur.
    pub auto: bool,
    /// Ekran sırası (0: ilk ekran).
    pub monitor: u32,
    /// Masaüstü sesi (oyun, müzik…; Discord ayrı iz).
    pub desktop: bool,
    pub mic: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            seconds: 300,
            fps: 60,
            quality: "normal".into(),
            auto: false,
            monitor: 0,
            desktop: true,
            mic: true,
        }
    }
}

impl Settings {
    fn clamped(mut self) -> Self {
        self.seconds = self.seconds.clamp(15, 1200);
        self.fps = self.fps.clamp(24, 240);
        if !["low", "normal", "high"].contains(&self.quality.as_str()) {
            self.quality = "normal".into();
        }
        self.monitor = self.monitor.min(7);
        self
    }
}

/// Bir sıkıştırıcı denemesi: kodlayıcı ve ddagrab'dan sonra gelen süzgeç (boşsa görüntü ekran kartında kalır).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Enc {
    label: &'static str,
    codec: &'static str,
    filter: &'static str,
}

/// Sırayla denenir. Görüntü ekran kartından çıkmayanlar önce; dizüstülerde ekran başka karta bağlıysa
/// görüntü önce belleğe alınır (biraz daha pahalı ama yine ekran kartında sıkıştırılır). En son işlemci.
const ENCODERS: &[Enc] = &[
    Enc {
        label: "NVIDIA",
        codec: "h264_nvenc",
        filter: "",
    },
    Enc {
        label: "AMD",
        codec: "h264_amf",
        filter: "",
    },
    Enc {
        label: "Intel",
        codec: "h264_qsv",
        filter: ",hwmap=derive_device=qsv,format=qsv",
    },
    Enc {
        label: "NVIDIA",
        codec: "h264_nvenc",
        filter: ",hwdownload,format=bgra",
    },
    Enc {
        label: "AMD",
        codec: "h264_amf",
        filter: ",hwdownload,format=bgra",
    },
    Enc {
        label: "Intel",
        codec: "h264_qsv",
        filter: ",hwdownload,format=bgra",
    },
    Enc {
        label: "İşlemci",
        codec: "libx264",
        filter: ",hwdownload,format=bgra",
    },
];

/// İşlemciyle sıkıştırırken en çok bu kadar kare (yüksek FPS oyunu kastırır).
const CPU_MAX_FPS: u32 = 60;

fn quality_q(q: &str) -> u32 {
    match q {
        "low" => 28,
        "high" => 19,
        _ => 23,
    }
}

/// Kodlayıcıya göre ayarlar: sabit kalite (çözünürlükten bağımsız), saniyede bir anahtar kare (parçalar ve
/// kırpma saniyesine kadar doğru olsun).
fn encoder_args(enc: &Enc, fps: u32, quality: &str) -> Vec<String> {
    let q = quality_q(quality).to_string();
    let mut a: Vec<String> = vec!["-c:v".into(), enc.codec.into()];
    let more: Vec<&str> = match enc.codec {
        "h264_nvenc" => vec!["-preset", "p3", "-rc", "vbr", "-cq", &q, "-b:v", "0"],
        "h264_amf" => vec![
            "-usage",
            "lowlatency",
            "-quality",
            "balanced",
            "-rc",
            "cqp",
            "-qp_i",
            &q,
            "-qp_p",
            &q,
        ],
        "h264_qsv" => vec!["-preset", "veryfast", "-global_quality", &q],
        _ => vec!["-preset", "ultrafast", "-crf", &q, "-pix_fmt", "yuv420p"],
    };
    a.extend(more.into_iter().map(String::from));
    a.extend(["-g".into(), fps.to_string(), "-bf".into(), "0".into()]);
    a
}

fn grab(monitor: u32, fps: u32, enc: &Enc) -> String {
    format!(
        "ddagrab=output_idx={monitor}:framerate={fps}:draw_mouse=1{}",
        enc.filter
    )
}

fn effective_fps(s: &Settings, enc: &Enc) -> u32 {
    if enc.codec == "libx264" {
        s.fps.min(CPU_MAX_FPS)
    } else {
        s.fps
    }
}

/// Halkadaki parça sayısı: istenen süre + şu an yazılan + birleştirirken üzerine yazılmasın diye pay.
fn ring_size(seconds: u32) -> u32 {
    seconds.div_ceil(SEG) + 3
}

/// `audio`: ses girişlerinin adresleri (varsa üç ses girişi eklenir: masaüstü, mikrofon, Discord).
fn record_args(s: &Settings, enc: &Enc, dir: &Path, audio: Option<&[String]>) -> Vec<String> {
    let fps = effective_fps(s, enc);
    let mut a: Vec<String> = [
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostdin",
        "-f",
        "lavfi",
        "-i",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    a.push(grab(s.monitor, fps, enc));
    if let Some(urls) = audio {
        for u in urls {
            a.extend(
                [
                    "-f",
                    "s16le",
                    "-ar",
                    &audio::RATE.to_string(),
                    "-ac",
                    &audio::CHANNELS.to_string(),
                    "-i",
                    u,
                ]
                .into_iter()
                .map(String::from),
            );
        }
        // 1. iz hepsi bir arada (oynatıcılar bunu çalar), sonra masaüstü / mikrofon / Discord ayrı ayrı.
        a.extend(
            [
                "-filter_complex",
                "[1:a][2:a][3:a]amix=inputs=3:normalize=0,alimiter=limit=0.95:level=0[hepsi]",
                "-map",
                "0:v",
                "-map",
                "[hepsi]",
                "-map",
                "1:a",
                "-map",
                "2:a",
                "-map",
                "3:a",
                "-c:a",
                "aac",
                "-b:a",
                "160k",
            ]
            .into_iter()
            .map(String::from),
        );
    }
    a.extend(encoder_args(enc, fps, &s.quality));
    a.extend(
        [
            "-f",
            "segment",
            "-segment_time",
            &SEG.to_string(),
            "-segment_wrap",
            &ring_size(s.seconds).to_string(),
            "-segment_format",
            "mpegts",
            "-reset_timestamps",
            "1",
        ]
        .into_iter()
        .map(String::from),
    );
    a.push(dir.join("parca%03d.ts").to_string_lossy().into_owned());
    a
}

/// Son `seconds` saniyeyi kapsayan parçalar (eskiden yeniye). Halkada sıra dosya adından değil, yazılma
/// zamanından çıkar (adlar başa sarar). Şu an yazılan (son) parça da alınır.
fn pick(mut segs: Vec<(PathBuf, SystemTime)>, seconds: u32) -> Vec<PathBuf> {
    segs.sort_by_key(|(_, t)| *t);
    let n = (seconds / SEG + 1) as usize;
    let skip = segs.len().saturating_sub(n);
    segs.into_iter().skip(skip).map(|(p, _)| p).collect()
}

fn segments(dir: &Path) -> Vec<(PathBuf, SystemTime)> {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "ts"))
                .filter_map(|e| {
                    // Yazılmakta olan parçanın boyutu/saati klasör listesinde eski (0) görünür: dosyanın kendisine bakılır.
                    let m = std::fs::metadata(e.path()).ok()?;
                    let t = m.modified().ok()?;
                    (m.len() > 0).then(|| (e.path(), t))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Klipteki ses izlerinin adları (düzenleme programlarında görünür); hepsi açık işaretli.
fn track_args() -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    let names = std::iter::once("Hepsi").chain(audio::SOURCES.iter().map(|s| s.title()));
    for (i, n) in names.enumerate() {
        // MP4/MOV'da iz adı `handler_name`'de durur (düzenleme programları onu gösterir).
        a.push(format!("-metadata:s:a:{i}"));
        a.push(format!("handler_name={n}"));
        a.push(format!("-metadata:s:a:{i}"));
        a.push(format!("title={n}"));
        // Hepsi "açık" (enabled) işaretlenir: MOV'da kapalı işaretli izleri DaVinci Resolve zaman
        // çizelgesine koymuyordu (A2–A4 boş kalıyordu). Oynatıcılar (VLC, Windows, tarayıcı) yine ilkini çalar.
        a.push(format!("-disposition:a:{i}"));
        a.push("default".into());
    }
    a
}

/// Ayrı ses dosyaları klibin klasöründe (`Masaüstü.m4a`, `Mikrofon.m4a`, `Discord.m4a`): düzenleme programı
/// çoklu izi okumazsa sürükleyip bırakmak için. Yeniden sıkıştırılmaz, anında biter.
fn split_audio(ff: &Path, clip: &Path) -> Result<(), String> {
    let dir = clip.parent().ok_or("klasör yok")?;
    let mut cmd = Command::new(ff);
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i"])
        .arg(clip);
    for (i, s) in audio::SOURCES.iter().enumerate() {
        cmd.args(["-map", &format!("0:a:{}", i + 1), "-c", "copy"])
            .arg(dir.join(format!("{}.m4a", s.title())));
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    crate::util::hide_console(&mut cmd);
    let o = cmd.output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(last_line(&String::from_utf8_lossy(&o.stderr)))
    }
}

/// ffmpeg'in birleştirme listesi (ters bölü yerine düz bölü; tek tırnak kaçışlı).
fn concat_list(parts: &[PathBuf]) -> String {
    parts
        .iter()
        .map(|p| {
            let s = p
                .to_string_lossy()
                .replace('\\', "/")
                .replace('\'', "'\\''");
            format!("file '{s}'\n")
        })
        .collect()
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub supported: bool,
    pub running: bool,
    pub starting: bool,
    /// "NVIDIA" / "AMD" / "Intel" / "İşlemci"
    pub encoder: Option<String>,
    pub fps: u32,
    /// Kaydın başladığı an (ms); kaydedilebilecek süre buradan hesaplanır.
    pub since: Option<i64>,
    /// Halkanın diskte kapladığı yer (bayt).
    pub buffer_bytes: u64,
    pub error: Option<String>,
    /// Ses kaydı var mı; Discord ayrı iz olarak alınabiliyor mu (Windows 11 gerekir).
    pub audio: bool,
    pub discord_split: bool,
    pub settings: Settings,
}

#[derive(Default)]
struct Inner {
    child: Option<Child>,
    /// Bu bilgisayarda çalışan sıkıştırıcı (bir kez denenip bulunur).
    enc: Option<Enc>,
    since: Option<i64>,
    starting: bool,
    error: Option<String>,
    /// Kullanıcı elle başlattı: oyun kapanınca durdurulmaz.
    manual: bool,
    /// Elle durduruldu: aynı oyun oturumunda kendiliğinden yeniden başlamaz.
    held: bool,
    saving: bool,
    /// Son kaydetme isteği: tuş basılı kalınca Windows tekrar gönderiyor, ikinci klip çıkmasın.
    last_save: Option<Instant>,
    /// Kayıt sesli başladı.
    has_audio: bool,
    #[cfg(windows)]
    tracks: Option<audio::Tracks>,
}

impl Inner {
    fn split(&self) -> bool {
        #[cfg(windows)]
        return self.tracks.as_ref().is_some_and(|t| t.split());
        #[cfg(not(windows))]
        false
    }
}

#[derive(Default)]
pub struct Replay {
    inner: Mutex<Inner>,
}

fn buffer_dir(app: &AppHandle) -> PathBuf {
    app.state::<DataDir>().root().join("Tekrar")
}

fn ffmpeg(app: &AppHandle) -> Option<PathBuf> {
    let exe = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    crate::downloader::tools::ffmpeg_dir(app.state::<DataDir>().root()).map(|d| d.join(exe))
}

pub fn settings(app: &AppHandle) -> Settings {
    app.state::<Db>()
        .setting_json::<Settings>(SETTINGS_KEY)
        .unwrap_or_default()
        .clamped()
}

fn last_line(s: &str) -> String {
    s.lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
        .chars()
        .take(200)
        .collect()
}

/// Kısa bir deneme kaydı: kodlayıcı bu bilgisayarda çalışıyor mu?
fn probe(ff: &Path, s: &Settings, enc: &Enc) -> Result<(), String> {
    let mut cmd = Command::new(ff);
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostdin",
        "-f",
        "lavfi",
        "-i",
    ])
    .arg(grab(s.monitor, 30, enc))
    .args(["-frames:v", "10"])
    .args(encoder_args(enc, 30, &s.quality))
    .args(["-f", "null", "-"])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::piped());
    crate::util::hide_console(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("ffmpeg açılamadı: {e}"))?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                let mut err = String::new();
                if let Some(mut e) = child.stderr.take() {
                    use std::io::Read;
                    let _ = e.read_to_string(&mut err);
                }
                return if st.success() {
                    Ok(())
                } else {
                    Err(last_line(&err))
                };
            }
            Ok(None) if started.elapsed() > Duration::from_secs(8) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("deneme kaydı yanıt vermedi".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

#[cfg(windows)]
fn above_normal(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    // Gizli konsol + biraz yüksek öncelik: oyun işlemciyi doldurduğunda kare kaçmasın (iş ekran kartında,
    // işlemci payı çok küçük).
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;
    cmd.creation_flags(CREATE_NO_WINDOW | ABOVE_NORMAL_PRIORITY_CLASS);
}

#[cfg(not(windows))]
fn above_normal(cmd: &mut Command) {
    crate::util::hide_console(cmd);
}

impl Replay {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self, app: &AppHandle) -> Status {
        let s = settings(app);
        let g = self.lock();
        let running = g.child.is_some();
        Status {
            supported: cfg!(windows),
            running,
            starting: g.starting,
            encoder: g.enc.map(|e| e.label.to_string()),
            fps: g.enc.map(|e| effective_fps(&s, &e)).unwrap_or(s.fps),
            since: g.since,
            buffer_bytes: if running {
                segments(&buffer_dir(app))
                    .iter()
                    .filter_map(|(p, _)| p.metadata().ok())
                    .map(|m| m.len())
                    .sum()
            } else {
                0
            },
            error: g.error.clone(),
            audio: g.has_audio,
            discord_split: g.split(),
            settings: s,
        }
    }

    fn changed(&self, app: &AppHandle) {
        let _ = app.emit("replay-status", self.status(app));
    }

    /// Kaydı başlatır (çalışıyorsa önce durdurur). Uzun sürebilir (ilk seferde sıkıştırıcı denenir).
    pub fn start(&self, app: &AppHandle, manual: bool) -> Result<(), String> {
        if !cfg!(windows) {
            return Err("Klip kaydı yalnızca Windows'ta çalışır.".into());
        }
        {
            let mut g = self.lock();
            if g.starting {
                return Ok(());
            }
            g.starting = true;
            g.error = None;
        }
        self.kill();
        self.changed(app);
        let r = self.spawn(app);
        match r {
            Ok(child) => {
                let mut g = self.lock();
                g.starting = false;
                g.child = Some(child);
                g.since = Some(crate::util::now_ms());
                g.manual = manual;
                g.held = false;
                drop(g);
                self.changed(app);
                Ok(())
            }
            Err(e) => {
                {
                    let mut g = self.lock();
                    g.starting = false;
                    g.error = Some(e.clone());
                }
                crate::log!("Klip kaydı başlatılamadı: {e}");
                self.changed(app);
                Err(e)
            }
        }
    }

    fn spawn(&self, app: &AppHandle) -> Result<Child, String> {
        let ff = ffmpeg(app).ok_or(
            "Klip kaydı için ffmpeg gerekli: Video İndirici → Araçlar'dan kur (ya da Kliplerim kapakları için kendiliğinden iner).",
        )?;
        let s = settings(app);
        // Kilit ayrı satırda bırakılır: `match self.lock()…` kilidi eşleşme boyunca tutar, içerideki
        // `self.lock()` kendini bekleyip donuyordu (Kliplerim de durum sorarken takılıyordu).
        let cached = self.lock().enc;
        let enc = match cached {
            Some(e) => e,
            None => {
                let mut last = String::new();
                let found = ENCODERS.iter().find(|e| match probe(&ff, &s, e) {
                    Ok(()) => true,
                    Err(err) => {
                        crate::log!("Klip kaydı: {} ({}) olmadı: {err}", e.label, e.codec);
                        last = err;
                        false
                    }
                });
                let e = *found.ok_or_else(|| {
                    format!("Ekran kaydı başlatılamadı ({last}). Ekran sırasını değiştirmeyi dene.")
                })?;
                crate::log!(
                    "Klip kaydı: {} ({}{}) kullanılıyor",
                    e.label,
                    e.codec,
                    e.filter
                );
                self.lock().enc = Some(e);
                e
            }
        };
        let dir = buffer_dir(app);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        // Önce sesli; ses yüzünden hemen kapanırsa yalnız görüntüyle yeniden denenir (kayıt yine çalışsın).
        let mut with_audio = s.desktop || s.mic;
        let mut audio_err: Option<String> = None;
        loop {
            // Ses bağlantıları ffmpeg'den önce açılır (ffmpeg başlarken onlara bağlanır).
            #[cfg(windows)]
            let tracks = if with_audio {
                match audio::Tracks::start(s.desktop, s.mic) {
                    Ok((t, urls)) => Some((urls, t)),
                    Err(e) => {
                        crate::log!("Klip kaydı: ses açılamadı ({e}); yalnız görüntü");
                        None
                    }
                }
            } else {
                None
            };
            #[cfg(windows)]
            let urls = tracks.as_ref().map(|(u, _)| u.clone());
            #[cfg(not(windows))]
            let urls: Option<Vec<String>> = None.filter(|_: &Vec<String>| with_audio);
            let log = std::fs::File::create(dir.join("ffmpeg.log")).map_err(|e| e.to_string())?;
            let mut cmd = Command::new(&ff);
            cmd.args(record_args(&s, &enc, &dir, urls.as_deref()))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(log);
            above_normal(&mut cmd);
            let mut child = cmd.spawn().map_err(|e| format!("ffmpeg açılamadı: {e}"))?;
            // Hemen kapanıyorsa (ekran bulunamadı vb.) hata olarak bildir.
            std::thread::sleep(Duration::from_millis(2000));
            if let Ok(Some(_)) = child.try_wait() {
                let err =
                    last_line(&std::fs::read_to_string(dir.join("ffmpeg.log")).unwrap_or_default());
                if urls.is_some() {
                    crate::log!("Klip kaydı sesle açılamadı ({err}); yalnız görüntüyle deneniyor");
                    let _ = std::fs::copy(dir.join("ffmpeg.log"), dir.join("ffmpeg-ses.log"));
                    audio_err = Some(err);
                    with_audio = false;
                    continue;
                }
                // Bir dahaki sefere sıkıştırıcı yeniden denensin.
                self.lock().enc = None;
                return Err(format!("Kayıt hemen durdu: {err}"));
            }
            crate::log!(
                "Klip kaydı başladı ({} sn, {} FPS, {}, ses: {})",
                s.seconds,
                effective_fps(&s, &enc),
                enc.label,
                urls.is_some()
            );
            let mut g = self.lock();
            g.has_audio = urls.is_some();
            if urls.is_none() && (s.desktop || s.mic) {
                g.error = Some(format!(
                    "Ses kaydı açılamadı ({}); yalnız görüntü kaydediliyor.",
                    audio_err.as_deref().unwrap_or("ses bağlantısı kurulamadı")
                ));
            }
            #[cfg(windows)]
            {
                g.tracks = tracks.map(|(_, t)| t);
            }
            return Ok(child);
        }
    }

    fn kill(&self) {
        let mut g = self.lock();
        if let Some(mut c) = g.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        g.since = None;
        g.has_audio = false;
        #[cfg(windows)]
        {
            g.tracks = None;
        }
    }

    pub fn stop(&self, app: &AppHandle, by_user: bool) {
        self.kill();
        {
            let mut g = self.lock();
            g.manual = false;
            if by_user {
                g.held = true;
            }
        }
        let _ = std::fs::remove_dir_all(buffer_dir(app));
        crate::log!("Klip kaydı durdu");
        self.changed(app);
    }

    pub fn shutdown(&self) {
        self.kill();
    }

    /// Son N saniyeyi klip olarak kaydeder; dosyanın yolunu döner.
    pub fn save(&self, app: &AppHandle) -> Result<PathBuf, String> {
        {
            let mut g = self.lock();
            if g.child.is_none() {
                return Err("Klip kaydı kapalı (Kliplerim'den başlat).".into());
            }
            if g.saving
                || g.last_save
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(5))
            {
                return Err(String::new());
            }
            g.last_save = Some(Instant::now());
            g.saving = true;
        }
        let r = self.save_inner(app);
        let mut g = self.lock();
        g.saving = false;
        // Uzun süren birleştirmeden sonra gelen tekrar da sayılmasın.
        g.last_save = Some(Instant::now());
        drop(g);
        r
    }

    fn save_inner(&self, app: &AppHandle) -> Result<PathBuf, String> {
        let ff = ffmpeg(app).ok_or("ffmpeg bulunamadı")?;
        let s = settings(app);
        let dir = buffer_dir(app);
        let parts = pick(segments(&dir), s.seconds);
        if parts.is_empty() {
            return Err("Henüz kaydedilecek görüntü yok (birkaç saniye bekle).".into());
        }
        let list = dir.join("liste.txt");
        std::fs::write(&list, concat_list(&parts)).map_err(|e| e.to_string())?;
        let videos = app.path().video_dir().map_err(|e| e.to_string())?;
        let game = crate::screenshot::current_game(app);
        // MP4 (NVIDIA gibi). MOV'da Resolve yalnız ilk ses izini okudu.
        // NVIDIA gibi: `GMID\<oyun>\` klasörü, içinde her klip kendi klasöründe (video + ayrı sesler).
        let flat = crate::screenshot::target(&videos, game.as_deref(), "mp4")?;
        let stem = flat
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let folder = flat.with_file_name(&stem);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let out = folder.join(format!("{stem}.mp4"));
        let has_audio = self.lock().has_audio;
        let mut cmd = Command::new(&ff);
        cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"])
            .args(["-f", "concat", "-safe", "0", "-i"])
            .arg(&list)
            .args(["-map", "0", "-c", "copy"]);
        if has_audio {
            cmd.args(track_args());
        }
        // `+faststart` dosyayı baştan bir kez daha yazıyordu (büyük klipte saniyeler); gerek yok.
        cmd.arg(&out)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        crate::util::hide_console(&mut cmd);
        let o = cmd.output().map_err(|e| format!("ffmpeg açılamadı: {e}"))?;
        let _ = std::fs::remove_file(&list);
        let ok = out.metadata().map(|m| m.len() > 0).unwrap_or(false);
        if !ok {
            let _ = std::fs::remove_file(&out);
            return Err(format!(
                "Klip birleştirilemedi: {}",
                last_line(&String::from_utf8_lossy(&o.stderr))
            ));
        }
        crate::log!("Klip kaydedildi: {}", out.display());
        if has_audio {
            if let Err(e) = split_audio(&ff, &out) {
                crate::log!("Klip sesleri ayrı dosyaya çıkarılamadı: {e}");
            }
        }
        Ok(out)
    }

    /// Arka plan: ffmpeg beklenmedik kapanırsa bildirir; "oyun açılınca başlat" açıksa oyunu izler.
    fn tick(&self, app: &AppHandle) {
        // Beklenmedik kapanma.
        let died = {
            let mut g = self.lock();
            match g.child.as_mut().map(|c| c.try_wait()) {
                Some(Ok(Some(_))) | Some(Err(_)) => {
                    g.child = None;
                    g.since = None;
                    true
                }
                _ => false,
            }
        };
        if died {
            let err =
                std::fs::read_to_string(buffer_dir(app).join("ffmpeg.log")).unwrap_or_default();
            let line = last_line(&err);
            crate::log!("Klip kaydı beklenmedik durdu: {line}");
            self.lock().error = Some(if line.is_empty() {
                "Kayıt beklenmedik durdu.".into()
            } else {
                format!("Kayıt durdu: {line}")
            });
            self.changed(app);
        }
        let s = settings(app);
        let game = !app.state::<crate::games::Games>().running_ids().is_empty();
        let (running, manual, held, starting) = {
            let g = self.lock();
            (g.child.is_some(), g.manual, g.held, g.starting)
        };
        if !game {
            self.lock().held = false;
        }
        if !s.auto || starting {
            return;
        }
        if game && !running && !held && !died {
            let _ = self.start(app, false);
        } else if !game && running && !manual {
            self.stop(app, false);
        }
    }
}

/// Kısayol / sesli komut: klibi kaydeder, köşede bildirir.
pub fn save_clip(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let r = app.state::<Replay>().save(&app);
        match r {
            Ok(p) => {
                let secs = settings(&app).seconds;
                let len = if secs % 60 == 0 {
                    format!("son {} dk", secs / 60)
                } else {
                    format!("son {secs} sn")
                };
                crate::overlay::show_osd(&app, "clip", format!("Klip kaydedildi: {len}"));
                let _ = app.emit("replay-saved", p.to_string_lossy().to_string());
                let _ = app.state::<crate::clips::Clips>().scan(&app);
                let _ = app.emit("clips-changed", ());
            }
            // Boş hata: az önce kaydedildi (tuş tekrarı / çift tık), sessizce geçilir.
            Err(e) if e.is_empty() => {}
            Err(e) => crate::overlay::show_osd(&app, "clip", e),
        }
    });
}

pub fn set_settings(app: &AppHandle, s: Settings) -> Result<Status, String> {
    let s = s.clamped();
    let old = settings(app);
    let json = serde_json::to_string(&s).map_err(|e| e.to_string())?;
    app.state::<Db>()
        .set_setting(SETTINGS_KEY, &json)
        .map_err(|e| e.to_string())?;
    let r = app.state::<Replay>();
    // Ekran ya da kalite değişince sıkıştırıcı yeniden denensin; çalışıyorsa yeni ayarlarla yeniden başlar.
    if old.monitor != s.monitor || old.quality != s.quality {
        r.lock().enc = None;
    }
    let restart = r.lock().child.is_some()
        && (old.seconds != s.seconds
            || old.fps != s.fps
            || old.quality != s.quality
            || old.monitor != s.monitor
            || old.desktop != s.desktop
            || old.mic != s.mic);
    if restart {
        let manual = r.lock().manual;
        let _ = r.start(app, manual);
    }
    r.changed(app);
    Ok(r.status(app))
}

pub fn start_watch(app: &AppHandle) {
    let app = app.clone();
    std::thread::Builder::new()
        .name("klip-kaydi".into())
        .spawn(move || loop {
            std::thread::sleep(Duration::from_secs(4));
            app.state::<Replay>().tick(&app);
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_segments_by_time() {
        let t = |s: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(s);
        // Halka başa sarmış: parca001 en yenisi.
        let segs = vec![
            (PathBuf::from("parca000.ts"), t(100)),
            (PathBuf::from("parca001.ts"), t(110)),
            (PathBuf::from("parca002.ts"), t(80)),
            (PathBuf::from("parca003.ts"), t(90)),
        ];
        let p = pick(segs.clone(), 20);
        assert_eq!(
            p,
            vec![
                PathBuf::from("parca003.ts"),
                PathBuf::from("parca000.ts"),
                PathBuf::from("parca001.ts")
            ]
        );
        assert_eq!(pick(segs, 600).len(), 4);
    }

    #[test]
    fn concat_list_is_safe() {
        let l = concat_list(&[PathBuf::from(r"C:\Users\Ali'nin\Tekrar\parca000.ts")]);
        assert_eq!(l, "file 'C:/Users/Ali'\\''nin/Tekrar/parca000.ts'\n");
    }

    #[test]
    fn args_keep_frames_on_gpu() {
        let s = Settings {
            fps: 144,
            ..Settings::default()
        };
        let a = record_args(&s, &ENCODERS[0], Path::new("buf"), None).join(" ");
        assert!(a.contains("ddagrab=output_idx=0:framerate=144:draw_mouse=1 "));
        assert!(a.contains("-c:v h264_nvenc"));
        assert!(a.contains("-g 144"));
        assert!(a.contains(&format!("-segment_wrap {}", ring_size(300))));
        // İşlemciyle 60 FPS'i geçmez.
        let cpu = ENCODERS.iter().find(|e| e.codec == "libx264").unwrap();
        let a = record_args(&s, cpu, Path::new("buf"), None).join(" ");
        assert!(a.contains("framerate=60:draw_mouse=1,hwdownload,format=bgra"));
        assert_eq!(ring_size(300), 33);
    }

    #[test]
    fn audio_goes_to_separate_tracks() {
        let a = record_args(
            &Settings::default(),
            &ENCODERS[0],
            Path::new("buf"),
            Some(&["tcp://127.0.0.1:1".to_string(), "b".into(), "c".into()]),
        )
        .join(" ");
        // `-thread_queue_size` yeni ffmpeg'de girişte kabul edilmiyor ("Invalid argument").
        assert!(a.contains("-f s16le -ar 48000 -ac 2 -i tcp://"));
        assert!(!a.contains("thread_queue_size"));
        assert!(a.contains(
            "amix=inputs=3:normalize=0,alimiter=limit=0.95:level=0[hepsi] -map 0:v -map [hepsi] -map 1:a -map 2:a -map 3:a"
        ));
        // Ses girişleri görüntü sıkıştırıcısından önce, parça çıktısı en sonda.
        assert!(a.find("-map 3:a").unwrap() < a.find("-c:v").unwrap());
        assert!(a.ends_with("parca%03d.ts"));
        let t = track_args().join(" ");
        assert!(t.starts_with(
            "-metadata:s:a:0 handler_name=Hepsi -metadata:s:a:0 title=Hepsi -disposition:a:0 default"
        ));
        assert!(t.contains("title=Discord -disposition:a:3 default"));
    }

    #[test]
    fn settings_are_clamped() {
        let s = Settings {
            seconds: 5,
            fps: 999,
            quality: "x".into(),
            ..Settings::default()
        }
        .clamped();
        assert_eq!((s.seconds, s.fps, s.quality.as_str()), (15, 240, "normal"));
    }
}
