// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Uygulama ayarları (menü düzeni, kısayollar, favori takımlar…) kişinin hesabında durur: bilgisayarına format
//! atan, Discord ile yeniden girince onları geri alır. Hangi ayarların geleceğini uygulama seçer
//! (`src/lib/profilAyar.svelte.ts`); burada içerik yorumlanmaz. Kaydı yalnız sahibi okur ve siler.

use crate::api::{hata, kim, Sonuc};
use crate::db::{simdi, Db};
use crate::Sunucu;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Bir kişinin en çok bu kadar ayarı ve bir ayarın en çok bu kadar yazısı saklanır.
const EN_COK: usize = 150;
const DEGER_SINIRI: usize = 32 * 1024;

pub fn kur(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS tercihler (
           kullanici TEXT NOT NULL REFERENCES kullanicilar(id) ON DELETE CASCADE,
           ad TEXT NOT NULL, deger TEXT NOT NULL, zaman INTEGER NOT NULL,
           PRIMARY KEY (kullanici, ad));",
    )
}

fn e(x: rusqlite::Error) -> String {
    x.to_string()
}

fn uygun(ad: &str, deger: &str) -> bool {
    (1..=64).contains(&ad.len())
        && ad.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.')
        && deger.len() <= DEGER_SINIRI
        && serde_json::from_str::<serde_json::Value>(deger).is_ok()
}

impl Db {
    pub fn tercihler(&self, id: &str) -> Result<BTreeMap<String, String>, String> {
        let mut q = self
            .0
            .prepare("SELECT ad, deger FROM tercihler WHERE kullanici = ?1")
            .map_err(e)?;
        let l = q
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(e)?;
        l.collect::<rusqlite::Result<_>>().map_err(e)
    }

    /// Verilen ayarları yazar, ötekilere dokunmaz. Sınırı aşan kayıt hiç yazılmaz.
    pub fn tercih_yaz(&self, id: &str, v: &BTreeMap<String, String>) -> Result<usize, String> {
        if v.iter().any(|(ad, d)| !uygun(ad, d)) {
            return Err("Geçersiz ayar".into());
        }
        let mut hepsi = self.tercihler(id)?;
        hepsi.extend(v.clone());
        if hepsi.len() > EN_COK {
            return Err("Çok fazla ayar".into());
        }
        let t = self.0.unchecked_transaction().map_err(e)?;
        for (ad, d) in v {
            t.execute(
                "INSERT INTO tercihler (kullanici, ad, deger, zaman) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(kullanici, ad) DO UPDATE SET deger = ?3, zaman = ?4",
                params![id, ad, d, simdi()],
            )
            .map_err(e)?;
        }
        t.commit().map_err(e)?;
        Ok(hepsi.len())
    }

    pub fn tercih_sil(&self, id: &str) -> Result<(), String> {
        self.0
            .execute("DELETE FROM tercihler WHERE kullanici = ?1", [id])
            .map(|_| ())
            .map_err(e)
    }
}

fn ic(x: String) -> (StatusCode, Json<serde_json::Value>) {
    hata(StatusCode::INTERNAL_SERVER_ERROR, x)
}

/// GET /api/ayarlarim → {ayarlar: {ad: json yazısı}}
pub async fn oku(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let ben = kim(&s, &h)?;
    let a = s.db().tercihler(&ben.id).map_err(ic)?;
    Ok(Json(json!({ "ayarlar": a })))
}

#[derive(Deserialize)]
pub struct Yaz {
    ayarlar: BTreeMap<String, String>,
}

/// PUT /api/ayarlarim {ayarlar}: yalnız gönderilenler değişir.
pub async fn yaz(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(g): Json<Yaz>) -> Sonuc {
    let ben = kim(&s, &h)?;
    let sayi = s
        .db()
        .tercih_yaz(&ben.id, &g.ayarlar)
        .map_err(|x| hata(StatusCode::BAD_REQUEST, x))?;
    Ok(Json(json!({ "sayi": sayi })))
}

/// DELETE /api/ayarlarim
pub async fn sil(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let ben = kim(&s, &h)?;
    s.db().tercih_sil(&ben.id).map_err(ic)?;
    Ok(Json(json!({ "tamam": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn herkesin_ayari_kendine() {
        let db = Db::bellekte();
        for id in ["1", "2"] {
            db.giris(&crate::db::Kullanici {
                id: id.into(),
                ad: "Ali".into(),
                avatar: None,
            })
            .unwrap();
        }
        let v = |l: &[(&str, &str)]| -> BTreeMap<String, String> {
            l.iter()
                .map(|(a, d)| (a.to_string(), d.to_string()))
                .collect()
        };
        db.tercih_yaz("1", &v(&[("ui.boyut", "100"), ("hotkeys", "{}")]))
            .unwrap();
        // Yalnız gönderilen değişir.
        assert_eq!(db.tercih_yaz("1", &v(&[("ui.boyut", "110")])), Ok(2));
        assert_eq!(
            db.tercihler("1").unwrap(),
            v(&[("hotkeys", "{}"), ("ui.boyut", "110")])
        );
        assert!(db.tercihler("2").unwrap().is_empty());
        for kotu in [("a b", "1"), ("", "1"), ("a", "{bozuk"), ("ı", "1")] {
            assert!(db.tercih_yaz("1", &v(&[kotu])).is_err(), "{kotu:?}");
        }
        let uzun = format!("\"{}\"", "a".repeat(DEGER_SINIRI));
        assert!(db.tercih_yaz("1", &v(&[("a", &uzun)])).is_err());
        let cok: BTreeMap<String, String> =
            (0..200).map(|i| (format!("a{i}"), "1".into())).collect();
        assert!(db.tercih_yaz("1", &cok).is_err());
        db.tercih_sil("1").unwrap();
        assert!(db.tercihler("1").unwrap().is_empty());
    }
}
