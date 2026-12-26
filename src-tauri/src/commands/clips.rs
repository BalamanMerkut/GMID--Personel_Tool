// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Klipler.

use crate::clips::{self, Clip, Clips, RootInfo};
use crate::db::Db;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

type CmdResult<T> = Result<T, String>;

#[tauri::command]
pub fn clips_list(db: State<'_, Db>) -> CmdResult<Vec<Clip>> {
    clips::list(&db)
}

#[tauri::command]
pub fn clips_roots(app: AppHandle) -> Vec<RootInfo> {
    clips::root_infos(&app)
}

/// Klasör ayarı değişince ya da "Yeniden tara" ile hemen bir tur.
#[tauri::command]
pub async fn clips_rescan(app: AppHandle) -> CmdResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Clips>().scan(&app);
        let _ = app.emit("clips-changed", ());
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clips_set_favorite(app: AppHandle, id: String, on: bool) -> CmdResult<()> {
    clips::set_favorite(&app.state::<Db>(), &id, on)?;
    let _ = app.emit("clips-changed", ());
    Ok(())
}

#[tauri::command]
pub fn clips_rename(app: AppHandle, id: String, title: String) -> CmdResult<()> {
    clips::rename(&app.state::<Db>(), &id, &title)?;
    let _ = app.emit("clips-changed", ());
    Ok(())
}

#[tauri::command]
pub fn clips_set_game(app: AppHandle, id: String, game: Option<String>) -> CmdResult<()> {
    clips::set_game(&app.state::<Db>(), &id, game.as_deref())?;
    let _ = app.emit("clips-changed", ());
    Ok(())
}

#[tauri::command]
pub fn clips_delete(app: AppHandle, id: String) -> CmdResult<()> {
    clips::delete(&app.state::<Db>(), &id)?;
    let _ = app.emit("clips-changed", ());
    Ok(())
}

#[tauri::command]
pub fn clips_open(app: AppHandle, id: String) -> CmdResult<()> {
    let c = clips::get(&app.state::<Db>(), &id)?;
    app.opener()
        .open_path(c.path, None::<&str>)
        .map_err(|e| format!("Açılamadı: {e}"))
}

#[tauri::command]
pub fn clips_reveal(app: AppHandle, id: String) -> CmdResult<()> {
    let c = clips::get(&app.state::<Db>(), &id)?;
    app.opener()
        .reveal_item_in_dir(c.path)
        .map_err(|e| format!("Klasör açılamadı: {e}"))
}

