// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Sesle yazma: durum, ayarların uygulanması ve kurulum.

use crate::dictation::{self, engine, Dictation, Status};
use crate::paths::DataDir;
use crate::transcript::whisper;
use tauri::{AppHandle, Manager};

type CmdResult<T> = Result<T, String>;

async fn blocking<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppHandle) -> T + Send + 'static,
) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(move || f(&app))
        .await
        .map_err(|e| e.to_string())
}

// Durum ve ayar uygulama ana iş parçacığında çalışmasın: Whisper yüklenirken (ekran kartında dakikaları
// bulabilir) pencere donmasın.
#[tauri::command]
pub async fn dictation_status(app: AppHandle) -> CmdResult<Status> {
    blocking(app, |app| app.state::<Dictation>().status(app)).await
}

/// Ayarlar kaydedildikten sonra çağrılır: açıp kapatır, sunucular yeni ayarla yeniden başlar.
#[tauri::command]
pub async fn dictation_apply(app: AppHandle) -> CmdResult<Status> {
    blocking(app, |app| {
        dictation::apply(app);
        app.state::<Dictation>().status(app)
    })
    .await
}

/// Üst çubuktaki düğme: açar/kapatır, yeni durumu döner.
#[tauri::command]
pub async fn dictation_toggle(app: AppHandle) -> CmdResult<bool> {
    blocking(app, dictation::toggle).await
}

/// `part`: "whisper" (seçili model + program) | "gpu" (NVIDIA hızlandırma) | "llm" (toparlayıcı)
#[tauri::command]
pub async fn dictation_install(app: AppHandle, part: String) -> CmdResult<Status> {
    blocking(app, move |app| {
        let root = app.state::<DataDir>().root().to_path_buf();
        match part.as_str() {
            "whisper" => {
                let model: String = app
                    .state::<crate::db::Db>()
                    .setting_json(whisper::MODEL_KEY)
                    .unwrap_or_else(|| "turbo".into());
                whisper::install(app, &root, &model)?
            }
            "gpu" => {
                // Çalışan sunucu kendi dosyasını kilitler: güncellerken önce kapanır.
                let d = app.state::<Dictation>();
                d.engine.shutdown();
                whisper::install_cuda(app, &root)?;
                // Yeni kurulan sürümü denesin.
                *d.engine
                    .gpu_failed
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = None;
                d.engine.shutdown();
            }
            "llm" => engine::install_llm(app, &root)?,
            _ => return Err("Bilinmeyen parça".to_string()),
        }
        Ok(app.state::<Dictation>().status(app))
    })
    .await?
}

/// Modelleri şimdi yükler; bittiğinde (NVIDIA ile mi çalıştığı dahil) durumu döner.
#[tauri::command]
pub async fn dictation_warm_up(app: AppHandle) -> CmdResult<Status> {
    blocking(app, |app| {
        app.state::<Dictation>().engine.retry_gpu();
        dictation::warm_up(app);
        app.state::<Dictation>().status(app)
    })
    .await
}

/// Öğrenen sözlük.
#[tauri::command]
pub fn dictation_rules(db: tauri::State<'_, crate::db::Db>) -> Vec<dictation::vocab::Rule> {
    dictation::vocab::rules(&db)
}

#[tauri::command]
pub fn dictation_rule_add(
    db: tauri::State<'_, crate::db::Db>,
    from: String,
    to: String,
) -> CmdResult<Vec<dictation::vocab::Rule>> {
    dictation::vocab::add(&db, &from, &to)
}

#[tauri::command]
pub fn dictation_rule_remove(
    db: tauri::State<'_, crate::db::Db>,
    from: String,
) -> CmdResult<Vec<dictation::vocab::Rule>> {
    dictation::vocab::remove(&db, &from)
}

/// "Bunu böyle mi yazayım?" kartına yanıt.
#[tauri::command]
pub fn dictation_learn(app: AppHandle, id: u64, accept: bool) -> CmdResult<()> {
    app.state::<Dictation>().answer(&app, id, accept)
}

/// Son diktelerden birinin düzeltilmiş hali: öğrenilecek "şu → bu" önerileri.
#[tauri::command]
pub fn dictation_correct(app: AppHandle, at: i64, text: String) -> Vec<(String, String)> {
    app.state::<Dictation>().correct(&app, at, &text)
}

#[tauri::command]
pub fn dictation_inserted(id: u64, ok: bool) {
    crate::dictation::inserted(id, ok);
}
