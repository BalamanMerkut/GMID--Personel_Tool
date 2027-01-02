// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Eski "Malikâneye bağlan" kartı: GMID Tool artık sunucuya kendiliğinden bağlandığı için `/davet` kalktı.
//! Kanallarda kalmış kartın düğmesine basılınca ne yapılacağı söylenir ve kart silinir.

use super::{lfg, Bot};
use serde_json::Value;

const DUGME: &str = "davet:al";
const YANIT: &str = "Karta gerek kalmadı, efendim: GMID Tool'u açıp **Discord ile giriş yapın**.";

pub fn dugme_mi(d: &Value) -> bool {
    d["data"]["custom_id"] == DUGME
}

impl Bot {
    pub(super) fn eski_davet_karti(&self, d: &Value) {
        let (Some(id), Some(token)) = (d["id"].as_str(), d["token"].as_str()) else {
            return;
        };
        let yol = format!("/interactions/{id}/{token}/callback");
        if let Err(e) = self.rest.iste("POST", &yol, Some(&lfg::gizli(YANIT))) {
            eprintln!("[bot] Eski davet kartı yanıtlanamadı: {e}");
        }
        if let (Some(k), Some(m)) = (d["channel_id"].as_str(), d["message"]["id"].as_str()) {
            let yol = format!("/channels/{k}/messages/{m}");
            if let Err(e) = self.rest.iste("DELETE", &yol, None) {
                eprintln!("[bot] Eski davet kartı silinemedi: {e}");
            }
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use serde_json::json;

    #[test]
    fn yalniz_eski_kart() {
        assert!(dugme_mi(&json!({ "data": { "custom_id": "davet:al" } })));
        assert!(!dugme_mi(
            &json!({ "data": { "custom_id": "masa:git:tavla-5" } })
        ));
    }
}
