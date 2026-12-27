// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Masada ikram: çay, kahve, lokum… ısmarlayan kişi başı ücretini kasasından öder, bardak alanın resminin yanında
//! masadaki herkeste 10 dakika durur. Altın kimseye geçmez (harcanır); ikramlar bellekte tutulur, saklanmaz.

use crate::api::{hata, Sonuc};
use crate::cagir::{oyun_adi, tepki_sirasi};
use crate::db::simdi;
use crate::salon::{hata_cevir, oyuncu};
use crate::Sunucu;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

const SURE_MS: i64 = 10 * 60_000;
/// (anahtar, kişi başı altın, hareket yazısı). Uygulamadaki `ikram.svelte.ts` ile aynı.
const IKRAMLAR: [(&str, i64, &str); 6] = [
    ("cay", 10, "Çay ısmarladın"),
    ("kahve", 25, "Kahve ısmarladın"),
    ("simit", 30, "Simit ısmarladın"),
    ("lokum", 50, "Lokum ısmarladın"),
    ("limonata", 75, "Limonata ısmarladın"),
    ("pasta", 250, "Pasta ısmarladın"),
];

/// (oyun, masa, kişi)
type Yer = (String, i64, String);
/// (ikram, ısmarlayanın adı, bittiği an)
type Ikram = (&'static str, String, i64);

fn masadakiler() -> &'static Mutex<HashMap<Yer, Ikram>> {
    static M: OnceLock<Mutex<HashMap<Yer, Ikram>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

fn koy(oyun: &str, id: i64, kime: &[String], x: (&'static str, &str), t: i64) {
    let mut m = masadakiler().lock().unwrap_or_else(|e| e.into_inner());
    m.retain(|_, i| i.2 > t);
    for k in kime {
        m.insert((oyun.into(), id, k.clone()), (x.0, x.1.into(), t + SURE_MS));
    }
}

fn durum(oyun: &str, id: i64, t: i64) -> Vec<Value> {
    let m = masadakiler().lock().unwrap_or_else(|e| e.into_inner());
    m.iter()
        .filter(|((o, m, _), i)| o == oyun && *m == id && i.2 > t)
        .map(|((_, _, k), i)| json!({ "kisi": k, "ikram": i.0, "kimden": i.1, "kalan": i.2 - t }))
        .collect()
}

#[derive(Deserialize)]
pub struct Masa {
    oyun: String,
    id: i64,
}

/// GET /api/salon/ikram?oyun=…&id=…: masada duran ikramlar.
pub async fn liste(State(s): State<Arc<Sunucu>>, h: HeaderMap, Query(i): Query<Masa>) -> Sonuc {
    oyuncu(&s, &h)?;
    Ok(Json(
        json!({ "ikramlar": durum(&i.oyun, i.id, simdi()), "sure": SURE_MS }),
    ))
}

#[derive(Deserialize)]
pub struct Istek {
    oyun: String,
    id: i64,
    ikram: String,
    /// Yoksa masadaki herkese (kendisi dışında).
    kime: Option<String>,
}

/// POST /api/salon/ikram {oyun, id, ikram, kime?}
pub async fn ismarla(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(i): Json<Istek>) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let red = |y: &str| Err(hata(StatusCode::BAD_REQUEST, y));
    let Some(&(ikram, ucret, neden)) = IKRAMLAR.iter().find(|x| x.0 == i.ikram) else {
        return red("Böyle bir ikram yok");
    };
    if oyun_adi(&i.oyun).is_none() {
        return red("Böyle bir oyun yok");
    }
    let (kisiler, kime, altin) = {
        let db = s.db();
        if !db.masada_mi(&ben.id, &i.oyun, i.id).map_err(hata_cevir)? {
            return red("Ismarlamak için masaya otur");
        }
        let kisiler = db.masadakiler(&i.oyun, i.id).map_err(hata_cevir)?;
        let kime: Vec<String> = match &i.kime {
            Some(k) => kisiler.iter().filter(|x| *x == k).cloned().collect(),
            None => kisiler.iter().filter(|x| **x != ben.id).cloned().collect(),
        };
        if kime.is_empty() {
            return red("Ismarlanacak kimse masada değil");
        }
        if !tepki_sirasi(&ben.id, simdi()) {
            return red("Garson yolda, bir saniye bekle");
        }
        let altin = db
            .ekle(&ben.id, -ucret * kime.len() as i64, neden)
            .map_err(hata_cevir)?;
        (kisiler, kime, altin)
    };
    koy(&i.oyun, i.id, &kime, (ikram, &ben.ad), simdi());
    let v = json!({ "tip": "ikram", "oyun": i.oyun, "masa": i.id, "kimden": ben.id, "ad": ben.ad,
                    "kime": kime, "ikram": ikram, "kalan": SURE_MS });
    for k in &kisiler {
        s.durum.kisiye(k, &v);
    }
    Ok(Json(json!({ "tamam": true, "altin": altin })))
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn masada_durur_sonra_kalkar() {
        let t = 5_000_000;
        koy("okey", 901, &["a".into(), "b".into()], ("cay", "Ege"), t);
        koy("okey", 902, &["c".into()], ("kahve", "Ege"), t);
        assert_eq!(durum("okey", 901, t + 1).len(), 2);
        assert_eq!(durum("tavla", 901, t + 1).len(), 0);
        // Yenisi eskisinin yerine geçer.
        koy("okey", 901, &["a".into()], ("lokum", "Ali"), t + 10);
        let a = durum("okey", 901, t + 20);
        let a = a.iter().find(|x| x["kisi"] == "a").unwrap();
        assert_eq!(
            (a["ikram"].as_str(), a["kimden"].as_str()),
            (Some("lokum"), Some("Ali"))
        );
        assert!(durum("okey", 902, t + SURE_MS).is_empty());
    }
}
