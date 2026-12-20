// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Sticker yapıcı komutları.

use crate::{paths::DataDir, sticker};
use std::path::PathBuf;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{AppHandle, State};

type CmdResult<T> = Result<T, String>;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetState {
    id: &'static str,
    ready: bool,
    size: u64,
}

#[tauri::command]
pub fn sticker_status(dir: State<'_, DataDir>) -> Vec<AssetState> {
    sticker::ASSETS
        .iter()
        .map(|a| AssetState {
            id: a.id,
            ready: sticker::ready(dir.root(), a.id),
            size: a.size,
        })
        .collect()
}

#[tauri::command]
pub async fn sticker_download(
    app: AppHandle,
    dir: State<'_, DataDir>,
    ids: Vec<String>,
) -> CmdResult<()> {
    let root = dir.root().to_path_buf();
    tauri::async_runtime::spawn_blocking(move || sticker::download(&app, &root, &ids))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn sticker_asset(dir: State<'_, DataDir>, id: String) -> CmdResult<Response> {
    let root = dir.root().to_path_buf();
    tauri::async_runtime::spawn_blocking(move || sticker::read(&root, &id).map(Response::new))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn sticker_frames(
    app: AppHandle,
    dir: State<'_, DataDir>,
    path: String,
    start: f64,
    dur: f64,
    fps: u32,
    max: u32,
) -> CmdResult<sticker::Frames> {
    let ff = crate::karaoke::ffmpeg_path(&app)?;
    let root = dir.root().to_path_buf();
    tauri::async_runtime::spawn_blocking(move || {
        sticker::clean_old(&root);
        sticker::frames(
            &ff,
            &root,
            &PathBuf::from(path),
            start,
            dur,
            fps,
            max.clamp(64, 1024),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Bir karenin baytları (`dir` içindeki fNNNN.png).
#[tauri::command]
pub fn sticker_frame(dir: State<'_, DataDir>, work: String, index: u32) -> CmdResult<Response> {
    let w = sticker::work_dir(dir.root(), &work)?;
    std::fs::read(w.join(format!("f{index:04}.png")))
        .map(Response::new)
        .map_err(|e| e.to_string())
}

/// Kesilmiş kare (PNG baytları). Başlıklar: `work`, `index`.
#[tauri::command]
pub fn sticker_put(dir: State<'_, DataDir>, request: Request<'_>) -> CmdResult<()> {
    let InvokeBody::Raw(data) = request.body() else {
        return Err("Geçersiz veri".into());
    };
    let h = |k: &str| {
        request
            .headers()
            .get(k)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
            .ok_or_else(|| format!("{k} yok"))
    };
    let work = sticker::work_dir(dir.root(), &crate::commands::photo::uri_decode(&h("work")?))?;
    let index: u32 = h("index")?.parse().map_err(|_| "Geçersiz sıra")?;
    // Yeni kayıt ilk kareden başlar: önceki (daha çok kareli) kaydın kareleri araya karışmasın.
    if index == 1 {
        for e in std::fs::read_dir(&work).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with('o') && n.ends_with(".png") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    std::fs::write(work.join(format!("o{index:04}.png")), data).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn sticker_encode(
    app: AppHandle,
    dir: State<'_, DataDir>,
    work: String,
    fps: u32,
    fmt: String,
    quality: u8,
    out: String,
) -> CmdResult<u64> {
    let ff = crate::karaoke::ffmpeg_path(&app)?;
    let w = sticker::work_dir(dir.root(), &work)?;
    let out = PathBuf::from(out);
    let ext = out
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase();
    if ext != fmt || !["gif", "webp", "webm"].contains(&ext.as_str()) {
        return Err("Geçersiz dosya adı".into());
    }
    tauri::async_runtime::spawn_blocking(move || sticker::encode(&ff, &w, fps, &fmt, quality, &out))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn sticker_cleanup(dir: State<'_, DataDir>, work: String) {
    if let Ok(w) = sticker::work_dir(dir.root(), &work) {
        let _ = std::fs::remove_dir_all(w);
    }
}

/// Videonun tek karesi (PNG). Kliplerim → "Bu kareyi düzenle".
#[tauri::command]
pub async fn video_still(app: AppHandle, path: String, t: f64) -> CmdResult<Response> {
    let ff = crate::karaoke::ffmpeg_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        sticker::still(&ff, &PathBuf::from(path), t).map(Response::new)
    })
    .await
    .map_err(|e| e.to_string())?
}
