// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Sesli klip komutu: kayıt açıkken mikrofonda "Bana haset getir, sana kaset getirdim" denince klip
//! kaydedilir (uzun cümle: sohbette yanlışlıkla tetiklenmez).
//!
//! Tanıma Vosk ile, tamamen bilgisayarda (internete ses gitmez): küçük Türkçe model (~35 MB) ve yalnız bu
//! cümleyi arayan dilbilgisi; işlemciye yükü çok az. Kütüphane ve model ilk açılışta bir kez indirilir
//! (`<veri>\Vosk`). Kütüphane çalışırken yüklenir (derlemeye bağlı değil).

#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

use super::{save_clip, settings, Replay};
use crate::paths::DataDir;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// Sesli hesap makinesinin dilbilgisi: "hesapla" ve ardından gelebilecek sayı/işlem sözcükleri.
const CALC_WORDS: [&str; 50] = [
    "hesapla", "sıfır", "bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz", "on",
    "yirmi", "otuz", "kırk", "elli", "altmış", "yetmiş", "seksen", "doksan", "yüz", "bin",
    "milyon", "milyar", "artı", "eksi", "çarpı", "bölü", "kere", "çarp", "böl", "topla", "çıkar",
    "yüzde", "virgül", "karekök", "karesi", "küpü", "parantez", "aç", "kapat", "kaç", "eder",
    "eşittir", "ile", "dörde", "ikiye", "üçe", "beşe", "ona",
];
/// Çizim tahtasını açan cümleler (sohbette geçmeyecek kadar belirgin).
const DRAW_PHRASES: [&str; 3] = ["çizim tahtası", "çizim tahtasını aç", "çizim tahtasını"];

/// Çizim tahtası cümlesi duyuldu mu (dilbilgisinde kelimeler en az %75 güvenle).
pub fn draw_heard(json: &str, grammar: bool) -> bool {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return false;
    };
    let text = v["text"].as_str().unwrap_or("").to_lowercase();
    if !grammar {
        return text.contains("çizim tahta");
    }
    if !DRAW_PHRASES.iter().any(|p| text.contains(p)) {
        return false;
    }
    let confs: Vec<f64> = v["result"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|w| {
                    let s = w["word"].as_str().unwrap_or("");
                    s == "çizim" || s.starts_with("tahta")
                })
                .filter_map(|w| w["conf"].as_f64())
                .collect()
        })
        .unwrap_or_default();
    confs.is_empty() || confs.iter().sum::<f64>() / confs.len() as f64 >= CALC_CONF
}

/// Çizim tahtası cümlesi en az bu güvenle duyulmalı (sohbette benzer sözler tetiklemesin).
const CALC_CONF: f64 = 0.75;
/// "hesapla" için daha düşük: kaçırmak (5-6 kez tekrar) yanlışlıkla tetiklenmekten (bir "Anlaşılmadı"
/// bildirimi) daha can sıkıcı. İşlemi Whisper ayrıca anlıyor.
const HESAPLA_CONF: f64 = 0.45;

/// Söylenince klip kaydedilen cümle.
pub const PHRASE: &str = "bana haset getir sana kaset getirdim";
const WORDS: [&str; 6] = ["bana", "haset", "getir", "sana", "kaset", "getirdim"];
/// Dilbilgisi modunda kelimelerin ortalama en az bu güvenle duyulması gerekir (benzer sesler tetiklemesin).
const MIN_CONF: f64 = 0.7;
/// Kendi komutlarında bu güvenle `MIN_CONF` arası "belki": Whisper kuruluysa son sesle doğrulanır.
const ADAY_CONF: f64 = 0.4;
#[cfg_attr(not(windows), allow(dead_code))]
const RATE: f32 = 16_000.0;

const MODEL_URL: &str = "https://alphacephei.com/vosk/models/vosk-model-small-tr-0.3.zip";
#[cfg(windows)]
const LIB_URL: &str =
    "https://github.com/alphacep/vosk-api/releases/download/v0.3.45/vosk-win64-0.3.45.zip";
const LIB_NAME: &str = if cfg!(windows) {
    "libvosk.dll"
} else {
    "libvosk.so"
};

/// Ayar ekranında gösterilen durum ("Dinliyor…", "İndiriliyor %40", hata).
static STATE: Mutex<Option<String>> = Mutex::new(None);

fn set(s: Option<String>) {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = s;
}

pub fn state() -> Option<String> {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Altın Salonu özür cezası: açıkken mikrofonda "özür dilerim" sayılır (uygulama sayacı okuyup sunucuya bildirir).
static OZUR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static OZUR_SAYI: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Özür dinlemeyi açar/kapatır; açılınca sayaç sıfırlanır.
pub fn ozur_ac(acik: bool) {
    use std::sync::atomic::Ordering;
    if acik && !OZUR.load(Ordering::Relaxed) {
        OZUR_SAYI.store(0, Ordering::Relaxed);
    }
    OZUR.store(acik, Ordering::Relaxed);
}

/// Açıldığından beri duyulan "özür dilerim" sayısı ve dinleyicinin durumu.
pub fn ozur_durum() -> (u32, Option<String>) {
    (
        OZUR_SAYI.load(std::sync::atomic::Ordering::Relaxed),
        state(),
    )
}

/// Bir sonuçta kaç kez "özür dilerim" denmiş. Dilbilgisinde iki kelime de en az %60 güvenle; serbest tanımada
/// "özür" kökü sayılır.
pub fn ozur_say(json: &str, grammar: bool) -> u32 {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return 0;
    };
    let Some(words) = v["result"].as_array() else {
        let text = v["text"].as_str().unwrap_or("").to_lowercase();
        return text
            .split_whitespace()
            .filter(|w| w.starts_with("özür"))
            .count() as u32;
    };
    let w: Vec<(&str, f64)> = words
        .iter()
        .map(|w| {
            (
                w["word"].as_str().unwrap_or(""),
                w["conf"].as_f64().unwrap_or(1.0),
            )
        })
        .collect();
    if !grammar {
        return w.iter().filter(|(x, _)| x.starts_with("özür")).count() as u32;
    }
    w.windows(2)
        .filter(|p| p[0].0 == "özür" && p[1].0 == "dilerim" && p[0].1 >= 0.6 && p[1].1 >= 0.6)
        .count() as u32
}

