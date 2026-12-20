// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Ses düzenleyici komutları.

use crate::sesduz;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::AppHandle;

type CmdResult<T> = Result<T, String>;

fn body(request: &Request<'_>) -> CmdResult<Vec<u8>> {
    match request.body() {
        InvokeBody::Raw(d) => Ok(d.clone()),
        _ => Err("Geçersiz veri".into()),
    }
}

fn header(request: &Request<'_>, k: &str) -> CmdResult<String> {
    request
        .headers()
        .get(k)
        .and_then(|v| v.to_str().ok())
        .map(crate::commands::photo::uri_decode)
        .ok_or_else(|| format!("{k} yok"))
}

/// Dosyayı WAV olarak açar (videonun sesi de olur).
#[tauri::command]
pub async fn ses_load(app: AppHandle, path: String) -> CmdResult<Response> {
    let ff = crate::karaoke::ffmpeg_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        sesduz::load(&ff, std::path::Path::new(&path)).map(Response::new)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Gövde: WAV. Başlıklar: `semitones`, `tempo`.
#[tauri::command]
pub async fn ses_fx(app: AppHandle, request: Request<'_>) -> CmdResult<Response> {
    let ff = crate::karaoke::ffmpeg_path(&app)?;
    let wav = body(&request)?;
    let st: f64 = header(&request, "semitones")?
        .parse()
        .map_err(|_| "Geçersiz perde")?;
    let tempo: f64 = header(&request, "tempo")?
        .parse()
        .map_err(|_| "Geçersiz hız")?;
    tauri::async_runtime::spawn_blocking(move || {
        sesduz::fx(&ff, &wav, st, tempo).map(Response::new)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Gövde: WAV. Başlık: `path` (uzantı biçimi belirler).
#[tauri::command]
pub async fn ses_save(app: AppHandle, request: Request<'_>) -> CmdResult<()> {
    let ff = crate::karaoke::ffmpeg_path(&app)?;
    let wav = body(&request)?;
    let path = header(&request, "path")?;
    tauri::async_runtime::spawn_blocking(move || {
        sesduz::save(&ff, &wav, std::path::Path::new(&path))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Klibin yanındaki ayrı ses dosyaları: [(ad, yol)].
#[tauri::command]
pub fn ses_tracks(path: String) -> Vec<(String, String)> {
    sesduz::side_tracks(std::path::Path::new(&path))
}
