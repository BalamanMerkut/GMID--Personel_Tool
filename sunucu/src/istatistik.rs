// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Altın Salonu istatistikleri: her oyunun bitişi `oyun_sonucu` ile deftere yazılır (oynanan, kazanan, altın, en
//! büyük kazanç, seri). Düellolar ayrıca tek tek saklanır (`salon_duello`): kim kiminle, bahis, zarlar, kazanan;
//! iki kişilik masa oyunları (tavla, satranç, dama) `salon_mac`ta durur. İki kişinin birbirine karşı skoru ikisinden çıkar. İstatistik yazılamazsa oyun etkilenmez, yalnız günlüğe düşer.

use crate::api::{hata, Sonuc};
use crate::db::{simdi, Db};
use crate::salon::{hata_cevir, oyuncu, R};
use crate::Sunucu;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::Arc;

/// (kimlik, görünen ad), ekranda bu sırayla.
pub const OYUNLAR: [(&str, &str); 13] = [
    ("duello", "Düello"),
    ("blackjack", "Blackjack"),
    ("slot", "Slot"),
    ("yazitura", "Yazı tura"),
    ("rulet", "Rulet"),
    ("poker", "Poker"),
    ("okey", "Okey"),
    ("okey101", "101 Okey"),
    ("kazik", "Dost Kazığı"),
    ("tavla", "Tavla"),
    ("satranc", "Satranç"),
    ("dama", "Dama"),
    ("emlak", "Emlak"),
];

pub fn kur(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS salon_istatistik (
           kullanici TEXT NOT NULL REFERENCES kullanicilar(id) ON DELETE CASCADE,
           oyun TEXT NOT NULL,
           oynanan INTEGER NOT NULL DEFAULT 0, kazanan INTEGER NOT NULL DEFAULT 0,
           kaybeden INTEGER NOT NULL DEFAULT 0,
           kazanc INTEGER NOT NULL DEFAULT 0, kayip INTEGER NOT NULL DEFAULT 0,
           en_buyuk INTEGER NOT NULL DEFAULT 0,
           seri INTEGER NOT NULL DEFAULT 0, en_seri INTEGER NOT NULL DEFAULT 0,
           acik INTEGER NOT NULL DEFAULT 0,
           PRIMARY KEY (kullanici, oyun));
         CREATE TABLE IF NOT EXISTS salon_duello (
           id INTEGER PRIMARY KEY AUTOINCREMENT, zaman INTEGER NOT NULL,
           kazanan TEXT NOT NULL REFERENCES kullanicilar(id) ON DELETE CASCADE,
           kaybeden TEXT NOT NULL REFERENCES kullanicilar(id) ON DELETE CASCADE,
           bahis INTEGER NOT NULL, zar_kazanan TEXT NOT NULL, zar_kaybeden TEXT NOT NULL);
         CREATE INDEX IF NOT EXISTS salon_duello_kazanan ON salon_duello (kazanan, id);
         CREATE INDEX IF NOT EXISTS salon_duello_kaybeden ON salon_duello (kaybeden, id);
         CREATE TABLE IF NOT EXISTS salon_mac (
           id INTEGER PRIMARY KEY AUTOINCREMENT, zaman INTEGER NOT NULL, oyun TEXT NOT NULL,
           kazanan TEXT NOT NULL REFERENCES kullanicilar(id) ON DELETE CASCADE,
           kaybeden TEXT NOT NULL REFERENCES kullanicilar(id) ON DELETE CASCADE,
           altin INTEGER NOT NULL);
         CREATE INDEX IF NOT EXISTS salon_mac_kazanan ON salon_mac (kazanan, kaybeden);
         CREATE INDEX IF NOT EXISTS salon_mac_kaybeden ON salon_mac (kaybeden, kazanan);
         CREATE VIEW IF NOT EXISTS salon_karsilasma AS
           SELECT 'duello' AS oyun, kazanan, kaybeden, bahis AS altin FROM salon_duello
           UNION ALL SELECT oyun, kazanan, kaybeden, altin FROM salon_mac;",
    )
}

/// Bir oyunun kişiye göre bitişi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bitis {
    Kazandi,
    Kaybetti,
    Berabere,
}

