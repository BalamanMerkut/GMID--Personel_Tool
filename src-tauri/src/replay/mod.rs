// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Anlık tekrar (Medal / ShadowPlay gibi "son X dakikayı kaydet").
//!
//! Ekran Windows'un masaüstü kopyalamasıyla (ffmpeg `ddagrab`, oyuna hiçbir şey sokulmaz) alınır, ekran
//! kartının video çipinde (NVENC / AMF / Quick Sync) sıkıştırılır; görüntü ekran kartından hiç çıkmaz,
//! işlemciye yük binmez. Kayıt diskte 10 sn'lik parçalardan bir halkada tutulur (en eskisinin üzerine
//! yazılır). "Kaydet" son N dakikanın parçalarını yeniden sıkıştırmadan klibin kendi klasöründe tek MP4'te birleştirir (sesler yanında ayrı dosya) (~1 sn).
//! Klip `Videolar\GMID\<oyun>` klasörüne gider, Klipler'de görünür.

pub mod audio;
mod sync;
pub mod tani;
pub mod usak;
pub mod usak_ses;
pub mod voice;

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
/// Parçaların başlangıç zamanları (`-segment_list` csv).
const LIST: &str = "liste.csv";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Kaydedilecek süre (sn).
    pub seconds: u32,
    pub fps: u32,
    /// "low" | "normal" | "high"
    pub quality: String,
    /// Klip kaydı açık (uygulama açılınca kendiliğinden başlar).
    pub enabled: bool,
    /// Yalnız oyun açıkken kaydeder (kapalıysa her zaman).
    pub auto: bool,
    /// Ekran sırası (0: ilk ekran).
    pub monitor: u32,
    /// Masaüstü sesi (oyun, müzik…; Discord ayrı iz).
    pub desktop: bool,
    pub mic: bool,
    /// Tüm ekranlar kaydedilir; her ekran ayrı MP4 olarak kaydedilir.
    pub all_monitors: bool,
    /// "Bana haset getir, sana kaset getirdim" deyince klip kaydedilir.
    pub voice: bool,
    /// Oyun açıkken kayıt: "light" (hafif) | "full" (yukarıdaki ayarlarla) | "off" (kaydetmez).
    pub game: String,
    /// Şu an hafif kipte mi (kaydedilmez; bkz. `oyuna_gore`).
    #[serde(skip)]
    pub hafif: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            seconds: 300,
            fps: 0,
            quality: "normal".into(),
            enabled: true,
            auto: false,
            monitor: 0,
            desktop: true,
            mic: true,
            all_monitors: false,
            voice: true,
            game: "light".into(),
            hafif: false,
        }
    }
}

impl Settings {
    fn clamped(mut self) -> Self {
        self.seconds = self.seconds.clamp(15, 1200);
        if self.fps != 0 {
            self.fps = self.fps.clamp(24, 240);
        }
        if !["low", "normal", "high"].contains(&self.quality.as_str()) {
            self.quality = "normal".into();
        }
        if !["light", "full", "off"].contains(&self.game.as_str()) {
            self.game = "light".into();
        }
        self.monitor = self.monitor.min(7);
        self
    }

