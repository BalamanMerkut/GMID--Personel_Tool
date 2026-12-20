// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Dönüştürücü komutları.

use crate::convert::{targets_for, Converter, Item, Job, Probe};
use std::path::PathBuf;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

type CmdResult<T> = Result<T, String>;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeView {
    #[serde(flatten)]
    probe: Probe,
    targets: Vec<&'static str>,
}

#[tauri::command]
pub async fn convert_probe(
    app: AppHandle,
    conv: State<'_, Converter>,
    paths: Vec<String>,
) -> CmdResult<Vec<ProbeView>> {
    let ff = crate::karaoke::ffmpeg_path(&app)?;
    let conv = conv.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        paths
            .iter()
            .filter(|p| std::path::Path::new(p).is_file())
            .map(|p| {
                let probe = conv.probe(&ff, &PathBuf::from(p));
                ProbeView {
                    targets: targets_for(&probe.kind),
                    probe,
                }
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn convert_start(
    app: AppHandle,
    conv: State<'_, Converter>,
    items: Vec<Item>,
) -> CmdResult<Vec<String>> {
    let ff = crate::karaoke::ffmpeg_path(&app)?;
    let conv = conv.inner().clone();
    tauri::async_runtime::spawn_blocking(move || conv.enqueue(&app, ff, items))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn convert_list(conv: State<'_, Converter>) -> Vec<Job> {
    conv.list()
}

#[tauri::command]
pub fn convert_cancel(app: AppHandle, conv: State<'_, Converter>, id: String) {
    conv.cancel(&app, &id);
}

#[tauri::command]
pub fn convert_clear(app: AppHandle, conv: State<'_, Converter>) {
    conv.clear(&app);
}

#[tauri::command]
pub fn convert_reveal(app: AppHandle, conv: State<'_, Converter>, id: String) -> CmdResult<()> {
    let p = conv.output_of(&id).ok_or("Dosya bulunamadı.")?;
    app.opener()
        .reveal_item_in_dir(p)
        .map_err(|e| e.to_string())
}
