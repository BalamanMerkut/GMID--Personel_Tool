// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Topluluk puanları: herkesin GMID Tool'da verip paylaştığı oyun / film / dizi puanlarından ortalama.
//! Kaynak profillerdeki `puanlar` (ayrı tablo yok; küçük topluluk için her istekte toplanır, 60 sn önbellek).
//!
//! - `GET /api/topluluk/puanlar` → `{ puanlar: { anahtar: { ort, sayi } } }` (arşiv kartlarında topluluk puanı)
//! - `GET /api/topluluk/puan?anahtar=` → ortalama, 1-10 dağılımı, kişiler (puan, yorum, durum)
//! - Discord `/puan ad:` ve `/öner` bunları kullanır.

use crate::api::{hata, kim, Sonuc};
use crate::db::Db;
use crate::sosyal::Profil;
use crate::Sunucu;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq)]
pub struct Oy {
    pub kullanici: String,
    pub puan: Option<f64>,
    pub yorum: Option<String>,
    pub durum: Option<String>,
    pub zaman: i64,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Toplu {
    pub anahtar: String,
    pub ad: String,
    pub tur: String,
    pub kapak: Option<String>,
    pub yil: Option<i64>,
    pub oylar: Vec<Oy>,
    /// Oyuncular ve yönetmenler (film/dizi).
    pub kisiler: Vec<String>,
}

impl Toplu {
    pub fn puanlar(&self) -> Vec<f64> {
        self.oylar.iter().filter_map(|o| o.puan).collect()
    }
    pub fn ortalama(&self) -> Option<f64> {
        let p = self.puanlar();
        (!p.is_empty()).then(|| (p.iter().sum::<f64>() / p.len() as f64 * 10.0).round() / 10.0)
    }
    /// 1..10 arası her tam puana kaç oy düştü.
    pub fn dagilim(&self) -> [usize; 10] {
        let mut d = [0; 10];
        for p in self.puanlar() {
            d[(p.round().clamp(1.0, 10.0) as usize) - 1] += 1;
        }
        d
    }
}

/// Profillerden toplar (kişi → profil).
pub fn topla(profiller: &[(String, Profil)]) -> HashMap<String, Toplu> {
    let mut m: HashMap<String, Toplu> = HashMap::new();
    for (k, p) in profiller {
        for x in &p.puanlar {
            if x.puan.is_none() && x.yorum.as_deref().is_none_or(|y| y.trim().is_empty()) {
                continue;
            }
            let t = m.entry(x.anahtar.clone()).or_insert_with(|| Toplu {
                anahtar: x.anahtar.clone(),
                ad: x.ad.clone(),
                tur: x.tur.clone(),
                ..Default::default()
            });
            if t.kapak.is_none() {
                t.kapak = x.kapak.clone();
            }
            if t.yil.is_none() {
                t.yil = x.yil;
            }
            for k in &x.kisiler {
                if !t.kisiler.contains(k) {
                    t.kisiler.push(k.clone());
                }
            }
            t.oylar.push(Oy {
                kullanici: k.clone(),
                puan: x.puan.map(|p| p.clamp(1.0, 10.0)),
                yorum: x.yorum.clone().filter(|y| !y.trim().is_empty()),
                durum: x.durum.clone(),
                zaman: x.guncelleme,
            });
        }
    }
    for t in m.values_mut() {
        t.oylar.sort_by_key(|o| std::cmp::Reverse(o.zaman));
    }
    m
}

/// Türkçe küçük harf, aksansız, yalnız harf/rakam.
pub fn sade(s: &str) -> String {
    s.to_lowercase()
        .replace("i\u{307}", "i")
        .chars()
        .map(|c| match c {
            'ç' => 'c',
            'ğ' => 'g',
            'ı' => 'i',
            'ö' => 'o',
            'ş' => 's',
            'ü' => 'u',
            c => c,
        })
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Ada göre en uygun kayıt (tam eşleşme > baştan > içinde; eşitse çok oylu).
pub fn bul<'a>(m: &'a HashMap<String, Toplu>, ad: &str) -> Option<&'a Toplu> {
    let a = sade(ad);
    if a.is_empty() {
        return None;
    }
    m.values()
        .filter_map(|t| {
            let s = sade(&t.ad);
            let derece = if s == a {
                3
            } else if s.starts_with(&a) {
                2
            } else if s.contains(&a) {
                1
            } else {
                return None;
            };
            Some(((derece, t.puanlar().len()), t))
        })
        .max_by_key(|(k, _)| *k)
        .map(|(_, t)| t)
}

