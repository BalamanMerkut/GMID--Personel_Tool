// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Eğlence Salonu (Faz 12): altın (gerçek para değil, satılmaz, alınmaz), saatlik / günlük / haftalık ödül,
//! yazı tura ve blackjack. Her şey sunucuda hesaplanır; uygulama yalnız gösterir (hile yapılamasın).
//!
//! - Başlangıç 1.000 altın. Saatlik 50, günlük 500 (+ her gün üst üste gelince +100, en çok +600),
//!   haftalık 2.500.
//! - Yazı tura: bahsi ikiye katlar ya da kaybettirir.
//! - Blackjack: tek deste, krupiye 17'de durur, blackjack 3:2 öder, ilk iki kartta "ikiye katla".

use crate::api::{hata, kim, Sonuc};
use crate::db::{simdi, Db, Kullanici};
use crate::Sunucu;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;

pub const BASLANGIC: i64 = 1_000;
pub const EN_AZ_BAHIS: i64 = 10;
pub const EN_COK_BAHIS: i64 = 100_000;
const SAAT: i64 = 3_600_000;
const GUN: i64 = 24 * SAAT;

/// (ad, bekleme, temel miktar)
pub const ODULLER: [(&str, i64, i64); 3] = [
    ("saatlik", SAAT, 50),
    ("gunluk", GUN, 500),
    ("haftalik", 7 * GUN, 2_500),
];

