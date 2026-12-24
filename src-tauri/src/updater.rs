// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Uygulama içinden güncelleme.
//!
//! Her derleme GitHub'da `build-<numara>` etiketli bir sürüm olarak yayınlanır (bkz. `.github/workflows/build.yml`):
//! `GMID-Tool-Kurulum.exe` ve `GMID-Tool-Kurulum.exe.sha256`. Uygulama kendi derleme numarasını derlenirken
//! (`GMID_BUILD`) öğrenir; açılıştan biraz sonra ve 6 saatte bir en son sürüme bakar. "Güncelle" denince kurulum
//! dosyası GMID'in kendi klasörüne (`Güncellemeler`) indirilir, SHA-256 ile doğrulanır, kurulum ilerleme
//! penceresiyle açılır (`/P /R /UPDATE`: soru sormaz, bitince GMID'i yeniden açar) ve uygulama kapanır.

use crate::util::now_ms;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const API: &str = "https://api.github.com/repos/BalamanMerkut/GMID--Personel_Tool/releases/latest";
/// API sınırına (saatte 60 istek; VPN'de paylaşılan IP) takılınca: sayfa yönlendirmesinden son etiket.
const PAGE: &str = "https://github.com/BalamanMerkut/GMID--Personel_Tool/releases/latest";
const DOWNLOAD: &str = "https://github.com/BalamanMerkut/GMID--Personel_Tool/releases/download";
const ASSET: &str = "GMID-Tool-Kurulum.exe";
const TAG_PREFIX: &str = "build-";

/// Bu kopyanın derleme numarası (yerel geliştirme derlemesinde yok).
pub fn current_build() -> Option<u32> {
    option_env!("GMID_BUILD").and_then(|s| s.trim().parse().ok())
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub build: u32,
    pub title: String,
    pub notes: String,
    pub published: String,
    pub size: u64,
    #[serde(skip)]
    url: String,
    #[serde(skip)]
    sha_url: Option<String>,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub current: Option<u32>,
    pub latest: Option<Release>,
    pub available: bool,
    pub checked_at: Option<i64>,
    pub error: Option<String>,
    /// İndirilirken 0..1.
    pub progress: Option<f32>,
}

#[derive(Default)]
pub struct Updater {
    status: Mutex<Status>,
    /// Bildirimi bir kez göster.
    notified: Mutex<Option<u32>>,
}

