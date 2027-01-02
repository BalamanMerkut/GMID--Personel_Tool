// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Arayüzün çağırdığı komutlar.

pub mod belge;
pub mod clips;
pub mod convert;
pub mod dictation;
pub mod games;
pub mod install;
pub mod karakter;
pub mod karaoke;
pub mod lecture;
pub mod photo;
pub mod servers;
pub mod sesduz;
pub mod sound;
pub mod soundpad;
pub mod sticker;
pub mod tools;
pub mod transcripts;
pub mod uninstall;
pub mod videos;

use crate::{backup, db::Db, paths::DataDir, Launch};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

type CmdResult<T> = Result<T, String>;

/// Arka plan olarak kabul edilen dosya türleri.
const BACKGROUND_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "mp4", "webm"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    data_dir: String,
    db_size: u64,
    backups: Vec<backup::BackupInfo>,
}

#[tauri::command]
pub fn get_settings(db: State<'_, Db>) -> CmdResult<HashMap<String, String>> {
    db.all_settings().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_setting(db: State<'_, Db>, key: String, value: String) -> CmdResult<()> {
    if key == crate::ortak::AYAR {
        crate::ortak::anahtar_yaz(Some(&value));
    }
    db.set_setting(&key, &value).map_err(|e| e.to_string())
}

/// Ayarlar hesaptan geldi: kısayollar ve yazı boyutu yenileriyle kurulur (gerisi her kullanımda okunur).
#[tauri::command]
pub fn ayarlar_geldi(app: AppHandle) {
    crate::hotkeys::register_all(&app);
    boyut_uygula(app);
}

/// Ayarlar'da yazı boyutu değişti: ana pencere hemen yakınlaşır.
#[tauri::command]
pub fn boyut_uygula(app: AppHandle) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window(crate::window::MAIN) {
        crate::boyut::uygula(&w, true);
    }
}

/// Açılış animasyonu sadece uygulama kapalıyken açıldığında, bir kez oynar.
#[tauri::command]
pub fn take_splash(launch: State<'_, Launch>) -> bool {
    launch.splash.swap(false, Ordering::SeqCst)
}

#[tauri::command]
pub fn take_pending_route(launch: State<'_, Launch>) -> Option<String> {
    launch.pending_route.lock().ok().and_then(|mut r| r.take())
}

#[tauri::command]
pub fn app_info(app: AppHandle, dir: State<'_, DataDir>) -> AppInfo {
    let db_size = ["gmid.db", "gmid.db-wal"]
        .iter()
        .filter_map(|f| std::fs::metadata(dir.root().join(f)).ok())
        .map(|m| m.len())
        .sum();
    AppInfo {
        version: app.package_info().version.to_string(),
        data_dir: dir.root().to_string_lossy().into_owned(),
        db_size,
        backups: backup::list(&dir.backups()),
    }
}

