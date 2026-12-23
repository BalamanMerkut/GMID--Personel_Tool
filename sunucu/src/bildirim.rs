// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Kişiye giden bildirimler (beğeni, yanıt, davet, turnuva…). Bağlıysa anında gider; ayrıca saklanır ki
//! uygulaması kapalıyken gelenleri açınca zilde görsün. 14 gün ve kişi başı 60 kayıt tutulur.

use crate::api::{hata, kim, Sonuc};
use crate::db::{simdi, Db};
use crate::Sunucu;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::sync::Arc;

const GUN: i64 = 24 * 3600 * 1000;
const SAKLA: i64 = 14 * GUN;
const KISI_BASI: i64 = 60;

pub fn kur(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS bildirimler (
           id INTEGER PRIMARY KEY AUTOINCREMENT,
           kime TEXT NOT NULL REFERENCES kullanicilar(id) ON DELETE CASCADE,
           kimden TEXT NOT NULL REFERENCES kullanicilar(id) ON DELETE CASCADE,
           veri TEXT NOT NULL, zaman INTEGER NOT NULL);
         CREATE INDEX IF NOT EXISTS bildirimler_kime ON bildirimler (kime, id);",
    )
}

impl Db {
    /// Aynı kişinin aynı şey için yeniden gönderdiği (beğenip geri alıp yeniden beğenmek gibi) tek satır kalır.
    pub fn bildirim_yaz(
        &self,
        kime: &str,
        kimden: &str,
        veri: &Value,
        t: i64,
    ) -> rusqlite::Result<()> {
        let veri = veri.to_string();
        self.0.execute(
            "DELETE FROM bildirimler WHERE (kime = ?1 AND kimden = ?2 AND veri = ?3) OR zaman < ?4",
            params![kime, kimden, veri, t - SAKLA],
        )?;
        self.0.execute(
            "INSERT INTO bildirimler (kime, kimden, veri, zaman) VALUES (?1, ?2, ?3, ?4)",
            params![kime, kimden, veri, t],
        )?;
        self.0.execute(
            "DELETE FROM bildirimler WHERE kime = ?1 AND id NOT IN
               (SELECT id FROM bildirimler WHERE kime = ?1 ORDER BY id DESC LIMIT ?2)",
            params![kime, KISI_BASI],
        )?;
        Ok(())
    }

    /// En yeni önce.
    pub fn bildirimler(&self, kime: &str, t: i64) -> rusqlite::Result<Vec<Value>> {
        let mut q = self.0.prepare(
            "SELECT b.id, b.veri, b.zaman, k.id, k.ad, k.avatar FROM bildirimler b
             JOIN kullanicilar k ON k.id = b.kimden
             WHERE b.kime = ?1 AND b.zaman > ?2 ORDER BY b.id DESC",
        )?;
        let l = q.query_map(params![kime, t - SAKLA], |r| {
            let mut v: Value = serde_json::from_str(&r.get::<_, String>(1)?).unwrap_or(json!({}));
            v["id"] = json!(r.get::<_, i64>(0)?);
            v["geldi"] = json!(r.get::<_, i64>(2)?);
            v["kisi"] = json!({ "id": r.get::<_, String>(3)?, "ad": r.get::<_, String>(4)?, "avatar": r.get::<_, Option<String>>(5)? });
            Ok(v)
        })?;
        l.collect()
    }
}

/// Saklar ve kişi bağlıysa hemen yollar. `v`: `{tip: "bildirim", tur, kisi, …}`. Veritabanı kilidi tutulurken çağrılmaz.
pub fn haber(s: &Sunucu, kime: &str, v: &Value) {
    sakla(s, kime, v);
    s.durum.kisiye(kime, v);
}

/// Yalnız saklar (canlısı başka bir iletiyle giden olaylar: arkadaşlık kabulü).
pub fn sakla(s: &Sunucu, kime: &str, v: &Value) {
    let Some(kimden) = v["kisi"]["id"].as_str() else {
        return;
    };
    let mut veri = v.clone();
    if let Some(o) = veri.as_object_mut() {
        o.remove("tip");
        o.remove("kisi");
    }
    if let Err(e) = s.db().bildirim_yaz(kime, kimden, &veri, simdi()) {
        eprintln!("[bildirim] saklanamadı: {e}");
    }
}

/// GET /api/bildirimler
pub async fn liste(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let ben = kim(&s, &h)?;
    let l = s.db().bildirimler(&ben.id, simdi()).map_err(|e| {
        eprintln!("[bildirim] {e}");
        hata(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Bildirimler okunamadı, yeniden dene",
        )
    })?;
    Ok(Json(json!({ "bildirimler": l })))
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn saklanir_tekrar_yazilmaz_eskiyen_silinir() {
        let db = Db::bellekte();
        for i in ["1", "2"] {
            db.0.execute(
                "INSERT INTO kullanicilar (id, ad, avatar, ilk, son) VALUES (?1, 'Ali', NULL, 0, 0)",
                [i],
            )
            .unwrap();
        }
        let t = 100 * GUN;
        let b = json!({ "tur": "begeni", "etkinlik": 5 });
        db.bildirim_yaz("1", "2", &b, t).unwrap();
        db.bildirim_yaz("1", "2", &b, t + 1).unwrap();
        let l = db.bildirimler("1", t + 2).unwrap();
        assert_eq!(l.len(), 1, "aynı beğeni iki kez görünmez");
        assert_eq!(l[0]["geldi"], t + 1);
        assert_eq!(l[0]["kisi"]["ad"], "Ali");
        assert!(db.bildirimler("2", t).unwrap().is_empty());
        for i in 0..KISI_BASI + 5 {
            db.bildirim_yaz(
                "1",
                "2",
                &json!({ "tur": "yorum", "etkinlik": i }),
                t + 10 + i,
            )
            .unwrap();
        }
        let l = db.bildirimler("1", t + 100).unwrap();
        assert_eq!(l.len() as i64, KISI_BASI);
        assert_eq!(l[0]["etkinlik"], KISI_BASI + 4, "en yeni önce");
        assert!(db.bildirimler("1", t + SAKLA + 1000).unwrap().is_empty());
    }
}
