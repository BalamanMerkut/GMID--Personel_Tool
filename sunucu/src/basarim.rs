// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Altın Salonu başarımları (Kupa Dolabı): oyunlardaki olaylar sayılır (`salon_sayac`), hedefe ulaşınca kişi
//! altın ödülünü bir kez alır; büyük olanlar profilde rozet olur. Sayım altın hareketlerinin nedeninden yapılır,
//! yani oyunların ayrıca bir şey bildirmesi gerekmez. Kasa ve görkem geçmişi de sayar; diğerleri sıfırdan başlar.

use crate::api::Sonuc;
use crate::db::{simdi, Db};
use crate::salon::{hata_cevir, oyuncu, Hata, R};
use crate::Sunucu;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub struct Basarim {
    pub id: &'static str,
    pub ad: &'static str,
    pub aciklama: &'static str,
    sayac: &'static str,
    hedef: i64,
    odul: i64,
    /// Profilde rozet olarak da görünür.
    rozet: bool,
}

const fn b(
    id: &'static str,
    ad: &'static str,
    aciklama: &'static str,
    sayac: &'static str,
    hedef: i64,
    odul: i64,
    rozet: bool,
) -> Basarim {
    Basarim {
        id,
        ad,
        aciklama,
        sayac,
        hedef,
        odul,
        rozet,
    }
}

pub const LISTE: [Basarim; 21] = [
    b(
        "masa",
        "Masaya Buyur",
        "Bir poker masasına otur",
        "poker",
        1,
        250,
        false,
    ),
    b(
        "ilk-duello",
        "Eldiveni Attın",
        "Discord'da bir düello kazan",
        "duello",
        1,
        250,
        false,
    ),
    b(
        "yazi-tura",
        "Parayı Gözünden Tanı",
        "Yazı turada 10 kez bil",
        "yazitura",
        10,
        300,
        false,
    ),
    b(
        "slot",
        "Kolun Ustası",
        "Slotu 100 kez çevir",
        "slot",
        100,
        500,
        false,
    ),
    b(
        "rulet",
        "Topun Peşinde",
        "Rulette 20 tur kazan",
        "rulet",
        20,
        750,
        false,
    ),
    b(
        "ikramiye",
        "Büyük İkramiye",
        "Slotta bahsinin en az 10 katını kazan",
        "ikramiye",
        1,
        1_000,
        true,
    ),
    b(
        "blackjack",
        "Krupiyenin Kâbusu",
        "Blackjack'te 25 el kazan",
        "blackjack",
        25,
        1_000,
        true,
    ),
    b(
        "yirmi-bir",
        "Yirmi Bir",
        "5 kez ilk iki kartla blackjack yap",
        "yirmibir",
        5,
        1_000,
        false,
    ),
    b(
        "depo",
        "Dolu Depo",
        "Malikânenden toplam 10.000 altın topla",
        "gelir",
        10_000,
        1_000,
        false,
    ),
    b(
        "hafta",
        "Sadık Misafir",
        "7 kez günlük ödül al",
        "gunluk",
        7,
        1_000,
        false,
    ),
    b(
        "kasa",
        "On Binlik Kasa",
        "Kasanda 10.000 altın biriksin",
        "en_cok",
        10_000,
        1_000,
        false,
    ),
    b(
        "okey",
        "Taş Ustası",
        "Okeyde 5 el kazan",
        "okey",
        5,
        1_500,
        true,
    ),
    b(
        "tavla",
        "Tavla Üstadı",
        "Altınlı tavlada 5 oyun kazan",
        "tavla",
        5,
        1_500,
        true,
    ),
    b(
        "kazik",
        "Dost Acı Söyler",
        "Altınlı Dost Kazığı'nda 3 oyun kazan",
        "kazik",
        3,
        1_500,
        false,
    ),
    b(
        "zeka",
        "Kütüphanenin Sessizi",
        "Altınlı satranç ya da damada 5 oyun kazan",
        "zeka",
        5,
        1_500,
        true,
    ),
    b(
        "duello",
        "Malikâne Silahşoru",
        "Discord'da 10 düello kazan",
        "duello",
        10,
        1_500,
        true,
    ),
    b(
        "emlak",
        "Emlak Kralı",
        "Emlak oyununu 3 kez kazan",
        "emlak",
        3,
        2_000,
        true,
    ),
    b(
        "ay",
        "Malikânenin Müdavimi",
        "30 kez günlük ödül al",
        "gunluk",
        30,
        5_000,
        true,
    ),
    b(
        "gorkem",
        "Muhteşem Malikâne",
        "Malikânenin görkemi 50.000 olsun",
        "gorkem",
        50_000,
        5_000,
        true,
    ),
    b(
        "slot-usta",
        "Makine Dairesi",
        "Slotu 1.000 kez çevir",
        "slot",
        1_000,
        5_000,
        false,
    ),
    b(
        "zengin",
        "Malikâne Zengini",
        "Kasanda 100.000 altın biriksin",
        "en_cok",
        100_000,
        10_000,
        true,
    ),
];