/// Tanıma sonucunda (Vosk JSON) cümle var mı. `grammar`: yalnız bu cümleyi arayan tanıma (kelime
/// güvenleri de bakılır); değilse serbest tanımada kökler aranır ("kaset getir" ve "haset"/"sana"/"bana").
pub fn heard(json: &str, grammar: bool) -> bool {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return false;
    };
    let text = v["text"].as_str().unwrap_or("").to_lowercase();
    if grammar {
        if !text.contains(PHRASE) {
            return false;
        }
        let confs: Vec<f64> = v["result"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|w| WORDS.contains(&w["word"].as_str().unwrap_or("")))
                    .filter_map(|w| w["conf"].as_f64())
                    .collect()
            })
            .unwrap_or_default();
        confs.is_empty() || confs.iter().sum::<f64>() / confs.len() as f64 >= MIN_CONF
    } else {
        let has = |root: &str| text.split_whitespace().any(|w| w.starts_with(root));
        has("kaset") && has("getir") && (has("haset") || has("sana") || has("bana"))
    }
}

/// 48 kHz stereo → 16 kHz mono (üç karenin ortalaması). Artakalan örnekler kuyrukta kalır.
/// Sonuçtaki metin ("[unk]" atılır); boşsa hiçbir şey duyulmamıştır.
pub fn said(json: &str) -> String {
    serde_json::from_str::<serde_json::Value>(json)
        .ok()
        .and_then(|v| v["text"].as_str().map(str::to_owned))
        .unwrap_or_default()
        .split_whitespace()
        .filter(|w| *w != "[unk]")
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn downsample(q: &mut std::collections::VecDeque<i16>, out: &mut Vec<i16>) {
    while q.len() >= 6 {
        let s: i32 = q.drain(..6).map(i32::from).sum();
        out.push((s / 6) as i16);
    }
}

type ModelNew = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type Free = unsafe extern "C" fn(*mut c_void);
type FindWord = unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int;
type RecNew = unsafe extern "C" fn(*mut c_void, f32) -> *mut c_void;
type RecNewGrm = unsafe extern "C" fn(*mut c_void, f32, *const c_char) -> *mut c_void;
type SetInt = unsafe extern "C" fn(*mut c_void, c_int);
type Accept = unsafe extern "C" fn(*mut c_void, *const i16, c_int) -> c_int;
type Text = unsafe extern "C" fn(*mut c_void) -> *const c_char;
type LogLevel = unsafe extern "C" fn(c_int);

/// Yüklenmiş Vosk ve Türkçe model.
pub struct Engine {
    _lib: libloading::Library,
    model: *mut c_void,
    model_free: Free,
    find_word: FindWord,
    rec_new: RecNew,
    rec_new_grm: RecNewGrm,
    set_words: SetInt,
    accept: Accept,
    result: Text,
    rec_free: Free,
}

impl Engine {
    pub fn load(lib: &Path, model: &Path) -> Result<Engine, String> {
        unsafe {
            #[cfg(windows)]
            let l: libloading::Library = libloading::os::windows::Library::load_with_flags(
                lib,
                libloading::os::windows::LOAD_WITH_ALTERED_SEARCH_PATH,
            )
            .map_err(|e| format!("Vosk yüklenemedi: {e}"))?
            .into();
            #[cfg(not(windows))]
            let l = libloading::Library::new(lib).map_err(|e| format!("Vosk yüklenemedi: {e}"))?;
            macro_rules! sym {
                ($t:ty, $n:literal) => {
                    *l.get::<$t>($n).map_err(|e| format!("Vosk eksik ({e})"))?
                };
            }
            let log: LogLevel = sym!(LogLevel, b"vosk_set_log_level\0");
            log(-1);
            let model_new: ModelNew = sym!(ModelNew, b"vosk_model_new\0");
            let path = CString::new(native_path(model)).map_err(|e| e.to_string())?;
            let m = model_new(path.as_ptr());
            if m.is_null() {
                return Err("Ses modeli açılamadı".into());
            }
            Ok(Engine {
                model: m,
                model_free: sym!(Free, b"vosk_model_free\0"),
                find_word: sym!(FindWord, b"vosk_model_find_word\0"),
                rec_new: sym!(RecNew, b"vosk_recognizer_new\0"),
                rec_new_grm: sym!(RecNewGrm, b"vosk_recognizer_new_grm\0"),
                set_words: sym!(SetInt, b"vosk_recognizer_set_words\0"),
                accept: sym!(Accept, b"vosk_recognizer_accept_waveform_s\0"),
                result: sym!(Text, b"vosk_recognizer_result\0"),
                rec_free: sym!(Free, b"vosk_recognizer_free\0"),
                _lib: l,
            })
        }
    }

    fn knows(&self, w: &str) -> bool {
        CString::new(w).is_ok_and(|c| unsafe { (self.find_word)(self.model, c.as_ptr()) } >= 0)
    }

    /// Kelimeler modelde varsa yalnız aranan sözleri tanıyan dilbilgisi (daha az yanlış tetikleme), yoksa serbest.
    /// `clip`: klip cümlesi; `calc`: "hesapla" ve sayı/işlem sözcükleri; `draw`: çizim tahtası cümleleri.
    /// `custom`: kullanıcının kendi komut cümleleri. Döner: tanıyıcı ve modelde olmayan kelimeler (varsa serbest
    /// tanımaya geçilir).
    pub fn recognizer(&self, mode: &Mode) -> Result<(Recognizer<'_>, Vec<String>), String> {
        let Mode {
            clip,
            calc,
            draw,
            ozur,
            ..
        } = *mode;
        unsafe {
            let mut phrases: Vec<String> = Vec::new();
            let mut known = true;
            let mut unknown: Vec<String> = Vec::new();
            for c in &mode.custom {
                for w in c.phrase.split(' ') {
                    if !self.knows(w) && !unknown.iter().any(|u| u == w) {
                        unknown.push(w.to_string());
                    }
                }
                phrases.push(c.phrase.clone());
            }
            known &= unknown.is_empty();
            if clip {
                known &= WORDS.iter().all(|w| self.knows(w));
                phrases.push(PHRASE.into());
            }
            if calc {
                known &= self.knows("hesapla");
                phrases.extend(
                    CALC_WORDS
                        .iter()
                        .filter(|w| self.knows(w))
                        .map(|w| w.to_string()),
                );
            }
            if draw {
                let ok: Vec<&str> = DRAW_PHRASES
                    .iter()
                    .copied()
                    .filter(|p| p.split(' ').all(|w| self.knows(w)))
                    .collect();
                known &= !ok.is_empty();
                phrases.extend(ok.into_iter().map(String::from));
            }
            if ozur {
                known &= self.knows("özür") && self.knows("dilerim");
                phrases.push("özür dilerim".into());
            }
            phrases.push("[unk]".into());
            let r = if known {
                let g = CString::new(serde_json::to_string(&phrases).unwrap_or_default())
                    .unwrap_or_default();
                (self.rec_new_grm)(self.model, RATE, g.as_ptr())
            } else {
                (self.rec_new)(self.model, RATE)
            };
            if r.is_null() {
                return Err("Tanıyıcı açılamadı".into());
            }
            (self.set_words)(r, 1);
            Ok((
                Recognizer {
                    e: self,
                    r,
                    grammar: known,
                },
                unknown,
            ))
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        unsafe { (self.model_free)(self.model) }
    }
}

pub struct Recognizer<'a> {
    e: &'a Engine,
    r: *mut c_void,
    pub grammar: bool,
}

impl Recognizer<'_> {
    /// 16 kHz mono örnekleri verir; bir söz bittiyse sonucu (JSON) döner.
    pub fn feed(&mut self, s: &[i16]) -> Option<String> {
        unsafe {
            if (self.e.accept)(self.r, s.as_ptr(), s.len() as c_int) == 1 {
                let p = (self.e.result)(self.r);
                (!p.is_null()).then(|| CStr::from_ptr(p).to_string_lossy().into_owned())
            } else {
                None
            }
        }
    }
}