/// Öneriler: en az 2 kişinin puanladığı, kişinin henüz puanlamadığı, ortalaması en yüksekler.
pub fn oneriler<'a>(
    m: &'a HashMap<String, Toplu>,
    kisi: &str,
    tur: Option<&str>,
    n: usize,
) -> Vec<&'a Toplu> {
    let mut v: Vec<&Toplu> = m
        .values()
        .filter(|t| tur.is_none_or(|x| t.tur == x))
        .filter(|t| t.puanlar().len() >= 2 && !t.oylar.iter().any(|o| o.kullanici == kisi))
        .collect();
    v.sort_by(|a, b| {
        b.ortalama()
            .unwrap_or(0.0)
            .total_cmp(&a.ortalama().unwrap_or(0.0))
            .then(b.puanlar().len().cmp(&a.puanlar().len()))
    });
    v.truncate(n);
    v
}

pub type Puanlar = Arc<HashMap<String, Toplu>>;
/// Bu kişinin (oyuncu/yönetmen) oynadığı, toplulukta puanlanmış yapımlar; ortalamaya göre. (ad, yapımlar)
pub fn kisiyle<'a>(m: &'a HashMap<String, Toplu>, ad: &str) -> Option<(String, Vec<&'a Toplu>)> {
    let a = sade(ad);
    if a.len() < 3 {
        return None;
    }
    let mut bulunan: Option<String> = None;
    let mut v: Vec<&Toplu> = m
        .values()
        .filter(|t| {
            t.kisiler.iter().any(|k| {
                let ok = sade(k).contains(&a);
                if ok && bulunan.is_none() {
                    bulunan = Some(k.clone());
                }
                ok
            })
        })
        .collect();
    v.sort_by(|a, b| {
        b.ortalama()
            .unwrap_or(0.0)
            .total_cmp(&a.ortalama().unwrap_or(0.0))
    });
    bulunan.map(|b| (b, v))
}

static ONBELLEK: Mutex<Option<(i64, Puanlar)>> = Mutex::new(None);

/// Bütün profillerden toplu puanlar (60 sn önbellekli).
pub fn hepsi(db: &Db) -> Arc<HashMap<String, Toplu>> {
    let simdi = crate::db::simdi();
    if let Ok(o) = ONBELLEK.lock() {
        if let Some((t, m)) = o.as_ref() {
            if simdi - t < 60_000 {
                return m.clone();
            }
        }
    }
    let profiller: Vec<(String, Profil)> =
        db.0.prepare("SELECT kullanici, veri FROM profiller")
            .and_then(|mut q| {
                q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                    .map(|x| x.flatten().collect::<Vec<_>>())
            })
            .unwrap_or_default()
            .into_iter()
            .map(|(k, v)| (k, serde_json::from_str(&v).unwrap_or_default()))
            .collect();
    let m = Arc::new(topla(&profiller));
    if let Ok(mut o) = ONBELLEK.lock() {
        *o = Some((simdi, m.clone()));
    }
    m
}