impl Bitis {
    /// Altın farkından: artı kazanç, eksi kayıp.
    pub fn netten(net: i64) -> Bitis {
        match net {
            1.. => Bitis::Kazandi,
            0 => Bitis::Berabere,
            _ => Bitis::Kaybetti,
        }
    }
}

/// Bir oyunun satırı. `seri` artıysa üst üste galibiyet, eksiyse mağlubiyet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Satir {
    pub oynanan: i64,
    pub kazanan: i64,
    pub kaybeden: i64,
    pub kazanc: i64,
    pub kayip: i64,
    pub en_buyuk: i64,
    pub seri: i64,
    pub en_seri: i64,
}

impl Satir {
    pub fn net(&self) -> i64 {
        self.kazanc - self.kayip
    }

    /// Kazanma yüzdesi (berabere sayılmaz); hiç sonuç yoksa `None`.
    pub fn oran(&self) -> Option<i64> {
        let n = self.kazanan + self.kaybeden;
        (n > 0).then(|| (self.kazanan * 100 + n / 2) / n)
    }
}

/// Bir düellonun defterdeki kaydı.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DuelloKaydi {
    pub zaman: i64,
    pub rakip: String,
    pub rakip_ad: String,
    pub kazandi: bool,
    pub bahis: i64,
    pub zar: String,
    pub rakip_zar: String,
}

/// Bir rakibe karşı skor.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Rakip {
    pub id: String,
    pub ad: String,
    pub avatar: Option<String>,
    pub galibiyet: i64,
    pub maglubiyet: i64,
    pub net: i64,
}

impl Db {
    /// Biten oyunu deftere yazar. Yazılamazsa oyun bozulmasın diye hata yutulur (günlüğe düşer).
    pub(crate) fn oyun_sonucu(&self, k: &str, oyun: &str, net: i64, b: Bitis) {
        if let Err(e) = self.oyun_sonucu_yaz(k, oyun, net, b) {
            eprintln!("[istatistik] {oyun} sonucu yazılamadı: {e:?}");
        }
    }

    fn oyun_sonucu_yaz(&self, k: &str, oyun: &str, net: i64, b: Bitis) -> R<()> {
        let (g, m) = (
            i64::from(b == Bitis::Kazandi),
            i64::from(b == Bitis::Kaybetti),
        );
        self.0.execute(
            "INSERT INTO salon_istatistik (kullanici, oyun) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
            params![k, oyun],
        )?;
        self.0.execute(
            "UPDATE salon_istatistik SET oynanan = oynanan + 1, kazanan = kazanan + ?3,
               kaybeden = kaybeden + ?4, kazanc = kazanc + MAX(?5, 0), kayip = kayip + MAX(-?5, 0),
               en_buyuk = MAX(en_buyuk, ?5),
               seri = CASE WHEN ?3 = 1 THEN MAX(seri, 0) + 1 WHEN ?4 = 1 THEN MIN(seri, 0) - 1 ELSE seri END,
               en_seri = MAX(en_seri, CASE WHEN ?3 = 1 THEN MAX(seri, 0) + 1 ELSE 0 END)
             WHERE kullanici = ?1 AND oyun = ?2",
            params![k, oyun, g, m, net],
        )?;
        Ok(())
    }

    /// Poker masasına götürülen altın; masadan kalkınca `poker_kalkti` ile kapanır.
    pub(crate) fn poker_oturdu(&self, k: &str, alis: i64) {
        let r = self.0.execute(
            "INSERT INTO salon_istatistik (kullanici, oyun, acik) VALUES (?1, 'poker', ?2)
             ON CONFLICT (kullanici, oyun) DO UPDATE SET acik = acik + ?2",
            params![k, alis],
        );
        if let Err(e) = r {
            eprintln!("[istatistik] Poker girişi yazılamadı: {e}");
        }
    }

