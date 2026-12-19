//! Anlık altyazı çevirisi için video sesinden yazı (eklenti istemi). Video indirilmez: yt-dlp sesin doğrudan
//! adresini bulur, FFmpeg oynatma yerinin biraz ilerisinden küçük parçalar okur, Whisper (sesle yazmanın
//! ayarlarıyla) noktalamalı, zamanlı satırlar çıkarır. Eklenti satırları çevirip videonun altında gösterir.
//! İlk parça kısa (ilk yazı çabuk gelsin), sonrakiler 30 sn; oynatmanın en çok 90 sn ilerisine gidilir.
//! Sarınca yeni yerden devam edilir. Eklenti 20 sn sormazsa iş biter.

use serde::Serialize;
use serde_json::{json, Value};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const FIRST_MS: u64 = 8_000;
const CHUNK_MS: u64 = 30_000;
const AHEAD_MS: u64 = 90_000;
const IDLE: Duration = Duration::from_secs(20);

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
}

struct Session {
    id: String,
    url: String,
    want: AtomicU64,
    seen: Mutex<Instant>,
    stop: AtomicBool,
    state: Mutex<State>,
}

#[derive(Default)]
pub struct LiveCc {
    cur: Mutex<Option<Arc<Session>>>,
}

impl LiveCc {
    pub fn start(&self, app: &AppHandle, url: &str, at_ms: u64) -> String {
        let mut cur = self.cur.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = cur.as_ref() {
            if s.url == url && !s.stop.load(Ordering::SeqCst) {
                s.want.store(at_ms, Ordering::SeqCst);
                *s.seen.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
                return s.id.clone();
            }
            s.stop.store(true, Ordering::SeqCst);
        }
        let s = Arc::new(Session {
            id: crate::util::new_id(),
            url: url.to_string(),
            want: AtomicU64::new(at_ms),
            seen: Mutex::new(Instant::now()),
            stop: AtomicBool::new(false),
            state: Mutex::new(State {
                status: "loading",
                ..Default::default()
            }),
        });
        *cur = Some(s.clone());
        let id = s.id.clone();
        let app = app.clone();
        std::thread::spawn(move || run(&app, &s));
        id
    }