impl Drop for Recognizer<'_> {
    fn drop(&mut self) {
        unsafe { (self.e.rec_free)(self.r) }
    }
}

/// Vosk dosya yolunu dar karakterle açar: Türkçe harfli kullanıcı klasöründe kısa (8.3) yol verilir.
fn native_path(p: &Path) -> String {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::GetShortPathNameW;
        let wide: Vec<u16> = p.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut buf = vec![0u16; 1024];
        let n = unsafe { GetShortPathNameW(PCWSTR(wide.as_ptr()), Some(&mut buf)) } as usize;
        if n > 0 && n < buf.len() {
            let s = String::from_utf16_lossy(&buf[..n]);
            if s.is_ascii() {
                return s;
            }
        }
    }
    p.to_string_lossy().into_owned()
}

fn dir(app: &AppHandle) -> PathBuf {
    app.state::<DataDir>().root().join("Vosk")
}

fn get(url: &str, dest: &Path, what: &str) -> Result<(), String> {
    crate::downloader::tools::download(url, dest, |done, total| {
        let p = match (done * 100).checked_div(total) {
            Some(p) => format!("%{p}"),
            None => format!("{} MB", done / 1_000_000),
        };
        set(Some(format!(
            "Sesli komut hazırlanıyor: {what} indiriliyor {p}"
        )));
    })
}

/// Kütüphane ve modeli (yoksa) indirir.
fn install(app: &AppHandle) -> Result<(PathBuf, PathBuf), String> {
    let d = dir(app);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let lib = d.join(LIB_NAME);
    if !lib.exists() {
        #[cfg(windows)]
        {
            let z = d.join("vosk.zip");
            get(LIB_URL, &z, "tanıma")?;
            let r = crate::downloader::tools::extract(&z, &d, &["*.dll"]);
            let _ = std::fs::remove_file(&z);
            r?;
        }
        #[cfg(not(windows))]
        return Err("yalnız Windows".into());
    }
    let model = d.join("model");
    if !is_model(&model) {
        let z = d.join("model.zip");
        get(MODEL_URL, &z, "Türkçe model")?;
        let tmp = d.join("acilan");
        let _ = std::fs::remove_dir_all(&tmp);
        let r = std::fs::File::open(&z)
            .map_err(|e| e.to_string())
            .and_then(|f| zip::ZipArchive::new(f).map_err(|e| e.to_string()))
            .and_then(|mut a| a.extract(&tmp).map_err(|e| e.to_string()));
        let _ = std::fs::remove_file(&z);
        r?;
        let inner = find_model(&tmp, 3).ok_or_else(|| {
            let _ = std::fs::remove_dir_all(&tmp);
            "Modelde beklenen dosyalar yok".to_string()
        })?;
        let _ = std::fs::remove_dir_all(&model);
        std::fs::rename(&inner, &model).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&tmp);
    }
    Ok((lib, model))
}

/// Vosk modeli klasörü mü: yeni düzen `am/final.mdl`, eski düzen (ör. small-tr-0.3) kökte `final.mdl`.
fn is_model(p: &Path) -> bool {
    p.join("am").join("final.mdl").exists() || p.join("final.mdl").exists()
}

