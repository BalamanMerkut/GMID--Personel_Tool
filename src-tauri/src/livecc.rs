// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Anlık altyazı çevirisi için video sesinden yazı (eklenti istemi). Video indirilmez: yt-dlp yalnız sesi
//! boruya akıtır, FFmpeg çözer, oynatma yerinden başlayarak parça parça Whisper'a (sesle yazmanın
//! ayarlarıyla) verilir; noktalamalı, zamanlı satırlar çıkar. Eklenti satırları çevirip videonun altında gösterir.
//! İlk parça kısa (ilk yazı çabuk gelsin), ikincisi 15, sonrakiler 30 sn; oynatmanın en çok 90 sn ilerisine gidilir.
//! Sarınca yeni yerden devam edilir. Eklenti 45 sn sormazsa iş biter; sonra sorarsa "gone" alır ve yeniden başlatır:
//! aynı videoda yazılmış satırlar korunur, kaldığı yerden sürer. Ses akışı yarıda koparsa kendiliğinden yeniden
//! bağlanılır; Whisper o an başka işteyse (dikte, sesli komut) parça yeniden denenir.

use serde::Serialize;
use serde_json::{json, Value};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const FIRST_MS: u64 = 8_000;
const SECOND_MS: u64 = 15_000;
const CHUNK_MS: u64 = 30_000;
const AHEAD_MS: u64 = 90_000;
const IDLE: Duration = Duration::from_secs(45);
/// Kopan ses akışı ve yazılamayan parça için peş peşe en çok bu kadar deneme.
const TRIES: u32 = 5;

#[derive(Serialize, Clone)]
struct Seg {
    s: u64,
    e: u64,
    t: String,
}

#[derive(Default)]
struct State {
    segs: Vec<Seg>,
    covered: Vec<(u64, u64)>,
    status: &'static str,
    error: Option<String>,
    lang: String,
    /// Ses hazır, sıra yazıya dökmede.
    ses: bool,
}

struct Session {
    id: String,
    url: String,
    title: String,
    duration_ms: Option<u64>,
    /// Eklentinin verdiği youtube.com çerezleri (Netscape): yaş sınırlı videonun sesi için.
    cookies: String,
    /// Altyazının açıldığı yer (videonun ilk 5 sn'si ise baş). Ses hazırlanırken video ilerlese de buradan başlanır.
    origin: u64,
    want: AtomicU64,
    seen: Mutex<Instant>,
    /// Altyazının istendiği an (şeritte kaç saniyedir beklendiği yazar).
    basla: Instant,
    stop: AtomicBool,
    state: Mutex<State>,
}

#[derive(Default)]
pub struct LiveCc {
    cur: Mutex<Option<Arc<Session>>>,
}

impl LiveCc {
    pub fn start(
        &self,
        app: &AppHandle,
        url: &str,
        at_ms: u64,
        title: &str,
        duration_ms: Option<u64>,
        cookies: &str,
    ) -> String {
        istek_geldi();
        let mut cur = self.cur.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = cur.as_ref() {
            // Hata vermiş oturum yeniden denenince gerçekten yeniden başlar (eskiden aynı hatayı döndürüp duruyordu).
            let failed = s.state.lock().unwrap_or_else(|e| e.into_inner()).status == "error";
            if s.url == url && !s.stop.load(Ordering::SeqCst) && !failed {
                s.want.store(at_ms, Ordering::SeqCst);
                *s.seen.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
                return s.id.clone();
            }
            s.stop.store(true, Ordering::SeqCst);
        }
        // Aynı video yeniden başlıyorsa (sekme uyudu, bağlantı koptu…) yazılmış yerler korunur.
        let old = cur
            .as_ref()
            .filter(|s| s.url == url)
            .map(|s| {
                let st = s.state.lock().unwrap_or_else(|e| e.into_inner());
                (st.segs.clone(), st.covered.clone(), st.lang.clone())
            })
            .unwrap_or_default();
        let s = Arc::new(Session {
            id: crate::util::new_id(),
            url: url.to_string(),
            title: title.to_string(),
            duration_ms,
            cookies: cookies.to_string(),
            origin: if at_ms < 5_000 { 0 } else { at_ms },
            want: AtomicU64::new(at_ms),
            seen: Mutex::new(Instant::now()),
            basla: Instant::now(),
            stop: AtomicBool::new(false),
            state: Mutex::new(State {
                status: if old.1.is_empty() { "loading" } else { "ready" },
                segs: old.0,
                covered: old.1,
                lang: old.2,
                error: None,
                ses: false,
            }),
        });
        *cur = Some(s.clone());
        let id = s.id.clone();
        let app = app.clone();
        std::thread::spawn(move || run(&app, &s));
        id
    }