/// Profil rozetinin (`salon-<id>`) adı ve açıklaması.
pub fn rozet_adi(rozet: &str) -> Option<(&'static str, &'static str)> {
    let id = rozet.strip_prefix("salon-")?;
    LISTE
        .iter()
        .find(|b| b.id == id)
        .map(|b| (b.ad, b.aciklama))
}

pub fn kur(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS salon_sayac (
           kullanici TEXT NOT NULL REFERENCES kullanicilar(id) ON DELETE CASCADE,
           ad TEXT NOT NULL, deger INTEGER NOT NULL, PRIMARY KEY (kullanici, ad));
         CREATE TABLE IF NOT EXISTS salon_basarim (
           kullanici TEXT NOT NULL REFERENCES kullanicilar(id) ON DELETE CASCADE,
           id TEXT NOT NULL, zaman INTEGER NOT NULL, PRIMARY KEY (kullanici, id));",
    )
}

impl Db {
    pub(crate) fn say_arti(&self, k: &str, ad: &str, n: i64) -> R<()> {
        self.0.execute(
            "INSERT INTO salon_sayac (kullanici, ad, deger) VALUES (?1, ?2, ?3)
             ON CONFLICT (kullanici, ad) DO UPDATE SET deger = deger + ?3",
            params![k, ad, n],
        )?;
        Ok(())
    }

    /// Altın hareketinden sayaçları işler (`salon::hareket` çağırır).
    pub(crate) fn basarim_isle(&self, k: &str, miktar: i64, neden: &str) -> R<()> {
        let (ad, n) = match neden {
            "Yazı tura kazandın" => ("yazitura", 1),
            "Slot" | "Slot kazancı" => ("slot", 1),
            "Blackjack kazandın" => ("blackjack", 1),
            "Blackjack!" => {
                self.say_arti(k, "yirmibir", 1)?;
                ("blackjack", 1)
            }
            "Düello kazancı" => ("duello", 1),
            "Rulet kazancı" => ("rulet", 1),
            "Okey eli kazancı" | "101 Okey kazancı" => ("okey", 1),
            "Tavla kazancı" => ("tavla", 1),
            "Dost Kazığı kazancı" => ("kazik", 1),
            "Satranç kazancı" | "Dama kazancı" => ("zeka", 1),
            "Emlak oyunu kazancı" => ("emlak", 1),
            "Poker masasına oturdun" => ("poker", 1),
            "Günlük ödül" => ("gunluk", 1),
            "Malikâne geliri" => ("gelir", miktar),
            _ => return Ok(()),
        };
        self.say_arti(k, ad, n)
    }

    /// Kasanın gördüğü en yüksek altın.
    pub(crate) fn kasa_rekoru(&self, k: &str, altin: i64) -> R<()> {
        self.0.execute(
            "INSERT INTO salon_sayac (kullanici, ad, deger) VALUES (?1, 'en_cok', ?2)
             ON CONFLICT (kullanici, ad) DO UPDATE SET deger = MAX(deger, ?2)",
            params![k, altin],
        )?;
        Ok(())
    }

    fn sayac(&self, k: &str, ad: &str) -> R<i64> {
        let sql = match ad {
            "gorkem" => "SELECT gorkem FROM salon_malikane WHERE kullanici = ?1 AND ?2 = ?2",
            _ => "SELECT deger FROM salon_sayac WHERE kullanici = ?1 AND ad = ?2",
        };
        let n: Option<i64> = self
            .0
            .query_row(sql, params![k, ad], |r| r.get(0))
            .optional()?;
        // Sayaç eklenmeden önce biriken altın da geçerli.
        Ok(match ad {
            "en_cok" => n.unwrap_or(0).max(self.altin(k)?),
            _ => n.unwrap_or(0),
        })
    }