    pub fn poll(&self, id: &str, at_ms: u64, since: usize) -> Value {
        let cur = self.cur.lock().unwrap_or_else(|e| e.into_inner());
        let Some(s) = cur.as_ref().filter(|s| s.id == id) else {
            return json!({ "status": "gone" });
        };
        s.want.store(at_ms, Ordering::SeqCst);
        *s.seen.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
        let st = s.state.lock().unwrap_or_else(|e| e.into_inner());
        json!({
            "status": st.status,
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
        }
    }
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
    for c in t.chars() {
        match c {
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' if depth > 0 => depth -= 1,
            '♪' | '♫' | '*' => out.push(' '),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Videonun sesi yt-dlp ile geçici bir dosyaya iner (YouTube doğrudan adrese FFmpeg ile gidilince 403
/// veriyor; yt-dlp'nin kendi indiricisi kabul görüyor). WebM/Opus akış biçimi olduğu için dosya inerken
/// inen kısımdan parça okunabilir; inme hızı oynatmadan çok yüksek.
struct Source {
    file: std::path::PathBuf,
    title: String,
    duration_ms: Option<u64>,
    total_bytes: Option<u64>,
    /// İnerken okunabilir mi (WebM); değilse inme bitince okunur.
    streamable: bool,
    child: std::process::Child,
    done: bool,
}

impl Drop for Source {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.file);
    }
}

impl Source {
    /// Okunabilecek son an (ms). İnme bittiyse sonuna kadar.
    fn available(&mut self) -> Result<u64, String> {
        let end = self.duration_ms.unwrap_or(u64::MAX);
        if !self.done {
            if let Some(status) = self.child.try_wait().map_err(|e| e.to_string())? {
                if !status.success() {
                    let mut err = String::new();
                    if let Some(mut e) = self.child.stderr.take() {
                        let _ = std::io::Read::read_to_string(&mut e, &mut err);
                    }
                    return Err(err
                        .lines()
                        .rev()
                        .find(|l| l.contains("ERROR"))
                        .unwrap_or("Videonun sesi indirilemedi")
                        .to_string());
                }
                self.done = true;
            }
        }
        if self.done {
            return Ok(end);
        }
        let (Some(total), Some(dur), true) = (self.total_bytes, self.duration_ms, self.streamable)
        else {
            return Ok(0);
        };
        let size = std::fs::metadata(&self.file).map(|m| m.len()).unwrap_or(0);
        // Biraz pay: son yazılan bayt henüz tam bir kare olmayabilir.
        Ok((size as f64 / total.max(1) as f64 * dur as f64) as u64).map(|t| t.saturating_sub(3_000))
    }
}

fn fetch(root: &std::path::Path, page: &str, id: &str) -> Result<Source, String> {
    use std::io::BufRead;
    let dir = crate::downloader::tools::dir(root).join("tmp");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let base = dir.join(format!("anlik-{id}"));
    let mut cmd = crate::downloader::tools::ytdlp(root);
    cmd.args([
        "-f",
        "bestaudio[ext=webm]/bestaudio/best",
        "--no-playlist",
        "--no-part",
        "--no-mtime",
        "--no-progress",
        "--no-warnings",
        "--no-simulate",
        "--print",
        "before_dl:%(duration)s\t%(filesize,filesize_approx)s\t%(ext)s\t%(title)s",
        "-o",
    ])
    .arg(format!("{}.%(ext)s", base.display()))
    .arg(page)
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("yt-dlp başlatılamadı: {e}"))?;
    let mut line = String::new();
    if let Some(out) = child.stdout.take() {
        let _ = std::io::BufReader::new(out).read_line(&mut line);
    }
    let parts: Vec<&str> = line.trim_end().split('\t').collect();
    let [dur, size, ext, title @ ..] = parts.as_slice() else {
        let _ = child.kill();
        let _ = child.wait();
        let mut err = String::new();
        if let Some(mut e) = child.stderr.take() {
            let _ = std::io::Read::read_to_string(&mut e, &mut err);
        }
        return Err(err
            .lines()
            .rev()
            .find(|l| l.contains("ERROR"))
            .unwrap_or("Videonun sesi bulunamadı")
            .to_string());
    };
    let num = |v: &str| v.parse::<f64>().ok().filter(|v| *v > 0.0);
    Ok(Source {
        file: base.with_extension(ext),
        title: title.join("\t"),
        duration_ms: num(dur).map(|d| (d * 1000.0) as u64),
        total_bytes: num(size).map(|b| b as u64),
        streamable: *ext == "webm",
        child,
        done: false,
    })
}

fn cut(
    root: &std::path::Path,
    file: &std::path::Path,
    from_ms: u64,
    len_ms: u64,
) -> Result<Vec<u8>, String> {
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
    cmd.args(["-nostdin", "-loglevel", "error"])
        .args(["-ss", &format!("{:.3}", from_ms as f64 / 1000.0)])
        .args(["-t", &format!("{:.3}", len_ms as f64 / 1000.0)])
        .arg("-i")
        .arg(file)
        // Ham örnekler: boruya yazılan WAV'ın başlığında uzunluk "bilinmiyor" (0xFFFFFFFF) kalıyor ve
        // Whisper sesi boş okuyabiliyor; WAV başlığını kendimiz yazarız.
        .args(["-vn", "-ac", "1", "-ar", "16000", "-f", "s16le", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::util::hide_console(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("FFmpeg başlatılamadı: {e}"))?;
    if !out.status.success() || out.stdout.len() < 1000 {
        return Err(String::from_utf8_lossy(&out.stderr)
            .lines()
            .last()
            .unwrap_or("Ses okunamadı")
            .to_string());
    }
    let samples: Vec<i16> = out
        .stdout
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect();
    Ok(crate::dictation::to_wav(&samples))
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
            );
        });
    }
    let started = Instant::now();
    let mut src = match fetch(&root, &s.url, &s.id) {
        Ok(v) => v,
        Err(e) => return fail(e),
    };
    crate::log!(
        "Anlık çeviri: ses inmeye başladı ({:.1} sn, {})",
        started.elapsed().as_secs_f64(),
        src.file.extension().and_then(|e| e.to_str()).unwrap_or("?")
    );
    let mut lang = String::from("auto");
    let mut first = true;
    while !s.stop.load(Ordering::SeqCst) {
        if s.seen.lock().unwrap_or_else(|e| e.into_inner()).elapsed() > IDLE {
            break;
        }
        let want = s.want.load(Ordering::SeqCst);
        let from = {
            let st = s.state.lock().unwrap_or_else(|e| e.into_inner());
            next_gap(&st.covered, want.saturating_sub(1_000))
        };
        let end = src.duration_ms.unwrap_or(u64::MAX);
        if from >= end || from > want + AHEAD_MS {
            std::thread::sleep(Duration::from_millis(300));
            continue;
        }
        let len = (if first { FIRST_MS } else { CHUNK_MS }).min(end - from);
        // Parça henüz inmediyse bekle (inme oynatmadan çok hızlı; sarınca kısa bir bekleme olur).
        let avail = match src.available() {
            Ok(a) => a,
            Err(e) => return fail(e),
        };
        if avail < from + len {
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }
        let wav = match cut(&root, &src.file, from, len) {
            Ok(w) => w,
            Err(e) => return fail(e),
        };
        let t0 = Instant::now();
        let (heard_lang, segs) = match crate::dictation::hear_timed(app, &wav, &lang, &src.title) {
            Ok(v) => v,
            Err(e) if e == "WHISPER_MISSING" => {
                return fail(
                    "Sesle yazma (Whisper) kurulu değil: GMID → Ayarlar → Sesle yazma".into(),
                )
            }
            Err(e) => return fail(e),
        };
        if first {
            crate::log!(
                "Anlık çeviri: ilk parça {:.1} sn'de yazıldı (dil: {heard_lang})",
                t0.elapsed().as_secs_f64()
            );
        }
        if first {
            crate::log!(
                "Anlık çeviri: ilk parçada {} satır, {} örnek",
                segs.len(),
                wav.len() / 2
            );
        }
        if lang == "auto" && !heard_lang.is_empty() {
            // Sunucu dili tam adıyla verebiliyor ("english", "turkish"): eklenti kısa kodla bakar.
            lang = match heard_lang.as_str() {
                "turkish" => "tr".into(),
                "english" => "en".into(),
                l => l.to_string(),
            };
        }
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
        first = false;
    }
    s.stop.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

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
