// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Karakter sesi hazırlama komutları (Ses Değiştirici ekranı).

use super::CmdResult;
use crate::karakter::{self, Karakter};
use crate::karaoke::Karaoke;
use crate::paths::DataDir;
use std::path::Path;
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub fn karakter_liste(dir: State<'_, DataDir>) -> Vec<Karakter> {
    karakter::liste(dir.root())
}

#[tauri::command]
pub fn karakter_yeni(dir: State<'_, DataDir>, ad: String) -> CmdResult<Karakter> {
    karakter::yeni(dir.root(), &ad)
}

/// Kaynaktan konuşma parçalarını çıkarıp ekler (uzun sürer; ilerleme `karaoke-progress` olayıyla).
#[tauri::command]
pub async fn karakter_ekle(
    app: AppHandle,
    id: String,
    path: String,
    ayir: bool,
) -> CmdResult<Karakter> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = app.state::<DataDir>().root().to_path_buf();
        karakter::ekle(
            &app,
            &app.state::<Karaoke>(),
            &root,
            &id,
            Path::new(&path),
            ayir,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn karakter_ad(dir: State<'_, DataDir>, id: String, ad: String) -> CmdResult<Karakter> {
    karakter::adlandir(dir.root(), &id, &ad)
}

#[tauri::command]
pub fn karakter_parca_sil(
    dir: State<'_, DataDir>,
    id: String,
    dosya: String,
) -> CmdResult<Karakter> {
    karakter::parca_sil(dir.root(), &id, &dosya)
}

#[tauri::command]
pub fn karakter_sil(dir: State<'_, DataDir>, id: String) -> CmdResult<()> {
    karakter::sil(dir.root(), &id)
}
