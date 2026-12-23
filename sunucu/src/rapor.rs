// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Sorun raporları: GMID Tool'daki "Sorun bildir" giriş yapmış kişinin açıklamasını (isterse günlüğüyle) buraya
//! yollar; yalnız yöneticiler görür. 90 gün sonra ve 200 raporu aşınca en eskiler silinir.

use crate::api::{hata, kim, Sonuc};
use crate::db::{simdi, Db, Kullanici};
use crate::Sunucu;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;

const GUN: i64 = 24 * 3600 * 1000;
/// Bir kişi günde en çok bu kadar rapor yollayabilir.
const GUNLUK_SINIR: i64 = 10;
const SAKLANAN: i64 = 200;
/// Günlüğün en çok bu kadarı (sonu) saklanır.
const GUNLUK_HARF: usize = 120_000;

pub fn kur(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS raporlar (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            kullanici TEXT NOT NULL REFERENCES kullanicilar(id) ON DELETE CASCADE,
            metin TEXT NOT NULL,
            bilgi TEXT NOT NULL,
            gunluk TEXT,
            zaman INTEGER NOT NULL,
            cozuldu INTEGER NOT NULL DEFAULT 0
         );",
    )
}

#[derive(Serialize)]
pub struct Rapor {
    id: i64,
    kisi: Kullanici,
    metin: String,
    /// Sürüm ve Windows bilgisi.
    bilgi: String,
    /// Günlük eklenmiş mi (içeriği ayrıca istenir).
    gunluk: bool,
    zaman: i64,
    cozuldu: bool,
}

/// Yazının son `n` harfi.
fn son(s: &str, n: usize) -> String {
    let atla = s.chars().count().saturating_sub(n);
    s.chars().skip(atla).collect()
}

impl Db {
    /// `None`: günlük sınır doldu.
    fn rapor_yaz(
        &self,
        ben: &str,
        metin: &str,
        bilgi: &str,
        gunluk: Option<&str>,
        t: i64,
    ) -> rusqlite::Result<Option<i64>> {
        self.rapor_temizle(t)?;
        let n: i64 = self.0.query_row(
            "SELECT COUNT(*) FROM raporlar WHERE kullanici = ?1 AND zaman > ?2",
            params![ben, t - GUN],
            |r| r.get(0),
        )?;
        if n >= GUNLUK_SINIR {
            return Ok(None);
        }
        self.0.execute(
            "INSERT INTO raporlar (kullanici, metin, bilgi, gunluk, zaman) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![ben, metin, bilgi, gunluk, t],
        )?;
        Ok(Some(self.0.last_insert_rowid()))
    }

    fn rapor_temizle(&self, t: i64) -> rusqlite::Result<()> {
        self.0.execute(
            "DELETE FROM raporlar WHERE zaman < ?1
             OR id NOT IN (SELECT id FROM raporlar ORDER BY id DESC LIMIT ?2)",
            params![t - 90 * GUN, SAKLANAN - 1],
        )?;
        Ok(())
    }

    fn raporlar(&self) -> rusqlite::Result<Vec<Rapor>> {
        self.0
            .prepare(
                "SELECT r.id, k.id, k.ad, k.avatar, r.metin, r.bilgi, r.gunluk IS NOT NULL, r.zaman, r.cozuldu
                 FROM raporlar r JOIN kullanicilar k ON k.id = r.kullanici
                 ORDER BY r.cozuldu, r.id DESC",
            )?
            .query_map([], |r| {
                Ok(Rapor {
                    id: r.get(0)?,
                    kisi: Kullanici {
                        id: r.get(1)?,
                        ad: r.get(2)?,
                        avatar: r.get(3)?,
                    },
                    metin: r.get(4)?,
                    bilgi: r.get(5)?,
                    gunluk: r.get(6)?,
                    zaman: r.get(7)?,
                    cozuldu: r.get(8)?,
                })
            })?
            .collect()
    }

