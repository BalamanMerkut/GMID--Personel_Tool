// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Altın Salonu'nda birlikte oynama: bütün oyunların açık masaları tek listede, ve masadayken çevrim içi bir
//! arkadaşı masaya çağırma (ona bildirim gider; aynı kişi aynı masaya dakikada bir çağrılabilir), masadakilere hızlı tepki.

use crate::api::{hata, Sonuc};
use crate::db::{simdi, Db};
use crate::salon::{hata_cevir, oyuncu, R};
use crate::Sunucu;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

const ARALIK_MS: i64 = 60_000;
/// Bir kişi bu kadar arayla tepki gönderebilir (uygulamada da aynı).
const TEPKI_MS: i64 = 1_800;
/// Uygulamadaki `Tepkiler.svelte` ile aynı anahtarlar; başkası yollanamaz (serbest yazı yok).
const TEPKILER: [&str; 12] = [
    "gul", "alkis", "ates", "sok", "agla", "hava", "sans", "hadi", "eyvah", "tebrik", "iyioyun",
    "bidaha",
];

pub(crate) fn oyun_adi(oyun: &str) -> Option<&'static str> {
    Some(match oyun {
        "poker" => "poker",
        "okey" => "okey",
        "okey101" => "101 okey",
        "bjmasa" => "blackjack",
        "kazik" => "Dost Kazığı",
        "satranc" => "satranç",
        "dama" => "dama",
        "rulet" => "rulet",
        "tavla" => "tavla",
        "emlak" => "Malikâne Emlak",
        _ => return None,
    })
}

/// (çağıran, çağrılan, oyun, masa)
type Cagri = (String, String, String, i64);

/// Bu çağrı şimdi gönderilebilir mi (gönderilecekse zamanını yazar).
fn sira_geldi(c: Cagri, t: i64) -> bool {
    static S: OnceLock<Mutex<HashMap<Cagri, i64>>> = OnceLock::new();
    let mut m = S
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    m.retain(|_, z| t - *z < ARALIK_MS);
    if m.contains_key(&c) {
        return false;
    }
    m.insert(c, t);
    true
}

/// Kişi şimdi tepki gönderebilir mi (gönderecekse zamanını yazar).
pub(crate) fn tepki_sirasi(kim: &str, t: i64) -> bool {
    static S: OnceLock<Mutex<HashMap<String, i64>>> = OnceLock::new();
    let mut m = S
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    m.retain(|_, z| t - *z < TEPKI_MS);
    if m.contains_key(kim) {
        return false;
    }
    m.insert(kim.into(), t);
    true
}

impl Db {
    /// Masada oturan insanlar.
    pub(crate) fn masadakiler(&self, oyun: &str, id: i64) -> R<Vec<String>> {
        let mut q = self.0.prepare(if oyun == "poker" {
            "SELECT kullanici FROM salon_oturan WHERE masa = ?1"
        } else {
            "SELECT kullanici FROM salon_oda_oturan WHERE oda = ?1"
        })?;
        let l = q.query_map([id], |r| r.get(0))?;
        Ok(l.collect::<Result<_, _>>()?)
    }

    /// Bütün oyunların açık masaları: `{oyun, id, sahip, alt, durum, oynaniyor, koltuklar}`.
    pub fn butun_masalar(&self) -> R<Vec<Value>> {
        let mut v = Vec::new();
        for oyun in [
            "okey", "okey101", "tavla", "rulet", "emlak", "bjmasa", "kazik", "satranc", "dama",
        ] {
            for mut o in self.odalar(oyun)? {
                o["oyun"] = json!(oyun);
                v.push(o);
            }
        }
        for m in self.masalar()? {
            let mut koltuklar = m["oyuncular"].as_array().cloned().unwrap_or_default();
            koltuklar.resize(6.max(koltuklar.len()), Value::Null);
            let oynaniyor = m["oynaniyor"] == json!(true);
            v.push(json!({
                "oyun": "poker", "id": m["id"], "sahip": m["sahip"],
                "alt": format!("Körler {}/{}", m["kucuk"], m["buyuk"]),
                "durum": if oynaniyor { "El oynanıyor" } else { "Bekliyor" },
                "oynaniyor": oynaniyor, "koltuklar": koltuklar,
            }));
        }
        Ok(v)
    }

