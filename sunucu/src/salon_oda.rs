// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Salon oyun odaları: Rulet, Okey, Emlak. Hepsi aynı kalıpta çalışır: oda açılır, koltuklara oturulur
//! (sunucu listesi gibi lobide boş koltuk "+" olarak görünür), oyun kuralları kendi modülünde saf kod
//! olarak durur; altın hareketleri (`Odeme`) burada cüzdana işlenir. Poker kendi masa düzeninde kalır.
//!
//! Her istek odanın zamanını işler (süresi dolan sıra, botların hamlesi, çark dönüşü), uygulamayı kapatıp
//! 5 dakika bakmayan kişi kalkar (oyun sürüyorsa yerine bilgisayar oynar). İçinde insan kalmayan oda silinir.

use crate::api::{hata, Sonuc};
use crate::db::{simdi, Db, Kullanici};
use crate::istatistik::Bitis;
use crate::salon::{hata_cevir, oyuncu, Hata, R};
use crate::{emlak, okey, rulet, Sunucu};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;

/// Uygulamayı kapatan (5 dk bakmayan) kişi odadan kalkar.
const UZAK_MS: i64 = 5 * 60_000;

pub fn kur(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS salon_oda (
           id INTEGER PRIMARY KEY AUTOINCREMENT, oyun TEXT NOT NULL, durum TEXT NOT NULL, guncelleme INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS salon_oda_oturan (
           kullanici TEXT PRIMARY KEY REFERENCES kullanicilar(id) ON DELETE CASCADE, oda INTEGER NOT NULL);",
    )
}

/// Bir koltuk: insan ya da bilgisayar.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Koltuk {
    pub kullanici: Option<String>,
    pub ad: String,
    pub avatar: Option<String>,
    pub bot: bool,
    #[serde(default)]
    pub gorulme: i64,
}

impl Koltuk {
    pub fn insan(k: &Kullanici, t: i64) -> Koltuk {
        Koltuk {
            kullanici: Some(k.id.clone()),
            ad: k.ad.clone(),
            avatar: k.avatar.clone(),
            bot: false,
            gorulme: t,
        }
    }
    pub fn bot(ad: &str) -> Koltuk {
        Koltuk {
            kullanici: None,
            ad: ad.to_string(),
            avatar: None,
            bot: true,
            gorulme: 0,
        }
    }
    pub fn bu_mu(&self, k: &str) -> bool {
        self.kullanici.as_deref() == Some(k)
    }
    pub fn json(&self, ben: Option<&str>) -> Value {
        json!({ "ad": self.ad, "avatar": self.avatar, "bot": self.bot, "kullanici": self.kullanici,
                "ben": ben.is_some_and(|b| self.bu_mu(b)) })
    }
}

/// Koltuk listesini lobi / oyun görünümü için yazar (boş koltuk null).
pub fn koltuk_json(k: &[Option<Koltuk>], ben: Option<&str>) -> Vec<Value> {
    k.iter()
        .map(|x| x.as_ref().map_or(Value::Null, |x| x.json(ben)))
        .collect()
}

/// Bu koltuklardan kullanıcınınki.
pub fn koltugu(k: &[Option<Koltuk>], kim: &str) -> Option<usize> {
    k.iter()
        .position(|x| x.as_ref().is_some_and(|x| x.bu_mu(kim)))
}

/// Cüzdana işlenecek altın hareketi (eksi: ödenen, artı: kazanılan).
#[derive(Debug, PartialEq)]
pub struct Odeme {
    pub kullanici: String,
    pub miktar: i64,
    pub neden: &'static str,
    /// Biten oyunun deftere yazılacak sonucu: (oyun, altın farkı, bitiş).
    pub sonuc: Option<(&'static str, i64, Bitis)>,
}

impl Odeme {
    pub fn yeni(kullanici: &str, miktar: i64, neden: &'static str) -> Odeme {
        Odeme {
            kullanici: kullanici.to_string(),
            miktar,
            neden,
            sonuc: None,
        }
    }

