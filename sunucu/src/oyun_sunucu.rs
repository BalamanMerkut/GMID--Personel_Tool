// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Topluluğun oyun sunucuları: açık mı, kaç kişi var, hangi harita. Bir kez buradan sorulur; GMID Tool'un Sunucular
//! ekranı ve Discord'daki durum kartı aynı sonucu okur. Liste `topluluk/sunucular.json`; kişinin kendi eklediği
//! sunucuları onun uygulaması kendisi sorar. Sorgu kodu uygulamayla ortaktır.

use crate::api::{hata, kim, Sonuc};
use crate::Sunucu;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use query::Info;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[allow(dead_code)]
#[path = "../../src-tauri/src/servers/games.rs"]
mod games;
#[path = "../../src-tauri/src/servers/query.rs"]
pub mod query;

const LISTE: &str =
    "https://raw.githubusercontent.com/BalamanMerkut/GMID--Personel_Tool/HEAD/topluluk/sunucular.json";
/// İnternetten alınamazsa programla gelen liste.
const YEDEK_LISTE: &str = include_str!("../../topluluk/sunucular.json");
const LISTE_TAZE: Duration = Duration::from_secs(3600);
/// Sonuç bu kadar süre herkese aynen verilir.
const TAZE: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, PartialEq)]
pub struct Oyun {
    pub id: String,
    pub ad: String,
    pub tur: String,
    pub host: String,
    pub port: u16,
    pub sorgu: u16,
}

/// Oyun sunucusu ve son hali (`Err`: neden yanıt yok).
pub type Hal = (Oyun, Result<Info, String>);

fn liste_oku(metin: &str) -> Vec<Oyun> {
    let v: Value = serde_json::from_str(metin).unwrap_or(Value::Null);
    let kapi = |x: &Value| x.as_u64().and_then(|p| u16::try_from(p).ok());
    v["servers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let port = kapi(&s["port"])?;
            let tur = s["game"].as_str()?.to_string();
            // Valheim sorguya bir sonraki kapıdan yanıt verir.
            let fark = games::find(&tur).map_or(0, |g| g.query_offset);
            Some(Oyun {
                id: s["id"].as_str()?.to_string(),
                // "Valheim · TR/EU-GMID Community Server" → "Valheim"
                ad: s["name"].as_str()?.split(" · ").next()?.to_string(),
                host: s["host"].as_str()?.to_string(),
                port,
                sorgu: kapi(&s["queryPort"]).unwrap_or(port.saturating_add(fark)),
                tur,
            })
        })
        .collect()
}

fn liste() -> Vec<Oyun> {
    static BELLEK: Mutex<Option<(Instant, Vec<Oyun>)>> = Mutex::new(None);
    let mut b = BELLEK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, l)) = &*b {
        if t.elapsed() < LISTE_TAZE {
            return l.clone();
        }
    }
    let ajan: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    let adres = std::env::var("GMID_SUNUCU_LISTESI").unwrap_or_else(|_| LISTE.to_string());
    let l = ajan
        .get(&adres)
        .call()
        .ok()
        .and_then(|r| r.into_body().read_to_string().ok())
        .map(|m| liste_oku(&m))
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| liste_oku(YEDEK_LISTE));
    *b = Some((Instant::now(), l.clone()));
    l
}

fn sor(o: &Oyun) -> Result<Info, String> {
    let g = games::find(&o.tur).ok_or("Bu oyun sorgulanamıyor")?;
    query::query(g.proto, &o.host, o.sorgu)
}

/// Bütün sunucuların hali (en çok 20 sn önceki). Ağ bekler; aynı anda soranlar tek sorguyu bekler.
pub fn haller() -> Arc<Vec<Hal>> {
    static BELLEK: Mutex<Option<(Instant, Arc<Vec<Hal>>)>> = Mutex::new(None);
    let mut b = BELLEK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, l)) = &*b {
        if t.elapsed() < TAZE {
            return l.clone();
        }
    }
    let l = liste();
    let yeni: Vec<Hal> = std::thread::scope(|sc| {
        let isler: Vec<_> = l
            .iter()
            .map(|o| sc.spawn(move || (o.clone(), sor(o))))
            .collect();
        isler.into_iter().filter_map(|i| i.join().ok()).collect()
    });
    let yeni = Arc::new(yeni);
    *b = Some((Instant::now(), yeni.clone()));
    yeni
}

/// GET /api/oyun-sunuculari: `[{ id, host, port, info }]`; `info` boşsa yanıt vermiyor.
pub async fn ver(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    kim(&s, &h)?;
    let l = tokio::task::spawn_blocking(haller)
        .await
        .map_err(|e| hata(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let mut cevap = Vec::new();
    for (o, r) in l.iter() {
        let info = r.as_ref().ok();
        let satir = json!({ "id": o.id, "host": o.host, "port": o.port, "info": info });
        cevap.push(satir);
    }
    Ok(Json(cevap.into()))
}

/// Denemeler için programla gelen liste.
#[cfg(test)]
pub fn ornek() -> Vec<Oyun> {
    liste_oku(YEDEK_LISTE)
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn liste_ve_kapilar() {
        let l = ornek();
        assert!(l.len() >= 5);
        let bul = |a: &str| l.iter().find(|o| o.ad == a).unwrap();
        assert_eq!(bul("Valheim").sorgu, 2457);
        assert_eq!(bul("Unturned").sorgu, 27031);
        assert_eq!(bul("Counter-Strike 1.6").sorgu, 27015);
        assert!(l.iter().all(|o| games::find(&o.tur).is_some()));
    }
}