    /// Kişi bu masada oturuyor mu.
    pub(crate) fn masada_mi(&self, kisi: &str, oyun: &str, id: i64) -> R<bool> {
        if oyun == "poker" {
            return Ok(self.oturdugu(kisi)? == Some(id));
        }
        Ok(self.odasi(kisi)? == Some(id) && self.oda(id)?.is_some_and(|(o, _)| o.ad() == oyun))
    }
}

/// GET /api/salon/masalar
pub async fn masalar(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    oyuncu(&s, &h)?;
    let l = s.db().butun_masalar().map_err(hata_cevir)?;
    Ok(Json(json!({ "masalar": l })))
}

#[derive(Deserialize)]
pub struct Istek {
    oyun: String,
    id: i64,
    kime: String,
}

/// POST /api/salon/cagir {oyun, id, kime}: oturduğum masaya çevrim içi bir arkadaşımı çağırır.
pub async fn cagir(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(i): Json<Istek>) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let red = |y: &str| Err(hata(StatusCode::BAD_REQUEST, y));
    let Some(ad) = oyun_adi(&i.oyun) else {
        return red("Böyle bir oyun yok");
    };
    {
        let db = s.db();
        if !db.arkadas_mi(&ben.id, &i.kime) {
            return red("Yalnız arkadaşlarını çağırabilirsin");
        }
        if !db.masada_mi(&ben.id, &i.oyun, i.id).map_err(hata_cevir)? {
            return red("Çağırmak için önce masaya otur");
        }
        if db.masada_mi(&i.kime, &i.oyun, i.id).map_err(hata_cevir)? {
            return red("Zaten bu masada");
        }
        if db.yasak(&i.kime, simdi()).map_err(hata_cevir)?.is_some() {
            return red("Şu an Altın Salonu'na giremiyor");
        }
    }
    if s.durum.kisi(&i.kime).is_none() {
        return red("Şu an çevrim içi değil");
    }
    if !sira_geldi(
        (ben.id.clone(), i.kime.clone(), i.oyun.clone(), i.id),
        simdi(),
    ) {
        return red("Az önce çağırdın, bir dakika bekle");
    }
    crate::bildirim::haber(
        &s,
        &i.kime,
        &json!({ "tip": "bildirim", "tur": "masa", "kisi": ben, "metin": ad, "oyun": i.oyun, "masa": i.id }),
    );
    Ok(Json(json!({ "tamam": true })))
}

#[derive(Deserialize)]
pub struct MasaIstek {
    oyun: String,
    id: i64,
}

/// GET /api/salon/duyur?oyun=…&id=…: masa Discord'da duyurulabilir mi, duyuruldu mu.
pub async fn duyuru_hali(
    State(s): State<Arc<Sunucu>>,
    h: HeaderMap,
    Query(i): Query<MasaIstek>,
) -> Sonuc {
    oyuncu(&s, &h)?;
    let (var, duyuruldu) = crate::bot::masa_karti::hal(&s.db(), &i.oyun, i.id);
    Ok(Json(json!({ "var": var, "duyuruldu": duyuruldu })))
}

/// POST /api/salon/duyur {oyun, id}: oturduğum masanın kartını Discord'daki oyuncu arama kanalına koyar.
pub async fn duyur(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(i): Json<MasaIstek>) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let red = |y: &str| Err(hata(StatusCode::BAD_REQUEST, y));
    if oyun_adi(&i.oyun).is_none() {
        return red("Böyle bir oyun yok");
    }
    if !s
        .db()
        .masada_mi(&ben.id, &i.oyun, i.id)
        .map_err(hata_cevir)?
    {
        return red("Duyurmak için önce masaya otur");
    }
    // Masa açıp kapatarak kanal doldurulmasın.
    if !sira_geldi((ben.id, "#discord".into(), String::new(), 0), simdi()) {
        return red("Az önce bir masa duyurdun, bir dakika bekle");
    }
    let r = tokio::task::spawn_blocking(move || crate::bot::masa_karti::duyur(&i.oyun, i.id)).await;
    match r {
        Ok(Ok(())) => Ok(Json(json!({ "tamam": true }))),
        Ok(Err(e)) => red(e),
        Err(_) => red("Discord'a yazılamadı, biraz sonra yeniden dene"),
    }
}