/// Açılan arşivde model klasörünü arar (kökte ya da birkaç alt klasör içinde).
fn find_model(p: &Path, depth: u32) -> Option<PathBuf> {
    if is_model(p) {
        return Some(p.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    std::fs::read_dir(p)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|c| c.is_dir())
        .find_map(|c| find_model(&c, depth - 1))
}

/// Dinleme kipi: klip, hesap makinesi, çizim tahtası, özür sayacı ve kullanıcının kendi komutları.
#[derive(Clone, PartialEq, Default)]
pub struct Mode {
    pub clip: bool,
    pub calc: bool,
    pub draw: bool,
    pub ozur: bool,
    pub custom: Vec<Custom>,
}

impl Mode {
    fn any(&self) -> bool {
        self.clip || self.calc || self.draw || self.ozur || !self.custom.is_empty()
    }
}

/// Kullanıcının kendi sesli komutu: cümleyi duyunca bağlantıyı ya da programı açar
/// (ayar `dictation.voiceCommands`; açık/kapalı `dictation.voiceCustom`).
#[derive(Clone, PartialEq, serde::Deserialize)]
pub struct Custom {
    pub phrase: String,
    /// "url" ya da "app".
    pub kind: String,
    pub target: String,
    #[serde(default = "yes")]
    pub on: bool,
}

fn yes() -> bool {
    true
}

/// Komut cümlesini tanımanın biçimine getirir: Türkçe küçük harf, yalnız harf/rakam, tek boşluk.
pub fn normalize(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'İ' => 'i',
            'I' => 'ı',
            c if c.is_alphanumeric() => c.to_lowercase().next().unwrap_or(c),
            _ => ' ',
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Kayıtlı komutlardan dinlenecek olanlar: açık, en az iki kelime, hedefi dolu.
fn custom_commands(db: &crate::db::Db) -> Vec<Custom> {
    db.setting_json::<Vec<Custom>>("dictation.voiceCommands")
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c.on && !c.target.trim().is_empty())
        .map(|c| Custom {
            phrase: normalize(&c.phrase),
            ..c
        })
        .filter(|c| c.phrase.split(' ').count() >= 2)
        .take(30)
        .collect()
}

/// Sonuçta komut cümlelerinden biri duyulduysa (en uzun eşleşen) sırası. Dilbilgisinde cümlenin kelimeleri
/// ortalama en az `MIN_CONF` güvenle duyulmalı.
pub fn custom_hit(json: &str, phrases: &[&str], grammar: bool) -> Option<usize> {
    let v = serde_json::from_str::<serde_json::Value>(json).ok()?;
    let text = format!(" {} ", normalize(v["text"].as_str().unwrap_or("")));
    let (i, p) = phrases
        .iter()
        .enumerate()
        .filter(|(_, p)| text.contains(&format!(" {p} ")))
        .max_by_key(|(_, p)| p.len())?;
    if grammar {
        let words: Vec<&str> = p.split(' ').collect();
        let confs: Vec<f64> = v["result"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|w| words.contains(&w["word"].as_str().unwrap_or("")))
                    .filter_map(|w| w["conf"].as_f64())
                    .collect()
            })
            .unwrap_or_default();
        if !confs.is_empty() && confs.iter().sum::<f64>() / (confs.len() as f64) < MIN_CONF {
            return None;
        }
    }
    Some(i)
}

/// Kendi komutlarından biri "yarım" duyulduysa (Whisper'la doğrulanmaya değer aday): dilbilgisinde cümle
/// tam ama güven `MIN_CONF` altında (en az `ADAY_CONF`); serbest tanımada cümleye en az %60 benzeyen söz.
/// Sırası ve cümlenin ilk kelimesinin başladığı an (saniye; tanıyıcıya verilen sesin başından).
pub fn custom_near(json: &str, phrases: &[&str], grammar: bool) -> Option<(usize, f64)> {
    let v = serde_json::from_str::<serde_json::Value>(json).ok()?;
    let words = v["result"].as_array().cloned().unwrap_or_default();
    let text = normalize(v["text"].as_str().unwrap_or(""));
    if text.is_empty() {
        return None;
    }
    let start_of = |first: &str| {
        words
            .iter()
            .find(|w| w["word"].as_str() == Some(first))
            .or_else(|| words.first())
            .and_then(|w| w["start"].as_f64())
            .unwrap_or(0.0)
    };
    if grammar {
        let padded = format!(" {text} ");
        let (i, p) = phrases
            .iter()
            .enumerate()
            .filter(|(_, p)| padded.contains(&format!(" {p} ")))
            .max_by_key(|(_, p)| p.len())?;
        let ws: Vec<&str> = p.split(' ').collect();
        let confs: Vec<f64> = words
            .iter()
            .filter(|w| ws.contains(&w["word"].as_str().unwrap_or("")))
            .filter_map(|w| w["conf"].as_f64())
            .collect();
        let c = confs.iter().sum::<f64>() / confs.len().max(1) as f64;
        return (ADAY_CONF..MIN_CONF)
            .contains(&c)
            .then(|| (i, start_of(ws[0])));
    }
    let (i, oran) = phrases
        .iter()
        .enumerate()
        .map(|(i, p)| (i, en_iyi_benzerlik(&text, p)))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    (oran >= 0.6).then(|| (i, start_of(phrases[i].split(' ').next().unwrap_or(""))))
}

/// Whisper'ın yazdığı metinde komut cümlesi geçiyor mu (küçük yazım farklarına izinli: %80 benzerlik).
pub fn whisper_dogrular(metin: &str, phrase: &str) -> bool {
    let t = normalize(metin);
    format!(" {t} ").contains(&format!(" {phrase} ")) || en_iyi_benzerlik(&t, phrase) >= 0.8
}

/// Metnin, cümleyle aynı kelime sayısındaki parçalarından cümleye en çok benzeyeninin benzerliği (0..1).
fn en_iyi_benzerlik(text: &str, phrase: &str) -> f64 {
    let tw: Vec<&str> = text.split(' ').collect();
    let n = phrase.split(' ').count();
    (n.saturating_sub(1)..=n + 1)
        .filter(|&k| k > 0 && k <= tw.len())
        .flat_map(|k| tw.windows(k).map(|w| w.join(" ")).collect::<Vec<_>>())
        .map(|w| benzerlik(&w, phrase))
        .fold(0.0, f64::max)
}