/// GitHub'ın "son sürüm" yanıtından bilgiler; etiket `build-N` değilse `None`.
pub fn parse_release(json: &Value) -> Option<Release> {
    let build: u32 = json["tag_name"]
        .as_str()?
        .strip_prefix(TAG_PREFIX)?
        .parse()
        .ok()?;
    let assets = json["assets"].as_array()?;
    let find = |name: &str| assets.iter().find(|a| a["name"].as_str() == Some(name));
    let exe = find(ASSET)?;
    let body = json["body"].as_str().unwrap_or_default().trim().to_string();
    // Gövde: commit mesajı. İlk satır başlık, gerisi ayrıntı (ortak yazar satırları atılır).
    let mut lines = body.lines();
    let title = lines.next().unwrap_or_default().trim().to_string();
    let notes = lines
        .filter(|l| {
            let l = l.trim();
            !l.starts_with("Co-Authored-By") && !l.starts_with("Claude-Session")
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string();
    Some(Release {
        build,
        title: if title.is_empty() {
            json["name"].as_str().unwrap_or_default().to_string()
        } else {
            title
        },
        notes,
        published: json["published_at"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        size: exe["size"].as_u64().unwrap_or(0),
        url: exe["browser_download_url"].as_str()?.to_string(),
        sha_url: find(&format!("{ASSET}.sha256"))
            .and_then(|a| a["browser_download_url"].as_str())
            .map(str::to_string),
    })
}

/// `…/releases/tag/build-N` yönlendirmesinden sürüm (notlar ve boyut olmadan).
pub fn release_from_location(loc: &str) -> Option<Release> {
    let tag = loc.trim_end_matches('/').rsplit('/').next()?;
    let build: u32 = tag.strip_prefix(TAG_PREFIX)?.parse().ok()?;
    Some(Release {
        build,
        title: format!("Derleme {build}"),
        notes: String::new(),
        published: String::new(),
        size: 0,
        url: format!("{DOWNLOAD}/{tag}/{ASSET}"),
        sha_url: Some(format!("{DOWNLOAD}/{tag}/{ASSET}.sha256")),
    })
}

fn latest_from_page() -> Result<Release, String> {
    let r = crate::net::agent_no_redirect(Duration::from_secs(15))
        .get(PAGE)
        .call()
        .map_err(|e| format!("İnternete ulaşılamadı ({e})"))?;
    let loc = r
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| format!("GitHub {} döndü", r.status()))?;
    release_from_location(loc).ok_or_else(|| "Yayınlanmış bir sürüm bulunamadı".to_string())
}

fn agent() -> ureq::Agent {
    crate::net::agent(Duration::from_secs(15), Duration::from_secs(30 * 60))
}

impl Updater {
    pub fn status(&self) -> Status {
        self.status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn set(&self, app: &AppHandle, f: impl FnOnce(&mut Status)) {
        let s = {
            let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
            f(&mut s);
            s.clone()
        };
        let _ = app.emit("update", &s);
    }

    pub fn check(&self, app: &AppHandle) -> Status {
        let current = current_build();
        let result = (|| -> Result<Release, String> {
            let mut r = agent()
                .get(API)
                .header("Accept", "application/vnd.github+json")
                .call()
                .map_err(|e| format!("İnternete ulaşılamadı ({e})"))?;
            if r.status() != 200 {
                return Err(format!("GitHub {} döndü", r.status()));
            }
            let text = r
                .body_mut()
                .with_config()
                .limit(2 * 1024 * 1024)
                .read_to_string()
                .map_err(|e| e.to_string())?;
            let json: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            parse_release(&json).ok_or_else(|| "Yayınlanmış bir sürüm bulunamadı".to_string())
        })()
        .or_else(|e| {
            crate::log!("Güncelleme: API olmadı ({e}), sürüm sayfasından bakılıyor");
            latest_from_page()
        });
        self.set(app, |s| {
            s.current = current;
            s.checked_at = Some(now_ms());
            match result {
                Ok(rel) => {
                    // Geliştirme derlemesinde (numarasız) güncelleme önerilmez.
                    s.available = current.is_some_and(|c| rel.build > c);
                    s.latest = Some(rel);
                    s.error = None;
                }
                Err(e) => s.error = Some(e),
            }
        });
        let s = self.status();
        if s.available {
            let build = s.latest.as_ref().map(|r| r.build);
            let mut n = self.notified.lock().unwrap_or_else(|e| e.into_inner());
            if *n != build {
                *n = build;
                crate::overlay::system_notification(
                    app,
                    "update.notify",
                    "GMID Tool güncellemesi var",
                    s.latest.as_ref().map(|r| r.title.as_str()).unwrap_or(""),
                );
            }
        }
        s
    }

    /// İndirir, doğrular, kurulumu başlatır ve uygulamayı kapatır.
    pub fn install(&self, app: &AppHandle) -> Result<(), String> {
        if self.status().progress.is_some() {
            return Err("Güncelleme zaten iniyor".into());
        }
        let rel = self
            .status()
            .latest
            .filter(|_| self.status().available)
            .ok_or("Yeni bir sürüm yok")?;
        let dir = updates_dir(app);
        std::fs::create_dir_all(&dir).map_err(|e| format!("Klasör açılamadı: {e}"))?;
        let dest = dir.join(format!("GMID-Tool-Kurulum-{}.exe", rel.build));
        self.set(app, |s| s.progress = Some(0.0));
        let res =
            download(&rel, &dest, |p| self.set(app, |s| s.progress = Some(p))).and_then(|_| {
                crate::log!("Güncelleme kuruluyor: derleme {}", rel.build);
                launch_installer(&dest)
            });
        if let Err(e) = res {
            self.set(app, |s| {
                s.progress = None;
                s.error = Some(e.clone());
            });
            let _ = std::fs::remove_file(&dest);
            return Err(e);
        }
        // Kurulum açık uygulamayı kendisi kapatır; biz de kapanırız (kapanışta Oyun Modu vb. geri alınır).
        app.exit(0);
        Ok(())
    }
}

fn download(rel: &Release, dest: &Path, progress: impl Fn(f32)) -> Result<(), String> {
    let expected = match &rel.sha_url {
        Some(u) => {
            let mut r = agent().get(u).call().map_err(|e| e.to_string())?;
            let t = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
            Some(
                t.split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_lowercase(),
            )
        }
        None => None,
    };
    let resp = agent()
        .get(&rel.url)
        .call()
        .map_err(|e| format!("İndirilemedi ({e})"))?;
    if resp.status() != 200 {
        return Err(format!("İndirilemedi (GitHub {} döndü)", resp.status()));
    }
    // Sayfadan bulunan sürümde boyut yok: indirmenin kendi uzunluğu kullanılır.
    let size = if rel.size > 0 {
        rel.size
    } else {
        resp.headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    };
    let mut reader = resp.into_body().into_reader();
    let mut file = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let (mut done, mut last) = (0u64, 0i64);
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("İndirme yarıda kesildi ({e})"))?;
        if n == 0 {
            break;
        }
        std::io::Write::write_all(&mut file, &buf[..n]).map_err(|e| e.to_string())?;
        hasher.update(&buf[..n]);
        done += n as u64;
        if now_ms() - last > 150 && size > 0 {
            last = now_ms();
            progress((done as f64 / size as f64).min(1.0) as f32);
        }
    }
    drop(file);
    if size > 0 && done != size {
        return Err("İndirme eksik kaldı".into());
    }
    let got: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if let Some(exp) = expected {
        if exp != got {
            return Err("İndirilen dosya doğrulanamadı (SHA-256 tutmuyor)".into());
        }
    }
    progress(1.0);
    Ok(())
}

/// İndirilen kurulum dosyalarının klasörü (%LOCALAPPDATA%\com.merkutstudios.gmidtool\Güncellemeler).
fn updates_dir(app: &AppHandle) -> std::path::PathBuf {
    app.path()
        .app_local_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("Güncellemeler")
}

/// Kurulum, bu uygulama **tamamen kapandıktan sonra** başlar: önceden kurulum hemen açılıp bitince yeni sürümü
/// başlatıyordu (`/R`); eski sürüm o sırada hâlâ kapanıyorsa yeni sürüm "zaten açık" sanıp çıkıyor, ortada hiç
/// pencere kalmıyordu. Gizli bir PowerShell bu sürecin bitmesini bekler (en çok 60 sn, sonra zorla kapatır),
/// kalan GMID Tool süreçlerini kapatır, sonra kurulumu görünür biçimde başlatır: ilerleme penceresi açılır, soru
/// sorulmaz (`/P`), eski sürümün üzerine kurulur (`/UPDATE`) ve bitince GMID yeniden açılır (`/R`).
#[cfg(windows)]
fn launch_installer(setup: &Path) -> Result<(), String> {
    use base64::Engine;
    let script = waiter_script(std::process::id(), setup);
    let utf16: Vec<u8> = script
        .encode_utf16()
        .flat_map(|c| c.to_le_bytes())
        .collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-WindowStyle",
        "Hidden",
        "-EncodedCommand",
        &encoded,
    ]);
    crate::util::hide_console(&mut cmd);
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Kurulum başlatılamadı: {e}"))
}