    /// `yazici`: Whisper bellekte hazır mı.
    pub fn poll(&self, id: &str, at_ms: u64, since: usize, yazici: bool) -> Value {
        let cur = self.cur.lock().unwrap_or_else(|e| e.into_inner());
        // Durmuş oturum (eklenti uzun süre sormadı: sekme arkada kaldı, bilgisayar uyudu…) artık yazmıyor;
        // "gone" alan eklenti yeniden başlatır. Hata durumunda hata gösterilsin diye oturum verilir.
        let Some(s) = cur.as_ref().filter(|s| {
            s.id == id
                && (!s.stop.load(Ordering::SeqCst)
                    || s.state.lock().unwrap_or_else(|e| e.into_inner()).status == "error")
        }) else {
            return json!({ "status": "gone" });
        };
        istek_geldi();
        s.want.store(at_ms, Ordering::SeqCst);
        *s.seen.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
        let st = s.state.lock().unwrap_or_else(|e| e.into_inner());
        json!({
            "status": st.status,
            "stage": asama(st.ses, yazici),
            "waited": s.basla.elapsed().as_secs(),
            "error": st.error,
            "lang": st.lang,
            "segs": st.segs.get(since.min(st.segs.len())..).unwrap_or_default(),
            "covered": st.covered,
        })
    }

    pub fn stop(&self, id: &str) {
        let cur = self.cur.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = cur.as_ref().filter(|s| s.id == id) {
            s.stop.store(true, Ordering::SeqCst);
            *SON_ISTEK.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }
}

/// Şeritte gösterilen aşama: neyin beklendiği belli olsun.
fn asama(ses: bool, yazici: bool) -> &'static str {
    match (ses, yazici) {
        (false, _) => "Videonun sesi alınıyor",
        (true, false) => "Yazıya dökme modeli yükleniyor",
        (true, true) => "Altyazı yazılıyor",
    }
}

/// Whisper'ın duyduğu dil adı ("german") → eklentinin baktığı kısa kod ("de"); video çeviri diliyle
/// aynı dildeyse eklenti şerit göstermez. Zaten kısa kodsa olduğu gibi kalır.
fn lang_code(name: &str) -> String {
    let n = name.trim().to_lowercase();
    let code = match n.as_str() {
        "turkish" => "tr",
        "english" => "en",
        "german" => "de",
        "french" => "fr",
        "spanish" => "es",
        "italian" => "it",
        "portuguese" => "pt",
        "dutch" => "nl",
        "polish" => "pl",
        "russian" => "ru",
        "ukrainian" => "uk",
        "azerbaijani" => "az",
        "arabic" => "ar",
        "persian" => "fa",
        "japanese" => "ja",
        "korean" => "ko",
        "chinese" => "zh",
        "hindi" => "hi",
        "swedish" => "sv",
        "greek" => "el",
        _ => return n,
    };
    code.to_string()
}

/// Parçayı yazmak, parçanın kendi süresinin çoğunu alıyorsa altyazı videoya yetişemez.
fn yetisemiyor(gecen: Duration, parca_ms: u64) -> bool {
    gecen.as_millis() as u64 > parca_ms * 7 / 10
}

/// Ses akışı videonun sonuna varmadan mı bitti? (Süre bilinmiyorsa yalnız hiç ses gelmediyse.)
fn cut_short(done: bool, avail_ms: u64, duration_ms: Option<u64>) -> bool {
    done && avail_ms + 5_000 < duration_ms.unwrap_or(6_000)
}