    /// İşaretler; ilk kez çözüldü olduysa raporu yollayan kişi döner.
    fn rapor_coz(&self, id: i64, cozuldu: bool) -> rusqlite::Result<Option<String>> {
        let n = self.0.execute(
            "UPDATE raporlar SET cozuldu = ?2 WHERE id = ?1 AND cozuldu <> ?2",
            params![id, cozuldu],
        )?;
        if n == 0 || !cozuldu {
            return Ok(None);
        }
        self.0
            .query_row("SELECT kullanici FROM raporlar WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()
    }
}

fn ic(e: rusqlite::Error) -> (StatusCode, Json<serde_json::Value>) {
    hata(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

fn yonetici(s: &Sunucu, h: &HeaderMap) -> Result<Kullanici, (StatusCode, Json<serde_json::Value>)> {
    let ben = kim(s, h)?;
    if !s.yonetici_mi(&ben.id) {
        return Err(hata(
            StatusCode::FORBIDDEN,
            "Bunu yalnız yönetici görebilir",
        ));
    }
    Ok(ben)
}

#[derive(Deserialize)]
pub struct Istek {
    metin: String,
    #[serde(default)]
    bilgi: String,
    gunluk: Option<String>,
}

/// POST /api/rapor
pub async fn yaz(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(g): Json<Istek>) -> Sonuc {
    let ben = kim(&s, &h)?;
    let metin: String = g.metin.trim().chars().take(2000).collect();
    if metin.is_empty() {
        return Err(hata(StatusCode::BAD_REQUEST, "Ne olduğunu kısaca yaz"));
    }
    let bilgi: String = g.bilgi.trim().chars().take(400).collect();
    let gunluk = g
        .gunluk
        .map(|x| son(x.trim(), GUNLUK_HARF))
        .filter(|x| !x.is_empty());
    let yoneticiler: Vec<String> = {
        let db = s.db();
        db.rapor_yaz(&ben.id, &metin, &bilgi, gunluk.as_deref(), simdi())
            .map_err(ic)?
            .ok_or_else(|| {
                hata(
                    StatusCode::TOO_MANY_REQUESTS,
                    "Bugün çok rapor yolladın; yarın yeniden dene",
                )
            })?;
        db.kisiler()
            .map_err(|e| hata(StatusCode::INTERNAL_SERVER_ERROR, e))?
            .into_iter()
            .map(|(k, _)| k.id)
            .filter(|k| db.yonetici_mi(k, &s.ayar.yoneticiler))
            .collect()
    };
    let kisa: String = metin.chars().take(80).collect();
    let v = json!({ "tip": "bildirim", "tur": "rapor", "kisi": ben, "metin": kisa });
    for y in yoneticiler {
        crate::bildirim::haber(&s, &y, &v);
    }
    Ok(Json(json!({})))
}

/// GET /api/raporlar (yönetici)
pub async fn liste(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    yonetici(&s, &h)?;
    let l = s.db().raporlar().map_err(ic)?;
    Ok(Json(json!({ "raporlar": l })))
}

/// GET /api/rapor/{id}: günlüğü (yönetici)
pub async fn gunluk(State(s): State<Arc<Sunucu>>, h: HeaderMap, Path(id): Path<i64>) -> Sonuc {
    yonetici(&s, &h)?;
    let g: Option<Option<String>> = s
        .db()
        .0
        .query_row("SELECT gunluk FROM raporlar WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()
        .map_err(ic)?;
    let g = g.ok_or_else(|| hata(StatusCode::NOT_FOUND, "Rapor silinmiş"))?;
    Ok(Json(json!({ "gunluk": g })))
}

#[derive(Deserialize)]
pub struct Isaret {
    cozuldu: bool,
}

/// POST /api/rapor/{id}: çözüldü işareti (yönetici); yollayana haber gider.
pub async fn isaretle(
    State(s): State<Arc<Sunucu>>,
    h: HeaderMap,
    Path(id): Path<i64>,
    Json(g): Json<Isaret>,
) -> Sonuc {
    let ben = yonetici(&s, &h)?;
    let kime = s.db().rapor_coz(id, g.cozuldu).map_err(ic)?;
    if let Some(k) = kime.filter(|k| *k != ben.id) {
        crate::bildirim::haber(
            &s,
            &k,
            &json!({ "tip": "bildirim", "tur": "rapor-cozuldu", "kisi": ben }),
        );
    }
    Ok(Json(json!({})))
}

/// DELETE /api/rapor/{id} (yönetici)
pub async fn sil(State(s): State<Arc<Sunucu>>, h: HeaderMap, Path(id): Path<i64>) -> Sonuc {
    yonetici(&s, &h)?;
    s.db()
        .0
        .execute("DELETE FROM raporlar WHERE id = ?1", [id])
        .map_err(ic)?;
    Ok(Json(json!({})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaz_oku_sinir_temizle() {
        let db = Db::bellekte();
        let k = Kullanici {
            id: "1".into(),
            ad: "Ali".into(),
            avatar: None,
        };
        db.giris(&k).unwrap();
        let t = 1000 * GUN;
        for i in 0..GUNLUK_SINIR {
            assert!(db
                .rapor_yaz("1", &format!("s{i}"), "b", (i == 0).then_some("g"), t)
                .unwrap()
                .is_some());
        }
        assert!(db.rapor_yaz("1", "fazla", "", None, t).unwrap().is_none());
        assert!(db
            .rapor_yaz("1", "ertesi", "", None, t + GUN)
            .unwrap()
            .is_some());
        let l = db.raporlar().unwrap();
        assert_eq!((l.len(), l[0].metin.as_str()), (11, "ertesi"));
        assert!(l.iter().any(|r| r.gunluk) && !l[0].gunluk);
        // Çözülen sona iner; haber yalnız ilk işaretlemede.
        let id = l[0].id;
        assert_eq!(db.rapor_coz(id, true).unwrap().as_deref(), Some("1"));
        assert_eq!(db.rapor_coz(id, true).unwrap(), None);
        assert!(db.raporlar().unwrap().last().unwrap().cozuldu);
        db.rapor_temizle(t + 90 * GUN + 1).unwrap();
        assert_eq!(db.raporlar().unwrap().len(), 1);
    }

    #[test]
    fn son_harfler() {
        assert_eq!(son("çığ", 2), "ığ");
        assert_eq!(son("a", 5), "a");
    }
}