/// Bekleyici betik: GMID kapanınca (gerekirse zorla) kurulumu başlatır.
#[cfg_attr(not(windows), allow(dead_code))]
fn waiter_script(pid: u32, setup: &Path) -> String {
    // Tek tırnak içinde yalnız ' kaçırılır.
    let path = setup.to_string_lossy().replace('\'', "''");
    format!(
        "$ErrorActionPreference = 'SilentlyContinue'\n\
         Wait-Process -Id {pid} -Timeout 60\n\
         Stop-Process -Id {pid} -Force\n\
         Get-Process -Name 'gmid-tool','GMID Tool' | Stop-Process -Force\n\
         Start-Sleep -Milliseconds 800\n\
         Start-Process -FilePath '{path}' -ArgumentList '/P','/R','/UPDATE'\n"
    )
}

#[cfg(not(windows))]
fn launch_installer(_setup: &Path) -> Result<(), String> {
    Err("Güncelleme yalnızca Windows'ta kurulur".into())
}

/// Açılıştan 30 sn sonra ve 6 saatte bir bakar (ayardan kapatılabilir).
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        // Önceki güncellemelerden kalan kurulum dosyaları silinir.
        if let Ok(rd) = std::fs::read_dir(updates_dir(&app)) {
            for e in rd.flatten() {
                if e.path()
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("exe"))
                {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        std::thread::sleep(Duration::from_secs(30));
        loop {
            crate::panel::oyun_bitsin(&app);
            let auto = app
                .state::<crate::db::Db>()
                .setting_json::<bool>("update.auto")
                .unwrap_or(true);
            if auto {
                app.state::<Updater>().check(&app);
            }
            // İnternet o an yoksa 6 saat beklenmez.
            let olmadi = auto && app.state::<Updater>().status().error.is_some();
            std::thread::sleep(Duration::from_secs(if olmadi { 15 * 60 } else { 6 * 3600 }));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiter_waits_then_starts_installer() {
        let s = waiter_script(
            4242,
            Path::new(r"C:\Users\Ali'nin\AppData\Güncellemeler\GMID-Tool-Kurulum-105.exe"),
        );
        let bekle = s.find("Wait-Process -Id 4242").unwrap();
        let kur = s.find("Start-Process -FilePath").unwrap();
        assert!(bekle < kur, "önce bekler, sonra kurar");
        assert!(s.contains("Ali''nin"), "tek tırnak kaçırılır");
        assert!(s.contains("'/P','/R','/UPDATE'"));
    }

    #[test]
    fn release_from_redirect() {
        let r = release_from_location(
            "https://github.com/BalamanMerkut/GMID--Personel_Tool/releases/tag/build-165",
        )
        .unwrap();
        assert_eq!(r.build, 165);
        assert!(r
            .url
            .ends_with("/releases/download/build-165/GMID-Tool-Kurulum.exe"));
        assert!(release_from_location("https://github.com/o/r/releases").is_none());
    }

    #[test]
    fn release_is_parsed_from_github_json() {
        let json: Value = serde_json::from_str(
            r#"{"tag_name":"build-42","name":"GMID Tool derleme 42","published_at":"2026-10-12T01:00:00Z",
                "body":"Klip kırpma ve daha net Discord\n\n- Kırp ve hazırla penceresi\n\nCo-Authored-By: X <x@y>\nClaude-Session: https://z",
                "assets":[
                  {"name":"GMID-Tool-Kurulum.exe","size":9000000,"browser_download_url":"https://github.com/o/r/releases/download/build-42/GMID-Tool-Kurulum.exe"},
                  {"name":"GMID-Tool-Kurulum.exe.sha256","size":64,"browser_download_url":"https://github.com/o/r/releases/download/build-42/GMID-Tool-Kurulum.exe.sha256"}
                ]}"#,
        )
        .unwrap();
        let r = parse_release(&json).unwrap();
        assert_eq!(r.build, 42);
        assert_eq!(r.title, "Klip kırpma ve daha net Discord");
        assert_eq!(r.notes, "- Kırp ve hazırla penceresi");
        assert_eq!(r.size, 9_000_000);
        assert!(r.sha_url.is_some());
        // Başka biçimde etiket ya da kurulum dosyası yoksa sürüm sayılmaz.
        let other: Value = serde_json::from_str(r#"{"tag_name":"v1.0","assets":[]}"#).unwrap();
        assert!(parse_release(&other).is_none());
    }
}