    /// Oyun açıkken geçerli ayarlar. Hafif kipte tek ekran (`ekran`: oyunun ekranı, biliniyorsa), en çok
    /// `HAFIF_FPS` kare ve 1080p; elle seçilmiş 144/240 kare ya da "tüm ekranlar" da oyunda bunlara iner.
    fn oyuna_gore(mut self, ekran: Option<u32>) -> Self {
        if self.game == "light" {
            self.hafif = true;
            if self.all_monitors {
                self.all_monitors = false;
                self.monitor = ekran.unwrap_or(self.monitor);
            }
        }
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

/// Kare hızı üst sınırı: "Otomatik"te ve oyunda (hafif kip).
const AUTO_FPS: u32 = 90;
const HAFIF_FPS: u32 = 75;
/// Hafif kipte görüntü en çok bu yükseklikte (daha büyük ekran, ekran kartında küçültülür).
const HAFIF_YUKSEKLIK: u32 = 1080;
/// Oyun kapandıktan sonra kayıt bu kadar daha hafif kipte kalır: yeniden başlamak halkayı siler, son anlar
/// kapanıştan sonra da kaydedilebilsin.
const HAFIF_KUYRUK: Duration = Duration::from_secs(5 * 60);

/// İşlemciyle sıkıştırırken en çok bu kadar kare (yüksek FPS oyunu kastırır); "Otomatik"te daha da az.
const CPU_MAX_FPS: u32 = 60;
const CPU_AUTO_FPS: u32 = 30;
/// İşlemciye düşüldüyse ekran kartı en erken bu kadar sonra yeniden denenir.
const CPU_RETRY: Duration = Duration::from_secs(5 * 60);
/// Deneme kaydı bu sürede bitmezse yanıt vermedi sayılır.
const DENEME_SURE: Duration = Duration::from_secs(8);
const YANIT_YOK: &str = "deneme kaydı yanıt vermedi";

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

/// Çalışan ilk sıkıştırıcı ve Windows yakalaması takıldığı için mi eski yakalamaya düşüldüğü. Yakalama hiç kare
/// vermiyorsa sorun sıkıştırıcıda değildir: kalan yakalama denemeleri (her biri `DENEME_SURE` bekletirdi) en sona
/// kalır, hemen ddagrab denenir. Ekran hiç açılamıyorsa (kilitli ekran) aynı yakalamayla başka sıkıştırıcı denenmez:
/// gece boyunca iki dakikada bir 14 ffmpeg açılıyordu.
fn kodlayici_sec(mut dene: impl FnMut(&Enc) -> Result<(), String>) -> Result<(Enc, bool), String> {
    let mut sira = std::collections::VecDeque::from(candidates());
    let mut takildi = false;
    let mut last = String::new();
    while let Some(e) = sira.pop_front() {
        match dene(&e) {
            Ok(()) => return Ok((e, takildi && !e.wgc)),
            Err(err) => {
                if e.wgc && !takildi && err == YANIT_YOK {
                    takildi = true;
                    sira.make_contiguous().sort_by_key(|e| e.wgc);
                }
                // Süzgeçsiz denemenin girdisi yalnız yakalamadır.
                if e.filter.is_empty() && err.starts_with("Error opening input") {
                    sira.retain(|d| d.wgc != e.wgc);
                }
                last = err;
            }
        }
    }
    Err(last)
}

/// Önceki seçim yine kullanılsın mı? İşlemciye düşmüş seçim kalıcı olmaz: kart o an başka bir kayıtla meşgul
/// olabilir. Takılan Windows yakalaması da yeniden denenir, ama oyunda değil: deneme kaydı saniyelerce geciktirir.
fn secim_gecerli(e: &Enc, wgc_takildi: bool, taze: bool, oyun: bool) -> bool {
    taze || (e.codec != "libx264" && (!wgc_takildi || oyun))
}

/// Ekranın 1080p'ye sığan boyu (oran korunur, çift sayı); zaten sığıyorsa `None`.
fn kucult((w, h): (u32, u32)) -> Option<(u32, u32)> {
    (h > HAFIF_YUKSEKLIK && w > 0).then(|| {
        let en = (w as f64 * HAFIF_YUKSEKLIK as f64 / h as f64 / 2.0).round() as u32 * 2;
        (en, HAFIF_YUKSEKLIK)
    })
}

fn grab(monitor: u32, fps: u32, enc: &Enc, boy: Option<(u32, u32)>) -> String {
    if enc.wgc {
        let boy = boy.map_or(String::new(), |(w, h)| {
            format!(":width={w}:height={h}:resize_mode=scale")
        });
        return format!(
            "gfxcapture=monitor_idx={monitor}:max_framerate={fps}:capture_cursor=1{boy}{}",
            enc.filter
        );
    }
    format!(
        "ddagrab=output_idx={}:framerate={fps}:draw_mouse=1{}",
        dxgi_sirasi(monitor),
        enc.filter
    )
}

/// ddagrab ekranları ekran kartının sırasıyla, gfxcapture ise Windows'un sırasıyla sayar; ikisi farklı olunca
/// eski yakalama başka ekranı kaydediyordu. Aynı ekranın karttaki sırası (bulunamazsa verilen sıra).
#[cfg(windows)]
fn dxgi_sirasi(monitor: u32) -> u32 {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    let Some(kol) = ekranlar().get(monitor as usize).map(|e| e.kol) else {
        return monitor;
    };
    let bul = || -> windows::core::Result<Option<u32>> {
        unsafe {
            let fabrika: IDXGIFactory1 = CreateDXGIFactory1()?;
            let kart = fabrika.EnumAdapters1(0)?;
            for i in 0..16 {
                let Ok(cikis) = kart.EnumOutputs(i) else {
                    break;
                };
                if cikis.GetDesc()?.Monitor.0 as isize == kol {
                    return Ok(Some(i));
                }
            }
            Ok(None)
        }
    };
    bul().ok().flatten().unwrap_or(monitor)
}

#[cfg(not(windows))]
fn dxgi_sirasi(monitor: u32) -> u32 {
    monitor
}

/// "Otomatik" kare hızı: ekranın Hz'inin `tavan`ı geçmeyen tam böleni (90'da 144 → 72, 240 → 80, 120 → 60). Kaydın
/// ekran kartına yükü kare sayısıyla doğru orantılı; tam bölen olunca kareler eşit aralıklı, görüntü akıcı kalır.
fn auto_fps(hz: u32, tavan: u32) -> u32 {
    hz.div_ceil(hz.div_ceil(tavan).max(1))
}

/// Bir ekranın kayıt FPS'i: "Otomatik"te (0) `auto_fps`; seçiliyse o, ama ekranın Hz'ini geçmez (60 Hz ekranı
/// 144'te kaydetmek araya tekrar kareler sokup takılır gibi gösteriyordu).
fn screen_fps(s: &Settings, enc: &Enc, hz: Option<u32>) -> u32 {
    let hz = hz.filter(|h| (20..=500).contains(h));
    let hafif = hz.map_or(60, |h| auto_fps(h, HAFIF_FPS));
    let want = match (s.fps, hz) {
        (0, _) if s.hafif => hafif,
        (f, _) if s.hafif => f.min(hafif),
        (0, h) => h.map_or(60, |h| auto_fps(h, AUTO_FPS)),
        (f, Some(h)) => f.min(h),
        (f, None) => f,
    }
    .clamp(24, 240);
    if enc.codec == "libx264" {
        want.min(if s.fps == 0 {
            CPU_AUTO_FPS
        } else {
            CPU_MAX_FPS
        })
    } else {
        want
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

/// Parça halkası; `liste.csv` her parçanın kendi zamanındaki başlangıcını tutar (ses ile hizalamak için).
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
        "-segment_list_type",
        "csv",
        "-segment_list_size",
        &(ring_size(s.seconds) - 1).to_string(),
        "-segment_list",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    a.push(dir.join(LIST).to_string_lossy().into_owned());
    a.push(dir.join("parca%03d.ts").to_string_lossy().into_owned());
    a
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

/// Görüntü kaydı (yalnız görüntü; ses ayrı ffmpeg'de, bkz. `sync`). `extras`: ana ekrandan başka
/// kaydedilecek ekranlar; aynı ffmpeg'de ayrı halkalara yazılır (parça sınırları aynı olsun diye).
/// `progress`: ilerleme akışının adresi (gerçek FPS ve sesle hizalama).
/// `hz`: ekranların yenileme hızları (sırayla; her ekran kendi hızında kaydedilir). `boy`: ana ekranın
/// küçültüleceği boy (hafif kip).
fn record_args(
    s: &Settings,
    enc: &Enc,
    dir: &Path,
    extras: &[u32],
    hz: &[u32],
    boy: Option<(u32, u32)>,
    progress: &str,
) -> Vec<String> {
    let fps = |m: u32| screen_fps(s, enc, hz.get(m as usize).copied());
    let mut a = strs(&["-hide_banner", "-loglevel", "error", "-nostdin"]);
    a.extend(strs(&["-stats_period", "0.5", "-progress", progress]));
    for m in std::iter::once(s.monitor).chain(extras.iter().copied()) {
        a.extend(strs(&["-f", "lavfi", "-i"]));
        a.push(grab(m, fps(m), enc, boy.filter(|_| m == s.monitor)));
    }
    a.extend(strs(&["-map", "0:v"]));
    a.extend(encoder_args(enc, fps(s.monitor), &s.quality));
    if s.hafif && enc.codec == "h264_nvenc" {
        // Çok hareketli sahnede dosya şişip diski meşgul etmesin.
        a.extend(strs(&["-maxrate", "30M", "-bufsize", "60M"]));
    }
    a.extend(segment_args(s, dir));
    for (i, m) in extras.iter().enumerate() {
        a.extend(["-map".into(), format!("{}:v", i + 1)]);
        a.extend(encoder_args(enc, fps(*m), &s.quality));
        a.extend(segment_args(s, &screen_dir(dir, *m)));
    }
    a
}

/// Ses kaydı (ayrı ffmpeg): üç giriş (masaüstü, mikrofon, Discord). 1. iz hepsi bir arada (klipte bu
/// çalar), sonra üçü ayrı ayrı (yanındaki ses dosyaları için).
#[cfg_attr(not(windows), allow(dead_code))]
fn audio_args(s: &Settings, dir: &Path, urls: &[String]) -> Vec<String> {
    let mut a = strs(&["-hide_banner", "-loglevel", "error", "-nostdin"]);
    for u in urls {
        a.extend(strs(&[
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
    a.extend(strs(&[
        "-filter_complex",
        "[0:a][1:a][2:a]amix=inputs=3:normalize=0,alimiter=limit=0.95:level=0[hepsi]",
        "-map",
        "[hepsi]",
        "-map",
        "0:a",
        "-map",
        "1:a",
        "-map",
        "2:a",
        "-c:a",
        "aac",
        "-b:a",
        "160k",
    ]));
    a.extend(segment_args(s, dir));
    a
}

/// Bir halkanın son `seconds` saniyesini kapsayan parçalar (eskiden yeniye; şu an yazılan da) ve ilk
/// parçanın kendi zamanındaki başlangıcı. Halkada sıra dosya adından değil listeden çıkar (adlar başa sarar).
fn last_parts(dir: &Path, seconds: u32) -> (Vec<PathBuf>, f64) {
    let list = sync::parse_list(&std::fs::read_to_string(dir.join(LIST)).unwrap_or_default());
    let ring = sync::ring(&segments(dir), &list);
    let skip = ring.len().saturating_sub((seconds / SEG + 1) as usize);
    let start = ring.get(skip).map_or(0.0, |(_, s)| *s);
    (ring.into_iter().skip(skip).map(|(p, _)| p).collect(), start)
}

/// Görüntü kendi zamanında `v_start`'tan başlıyorsa ona denk gelen ses parçalarını `out`'a yazar; dönüş:
/// görüntünün başının ses listesinin başından uzaklığı (sn). `zeros`: (görüntünün, sesin 0. saniyesinin
/// anı); bilinmiyorsa son `n` parça kaydırmasız alınır.
fn audio_list(
    adir: &Path,
    v_start: f64,
    zeros: Option<(Instant, Instant)>,
    out: &Path,
    n: usize,
) -> Option<f64> {
    let list = sync::parse_list(&std::fs::read_to_string(adir.join(LIST)).unwrap_or_default());
    let ring = sync::ring(&segments(adir), &list);
    if ring.is_empty() {
        return None;
    }
    let (i, off) = match zeros {
        Some((v0, a0)) => sync::align(v_start + sync::secs_between(v0, a0), &ring),
        None => (ring.len().saturating_sub(n), 0.0),
    };
    let parts: Vec<PathBuf> = ring[i..].iter().map(|(p, _)| p.clone()).collect();
    std::fs::write(out, concat_list(&parts)).ok()?;
    Some(off)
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

/// Kaydetme komutu (girişler dahil), tek geçişte, yeniden sıkıştırmadan: video + tek ses izi (hepsi bir
/// arada; oynatıcılarda / Discord'da her şey duyulsun). `audio`: ses parçalarının listesi ve görüntünün
/// başlangıcının ses listesinin başından uzaklığı (sn; görüntüyle hizalamak için kaydırılır, `-ss 0`
/// öncesini atar). `side_files`: yanında ayrı ses dosyaları (`Masaüstü.m4a`, `Mikrofon.m4a`,
/// `Discord.m4a`; düzenlerken izi kapatıp bunları eklemek için). `+faststart` yok: dosyayı baştan bir
/// kez daha yazıyordu (büyük klipte saniyeler).
fn save_args(
    list: &Path,
    audio: Option<(&Path, f64)>,
    out: &Path,
    side_files: bool,
) -> Vec<String> {
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let mut a = strs(&["-hide_banner", "-loglevel", "error", "-nostdin", "-y"]);
    a.extend(strs(&["-f", "concat", "-safe", "0", "-i"]));
    a.push(path(list));
    let Some((alist, offset)) = audio else {
        a.extend(strs(&["-map", "0", "-c", "copy"]));
        a.push(path(out));
        return a;
    };
    a.extend(strs(&["-itsoffset", &format!("{:.6}", -offset)]));
    a.extend(strs(&["-f", "concat", "-safe", "0", "-i"]));
    a.push(path(alist));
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
    /// Sesli komutun durumu ("Dinliyor…", indirme, hata).
    pub voice: Option<String>,
    /// Oyun için hafif kipte kaydediyor.
    pub light: bool,
    /// "Oyunda en hafif" kip yüzünden bekliyor.
    pub hafif_bekliyor: bool,
    pub settings: Settings,
}

#[derive(Default)]
struct Inner {
    child: Option<Child>,
    /// Bu bilgisayarda çalışan sıkıştırıcı (bir kez denenip bulunur).
    enc: Option<Enc>,
    /// Sıkıştırıcının seçildiği an.
    enc_at: Option<Instant>,
    /// Windows yakalaması takıldığı için ddagrab seçildi.
    wgc_takildi: bool,
    since: Option<i64>,
    starting: bool,
    error: Option<String>,
    /// Başlatılamadıysa bu ana kadar yeniden denenmez.
    retry_at: Option<Instant>,
    saving: bool,
    /// Görüntü ffmpeg'inin ilerlemesi (gerçek FPS, sesle hizalama).
    progress: Option<sync::SharedProgress>,
    /// Ses kaydı (ayrı ffmpeg).
    audio: Option<AudioRec>,
    /// Son kaydetme isteği: tuş basılı kalınca Windows tekrar gönderiyor, ikinci klip çıkmasın.
    last_save: Option<Instant>,
    /// Kayıt sesli başladı.
    has_audio: bool,
    /// Süren kaydın geçerli ayarları (oyunda hafifletilmiş olabilir).
    etkin: Option<Settings>,
    /// Hafif kipte oyunun ekranı kesin bulundu ("tüm ekranlar" seçiliyken gerekir).
    ekran_kesin: bool,
    /// Bir oyunun açık görüldüğü son an.
    oyun_son: Option<Instant>,
    /// FPS testi kaydı kısa süre durdurdu: bekçi yeniden başlatmasın.
    askida: bool,
    /// GMID kapanıyor: bekçi, durdurulan kaydı yeniden başlatmasın (sahipsiz kalırdı).
    kapaniyor: bool,
    /// Süren kaydın parça halkası; her kayıt kendi klasöründe (iki kayıt asla aynı dosyalara yazmasın).
    halka: Option<PathBuf>,
}

/// Ses kaydı: ffmpeg ve ona ses yazan izler.
struct AudioRec {
    child: Child,
    /// Sesin 0. saniyesinin anı.
    zero: Instant,
    #[cfg(windows)]
    tracks: audio::Tracks,
}

impl Inner {
    fn split(&self) -> bool {
        #[cfg(windows)]
        return self.audio.as_ref().is_some_and(|a| a.tracks.split());
        #[cfg(not(windows))]
        false
    }
}

/// Ses ffmpeg'ini başlatır (ses bağlantıları ondan önce açılır; ffmpeg başlarken bağlanır).
fn spawn_audio(ff: &Path, s: &Settings, dir: &Path) -> Result<AudioRec, String> {
    #[cfg(windows)]
    {
        let adir = dir.join("ses");
        std::fs::create_dir_all(&adir).map_err(|e| e.to_string())?;
        let (tracks, urls) = audio::Tracks::start(s.desktop, s.mic)?;
        let log = std::fs::File::create(adir.join("ffmpeg.log")).map_err(|e| e.to_string())?;
        let mut cmd = Command::new(ff);
        cmd.args(audio_args(s, &adir, &urls))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log);
        above_normal(&mut cmd);
        let mut child = cmd.spawn().map_err(|e| format!("ffmpeg açılamadı: {e}"))?;
        crate::util::bizimle_kapansin(&child);
        std::thread::sleep(Duration::from_millis(2000));
        if let Ok(Some(_)) = child.try_wait() {
            return Err(last_line(
                &std::fs::read_to_string(adir.join("ffmpeg.log")).unwrap_or_default(),
            ));
        }
        let zero = tracks.zero().ok_or("ses bağlantısı kurulamadı")?;
        Ok(AudioRec {
            child,
            zero,
            tracks,
        })
    }
    #[cfg(not(windows))]
    {
        let _ = (ff, s, dir);
        Err("yalnız Windows".into())
    }
}

#[derive(Default)]
pub struct Replay {
    inner: Mutex<Inner>,
}

/// Parça halkalarının kökü; her kayıt içinde kendi klasörünü açar (`Inner::halka`).
fn halka_koku(app: &AppHandle) -> PathBuf {
    app.state::<DataDir>().root().join("Tekrar")
}

/// Yeni kaydın klasör adı: başka bir GMID'in ya da önceki kaydın klasörüyle aynı olamaz.
fn halka_adi() -> String {
    static SIRA: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    format!(
        "{}-{}-{}",
        crate::util::now_ms(),
        std::process::id(),
        SIRA.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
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

/// Kaydedilemeyen klibin yarım dosyaları (video, diğer ekranlar, ayrı sesler) ve boş kalan klasörü.
fn yarim_sil(klasor: &Path, ad: &str) {
    for e in std::fs::read_dir(klasor).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        let ses = audio::SOURCES
            .iter()
            .any(|s| n == format!("{}.m4a", s.title()));
        let video = n == format!("{ad}.mp4")
            || (n.starts_with(&format!("{ad} - Ekran ")) && n.ends_with(".mp4"));
        if ses || video {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let _ = std::fs::remove_dir(klasor);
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

/// Kısa bir deneme kaydı: kodlayıcı bu bilgisayarda çalışıyor mu? Tek kare yeter: Windows yakalaması yalnız ekran
/// değişince kare verir, duran ekranda 10 kare beklemek sağlam kodlayıcıyı "yanıt vermedi" sayıyordu.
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
    .arg(grab(s.monitor, 30, enc, None))
    .args(["-frames:v", "1"])
    .args(encoder_args(enc, 30, &s.quality))
    .args(["-f", "null", "-"])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::piped());
    crate::util::hide_console(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("ffmpeg açılamadı: {e}"))?;
    crate::util::bizimle_kapansin(&child);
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
            Ok(None) if started.elapsed() > DENEME_SURE => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(YANIT_YOK.into());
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

/// Ekranların yenileme hızları (Hz; bilinmiyorsa 0).
pub fn monitor_hz() -> Vec<u32> {
    ekranlar().iter().map(|e| e.hz).collect()
}

#[derive(Clone, Copy, Debug, Default)]
struct Ekran {
    /// Yenileme hızı (bilinmiyorsa 0).
    hz: u32,
    boy: (u32, u32),
    /// Windows'un ekran kimliği (HMONITOR).
    #[cfg_attr(not(windows), allow(dead_code))]
    kol: isize,
}

/// Öndeki pencere bir oyununsa bulunduğu ekranın sırası.
#[cfg(windows)]
fn oyun_ekrani(app: &AppHandle) -> Option<u32> {
    use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let pid = crate::panel::ondeki_program()?;
    let oyun = app
        .state::<crate::games::Games>()
        .oyun_mu(&app.state::<Db>(), pid);
    let kol =
        unsafe { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONEAREST) }.0 as isize;
    let i = ekranlar().iter().position(|e| e.kol == kol)?;
    oyun.then_some(i as u32)
}

#[cfg(not(windows))]
fn oyun_ekrani(_app: &AppHandle) -> Option<u32> {
    None
}

/// Ekranlar, gfxcapture'ın saydığı sırayla (EnumDisplayMonitors).
#[cfg(windows)]
fn ekranlar() -> Vec<Ekran> {
    use windows::core::{BOOL, PCWSTR};
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW, DEVMODEW,
        ENUM_CURRENT_SETTINGS, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
    };
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let out = &mut *(data.0 as *mut Vec<Ekran>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        let mut ekran = Ekran {
            kol: m.0 as isize,
            ..Default::default()
        };
        if GetMonitorInfoW(m, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() {
            let mut dm = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            if EnumDisplaySettingsW(
                PCWSTR(info.szDevice.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut dm,
            )
            .as_bool()
            {
                ekran.hz = dm.dmDisplayFrequency;
                ekran.boy = (dm.dmPelsWidth, dm.dmPelsHeight);
            }
        }
        out.push(ekran);
        true.into()
    }
    let mut v: Vec<Ekran> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(each),
            LPARAM(&mut v as *mut Vec<Ekran> as isize),
        );
    }
    v.truncate(8);
    v
}

#[cfg(not(windows))]
fn ekranlar() -> Vec<Ekran> {
    Vec::new()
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
        let g = self.lock();
        let running = g.child.is_some();
        let etkin = g.etkin.clone().filter(|_| running).unwrap_or(s.clone());
        let real_fps = g
            .progress
            .as_ref()
            .and_then(|p| p.lock().unwrap_or_else(|e| e.into_inner()).fps);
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
            fps: g
                .enc
                .map(|e| {
                    screen_fps(
                        &etkin,
                        &e,
                        monitor_hz().get(etkin.monitor as usize).copied(),
                    )
                })
                .unwrap_or(s.fps),
            since: g.since,
            buffer_bytes: match g.halka.as_ref().filter(|_| running) {
                Some(d) => segments(d)
                    .into_iter()
                    .chain(segments(&d.join("ses")))
                    .filter_map(|(p, _)| p.metadata().ok())
                    .map(|m| m.len())
                    .sum(),
                None => 0,
            },
            error: g.error.clone(),
            audio: g.has_audio,
            discord_split: g.split(),
            real_fps,
            voice: voice::state(),
            light: running && etkin.hafif,
            hafif_bekliyor: !running && crate::oyunda::etkin(),
            settings: s,
        }
    }

    fn changed(&self, app: &AppHandle) {
        let _ = app.emit("replay-status", self.status(app));
    }

    /// Kaydı başlatır (çalışıyorsa önce durdurur). Uzun sürebilir (ilk seferde sıkıştırıcı denenir).
    pub fn start(&self, app: &AppHandle) -> Result<(), String> {
        if !cfg!(windows) {
            return Err("Klip kaydı yalnızca Windows'ta çalışır.".into());
        }
        {
            let mut g = self.lock();
            if g.starting || g.kapaniyor {
                return Ok(());
            }
            g.starting = true;
            g.error = None;
        }
        self.kill();
        self.changed(app);
        let r = self.spawn(app);
        match r {
            Ok(mut child) => {
                let mut g = self.lock();
                g.starting = false;
                if g.kapaniyor {
                    let _ = child.kill();
                    return Ok(());
                }
                g.child = Some(child);
                g.since = Some(crate::util::now_ms());
                g.retry_at = None;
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
            "Klip kaydı için ffmpeg gerekli: İndirici → Araçlar'dan kur (ya da klip kapakları için kendiliğinden iner).",
        )?;
        let mut s = settings(app);
        let ekranlar = ekranlar();
        let oyun = crate::panel::oyun_acik(app);
        // Oyunun ekranı yalnız "tüm ekranlar" tek ekrana inerken gerekir.
        let ekran = (oyun && s.all_monitors).then(|| oyun_ekrani(app)).flatten();
        let ekran_kesin = !s.all_monitors || ekran.is_some();
        if oyun {
            s = s.oyuna_gore(ekran);
        }
        // Kilit ayrı satırda bırakılır: `match self.lock()…` kilidi eşleşme boyunca tutar, içerideki
        // `self.lock()` kendini bekleyip donuyordu (Klipler ekranı da durum sorarken takılıyordu).
        let cached = {
            let g = self.lock();
            let taze = g.enc_at.is_some_and(|t| t.elapsed() < CPU_RETRY);
            g.enc
                .filter(|e| secim_gecerli(e, g.wgc_takildi, taze, oyun))
        };
        let enc = match cached {
            Some(e) => e,
            None => {
                let (e, wgc_takildi) = kodlayici_sec(|e| {
                    probe(&ff, &s, e).inspect_err(|err| {
                        crate::log!(
                            "Klip kaydı: {} ({}, wgc: {}) olmadı: {err}",
                            e.label,
                            e.codec,
                            e.wgc
                        )
                    })
                })
                .map_err(|last| {
                    format!("Ekran kaydı başlatılamadı ({last}). Ekran sırasını değiştirmeyi dene.")
                })?;
                crate::log!(
                    "Klip kaydı: {} ({}{}, {}) kullanılıyor",
                    e.label,
                    e.codec,
                    e.filter,
                    if e.wgc { "gfxcapture" } else { "ddagrab" }
                );
                let mut g = self.lock();
                g.enc = Some(e);
                g.enc_at = Some(Instant::now());
                g.wgc_takildi = wgc_takildi;
                e
            }
        };
        let kok = halka_koku(app);
        let _ = std::fs::remove_dir_all(&kok);
        let dir = kok.join(halka_adi());
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        self.lock().halka = Some(dir.clone());
        let hz: Vec<u32> = ekranlar.iter().map(|e| e.hz).collect();
        let mut boy = ekranlar
            .get(s.monitor as usize)
            .and_then(|e| kucult(e.boy))
            .filter(|_| s.hafif && enc.wgc);
        let mut extras = extra_monitors(&s, (hz.len() as u32).max(1));
        let mut screens_err = false;
        for m in &extras {
            std::fs::create_dir_all(screen_dir(&dir, *m)).map_err(|e| e.to_string())?;
        }
        // Görüntü: ses kapalıyken akıcı olan düzenin aynısı (ses ayrı ffmpeg'de, birbirini bekletmez).
        let (child, progress) = loop {
            let (l, purl) = sync::listen()?;
            let progress = sync::SharedProgress::default();
            let log = std::fs::File::create(dir.join("ffmpeg.log")).map_err(|e| e.to_string())?;
            let mut cmd = Command::new(&ff);
            cmd.args(record_args(&s, &enc, &dir, &extras, &hz, boy, &purl))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(log);
            // İşlemciyle sıkıştırılıyorsa oyun önce gelir: kayıt boşta kalan güçle çalışır.
            if enc.codec == "libx264" {
                crate::util::background_process(&mut cmd);
            } else if s.hafif {
                crate::util::hide_console(&mut cmd);
            } else {
                above_normal(&mut cmd);
            }
            let mut child = cmd.spawn().map_err(|e| format!("ffmpeg açılamadı: {e}"))?;
            crate::util::bizimle_kapansin(&child);
            sync::read(l, progress.clone());
            // Hemen kapanıyorsa (ekran bulunamadı vb.) hata olarak bildir.
            std::thread::sleep(Duration::from_millis(2000));
            if let Ok(Some(_)) = child.try_wait() {
                let err =
                    last_line(&std::fs::read_to_string(dir.join("ffmpeg.log")).unwrap_or_default());
                // Eski ffmpeg küçültmeyi bilmiyorsa ekranın kendi boyunda kaydedilir.
                if boy.take().is_some() {
                    crate::log!("Klip kaydı küçültülemedi ({err}); ekranın kendi boyu");
                    continue;
                }
                if !extras.is_empty() {
                    crate::log!("Klip kaydı tüm ekranlarla açılamadı ({err}); yalnız ana ekran");
                    let _ = std::fs::copy(dir.join("ffmpeg.log"), dir.join("ffmpeg-ekran.log"));
                    for m in extras.drain(..) {
                        let _ = std::fs::remove_dir_all(screen_dir(&dir, m));
                    }
                    screens_err = true;
                    continue;
                }
                // Bir dahaki sefere sıkıştırıcı yeniden denensin.
                self.lock().enc = None;
                return Err(format!("Kayıt hemen durdu: {err}"));
            }
            // Süreç ekran kartını açmadan öncelik verilemiyor: kayıt başladıktan sonra düşürülür.
            #[cfg(windows)]
            if s.hafif {
                use std::os::windows::io::AsRawHandle;
                let h = windows::Win32::Foundation::HANDLE(child.as_raw_handle());
                if !crate::oncelik::ekran_karti(h, true) {
                    crate::log!("Klip kaydı: ekran kartı önceliği düşürülemedi");
                }
            }
            break (child, progress);
        };
        // Ses: ayrı ffmpeg; açılamazsa kayıt yalnız görüntüyle sürer.
        let audio = if s.desktop || s.mic {
            Some(spawn_audio(&ff, &s, &dir))
        } else {
            None
        };
        crate::log!(
            "Klip kaydı başladı ({} sn, {} FPS, {}, ses: {}, ek ekran: {}, hafif: {}, küçültme: {boy:?})",
            s.seconds,
            screen_fps(&s, &enc, hz.get(s.monitor as usize).copied()),
            enc.label,
            matches!(audio, Some(Ok(_))),
            extras.len(),
            s.hafif
        );
        let mut g = self.lock();
        g.etkin = Some(s);
        g.ekran_kesin = ekran_kesin;
        g.progress = Some(progress);
        if screens_err {
            g.error =
                Some("Diğer ekranlar kaydedilemedi; yalnız seçili ekran kaydediliyor.".into());
        }
        match audio {
            Some(Ok(a)) => {
                g.has_audio = true;
                g.audio = Some(a);
            }
            Some(Err(e)) => {
                crate::log!("Klip kaydı: ses açılamadı ({e}); yalnız görüntü");
                g.error = Some(format!(
                    "Ses kaydı açılamadı ({e}); yalnız görüntü kaydediliyor."
                ));
            }
            None => {}
        }
        Ok(child)
    }

    fn kill(&self) {
        let mut g = self.lock();
        if let Some(mut c) = g.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        if let Some(mut a) = g.audio.take() {
            let _ = a.child.kill();
            let _ = a.child.wait();
        }
        g.since = None;
        g.has_audio = false;
        g.progress = None;
    }

    pub fn stop(&self, app: &AppHandle) {
        self.kill();
        let _ = std::fs::remove_dir_all(halka_koku(app));
        crate::log!("Klip kaydı durdu");
        self.changed(app);
    }

    /// GMID kapanıyor: kayıt durur ve bir daha başlamaz.
    pub fn shutdown(&self) {
        self.lock().kapaniyor = true;
        self.kill();
    }

    /// Klip kaydı ayarlardan açık mı (şu an oyun beklese de).
    pub fn acik_mi(&self, app: &AppHandle) -> bool {
        cfg!(windows) && settings(app).enabled
    }

    pub fn kaydediyor(&self) -> bool {
        self.lock().child.is_some()
    }

    /// Oyunda geçerli olacak haliyle mi kaydediyor (oyun yeni açıldıysa hafif kipe geçiş birkaç saniye sürer).
    pub fn oyuna_hazir(&self, app: &AppHandle) -> bool {
        let gecmeli = settings(app).game == "light" && crate::panel::oyun_acik(app);
        let g = self.lock();
        g.child.is_some() && !g.starting && (!gecmeli || g.etkin.as_ref().is_some_and(|e| e.hafif))
    }

    /// FPS testi: kaydı `devam` çağrılana kadar durdurur (ayar değişmez).
    pub fn askiya_al(&self, app: &AppHandle) {
        self.lock().askida = true;
        self.stop(app);
    }

    /// Askıdaki kaydı yeniden başlatır; askıda değilse bir şey yapmaz.
    pub fn devam(&self, app: &AppHandle) {
        let askida = std::mem::take(&mut self.lock().askida);
        // Test sürerken kullanıcı kaydı kapattıysa kapalı kalır.
        if askida && settings(app).enabled {
            if let Err(e) = self.start(app) {
                crate::log!("Klip kaydı testten sonra başlamadı: {e}");
            }
        }
    }

    /// Son N saniyeyi klip olarak kaydeder; dosyanın yolunu döner.
    pub fn save(&self, app: &AppHandle) -> Result<PathBuf, String> {
        {
            let mut g = self.lock();
            if g.askida {
                return Err("FPS testi sürüyor; kayıt birazdan geri gelecek.".into());
            }
            if g.child.is_none() && crate::oyunda::etkin() {
                return Err("Oyunda en hafif kip açık: klip alınmıyor.".into());
            }
            if g.child.is_none() {
                return Err("Klip kaydı kapalı (Klipler'den başlat).".into());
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
        let dir = self
            .lock()
            .halka
            .clone()
            .ok_or("Klip kaydı kapalı (Klipler'den başlat).")?;
        let (parts, v_start) = last_parts(&dir, s.seconds);
        if parts.is_empty() {
            return Err("Henüz kaydedilecek görüntü yok (birkaç saniye bekle).".into());
        }
        let list = dir.join("liste.txt");
        std::fs::write(&list, concat_list(&parts)).map_err(|e| e.to_string())?;
        let (zeros, has_audio) = {
            let g = self.lock();
            let v0 = g
                .progress
                .as_ref()
                .and_then(|p| p.lock().unwrap_or_else(|e| e.into_inner()).zero);
            (v0.zip(g.audio.as_ref().map(|a| a.zero)), g.has_audio)
        };
        let adir = dir.join("ses");
        let n = parts.len();
        let audio_of = |start: f64, alist: &Path| {
            has_audio
                .then(|| audio_list(&adir, start, zeros, alist, n))
                .flatten()
        };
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
        let started = Instant::now();
        // Diğer ekranlar: aynı anda, her biri ayrı MP4 (`<klip> - Ekran N.mp4`; hepsi bir arada sesle).
        let mut others = Vec::new();
        for m in 0..8u32 {
            let sd = screen_dir(&dir, m);
            let (p, start) = last_parts(&sd, s.seconds);
            if p.is_empty() || std::fs::write(sd.join("liste.txt"), concat_list(&p)).is_err() {
                continue;
            }
            let alist = sd.join("ses.txt");
            let off = audio_of(start, &alist);
            let mut c = Command::new(&ff);
            c.args(save_args(
                &sd.join("liste.txt"),
                off.map(|o| (alist.as_path(), o)),
                &folder.join(format!("{stem} - Ekran {}.mp4", m + 1)),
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
        let alist = dir.join("ses.txt");
        let off = audio_of(v_start, &alist);
        let mut cmd = Command::new(&ff);
        cmd.args(save_args(
            &list,
            off.map(|o| (alist.as_path(), o)),
            &out,
            true,
        ))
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
        // Hata verdiyse dosya var diye güvenilmez: disk dolunca yarım kalan video açılmaz.
        let ok = out.metadata().is_ok_and(|m| m.len() > 0)
            && (o.status.success() || crate::clips::media::probe(&ff, &out).0.is_some());
        if !ok {
            yarim_sil(&folder, &stem);
            let err = String::from_utf8_lossy(&o.stderr);
            crate::log!("Klip birleştirilemedi: {}", last_line(&err));
            return Err(if crate::util::disk_dolu(&err) {
                "Klip kaydedilemedi: diskte yer kalmadı.".into()
            } else {
                format!("Klip birleştirilemedi: {}", last_line(&err))
            });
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
        let halka = self.lock().halka.clone().unwrap_or_default();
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
        let audio_died = {
            let mut g = self.lock();
            match g.audio.as_mut().map(|a| a.child.try_wait()) {
                Some(Ok(Some(_))) | Some(Err(_)) => {
                    g.audio = None;
                    g.has_audio = false;
                    true
                }
                _ => false,
            }
        };
        if audio_died && !died {
            let err =
                std::fs::read_to_string(halka.join("ses").join("ffmpeg.log")).unwrap_or_default();
            crate::log!("Klip kaydı: ses durdu: {}", last_line(&err));
            self.lock().error = Some("Ses kaydı durdu; yalnız görüntü kaydediliyor.".into());
            self.changed(app);
        }
        if died {
            self.kill();
            let err = std::fs::read_to_string(halka.join("ffmpeg.log")).unwrap_or_default();
            let line = last_line(&err);
            crate::log!("Klip kaydı beklenmedik durdu: {line}");
            self.lock().error = Some(if crate::util::disk_dolu(&err) {
                "Kayıt durdu: diskte yer kalmadı.".into()
            } else if line.is_empty() {
                "Kayıt beklenmedik durdu.".into()
            } else {
                format!("Kayıt durdu: {line}")
            });
            self.changed(app);
        }
        let s = settings(app);
        // Açıksa her zaman (ya da yalnız oyun açıkken) kaydeder.
        let game = crate::panel::oyun_acik(app);
        // "Yalnız oyunda" kaydı kütüphanedeki oyunla başlar; tanınmayan tam ekran program kendiliğinden kaydedilmez.
        let kutuphane = crate::panel::kutuphane_oyunu_acik(app);
        // "Oyunda en hafif" seçiliyse klip kaydının kendi ayarı ne olursa olsun oyunda kaydedilmez.
        let kapali = game && (s.game == "off" || crate::oyunda::hafif(app));
        let want = cfg!(windows) && s.enabled && (!s.auto || kutuphane) && !kapali;
        let (hafif, ekran_kesin, saving, bitti) = {
            let mut g = self.lock();
            if game {
                g.oyun_son = Some(Instant::now());
            }
            (
                g.etkin.as_ref().is_some_and(|e| e.hafif),
                g.ekran_kesin,
                g.saving,
                g.oyun_son.map_or(true, |t| t.elapsed() > HAFIF_KUYRUK),
            )
        };
        let (running, starting, retry) = {
            let g = self.lock();
            (g.child.is_some(), g.starting || g.askida, g.retry_at)
        };
        if starting {
            return;
        }
        if want && !running && retry.map_or(true, |t| Instant::now() >= t) {
            if self.start(app).is_err() {
                self.lock().retry_at = Some(Instant::now() + Duration::from_secs(120));
            }
        } else if !want && running {
            self.stop(app);
        } else if running && !saving {
            // Oyun açılınca hafif kipe geçer; kapandıktan bir süre sonra seçilen ayarlara döner.
            let gec = if game {
                s.game == "light" && (!hafif || (!ekran_kesin && oyun_ekrani(app).is_some()))
            } else {
                hafif && bitti
            };
            if gec {
                let _ = self.start(app);
            }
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
            || old.all_monitors != s.all_monitors
            || (old.game != s.game && s.game != "off" && crate::panel::oyun_acik(app)));
    r.lock().retry_at = None;
    if restart {
        let _ = r.start(app);
    } else if old.enabled != s.enabled || old.auto != s.auto || old.game != s.game {
        // Açıp kapatma hemen uygulanır (başlatma birkaç saniye sürebilir, arayüz beklemesin).
        let a = app.clone();
        std::thread::spawn(move || a.state::<Replay>().tick(&a));
    }
    r.changed(app);
    Ok(r.status(app))
}

pub fn start_watch(app: &AppHandle) {
    voice::start(app);
    let app = app.clone();
    std::thread::Builder::new()
        .name("klip-kaydi".into())
        .spawn(move || {
            // Önceki GMID'den açık kalan kayıt: ekran kartını boşuna meşgul eder, eski sürümlerde aynı klasöre
            // yazıp klibi bozardı.
            if let Some(ff) = ffmpeg(&app) {
                let n = crate::util::sahipsizleri_kapat(&ff);
                if n > 0 {
                    crate::log!("Klip kaydı: önceki GMID'den açık kalan {n} kayıt kapatıldı");
                }
            }
            loop {
                std::thread::sleep(Duration::from_secs(4));
                app.state::<Replay>().tick(&app);
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn her_kayit_kendi_klasorunde() {
        assert_ne!(halka_adi(), halka_adi());
    }

    #[test]
    fn kapanirken_kayit_yeniden_baslamaz() {
        let r = Replay::default();
        r.shutdown();
        assert!(r.lock().kapaniyor);
    }

    #[test]
    fn yarim_klip_temizlenir_baska_dosya_kalir() {
        let d = std::env::temp_dir().join(format!("gmid-yarim-{}", std::process::id()));
        let k = d.join("Hades 1");
        let ses = format!("{}.m4a", audio::SOURCES[0].title());
        let yap = |adlar: &[&str]| {
            std::fs::create_dir_all(&k).unwrap();
            for a in adlar {
                std::fs::write(k.join(a), b"x").unwrap();
            }
        };
        yap(&["Hades 1.mp4", "Hades 1 - Ekran 2.mp4", &ses]);
        yarim_sil(&k, "Hades 1");
        assert!(!k.exists());
        yap(&["Hades 1.mp4", "tatil.mp4"]);
        yarim_sil(&k, "Hades 1");
        assert!(k.join("tatil.mp4").is_file() && !k.join("Hades 1.mp4").exists());
        std::fs::remove_dir_all(&d).unwrap();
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
        let a = record_args(
            &s,
            &ENCODERS[0],
            Path::new("buf"),
            &[],
            &[],
            None,
            "tcp://p",
        )
        .join(" ");
        assert!(a.contains("-progress tcp://p"));
        assert!(a.contains("ddagrab=output_idx=0:framerate=144:draw_mouse=1 "));
        assert!(a.contains("-c:v h264_nvenc"));
        assert!(a.contains("-g 144"));
        assert!(a.contains(&format!("-segment_wrap {}", ring_size(300))));
        assert!(a.contains(&format!(
            "-segment_list_size {} -segment_list",
            ring_size(300) - 1
        )));
        // Görüntü kaydında ses yok (ses ayrı ffmpeg'de).
        assert!(!a.contains("s16le") && !a.contains(":a"));
        // İşlemciyle 60 FPS'i geçmez.
        let cpu = ENCODERS.iter().find(|e| e.codec == "libx264").unwrap();
        let a = record_args(&s, cpu, Path::new("buf"), &[], &[], None, "p").join(" ");
        assert!(a.contains("framerate=60:draw_mouse=1,hwdownload,format=bgra"));
        assert_eq!(ring_size(300), 33);
    }

    #[test]
    fn audio_has_mix_and_separate_tracks() {
        let urls = ["tcp://127.0.0.1:1".to_string(), "b".into(), "c".into()];
        let a = audio_args(&Settings::default(), Path::new("ses"), &urls).join(" ");
        // `-thread_queue_size` yeni ffmpeg'de girişte kabul edilmiyor ("Invalid argument").
        assert!(a.contains("-f s16le -ar 48000 -ac 2 -i tcp://"));
        assert!(!a.contains("thread_queue_size") && !a.contains("itsoffset"));
        assert!(a.contains(
            "[0:a][1:a][2:a]amix=inputs=3:normalize=0,alimiter=limit=0.95:level=0[hepsi] -map [hepsi] -map 0:a -map 1:a -map 2:a"
        ));
        assert!(a.ends_with("parca%03d.ts"));
        let l = Path::new("l.txt");
        let o = save_args(
            l,
            Some((Path::new("s.txt"), 2.5)),
            Path::new("k/klip.mp4"),
            true,
        )
        .join(" ");
        assert!(o.contains(
            "-i l.txt -itsoffset -2.500000 -f concat -safe 0 -i s.txt -map 0:v -map 1:a:0 -c copy -ss 0 k/klip.mp4"
        ));
        assert!(o.ends_with("-map 1:a:3 -c copy -ss 0 k/Discord.m4a"));
        assert!(save_args(
            l,
            Some((Path::new("s.txt"), -0.1)),
            Path::new("k/e.mp4"),
            false
        )
        .join(" ")
        .contains("-itsoffset 0.100000 -f concat"));
        assert!(save_args(l, None, Path::new("k/klip.mp4"), true)
            .join(" ")
            .ends_with("-i l.txt -map 0 -c copy k/klip.mp4"));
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
        let a = record_args(&s, &c[0], Path::new("buf"), &[], &[], None, "p").join(" ");
        assert!(a.contains("gfxcapture=monitor_idx=1:max_framerate=144:capture_cursor=1 "));
    }

    #[test]
    fn stuck_capture_goes_straight_to_ddagrab() {
        // Yakalama takılıysa tek bekleme: ardından ddagrab.
        let mut denenen = Vec::new();
        let r = kodlayici_sec(|e| {
            denenen.push(*e);
            if e.wgc {
                Err(YANIT_YOK.into())
            } else {
                Ok(())
            }
        });
        assert_eq!(r, Ok((ENCODERS[0], true)));
        assert_eq!(denenen.len(), 2);
        // Sıkıştırıcı yoksa (yanıt var, hata var) sıradaki yine Windows yakalamasıyla denenir.
        let r = kodlayici_sec(|e| {
            if e.codec == "h264_nvenc" {
                Err("yok".into())
            } else {
                Ok(())
            }
        });
        assert_eq!(
            r,
            Ok((
                Enc {
                    wgc: true,
                    ..ENCODERS[1]
                },
                false
            ))
        );
        // ddagrab da olmazsa kalan yakalamalar atlanmaz.
        let mut n = 0;
        let r = kodlayici_sec(|e| {
            n += 1;
            if e.wgc && e.codec == "libx264" {
                Ok(())
            } else {
                Err(YANIT_YOK.into())
            }
        });
        assert!(matches!(r, Ok((e, false)) if e.wgc && e.codec == "libx264"));
        assert_eq!(n, ENCODERS.len() * 2);
        assert_eq!(kodlayici_sec(|_| Err("son".into())), Err("son".into()));
        // Ekran açılamıyorsa her yakalama bir kez denenir.
        let mut n = 0;
        let r = kodlayici_sec(|_| {
            n += 1;
            Err("Error opening input files: Generic error".into())
        });
        assert!(r.is_err());
        assert_eq!(n, 2);
    }

    #[test]
    fn fallback_choice_is_not_forever() {
        let nv = &ENCODERS[0];
        let cpu = ENCODERS.last().unwrap();
        // Takılmadan seçilen kalıcı.
        assert!(secim_gecerli(nv, false, false, false));
        // Takıldığı için ddagrab: 5 dk ve oyun boyunca kalır, sonra yeniden denenir.
        assert!(secim_gecerli(nv, true, true, false));
        assert!(secim_gecerli(nv, true, false, true));
        assert!(!secim_gecerli(nv, true, false, false));
        // İşlemci her durumda 5 dk sonra yeniden denenir.
        assert!(secim_gecerli(cpu, false, true, true));
        assert!(!secim_gecerli(cpu, false, false, true));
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
        // Ekranlar 144, 240 ve 60 Hz: her biri kendi hızında.
        let a = record_args(
            &s,
            &ENCODERS[0],
            Path::new("buf"),
            &extras,
            &[144, 240, 60],
            None,
            "p",
        )
        .join(" ");
        assert!(a.contains("ddagrab=output_idx=0:framerate=72:"));
        assert!(a.contains("ddagrab=output_idx=1:framerate=80:"));
        assert!(a.contains("ddagrab=output_idx=2:framerate=60:"));
        assert!(a.contains("-map 2:v -c:v h264_nvenc"));
        assert!(a.contains("output_idx=1:"));
        assert!(a.contains("output_idx=0:"));
        assert!(a.contains("output_idx=2:"));
        assert!(a.contains("-map 2:v -c:v h264_nvenc"));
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
    fn fps_follows_the_screen() {
        let auto = Settings::default();
        let nv = &ENCODERS[0];
        assert_eq!(auto.fps, 0);
        assert_eq!(screen_fps(&auto, nv, Some(240)), 80);
        assert_eq!(screen_fps(&auto, nv, Some(144)), 72);
        assert_eq!(screen_fps(&auto, nv, Some(165)), 83);
        assert_eq!(screen_fps(&auto, nv, Some(120)), 60);
        assert_eq!(screen_fps(&auto, nv, Some(75)), 75);
        assert_eq!(screen_fps(&auto, nv, Some(60)), 60);
        assert_eq!(screen_fps(&auto, nv, None), 60);
        let fixed = Settings {
            fps: 144,
            ..Settings::default()
        };
        // Seçilen FPS ekranın Hz'ini geçmez.
        assert_eq!(screen_fps(&fixed, nv, Some(60)), 60);
        assert_eq!(screen_fps(&fixed, nv, Some(240)), 144);
        let cpu = ENCODERS.iter().find(|e| e.codec == "libx264").unwrap();
        assert_eq!(screen_fps(&auto, cpu, Some(144)), 30);
        assert_eq!(screen_fps(&fixed, cpu, Some(144)), 60);
    }

    #[test]
    fn oyunda_hafif_kip() {
        let nv = &candidates()[0];
        // Kullanıcı 240 kare ve bütün ekranları seçmiş olsa da oyunda tek ekran, düşük kare hızı.
        let s = Settings {
            fps: 240,
            all_monitors: true,
            ..Settings::default()
        };
        let h = s.clone().oyuna_gore(Some(2));
        assert_eq!((h.hafif, h.all_monitors, h.monitor), (true, false, 2));
        assert_eq!(screen_fps(&s, nv, Some(240)), 240);
        for (hz, fps) in [
            (240, 60),
            (165, 55),
            (144, 72),
            (120, 60),
            (75, 75),
            (60, 60),
        ] {
            assert_eq!(screen_fps(&h, nv, Some(hz)), fps, "{hz} Hz");
        }
        let az = Settings {
            fps: 30,
            ..h.clone()
        };
        assert_eq!(screen_fps(&az, nv, Some(144)), 30);
        assert_eq!(kucult((2560, 1440)), Some((1920, 1080)));
        assert_eq!(kucult((3440, 1440)), Some((2580, 1080)));
        assert_eq!(kucult((1920, 1080)), None);
        assert_eq!(kucult((0, 0)), None);
        let a = record_args(
            &h,
            nv,
            Path::new("b"),
            &[],
            &[144, 144, 144],
            kucult((2560, 1440)),
            "p",
        )
        .join(" ");
        assert!(a.contains("monitor_idx=2:max_framerate=72:capture_cursor=1:width=1920:height=1080:resize_mode=scale "));
        assert!(a.contains("-maxrate 30M"));
        // Tek ekranda seçilen ekran, "tam" ayarında her şey olduğu gibi kalır; işaret ayarlara yazılmaz.
        let tek = Settings {
            monitor: 1,
            ..Settings::default()
        };
        assert_eq!(tek.oyuna_gore(Some(0)).monitor, 1);
        let tam = Settings {
            game: "full".into(),
            ..s
        };
        assert_eq!(tam.clone().oyuna_gore(Some(2)), tam);
        assert!(!serde_json::to_string(&h).unwrap().contains("hafif"));
        // Eski ayar dosyasında alan yok: hafif.
        assert_eq!(
            serde_json::from_str::<Settings>("{\"fps\":144}")
                .unwrap()
                .game,
            "light"
        );
    }

    #[test]
    fn settings_are_clamped() {
        let s = Settings {
            seconds: 5,
            fps: 999,
            quality: "x".into(),
            game: "x".into(),
            ..Settings::default()
        }
        .clamped();
        assert_eq!(s.game, "light");
        assert_eq!((s.seconds, s.fps, s.quality.as_str()), (15, 240, "normal"));
    }
}