#[derive(Deserialize)]
pub struct TepkiIstek {
    oyun: String,
    id: i64,
    tepki: String,
}

/// POST /api/salon/tepki {oyun, id, tepki}: masadaki herkeste gönderenin resminin üstünde görünür; saklanmaz.
pub async fn tepki(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(i): Json<TepkiIstek>) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let red = |y: &str| Err(hata(StatusCode::BAD_REQUEST, y));
    if oyun_adi(&i.oyun).is_none() || !TEPKILER.contains(&i.tepki.as_str()) {
        return red("Böyle bir tepki yok");
    }
    let kisiler = {
        let db = s.db();
        if !db.masada_mi(&ben.id, &i.oyun, i.id).map_err(hata_cevir)? {
            return red("Tepki göndermek için masaya otur");
        }
        db.masadakiler(&i.oyun, i.id).map_err(hata_cevir)?
    };
    // Çok sık basılırsa sessizce geçilir.
    if tepki_sirasi(&ben.id, simdi()) {
        let v = json!({ "tip": "tepki", "oyun": i.oyun, "masa": i.id, "kisi": ben.id, "tepki": i.tepki });
        for k in &kisiler {
            s.durum.kisiye(k, &v);
        }
    }
    Ok(Json(json!({ "tamam": true })))
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::db::Kullanici;

    fn kisi(db: &Db, id: &str) -> Kullanici {
        let k = Kullanici {
            id: id.into(),
            ad: id.to_uppercase(),
            avatar: None,
        };
        db.giris(&k).unwrap();
        k
    }

    #[test]
    fn dakikada_bir() {
        let c = |k: &str| ("a".to_string(), k.to_string(), "okey".to_string(), 7);
        let t = 1_000_000_000;
        assert!(sira_geldi(c("b"), t));
        assert!(!sira_geldi(c("b"), t + 30_000));
        assert!(sira_geldi(c("d"), t + 30_000));
        assert!(sira_geldi(c("b"), t + ARALIK_MS + 1));
    }

    #[test]
    fn tepki_araligi() {
        assert!(tepki_sirasi("x", 1000));
        assert!(!tepki_sirasi("x", 2000));
        assert!(tepki_sirasi("y", 2000));
        assert!(tepki_sirasi("x", 1000 + TEPKI_MS));
    }

    #[test]
    fn butun_oyunlar_tek_listede() {
        let db = Db::bellekte();
        let (a, b) = (kisi(&db, "a"), kisi(&db, "b"));
        let okey = db.oda_ac(&a, "okey", &json!({ "giris": 0 })).unwrap();
        let poker = db.masa_ac(&b, 5, 400, true).unwrap();
        let l = db.butun_masalar().unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0]["oyun"], "okey");
        assert_eq!(l[0]["koltuklar"][0]["kullanici"], "a");
        assert_eq!(l[1]["oyun"], "poker");
        assert_eq!(l[1]["alt"], "Körler 5/10");
        assert_eq!(l[1]["koltuklar"].as_array().unwrap().len(), 6);
        assert_eq!(l[1]["koltuklar"][0]["kullanici"], "b");
        assert!(db.masada_mi("a", "okey", okey).unwrap());
        assert!(!db.masada_mi("a", "rulet", okey).unwrap());
        assert!(!db.masada_mi("a", "poker", poker).unwrap());
        assert!(db.masada_mi("b", "poker", poker).unwrap());
        assert_eq!(db.masadakiler("okey", okey).unwrap(), ["a"]);
        assert_eq!(db.masadakiler("poker", poker).unwrap(), ["b"]);
    }
}