pub fn kur(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS salon_cuzdan (
           kullanici TEXT PRIMARY KEY REFERENCES kullanicilar(id) ON DELETE CASCADE,
           altin INTEGER NOT NULL, saatlik INTEGER NOT NULL DEFAULT 0, gunluk INTEGER NOT NULL DEFAULT 0,
           haftalik INTEGER NOT NULL DEFAULT 0, seri INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS salon_el (
           kullanici TEXT PRIMARY KEY REFERENCES kullanicilar(id) ON DELETE CASCADE, durum TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS salon_hareket (
           id INTEGER PRIMARY KEY AUTOINCREMENT,
           kullanici TEXT NOT NULL REFERENCES kullanicilar(id) ON DELETE CASCADE,
           zaman INTEGER NOT NULL, miktar INTEGER NOT NULL, neden TEXT NOT NULL);
         CREATE INDEX IF NOT EXISTS salon_hareket_kisi ON salon_hareket (kullanici, id);",
    )
}

/// 0..n arası eşit dağılımlı (kriptografik) sayı.
pub fn zar(n: u32) -> u32 {
    let sinir = u32::MAX - u32::MAX % n;
    loop {
        let mut b = [0u8; 4];
        if getrandom::fill(&mut b).is_err() {
            // Olmaz ama kilitlenmesin.
            return (simdi() as u32) % n;
        }
        let x = u32::from_le_bytes(b);
        if x < sinir {
            return x % n;
        }
    }
}

/// Günlük ödül: üst üste gün sayısına göre (1. gün 500, 7. gün ve sonrası 1.100).
pub fn gunluk_miktar(seri: i64) -> i64 {
    500 + 100 * (seri.clamp(1, 7) - 1)
}

// ---------------------------------------------------------------- Blackjack

/// Kart: 0..52; değer = kart % 13 (0 = As, 9 = 10, 10-12 = J Q K), takım = kart / 13 (♠ ♥ ♦ ♣).
pub fn el_degeri(el: &[u8]) -> u32 {
    let mut t = 0;
    let mut as_ = 0;
    for &k in el {
        let d = (k % 13) as u32;
        t += match d {
            0 => {
                as_ += 1;
                11
            }
            9..=12 => 10,
            _ => d + 1,
        };
    }
    while t > 21 && as_ > 0 {
        t -= 10;
        as_ -= 1;
    }
    t
}

pub fn blackjack_mi(el: &[u8]) -> bool {
    el.len() == 2 && el_degeri(el) == 21
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct El {
    pub deste: Vec<u8>,
    pub oyuncu: Vec<u8>,
    pub kurpiyer: Vec<u8>,
    pub bahis: i64,
    /// Bittiyse: "blackjack" | "kazandi" | "kaybetti" | "berabere" | "batti" | "krupiye_batti"
    pub sonuc: Option<String>,
    /// Bitince oyuncuya dönen (bahis dahil).
    pub odeme: i64,
}

pub fn karisik_deste() -> Vec<u8> {
    let mut d: Vec<u8> = (0..52).collect();
    for i in (1..d.len()).rev() {
        d.swap(i, zar(i as u32 + 1) as usize);
    }
    d
}

impl El {
    pub fn yeni(mut deste: Vec<u8>, bahis: i64) -> El {
        let mut cek = || deste.pop().unwrap_or(0);
        let (a, b, c, d) = (cek(), cek(), cek(), cek());
        let mut el = El {
            deste,
            oyuncu: vec![a, c],
            kurpiyer: vec![b, d],
            bahis,
            sonuc: None,
            odeme: 0,
        };
        if blackjack_mi(&el.oyuncu) || blackjack_mi(&el.kurpiyer) {
            el.bitir();
        }
        el
    }

    fn cek(&mut self) -> u8 {
        self.deste.pop().unwrap_or(0)
    }

    pub fn kart(&mut self) {
        if self.sonuc.is_some() {
            return;
        }
        let k = self.cek();
        self.oyuncu.push(k);
        if el_degeri(&self.oyuncu) > 21 {
            self.sonuc = Some("batti".into());
            self.odeme = 0;
        } else if el_degeri(&self.oyuncu) == 21 {
            self.dur();
        }
    }

    /// İkiye katla: bahis ikiye, tek kart, sonra dur. Ek bahsi çağıran düşer.
    pub fn ikiye(&mut self) {
        if self.sonuc.is_some() || self.oyuncu.len() != 2 {
            return;
        }
        self.bahis *= 2;
        let k = self.cek();
        self.oyuncu.push(k);
        if el_degeri(&self.oyuncu) > 21 {
            self.sonuc = Some("batti".into());
            self.odeme = 0;
        } else {
            self.dur();
        }
    }

    pub fn dur(&mut self) {
        if self.sonuc.is_some() {
            return;
        }
        while el_degeri(&self.kurpiyer) < 17 {
            let k = self.cek();
            self.kurpiyer.push(k);
        }
        self.bitir();
    }

    fn bitir(&mut self) {
        let (o, k) = (el_degeri(&self.oyuncu), el_degeri(&self.kurpiyer));
        let (obj, kbj) = (blackjack_mi(&self.oyuncu), blackjack_mi(&self.kurpiyer));
        let (sonuc, odeme) = if obj && kbj {
            ("berabere", self.bahis)
        } else if obj {
            ("blackjack", self.bahis + self.bahis * 3 / 2)
        } else if kbj {
            ("kaybetti", 0)
        } else if o > 21 {
            ("batti", 0)
        } else if k > 21 {
            ("krupiye_batti", self.bahis * 2)
        } else if o > k {
            ("kazandi", self.bahis * 2)
        } else if o == k {
            ("berabere", self.bahis)
        } else {
            ("kaybetti", 0)
        };
        self.sonuc = Some(sonuc.into());
        self.odeme = odeme;
    }

    /// Uygulamaya gösterilecek hâli: el sürerken krupiyenin ikinci kartı kapalı (`null`), deste gizli.
    pub fn gorunum(&self) -> Value {
        let acik = self.sonuc.is_some();
        let kurpiyer: Vec<Value> = self
            .kurpiyer
            .iter()
            .enumerate()
            .map(|(i, &k)| {
                if acik || i == 0 {
                    json!(k)
                } else {
                    Value::Null
                }
            })
            .collect();
        json!({
            "oyuncu": self.oyuncu,
            "kurpiyer": kurpiyer,
            "oyuncu_deger": el_degeri(&self.oyuncu),
            "kurpiyer_deger": if acik { el_degeri(&self.kurpiyer) } else { el_degeri(&self.kurpiyer[..1]) },
            "bahis": self.bahis,
            "sonuc": self.sonuc,
            "odeme": self.odeme,
            "ikiye": !acik && self.oyuncu.len() == 2,
        })
    }
}

// ---------------------------------------------------------------- Veritabanı

#[derive(Debug, PartialEq)]
pub enum Hata {
    Yetersiz,
    Bekle(i64),
    Gecersiz(&'static str),
    Db(String),
}

impl From<rusqlite::Error> for Hata {
    fn from(e: rusqlite::Error) -> Hata {
        Hata::Db(e.to_string())
    }
}

type R<T> = Result<T, Hata>;

impl Db {
    fn cuzdan_ac(&self, k: &str) -> R<()> {
        let yeni = self.0.execute(
            "INSERT OR IGNORE INTO salon_cuzdan (kullanici, altin) VALUES (?1, ?2)",
            params![k, BASLANGIC],
        )?;
        if yeni > 0 {
            self.hareket(k, BASLANGIC, "Hoş geldin hediyesi")?;
        }
        Ok(())
    }

    fn hareket(&self, k: &str, miktar: i64, neden: &str) -> R<()> {
        self.0.execute(
            "INSERT INTO salon_hareket (kullanici, zaman, miktar, neden) VALUES (?1, ?2, ?3, ?4)",
            params![k, simdi(), miktar, neden],
        )?;
        // Kişi başı son 50 hareket kalır.
        self.0.execute(
            "DELETE FROM salon_hareket WHERE kullanici = ?1 AND id NOT IN
               (SELECT id FROM salon_hareket WHERE kullanici = ?1 ORDER BY id DESC LIMIT 50)",
            [k],
        )?;
        Ok(())
    }

    pub fn altin(&self, k: &str) -> R<i64> {
        self.cuzdan_ac(k)?;
        Ok(self.0.query_row(
            "SELECT altin FROM salon_cuzdan WHERE kullanici = ?1",
            [k],
            |r| r.get(0),
        )?)
    }

    /// Bakiyeyi değiştirir (eksiye düşürmez); yeni bakiye.
    fn ekle(&self, k: &str, miktar: i64, neden: &str) -> R<i64> {
        self.cuzdan_ac(k)?;
        let n = self.0.execute(
            "UPDATE salon_cuzdan SET altin = altin + ?2 WHERE kullanici = ?1 AND altin + ?2 >= 0",
            params![k, miktar],
        )?;
        if n == 0 {
            return Err(Hata::Yetersiz);
        }
        if miktar != 0 {
            self.hareket(k, miktar, neden)?;
        }
        self.altin(k)
    }

    /// Ödül durumu: [(ad, kalan ms (0 = hazır), miktar)].
    pub fn oduller(&self, k: &str, t: i64) -> R<Vec<(&'static str, i64, i64)>> {
        self.cuzdan_ac(k)?;
        let (s, g, h, seri): (i64, i64, i64, i64) = self.0.query_row(
            "SELECT saatlik, gunluk, haftalik, seri FROM salon_cuzdan WHERE kullanici = ?1",
            [k],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        // Seri: son günlük 48 saatten eskiyse sıfırlanır.
        let sonraki_seri = if g > 0 && t - g < 2 * GUN {
            seri + 1
        } else {
            1
        };
        Ok(ODULLER
            .iter()
            .zip([s, g, h])
            .map(|(&(ad, bekle, miktar), son)| {
                let miktar = if ad == "gunluk" {
                    gunluk_miktar(sonraki_seri)
                } else {
                    miktar
                };
                (ad, (son + bekle - t).max(0), miktar)
            })
            .collect())
    }

    pub fn odul_al(&self, k: &str, tur: &str, t: i64) -> R<(i64, i64)> {
        let (_, kalan, miktar) = self
            .oduller(k, t)?
            .into_iter()
            .find(|(ad, _, _)| *ad == tur)
            .ok_or(Hata::Gecersiz("Böyle bir ödül yok"))?;
        if kalan > 0 {
            return Err(Hata::Bekle(kalan));
        }
        let sutun = match tur {
            "saatlik" => "saatlik = ?2",
            "gunluk" => "gunluk = ?2, seri = CASE WHEN gunluk > 0 AND ?2 - gunluk < ?3 THEN seri + 1 ELSE 1 END",
            _ => "haftalik = ?2",
        };
        self.0.execute(
            &format!("UPDATE salon_cuzdan SET {sutun} WHERE kullanici = ?1 AND ?3 > 0"),
            params![k, t, 2 * GUN],
        )?;
        let neden = match tur {
            "saatlik" => "Saatlik ödül",
            "gunluk" => "Günlük ödül",
            _ => "Haftalık ödül",
        };
        Ok((miktar, self.ekle(k, miktar, neden)?))
    }

    pub fn yazitura(&self, k: &str, bahis: i64, secim: &str, atis: u32) -> R<(String, bool, i64)> {
        if !(EN_AZ_BAHIS..=EN_COK_BAHIS).contains(&bahis) {
            return Err(Hata::Gecersiz("Bahis 10 ile 100.000 altın arasında olmalı"));
        }
        if secim != "yazi" && secim != "tura" {
            return Err(Hata::Gecersiz("Yazı mı tura mı?"));
        }
        if self.altin(k)? < bahis {
            return Err(Hata::Yetersiz);
        }
        let sonuc = if atis == 0 { "yazi" } else { "tura" };
        let kazandi = sonuc == secim;
        let altin = if kazandi {
            self.ekle(k, bahis, "Yazı tura kazandın")?
        } else {
            self.ekle(k, -bahis, "Yazı tura kaybettin")?
        };
        Ok((sonuc.into(), kazandi, altin))
    }

    pub fn el(&self, k: &str) -> R<Option<El>> {
        let s: Option<String> = self
            .0
            .query_row(
                "SELECT durum FROM salon_el WHERE kullanici = ?1",
                [k],
                |r| r.get(0),
            )
            .optional()?;
        Ok(s.and_then(|s| serde_json::from_str(&s).ok()))
    }

    fn el_yaz(&self, k: &str, el: &El) -> R<()> {
        if el.sonuc.is_some() {
            self.0
                .execute("DELETE FROM salon_el WHERE kullanici = ?1", [k])?;
            let neden = match el.sonuc.as_deref() {
                Some("blackjack") => "Blackjack!",
                Some("kazandi" | "krupiye_batti") => "Blackjack kazandın",
                Some("berabere") => "Blackjack berabere",
                _ => "",
            };
            if el.odeme > 0 {
                self.ekle(k, el.odeme, neden)?;
            }
        } else {
            self.0.execute(
                "INSERT OR REPLACE INTO salon_el (kullanici, durum) VALUES (?1, ?2)",
                params![k, serde_json::to_string(el).unwrap_or_default()],
            )?;
        }
        Ok(())
    }

    /// Blackjack hamlesi; `deste` yalnız "basla"da kullanılır.
    pub fn blackjack(&self, k: &str, eylem: &str, bahis: i64, deste: Vec<u8>) -> R<El> {
        let mevcut = self.el(k)?;
        let mut el = match (eylem, mevcut) {
            ("basla", Some(_)) => return Err(Hata::Gecersiz("Önce süren eli bitir")),
            ("basla", None) => {
                if !(EN_AZ_BAHIS..=EN_COK_BAHIS).contains(&bahis) {
                    return Err(Hata::Gecersiz("Bahis 10 ile 100.000 altın arasında olmalı"));
                }
                self.ekle(k, -bahis, "Blackjack bahsi")?;
                El::yeni(deste, bahis)
            }
            (_, None) => return Err(Hata::Gecersiz("Süren el yok")),
            ("kart", Some(mut e)) => {
                e.kart();
                e
            }
            ("dur", Some(mut e)) => {
                e.dur();
                e
            }
            ("ikiye", Some(mut e)) => {
                if e.oyuncu.len() != 2 {
                    return Err(Hata::Gecersiz("Yalnız ilk iki kartta ikiye katlanır"));
                }
                self.ekle(k, -e.bahis, "Blackjack ikiye katla")?;
                e.ikiye();
                e
            }
            _ => return Err(Hata::Gecersiz("Geçersiz hamle")),
        };
        self.el_yaz(k, &el)?;
        if el.sonuc.is_some() {
            el.deste.clear();
        }
        Ok(el)
    }

    pub fn son_hareketler(&self, k: &str) -> R<Vec<Value>> {
        let mut q = self.0.prepare(
            "SELECT zaman, miktar, neden FROM salon_hareket WHERE kullanici = ?1 ORDER BY id DESC LIMIT 15",
        )?;
        let v = q
            .query_map([k], |r| {
                Ok(json!({ "zaman": r.get::<_, i64>(0)?, "miktar": r.get::<_, i64>(1)?, "neden": r.get::<_, String>(2)? }))
            })?
            .flatten()
            .collect();
        Ok(v)
    }

    pub fn liderler(&self) -> R<Vec<(Kullanici, i64)>> {
        let mut q = self.0.prepare(
            "SELECT k.id, k.ad, k.avatar, c.altin FROM salon_cuzdan c JOIN kullanicilar k ON k.id = c.kullanici
             ORDER BY c.altin DESC LIMIT 10",
        )?;
        let v = q
            .query_map([], |r| {
                Ok((
                    Kullanici {
                        id: r.get(0)?,
                        ad: r.get(1)?,
                        avatar: r.get(2)?,
                    },
                    r.get(3)?,
                ))
            })?
            .flatten()
            .collect();
        Ok(v)
    }
}

// ---------------------------------------------------------------- HTTP

fn hata_cevir(e: Hata) -> (StatusCode, Json<Value>) {
    match e {
        Hata::Yetersiz => hata(StatusCode::BAD_REQUEST, "Yeterli altının yok"),
        Hata::Bekle(ms) => {
            let dk = (ms + 59_999) / 60_000;
            let metin = if dk >= 60 {
                format!("Bu ödül {} sa {} dk sonra hazır", dk / 60, dk % 60)
            } else {
                format!("Bu ödül {dk} dk sonra hazır")
            };
            hata(StatusCode::BAD_REQUEST, metin)
        }
        Hata::Gecersiz(m) => hata(StatusCode::BAD_REQUEST, m),
        Hata::Db(m) => hata(StatusCode::INTERNAL_SERVER_ERROR, m),
    }
}

fn durum(db: &Db, k: &str) -> R<Value> {
    let t = simdi();
    let oduller: Vec<Value> = db
        .oduller(k, t)?
        .into_iter()
        .map(|(ad, kalan, miktar)| json!({ "ad": ad, "kalan": kalan, "miktar": miktar }))
        .collect();
    let liderler: Vec<Value> = db
        .liderler()?
        .into_iter()
        .map(|(kisi, altin)| json!({ "kisi": kisi, "altin": altin }))
        .collect();
    Ok(json!({
        "altin": db.altin(k)?,
        "oduller": oduller,
        "el": db.el(k)?.map(|e| e.gorunum()),
        "hareketler": db.son_hareketler(k)?,
        "liderler": liderler,
    }))
}

/// GET /api/salon
pub async fn ozet(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let ben = kim(&s, &h)?;
    durum(&s.db(), &ben.id).map(Json).map_err(hata_cevir)
}

#[derive(Deserialize)]
pub struct OdulIstek {
    tur: String,
}

/// POST /api/salon/odul {tur: saatlik|gunluk|haftalik}
pub async fn odul(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(i): Json<OdulIstek>) -> Sonuc {
    let ben = kim(&s, &h)?;
    let db = s.db();
    let (miktar, _) = db.odul_al(&ben.id, &i.tur, simdi()).map_err(hata_cevir)?;
    let mut v = durum(&db, &ben.id).map_err(hata_cevir)?;
    v["kazanilan"] = json!(miktar);
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct YaziTuraIstek {
    bahis: i64,
    secim: String,
}

/// POST /api/salon/yazitura {bahis, secim: yazi|tura}
pub async fn yazitura(
    State(s): State<Arc<Sunucu>>,
    h: HeaderMap,
    Json(i): Json<YaziTuraIstek>,
) -> Sonuc {
    let ben = kim(&s, &h)?;
    let db = s.db();
    let (sonuc, kazandi, altin) = db
        .yazitura(&ben.id, i.bahis, &i.secim, zar(2))
        .map_err(hata_cevir)?;
    Ok(Json(
        json!({ "sonuc": sonuc, "kazandi": kazandi, "altin": altin }),
    ))
}

#[derive(Deserialize)]
pub struct BlackjackIstek {
    eylem: String,
    #[serde(default)]
    bahis: i64,
}

/// POST /api/salon/blackjack {eylem: basla|kart|dur|ikiye, bahis}
pub async fn blackjack(
    State(s): State<Arc<Sunucu>>,
    h: HeaderMap,
    Json(i): Json<BlackjackIstek>,
) -> Sonuc {
    let ben = kim(&s, &h)?;
    let db = s.db();
    let el = db
        .blackjack(&ben.id, &i.eylem, i.bahis, karisik_deste())
        .map_err(hata_cevir)?;
    let altin = db.altin(&ben.id).map_err(hata_cevir)?;
    Ok(Json(json!({ "el": el.gorunum(), "altin": altin })))
}

#[cfg(test)]
mod tests {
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
    fn el_degerleri() {
        // As + Papaz = 21 (blackjack), As + As + 9 = 21, 10 + 9 + 5 = 24.
        assert_eq!(el_degeri(&[0, 12]), 21);
        assert!(blackjack_mi(&[13, 25]));
        assert_eq!(el_degeri(&[0, 13, 8]), 21);
        assert_eq!(el_degeri(&[9, 8, 4]), 24);
        assert_eq!(gunluk_miktar(1), 500);
        assert_eq!(gunluk_miktar(9), 1_100);
    }

    #[test]
    fn oduller_ve_yazitura() {
        let d = db();
        assert_eq!(d.altin("u").unwrap(), 1_000);
        assert_eq!(d.odul_al("u", "saatlik", 10 * GUN).unwrap(), (50, 1_050));
        assert!(matches!(
            d.odul_al("u", "saatlik", 10 * GUN + 1000),
            Err(Hata::Bekle(_))
        ));
        assert_eq!(d.odul_al("u", "gunluk", 10 * GUN).unwrap().0, 500);
        // Ertesi gün seri sürer: 600.
        assert_eq!(d.odul_al("u", "gunluk", 11 * GUN).unwrap().0, 600);
        // İki gün atlarsa seri sıfırlanır.
        assert_eq!(d.odul_al("u", "gunluk", 14 * GUN).unwrap().0, 500);
        let a = d.altin("u").unwrap();
        assert_eq!(
            d.yazitura("u", 100, "yazi", 0).unwrap(),
            ("yazi".into(), true, a + 100)
        );
        assert_eq!(
            d.yazitura("u", 100, "yazi", 1).unwrap(),
            ("tura".into(), false, a)
        );
        assert_eq!(d.yazitura("u", a + 1, "yazi", 0), Err(Hata::Yetersiz));
        assert!(matches!(
            d.yazitura("u", 5, "yazi", 0),
            Err(Hata::Gecersiz(_))
        ));
    }

    #[test]
    fn blackjack_eli() {
        let d = db();
        // Deste sondan çekilir: oyuncu 10, krupiye 8, oyuncu 9, krupiye 7 → oyuncu 19, krupiye 15.
        // Sonra oyuncu durur; krupiye 5 çeker → 20, kazanır.
        let deste = vec![4, 6, 8, 7, 9];
        let el = d.blackjack("u", "basla", 100, deste).unwrap();
        assert_eq!(
            (el.oyuncu.clone(), el.kurpiyer.clone()),
            (vec![9, 8], vec![7, 6])
        );
        assert_eq!(el.gorunum()["kurpiyer"], json!([7, null]));
        assert_eq!(d.altin("u").unwrap(), 900);
        assert!(matches!(
            d.blackjack("u", "basla", 100, vec![]),
            Err(Hata::Gecersiz(_))
        ));
        let el = d.blackjack("u", "dur", 0, vec![]).unwrap();
        assert_eq!(el.sonuc.as_deref(), Some("kaybetti"));
        assert_eq!(el_degeri(&el.kurpiyer), 20);
        assert_eq!(d.altin("u").unwrap(), 900);
        assert!(d.el("u").unwrap().is_none());

        // İkiye katla: oyuncu 5+6=11, 10 gelir → 21; krupiye 10+7=17 durur → kazanır, 400 döner.
        let el = d.blackjack("u", "basla", 100, vec![9, 6, 5, 9, 4]).unwrap();
        assert_eq!(el_degeri(&el.oyuncu), 11);
        let el = d.blackjack("u", "ikiye", 0, vec![]).unwrap();
        assert_eq!((el.sonuc.as_deref(), el.odeme), (Some("kazandi"), 400));
        assert_eq!(d.altin("u").unwrap(), 1_100);

        // Blackjack 3:2: As + Papaz → 100 bahis, 250 döner.
        let el = d.blackjack("u", "basla", 100, vec![1, 12, 5, 0]).unwrap();
        assert_eq!((el.sonuc.as_deref(), el.odeme), (Some("blackjack"), 250));
        assert_eq!(d.altin("u").unwrap(), 1_250);
    }

    #[test]
    fn deste_karisik_ve_tam() {
        let mut d = karisik_deste();
        assert_eq!(d.len(), 52);
        d.sort();
        assert_eq!(d, (0..52).collect::<Vec<u8>>());
        assert!((0..1000).all(|_| zar(2) < 2));
    }
}
