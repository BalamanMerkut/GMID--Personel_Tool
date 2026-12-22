// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! `gmid://baglan?u=…&k=…`: arkadaşının GMID sunucusuna davet. Bağlantıya basınca Windows GMID Tool'u bu
//! argümanla açar; arayüz adresi gösterip onay ister (kendiliğinden bağlanmaz).

/// Program argümanları arasındaki davet bağlantısı.
pub fn ayikla<S: AsRef<str>>(args: &[S]) -> Option<String> {
    args.iter()
        .map(|a| a.as_ref().trim())
        .find(|a| a.starts_with("gmid://") && a.len() < 500)
        .map(String::from)
}

/// `gmid://` bağlantılarını bu programa bağlar (yalnız bu kullanıcı; program taşınırsa açılışta düzelir).
#[cfg(windows)]
pub fn kaydet() {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};

    // Geliştirme derlemesi kurulu programın kaydını ezmesin.
    if cfg!(debug_assertions) {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let yaz = |alt: &str, ad: &str, deger: &str| {
        let veri: Vec<u16> = deger.encode_utf16().chain([0]).collect();
        let r = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(format!("Software\\Classes\\gmid{alt}")),
                &HSTRING::from(ad),
                REG_SZ.0,
                Some(veri.as_ptr().cast()),
                (veri.len() * 2) as u32,
            )
        };
        if r.is_err() {
            crate::log!("Davet bağlantısı kaydedilemedi: {r:?}");
        }
    };
    yaz("", "", "URL:GMID Tool");
    yaz("", "URL Protocol", "");
    yaz(
        "\\shell\\open\\command",
        "",
        &format!("\"{}\" \"%1\"", exe.display()),
    );
}

#[cfg(not(windows))]
pub fn kaydet() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn davet_argumani() {
        let l = "gmid://baglan?u=https%3A%2F%2Fa.trycloudflare.com&k=ab";
        assert_eq!(ayikla(&["C:\\GMID Tool.exe", l]).as_deref(), Some(l));
        assert_eq!(ayikla(&["C:\\GMID Tool.exe", "--minimized"]), None);
        assert_eq!(ayikla(&[format!("gmid://{}", "a".repeat(600))]), None);
    }
}
