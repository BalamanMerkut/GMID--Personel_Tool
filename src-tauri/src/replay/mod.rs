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
    /// Tüm ekranlar kaydedilir; her ekran ayrı MP4 olarak kaydedilir.
    pub all_monitors: bool,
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
            all_monitors: false,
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
    /// Windows'un yakalaması (gfxcapture, OBS'nin de kullandığı): kareler oyun çizdikçe gelir, gerçek
    /// zaman damgalı. Yoksa ddagrab (zamanlayıcısı kaba: 144'te kareler takılıyordu).
    wgc: bool,
}

/// Sırayla denenir. Görüntü ekran kartından çıkmayanlar önce; dizüstülerde ekran başka karta bağlıysa
/// görüntü önce belleğe alınır (biraz daha pahalı ama yine ekran kartında sıkıştırılır). En son işlemci.
const ENCODERS: &[Enc] = &[
    Enc {
        label: "NVIDIA",
        codec: "h264_nvenc",
        filter: "",
        wgc: false,
    },
    Enc {
        label: "AMD",
        codec: "h264_amf",
        filter: "",
        wgc: false,
    },
    Enc {
        label: "Intel",
        codec: "h264_qsv",
        filter: ",hwmap=derive_device=qsv,format=qsv",
        wgc: false,
    },
    Enc {
        label: "NVIDIA",
        codec: "h264_nvenc",
        filter: ",hwdownload,format=bgra",
        wgc: false,
    },
    Enc {
        label: "AMD",
        codec: "h264_amf",
        filter: ",hwdownload,format=bgra",
        wgc: false,
    },
    Enc {
        label: "Intel",
        codec: "h264_qsv",
        filter: ",hwdownload,format=bgra",
        wgc: false,
    },
    Enc {
        label: "İşlemci",
        codec: "libx264",
        filter: ",hwdownload,format=bgra",
        wgc: false,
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
        // En hızlı ayar + düşük gecikme: oyun ekran kartını doldururken kare kaçmasın.
        "h264_nvenc" => vec![
            "-preset", "p1", "-tune", "ull", "-rc", "vbr", "-cq", &q, "-b:v", "0",
        ],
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

/// Denenecekler: önce Windows yakalamasıyla, sonra ddagrab ile her sıkıştırıcı.
fn candidates() -> Vec<Enc> {
    ENCODERS
        .iter()
        .map(|e| Enc { wgc: true, ..*e })
        .chain(ENCODERS.iter().copied())
        .collect()
}

fn grab(monitor: u32, fps: u32, enc: &Enc) -> String {
    if enc.wgc {
        return format!(
            "gfxcapture=monitor_idx={monitor}:max_framerate={fps}:capture_cursor=1{}",
            enc.filter
        );
    }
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

/// Ek ekranın halka klasörü (ana ekran doğrudan `dir` içinde).
fn screen_dir(dir: &Path, monitor: u32) -> PathBuf {
    dir.join(format!("ekran{}", monitor + 1))
}

fn segment_args(s: &Settings, dir: &Path) -> Vec<String> {
    let mut a: Vec<String> = [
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
    .map(String::from)
    .collect();
    a.push(dir.join("parca%03d.ts").to_string_lossy().into_owned());
    a
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

/// `audio`: ses girişlerinin adresleri (varsa üç ses girişi eklenir: masaüstü, mikrofon, Discord).
/// `extras`: ana ekrandan başka kaydedilecek ekranlar; aynı ffmpeg'de ayrı halkalara yazılır (parça
/// sınırları aynı olsun diye), her birinde hepsi bir arada ses izi de bulunur.
fn record_args(
    s: &Settings,
    enc: &Enc,
    dir: &Path,
    audio: Option<&[String]>,
    extras: &[u32],
) -> Vec<String> {
    let fps = effective_fps(s, enc);
    let mut a = strs(&["-hide_banner", "-loglevel", "error", "-nostdin"]);
    // Gerçek FPS ölçülsün diye ilerleme dosyası (2 sn'de bir).
    a.extend(strs(&["-stats_period", "2", "-progress"]));
    a.push(dir.join("ilerleme.txt").to_string_lossy().into_owned());
    for m in std::iter::once(s.monitor).chain(extras.iter().copied()) {
        a.extend(strs(&["-f", "lavfi", "-i"]));
        a.push(grab(m, fps, enc));
    }
    let first_audio = 1 + extras.len();
    let aac = strs(&["-c:a", "aac", "-b:a", "160k"]);
    if let Some(urls) = audio {
        for u in urls {
            a.extend(strs(&[
                "-itsoffset",
                AUDIO_LEAD,
                "-f",
                "s16le",
                "-ar",
                &audio::RATE.to_string(),
                "-ac",
                &audio::CHANNELS.to_string(),
                "-i",
                u,
            ]));
        }
        let ins: String = (0..3).map(|i| format!("[{}:a]", first_audio + i)).collect();
        let mut graph = format!("{ins}amix=inputs=3:normalize=0,alimiter=limit=0.95:level=0");
        if extras.is_empty() {
            graph.push_str("[hepsi]");
        } else {
            graph.push_str(&format!(",asplit={}[hepsi]", extras.len() + 1));
            for i in 1..=extras.len() {
                graph.push_str(&format!("[hepsi{i}]"));
            }
        }
        a.extend(strs(&[
            "-filter_complex",
            &graph,
            "-map",
            "0:v",
            "-map",
            "[hepsi]",
        ]));
        // 1. iz hepsi bir arada (oynatıcılar bunu çalar), sonra masaüstü / mikrofon / Discord ayrı ayrı.
        for i in 0..3 {
            a.extend(["-map".into(), format!("{}:a", first_audio + i)]);
        }
        a.extend(aac.clone());
    }
    a.extend(encoder_args(enc, fps, &s.quality));
    a.extend(segment_args(s, dir));
    for (i, m) in extras.iter().enumerate() {
        a.extend(["-map".into(), format!("{}:v", i + 1)]);
        if audio.is_some() {
            a.extend(["-map".into(), format!("[hepsi{}]", i + 1)]);
            a.extend(aac.clone());
        }
        a.extend(encoder_args(enc, fps, &s.quality));
        a.extend(segment_args(s, &screen_dir(dir, *m)));
    }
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

/// Ses kayıtta bu kadar (sn) ileri kaydırılır: ffmpeg, bir iz ötekinden 0,1 sn'den fazla geride kalınca
/// öndekinin kaynağını bekletir; ses (işlenmesi gecikmeli) geride kalınca görüntü bekliyor ve kare
/// kaçıyordu. Kaydederken geri alınır (klipte ses görüntüyle aynı yerde).
const AUDIO_LEAD: &str = "0.15";

/// Kaydetme komutu (girişler dahil), tek geçişte, yeniden sıkıştırmadan: video + tek ses izi (hepsi bir
/// arada; oynatıcılarda / Discord'da her şey duyulsun). `side_files`: yanında ayrı ses dosyaları
/// (`Masaüstü.m4a`, `Mikrofon.m4a`, `Discord.m4a`; düzenlerken izi kapatıp bunları eklemek için).
/// Ses ikinci kez açılan listeden, kayıttaki öne alma geri alınarak gelir.
fn save_args(list: &Path, out: &Path, has_audio: bool, side_files: bool) -> Vec<String> {
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let mut a = strs(&["-hide_banner", "-loglevel", "error", "-nostdin", "-y"]);
    a.extend(strs(&["-f", "concat", "-safe", "0", "-i"]));
    a.push(path(list));
    if !has_audio {
        a.extend(strs(&["-map", "0", "-c", "copy"]));
        a.push(path(out));
        return a;
    }
    a.extend(strs(&["-itsoffset", &format!("-{AUDIO_LEAD}")]));
    a.extend(strs(&["-f", "concat", "-safe", "0", "-i"]));
    a.push(path(list));
    // `-ss 0`: öne alınan sesin başı (eksi zamanlı kısım) atılır. `+faststart` yok: dosyayı baştan bir kez
    // daha yazıyordu (büyük klipte saniyeler).
    a.extend(strs(&[
        "-map", "0:v", "-map", "1:a:0", "-c", "copy", "-ss", "0",
    ]));
    a.push(path(out));
    if side_files {
        let dir = out.parent().unwrap_or(Path::new("."));
        for (i, s) in audio::SOURCES.iter().enumerate() {
            a.extend(["-map".into(), format!("1:a:{}", i + 1)]);
            a.extend(strs(&["-c", "copy", "-ss", "0"]));
            a.push(path(&dir.join(format!("{}.m4a", s.title()))));
        }
    }
    a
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
    /// Ölçülen kare hızı (kayıt istenen FPS'e yetişemiyorsa düşük çıkar).
    pub real_fps: Option<u32>,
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
    /// Son ölçüm (kare sayısı, an) ve ondan çıkan gerçek FPS.
    fps_sample: Option<(u64, Instant)>,
    real_fps: Option<u32>,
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

/// ffmpeg ilerleme dosyasındaki son kare sayısı (dosyanın yalnız sonu okunur).
fn last_frame(path: &Path) -> Option<u64> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(1024))).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    s.lines()
        .rev()
        .find_map(|l| l.strip_prefix("frame=")?.trim().parse().ok())
}

/// Bağlı ekran sayısı.
#[cfg(windows)]
fn monitor_count() -> u32 {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS};
    unsafe { GetSystemMetrics(SM_CMONITORS) }.clamp(1, 8) as u32
}

#[cfg(not(windows))]
fn monitor_count() -> u32 {
    1
}

/// "Tüm ekranlar" açıksa ana ekrandan başka kaydedilecek ekranlar.
fn extra_monitors(s: &Settings, count: u32) -> Vec<u32> {
    if !s.all_monitors {
        return Vec::new();
    }
    (0..count).filter(|&m| m != s.monitor).collect()
}

impl Replay {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self, app: &AppHandle) -> Status {
        let s = settings(app);
        let mut g = self.lock();
        let running = g.child.is_some();
        if running {
            if let Some(f) = last_frame(&buffer_dir(app).join("ilerleme.txt")) {
                let now = Instant::now();
                match g.fps_sample {
                    Some((f0, t0)) if now.duration_since(t0) >= Duration::from_secs(3) => {
                        let dt = now.duration_since(t0).as_secs_f64();
                        g.real_fps = Some((f.saturating_sub(f0) as f64 / dt).round() as u32);
                        g.fps_sample = Some((f, now));
                    }
                    None => g.fps_sample = Some((f, now)),
                    _ => {}
                }
            }
        } else {
            g.fps_sample = None;
            g.real_fps = None;
        }
        Status {
            supported: cfg!(windows),
            running,
            starting: g.starting,
            encoder: g.enc.map(|e| {
                if e.wgc {
                    e.label.to_string()
                } else {
                    format!("{} (eski yakalama)", e.label)
                }
            }),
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
            real_fps: g.real_fps,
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
                let found = candidates().into_iter().find(|e| match probe(&ff, &s, e) {
                    Ok(()) => true,
                    Err(err) => {
                        crate::log!(
                            "Klip kaydı: {} ({}, wgc: {}) olmadı: {err}",
                            e.label,
                            e.codec,
                            e.wgc
                        );
                        last = err;
                        false
                    }
                });
                let e = found.ok_or_else(|| {
                    format!("Ekran kaydı başlatılamadı ({last}). Ekran sırasını değiştirmeyi dene.")
                })?;
                crate::log!(
                    "Klip kaydı: {} ({}{}, {}) kullanılıyor",
                    e.label,
                    e.codec,
                    e.filter,
                    if e.wgc { "gfxcapture" } else { "ddagrab" }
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
        let mut extras = extra_monitors(&s, monitor_count());
        let mut screens_err = false;
        for m in &extras {
            std::fs::create_dir_all(screen_dir(&dir, *m)).map_err(|e| e.to_string())?;
        }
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
            cmd.args(record_args(&s, &enc, &dir, urls.as_deref(), &extras))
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
                if !extras.is_empty() {
                    crate::log!("Klip kaydı tüm ekranlarla açılamadı ({err}); yalnız ana ekran");
                    let _ = std::fs::copy(dir.join("ffmpeg.log"), dir.join("ffmpeg-ekran.log"));
                    for m in extras.drain(..) {
                        let _ = std::fs::remove_dir_all(screen_dir(&dir, m));
                    }
                    screens_err = true;
                    continue;
                }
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
                "Klip kaydı başladı ({} sn, {} FPS, {}, ses: {}, ek ekran: {})",
                s.seconds,
                effective_fps(&s, &enc),
                enc.label,
                urls.is_some(),
                extras.len()
            );
            let mut g = self.lock();
            g.has_audio = urls.is_some();
            if screens_err {
                g.error =
                    Some("Diğer ekranlar kaydedilemedi; yalnız seçili ekran kaydediliyor.".into());
            }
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
        let started = Instant::now();
        // Diğer ekranlar: aynı anda, her biri ayrı MP4 (`<klip> - Ekran N.mp4`; hepsi bir arada sesle).
        let mut others = Vec::new();
        for m in 0..8u32 {
            let sd = screen_dir(&dir, m);
            let p = pick(segments(&sd), s.seconds);
            if p.is_empty() || std::fs::write(sd.join("liste.txt"), concat_list(&p)).is_err() {
                continue;
            }
            let mut c = Command::new(&ff);
            c.args(save_args(
                &sd.join("liste.txt"),
                &folder.join(format!("{stem} - Ekran {}.mp4", m + 1)),
                has_audio,
                false,
            ))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
            crate::util::hide_console(&mut c);
            match c.spawn() {
                Ok(ch) => others.push(ch),
                Err(e) => crate::log!("Klip kaydı: ekran {} kaydedilemedi: {e}", m + 1),
            }
        }
        let mut cmd = Command::new(&ff);
        cmd.args(save_args(&list, &out, has_audio, true))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        crate::util::hide_console(&mut cmd);
        let o = cmd.output().map_err(|e| format!("ffmpeg açılamadı: {e}"));
        for mut c in others {
            let _ = c.wait();
        }
        let o = o?;
        let _ = std::fs::remove_file(&list);
        let ok = out.metadata().map(|m| m.len() > 0).unwrap_or(false);
        if !ok {
            let _ = std::fs::remove_file(&out);
            return Err(format!(
                "Klip birleştirilemedi: {}",
                last_line(&String::from_utf8_lossy(&o.stderr))
            ));
        }
        crate::log!(
            "Klip kaydedildi ({} ms): {}",
            started.elapsed().as_millis(),
            out.display()
        );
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
        // Basınca hemen haber ver (uzun klipte birleştirme birkaç saniye sürebilir).
        if app.state::<Replay>().lock().child.is_some() {
            crate::overlay::show_osd(&app, "clip", "Klip kaydediliyor…");
        }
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
            || old.mic != s.mic
            || old.all_monitors != s.all_monitors);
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
        let a = record_args(&s, &ENCODERS[0], Path::new("buf"), None, &[]).join(" ");
        assert!(a.contains("ddagrab=output_idx=0:framerate=144:draw_mouse=1 "));
        assert!(a.contains("-c:v h264_nvenc"));
        assert!(a.contains("-g 144"));
        assert!(a.contains(&format!("-segment_wrap {}", ring_size(300))));
        // İşlemciyle 60 FPS'i geçmez.
        let cpu = ENCODERS.iter().find(|e| e.codec == "libx264").unwrap();
        let a = record_args(&s, cpu, Path::new("buf"), None, &[]).join(" ");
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
            &[],
        )
        .join(" ");
        // `-thread_queue_size` yeni ffmpeg'de girişte kabul edilmiyor ("Invalid argument").
        assert!(a.contains("-itsoffset 0.15 -f s16le -ar 48000 -ac 2 -i tcp://"));
        assert!(!a.contains("thread_queue_size"));
        assert!(a.contains(
            "amix=inputs=3:normalize=0,alimiter=limit=0.95:level=0[hepsi] -map 0:v -map [hepsi] -map 1:a -map 2:a -map 3:a"
        ));
        // Ses girişleri görüntü sıkıştırıcısından önce, parça çıktısı en sonda.
        assert!(a.find("-map 3:a").unwrap() < a.find("-c:v").unwrap());
        assert!(a.ends_with("parca%03d.ts"));
        let o = save_args(Path::new("l.txt"), Path::new("k/klip.mp4"), true, true).join(" ");
        assert!(o.contains(
            "-i l.txt -itsoffset -0.15 -f concat -safe 0 -i l.txt -map 0:v -map 1:a:0 -c copy -ss 0 k/klip.mp4"
        ));
        assert!(o.ends_with("-map 1:a:3 -c copy -ss 0 k/Discord.m4a"));
        assert!(
            save_args(Path::new("l.txt"), Path::new("k/e.mp4"), true, false)
                .join(" ")
                .ends_with("-ss 0 k/e.mp4")
        );
        assert!(
            save_args(Path::new("l.txt"), Path::new("k/klip.mp4"), false, true)
                .join(" ")
                .ends_with("-i l.txt -map 0 -c copy k/klip.mp4")
        );
    }

    #[test]
    fn windows_capture_is_tried_first() {
        let c = candidates();
        assert_eq!(c.len(), ENCODERS.len() * 2);
        assert!(c[0].wgc && !c[ENCODERS.len()].wgc);
        let s = Settings {
            fps: 144,
            monitor: 1,
            ..Settings::default()
        };
        let a = record_args(&s, &c[0], Path::new("buf"), None, &[]).join(" ");
        assert!(a.contains("gfxcapture=monitor_idx=1:max_framerate=144:capture_cursor=1 "));
    }

    #[test]
    fn every_screen_gets_its_own_ring() {
        let s = Settings {
            all_monitors: true,
            monitor: 1,
            ..Settings::default()
        };
        let extras = extra_monitors(&s, 3);
        assert_eq!(extras, vec![0, 2]);
        assert!(extra_monitors(&Settings::default(), 3).is_empty());
        let a = record_args(
            &s,
            &ENCODERS[0],
            Path::new("buf"),
            Some(&["a".to_string(), "b".into(), "c".into()]),
            &extras,
        )
        .join(" ");
        assert!(a.contains("output_idx=1:"));
        assert!(a.contains("output_idx=0:"));
        assert!(a.contains("output_idx=2:"));
        assert!(a.contains("[3:a][4:a][5:a]amix"));
        assert!(a.contains(",asplit=3[hepsi][hepsi1][hepsi2]"));
        assert!(a.contains("-map 3:a -map 4:a -map 5:a"));
        assert!(a.contains("-map 2:v -map [hepsi2] -c:a aac"));
        assert!(a.ends_with(&format!(
            "{}",
            Path::new("buf")
                .join("ekran3")
                .join("parca%03d.ts")
                .display()
        )));
        assert_eq!(a.matches("-c:v h264_nvenc").count(), 3);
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