/// Karakter düzeyinde benzerlik: 1 − düzenleme uzaklığı / uzun olanın uzunluğu.
fn benzerlik(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let n = a.len().max(b.len());
    if n == 0 {
        return 1.0;
    }
    let mut onceki: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut simdi = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            simdi[j + 1] = (onceki[j] + usize::from(ca != cb))
                .min(onceki[j + 1] + 1)
                .min(simdi[j] + 1);
        }
        onceki = simdi;
    }
    1.0 - onceki[b.len()] as f64 / n as f64
}

/// Komutun hedefini açar: bağlantı (yalnız http/https) ya da kullanıcının seçtiği program/dosya.
pub fn run_custom(kind: &str, target: &str) -> Result<(), String> {
    let t = target.trim();
    match kind {
        "url" => {
            let l = t.to_ascii_lowercase();
            if !(l.starts_with("https://") || l.starts_with("http://")) {
                return Err("Bağlantı http:// ya da https:// ile başlamalı".into());
            }
            tauri_plugin_opener::open_url(t, None::<&str>).map_err(|e| e.to_string())
        }
        "app" => {
            if !Path::new(t).exists() {
                return Err(format!("Bulunamadı: {t}"));
            }
            tauri_plugin_opener::open_path(t, None::<&str>).map_err(|e| e.to_string())
        }
        _ => Err("Bilinmeyen komut türü".into()),
    }
}

/// Hangi sesli komutlar dinlenmeli: (klip: sesli komut açık ve kayıt sürüyor, hesap makinesi, çizim tahtası,
/// Altın Salonu özür cezası).
fn wanted(app: &AppHandle) -> Mode {
    // FPS testinin "GMID uykuda" ölçümü: mikrofon da dinlenmez.
    if crate::uyku::durgun() {
        return Mode {
            clip: false,
            calc: false,
            draw: false,
            ozur: false,
            custom: Vec::new(),
        };
    }
    let clip = settings(app).voice && app.state::<Replay>().lock().child.is_some();
    let db = app.state::<crate::db::Db>();
    // "Oyunda en hafif": yalnız kullanıcının oyunda bilerek başlattığı özür dinlemesi sürer.
    let hafif = crate::oyunda::etkin();
    let on = |k: &str| !hafif && db.setting_json::<bool>(k).unwrap_or(false);
    Mode {
        clip,
        calc: on("dictation.voiceCalc"),
        draw: on("dictation.voiceDraw"),
        ozur: OZUR.load(std::sync::atomic::Ordering::Relaxed),
        custom: if on("dictation.voiceCustom") {
            custom_commands(&db)
        } else {
            Vec::new()
        },
    }
}

/// Dilbilgisi sonucunda "hesapla" güvenle duyulduysa ondan sonraki sözler (boş olabilir: duraksadı) ve
/// "hesapla"nın bittiği an (saniye; tanıyıcıya verilen sesin başından).
pub fn calc_hit(json: &str, grammar: bool) -> Option<(String, f64)> {
    let v = serde_json::from_str::<serde_json::Value>(json).ok()?;
    let words = v["result"].as_array()?;
    let at = words
        .iter()
        .position(|w| w["word"].as_str() == Some("hesapla"))?;
    if grammar && words[at]["conf"].as_f64().unwrap_or(1.0) < HESAPLA_CONF {
        return None;
    }
    let end = words[at]["end"].as_f64().unwrap_or(0.0);
    let rest = words[at + 1..]
        .iter()
        .filter_map(|w| w["word"].as_str())
        .filter(|w| *w != "[unk]")
        .collect::<Vec<_>>()
        .join(" ");
    Some((rest, end))
}

/// Son ~20 sn'nin sesi; Vosk'un zaman damgalarıyla geri sarıp "hesapla"dan sonrasını almak için.
struct History {
    buf: std::collections::VecDeque<i16>,
    /// Tanıyıcıya bugüne dek verilen örnek sayısı (Vosk'un zaman tabanı).
    fed: usize,
}

impl History {
    const MAX: usize = 16_000 * 20;
    fn push(&mut self, s: &[i16]) {
        self.buf.extend(s.iter().copied());
        self.fed += s.len();
        let over = self.buf.len().saturating_sub(Self::MAX);
        self.buf.drain(..over);
    }
    /// `from` (örnek) anından bugüne kadarki ses.
    fn since(&self, from: usize) -> Vec<i16> {
        let back = self.fed.saturating_sub(from).min(self.buf.len());
        self.buf
            .iter()
            .skip(self.buf.len() - back)
            .copied()
            .collect()
    }
}

/// Seste kaç saniyelik konuşma var (20 ms'lik parçalardan sesi belirgin olanlar).
fn voiced_secs(s: &[i16]) -> f64 {
    let loud = s
        .chunks(320)
        .filter(|c| {
            let e: f64 = c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / c.len().max(1) as f64;
            e.sqrt() > 700.0
        })
        .count();
    loud as f64 * 0.02
}

/// "hesapla"dan sonraki ses Whisper'la (sesle yazmanın modeli: hızlı konuşmayı da anlar) yazıya dökülür ve
/// hesaplanır; Whisper yoksa küçük modelin duyduğu söz kullanılır. Dinlemeyi bekletmemek için ayrı iş parçacığında.
fn solve(app: &AppHandle, audio: Vec<i16>, fallback: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        let heard = crate::dictation::hear_short(
            &app,
            &audio,
            // Örnek işlem yazma: Whisper belirsiz seste örneği kopyalıyordu ("bölü" → "+").
            "Hesapla. Artı, eksi, çarpı, bölü, yüzde, karekök, kaçtır.",
        );
        let text = match &heard {
            Ok(t) => t.clone(),
            Err(e) => {
                crate::log!(
                    "Sesli hesap: Whisper kullanılamadı ({e}), küçük modelin duyduğu kullanılıyor"
                );
                fallback.clone()
            }
        };
        let solved = crate::dictation::calc::command(&format!("hesapla {text}"))
            .or_else(|| crate::dictation::calc::command(&format!("hesapla {fallback}")));
        match solved {
            Some((expr, result)) => {
                crate::log!("Sesli hesap: {expr} = {result} (duyulan: {text})");
                crate::overlay::show_toast(&app, "calc", &format!("{expr} ="), result);
            }
            None => {
                crate::log!("Sesli hesap anlaşılmadı: {text}");
                let shown = if text.trim().is_empty() {
                    fallback
                } else {
                    text
                };
                crate::overlay::show_toast(
                    &app,
                    "calc",
                    "Anlaşılmadı",
                    format!("\u{201c}{}\u{201d} — tekrar dene", shown.trim()),
                );
            }
        }
    });
}

