// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Kendini güncelleme. Açılıştan birkaç saniye sonra ve 6 saatte bir GitHub'daki en son sürümün SHA-256 özetine
//! bakar (`gmid-sunucu-<platform>.sha256`); kendi dosyasınınkinden farklıysa yeni .exe'yi yanına indirir,
//! özetini doğrular, kendini `.old` yapar, yenisini yerine koyup aynı pencerede yeniden başlatır.
//! Müzik çalarken beklenir. `GMID_OTO_GUNCELLE=0` ile kapanır.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

const ADRES: &str =
    "https://github.com/BalamanMerkut/GMID--Personel_Tool/releases/latest/download/";
const DOSYA: &str = if cfg!(windows) {
    "gmid-sunucu-windows-x64.exe"
} else {
    "gmid-sunucu-linux-x64"
};
/// Yeni süreç bu değişkenle başlar: eskisinin kapıyı bırakmasını bekler.
pub const YENILENDI: &str = "GMID_GUNCELLENDI";

pub fn kapali() -> bool {
    std::env::var("GMID_OTO_GUNCELLE").is_ok_and(|v| matches!(v.trim(), "0" | "hayır" | "false"))
}

fn ozet(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// `.sha256` dosyasındaki özet (ilk kelime, küçük harf).
pub fn ozet_oku(metin: &str) -> Option<String> {
    let o = metin
        .split_whitespace()
        .next()?
        .trim_start_matches('\u{feff}')
        .to_lowercase();
    (o.len() == 64 && o.chars().all(|c| c.is_ascii_hexdigit())).then_some(o)
}

fn eski(exe: &Path) -> PathBuf {
    exe.with_extension("old")
}

/// Önceki güncellemeden kalan `.old` dosyasını siler.
pub fn artiklari_sil() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(eski(&exe));
        let _ = std::fs::remove_file(exe.with_extension("yeni"));
    }
}

/// Güncelleme varsa indirip yerine koyar. Dönüş: yeniden başlatılmalı mı.
fn dene() -> Result<bool, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let ad = exe.file_name().and_then(|n| n.to_str()).unwrap_or("");
    // Geliştirme derlemesi (cargo run) ya da adı değiştirilmiş dosya güncellenmesin.
    if !ad.starts_with("gmid-sunucu-") {
        eprintln!("[güncelleme] Dosya adı gmid-sunucu-… diye başlamadığı için güncellenmez ({ad})");
        return Ok(false);
    }
    let ajan: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .into();
    // Deneme için başka bir adres verilebilir.
    let adres = std::env::var("GMID_GUNCELLEME_ADRESI").unwrap_or_else(|_| ADRES.to_string());
    let uzak = ajan
        .get(format!("{adres}{DOSYA}.sha256"))
        .call()
        .map_err(|e| format!("sürüm bilgisi alınamadı: {e}"))?
        .into_body()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let Some(uzak) = ozet_oku(&uzak) else {
        return Err("sürüm özeti okunamadı".into());
    };
    let kendi = ozet(&std::fs::read(&exe).map_err(|e| e.to_string())?);
    if kendi == uzak {
        return Ok(false);
    }
    eprintln!("[güncelleme] Yeni sürüm var, indiriliyor…");
    let yeni = ajan
        .get(format!("{adres}{DOSYA}"))
        .call()
        .map_err(|e| format!("indirilemedi: {e}"))?
        .into_body()
        .with_config()
        .limit(300 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| format!("indirilemedi: {e}"))?;
    if ozet(&yeni) != uzak {
        // Sürüm tam o sırada değişmiş olabilir; bir sonraki denemede yeniden bakılır.
        return Err("indirilen dosyanın özeti tutmadı, kullanılmadı".into());
    }
    let gecici = exe.with_extension("yeni");
    std::fs::write(&gecici, &yeni).map_err(|e| format!("kaydedilemedi: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&gecici, std::fs::Permissions::from_mode(0o755));
    }
    // Windows çalışan dosyanın silinmesine izin vermez ama adının değişmesine izin verir.
    let _ = std::fs::remove_file(eski(&exe));
    std::fs::rename(&exe, eski(&exe)).map_err(|e| format!("eski dosya taşınamadı: {e}"))?;
    if let Err(e) = std::fs::rename(&gecici, &exe) {
        let _ = std::fs::rename(eski(&exe), &exe);
        return Err(format!("yeni dosya yerine konamadı: {e}"));
    }
    Ok(true)
}

