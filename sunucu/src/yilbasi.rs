// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Yılbaşı hediyesi: 31 Aralık 00:00 – 2 Ocak 00:00 (Türkiye saati) arasında herkes bir kez, yeni yıl kadar altın
//! alır (2027'ye girerken 2.027). Gece yarısı akışa "GMID" adına kutlama düşer.

use crate::db::simdi;
use crate::hafta::SISTEM;
use crate::Sunucu;
use rusqlite::Connection;
use serde_json::json;

const GUN: i64 = 24 * 3600 * 1000;
const TR: i64 = 3 * 3600 * 1000;

pub fn kur(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS salon_yilbasi (
           kullanici TEXT NOT NULL REFERENCES kullanicilar(id) ON DELETE CASCADE,
           yil INTEGER NOT NULL, zaman INTEGER NOT NULL, PRIMARY KEY (kullanici, yil));",
    )
}

/// Hediye günündeysek girilen yıl.
pub fn hediye_yili(t: i64) -> Option<i64> {
    match crate::yedek::tarih((t + TR).div_euclid(GUN)) {
        (y, 12, 31) => Some(y + 1),
        (y, 1, 1) => Some(y),
        _ => None,
    }
}

/// Yeni yılın ilk altı saati mi (kutlama yalnız o arada yazılır; bilgisayar sonra açılırsa geç kalmış olmaz).
pub fn kutlama_yili(t: i64) -> Option<i64> {
    let gun = (t + TR).div_euclid(GUN);
    let saat = (t + TR).rem_euclid(GUN) / 3_600_000;
    match crate::yedek::tarih(gun) {
        (y, 1, 1) if saat < 6 => Some(y),
        _ => None,
    }
}

/// Dakikada bir: gece yarısı akışa bir kez kutlama.
pub fn kontrol(s: &Sunucu) {
    let t = simdi();
    let Some(yil) = kutlama_yili(t) else { return };
    let anahtar = format!("yilbasi:{yil}");
    {
        let db = s.db();
        if db.ayar_oku(&anahtar).is_some() {
            return;
        }
        db.ayar_yaz(&anahtar, "1");
        let metin = format!(
            "Yeni yılınız kutlu olsun! Altın Salonu'nda herkese {yil} altınlık yılbaşı hediyesi var; bugün gece yarısına kadar alabilirsiniz."
        );
        let r = db.sistem_hesabi().and_then(|()| {
            db.etkinlik_yaz(
                SISTEM,
                "gonderi",
                &anahtar,
                &json!({ "ad": "", "metin": metin, "resim": null }),
                t,
            )
        });
        if let Err(e) = r {
            eprintln!("yılbaşı kutlaması: {e}");
        }
    }
    s.durum.yay(json!({ "tip": "akis" }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gunler() {
        // 2027-01-01 00:00 TR = 2026-12-31 21:00 UTC.
        let gece = 1_798_750_800_000;
        assert_eq!(hediye_yili(gece - GUN), Some(2027));
        assert_eq!(hediye_yili(gece - GUN - 1), None);
        assert_eq!(hediye_yili(gece), Some(2027));
        assert_eq!(hediye_yili(gece + GUN), None);
        assert_eq!(kutlama_yili(gece - 1), None);
        assert_eq!(kutlama_yili(gece), Some(2027));
        assert_eq!(kutlama_yili(gece + 6 * 3_600_000), None);
    }
}