/// Küçük modelin emin olamadığı kendi komutunu Whisper'la (sesle yazmanın modeli) doğrular; doğruysa açar.
/// Whisper kurulu değilse sessizce vazgeçer (yalnız kayıt). Dinlemeyi bekletmemek için ayrı iş parçacığında.
fn whisperla_dogrula(app: &AppHandle, audio: Vec<i16>, c: Custom) {
    // Oyunda yalnız bir tahmin için ekran kartına model yüklenmez (oyun o an takılıyordu).
    if crate::panel::oyun_acik(app) && !app.state::<crate::dictation::Dictation>().engine.hazir() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        match crate::dictation::hear_short(&app, &audio, &format!("{}.", c.phrase)) {
            Ok(t) if whisper_dogrular(&t, &c.phrase) => {
                crate::log!(
                    "Kendi sesli komutu (Whisper doğruladı: {t}): \u{201c}{}\u{201d} \u{2192} {}",
                    c.phrase,
                    c.target
                );
                match run_custom(&c.kind, &c.target) {
                    Ok(()) => crate::overlay::show_toast(
                        &app,
                        "mic",
                        &format!("\u{201c}{}\u{201d}", c.phrase),
                        "Açılıyor\u{2026}",
                    ),
                    Err(e) => crate::overlay::show_toast(&app, "mic", "Komut açılamadı", e),
                }
            }
            Ok(t) => crate::log!(
                "Sesli komut adayı Whisper'da tutmadı: {t} (beklenen: {})",
                c.phrase
            ),
            Err(e) => crate::log!("Sesli komut adayı doğrulanamadı (Whisper: {e})"),
        }
    });
}

/// Arka planda: kayıt açıkken mikrofonu dinler.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("klip-sesli-komut".into())
        .spawn(move || loop {
            // Beklenmedik bir hata iş parçacığını sessizce öldürmesin: ekranda görünsün.
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&app)));
            if let Err(p) = r {
                let msg = p
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| p.downcast_ref::<String>().cloned())
                    .unwrap_or_default();
                crate::log!("Sesli klip komutu çöktü: {msg}");
                set(Some(format!(
                    "Sesli komut çöktü: {msg} (10 dk sonra yeniden denenecek)"
                )));
                std::thread::sleep(Duration::from_secs(600));
            }
        });
}

