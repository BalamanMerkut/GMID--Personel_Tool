// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! İnternet bağlantıları için ortak ayar.
//!
//! Sertifikalar Windows'un kendi deposundan doğrulanır: antivirüslerin "HTTPS tarama" özelliği ya da
//! kurumsal ağlar bağlantıyı kendi sertifikalarıyla açtığında da indirmeler çalışsın. Windows'ta
//! tanımlı vekil sunucu (proxy) varsa o da kullanılır.

use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig};

pub fn agent(connect: Duration, body: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_connect(Some(connect))
        // Karşı taraf bağlantıyı açıp hiç yanıt vermezse sonsuza dek beklenmesin.
        .timeout_recv_response(Some(
            body.clamp(Duration::from_secs(20), Duration::from_secs(180)),
        ))
        .timeout_recv_body(Some(body))
        .http_status_as_error(false)
        .user_agent(concat!("GMID-Tool/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// Bu bilgisayardaki kendi programlarımız (Whisper, toparlayıcı) için: vekil sunucudan (proxy, VPN programı)
/// geçirilmez ve iş toplamda `sure`den uzun sürerse bırakılır.
pub fn agent_yerel(sure: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None)
        .timeout_connect(Some(sure.min(Duration::from_secs(5))))
        .timeout_global(Some(sure))
        .http_status_as_error(false)
        .build()
        .into()
}

/// Windows'ta vekil sunucu tanımlıysa bu bilgisayardaki adresler ondan geçmesin (kendi sunucun, Whisper).
pub fn yerel_adresler_dogrudan() {
    if std::env::var_os("NO_PROXY").is_none() && std::env::var_os("no_proxy").is_none() {
        std::env::set_var("NO_PROXY", "localhost,127.0.0.1");
    }
}

/// Büyük dosya yükleme (Akış'ta klip paylaşma): gönderme yavaş bağlantıda uzun sürebilir, ama cevap
/// gelmezse (bağlantı yolda koptu) sonsuza dek beklenmez.
pub fn agent_upload() -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(120)))
        .timeout_recv_body(Some(Duration::from_secs(120)))
        .timeout_global(Some(Duration::from_secs(30 * 60)))
        .http_status_as_error(false)
        .user_agent(concat!("GMID-Tool/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// Yönlendirmeleri izlemeyen bağlantı: kısa bağlantının (GamerPower "open" adresleri) gittiği yeri öğrenmek için.
pub fn agent_no_redirect(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(timeout))
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent(concat!("GMID-Tool/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}