/// GET /api/topluluk/puanlar
pub async fn liste(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    kim(&s, &h)?;
    let m = hepsi(&s.db());
    let v: serde_json::Map<String, serde_json::Value> = m
        .values()
        .filter_map(|t| {
            let o = t.ortalama()?;
            Some((
                t.anahtar.clone(),
                json!({ "ort": o, "sayi": t.puanlar().len() }),
            ))
        })
        .collect();
    Ok(Json(json!({ "puanlar": v })))
}

#[derive(Deserialize)]
pub struct TekSorgu {
    anahtar: String,
}

/// GET /api/topluluk/puan?anahtar=
pub async fn tek(State(s): State<Arc<Sunucu>>, h: HeaderMap, Query(q): Query<TekSorgu>) -> Sonuc {
    kim(&s, &h)?;
    let db = s.db();
    let m = hepsi(&db);
    let Some(t) = m.get(&q.anahtar) else {
        return Err(hata(
            StatusCode::NOT_FOUND,
            "Bunu toplulukta henüz kimse puanlamamış.",
        ));
    };
    let kisiler: Vec<serde_json::Value> = t
        .oylar
        .iter()
        .filter_map(|o| {
            let k = db.kullanici(&o.kullanici)?;
            Some(json!({ "kisi": k, "puan": o.puan, "yorum": o.yorum, "durum": o.durum, "zaman": o.zaman }))
        })
        .collect();
    Ok(Json(json!({
        "ad": t.ad, "tur": t.tur, "kapak": t.kapak, "yil": t.yil,
        "ort": t.ortalama(), "sayi": t.puanlar().len(), "dagilim": t.dagilim(), "kisiler": kisiler,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sosyal::Puan;

    fn puan(anahtar: &str, ad: &str, p: Option<f64>, yorum: Option<&str>) -> Puan {
        Puan {
            anahtar: anahtar.into(),
            tur: "movie".into(),
            ad: ad.into(),
            kapak: None,
            puan: p,
            yorum: yorum.map(String::from),
            durum: None,
            yil: Some(2015),
            guncelleme: 1,
            kisiler: vec!["George Miller".into(), "Tom Hardy".into()],
        }
    }

    #[test]
    fn toplanir_bulunur_onerilir() {
        let p = |v: Vec<Puan>| Profil {
            oyunlar: vec![],
            puanlar: v,
        };
        let m = topla(&[
            (
                "a".into(),
                p(vec![
                    puan("title:1", "Mad Max: Fury Road", Some(9.0), Some("Efsane")),
                    puan("title:2", "Venom", Some(6.0), None),
                ]),
            ),
            (
                "b".into(),
                p(vec![
                    puan("title:1", "Mad Max: Fury Road", Some(8.0), None),
                    puan("title:2", "Venom", Some(5.0), None),
                ]),
            ),
            (
                "c".into(),
                p(vec![puan("title:3", "Inception", None, None)]),
            ),
        ]);
        assert_eq!(m.len(), 2, "puansız ve yorumsuz kayıt sayılmaz");
        let t = &m["title:1"];
        assert_eq!(t.ortalama(), Some(8.5));
        assert_eq!(t.dagilim()[8], 1);
        assert_eq!(bul(&m, "mad max").unwrap().anahtar, "title:1");
        assert_eq!(bul(&m, "VENOM").unwrap().anahtar, "title:2");
        assert!(bul(&m, "yok").is_none());
        let o = oneriler(&m, "c", Some("movie"), 5);
        assert_eq!(
            o.iter().map(|t| t.anahtar.as_str()).collect::<Vec<_>>(),
            ["title:1", "title:2"]
        );
        assert!(oneriler(&m, "a", None, 5).is_empty());
        assert_eq!(sade("Şahin Kılıç"), "sahinkilic");
        let (ad, l) = kisiyle(&m, "tom hardy").unwrap();
        assert_eq!((ad.as_str(), l.len()), ("Tom Hardy", 2));
        assert_eq!(l[0].anahtar, "title:1");
        assert!(kisiyle(&m, "Brad Pitt").is_none());
    }
}