/// Durdurulmadıysa bekler; durdurulduysa `false`.
fn nap(s: &Session, d: Duration) -> bool {
    let end = Instant::now() + d;
    while Instant::now() < end {
        if s.stop.load(Ordering::SeqCst) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

/// Sıradaki parçanın başı. Henüz hiçbir şey yazılmadıysa altyazının açıldığı yer (ses hazırlanırken video
/// birkaç saniye ilerlemiş olabilir; baş atlanmasın), izleyici oradan çok uzağa sarmadıysa.
fn pick_from(covered: &[(u64, u64)], want: u64, origin: u64) -> u64 {
    if covered.is_empty() && want.saturating_sub(origin) < 20_000 {
        return origin.min(want);
    }
    next_gap(covered, want.saturating_sub(1_000))
}

/// `from`dan sonra başlayan ilk işlenmiş aralığın başı: parça oraya kadar kesilir, yazılmış yer yeniden yazılmaz.
fn next_start(covered: &[(u64, u64)], from: u64) -> Option<u64> {
    covered.iter().map(|(a, _)| *a).filter(|a| *a > from).min()
}

/// `at` bir işlenmiş aralığın içindeyse o aralığın sonu (zincirleme), değilse kendisi.
fn next_gap(covered: &[(u64, u64)], mut at: u64) -> u64 {
    loop {
        match covered.iter().find(|(a, b)| *a <= at + 500 && at < *b) {
            Some((_, b)) => at = *b,
            None => return at,
        }
    }
}

fn add_range(covered: &mut Vec<(u64, u64)>, a: u64, b: u64) {
    covered.push((a, b));
    covered.sort_unstable();
    let mut out: Vec<(u64, u64)> = Vec::new();
    for (a, b) in covered.drain(..) {
        match out.last_mut() {
            Some(l) if a <= l.1 + 500 => l.1 = l.1.max(b),
            _ => out.push((a, b)),
        }
    }
    *covered = out;
}

/// Satırlar cümle sınırından yeniden bölünür: Whisper bir sonraki cümlenin ilk sözcüğünü önceki satırın
/// sonuna koyabiliyor ("... burada. Şimdi"). Satır içi süre yazı uzunluğuna göre paylaştırılır; nokta
/// ile bitmeyen parça hemen ardından gelen parçayla birleşir.
fn resplit(segs: Vec<Seg>) -> Vec<Seg> {
    let mut pieces: Vec<Seg> = Vec::new();
    for g in segs {
        let chars: Vec<char> = g.t.chars().collect();
        let total = chars.len().max(1) as f64;
        let span = g.e.saturating_sub(g.s) as f64;
        let mut start = 0;
        for i in 0..chars.len() {
            let boundary = matches!(chars[i], '.' | '?' | '!' | '…')
                && chars.get(i + 1).is_some_and(|c| c.is_whitespace());
            if boundary || i + 1 == chars.len() {
                let text: String = chars[start..=i].iter().collect();
                let text = text.trim().to_string();
                if text.chars().any(char::is_alphanumeric) {
                    pieces.push(Seg {
                        s: g.s + (span * start as f64 / total) as u64,
                        e: g.s + (span * (i + 1) as f64 / total) as u64,
                        t: text,
                    });
                }
                start = i + 1;
            }
        }
    }
    let mut out: Vec<Seg> = Vec::new();
    for p in pieces {
        if let Some(l) = out.last_mut() {
            let open = !l.t.ends_with(['.', '?', '!', '…']);
            if open && p.s.saturating_sub(l.e) < 1_500 && l.t.len() + p.t.len() < 140 {
                l.t = format!("{} {}", l.t, p.t);
                l.e = p.e;
                continue;
            }
        }
        out.push(p);
    }
    out
}

/// Şu an bir videonun altyazısı yazılıyor mu? Sesli komutlar bu sırada ekran kartındaki modele girmez: altyazı
/// onu bekler, komutun ipucu da altyazıya karışabilir.
static SON_ISTEK: Mutex<Option<Instant>> = Mutex::new(None);

pub fn etkin() -> bool {
    SON_ISTEK
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some_and(|t| t.elapsed() < Duration::from_secs(10))
}

fn istek_geldi() {
    *SON_ISTEK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
}

/// Whisper'a adlar doğru yazılsın diye videonun başlığı ipucu verilir; müzikte ve anlaşılmayan seste onu konuşma
/// sanıp yazabiliyor. Satırın sözcüklerinin çoğu başlıktan geliyor ve başlığın çoğunu kapsıyorsa şüphelidir.
fn baslik_yankisi(satir: &str, baslik: &str) -> bool {
    let sozler = |s: &str| -> Vec<String> {
        s.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.chars().count() > 1)
            .map(str::to_string)
            .collect()
    };
    let (s, b) = (sozler(satir), sozler(baslik));
    if s.len() < 3 || b.len() < 3 {
        return false;
    }
    let ortak = |a: &[String], b: &[String]| {
        a.iter().filter(|w| b.contains(w)).count() as f64 / a.len() as f64
    };
    ortak(&s, &b) >= 0.6 && ortak(&b, &s) >= 0.5
}

/// Başlık bir kez, birkaç saniyede söylenebilir; yinelenen ya da ekranda uzun kalan satır uydurmadır.
fn yanki_uydurma(sn: f64, once_vardi: bool) -> bool {
    once_vardi || sn > 10.0
}

/// Müzik ve sessizlikte Whisper'ın uydurduğu satırlar.
fn noise(t: &str) -> bool {
    let t = t.trim();
    let bracket =
        (t.starts_with('[') && t.ends_with(']')) || (t.starts_with('(') && t.ends_with(')'));
    bracket || t.chars().all(|c| !c.is_alphanumeric())
}

/// Şarkı sözlerindeki nota işaretleri ve araya giren "[Müzik]", "(alkış)" gibi notlar atılır.
fn tidy_line(t: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    // Sözcüğün içindeki yıldız (Whisper'ın "f***", "sh*t" yazımı) korunur; "*gülüyor*" gibi süs yıldızı atılır.
    let mut marker = false;
    for c in t.chars() {
        match c {
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' if depth > 0 => depth -= 1,
            '*' if depth == 0
                && !marker
                && out
                    .chars()
                    .last()
                    .is_some_and(|p| p.is_alphanumeric() || p == '*') =>
            {
                out.push('*')
            }
            '*' => {
                marker = !out.chars().last().is_some_and(char::is_alphanumeric);
                out.push(' ');
            }
            '♪' | '♫' => out.push(' '),
            _ if depth == 0 => {
                if c.is_whitespace() {
                    marker = false;
                }
                out.push(c)
            }
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Videonun sesi diske yazılmaz: yt-dlp sesi boruya akıtır (YouTube doğrudan adrese FFmpeg ile gidilince
/// 403 veriyor; yt-dlp'nin indiricisi kabul görüyor), FFmpeg çözüp 16 kHz ham örnek verir, okuyucu iş
/// parçacığı örnekleri belleğe ekler. Böylece uzun videoda da ilk saniyeler hemen hazırdır; video
/// değişince ya da iş bitince iki süreç kapanır, geride dosya kalmaz. İşlenmiş baştaki ses bellekten atılır.
struct Source {
    duration_ms: Option<u64>,
    /// (atılan örnek sayısı, kalan örnekler)
    pcm: Arc<Mutex<(usize, Vec<i16>)>>,
    done: Arc<AtomicBool>,
    err: Arc<Mutex<String>>,
    yt: std::process::Child,
    ff: std::process::Child,
}

impl Drop for Source {
    fn drop(&mut self) {
        for c in [&mut self.yt, &mut self.ff] {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Source {
    /// Okunabilecek son an (ms) ve akışın bitip bitmediği.
    fn available(&self) -> (u64, bool) {
        let p = self.pcm.lock().unwrap_or_else(|e| e.into_inner());
        (
            ((p.0 + p.1.len()) / 16) as u64,
            self.done.load(Ordering::SeqCst),
        )
    }

    fn error(&self) -> String {
        let e = self.err.lock().unwrap_or_else(|e| e.into_inner());
        e.lines()
            .rev()
            .find(|l| l.contains("ERROR"))
            .unwrap_or("Videonun sesi alınamadı")
            .to_string()
    }

    fn cut(&self, from_ms: u64, len_ms: u64) -> Vec<u8> {
        let p = self.pcm.lock().unwrap_or_else(|e| e.into_inner());
        let a = (from_ms as usize * 16).saturating_sub(p.0).min(p.1.len());
        let b = ((from_ms + len_ms) as usize * 16)
            .saturating_sub(p.0)
            .clamp(a, p.1.len());
        crate::dictation::to_wav(&p.1[a..b])
    }

    /// `upto_ms` öncesi artık gerekmiyor (baştan buraya kadar işlendi).
    fn forget(&self, upto_ms: u64) {
        let mut p = self.pcm.lock().unwrap_or_else(|e| e.into_inner());
        let n = (upto_ms as usize * 16).saturating_sub(p.0).min(p.1.len());
        if n > 16_000 * 60 {
            p.1.drain(..n);
            p.0 += n;
        }
    }
}

/// Oturum bitince çerez dosyası silinir.
struct JarGuard(Option<std::path::PathBuf>);
impl Drop for JarGuard {
    fn drop(&mut self) {
        if let Some(p) = &self.0 {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// yt-dlp hatasının anlaşılır hâli.
fn friendly(e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("confirm your age") || l.contains("age-restricted") || l.contains("inappropriate")
    {
        "Yaş sınırlı video: Chrome'da YouTube hesabına giriş yapmış olman gerekiyor".into()
    } else if l.contains("sign in to confirm you") && l.contains("bot") {
        "YouTube bot denetimi istedi: Chrome'da YouTube hesabına giriş yapıp sayfayı yenile".into()
    } else if l.contains("private video") || l.contains("unavailable") {
        "Video kullanılamıyor (gizli ya da kaldırılmış)".into()
    } else {
        e.to_string()
    }
}

fn ffmpeg_cmd(root: &std::path::Path) -> std::process::Command {
    let ff = crate::downloader::tools::ffmpeg_dir(root)
        .map(|d| {
            d.join(if cfg!(windows) {
                "ffmpeg.exe"
            } else {
                "ffmpeg"
            })
        })
        .unwrap_or_else(|| "ffmpeg".into());
    let mut cmd = std::process::Command::new(ff);
    crate::util::hide_console(&mut cmd);
    cmd
}

/// Eski sürümlerin geçici ses dosyaları (artık dosya yazılmıyor) silinir.
fn clean_old(root: &std::path::Path) {
    let dir = crate::downloader::tools::dir(root).join("tmp");
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with("anlik-") {
            let _ = std::fs::remove_file(e.path());
        }
    }
    // Uygulama kapanırken kalmış canlı altyazı çerez dosyaları.
    for e in std::fs::read_dir(crate::downloader::tools::dir(root))
        .into_iter()
        .flatten()
        .flatten()
    {
        if e.file_name().to_string_lossy().starts_with("cerez-cc-") {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

fn fetch(
    root: &std::path::Path,
    page: &str,
    duration_ms: Option<u64>,
    cookies: Option<&std::path::Path>,
) -> Result<Source, String> {
    use std::io::Read;
    let mut yt = crate::downloader::tools::ytdlp(root);
    if let Some(c) = cookies {
        yt.arg("--cookies").arg(c);
    }
    yt.args([
        "-f",
        "bestaudio[ext=webm]/bestaudio/best",
        "--no-playlist",
        "--no-progress",
        "--no-warnings",
        "--no-part",
        "-o",
        "-",
    ])
    .arg(page)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let mut yt = yt
        .spawn()
        .map_err(|e| format!("yt-dlp başlatılamadı: {e}"))?;
    let audio = yt.stdout.take().ok_or("yt-dlp çıkışı yok")?;
    let mut ff = ffmpeg_cmd(root);
    ff.args(["-nostdin", "-loglevel", "error", "-i", "pipe:0"])
        // Ham örnekler; WAV başlığını parça başına kendimiz yazarız.
        .args(["-vn", "-ac", "1", "-ar", "16000", "-f", "s16le", "pipe:1"])
        .stdin(Stdio::from(audio))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut ff = match ff.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = yt.kill();
            let _ = yt.wait();
            return Err(format!("FFmpeg başlatılamadı: {e}"));
        }
    };
    let err = Arc::new(Mutex::new(String::new()));
    for pipe in [
        yt.stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
        ff.stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let err = err.clone();
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = std::io::BufReader::new(pipe).read_to_string(&mut text);
            err.lock()
                .unwrap_or_else(|e| e.into_inner())
                .push_str(&text);
        });
    }
    let pcm = Arc::new(Mutex::new((0usize, Vec::new())));
    let done = Arc::new(AtomicBool::new(false));
    let mut out = ff.stdout.take().ok_or("FFmpeg çıkışı yok")?;
    {
        let (pcm, done) = (pcm.clone(), done.clone());
        std::thread::spawn(move || {
            let mut buf = vec![0u8; 64 * 1024];
            let mut odd: Option<u8> = None;
            loop {
                let n = match out.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                let mut bytes: Vec<u8> = odd.take().into_iter().collect();
                bytes.extend_from_slice(&buf[..n]);
                if bytes.len() % 2 == 1 {
                    odd = bytes.pop();
                }
                let mut p = pcm.lock().unwrap_or_else(|e| e.into_inner());
                p.1.extend(
                    bytes
                        .chunks_exact(2)
                        .map(|b| i16::from_le_bytes([b[0], b[1]])),
                );
            }
            done.store(true, Ordering::SeqCst);
        });
    }
    Ok(Source {
        duration_ms,
        pcm,
        done,
        err,
        yt,
        ff,
    })
}

fn run(app: &AppHandle, s: &Session) {
    let root = app.state::<crate::paths::DataDir>().root().to_path_buf();
    let fail = |e: String| {
        crate::log!("Anlık çeviri: {e}");
        let mut st = s.state.lock().unwrap_or_else(|e| e.into_inner());
        st.status = "error";
        st.error = Some(e);
    };
    // Whisper sunucusu boşta kapanmış olabilir: ses adresi aranırken ısınsın.
    {
        let app = app.clone();
        std::thread::spawn(move || {
            let _ = crate::dictation::hear_timed(
                &app,
                &crate::dictation::to_wav(&[0i16; 8_000]),
                "en",
                "",
                false,
            );
        });
    }
    clean_old(&root);
    let started = Instant::now();
    // Çerez dosyası yalnız yt-dlp açılırken gerekir; oturum bitince (ya da hemen sonra) silinir.
    let jar = (!s.cookies.trim().is_empty())
        .then(|| crate::downloader::tools::dir(&root).join(format!("cerez-cc-{}.txt", s.id)))
        .filter(|p| std::fs::write(p, &s.cookies).is_ok());
    let src = fetch(&root, &s.url, s.duration_ms, jar.as_deref());
    let mut src = match src {
        Ok(v) => v,
        Err(e) => {
            if let Some(p) = &jar {
                let _ = std::fs::remove_file(p);
            }
            return fail(e);
        }
    };
    let jar = JarGuard(jar);
    let mut last_avail = (0u64, Instant::now());
    let mut lang = {
        let st = s.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.lang.is_empty() {
            String::from("auto")
        } else {
            st.lang.clone()
        }
    };
    // Akışın yeniden bağlanma ve parçanın yeniden yazılma sayısı; parça yazılınca sıfırlanır.
    let (mut reconnects, mut failures) = (0, 0);
    let mut first = true;
    let mut prev_len = 0;
    // Başlık altyazıya sızdıysa bu videoda bir daha ipucu verilmez.
    let mut ipucu = s.title.as_str();
    // Yazmak videodan yavaş kalıyorsa (ekran kartı yok) en hızlı modele geçilir.
    let mut hizli = false;
    while !s.stop.load(Ordering::SeqCst) {
        if s.seen.lock().unwrap_or_else(|e| e.into_inner()).elapsed() > IDLE {
            break;
        }
        let want = s.want.load(Ordering::SeqCst);
        let (avail, done) = src.available();
        if cut_short(done, avail, src.duration_ms) && reconnects < TRIES {
            let why = src.error();
            let final_word = friendly(&why) != why;
            // Yaş sınırı, gizli video: yeniden denemek değiştirmez.
            if avail >= 1_000 || !final_word {
                reconnects += 1;
                crate::log!(
                    "Anlık çeviri: ses {} sn'de kesildi, yeniden bağlanılıyor ({reconnects}): {why}",
                    avail / 1000
                );
                if !nap(s, Duration::from_secs(2 * u64::from(reconnects))) {
                    break;
                }
                match fetch(&root, &s.url, s.duration_ms, jar.0.as_deref()) {
                    Ok(v) => src = v,
                    Err(e) => return fail(e),
                }
                last_avail = (0, Instant::now());
                continue;
            }
        }
        if avail >= 1_000 && cut_short(done, avail, src.duration_ms) && want + 5_000 > avail {
            return fail("Videonun sesi yarıda kesildi".into());
        }
        if done && avail < 1_000 {
            return fail(friendly(&src.error()));
        }
        // Ses hiç akmıyorsa (YouTube yanıt vermiyor) sonsuza dek "hazırlanıyor" denmez.
        if avail != last_avail.0 {
            last_avail = (avail, Instant::now());
        } else if avail < 1_000 && last_avail.1.elapsed() > Duration::from_secs(45) {
            return fail(format!(
                "Videonun sesi alınamadı (YouTube yanıt vermiyor). {}",
                friendly(&src.error())
            ));
        }
        let (from, fresh) = {
            let st = s.state.lock().unwrap_or_else(|e| e.into_inner());
            let from = pick_from(&st.covered, want, s.origin);
            // Sarıldıysa (işlenmiş bir yerin devamı değilse) yine kısa parçayla başlanır.
            let fresh = !st.covered.iter().any(|(_, b)| b.abs_diff(from) <= 1_000);
            (from, fresh)
        };
        let end = match (done, src.duration_ms) {
            (true, _) => avail,
            (false, Some(d)) => d,
            (false, None) => u64::MAX,
        };
        // Geri sarınca boşluk yalnız bir sonraki yazılmış yere kadar doldurulur.
        let ahead = next_start(
            &s.state.lock().unwrap_or_else(|e| e.into_inner()).covered,
            from,
        );
        let end = ahead.map_or(end, |a| a.min(end));
        if ahead.is_some_and(|a| a == end) && end.saturating_sub(from) < 1_500 {
            // Yazılacak kadar ses yok (bir iki sözcük): aralık işlenmiş sayılır, bitişik yerler birleşir.
            let mut st = s.state.lock().unwrap_or_else(|e| e.into_inner());
            add_range(&mut st.covered, from, end);
            continue;
        }
        if from >= end || from > want + AHEAD_MS {
            std::thread::sleep(Duration::from_millis(300));
            continue;
        }
        // İlk parça kısa (ilk yazı çabuk gelsin), ikincisi orta, sonrakiler uzun.
        let len = if fresh {
            FIRST_MS
        } else if prev_len <= FIRST_MS {
            SECOND_MS
        } else {
            CHUNK_MS
        }
        .min(end - from);
        // Ses henüz o noktaya akmadıysa bekle (akış oynatmadan çok hızlı; ileri sarınca kısa bir bekleme olur).
        if !done && avail < from + len {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        let wav = src.cut(from, len);
        s.state.lock().unwrap_or_else(|e| e.into_inner()).ses = true;
        if first {
            crate::log!(
                "Anlık çeviri: ilk ses {:.1} sn'de hazır",
                started.elapsed().as_secs_f64()
            );
        }
        let t0 = Instant::now();
        let (heard_lang, segs) = match crate::dictation::hear_timed(app, &wav, &lang, ipucu, hizli) {
            Ok(v) => v,
            Err(e) if e == "WHISPER_MISSING" => {
                return fail(
                    "Sesle yazma (Whisper) kurulu değil: GMID → Ayarlar → Ses ve mikrofon → Sesle yazma".into(),
                )
            }
            Err(e) => {
                failures += 1;
                crate::log!("Anlık çeviri: parça yazılamadı ({failures}): {e}");
                if failures >= TRIES {
                    return fail(e);
                }
                if !nap(s, Duration::from_secs(2)) {
                    break;
                }
                continue;
            }
        };
        (reconnects, failures) = (0, 0);
        if !ipucu.is_empty() && segs.iter().any(|(_, _, t)| baslik_yankisi(t, ipucu)) {
            // Gerçekten söylendiyse ipucusuz da aynısı yazılır.
            crate::log!("Anlık çeviri: başlık altyazıya karıştı, parça ipucusuz yeniden yazılıyor");
            ipucu = "";
            continue;
        }
        // İlk parça model yüklemesini de içerebilir, sayılmaz.
        if !first && !hizli && yetisemiyor(t0.elapsed(), len) {
            crate::log!("Anlık çeviri: yazmak videodan yavaş, en hızlı modele geçiliyor");
            hizli = true;
            crate::dictation::hizli_model(app);
        }
        if first {
            crate::log!(
                "Anlık çeviri: ilk parça {:.1} sn'de yazıldı (dil: {heard_lang})",
                t0.elapsed().as_secs_f64()
            );
        }
        if lang == "auto" && !heard_lang.is_empty() {
            // Sunucu dili tam adıyla verebiliyor ("english", "turkish"): eklenti kısa kodla bakar.
            lang = lang_code(&heard_lang);
        }
        // İpucu verilmese de Whisper önceki yazıyı hatırlayıp başlığı yineleyebiliyor.
        let mut yanki_vardi = {
            let st = s.state.lock().unwrap_or_else(|e| e.into_inner());
            st.segs.iter().any(|g| baslik_yankisi(&g.t, &s.title))
        };
        let segs: Vec<_> = segs
            .into_iter()
            .filter(|(a, b, t)| {
                let yanki = baslik_yankisi(t, &s.title);
                let uydurma = yanki && yanki_uydurma(b - a, yanki_vardi);
                yanki_vardi |= yanki;
                !uydurma
            })
            .collect();
        // Parça bir sonraki yazılmış yere dayanıyorsa sonundaki satır da tutulur (orası zaten yazılmış).
        let last_chunk = from + len >= end;
        // Parçanın sonunda yarım kalan satır bir sonraki parçaya bırakılır (cümle bölünmesin).
        let keep: Vec<Seg> = segs
            .iter()
            .map(|(a, b, t)| (a, b, tidy_line(t)))
            .filter(|(_, _, t)| !noise(t))
            .map(|(a, b, t)| Seg {
                s: from + (a * 1000.0) as u64,
                e: from + (b * 1000.0) as u64,
                t,
            })
            .collect();
        let mut keep = resplit(keep);
        let mut upto = from + len;
        if !last_chunk && keep.len() > 1 && keep.last().is_some_and(|l| l.e + 1_500 > from + len) {
            upto = keep.pop().map(|l| l.s).unwrap_or(upto);
        }
        let mut st = s.state.lock().unwrap_or_else(|e| e.into_inner());
        st.segs.append(&mut keep);
        add_range(&mut st.covered, from, upto.max(from + 1_000));
        st.status = "ready";
        st.lang = lang.clone();
        let head = next_gap(&st.covered, 0);
        drop(st);
        src.forget(head.saturating_sub(5_000));
        first = false;
        prev_len = len;
    }
    s.stop.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heard_language_to_code() {
        assert_eq!(lang_code("turkish"), "tr");
        assert_eq!(lang_code("German"), "de");
        assert_eq!(lang_code("en"), "en");
        assert_eq!(lang_code("klingon"), "klingon");
    }

    #[test]
    fn baslik_altyaziya_karismaz() {
        let b = "Fully Automating a Coffee Shop from Scratch (PlateUp!)";
        for t in [
            "Fully Automating a Coffee Shop from Scratch",
            "Automating a coffee shop from Scratch Myan.",
            "Fully automating a coffee shop from scratch, PlateUp!",
        ] {
            assert!(baslik_yankisi(t, b), "{t}");
        }
        for t in [
            "So today we are going to build a coffee shop.",
            "Coffee!",
            "Let's start from scratch.",
            "",
        ] {
            assert!(!baslik_yankisi(t, b), "{t}");
        }
        assert!(!baslik_yankisi("we are going home", ""));
        assert!(!yanki_uydurma(4.0, false));
        assert!(yanki_uydurma(25.0, false) && yanki_uydurma(4.0, true));
    }

    #[test]
    fn altyazi_bekleyisi_anlatilir() {
        assert_eq!(asama(false, true), "Videonun sesi alınıyor");
        assert_eq!(asama(true, false), "Yazıya dökme modeli yükleniyor");
        let s = Duration::from_secs;
        assert!(!yetisemiyor(s(3), 30_000) && yetisemiyor(s(25), 30_000));
    }

    #[test]
    fn dropped_stream_is_noticed() {
        assert!(cut_short(true, 60_000, Some(600_000)));
        assert!(!cut_short(true, 597_000, Some(600_000)));
        assert!(!cut_short(false, 60_000, Some(600_000)));
        assert!(cut_short(true, 0, None) && !cut_short(true, 30_000, None));
    }

    #[test]
    fn ranges_merge_and_gaps_skip() {
        let mut c = Vec::new();
        add_range(&mut c, 0, 8_000);
        add_range(&mut c, 8_200, 38_000);
        add_range(&mut c, 60_000, 90_000);
        assert_eq!(c, vec![(0, 38_000), (60_000, 90_000)]);
        assert_eq!(next_gap(&c, 5_000), 38_000);
        assert_eq!(next_gap(&c, 45_000), 45_000);
        assert_eq!(next_gap(&c, 59_800), 90_000);
        assert_eq!(pick_from(&[], 4_000, 0), 0); // ses hazırlanırken video 4 sn ilerledi: baştan
        assert_eq!(pick_from(&[], 60_000, 0), 59_000); // izleyici ileri sardı
        assert_eq!(pick_from(&[(0, 38_000)], 5_000, 0), 38_000);
        assert_eq!(
            next_start(&[(2_000, 38_000), (60_000, 90_000)], 0),
            Some(2_000)
        );
        assert_eq!(next_start(&[(0, 38_000)], 38_000), None);
        assert_eq!(
            tidy_line("What the f*** is this sh*t"),
            "What the f*** is this sh*t"
        );
        assert_eq!(tidy_line("*laughs* okay"), "laughs okay");
        assert!(noise("[Music]") && noise(&tidy_line("♪ ♪")) && !noise("Hello there."));
        assert_eq!(
            tidy_line("♪ Never gonna give you up ♪"),
            "Never gonna give you up"
        );
        assert_eq!(
            tidy_line("Okay [Music] let's go (laughs)."),
            "Okay let's go ."
        );
        let seg = |s, e, t: &str| Seg { s, e, t: t.into() };
        let out = resplit(vec![
            seg(0, 4_000, "We push the B site now. So"),
            seg(4_100, 6_000, "what do we do here?"),
        ]);
        let texts: Vec<&str> = out.iter().map(|x| x.t.as_str()).collect();
        assert_eq!(texts, ["We push the B site now.", "So what do we do here?"]);
        assert!(out[1].s > 3_000);
    }
}