fn run(app: &AppHandle) {
    // Ses tanıma sürekli çalışır: işlemciyi oyundan arta kalan zamanda kullansın.
    crate::oncelik::is_parcacigini_dusur();
    let mut engine: Option<Engine> = None;
    let mut retry: Option<Instant> = None;
    loop {
        if !wanted(app).any() {
            set(crate::oyunda::etkin().then(|| "Oyun açık: dinlenmiyor (en hafif)".into()));
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        if retry.is_some_and(|t| Instant::now() < t) {
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        if engine.is_none() {
            set(Some("Sesli komut hazırlanıyor\u{2026}".into()));
            let ready = install(app).and_then(|(l, m)| {
                set(Some("Sesli komut: Türkçe model yükleniyor\u{2026}".into()));
                Engine::load(&l, &m)
            });
            match ready {
                Ok(e) => engine = Some(e),
                Err(e) => {
                    crate::log!("Sesli klip komutu hazırlanamadı: {e}");
                    set(Some(format!("Sesli komut hazırlanamadı: {e}")));
                    retry = Some(Instant::now() + Duration::from_secs(600));
                    continue;
                }
            }
        }
        if let Some(e) = &engine {
            if let Err(err) = listen(app, e) {
                set(Some(err));
                retry = Some(Instant::now() + Duration::from_secs(10));
            }
        }
    }
}

#[cfg(windows)]
fn listen(app: &AppHandle, e: &Engine) -> Result<(), String> {
    let mic = super::audio::Mic::open().ok_or("Mikrofon açılamadı")?;
    let mode = wanted(app);
    let Mode {
        clip,
        calc,
        draw,
        ozur,
        ..
    } = mode;
    let (mut rec, unknown) = e.recognizer(&mode)?;
    crate::log!(
        "Sesli komut dinliyor (klip: {clip}, hesap: {calc}, çizim: {draw}, özür: {ozur}, kendi komutları: {}, dilbilgisi: {})",
        mode.custom.len(),
        rec.grammar
    );
    let phrases: Vec<&str> = mode.custom.iter().map(|c| c.phrase.as_str()).collect();
    let mine = (!phrases.is_empty()).then(|| format!("{} kendi komutun", phrases.len()));
    let mut names: Vec<&str> = [
        (
            clip,
            "\u{201c}Bana haset getir, sana kaset getirdim\u{201d}",
        ),
        (calc, "\u{201c}hesapla \u{2026}\u{201d}"),
        (draw, "\u{201c}çizim tahtası\u{201d}"),
        (ozur, "\u{201c}özür dilerim\u{201d}"),
    ]
    .into_iter()
    .filter_map(|(on, n)| on.then_some(n))
    .collect();
    names.extend(mine.as_deref());
    let mut ready = format!("Dinliyor: {}", names.join(", "));
    if !unknown.is_empty() {
        ready += &format!(
            " \u{b7} Ses modelinin bilmediği kelime: {} (daha az isabetli serbest tanıma)",
            unknown.join(", ")
        );
    }
    let ready = ready.as_str();
    set(Some(ready.into()));
    // "hesapla" deyip duraksayınca işlem bir sonraki sözde gelir (o andan itibaren ses alınır).
    let mut armed: Option<(Instant, usize)> = None;
    let mut hist = History {
        buf: std::collections::VecDeque::new(),
        fed: 0,
    };
    let mut q = std::collections::VecDeque::new();
    let mut buf: Vec<i16> = Vec::new();
    let mut checked = Instant::now();
    // Aynı komut art arda iki kez açılmasın.
    let mut last_run: Option<(usize, Instant)> = None;
    // Son Whisper doğrulaması (art arda yığılmasın).
    let mut dogrulama: Option<Instant> = None;
    loop {
        std::thread::sleep(Duration::from_millis(50));
        if checked.elapsed() >= Duration::from_secs(1) {
            checked = Instant::now();
            if wanted(app) != mode {
                return Ok(());
            }
        }
        if !mic.read(&mut q) {
            return Err("Mikrofon koptu".into());
        }
        downsample(&mut q, &mut buf);
        if buf.len() >= 1600 {
            hist.push(&buf);
            if let Some(r) = rec.feed(&buf) {
                let ok = clip && heard(&r, rec.grammar);
                if ozur {
                    let n = ozur_say(&r, rec.grammar);
                    if n > 0 {
                        OZUR_SAYI.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
                    }
                }
                if let Some(i) = custom_hit(&r, &phrases, rec.grammar).filter(|i| {
                    !last_run.is_some_and(|(j, t)| j == *i && t.elapsed() < Duration::from_secs(4))
                }) {
                    last_run = Some((i, Instant::now()));
                    let c = &mode.custom[i];
                    crate::log!(
                        "Kendi sesli komutu: \u{201c}{}\u{201d} \u{2192} {}",
                        c.phrase,
                        c.target
                    );
                    match run_custom(&c.kind, &c.target) {
                        Ok(()) => crate::overlay::show_toast(
                            app,
                            "mic",
                            &format!("\u{201c}{}\u{201d}", c.phrase),
                            "Açılıyor\u{2026}",
                        ),
                        Err(e) => crate::overlay::show_toast(app, "mic", "Komut açılamadı", e),
                    }
                } else if let Some((i, start)) = custom_near(&r, &phrases, rec.grammar)
                    .filter(|_| dogrulama.map_or(true, |t| t.elapsed() > Duration::from_secs(3)))
                {
                    // Küçük model emin değil: cümlenin başından bu yana sesi Whisper'a sor.
                    dogrulama = Some(Instant::now());
                    let from = ((start - 0.3).max(0.0) * RATE as f64) as usize;
                    let c = mode.custom[i].clone();
                    whisperla_dogrula(app, hist.since(from), c);
                }
                if draw && draw_heard(&r, rec.grammar) {
                    crate::log!("Sesli komut: çizim tahtası açılıyor");
                    crate::window::open_draw(app);
                }
                if calc {
                    let text = said(&r).replace("[unk]", " ");
                    if let Some((rest, end)) = calc_hit(&r, rec.grammar) {
                        let from = (end * RATE as f64) as usize;
                        let audio = hist.since(from);
                        if rest.trim().is_empty() && voiced_secs(&audio) < 0.3 {
                            // "hesapla" deyip durdu: işlem sonraki sözde.
                            armed = Some((Instant::now(), from));
                        } else {
                            armed = None;
                            solve(app, audio, rest);
                        }
                    } else if let Some((_, from)) = armed
                        .filter(|(t, _)| t.elapsed() < Duration::from_secs(8))
                        .filter(|_| !text.trim().is_empty())
                    {
                        armed = None;
                        solve(app, hist.since(from), text.trim().to_string());
                    }
                }
                let text = said(&r);
                if !text.is_empty() {
                    crate::log!(
                        "Sesli komut duydu ({}): {r}",
                        if ok { "klip" } else { "eşleşmedi" }
                    );
                    set(Some(format!(
                        "{ready} \u{b7} Son duyduğum: \u{201c}{text}\u{201d}{}",
                        if ok { " \u{2192} klip alındı" } else { "" }
                    )));
                }
                if ok {
                    save_clip(app);
                }
            }
            buf.clear();
        }
    }
}

#[cfg(not(windows))]
fn listen(_app: &AppHandle, _e: &Engine) -> Result<(), String> {
    Err("yalnız Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phrase_is_recognized() {
        let w = |c: [f64; 6]| {
            let words: Vec<String> = WORDS
                .iter()
                .zip(c)
                .map(|(w, c)| format!(r#"{{"conf":{c},"word":"{w}"}}"#))
                .collect();
            format!(r#"{{"result":[{}],"text":"{PHRASE}"}}"#, words.join(","))
        };
        assert!(heard(&w([1.0, 0.6, 1.0, 0.9, 1.0, 0.95]), true));
        assert!(!heard(&w([0.5, 0.4, 0.6, 0.5, 0.9, 0.9]), true));
        // Yalnız "kaset getirdim" yetmez.
        assert!(!heard(r#"{"text":"[unk] kaset getirdim"}"#, true));
        assert!(!heard(r#"{"text":"[unk]"}"#, true));
        assert!(!heard(r#"{"text":""}"#, true));
        // Serbest tanıma: kökler yeter.
        assert!(heard(
            r#"{"text":"bana hasat getir sana kaseti getirdim"}"#,
            false
        ));
        assert!(!heard(r#"{"text":"kaset getirdim"}"#, false));
        assert!(!heard(r#"{"text":"sana kasa getirdim"}"#, false));
        assert!(!heard("bozuk", false));
        assert_eq!(said(r#"{"text":"[unk] kaset [unk]"}"#), "kaset");
        assert_eq!(said(r#"{"text":"[unk]"}"#), "");
    }

    #[test]
    fn kendi_komutlari() {
        assert_eq!(normalize("  YouTube'u   AÇ! "), "youtube u aç");
        assert_eq!(normalize("İnternet IŞIK"), "internet ışık");
        let p = ["müzik aç", "oyun müzik aç"];
        let j = |t: &str, c: f64| {
            let w: Vec<String> = t
                .split(' ')
                .map(|w| format!(r#"{{"word":"{w}","conf":{c}}}"#))
                .collect();
            format!(r#"{{"text":"{t}","result":[{}]}}"#, w.join(","))
        };
        assert_eq!(custom_hit(&j("müzik aç", 0.9), &p, true), Some(0));
        assert_eq!(custom_hit(&j("oyun müzik aç", 0.9), &p, true), Some(1));
        assert_eq!(custom_hit(&j("müzik aç", 0.4), &p, true), None);
        assert_eq!(
            custom_hit(r#"{"text":"şimdi müzik açsana"}"#, &p, false),
            None
        );
        assert_eq!(
            custom_hit(r#"{"text":"tamam müzik aç lütfen"}"#, &p, false),
            Some(0)
        );
        assert!(run_custom("url", "javascript:alert(1)").is_err());
        // Yarım duyulan: dilbilgisinde düşük güven, serbestte benzer söz → Whisper'a sorulacak aday.
        assert_eq!(
            custom_near(&j("müzik aç", 0.5), &p, true).map(|x| x.0),
            Some(0)
        );
        assert_eq!(custom_near(&j("müzik aç", 0.9), &p, true), None);
        assert_eq!(custom_near(&j("müzik aç", 0.2), &p, true), None);
        assert_eq!(
            custom_near(r#"{"text":"şimdi müzik açsana"}"#, &p, false).map(|x| x.0),
            Some(0)
        );
        assert_eq!(
            custom_near(r#"{"text":"bugün hava güzel"}"#, &p, false),
            None
        );
        assert!(whisper_dogrular("Müzik aç.", "müzik aç"));
        assert!(whisper_dogrular("tamam müzik açç lütfen", "müzik aç"));
        assert!(!whisper_dogrular("Bugün hava çok güzel.", "müzik aç"));
        assert!(run_custom("url", "file:///c:/x").is_err());
        assert!(run_custom("app", "/yok/boyle/bir/dosya.exe").is_err());
        assert!(run_custom("komut", "x").is_err());
    }

    #[test]
    fn ozur_sayilir() {
        let j = |c: f64| {
            format!(
                r#"{{"text":"özür dilerim özür dilerim","result":[{{"word":"özür","conf":1.0}},{{"word":"dilerim","conf":{c}}},{{"word":"özür","conf":0.9}},{{"word":"dilerim","conf":0.8}}]}}"#
            )
        };
        assert_eq!(ozur_say(&j(0.9), true), 2);
        assert_eq!(ozur_say(&j(0.3), true), 1);
        assert_eq!(ozur_say(r#"{"text":"özür dilerim"}"#, false), 1);
        assert_eq!(ozur_say(r#"{"text":"[unk]","result":[]}"#, true), 0);
        assert_eq!(ozur_say("bozuk", true), 0);
    }

    #[test]
    fn draw_phrase_is_heard() {
        let j = |c: f64| {
            format!(
                r#"{{"text":"çizim tahtası","result":[{{"word":"çizim","conf":{c}}},{{"word":"tahtası","conf":{c}}}]}}"#
            )
        };
        assert!(draw_heard(&j(0.9), true));
        assert!(!draw_heard(&j(0.5), true));
        assert!(!draw_heard(
            r#"{"text":"tahta","result":[{"word":"tahta","conf":1.0}]}"#,
            true
        ));
        assert!(draw_heard(r#"{"text":"bir çizim tahtası açsana"}"#, false));
    }

    #[test]
    fn calc_words_follow_hesapla() {
        let j = |c: f64| {
            format!(
                r#"{{"text":"şey hesapla yirmi artı yirmi","result":[{{"word":"şey","conf":1.0}},{{"word":"hesapla","conf":{c}}},{{"word":"yirmi","conf":1.0}},{{"word":"artı","conf":1.0}},{{"word":"yirmi","conf":1.0}}]}}"#
            )
        };
        let rest = |j: &str, g: bool| calc_hit(j, g).map(|(r, _)| r);
        assert_eq!(rest(&j(0.95), true).as_deref(), Some("yirmi artı yirmi"));
        assert_eq!(rest(&j(0.4), true), None);
        assert_eq!(rest(&j(0.4), false).as_deref(), Some("yirmi artı yirmi"));
        let none = r#"{"text":"merhaba","result":[{"word":"merhaba","conf":1.0}]}"#;
        assert_eq!(rest(none, true), None);
    }

    #[test]
    fn history_rewinds_by_vosk_time() {
        let mut h = History {
            buf: Default::default(),
            fed: 0,
        };
        h.push(&[1; 16_000]);
        h.push(&[2; 8_000]);
        assert_eq!(h.since(16_000), vec![2; 8_000]);
        assert_eq!(h.since(0).len(), 24_000);
    }

    #[test]
    fn both_model_layouts_are_found() {
        let root = std::env::temp_dir().join(format!("gmid-vosk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let old = root.join("eski").join("vosk-model-small-tr-0.3");
        let new = root.join("yeni").join("vosk-model").join("am");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(old.join("final.mdl"), b"").unwrap();
        std::fs::write(new.join("final.mdl"), b"").unwrap();
        assert_eq!(find_model(&root.join("eski"), 3), Some(old));
        assert_eq!(
            find_model(&root.join("yeni"), 3),
            Some(root.join("yeni").join("vosk-model"))
        );
        assert_eq!(find_model(&root.join("yok"), 3), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn stereo_48k_becomes_mono_16k() {
        let mut q: std::collections::VecDeque<i16> = [6, 6, 0, 0, 0, 0, 9].into_iter().collect();
        let mut out = Vec::new();
        downsample(&mut q, &mut out);
        assert_eq!(out, vec![2]);
        assert_eq!(q.len(), 1);
    }

    /// `VOSK_LIB=/yol/libvosk.so cargo test vosk_loads -- --ignored`: kütüphane yüklenir, model yoksa hata.
    #[test]
    #[ignore]
    fn vosk_loads() {
        let lib = std::env::var("VOSK_LIB").expect("VOSK_LIB");
        let r = Engine::load(Path::new(&lib), Path::new("/yok/model"));
        assert_eq!(r.err().as_deref(), Some("Ses modeli açılamadı"));
    }
}
