// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Windows açılınca sunucu da açılsın: bilgisayar yeniden başlayınca bot ve salon kapalı kalmasın. Yalnız yönetici
//! GMID Tool'dan açar; kullanıcının kendi başlangıç listesine (HKCU … Run) tek satır yazılır, kapatınca silinir.

use crate::api::{hata, Sonuc};
use crate::{tunel, Sunucu};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde_json::json;
use std::path::Path;
use std::sync::Arc;

const YER: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const AD: &str = "GMID Sunucusu";

/// Başlangıçta çalışacak komut: pencere küçük açılır. Veritabanı çalışılan klasörde arandığı için klasör de verilir
/// (yoksa Windows başka bir klasörde, boş bir veritabanıyla başlatırdı).
fn komut(exe: &Path, klasor: &Path) -> String {
    format!(
        "cmd.exe /c start \"{AD}\" /min /d \"{}\" \"{}\"",
        klasor.display(),
        exe.display()
    )
}

fn reg(args: &[&str]) -> Result<(), String> {
    let mut c = std::process::Command::new("reg");
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // pencere açma
    }
    let o = c.output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

fn acik() -> bool {
    cfg!(windows) && reg(&["query", YER, "/v", AD]).is_ok()
}

fn yaz() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let klasor = std::env::current_dir().map_err(|e| e.to_string())?;
    let k = komut(&exe, &klasor);
    reg(&["add", YER, "/v", AD, "/t", "REG_SZ", "/d", &k, "/f"])
}

/// Açılışta: program başka klasöre taşındıysa başlangıç satırı yeni yerini göstersin.
pub fn tazele() {
    if acik() {
        if let Err(e) = yaz() {
            eprintln!("Windows başlangıç kaydı yenilenemedi: {e}");
        }
    }
}

fn gorunum(acik: bool) -> Sonuc {
    Ok(Json(json!({ "destekli": cfg!(windows), "acik": acik })))
}

async fn arkada<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, (StatusCode, Json<serde_json::Value>)> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| hata(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

/// GET /api/acilis (yönetici)
pub async fn durum(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    tunel::yonetici(&s, &h)?;
    gorunum(arkada(acik).await?)
}

/// POST /api/acilis {acik} (yönetici)
pub async fn ayarla(
    State(s): State<Arc<Sunucu>>,
    h: HeaderMap,
    Json(i): Json<tunel::AcIstek>,
) -> Sonuc {
    tunel::yonetici(&s, &h)?;
    if !cfg!(windows) {
        return Err(hata(StatusCode::BAD_REQUEST, "Yalnız Windows'ta"));
    }
    arkada(move || {
        if i.acik {
            yaz()
        } else if acik() {
            reg(&["delete", YER, "/v", AD, "/f"])
        } else {
            Ok(())
        }
    })
    .await?
    .map_err(|e| hata(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    gorunum(i.acik)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baslangic_komutu_klasoru_de_verir() {
        assert_eq!(
            komut(
                Path::new(r"D:\GMID Sunucu\gmid-sunucu-windows-x64.exe"),
                Path::new(r"D:\GMID Sunucu")
            ),
            r#"cmd.exe /c start "GMID Sunucusu" /min /d "D:\GMID Sunucu" "D:\GMID Sunucu\gmid-sunucu-windows-x64.exe""#
        );
    }
}