    fn basarim_alindi(&self, k: &str, id: &str) -> R<Option<i64>> {
        Ok(self
            .0
            .query_row(
                "SELECT zaman FROM salon_basarim WHERE kullanici = ?1 AND id = ?2",
                params![k, id],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn basarimlar(&self, k: &str) -> R<Vec<Value>> {
        LISTE
            .iter()
            .map(|b| {
                Ok(json!({
                    "id": b.id, "ad": b.ad, "aciklama": b.aciklama, "hedef": b.hedef, "odul": b.odul,
                    "rozet": b.rozet, "ilerleme": self.sayac(k, b.sayac)?.min(b.hedef),
                    "alindi": self.basarim_alindi(k, b.id)?,
                }))
            })
            .collect()
    }

    /// Kişinin aldığı kupa sayısı (Discord profil kartı).
    pub fn basarim_sayisi(&self, k: &str) -> R<usize> {
        let mut n = 0;
        for b in &LISTE {
            n += usize::from(self.basarim_alindi(k, b.id)?.is_some());
        }
        Ok(n)
    }

    /// Ödülü bekleyen başarım sayısı (sekmedeki rozet).
    pub fn basarim_hazir(&self, k: &str) -> R<usize> {
        let mut n = 0;
        for b in &LISTE {
            n += usize::from(
                self.sayac(k, b.sayac)? >= b.hedef && self.basarim_alindi(k, b.id)?.is_none(),
            );
        }
        Ok(n)
    }

    /// Ödülü verir (bir kez); yeni bakiye.
    pub fn basarim_al(&self, k: &str, id: &str) -> R<i64> {
        let b = LISTE
            .iter()
            .find(|b| b.id == id)
            .ok_or(Hata::Gecersiz("Böyle bir başarım yok"))?;
        if self.sayac(k, b.sayac)? < b.hedef {
            return Err(Hata::Gecersiz("Bu başarım henüz tamamlanmadı"));
        }
        let tx = self.0.unchecked_transaction()?;
        let n = self.0.execute(
            "INSERT OR IGNORE INTO salon_basarim (kullanici, id, zaman) VALUES (?1, ?2, ?3)",
            params![k, id, simdi()],
        )?;
        if n == 0 {
            return Err(Hata::Gecersiz("Bu ödülü zaten aldın"));
        }
        let altin = self.ekle(k, b.odul, "Başarım ödülü")?;
        if b.rozet {
            self.rozet_ver(k, &format!("salon-{id}"), None)
                .map_err(Hata::Db)?;
        }
        tx.commit()?;
        Ok(altin)
    }
}

/// GET /api/salon/basarimlar
pub async fn liste(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let db = s.db();
    let l = db.basarimlar(&ben.id).map_err(hata_cevir)?;
    Ok(Json(json!({ "basarimlar": l })))
}

#[derive(Deserialize)]
pub struct AlIstek {
    id: String,
}

/// POST /api/salon/basarimlar {id}: ödülü al.
pub async fn al(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(i): Json<AlIstek>) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let db = s.db();
    let altin = db.basarim_al(&ben.id, &i.id).map_err(hata_cevir)?;
    let l = db.basarimlar(&ben.id).map_err(hata_cevir)?;
    Ok(Json(json!({ "basarimlar": l, "altin": altin })))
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

    fn ilerleme(d: &Db, id: &str) -> i64 {
        let l = d.basarimlar("u").unwrap();
        l.iter().find(|b| b["id"] == id).unwrap()["ilerleme"]
            .as_i64()
            .unwrap()
    }

    #[test]
    fn sayilir_ve_bir_kez_odenir() {
        let d = db();
        for _ in 0..9 {
            d.yazitura("u", 10, "yazi", 0).unwrap();
        }
        d.yazitura("u", 10, "yazi", 1).unwrap();
        assert_eq!(ilerleme(&d, "yazi-tura"), 9);
        assert!(d.basarim_al("u", "yazi-tura").is_err());
        assert_eq!(d.basarim_hazir("u").unwrap(), 0);
        d.yazitura("u", 10, "yazi", 0).unwrap();
        assert_eq!(d.basarim_hazir("u").unwrap(), 1);
        let once = d.altin("u").unwrap();
        assert_eq!(d.basarim_al("u", "yazi-tura").unwrap(), once + 300);
        assert!(d.basarim_al("u", "yazi-tura").is_err());
        assert_eq!(d.altin("u").unwrap(), once + 300);
        assert_eq!(d.basarim_hazir("u").unwrap(), 0);
    }

    #[test]
    fn ikramiye_ve_kasa_rekoru_rozet_verir() {
        let d = db();
        d.slot("u", 100, [2, 2, 2]).unwrap();
        assert_eq!(ilerleme(&d, "ikramiye"), 1);
        assert_eq!(ilerleme(&d, "slot"), 1);
        d.basarim_al("u", "ikramiye").unwrap();
        let r = d.rozetler("u");
        let r = r.iter().find(|r| r.id == "salon-ikramiye").unwrap();
        assert_eq!(r.ad, "Büyük İkramiye");
        // Kasa bir kez 10.000'i görünce sonradan azalsa da sayılır.
        d.ekle("u", 9_000, "Slot kazancı").unwrap();
        d.ekle("u", -9_500, "Slot").unwrap();
        assert_eq!(ilerleme(&d, "kasa"), 10_000);
        assert!(d.basarim_al("u", "kasa").is_ok());
    }

    #[test]
    fn kimlikler_tekil() {
        let mut v: Vec<_> = LISTE.iter().map(|b| b.id).collect();
        v.sort_unstable();
        v.dedup();
        assert_eq!(v.len(), LISTE.len());
    }
}