/// Yeni dosyayı aynı pencerede, aynı ayarlarla başlatır ve bu süreci kapatır.
fn yeniden_baslat() -> ! {
    let exe = std::env::current_exe().unwrap_or_default();
    // current_exe Linux'ta taşınan dosyayı gösterebilir: adı ".old" ise asıl adı kullanılır.
    let exe = if exe.extension().is_some_and(|e| e == "old") {
        exe.with_extension(if cfg!(windows) { "exe" } else { "" })
    } else {
        exe
    };
    match std::process::Command::new(&exe)
        .args(std::env::args_os().skip(1))
        .env(YENILENDI, "1")
        .spawn()
    {
        Ok(_) => {
            eprintln!("[güncelleme] Yeni sürüm başlatılıyor…");
            std::process::exit(0)
        }
        Err(e) => {
            eprintln!(
                "[güncelleme] Yeni sürüm başlatılamadı ({e}); pencereyi kapatıp yeniden açın."
            );
            std::process::exit(1)
        }
    }
}

/// Kiralık sunucuda program kendi dosyasını değiştiremez (yazma izni yok): istek dosyası bırakılır, systemd bunu
/// görünce `gmid-guncelle`yi yönetici olarak çalıştırır ve sonucu `SONUC`a yazar.
const ISTEK: &str = "guncelle-iste";
const SONUC: &str = "/run/gmid-guncelle.sonuc";

/// Son güncelleme denetiminin tek satırlık sonucu (yalnız kiralık sunucuda).
pub fn son_sonuc() -> Option<String> {
    let m = std::fs::read_to_string(SONUC).ok()?;
    let m: String = m.trim().chars().take(200).collect();
    (!m.is_empty()).then_some(m)
}

/// POST /api/guncelle (yönetici): kiralık sunucuyu beklemeden güncelle.
pub async fn iste(
    axum::extract::State(s): axum::extract::State<std::sync::Arc<crate::Sunucu>>,
    h: axum::http::HeaderMap,
) -> crate::api::Sonuc {
    crate::tunel::yonetici(&s, &h)?;
    if s.ayar.dis_adres.is_none() {
        return Err(crate::api::hata(
            axum::http::StatusCode::BAD_REQUEST,
            "Bu sunucu kendini zaten günceller",
        ));
    }
    let k = s.ayar.veritabani.parent().unwrap_or(Path::new("."));
    std::fs::write(k.join(ISTEK), "").map_err(|e| {
        crate::api::hata(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("İstek bırakılamadı: {e}"),
        )
    })?;
    Ok(axum::Json(serde_json::json!({ "istendi": true })))
}

/// Arka plan döngüsü. `mesgul`: şu an güncellenmemeli mi (ör. müzik çalıyor).
pub async fn dongu(mesgul: impl Fn() -> bool) {
    if kapali() {
        eprintln!("[güncelleme] Otomatik güncelleme kapalı (GMID_OTO_GUNCELLE=0)");
        return;
    }
    let ilk = std::env::var("GMID_GUNCELLEME_BEKLE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    tokio::time::sleep(Duration::from_secs(ilk)).await;
    // "Güncel" yalnız ilk bakışta yazılır; 6 saatte bir yinelenip pencereyi doldurmasın.
    let mut soylendi = false;
    loop {
        if mesgul() {
            // Müzik bitince yeniden denenir.
            tokio::time::sleep(Duration::from_secs(600)).await;
            continue;
        }
        match tokio::task::spawn_blocking(dene).await {
            Ok(Ok(true)) => yeniden_baslat(),
            Ok(Ok(false)) => {
                if !std::mem::replace(&mut soylendi, true) {
                    eprintln!(
                        "[güncelleme] Sürüm güncel ({}). 6 saatte bir kendiliğinden bakılır.",
                        env!("CARGO_PKG_VERSION")
                    );
                }
            }
            Ok(Err(e)) => {
                // İnternet o an yoksa 6 saat beklenmez.
                eprintln!("[güncelleme] {e}; 10 dakika sonra yeniden denenecek");
                tokio::time::sleep(Duration::from_secs(600)).await;
                continue;
            }
            Err(_) => {}
        }
        tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ozet_dosyasi_okunur() {
        let h = "a".repeat(64);
        assert_eq!(
            ozet_oku(&format!("{h}  gmid-sunucu-linux-x64\n")).as_deref(),
            Some(h.as_str())
        );
        assert_eq!(
            ozet_oku(&format!("\u{feff}{}", h.to_uppercase())).as_deref(),
            Some(h.as_str())
        );
        assert_eq!(ozet_oku("Not Found"), None);
        assert_eq!(
            ozet(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