    /// Masadan kalkarken getirilen altınla oturumu kapatır (giriş bilinmiyorsa sayılmaz).
    pub(crate) fn poker_kalkti(&self, k: &str, geri: i64) {
        let acik: i64 = self
            .0
            .query_row(
                "SELECT acik FROM salon_istatistik WHERE kullanici = ?1 AND oyun = 'poker'",
                [k],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if acik > 0 {
            let _ = self.0.execute(
                "UPDATE salon_istatistik SET acik = 0 WHERE kullanici = ?1 AND oyun = 'poker'",
                [k],
            );
            self.oyun_sonucu(k, "poker", geri - acik, Bitis::netten(geri - acik));
        }
    }

    /// Düelloyu tek tek deftere yazar (iki tarafın istatistiğiyle birlikte).
    pub(crate) fn duello_yaz(
        &self,
        kazanan: &str,
        kaybeden: &str,
        bahis: i64,
        zar: [[u32; 2]; 2],
    ) -> R<()> {
        let z = zar.map(|z| format!("{}-{}", z[0], z[1]));
        self.0.execute(
            "INSERT INTO salon_duello (zaman, kazanan, kaybeden, bahis, zar_kazanan, zar_kaybeden)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![simdi(), kazanan, kaybeden, bahis, z[0], z[1]],
        )?;
        self.oyun_sonucu(kazanan, "duello", bahis, Bitis::Kazandi);
        self.oyun_sonucu(kaybeden, "duello", -bahis, Bitis::Kaybetti);
        Ok(())
    }

    /// Oynanmış oyunların satırları (`OYUNLAR` sırasıyla).
    pub fn istatistik(&self, k: &str) -> R<Vec<(&'static str, &'static str, Satir)>> {
        let mut l = Vec::new();
        for (id, ad) in OYUNLAR {
            let s = self
                .0
                .query_row(
                    "SELECT oynanan, kazanan, kaybeden, kazanc, kayip, en_buyuk, seri, en_seri
                     FROM salon_istatistik WHERE kullanici = ?1 AND oyun = ?2 AND oynanan > 0",
                    params![k, id],
                    |r| {
                        Ok(Satir {
                            oynanan: r.get(0)?,
                            kazanan: r.get(1)?,
                            kaybeden: r.get(2)?,
                            kazanc: r.get(3)?,
                            kayip: r.get(4)?,
                            en_buyuk: r.get(5)?,
                            seri: r.get(6)?,
                            en_seri: r.get(7)?,
                        })
                    },
                )
                .optional()?;
            l.extend(s.map(|s| (id, ad, s)));
        }
        Ok(l)
    }

    /// `a`nın `b`ye karşı düello skoru: (galibiyet, mağlubiyet).
    pub fn duello_skoru(&self, a: &str, b: &str) -> R<(i64, i64)> {
        let say = |k: &str, y: &str| {
            self.0.query_row(
                "SELECT COUNT(*) FROM salon_duello WHERE kazanan = ?1 AND kaybeden = ?2",
                [k, y],
                |r| r.get::<_, i64>(0),
            )
        };
        Ok((say(a, b)?, say(b, a)?))
    }

    /// İki kişilik masa oyununun sonucu (karşılıklı skor için).
    pub(crate) fn mac_yaz(&self, oyun: &str, kazanan: &str, kaybeden: &str, altin: i64) {
        let r = self.0.execute(
            "INSERT INTO salon_mac (zaman, oyun, kazanan, kaybeden, altin) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![simdi(), oyun, kazanan, kaybeden, altin],
        );
        if let Err(e) = r {
            eprintln!("[istatistik] {oyun} maçı yazılamadı: {e}");
        }
    }

    /// `a`nın `b`ye karşı skoru; `oyun` boşsa düello ve tavla birlikte.
    pub fn karsilikli_skor(&self, a: &str, b: &str, oyun: Option<&str>) -> R<(i64, i64)> {
        Ok(self.0.query_row(
            "SELECT COALESCE(SUM(kazanan = ?1), 0), COALESCE(SUM(kaybeden = ?1), 0) FROM salon_karsilasma
             WHERE ((kazanan = ?1 AND kaybeden = ?2) OR (kazanan = ?2 AND kaybeden = ?1))
               AND (?3 IS NULL OR oyun = ?3)",
            params![a, b, oyun],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }

    /// En çok karşılaşılan rakipler ve onlara karşı skor (düello ve tavla).
    pub fn rakipler(&self, k: &str, sayi: i64) -> R<Vec<Rakip>> {
        let mut q = self.0.prepare(
            "SELECT u.id, u.ad, u.avatar, SUM(d.kazanan = ?1), SUM(d.kaybeden = ?1),
                    SUM(CASE WHEN d.kazanan = ?1 THEN d.altin ELSE -d.altin END)
             FROM salon_karsilasma d
             JOIN kullanicilar u ON u.id = CASE WHEN d.kazanan = ?1 THEN d.kaybeden ELSE d.kazanan END
             WHERE d.kazanan = ?1 OR d.kaybeden = ?1
             GROUP BY u.id ORDER BY COUNT(*) DESC, u.ad LIMIT ?2",
        )?;
        let l = q
            .query_map(params![k, sayi], |r| {
                Ok(Rakip {
                    id: r.get(0)?,
                    ad: r.get(1)?,
                    avatar: r.get(2)?,
                    galibiyet: r.get(3)?,
                    maglubiyet: r.get(4)?,
                    net: r.get(5)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(l)
    }

    pub fn son_duellolar(&self, k: &str, sayi: i64) -> R<Vec<DuelloKaydi>> {
        let mut q = self.0.prepare(
            "SELECT d.zaman, u.id, u.ad, d.kazanan = ?1, d.bahis, d.zar_kazanan, d.zar_kaybeden
             FROM salon_duello d
             JOIN kullanicilar u ON u.id = CASE WHEN d.kazanan = ?1 THEN d.kaybeden ELSE d.kazanan END
             WHERE d.kazanan = ?1 OR d.kaybeden = ?1 ORDER BY d.id DESC LIMIT ?2",
        )?;
        let l = q
            .query_map(params![k, sayi], |r| {
                let kazandi: bool = r.get(3)?;
                let (a, b): (String, String) = (r.get(5)?, r.get(6)?);
                let (zar, rakip_zar) = if kazandi { (a, b) } else { (b, a) };
                Ok(DuelloKaydi {
                    zaman: r.get(0)?,
                    rakip: r.get(1)?,
                    rakip_ad: r.get(2)?,
                    kazandi,
                    bahis: r.get(4)?,
                    zar,
                    rakip_zar,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(l)
    }
}

/// GET /api/salon/istatistik/{id}: kişinin (ya da "ben") oyun istatistikleri.
pub async fn oku(State(s): State<Arc<Sunucu>>, h: HeaderMap, Path(id): Path<String>) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let db = s.db();
    let kim = if id == "ben" { ben.id.clone() } else { id };
    let kisi = db
        .kullanici(&kim)
        .ok_or_else(|| hata(StatusCode::NOT_FOUND, "Böyle biri yok"))?;
    let l = db.istatistik(&kim).map_err(hata_cevir)?;
    let oyunlar: Vec<Value> = l
        .iter()
        .map(|(id, ad, s)| {
            let mut v = json!(s);
            v["id"] = json!(id);
            v["ad"] = json!(ad);
            v["net"] = json!(s.net());
            v["oran"] = json!(s.oran());
            v
        })
        .collect();
    let skor = (kim != ben.id)
        .then(|| db.karsilikli_skor(&ben.id, &kim, None))
        .transpose()
        .map_err(hata_cevir)?;
    Ok(Json(json!({
        "kisi": kisi,
        "oyunlar": oyunlar,
        "rakipler": db.rakipler(&kim, 8).map_err(hata_cevir)?,
        "duellolar": db.son_duellolar(&kim, 10).map_err(hata_cevir)?,
        "aramizda": skor,
    })))
}

#[cfg(test)]
mod testler {
    use super::*;

    fn db() -> Db {
        let d = Db::bellekte();
        for k in ["a", "b", "c"] {
            d.0.execute(
                "INSERT INTO kullanicilar (id, ad, ilk, son) VALUES (?1, ?1, 0, 0)",
                [k],
            )
            .unwrap();
        }
        d
    }

    fn satir(d: &Db, k: &str, oyun: &str) -> Satir {
        let l = d.istatistik(k).unwrap();
        l.into_iter()
            .find(|x| x.0 == oyun)
            .map(|x| x.2)
            .unwrap_or_default()
    }

    #[test]
    fn seri_ve_toplamlar() {
        let d = db();
        for net in [50, 100, -30, -30, 0, 200] {
            d.oyun_sonucu("a", "slot", net, Bitis::netten(net));
        }
        let s = satir(&d, "a", "slot");
        assert_eq!((s.oynanan, s.kazanan, s.kaybeden), (6, 3, 2));
        assert_eq!((s.kazanc, s.kayip, s.net()), (350, 60, 290));
        assert_eq!((s.en_buyuk, s.seri, s.en_seri), (200, 1, 2));
        assert_eq!(s.oran(), Some(60));
        assert_eq!(Satir::default().oran(), None);
        // Olmayan kullanıcı oyunu bozmaz.
        d.oyun_sonucu("yok", "slot", 5, Bitis::Kazandi);
    }

    #[test]
    fn duello_defteri() {
        let d = db();
        d.duello("a", "b", 100, [[6, 5], [1, 2]]).unwrap();
        d.duello("a", "b", 50, [[6, 6], [1, 1]]).unwrap();
        d.duello("b", "a", 30, [[4, 4], [3, 2]]).unwrap();
        d.duello("c", "a", 10, [[4, 4], [3, 2]]).unwrap();
        assert_eq!(d.duello_skoru("a", "b").unwrap(), (2, 1));
        assert_eq!(d.duello_skoru("b", "a").unwrap(), (1, 2));
        let r = d.rakipler("a", 5).unwrap();
        assert_eq!(
            (r[0].id.as_str(), r[0].galibiyet, r[0].maglubiyet, r[0].net),
            ("b", 2, 1, 120)
        );
        let s = d.son_duellolar("a", 2).unwrap();
        assert_eq!((s[0].rakip.as_str(), s[0].kazandi), ("c", false));
        assert_eq!((s[1].zar.as_str(), s[1].rakip_zar.as_str()), ("3-2", "4-4"));
        let s = satir(&d, "a", "duello");
        assert_eq!((s.oynanan, s.seri, s.en_seri, s.net()), (4, -2, 2, 110));
        // Altın yetmezse ne altın ne defter değişir.
        assert!(d.duello("a", "b", 100_000, [[6, 5], [1, 2]]).is_err());
        assert_eq!(satir(&d, "a", "duello").oynanan, 4);
    }

    #[test]
    fn tavla_ve_duello_ayni_skorda() {
        let d = db();
        d.duello("a", "b", 100, [[6, 5], [1, 2]]).unwrap();
        d.mac_yaz("tavla", "b", "a", 50);
        d.mac_yaz("tavla", "b", "a", 0);
        d.mac_yaz("tavla", "c", "a", 0);
        assert_eq!(d.karsilikli_skor("a", "b", None).unwrap(), (1, 2));
        assert_eq!(d.karsilikli_skor("a", "b", Some("tavla")).unwrap(), (0, 2));
        assert_eq!(d.karsilikli_skor("b", "c", None).unwrap(), (0, 0));
        let r = d.rakipler("a", 5).unwrap();
        assert_eq!((r[0].id.as_str(), r[0].net, r.len()), ("b", 50, 2));
        // Olmayan kişi sessizce geçilir.
        d.mac_yaz("tavla", "yok", "a", 0);
    }

    #[test]
    fn poker_oturumu() {
        let d = db();
        d.poker_kalkti("a", 500);
        assert_eq!(satir(&d, "a", "poker").oynanan, 0);
        d.poker_oturdu("a", 400);
        d.poker_oturdu("a", 100);
        d.poker_kalkti("a", 650);
        let s = satir(&d, "a", "poker");
        assert_eq!((s.oynanan, s.kazanan, s.net()), (1, 1, 150));
        d.poker_oturdu("a", 200);
        d.poker_kalkti("a", 0);
        assert_eq!(satir(&d, "a", "poker").net(), -50);
    }

    #[test]
    fn salon_oyunlari_deftere_yazilir() {
        let d = db();
        d.yazitura("a", 100, "yazi", 0).unwrap();
        d.yazitura("a", 100, "yazi", 1).unwrap();
        assert_eq!(satir(&d, "a", "yazitura").oynanan, 2);
        // Tek hamlede biten blackjack: net = ödeme − bahis.
        let e = d
            .blackjack("a", "basla", 100, crate::salon::karisik_deste())
            .unwrap();
        let e = if e.sonuc.is_none() {
            d.blackjack("a", "dur", 0, vec![]).unwrap()
        } else {
            e
        };
        let s = satir(&d, "a", "blackjack");
        assert_eq!((s.oynanan, s.net()), (1, e.odeme - e.bahis));
    }
}
