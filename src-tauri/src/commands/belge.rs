// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Belge dönüştürme komutları.

use crate::belge::{self, office, Belge, Item, Job};
use crate::paths::DataDir;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

type CmdResult<T> = Result<T, String>;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocProbe {
    path: String,
    name: String,
    size: u64,
    ext: String,
    kind: &'static str,
    targets: Vec<&'static str>,
}

#[tauri::command]
pub fn belge_probe(paths: Vec<String>) -> Vec<DocProbe> {
    paths
        .into_iter()
        .filter(|p| Path::new(p).is_file())
        .map(|p| {
            let path = PathBuf::from(&p);
            let ext = belge::ext(&path);
            DocProbe {
                name: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                size: std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
                kind: belge::kind(&ext),
                targets: belge::targets_for(&ext),
                ext,
                path: p,
            }
        })
        .collect()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocStatus {
    pdfium: bool,
    pandoc: bool,
    pandoc_mb: u32,
    ocr: bool,
    office: office::Apps,
}

#[tauri::command]
pub async fn belge_status(dir: State<'_, DataDir>) -> CmdResult<DocStatus> {
    let root = dir.root().to_path_buf();
    tauri::async_runtime::spawn_blocking(move || DocStatus {
        pdfium: belge::pdf::ready(&root),
        pandoc: belge::pandoc::ready(&root),
        pandoc_mb: belge::pandoc::MB,
        ocr: belge::ocr::available(),
        office: office::apps(),
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn belge_start(
    app: AppHandle,
    dir: State<'_, DataDir>,
    b: State<'_, Belge>,
    items: Vec<Item>,
) -> Vec<String> {
    b.enqueue(&app, dir.root().to_path_buf(), items)
}

#[tauri::command]
pub fn belge_list(b: State<'_, Belge>) -> Vec<Job> {
    b.list()
}

#[tauri::command]
pub fn belge_cancel(app: AppHandle, b: State<'_, Belge>, id: String) {
    b.cancel(&app, &id);
}

#[tauri::command]
pub fn belge_clear(app: AppHandle, b: State<'_, Belge>) {
    b.clear(&app);
}

#[tauri::command]
pub fn belge_reveal(app: AppHandle, b: State<'_, Belge>, id: String) -> CmdResult<()> {
    let p = b.output_of(&id).ok_or("Dosya bulunamadı.")?;
    app.opener()
        .reveal_item_in_dir(p)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn belge_open(app: AppHandle, b: State<'_, Belge>, id: String) -> CmdResult<()> {
    let p = b.output_of(&id).ok_or("Dosya bulunamadı.")?;
    app.opener()
        .open_path(p.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Sayfa sıralama için küçük resimler (data URL). PDF motoru yoksa önce indirilir (~4 MB).
#[tauri::command]
pub async fn belge_thumbs(dir: State<'_, DataDir>, path: String) -> CmdResult<Vec<String>> {
    use base64::Engine;
    let root = dir.root().to_path_buf();
    tauri::async_runtime::spawn_blocking(move || {
        if !belge::pdf::ready(&root) {
            belge::pdf::ensure(&root, |_, _| {})?;
        }
        let imgs = belge::pdf::thumbs(&root, Path::new(&path), 180)?;
        Ok(imgs
            .into_iter()
            .map(|b| {
                format!(
                    "data:image/jpeg;base64,{}",
                    base64::engine::general_purpose::STANDARD.encode(b)
                )
            })
            .collect())
    })
    .await
    .map_err(|e| e.to_string())?
}
