// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Malikânem: küçük bir idle oyun. Herkesin kendi malikânesi var; odalar (mutfak, mahzen, kütüphane, sinema,
//! oyun salonu) saatte altın üretir, sen yokken de. Üretilen altın depoda birikir; depo dolunca üretim durur
//! (Gözcü Kulesi depoyu büyütür). "Topla" ile altın cüzdana geçer; altınla odalar geliştirilir. Harcanan altın
//! malikânenin "görkemi"dir; en görkemli malikâneler sıralanır. Hesap tamamen sunucuda.

use crate::api::Sonuc;
use crate::db::{simdi, Db, Kullanici};
use crate::salon::{hata_cevir, oyuncu, Hata, R};
use crate::Sunucu;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::sync::Arc;

const SAAT: i64 = 3_600_000;

/// Oda: (kimlik, ad, seviye başına saatlik altın, ilk bedel). Üretimi 0 olan Gözcü Kulesi depoyu büyütür.
pub const ODALAR: [(&str, &str, i64, i64); 6] = [
    ("mutfak", "Mutfak", 25, 200),
    ("mahzen", "Şarap Mahzeni", 60, 900),
    ("kutuphane", "Kütüphane", 140, 3_500),
    ("sinema", "Sinema Salonu", 320, 12_000),
    ("oyun", "Oyun Salonu", 700, 40_000),
    ("kule", "Gözcü Kulesi", 0, 500),
];
pub const EN_UST: i64 = 20;
const KULE_EN_UST: i64 = 10;
/// Depo: 4 saat + kule seviyesi başına 2 saat (en çok 24 saat).
const DEPO_TABAN: i64 = 4;
const DEPO_KULE: i64 = 2;

pub fn kur(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS salon_malikane (
           kullanici TEXT PRIMARY KEY REFERENCES kullanicilar(id) ON DELETE CASCADE,
           odalar TEXT NOT NULL, son INTEGER NOT NULL, gorkem INTEGER NOT NULL DEFAULT 0);",
    )
}

/// Seviye `s` iken bir sonraki seviyenin bedeli (s = 0 ise kurma bedeli): ilk × 1,55^s, 10'a yuvarlı.
pub fn bedel(ilk: i64, s: i64) -> i64 {
    let b = ilk as f64 * 1.55f64.powi(s as i32);
    ((b / 10.0).round() as i64) * 10
}

#[derive(Debug, Clone, PartialEq)]
pub struct Malikane {
    pub seviye: [i64; ODALAR.len()],
    pub son: i64,
    pub gorkem: i64,
}

impl Malikane {
    pub fn saatlik(&self) -> i64 {
        ODALAR
            .iter()
            .zip(self.seviye)
            .map(|((_, _, u, _), s)| u * s)
            .sum()
    }
    pub fn depo_ms(&self) -> i64 {
        (DEPO_TABAN + DEPO_KULE * self.seviye[5]) * SAAT
    }
    /// `t` anında depoda biriken altın.
    pub fn biriken(&self, t: i64) -> i64 {
        let gecen = (t - self.son).clamp(0, self.depo_ms());
        self.saatlik() * gecen / SAAT
    }
    fn en_ust(i: usize) -> i64 {
        if i == 5 {
            KULE_EN_UST
        } else {
            EN_UST
        }
    }
}

fn odalar_yazi(m: &Malikane) -> String {
    let mut o = Map::new();
    for ((id, ..), s) in ODALAR.iter().zip(m.seviye) {
        if s > 0 {
            o.insert((*id).into(), json!(s));
        }
    }
    Value::Object(o).to_string()
}

