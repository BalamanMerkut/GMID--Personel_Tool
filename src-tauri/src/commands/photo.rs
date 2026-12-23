// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Fotoğraf düzenleyici: resim dosyasını okuma ve düzenlenmiş resmi kaydetme.
//! Tarayıcının açamadığı biçimler (TIFF, HEIC, TGA…) FFmpeg ile PNG'ye çevrilip verilir.

use std::path::Path;
use std::process::{Command, Stdio};
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::AppHandle;

type CmdResult<T> = Result<T, String>;

/// Arayüzün doğrudan açabildiği biçimler.
const NATIVE: &[&str] = &[
    "jpg", "jpeg", "jfif", "png", "webp", "gif", "bmp", "avif", "ico",
];
/// FFmpeg ile PNG'ye çevrilerek açılanlar.
const VIA_FFMPEG: &[&str] = &["tif", "tiff", "heic", "heif", "tga", "dds", "psd", "jxl"];
const SAVE: &[&str] = &["png", "jpg", "jpeg", "webp", "pdf"];
const MAX: u64 = 150 * 1024 * 1024;

fn ext(p: &Path) -> String {
    p.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase()
}

#[tauri::command]
pub async fn photo_read(app: AppHandle, path: String) -> CmdResult<Response> {
    let p = std::path::PathBuf::from(&path);
    let e = ext(&p);
    let len = std::fs::metadata(&p).map_err(|e| e.to_string())?.len();
    if len > MAX {
        return Err("Resim çok büyük (150 MB üstü).".into());
    }
    if NATIVE.contains(&e.as_str()) {
        return Ok(Response::new(std::fs::read(&p).map_err(|e| e.to_string())?));
    }
    if !VIA_FFMPEG.contains(&e.as_str()) {
        return Err("Bu dosya bir resim değil ya da desteklenmiyor.".into());
    }
    let ff = crate::karaoke::ffmpeg_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut cmd = Command::new(ff);
        cmd.args(["-hide_banner", "-nostdin", "-loglevel", "error", "-i"])
            .arg(&p)
            .args(["-frames:v", "1", "-f", "image2pipe", "-c:v", "png", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        crate::util::hide_console(&mut cmd);
        let out = cmd.output().map_err(|e| e.to_string())?;
        if out.stdout.is_empty() {
            return Err("Resim açılamadı.".to_string());
        }
        Ok(Response::new(out.stdout))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Gövde: resmin baytları. `path` başlığı: kaydedilecek yol (URI kodlu). Yalnız PNG/JPG/WEBP/PDF.
#[tauri::command]
pub fn photo_save(request: Request<'_>) -> CmdResult<()> {
    let InvokeBody::Raw(data) = request.body() else {
        return Err("Geçersiz veri".into());
    };
    let raw = request
        .headers()
        .get("path")
        .and_then(|v| v.to_str().ok())
        .ok_or("Yol yok")?;
    let path = uri_decode(raw);
    let p = Path::new(&path);
    if !SAVE.contains(&ext(p).as_str()) {
        return Err("Yalnız PNG, JPG, WEBP ya da PDF kaydedilebilir.".into());
    }
    if !p.parent().is_some_and(|d| d.is_dir()) {
        return Err("Klasör bulunamadı.".into());
    }
    std::fs::write(p, data).map_err(|e| e.to_string())
}

/// A4 Sayfa'dan kaydedilen PDF'i açar ya da klasöründe gösterir. Yalnız var olan PDF dosyası.
#[tauri::command]
pub fn photo_pdf_ac(app: AppHandle, path: String, goster: bool) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let p = Path::new(&path);
    if ext(p) != "pdf" || !p.is_file() {
        return Err("PDF bulunamadı; taşınmış ya da silinmiş olabilir.".into());
    }
    if goster {
        app.opener().reveal_item_in_dir(p)
    } else {
        app.opener().open_path(&path, None::<&str>)
    }
    .map_err(|e| e.to_string())
}

/// Bilgisayara bağlı tarayıcılar.
#[tauri::command]
pub async fn tara_liste() -> CmdResult<Vec<crate::tara::Tarayici>> {
    tauri::async_runtime::spawn_blocking(crate::tara::liste)
        .await
        .map_err(|e| e.to_string())?
}

/// Camdaki sayfayı tarar; resmin baytları. Hiçbir yere kaydedilmez.
#[tauri::command]
pub async fn tara_baslat(aygit: String, dpi: u32, en: f64, boy: f64) -> CmdResult<Response> {
    tauri::async_runtime::spawn_blocking(move || crate::tara::tara(&aygit, dpi, en, boy))
        .await
        .map_err(|e| e.to_string())?
        .map(Response::new)
}

#[tauri::command]
pub fn tara_iptal() {
    crate::tara::iptal();
}

/// Tarayıcı bulunamayınca: Windows'un "Yazıcılar ve tarayıcılar" sayfası.
#[tauri::command]
pub fn tara_ayar(app: AppHandle) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url("ms-settings:printers", None::<&str>)
        .map_err(|e| e.to_string())
}

/// `encodeURIComponent` ile kodlanmış yolu çözer.
pub(crate) fn uri_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn decodes_uri_paths() {
        assert_eq!(
            super::uri_decode("C%3A%5CResimler%5C%C5%9Fehir%20foto.png"),
            "C:\\Resimler\\şehir foto.png"
        );
    }
}
