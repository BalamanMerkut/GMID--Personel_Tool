// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! `/bakiye [kişi]`: Altın Salonu bakiyesi Discord'dan (uygulamayı açmadan) görülür: altın, sıralama ve
//! saatlik / günlük / haftalık ödüllerin ne zaman hazır olacağı.

use super::{kayit, Bot};
use serde_json::{json, Value};

pub fn komut() -> Value {
    json!({
        "name": "bakiye",
        "type": 1,
        "description": "Altın Salonu bakiyen (ya da başkasınınki) ve ödüllerin ne zaman hazır",
        "contexts": [0],
        "options": [{ "type": 6, "name": "kişi", "description": "Başkasının bakiyesi", "required": false }],
    })
}

fn sure(ms: i64) -> String {
    let dk = (ms + 59_999) / 60_000;
    if dk >= 1440 {
        format!("{} g {} sa", dk / 1440, dk % 1440 / 60)
    } else if dk >= 60 {
        format!("{} sa {} dk", dk / 60, dk % 60)
    } else {
        format!("{dk} dk")
    }
}

/// Bakiye kartı. `oduller`: (ad, kalan ms, miktar).
pub fn kart(
    kim: &str,
    ad: &str,
    resim: Option<String>,
    altin: i64,
    sira: i64,
    oduller: &[(&str, i64, i64)],
) -> Value {
    let binlik = |n: i64| {
        let s = n.abs().to_string();
        let mut o = String::new();
        for (i, c) in s.chars().enumerate() {
            if i > 0 && (s.len() - i).is_multiple_of(3) {
                o.push('.');
            }
            o.push(c);
        }
        if n < 0 {
            format!("-{o}")
        } else {
            o
        }
    };
    let odul: Vec<String> = oduller
        .iter()
        .map(|(a, kalan, miktar)| {
            let ad = match *a {
                "saatlik" => "Saatlik",
                "gunluk" => "Günlük",
                _ => "Haftalık",
            };
            if *kalan <= 0 {
                format!("✅ **{ad}** · {} altın hazır", binlik(*miktar))
            } else {
                format!("⏳ **{ad}** · {} sonra", sure(*kalan))
            }
        })
        .collect();
    let v = json!({
        "embeds": [{
            "color": super::oda::RENK,
            "title": format!("🪙 {} altın", binlik(altin)),
            "description": format!(
                "<@{kim}> · Altın Salonu'nda **{sira}.** sırada\n\n{}\n\nÖdülleri GMID Tool → Eğlence Salonu → Altın Salonu'ndan alabilirsiniz, efendim.",
                odul.join("\n")
            ),
            "footer": { "text": "GMID Malikânesi · Altın gerçek para değildir, satılmaz, alınmaz" },
        }],
        "allowed_mentions": { "parse": [] },
    });
    kayit::yazar(v, ad, resim)
}

impl Bot {
    pub(super) fn bakiye_komutu(
        &self,
        id: &str,
        token: &str,
        kim: &str,
        ad: &str,
        resim: Option<String>,
    ) {
        let govde = {
            let db = self.s.db();
            let t = crate::db::simdi();
            match (db.altin(kim), db.oduller(kim, t)) {
                (Ok(altin), Ok(oduller)) => {
                    let sira: i64 =
                        db.0.query_row(
                            "SELECT COUNT(*) + 1 FROM salon_cuzdan WHERE altin > ?1",
                            [altin],
                            |r| r.get(0),
                        )
                        .unwrap_or(1);
                    json!({ "type": 4, "data": kart(kim, ad, resim, altin, sira, &oduller) })
                }
                _ => super::lfg::gizli("Bakiye şu an okunamadı, efendim."),
            }
        };
        let yol = format!("/interactions/{id}/{token}/callback");
        if let Err(e) = self.rest.iste("POST", &yol, Some(&govde)) {
            eprintln!("[bot] Yanıt verilemedi: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bakiye_karti() {
        let v = kart(
            "u",
            "Ali",
            None,
            12_500,
            3,
            &[("saatlik", 0, 50), ("gunluk", 3_600_000, 500)],
        );
        let e = &v["embeds"][0];
        assert_eq!(e["title"], "🪙 12.500 altın");
        let d = e["description"].as_str().unwrap();
        assert!(d.contains("**3.** sırada"));
        assert!(d.contains("✅ **Saatlik** · 50 altın hazır"));
        assert!(d.contains("⏳ **Günlük** · 1 sa 0 dk sonra"));
    }
}