    /// Altın taşımayan, yalnız istatistiğe yazılan oyun sonucu.
    pub fn sonuc(kullanici: &str, oyun: &'static str, net: i64, b: Bitis) -> Odeme {
        Odeme {
            sonuc: Some((oyun, net, b)),
            ..Odeme::yeni(kullanici, 0, "")
        }
    }
}

pub type Sonucu = Result<Vec<Odeme>, &'static str>;

/// Her oyunun odaya sunduğu yüz.
pub trait Oyun {
    fn koltuklar(&self) -> &[Option<Koltuk>];
    fn koltuklar_mut(&mut self) -> &mut [Option<Koltuk>];
    fn sahip(&self) -> &str;
    /// `yer` boşsa ilk boş koltuk. `bakiye`: oturanın altını (giriş ücreti için).
    fn otur(&mut self, ben: &Kullanici, yer: Option<usize>, bakiye: i64, t: i64) -> Sonucu;
    fn kalk(&mut self, kim: &str, t: i64) -> Vec<Odeme>;
    /// Zamanla olanlar; `bakiye` oturanların altınını söyler (el başı giriş ücreti için).
    fn zaman(&mut self, t: i64, bakiye: &dyn Fn(&str) -> i64) -> Vec<Odeme>;
    fn hamle(&mut self, kim: &str, e: &Value, bakiye: i64, t: i64) -> Sonucu;
    fn gorunum(&self, ben: Option<&str>, t: i64) -> Value;
    /// Lobi satırı için: {alt, durum, oynaniyor}.
    fn ozet(&self) -> Value;
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "oyun", rename_all = "lowercase")]
pub enum Oda {
    Rulet(rulet::Masa),
    Okey(okey::Masa),
    Emlak(emlak::Masa),
}

impl Oda {
    pub fn yeni(oyun: &str, ben: &Kullanici, ayar: &Value, t: i64) -> Result<Oda, &'static str> {
        Ok(match oyun {
            "rulet" => Oda::Rulet(rulet::Masa::yeni(&ben.id, ayar, t)?),
            "okey" => Oda::Okey(okey::Masa::yeni(&ben.id, ayar, t)?),
            "emlak" => Oda::Emlak(emlak::Masa::yeni(&ben.id, ayar, t)?),
            _ => return Err("Böyle bir oyun yok"),
        })
    }
    pub fn ad(&self) -> &'static str {
        match self {
            Oda::Rulet(_) => "rulet",
            Oda::Okey(_) => "okey",
            Oda::Emlak(_) => "emlak",
        }
    }
    pub fn o(&self) -> &dyn Oyun {
        match self {
            Oda::Rulet(m) => m,
            Oda::Okey(m) => m,
            Oda::Emlak(m) => m,
        }
    }
    pub fn o_mut(&mut self) -> &mut dyn Oyun {
        match self {
            Oda::Rulet(m) => m,
            Oda::Okey(m) => m,
            Oda::Emlak(m) => m,
        }
    }
    fn insan_var(&self) -> bool {
        self.o()
            .koltuklar()
            .iter()
            .flatten()
            .any(|k| k.kullanici.is_some())
    }
}

// ---------------------------------------------------------------- Veritabanı