/// Futbol: ligler (ESPN kodu, görünen ad).
#[tauri::command]
pub fn football_leagues() -> Vec<(String, String)> {
    crate::football::LEAGUES
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

/// Futbol: seçilen ligler ve günler (YYYYMMDD) için maçlar.
#[tauri::command]
pub async fn football_matches(
    app: AppHandle,
    leagues: Vec<String>,
    days: Vec<String>,
) -> CmdResult<Vec<crate::football::Match>> {
    tauri::async_runtime::spawn_blocking(move || {
        tauri::Manager::state::<crate::football::Football>(&app).matches(&leagues, &days)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Futbol: hafta görünümü (iki tarih arası, en çok 10 gün).
#[tauri::command]
pub async fn football_week(
    app: AppHandle,
    leagues: Vec<String>,
    from: String,
    to: String,
) -> CmdResult<Vec<crate::football::Match>> {
    tauri::async_runtime::spawn_blocking(move || {
        tauri::Manager::state::<crate::football::Football>(&app).week(&leagues, &from, &to)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Futbol: favorilerin canlı / bugünkü maçları ve panelde gösterilsin mi.
#[tauri::command]
pub fn football_live(app: AppHandle) -> serde_json::Value {
    let show = tauri::Manager::state::<Db>(&app)
        .setting_json::<bool>(crate::football::PANEL_KEY)
        .unwrap_or(true);
    let matches = tauri::Manager::state::<crate::football::Football>(&app).live();
    serde_json::json!({ "show": show, "matches": matches })
}

/// Futbol: favoriler değişti, hemen bir tur bak.
#[tauri::command]
pub fn football_refresh_live(app: AppHandle) {
    crate::football::refresh_now(&app);
}

/// Futbol: ligin puan durumu.
#[tauri::command]
pub async fn football_standings(
    app: AppHandle,
    league: String,
) -> CmdResult<Vec<crate::football::Group>> {
    tauri::async_runtime::spawn_blocking(move || {
        tauri::Manager::state::<crate::football::Football>(&app).standings(&league)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Futbol: ligin en yeni transferleri (yıl, liste).
#[tauri::command]
pub async fn football_transfers(
    app: AppHandle,
    league: String,
) -> CmdResult<(i32, Vec<crate::football::Transfer>)> {
    tauri::async_runtime::spawn_blocking(move || {
        tauri::Manager::state::<crate::football::Football>(&app).transfers(&league)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Futbol: takım sayfası (kadro, son maçlar, fikstür).
#[tauri::command]
pub async fn football_team(
    app: AppHandle,
    league: String,
    id: String,
) -> CmdResult<crate::football::TeamPage> {
    tauri::async_runtime::spawn_blocking(move || {
        tauri::Manager::state::<crate::football::Football>(&app).team(&league, &id)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Futbol: gol ve asist krallığı.
#[tauri::command]
pub async fn football_leaders(
    app: AppHandle,
    league: String,
) -> CmdResult<crate::football::Leaders> {
    tauri::async_runtime::spawn_blocking(move || {
        tauri::Manager::state::<crate::football::Football>(&app).leaders(&league)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Dosyaları uygulamadan dışarı sürükler (Masaüstü, klasör, Discord…); yalnız kopyalanır.
#[tauri::command]
pub fn drag_out(window: tauri::WebviewWindow, paths: Vec<String>) -> CmdResult<()> {
    crate::dragout::start(&window, paths)
}

#[tauri::command]
pub fn open_data_folder(
    app: AppHandle,
    dir: State<'_, DataDir>,
    sub: Option<String>,
) -> CmdResult<()> {
    let path = dir.folder(sub.as_deref());
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| format!("Klasör açılamadı: {e}"))
}

/// Günlük dosyasını (gmid.log) varsayılan metin düzenleyicide açar.
#[tauri::command]
pub fn open_log(app: AppHandle, dir: State<'_, DataDir>) -> CmdResult<()> {
    let log = dir.root().join("gmid.log");
    if !log.is_file() {
        return Err("Günlük dosyası henüz yok; her şey yolunda demek 🙂".into());
    }
    app.opener()
        .open_path(log.to_string_lossy(), None::<&str>)
        .map_err(|e| format!("Açılamadı: {e}"))
}

#[tauri::command]
pub fn backup_now(
    db: State<'_, Db>,
    dir: State<'_, DataDir>,
) -> CmdResult<Vec<backup::BackupInfo>> {
    backup::backup_now(&db, &dir.backups())?;
    Ok(backup::list(&dir.backups()))
}

/// Yedek ayarı: kaç yedek tutulsun, ne sıklıkla alınsın. Fazlası hemen silinir.
#[tauri::command]
pub fn backup_policy(
    db: State<'_, Db>,
    dir: State<'_, DataDir>,
    keep: Option<usize>,
    every: Option<String>,
) -> CmdResult<serde_json::Value> {
    let cur = backup::Policy::of(&db);
    let p = if keep.is_some() || every.is_some() {
        backup::set_policy(
            &db,
            &dir.backups(),
            keep.unwrap_or(cur.keep),
            &every.unwrap_or(cur.every),
        )?
    } else {
        cur
    };
    Ok(serde_json::json!({ "policy": p, "backups": backup::list(&dir.backups()) }))
}

/// Seçilen resmi/GIF'i/videoyu `Arkaplanlar` klasörüne kopyalar; orijinal silinse de arka plan bozulmaz.
#[tauri::command]
pub async fn import_background(dir: State<'_, DataDir>, source: String) -> CmdResult<String> {
    let src = std::path::Path::new(&source);
    let ext = src
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !BACKGROUND_EXTENSIONS.contains(&ext.as_str()) {
        return Err("Bu dosya türü arka plan olamaz. Resim (JPG, PNG, WebP), GIF ya da video (MP4, WebM) seç.".into());
    }
    let stem: String = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(60)
        .collect();
    let name = format!(
        "{}-{stem}.{ext}",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    );
    let dest = dir.backgrounds().join(name);
    // Büyük videolar (Videolarım'dan film) saniyeler sürebilir: kopya arayüzü dondurmasın.
    let (from, to) = (src.to_path_buf(), dest.clone());
    tauri::async_runtime::spawn_blocking(move || std::fs::copy(from, to))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Dosya kopyalanamadı: {e}"))?;
    Ok(dest.to_string_lossy().into_owned())
}

/// Uygulamayla gelen örnek arka plan (pop-art araba resmi). `Arkaplanlar` klasörüne bir kez yazılır; yolu döner.
#[tauri::command]
pub fn sample_background(dir: State<'_, DataDir>) -> CmdResult<String> {
    const RESIM: &[u8] = include_bytes!("../../assets/ornek-pop-art.webp");
    let dest = dir.backgrounds().join("ornek-pop-art.webp");
    if std::fs::metadata(&dest).map_or(true, |m| m.len() != RESIM.len() as u64) {
        let _ = std::fs::create_dir_all(dir.backgrounds());
        std::fs::write(&dest, RESIM).map_err(|e| format!("Örnek arka plan kaydedilemedi: {e}"))?;
    }
    Ok(dest.to_string_lossy().into_owned())
}

/// `Arkaplanlar` klasöründeki arka planlar (en yeni başta): önceden seçilenlere tek tıkla dönülsün.
#[tauri::command]
pub fn backgrounds_list(dir: State<'_, DataDir>) -> Vec<serde_json::Value> {
    let mut files: Vec<(String, u64)> = std::fs::read_dir(dir.backgrounds())
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| {
                    let p = e.path();
                    let ext = p.extension()?.to_string_lossy().to_lowercase();
                    let meta = e.metadata().ok()?;
                    (meta.is_file() && BACKGROUND_EXTENSIONS.contains(&ext.as_str()))
                        .then(|| (p.to_string_lossy().into_owned(), meta.len()))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    files
        .into_iter()
        .map(|(path, size)| serde_json::json!({ "path": path, "size": size }))
        .collect()
}

/// `Arkaplanlar` klasöründeki bir kopyayı siler (yalnız o klasördekiler; kullanılan arka plan silinmez).
#[tauri::command]
pub fn background_remove(
    db: State<'_, Db>,
    dir: State<'_, DataDir>,
    path: String,
) -> CmdResult<()> {
    let p = std::path::Path::new(&path);
    let root = dir.backgrounds();
    let inside = p.parent().is_some_and(|d| d == root)
        && p.extension().is_some_and(|e| {
            BACKGROUND_EXTENSIONS.contains(&e.to_string_lossy().to_lowercase().as_str())
        });
    if !inside {
        return Err("Yalnız GMID'in arka plan klasöründeki dosyalar silinebilir.".into());
    }
    let current: Option<String> = db.setting_json("theme.bg.path");
    if current.as_deref() == Some(path.as_str()) {
        return Err("Şu an kullanılan arka plan silinemez.".into());
    }
    std::fs::remove_file(p).map_err(|e| format!("Silinemedi: {e}"))
}

#[tauri::command]
pub fn update_status(updater: State<'_, crate::updater::Updater>) -> crate::updater::Status {
    let mut s = updater.status();
    s.current = crate::updater::current_build();
    s
}

#[tauri::command]
pub async fn update_check(app: AppHandle) -> CmdResult<crate::updater::Status> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        app.state::<crate::updater::Updater>().check(&app)
    })
    .await
    .map_err(|e| e.to_string())
}

/// İndirir, doğrular ve kurar; uygulama kapanıp yeni sürümle yeniden açılır.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> CmdResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        app.state::<crate::updater::Updater>().install(&app)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ücretsiz oyunlar ve istek listesi indirimleri (son bakıştan).
#[tauri::command]
pub fn deals_get(app: AppHandle) -> crate::deals::Snapshot {
    use tauri::Manager;
    app.state::<crate::deals::Deals>()
        .snapshot(&app.state::<Db>())
}

#[tauri::command]
pub async fn deals_refresh(app: AppHandle) -> CmdResult<crate::deals::Snapshot> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        app.state::<crate::deals::Deals>().refresh(&app)
    })
    .await
    .map_err(|e| e.to_string())
}

/// Fırsatı açar: mağazanın uygulaması yüklüyse orada (Steam, Epic, Microsoft Store), değilse tarayıcıda.
/// `browser`: her durumda tarayıcıda. Dönen: "app" | "browser".
#[tauri::command]
pub async fn deals_open(url: String, store: String, browser: Option<bool>) -> CmdResult<String> {
    if !url.starts_with("https://") {
        return Err("Geçersiz bağlantı".into());
    }
    let store = store.to_lowercase();
    tauri::async_runtime::spawn_blocking(move || {
        if browser.unwrap_or(false) {
            tauri_plugin_opener::open_url(&url, None::<&str>).map_err(|e| e.to_string())?;
            return Ok("browser".to_string());
        }
        // Kısa bağlantının gittiği asıl mağaza sayfası (uygulama ürünü doğrudan açsın).
        let real = crate::deals::resolve(&url);
        if let Some((scheme, link)) = crate::deals::app_link(&store, &real) {
            let installed = crate::deals::scheme_installed(scheme);
            crate::log!(
                "Fırsat açılıyor: {store} · {real} · uygulama {}",
                if installed { "yüklü" } else { "bulunamadı" }
            );
            if installed {
                match crate::deals::open_app_link(&link) {
                    Ok(()) => return Ok("app".to_string()),
                    Err(e) => crate::log!("Mağaza uygulaması açılamadı ({link}): {e}"),
                }
            }
            // Bağlantı türü kayıtlı değilse başlatıcının kendisine verilir (Epic).
            if let Some(exe) = crate::deals::launcher_exe(scheme) {
                let mut cmd = std::process::Command::new(&exe);
                cmd.arg(&link);
                match cmd.spawn() {
                    Ok(_) => return Ok("app".to_string()),
                    Err(e) => crate::log!("Başlatıcı açılamadı ({}): {e}", exe.display()),
                }
            }
        }
        tauri_plugin_opener::open_url(&real, None::<&str>).map_err(|e| e.to_string())?;
        Ok("browser".to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Bağlantıyı varsayılan tarayıcıda açar (yalnız https).
/// Topluluk: Discord ile giriş (tarayıcı açılır, onay beklenir). `{ anahtar, kullanici }`.
#[tauri::command]
pub async fn social_login(server: String) -> CmdResult<serde_json::Value> {
    tauri::async_runtime::spawn_blocking(move || crate::social::giris(&server))
        .await
        .map_err(|e| e.to_string())?
}

/// Müzik botu: indirilen şarkıyı Discord'da, kişinin bulunduğu ses kanalında çaldırır.
#[tauri::command]
pub async fn social_music_send(
    server: String,
    token: String,
    path: String,
    title: String,
) -> CmdResult<serde_json::Value> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::social::muzik_gonder(&server, &token, std::path::Path::new(&path), &title)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Birlikte dinleme: kaynak sayfanın (YouTube vb.) doğrudan ses adresi (yt-dlp ile; birkaç saat geçerli).
/// Dinleyen kendi bilgisayarında bu adresten çalar; dosya paylaşılmaz.
#[tauri::command]
pub async fn social_stream(app: AppHandle, url: String) -> CmdResult<String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Geçersiz bağlantı".into());
    }
    let root = tauri::Manager::state::<DataDir>(&app).root().to_path_buf();
    tauri::async_runtime::spawn_blocking(move || {
        let mut cmd = crate::downloader::tools::ytdlp(&root);
        cmd.args([
            "--no-playlist",
            "--no-warnings",
            "-f",
            "bestaudio[ext=m4a]/bestaudio/best",
            "-g",
            "--",
            &url,
        ]);
        let out = cmd
            .output()
            .map_err(|_| "yt-dlp bulunamadı; İndirici'den araçları kur".to_string())?;
        let text = String::from_utf8_lossy(&out.stdout);
        text.lines()
            .map(str::trim)
            .find(|l| l.starts_with("http"))
            .map(String::from)
            .ok_or_else(|| {
                crate::downloader::ytdlp::friendly_error(&String::from_utf8_lossy(&out.stderr))
            })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Birlikte dinleme geçici klasörü.
/// Geçici klasörde en çok bu kadar video/şarkı kalır (üçüncüsü açılınca en eskisi silinir).
const SAKLA: usize = 2;
/// Bundan eski olanlar her durumda silinir.
const OMUR: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// Geçici klasörü toplar: şimdi açılan (`simdiki`, dosya adının noktaya kadarki kısmı) korunur ve en yeni sayılır;
/// en yeni [`SAKLA`] taneden fazlası ve 1 günden eskiler silinir. Çalınmakta olan dosya silinemezse sonraki sefere kalır.
pub fn onbellek_topla(dir: &std::path::Path, simdiki: &str) {
    let Ok(d) = std::fs::read_dir(dir) else {
        return;
    };
    let simdi = std::time::SystemTime::now();
    // Aynı videonun dosyaları (ör. `ad.mp4`, `ad.parca.mp4`, `ad.m4a.part`) birlikte sayılır.
    let mut gruplar: std::collections::HashMap<
        String,
        (std::time::SystemTime, Vec<std::path::PathBuf>),
    > = std::collections::HashMap::new();
    for e in d.filter_map(Result::ok) {
        let ad = e
            .file_name()
            .to_string_lossy()
            .split('.')
            .next()
            .unwrap_or("")
            .to_string();
        let zaman = e.metadata().and_then(|m| m.modified()).unwrap_or(simdi);
        let g = gruplar
            .entry(ad)
            .or_insert((std::time::UNIX_EPOCH, Vec::new()));
        g.0 = g.0.max(zaman);
        g.1.push(e.path());
    }
    let mut l: Vec<_> = gruplar.into_iter().collect();
    l.sort_by_key(|(ad, (zaman, _))| (ad != simdiki, std::cmp::Reverse(*zaman)));
    for (i, (ad, (zaman, dosyalar))) in l.into_iter().enumerate() {
        let eski = simdi.duration_since(zaman).is_ok_and(|g| g > OMUR);
        if ad != simdiki && (i >= SAKLA || eski) {
            for f in dosyalar {
                let _ = std::fs::remove_file(f);
            }
        }
    }
}

/// Birlikte dinleme: şarkının sesi (baytlar). YouTube'un doğrudan ses adresini uygulama içinde çalmak bazı
/// bilgisayarlarda "kaynak desteklenmiyor" hatası veriyordu; ses yt-dlp ile geçici klasöre alınır (birkaç saniye,
/// en çok 80 MB) ve oradan çalınır. Son 2 şarkı/video saklanır (aynı şarkıya yeniden katılmak anında olur), üçüncüsü
/// açılınca en eskisi, 1 günden eskiler her durumda silinir. Kullanıcının kütüphanesine bir şey eklenmez.
#[tauri::command]
pub async fn social_stream_audio(
    app: AppHandle,
    url: String,
    video: Option<bool>,
    sayfa: Option<String>,
) -> CmdResult<tauri::ipc::Response> {
    let yol = birlikte_indir(app, url, video.unwrap_or(false), sayfa).await?;
    let bayt = std::fs::read(&yol).map_err(|e| e.to_string())?;
    Ok(tauri::ipc::Response::new(bayt))
}

/// Birlikte dinleme/izleme: hazırlanan dosyanın yolu (oynatıcı doğrudan dosyadan açar; büyük videolar belleğe
/// okunmaz). İndirme sürerken `oda-hazirlik` olayıyla yüzde gönderilir.
#[tauri::command]
pub async fn social_stream_file(
    app: AppHandle,
    url: String,
    video: Option<bool>,
    sayfa: Option<String>,
) -> CmdResult<String> {
    let yol = birlikte_indir(app.clone(), url, video.unwrap_or(false), sayfa).await?;
    if let Some(d) = yol.parent() {
        let _ = tauri::Manager::asset_protocol_scope(&app).allow_directory(d, false);
    }
    Ok(yol.to_string_lossy().into_owned())
}

/// yt-dlp ilerleme satırı: "GMIDILERLEME  37.5%" → 37.5
fn ilerleme_yuzdesi(satir: &str) -> Option<f64> {
    satir
        .strip_prefix("GMIDILERLEME")?
        .trim()
        .trim_end_matches('%')
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|y| y.is_finite())
}

async fn birlikte_indir(
    app: AppHandle,
    url: String,
    video: bool,
    sayfa: Option<String>,
) -> CmdResult<std::path::PathBuf> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Geçersiz bağlantı".into());
    }
    // Eklentiden gelen videolarda sitenin istediği sayfa adresi (Referer).
    let sayfa = sayfa.filter(|s| s.starts_with("https://") || s.starts_with("http://"));
    let root = tauri::Manager::state::<DataDir>(&app).root().to_path_buf();
    tauri::async_runtime::spawn_blocking(move || {
        use std::hash::{Hash, Hasher};
        use std::io::{BufRead, Read};
        let dir = std::env::temp_dir().join("gmid-birlikte");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        url.hash(&mut h);
        // Birlikte izleme: aynı bağlantının görüntülü kopyası ayrı saklanır.
        video.hash(&mut h);
        let ad = format!("{:016x}", h.finish());
        let onceki = std::fs::read_dir(&dir).ok().and_then(|d| {
            d.filter_map(Result::ok).map(|e| e.path()).find(|p| {
                p.file_stem().and_then(|s| s.to_str()) == Some(ad.as_str())
                    && p.extension().is_some_and(|x| x != "part")
            })
        });
        if let Some(p) = onceki {
            // Yeniden açıldı: en yeni sayılsın (1 gün buradan sayılır).
            if let Ok(f) = std::fs::File::options().write(true).open(&p) {
                let _ = f.set_modified(std::time::SystemTime::now());
            }
            onbellek_topla(&dir, &ad);
            return Ok(p);
        }
        let sablon = dir.join(format!("{ad}.%(ext)s"));
        let mut cmd = crate::downloader::tools::ytdlp(&root);
        cmd.args(["--no-playlist", "--no-warnings", "--no-part", "--newline"]);
        cmd.args([
            "--progress-template",
            "download:GMIDILERLEME %(progress._percent_str)s",
        ]);
        if let Some(s) = &sayfa {
            cmd.args(["--referer", s]);
        }
        if video {
            // En çok 720p, tek MP4 (ses + görüntü); uygulamanın oynatıcısı açar.
            cmd.args([
                "--max-filesize",
                "2500M",
                "-f",
                "bv*[height<=720][ext=mp4]+ba[ext=m4a]/b[ext=mp4][height<=720]/b[height<=720]/b",
                "--merge-output-format",
                "mp4",
            ]);
        } else {
            cmd.args([
                "--max-filesize",
                "80M",
                "-f",
                "bestaudio[ext=m4a]/bestaudio[ext=webm]/bestaudio/best",
            ]);
        }
        cmd.args(["--print", "after_move:filepath", "-o"])
            .arg(&sablon)
            .args(["--", &url]);
        cmd.stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let mut cocuk = cmd
            .spawn()
            .map_err(|_| "yt-dlp bulunamadı; İndirici'den araçları kur".to_string())?;
        // Hata çıktısı ayrı okunur (boru dolup yt-dlp takılmasın).
        let mut hata_borusu = cocuk.stderr.take();
        let hata_okuyucu = std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(e) = hata_borusu.as_mut() {
                let _ = e.read_to_string(&mut s);
            }
            s
        });
        let mut son_satir = String::new();
        let mut son_yuzde = -1.0;
        if let Some(o) = cocuk.stdout.take() {
            for satir in std::io::BufReader::new(o).lines().map_while(Result::ok) {
                if let Some(y) = ilerleme_yuzdesi(&satir) {
                    if y - son_yuzde >= 1.0 || y >= 100.0 {
                        son_yuzde = y;
                        let _ = tauri::Emitter::emit(
                            &app,
                            "oda-hazirlik",
                            serde_json::json!({ "url": url, "yuzde": y }),
                        );
                    }
                } else if !satir.trim().is_empty() {
                    son_satir = satir.trim().to_string();
                }
            }
        }
        let _ = cocuk.wait();
        let hata = hata_okuyucu.join().unwrap_or_default();
        let p = Some(std::path::PathBuf::from(&son_satir))
            .filter(|p| p.is_file())
            .ok_or_else(|| crate::downloader::ytdlp::friendly_error(&hata))?;
        // En çok 2 video kalsın, 1 günden eskiler silinsin.
        onbellek_topla(&dir, &ad);
        Ok(p)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Birlikte dinleme odası (indirmeden): bağlantı ya da şarkı adı → kaynak sayfa, başlık, süre, kapak.
/// Ad yazıldıysa YouTube'daki ilk sonuç alınır.
#[derive(Serialize)]
pub struct StreamInfo {
    url: String,
    title: String,
    duration: Option<f64>,
    thumbnail: Option<String>,
}

#[tauri::command]
pub async fn social_resolve(app: AppHandle, query: String) -> CmdResult<StreamInfo> {
    let q = query.trim().to_string();
    if q.is_empty() || q.len() > 500 {
        return Err("Bir YouTube bağlantısı ya da şarkı adı yaz".into());
    }
    let target = if q.starts_with("https://") || q.starts_with("http://") {
        q
    } else {
        format!("ytsearch1:{q}")
    };
    let root = tauri::Manager::state::<DataDir>(&app).root().to_path_buf();
    tauri::async_runtime::spawn_blocking(move || {
        let mut cmd = crate::downloader::tools::ytdlp(&root);
        cmd.args([
            "--no-playlist",
            "--no-warnings",
            "--skip-download",
            "--print",
            "%(webpage_url)s\t%(title)s\t%(duration)s\t%(thumbnail)s",
            "--",
            &target,
        ]);
        let out = cmd
            .output()
            .map_err(|_| "yt-dlp bulunamadı; İndirici'den araçları kur".to_string())?;
        let text = String::from_utf8_lossy(&out.stdout);
        let line = text
            .lines()
            .find(|l| l.starts_with("http"))
            .ok_or_else(|| {
                let e = String::from_utf8_lossy(&out.stderr);
                if e.trim().is_empty() {
                    "Bulunamadı".to_string()
                } else {
                    crate::downloader::ytdlp::friendly_error(&e)
                }
            })?;
        Ok(parse_resolve(line))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn parse_resolve(line: &str) -> StreamInfo {
    let mut p = line.split('\t');
    let url = p.next().unwrap_or_default().trim().to_string();
    let title = p.next().unwrap_or_default().trim().to_string();
    let duration = p.next().and_then(|d| d.trim().parse::<f64>().ok());
    let thumbnail = p
        .next()
        .map(str::trim)
        .filter(|t| t.starts_with("https://"))
        .map(String::from);
    StreamInfo {
        title: if title.is_empty() { url.clone() } else { title },
        url,
        duration,
        thumbnail,
    }
}

/// Topluluk: oyundayken (GMID penceresi önde değilken) gelen mesaj ve bildirimler sağ alttaki kartla gösterilir;
/// oyunun üstünde de görünür, odak almaz. Ekran bildirimleri ayardan kapatılmışsa gösterilmez.
#[tauri::command]
pub fn social_toast(app: AppHandle, icon: String, title: String, text: String) {
    const IKONLAR: [&str; 7] = ["chat", "heart", "flag", "bell", "users", "star", "trophy"];
    let icon = if IKONLAR.contains(&icon.as_str()) {
        icon
    } else {
        "bell".into()
    };
    let kisa = |s: &str, n: usize| s.chars().take(n).collect::<String>();
    crate::overlay::show_toast(&app, &icon, &kisa(&title, 60), kisa(&text, 160));
}

/// Topluluk: paylaşılacak kapak/afiş resminin baytları (arayüz küçültüp sunucuya yükler). Yalnız resim
/// dosyaları, en çok 15 MB.
#[tauri::command]
pub fn social_image(path: String) -> CmdResult<tauri::ipc::Response> {
    let p = std::path::Path::new(&path);
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase();
    if !["jpg", "jpeg", "png", "webp", "gif"].contains(&ext.as_str()) {
        return Err("Resim değil".into());
    }
    let meta = std::fs::metadata(p).map_err(|e| e.to_string())?;
    if meta.len() > 15 * 1024 * 1024 {
        return Err("Resim çok büyük".into());
    }
    Ok(tauri::ipc::Response::new(
        std::fs::read(p).map_err(|e| e.to_string())?,
    ))
}

#[tauri::command]
pub fn open_url(url: String) -> CmdResult<()> {
    if !url.starts_with("https://") {
        return Err("Geçersiz bağlantı".into());
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Dönem özeti (`from`–`to`, ms).
#[tauri::command]
pub async fn wrapped_get(app: AppHandle, from: i64, to: i64) -> CmdResult<crate::wrapped::Wrapped> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        crate::wrapped::compute(&app.state::<Db>(), from, to)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Özet görselini `Ozetler` klasörüne kaydeder ve klasörde gösterir.
#[tauri::command]
pub fn wrapped_save(
    app: AppHandle,
    dir: State<'_, DataDir>,
    name: String,
    png: String,
) -> CmdResult<String> {
    use base64::Engine;
    // data:image/png;base64,… ya da yalnız base64.
    let b64 = png.split_once(',').map_or(png.as_str(), |(_, b)| b);
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|_| "Görsel okunamadı".to_string())?;
    let path = crate::wrapped::save(&dir.folder(Some("Ozetler")), &name, &bytes)?;
    let _ = app.opener().reveal_item_in_dir(&path);
    Ok(path)
}

/// Her şeyde tek arama (Ctrl+K).
#[tauri::command]
pub fn search_all(db: State<'_, Db>, query: String) -> Vec<crate::search::Hit> {
    crate::search::search(&db, &query)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportResult {
    path: String,
    summary: String,
}

#[derive(Serialize)]
pub struct ReportBrief {
    info: String,
    log: Option<String>,
}

/// GMID sunucusuna yollanacak raporun sürüm satırı ve günlüğü (dosya oluşturmaz).
#[tauri::command]
pub async fn report_brief(
    app: AppHandle,
    dir: State<'_, DataDir>,
    with_logs: bool,
) -> CmdResult<ReportBrief> {
    use tauri::Manager;
    let home = app
        .path()
        .home_dir()
        .map(|h| h.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (info, log) = crate::report::brief(dir.root(), &home, with_logs);
    Ok(ReportBrief { info, log })
}

/// Sorun raporu (zip) oluşturur ve klasörde gösterir; panoya konacak özeti döner.
#[tauri::command]
pub fn report_create(
    app: AppHandle,
    dir: State<'_, DataDir>,
    description: String,
    with_logs: bool,
) -> CmdResult<ReportResult> {
    use tauri::Manager;
    let home = app
        .path()
        .home_dir()
        .map(|h| h.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (path, summary) = crate::report::create(dir.root(), &home, &description, with_logs)?;
    let _ = app.opener().reveal_item_in_dir(&path);
    crate::log!("Sorun raporu oluşturuldu");
    Ok(ReportResult { path, summary })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toplama() {
        let dir = std::env::temp_dir().join(format!("gmid-akis-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let yaz = |ad: &str, once: u64| {
            let f = std::fs::File::create(dir.join(ad)).unwrap();
            f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(once))
                .unwrap();
        };
        yaz("a.mp4", 300);
        yaz("b.mp4", 200);
        yaz("b.m4a.part", 200);
        yaz("c.parca.mp4", 0);
        yaz("eski.mp4", 2 * 24 * 3600);
        // c açıldı: c ve en yeni bir tane (b) kalır; a ve 1 günden eski silinir.
        onbellek_topla(&dir, "c");
        let mut kalan: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        kalan.sort();
        assert_eq!(kalan, ["b.m4a.part", "b.mp4", "c.parca.mp4"]);
        // Eski bir videoya dönülse de o korunur.
        onbellek_topla(&dir, "a");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ilerleme() {
        assert_eq!(super::ilerleme_yuzdesi("GMIDILERLEME  37.5%"), Some(37.5));
        assert_eq!(super::ilerleme_yuzdesi("GMIDILERLEME 100%"), Some(100.0));
        assert_eq!(super::ilerleme_yuzdesi("GMIDILERLEME   N/A"), None);
        assert_eq!(super::ilerleme_yuzdesi("C:\\temp\\x.mp4"), None);
    }

    #[test]
    fn resolve_line() {
        let i = parse_resolve(
            "https://www.youtube.com/watch?v=abc\tTarkan - Kuzu Kuzu\t215.0\thttps://i.ytimg.com/vi/abc/hq.jpg",
        );
        assert_eq!(i.url, "https://www.youtube.com/watch?v=abc");
        assert_eq!(i.title, "Tarkan - Kuzu Kuzu");
        assert_eq!(i.duration, Some(215.0));
        assert!(i.thumbnail.is_some());
        let j = parse_resolve("https://x.y/z\t\tNA\tNA");
        assert_eq!(j.title, "https://x.y/z");
        assert_eq!(j.duration, None);
        assert_eq!(j.thumbnail, None);
    }
}