impl Db {
    /// Malikâneyi okur; hiç açılmamışsa `None` (başkasına bakmak ona malikâne açmaz).
    pub fn malikane_oku(&self, k: &str) -> R<Option<Malikane>> {
        let v: Option<(String, i64, i64)> = self
            .0
            .query_row(
                "SELECT odalar, son, gorkem FROM salon_malikane WHERE kullanici = ?1",
                [k],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((o, son, gorkem)) = v else {
            return Ok(None);
        };
        let o: Value = serde_json::from_str(&o).unwrap_or_default();
        let mut seviye = [0; ODALAR.len()];
        for (i, (id, ..)) in ODALAR.iter().enumerate() {
            seviye[i] = o[*id].as_i64().unwrap_or(0).clamp(0, Malikane::en_ust(i));
        }
        Ok(Some(Malikane {
            seviye,
            son,
            gorkem,
        }))
    }

    pub fn malikane(&self, k: &str, t: i64) -> R<Malikane> {
        if let Some(m) = self.malikane_oku(k)? {
            return Ok(m);
        }
        // İlk ziyaret: mutfak hazır, ocak yanıyor.
        let mut m = Malikane {
            seviye: [0; ODALAR.len()],
            son: t,
            gorkem: 0,
        };
        m.seviye[0] = 1;
        self.0.execute(
            "INSERT INTO salon_malikane (kullanici, odalar, son, gorkem) VALUES (?1, ?2, ?3, 0)",
            params![k, odalar_yazi(&m), t],
        )?;
        Ok(m)
    }

    fn malikane_yaz(&self, k: &str, m: &Malikane) -> R<()> {
        self.0.execute(
            "UPDATE salon_malikane SET odalar = ?2, son = ?3, gorkem = ?4 WHERE kullanici = ?1",
            params![k, odalar_yazi(m), m.son, m.gorkem],
        )?;
        Ok(())
    }

    /// Depodakini cüzdana geçirir: (toplanan, yeni altın).
    pub fn malikane_topla(&self, k: &str, t: i64) -> R<(i64, i64)> {
        let mut m = self.malikane(k, t)?;
        let n = m.biriken(t);
        m.son = t;
        self.malikane_yaz(k, &m)?;
        let altin = self.ekle(k, n, "Malikâne geliri")?;
        Ok((n, altin))
    }

    /// Bir odayı kurar ya da bir seviye yükseltir (önce depo toplanır ki yeni hız geçmişe sayılmasın).
    pub fn malikane_gelistir(&self, k: &str, oda: &str, t: i64) -> R<(Malikane, i64)> {
        let i = ODALAR
            .iter()
            .position(|(id, ..)| *id == oda)
            .ok_or(Hata::Gecersiz("Böyle bir oda yok"))?;
        let m = self.malikane(k, t)?;
        if m.seviye[i] >= Malikane::en_ust(i) {
            return Err(Hata::Gecersiz("Bu oda en üst seviyede"));
        }
        let b = bedel(ODALAR[i].3, m.seviye[i]);
        if self.altin(k)? + m.biriken(t) < b {
            return Err(Hata::Yetersiz);
        }
        self.malikane_topla(k, t)?;
        let ad = ODALAR[i].1;
        let neden = if m.seviye[i] == 0 {
            format!("Malikâne: {ad} kuruldu")
        } else {
            format!("Malikâne: {ad} {}. seviye", m.seviye[i] + 1)
        };
        let altin = self.ekle(k, -b, &neden)?;
        let mut m = self.malikane(k, t)?;
        m.seviye[i] += 1;
        m.gorkem += b;
        self.malikane_yaz(k, &m)?;
        Ok((m, altin))
    }

    pub fn malikane_liderler(&self) -> R<Vec<(Kullanici, i64, i64)>> {
        let mut q = self.0.prepare(
            "SELECT k.id, k.ad, k.avatar, m.gorkem, m.odalar FROM salon_malikane m
             JOIN kullanicilar k ON k.id = m.kullanici WHERE m.gorkem > 0 ORDER BY m.gorkem DESC LIMIT 10",
        )?;
        let v = q
            .query_map([], |r| {
                let o: String = r.get(4)?;
                let o: Value = serde_json::from_str(&o).unwrap_or_default();
                let toplam = o
                    .as_object()
                    .map_or(0, |m| m.values().filter_map(Value::as_i64).sum());
                Ok((
                    Kullanici {
                        id: r.get(0)?,
                        ad: r.get(1)?,
                        avatar: r.get(2)?,
                    },
                    r.get(3)?,
                    toplam,
                ))
            })?
            .flatten()
            .collect();
        Ok(v)
    }
}

fn gorunum(db: &Db, k: &str, m: &Malikane, t: i64) -> R<Value> {
    let odalar: Vec<Value> = ODALAR
        .iter()
        .enumerate()
        .map(|(i, (id, ad, u, ilk))| {
            let s = m.seviye[i];
            let ust = Malikane::en_ust(i);
            json!({
                "id": id, "ad": ad, "seviye": s, "en_ust": ust,
                "saatlik": u * s, "artis": u,
                "bedel": (s < ust).then(|| bedel(*ilk, s)),
            })
        })
        .collect();
    let liderler: Vec<Value> = db
        .malikane_liderler()?
        .into_iter()
        .map(|(kisi, gorkem, seviye)| json!({ "kisi": kisi, "gorkem": gorkem, "seviye": seviye }))
        .collect();
    Ok(json!({
        "odalar": odalar,
        "saatlik": m.saatlik(),
        "biriken": m.biriken(t),
        "gecen_ms": (t - m.son).clamp(0, m.depo_ms()),
        "depo_ms": m.depo_ms(),
        "gorkem": m.gorkem,
        "altin": db.altin(k)?,
        "liderler": liderler,
    }))
}

/// GET /api/salon/malikane
pub async fn durum(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let db = s.db();
    let t = simdi();
    let m = db.malikane(&ben.id, t).map_err(hata_cevir)?;
    Ok(Json(gorunum(&db, &ben.id, &m, t).map_err(hata_cevir)?))
}

#[derive(Deserialize)]
pub struct Istek {
    eylem: String,
    #[serde(default)]
    oda: String,
}

/// POST /api/salon/malikane {eylem: topla | gelistir, oda}
pub async fn eylem(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(i): Json<Istek>) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let db = s.db();
    let t = simdi();
    let toplanan = match i.eylem.as_str() {
        "topla" => db.malikane_topla(&ben.id, t).map_err(hata_cevir)?.0,
        "gelistir" => {
            db.malikane_gelistir(&ben.id, &i.oda, t)
                .map_err(hata_cevir)?;
            0
        }
        _ => return Err(hata_cevir(Hata::Gecersiz("Bilinmeyen eylem"))),
    };
    let m = db.malikane(&ben.id, t).map_err(hata_cevir)?;
    let mut v = gorunum(&db, &ben.id, &m, t).map_err(hata_cevir)?;
    v["toplanan"] = json!(toplanan);
    Ok(Json(v))
}