impl Db {
    fn oda(&self, id: i64) -> R<Option<Oda>> {
        let s: Option<String> = self
            .0
            .query_row("SELECT durum FROM salon_oda WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(s.and_then(|s| serde_json::from_str(&s).ok()))
    }

    /// Odayı yazar; içinde insan kalmadıysa siler.
    fn oda_yaz(&self, id: i64, o: &Oda) -> R<()> {
        if o.insan_var() {
            self.0.execute(
                "UPDATE salon_oda SET durum = ?2, guncelleme = ?3 WHERE id = ?1",
                params![id, serde_json::to_string(o).unwrap_or_default(), simdi()],
            )?;
        } else {
            self.0
                .execute("DELETE FROM salon_oda WHERE id = ?1", [id])?;
            self.0
                .execute("DELETE FROM salon_oda_oturan WHERE oda = ?1", [id])?;
        }
        Ok(())
    }

    pub fn odasi(&self, k: &str) -> R<Option<i64>> {
        Ok(self
            .0
            .query_row(
                "SELECT oda FROM salon_oda_oturan WHERE kullanici = ?1",
                [k],
                |r| r.get(0),
            )
            .optional()?)
    }

    fn odeme_isle(&self, o: Vec<Odeme>) -> R<()> {
        for x in o {
            if x.miktar < 0 {
                self.ekle(&x.kullanici, x.miktar, x.neden)?;
            } else if x.miktar > 0 {
                // Kazanç hiçbir koşulda kaybolmasın.
                let _ = self.ekle(&x.kullanici, x.miktar, x.neden);
            }
            if let Some((oyun, net, b)) = x.sonuc {
                self.oyun_sonucu(&x.kullanici, oyun, net, b);
            }
        }
        Ok(())
    }

    /// Oturanlar tablosunu odadaki insanlarla eşitler.
    fn oturanlari_esitle(&self, id: i64, o: &Oda) -> R<()> {
        self.0
            .execute("DELETE FROM salon_oda_oturan WHERE oda = ?1", [id])?;
        for k in o.o().koltuklar().iter().flatten() {
            if let Some(kim) = &k.kullanici {
                self.0.execute(
                    "INSERT OR REPLACE INTO salon_oda_oturan (kullanici, oda) VALUES (?1, ?2)",
                    params![kim, id],
                )?;
            }
        }
        Ok(())
    }

    /// Zamanı işler, uzaktakileri kaldırır, yazar.
    fn oda_isle(&self, id: i64, ben: Option<&str>) -> R<Option<Oda>> {
        let Some(mut o) = self.oda(id)? else {
            return Ok(None);
        };
        let t = simdi();
        let oyun = o.o_mut();
        if let Some(b) = ben {
            if let Some(i) = koltugu(oyun.koltuklar(), b) {
                if let Some(k) = oyun.koltuklar_mut()[i].as_mut() {
                    k.gorulme = t;
                }
            }
        }
        let uzak: Vec<String> = oyun
            .koltuklar()
            .iter()
            .flatten()
            .filter(|k| !k.bot && k.gorulme < t - UZAK_MS)
            .filter_map(|k| k.kullanici.clone())
            .collect();
        let mut odeme = Vec::new();
        for k in &uzak {
            odeme.extend(oyun.kalk(k, t));
        }
        odeme.extend(oyun.zaman(t, &|k| self.altin(k).unwrap_or(0)));
        self.odeme_isle(odeme)?;
        if !uzak.is_empty() {
            self.oturanlari_esitle(id, &o)?;
        }
        self.oda_yaz(id, &o)?;
        Ok(Some(o))
    }

    pub fn oda_ac(&self, ben: &Kullanici, oyun: &str, ayar: &Value) -> R<i64> {
        if self.odasi(&ben.id)?.is_some() {
            return Err(Hata::Gecersiz("Zaten bir odadasın; önce kalk"));
        }
        let t = simdi();
        let mut o = Oda::yeni(oyun, ben, ayar, t).map_err(Hata::Gecersiz)?;
        let bakiye = self.altin(&ben.id)?;
        let odeme = o
            .o_mut()
            .otur(ben, Some(0), bakiye, t)
            .map_err(Hata::Gecersiz)?;
        self.0.execute(
            "INSERT INTO salon_oda (oyun, durum, guncelleme) VALUES (?1, ?2, ?3)",
            params![o.ad(), serde_json::to_string(&o).unwrap_or_default(), t],
        )?;
        let id = self.0.last_insert_rowid();
        self.odeme_isle(odeme)?;
        self.oturanlari_esitle(id, &o)?;
        Ok(id)
    }

    pub fn oda_hamle(&self, id: i64, ben: &Kullanici, e: &Value) -> R<Option<Oda>> {
        let Some(mut o) = self.oda_isle(id, Some(&ben.id))? else {
            return Err(Hata::Gecersiz("Bu oda kapanmış"));
        };
        let t = simdi();
        let bakiye = self.altin(&ben.id)?;
        let eylem = e["eylem"].as_str().unwrap_or("");
        let odeme = match eylem {
            "otur" => {
                if let Some(baska) = self.odasi(&ben.id)? {
                    if baska != id {
                        return Err(Hata::Gecersiz("Zaten başka bir odadasın; önce kalk"));
                    }
                }
                let yer = e["yer"].as_u64().map(|y| y as usize);
                o.o_mut()
                    .otur(ben, yer, bakiye, t)
                    .map_err(Hata::Gecersiz)?
            }
            "kalk" => o.o_mut().kalk(&ben.id, t),
            _ => o
                .o_mut()
                .hamle(&ben.id, e, bakiye, t)
                .map_err(Hata::Gecersiz)?,
        };
        self.odeme_isle(odeme)?;
        let ek = o.o_mut().zaman(t, &|k| self.altin(k).unwrap_or(0));
        self.odeme_isle(ek)?;
        self.oturanlari_esitle(id, &o)?;
        self.oda_yaz(id, &o)?;
        if eylem == "kalk" {
            return Ok(None);
        }
        Ok(Some(o))
    }

    pub fn odalar(&self, oyun: &str) -> R<Vec<Value>> {
        let mut q = self
            .0
            .prepare("SELECT id FROM salon_oda WHERE oyun = ?1 ORDER BY id DESC LIMIT 60")?;
        let idler: Vec<i64> = q.query_map([oyun], |r| r.get(0))?.flatten().collect();
        let mut v = Vec::new();
        for id in idler {
            if let Some(o) = self.oda_isle(id, None)? {
                if !o.insan_var() {
                    continue;
                }
                let g = o.o();
                let sahip = g
                    .koltuklar()
                    .iter()
                    .flatten()
                    .find(|k| k.bu_mu(g.sahip()))
                    .or_else(|| g.koltuklar().iter().flatten().find(|k| !k.bot))
                    .map(|k| k.ad.clone())
                    .unwrap_or_default();
                let mut ozet = g.ozet();
                ozet["id"] = json!(id);
                ozet["sahip"] = json!(sahip);
                ozet["koltuklar"] = json!(koltuk_json(g.koltuklar(), None));
                v.push(ozet);
            }
        }
        Ok(v)
    }
}

fn oda_cevap(db: &Db, id: i64, o: &Oda, ben: &Kullanici) -> R<Value> {
    Ok(json!({
        "id": id,
        "oyun": o.ad(),
        "oda": o.o().gorunum(Some(&ben.id), simdi()),
        "sahip": o.o().sahip() == ben.id,
        "altin": db.altin(&ben.id)?,
    }))
}

// ---------------------------------------------------------------- HTTP

#[derive(Deserialize)]
pub struct ListeSorgu {
    oyun: String,
}

/// GET /api/salon/oda?oyun=rulet → açık odalar, oturduğum oda ve kimsenin oturmadığı boş masa (`bos`): açık oda
/// yokken uygulama lobi yerine doğrudan bu masayı gösterir, oturunca gerçek oda açılır.
pub async fn liste(
    State(s): State<Arc<Sunucu>>,
    h: HeaderMap,
    Query(q): Query<ListeSorgu>,
) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let db = s.db();
    let odalar = db.odalar(&q.oyun).map_err(hata_cevir)?;
    let benim = db.odasi(&ben.id).map_err(hata_cevir)?;
    let benim_oyun: Option<String> = match benim {
        Some(id) => {
            db.0.query_row("SELECT oyun FROM salon_oda WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()
            .map_err(|e| hata_cevir(e.into()))?
        }
        None => None,
    };
    let t = simdi();
    let bos = Oda::yeni(&q.oyun, &ben, &Value::Null, t)
        .ok()
        .map(|o| o.o().gorunum(Some(&ben.id), t));
    Ok(Json(json!({
        "odalar": odalar, "benim": benim, "benim_oyun": benim_oyun, "bos": bos,
        "altin": db.altin(&ben.id).map_err(hata_cevir)?,
    })))
}

/// POST /api/salon/oda {oyun, ...ayar} → oda aç ve otur.
pub async fn ac(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(ayar): Json<Value>) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let db = s.db();
    let oyun = ayar["oyun"].as_str().unwrap_or("").to_string();
    let id = db.oda_ac(&ben, &oyun, &ayar).map_err(hata_cevir)?;
    let o = db
        .oda(id)
        .map_err(hata_cevir)?
        .ok_or_else(|| hata(StatusCode::NOT_FOUND, "Oda yok"))?;
    oda_cevap(&db, id, &o, &ben).map(Json).map_err(hata_cevir)
}

/// GET /api/salon/oda/{id}
pub async fn oda(State(s): State<Arc<Sunucu>>, h: HeaderMap, Path(id): Path<i64>) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let db = s.db();
    match db.oda_isle(id, Some(&ben.id)).map_err(hata_cevir)? {
        Some(o) => oda_cevap(&db, id, &o, &ben).map(Json).map_err(hata_cevir),
        None => Err(hata(StatusCode::NOT_FOUND, "Bu oda kapanmış")),
    }
}

/// POST /api/salon/oda/{id} {eylem, ...}
pub async fn hamle(
    State(s): State<Arc<Sunucu>>,
    h: HeaderMap,
    Path(id): Path<i64>,
    Json(e): Json<Value>,
) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let db = s.db();
    match db.oda_hamle(id, &ben, &e).map_err(hata_cevir)? {
        Some(o) => oda_cevap(&db, id, &o, &ben).map(Json).map_err(hata_cevir),
        None => Ok(Json(
            json!({ "id": id, "oda": null, "altin": db.altin(&ben.id).map_err(hata_cevir)? }),
        )),
    }
}