/// Discord'a sığan kopya (ya da zaten sığıyorsa kendisi) panoya; ilerleme "clip-fit" olayıyla.
#[tauri::command]
pub async fn clips_fit_discord(
    app: AppHandle,
    id: String,
    options: Option<clips::FitOptions>,
) -> CmdResult<clips::FitResult> {
    tauri::async_runtime::spawn_blocking(move || {
        let opts = options.unwrap_or_else(|| clips::saved_options(&app.state::<Db>()));
        app.state::<Clips>().fit_discord(&app, &id, opts)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Sıkıştır: görüntü kalitesi korunarak küçültülmüş kopya klibin yanına; ilerleme "clip-fit" olayıyla.
#[tauri::command]
pub async fn clips_compress(app: AppHandle, id: String) -> CmdResult<(String, u64, u64)> {
    tauri::async_runtime::spawn_blocking(move || app.state::<Clips>().compress(&app, &id))
        .await
        .map_err(|e| e.to_string())?
}

/// Akış'ta paylaşma isteği (paylaşım penceresinden).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareRequest {
    id: String,
    server: String,
    token: String,
    title: Option<String>,
    game: Option<String>,
    /// Kısa açıklama.
    note: Option<String>,
    /// Seçilen bölüm (saniye); yoksa klibin tamamı.
    start: Option<f64>,
    end: Option<f64>,
}

/// Klibi Akış'ta paylaş: (istenirse kırpılıp) küçültülür (H.264, en çok 50 MB; ilerleme "clip-fit"
/// olayıyla), sonra GMID sunucusuna yüklenir. Akışta 7 gün görünür; aldığı beğeniler profilde kalır.
#[tauri::command]
pub async fn clips_share_social(
    app: AppHandle,
    request: ShareRequest,
) -> CmdResult<serde_json::Value> {
    tauri::async_runtime::spawn_blocking(move || {
        let r = request;
        let clip = clips::lookup(&app.state::<Db>(), &r.id)?;
        if clip.kind != "clip" {
            return Err("Yalnız video klipler paylaşılabilir".to_string());
        }
        let (hazir, kapak) = app
            .state::<Clips>()
            .fit_for_share(&app, &r.id, r.start, r.end)?;
        let ad = r
            .title
            .filter(|t| !t.trim().is_empty())
            .or(clip.title.clone())
            .unwrap_or(clip.name.clone());
        // Kırpıldıysa seçilen bölümün uzunluğu.
        let sure = r
            .end
            .or(clip.duration)
            .map(|e| (e - r.start.unwrap_or(0.0).max(0.0)).max(0.0));
        let bilgi = crate::social::KlipBilgi {
            ad: &ad,
            oyun: r.game.as_deref(),
            not: r.note.as_deref(),
            sure,
        };
        let sonuc = crate::social::klip_yukle(
            &r.server,
            &r.token,
            std::path::Path::new(&hazir.path),
            kapak
                .as_deref()
                .or(clip.thumb.as_deref().map(std::path::Path::new)),
            &bilgi,
        );
        // Yüklenen kopya ve kapağı artık gerekmiyor (klibin kendisi yerinde duruyor).
        if !hazir.original {
            let _ = std::fs::remove_file(&hazir.path);
        }
        if let Some(k) = kapak {
            let _ = std::fs::remove_file(k);
        }
        sonuc
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Seçime göre beklenen çözünürlük, kare hızı ve netlik.
#[tauri::command]
pub fn clips_plan(
    db: State<'_, Db>,
    id: String,
    options: clips::FitOptions,
) -> CmdResult<crate::clips::media::Plan> {
    Clips::plan(&db, &id, &options)
}

/// "Discord'a hazırla" seçenekleri (seçime göre: boyut, çözünürlük, kare hızı, beklenen netlik).
#[tauri::command]
pub async fn clips_choices(
    app: AppHandle,
    id: String,
    start: Option<f64>,
    end: Option<f64>,
) -> CmdResult<Vec<clips::Choice>> {
    tauri::async_runtime::spawn_blocking(move || Clips::choices(&app, &id, start, end))
        .await
        .map_err(|e| e.to_string())?
}

/// Hazırlanan kopyayı yeniden panoya koyar (yalnız "Discord'a Hazır" klasöründekiler).
#[tauri::command]
pub fn clips_ready_copy(app: AppHandle, path: String) -> CmdResult<()> {
    clips::copy_ready(&app, &path)
}

/// Hazırlanan kopyayı klasöründe gösterir.
#[tauri::command]
pub fn clips_ready_reveal(app: AppHandle, path: String) -> CmdResult<()> {
    let p = clips::ready_path(&app, &path)?;
    app.opener()
        .reveal_item_in_dir(p)
        .map_err(|e| format!("Klasör açılamadı: {e}"))
}

// ---- Altın Salonu özür cezası (sesli komut dinleyicisiyle "özür dilerim" sayılır) ----

/// Özür dinlemeyi açar/kapatır.
#[tauri::command]
pub fn ozur_dinle(acik: bool) {
    crate::replay::voice::ozur_ac(acik);
}

#[derive(serde::Serialize)]
pub struct OzurDurum {
    sayi: u32,
    durum: Option<String>,
}

/// Açıldığından beri duyulan "özür dilerim" sayısı ve dinleyicinin durumu ("Dinliyor…", hata).
#[tauri::command]
pub fn ozur_sayaci() -> OzurDurum {
    let (sayi, durum) = crate::replay::voice::ozur_durum();
    OzurDurum { sayi, durum }
}

/// Sesli komut dinleyicisi şu an ne duyuyor (ayar ekranındaki ses çubuğu).
#[tauri::command]
pub fn voice_canli() -> crate::replay::voice::CanliDurum {
    crate::replay::voice::canli()
}

/// Uşağa adını (ya da klip cümlesini) öğretme: mikrofondan bir söyleyiş bekler, izini döner.
#[tauri::command]
pub async fn voice_ornek(ne: String) -> CmdResult<Vec<i32>> {
    tauri::async_runtime::spawn_blocking(move || crate::replay::voice::ornek_al(&ne))
        .await
        .map_err(|e| e.to_string())?
}

/// Uşağın sesini dinletir (ayar ekranı).
#[tauri::command]
pub fn usak_dinlet(app: AppHandle) {
    crate::replay::usak_ses::cal(&app, "merhaba");
}

/// Alınan söyleyişleri saklar.
#[tauri::command]
pub fn voice_ogret(app: AppHandle, ne: String, iz: Vec<Vec<i32>>) -> CmdResult<()> {
    crate::replay::voice::ogret(&app.state::<crate::db::Db>(), &ne, iz)
}

/// Kendi sesli komutunu dener (ayar ekranındaki "Dene"): bağlantıyı ya da programı açar.
#[tauri::command]
pub fn voice_custom_run(kind: String, target: String) -> CmdResult<()> {
    crate::replay::voice::run_custom(&kind, &target)
}

// ---- Klip kaydı (son X dakikayı kaydet) ----

/// Ana iş parçacığında çalışmasın: kayıt başlarken bile pencere donmasın.
#[tauri::command]
pub async fn replay_status(app: AppHandle) -> CmdResult<crate::replay::Status> {
    tauri::async_runtime::spawn_blocking(move || app.state::<crate::replay::Replay>().status(&app))
        .await
        .map_err(|e| e.to_string())
}

/// Klip kaydını açar/kapatır (ayar olarak kalır: uygulama açılınca da öyle başlar).
fn set_enabled(app: &AppHandle, on: bool) -> CmdResult<crate::replay::Status> {
    let mut s = crate::replay::settings(app);
    s.enabled = on;
    crate::replay::set_settings(app, s)
}

#[tauri::command]
pub async fn replay_start(app: AppHandle) -> CmdResult<crate::replay::Status> {
    tauri::async_runtime::spawn_blocking(move || set_enabled(&app, true))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn replay_stop(app: AppHandle) -> CmdResult<crate::replay::Status> {
    tauri::async_runtime::spawn_blocking(move || set_enabled(&app, false))
        .await
        .map_err(|e| e.to_string())?
}

/// Klip klasörünü (`Videolar\GMID`) açar.
#[tauri::command]
pub fn replay_open_folder(app: AppHandle) -> CmdResult<()> {
    let dir = app
        .path()
        .video_dir()
        .map_err(|e| e.to_string())?
        .join("GMID");
    let _ = std::fs::create_dir_all(&dir);
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| format!("Klasör açılamadı: {e}"))
}

#[tauri::command]
pub fn replay_save(app: AppHandle) {
    crate::replay::save_clip(&app);
}

#[tauri::command]
pub async fn replay_set_settings(
    app: AppHandle,
    settings: crate::replay::Settings,
) -> CmdResult<crate::replay::Status> {
    tauri::async_runtime::spawn_blocking(move || crate::replay::set_settings(&app, settings))
        .await
        .map_err(|e| e.to_string())?
}