#[cfg(test)]
mod testler {
    use super::*;

    fn db() -> Db {
        let d = Db::bellekte();
        d.0.execute(
            "INSERT INTO kullanicilar (id, ad, ilk, son) VALUES ('u', 'Ali', 0, 0)",
            [],
        )
        .unwrap();
        d
    }

    #[test]
    fn bedel_ve_depo() {
        assert_eq!(bedel(200, 0), 200);
        assert_eq!(bedel(200, 1), 310);
        assert!(bedel(40_000, 19) > 100_000_000);
        let mut m = Malikane {
            seviye: [0; 6],
            son: 0,
            gorkem: 0,
        };
        m.seviye[0] = 2;
        assert_eq!(m.saatlik(), 50);
        assert_eq!(m.biriken(SAAT), 50);
        // Depo 4 saatte dolar; sonrası birikmez.
        assert_eq!(m.biriken(10 * SAAT), 200);
        m.seviye[5] = 3;
        assert_eq!(m.biriken(10 * SAAT), 500);
    }

    #[test]
    fn topla_ve_gelistir() {
        let d = db();
        let t0 = 1_000 * SAAT;
        assert_eq!(d.malikane_oku("u").unwrap(), None);
        let m = d.malikane("u", t0).unwrap();
        assert_eq!(m.seviye[0], 1);
        let a0 = d.altin("u").unwrap();
        // 2 saat: mutfak 1 → 50 altın.
        assert_eq!(d.malikane_topla("u", t0 + 2 * SAAT).unwrap(), (50, a0 + 50));
        // Mahzen kur (900): önce 1 saatlik 25 toplanır.
        let (m, altin) = d.malikane_gelistir("u", "mahzen", t0 + 3 * SAAT).unwrap();
        assert_eq!(m.seviye[1], 1);
        assert_eq!(m.gorkem, 900);
        assert_eq!(altin, a0 + 75 - 900);
        assert_eq!(m.saatlik(), 85);
        assert!(matches!(
            d.malikane_gelistir("u", "yok", t0),
            Err(Hata::Gecersiz(_))
        ));
        assert!(matches!(
            d.malikane_gelistir("u", "oyun", t0 + 3 * SAAT),
            Err(Hata::Yetersiz)
        ));
        let l = d.malikane_liderler().unwrap();
        assert_eq!((l[0].1, l[0].2), (900, 2));
    }
}
