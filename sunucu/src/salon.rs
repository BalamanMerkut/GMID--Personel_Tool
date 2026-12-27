// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Eğlence Salonu (Faz 12): altın (gerçek para değil, satılmaz, alınmaz), saatlik / günlük / haftalık ödül,
//! yazı tura ve blackjack. Her şey sunucuda hesaplanır; uygulama yalnız gösterir (hile yapılamasın).
//!
//! - Başlangıç 1.000 altın. Saatlik 50, günlük 500 (+ her gün üst üste gelince +100, en çok +600),
//!   haftalık 2.500.
//! - Yazı tura: bahsi ikiye katlar ya da kaybettirir.
//! - Blackjack: tek deste, krupiye 17'de durur, blackjack 3:2 öder, ilk iki kartta "ikiye katla".
//! - Poker: arkadaşlarla aynı masada Texas Hold'em (kurallar `poker`da). Masaya oturan altınından fiş alır,
//!   kalkınca fişi altına döner.
//! - Yönetim: yöneticiler (Discord kimliği sunucu ayarında `GMID_YONETICILER`) hile yapanı uzaklaştırır,
//!   altınını düzeltir. Yetki sunucuda denetlenir; kodun herkese açık olması kimseye yetki vermez.

use crate::api::{hata, kim, Sonuc};
use crate::db::{simdi, Db, Kullanici};
use crate::istatistik::Bitis;
use crate::poker::{Masa, Rng};
use crate::salon_oda::{DAGIT_MS, IADE, KAPALI_MS};
use crate::Sunucu;
use axum::extract::{Path, Query, State};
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
         CREATE INDEX IF NOT EXISTS salon_hareket_kisi ON salon_hareket (kullanici, id);
         CREATE TABLE IF NOT EXISTS salon_masa (
           id INTEGER PRIMARY KEY AUTOINCREMENT, durum TEXT NOT NULL, guncelleme INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS salon_oturan (
           kullanici TEXT PRIMARY KEY REFERENCES kullanicilar(id) ON DELETE CASCADE, masa INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS salon_yasak (
           kullanici TEXT PRIMARY KEY REFERENCES kullanicilar(id) ON DELETE CASCADE,
           sebep TEXT NOT NULL, bitis INTEGER NOT NULL, yasaklayan TEXT NOT NULL, zaman INTEGER NOT NULL);",
    )?;
    // v0.229: özür cezası (hedef kadar "özür dilerim" deyince kalkar) ve Discord yasağı da var mı.
    let var: bool = c
        .prepare("SELECT 1 FROM pragma_table_info('salon_yasak') WHERE name = 'ozur_hedef'")?
        .exists([])?;
    if !var {
        c.execute_batch(
            "ALTER TABLE salon_yasak ADD COLUMN ozur_hedef INTEGER NOT NULL DEFAULT 0;
             ALTER TABLE salon_yasak ADD COLUMN ozur_sayi INTEGER NOT NULL DEFAULT 0;
             ALTER TABLE salon_yasak ADD COLUMN ozur_son INTEGER NOT NULL DEFAULT 0;
             ALTER TABLE salon_yasak ADD COLUMN discord INTEGER NOT NULL DEFAULT 0;",
        )?;
    }
    Ok(())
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

    pub(crate) fn bitir(&mut self) {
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

    /// Temel strateji: açık kartlara göre en çok kazandıran hamle ("kart" | "dur" | "ikiye"). Kapalı karta bakmaz.
    pub fn oneri(&self) -> &'static str {
        let o = el_degeri(&self.oyuncu);
        let k = el_degeri(&self.kurpiyer[..1]);
        let duz: u32 = self
            .oyuncu
            .iter()
            .map(|&x| (x as u32 % 13 + 1).min(10))
            .sum();
        // Aslardan biri 11 sayılıyorsa el "yumuşak": kart çekince batmaz.
        let yumusak = o != duz;
        let katla = self.oyuncu.len() == 2
            && if yumusak {
                (13..=18).contains(&o) && (if o >= 17 { 3 } else { 4 }..=6).contains(&k)
            } else {
                match o {
                    9 => (3..=6).contains(&k),
                    10 => k <= 9,
                    11 => true,
                    _ => false,
                }
            };
        let dur = if yumusak {
            o >= 19 || (o == 18 && k <= 8)
        } else {
            o >= 17 || (o >= 13 && k <= 6) || (o == 12 && (4..=6).contains(&k))
        };
        if katla {
            "ikiye"
        } else if dur {
            "dur"
        } else {
            "kart"
        }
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
            "oneri": if acik { Value::Null } else { json!(self.oneri()) },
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

pub type R<T> = Result<T, Hata>;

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
        self.basarim_isle(k, miktar, neden)?;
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
    pub(crate) fn ekle(&self, k: &str, miktar: i64, neden: &str) -> R<i64> {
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
        let altin = self.altin(k)?;
        if miktar > 0 {
            self.kasa_rekoru(k, altin)?;
        }
        Ok(altin)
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
        let mut l: Vec<_> = ODULLER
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
            .collect();
        // Yılbaşı: alınmadıysa listede, hazır.
        if let Some(yil) = crate::yilbasi::hediye_yili(t) {
            let alindi = self
                .0
                .prepare_cached("SELECT 1 FROM salon_yilbasi WHERE kullanici = ?1 AND yil = ?2")?
                .exists(params![k, yil])?;
            if !alindi {
                l.push(("yilbasi", 0, yil));
            }
        }
        Ok(l)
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
        if tur == "yilbasi" {
            // `miktar` yeni yılın kendisi.
            self.0.execute(
                "INSERT INTO salon_yilbasi (kullanici, yil, zaman) VALUES (?1, ?2, ?3)",
                params![k, miktar, t],
            )?;
            return Ok((miktar, self.ekle(k, miktar, "Yılbaşı hediyesi")?));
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
        let net = if kazandi { bahis } else { -bahis };
        self.oyun_sonucu(k, "yazitura", net, Bitis::netten(net));
        Ok((sonuc.into(), kazandi, altin))
    }

    /// Malikâne slotu: üç makara (0 Kale … 5 Kart; ağırlıklı). Üçlü: Kale 50×, Taç 20×, Şömine 10×,
    /// Şarap 6×, Zar 4×, Kart 3×; herhangi bir ikili 1,5×. Oyuncuya dönüş ≈ %93.
    pub fn slot(&self, k: &str, bahis: i64, makara: [u32; 3]) -> R<(i64, i64)> {
        if !(EN_AZ_BAHIS..=EN_COK_BAHIS).contains(&bahis) {
            return Err(Hata::Gecersiz("Bahis 10 ile 100.000 altın arasında olmalı"));
        }
        if self.altin(k)? < bahis {
            return Err(Hata::Yetersiz);
        }
        let odeme = slot_odemesi(bahis, makara);
        let net = odeme - bahis;
        let neden = if odeme == 0 { "Slot" } else { "Slot kazancı" };
        if odeme >= bahis * 10 {
            self.say_arti(k, "ikramiye", 1)?;
        }
        let altin = self.ekle(k, net, neden)?;
        self.oyun_sonucu(k, "slot", net, Bitis::netten(net));
        Ok((odeme, altin))
    }

    /// Discord düellosu: `bahis` kaybedenden kazanana geçer (ikisi birden ya da hiçbiri).
    /// `zar`: kazananın ve kaybedenin zarları (deftere yazılır). Kazananın ve kaybedenin yeni bakiyesi.
    pub fn duello(
        &self,
        kazanan: &str,
        kaybeden: &str,
        bahis: i64,
        zar: [[u32; 2]; 2],
    ) -> R<(i64, i64)> {
        if !(EN_AZ_BAHIS..=EN_COK_BAHIS).contains(&bahis) || kazanan == kaybeden {
            return Err(Hata::Gecersiz("Bahis 10 ile 100.000 altın arasında olmalı"));
        }
        let tx = self.0.unchecked_transaction()?;
        let az = self.ekle(kaybeden, -bahis, "Düello kaybı")?;
        let cok = self.ekle(kazanan, bahis, "Düello kazancı")?;
        self.duello_yaz(kazanan, kaybeden, bahis, zar)?;
        tx.commit()?;
        Ok((cok, az))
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
            let net = el.odeme - el.bahis;
            self.oyun_sonucu(k, "blackjack", net, Bitis::netten(net));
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

pub(crate) fn hata_cevir(e: Hata) -> (StatusCode, Json<Value>) {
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
        "basarim_hazir": db.basarim_hazir(k)?,
    }))
}

/// GET /api/salon
pub async fn ozet(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    durum(&s.db(), &ben.id).map(Json).map_err(hata_cevir)
}

#[derive(Deserialize)]
pub struct OdulIstek {
    tur: String,
}

/// Slot sembolleri: ağırlık (çok olan sık gelir) ve üçlü çarpanı.
pub const SLOT: [(u32, i64); 6] = [(1, 50), (2, 20), (3, 10), (4, 6), (5, 4), (6, 3)];

/// Rastgele çevrilmiş üç makara.
pub fn slot_cevir() -> [u32; 3] {
    let toplam: u32 = SLOT.iter().map(|(w, _)| w).sum();
    [0; 3].map(|_: u32| slot_makara(zar(toplam)))
}

/// Ağırlıklı bir makara: `z` 0..21.
pub fn slot_makara(mut z: u32) -> u32 {
    for (i, (w, _)) in SLOT.iter().enumerate() {
        if z < *w {
            return i as u32;
        }
        z -= w;
    }
    SLOT.len() as u32 - 1
}

pub fn slot_odemesi(bahis: i64, m: [u32; 3]) -> i64 {
    if m[0] == m[1] && m[1] == m[2] {
        bahis * SLOT[m[0] as usize].1
    } else if m[0] == m[1] || m[1] == m[2] || m[0] == m[2] {
        bahis * 3 / 2
    } else {
        0
    }
}

#[derive(Deserialize)]
pub struct SlotIstek {
    bahis: i64,
}

/// POST /api/salon/slot {bahis}
pub async fn slot(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(i): Json<SlotIstek>) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let makara = slot_cevir();
    let db = s.db();
    let (odeme, altin) = db.slot(&ben.id, i.bahis, makara).map_err(hata_cevir)?;
    Ok(Json(
        json!({ "makara": makara, "odeme": odeme, "altin": altin }),
    ))
}

/// POST /api/salon/odul {tur: saatlik|gunluk|haftalik}
pub async fn odul(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(i): Json<OdulIstek>) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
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
    let ben = oyuncu(&s, &h)?;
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
    let ben = oyuncu(&s, &h)?;
    let db = s.db();
    let el = db
        .blackjack(&ben.id, &i.eylem, i.bahis, karisik_deste())
        .map_err(hata_cevir)?;
    let altin = db.altin(&ben.id).map_err(hata_cevir)?;
    Ok(Json(json!({ "el": el.gorunum(), "altin": altin })))
}

// ---------------------------------------------------------------- Uzaklaştırma

/// Giriş yapmış ve Altın Salonu'ndan uzaklaştırılmamış kişi.
pub(crate) fn oyuncu(s: &Sunucu, h: &HeaderMap) -> Result<Kullanici, (StatusCode, Json<Value>)> {
    let ben = kim(s, h)?;
    if let Some((sebep, bitis)) = s.db().yasak(&ben.id, simdi()).map_err(hata_cevir)? {
        let ne_zaman = if bitis == 0 {
            "süresiz".to_string()
        } else {
            let gun = ((bitis - simdi()) as f64 / GUN as f64).ceil() as i64;
            format!("{gun} gün daha")
        };
        return Err(hata(
            StatusCode::FORBIDDEN,
            format!("Altın Salonu'ndan uzaklaştırıldın ({ne_zaman}). Sebep: {sebep}"),
        ));
    }
    Ok(ben)
}

impl Db {
    /// Yasaklıysa (sebep, bitiş; 0 = süresiz). Süresi geçmiş yasak silinir.
    pub fn yasak(&self, k: &str, t: i64) -> R<Option<(String, i64)>> {
        let v: Option<(String, i64)> = self
            .0
            .query_row(
                "SELECT sebep, bitis FROM salon_yasak WHERE kullanici = ?1",
                [k],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match v {
            Some((_, b)) if b != 0 && b <= t => {
                self.0
                    .execute("DELETE FROM salon_yasak WHERE kullanici = ?1", [k])?;
                Ok(None)
            }
            v => Ok(v),
        }
    }
}

// ---------------------------------------------------------------- Özür cezası

/// Yönetici en çok bu kadar özür isteyebilir.
pub const OZUR_EN_COK: i64 = 1_000;
/// "Özür dilerim" demek ~1 sn sürer: sayaç bundan hızlı artamaz (elle istek atan da konuşan kadar bekler).
const OZUR_ARA_MS: i64 = 800;

impl Db {
    /// Yasak varsa ayrıntısı (özür ilerlemesi dahil). Süresi geçmişse silinir.
    pub fn yasak_ayrinti(&self, k: &str, t: i64) -> R<Option<Value>> {
        if self.yasak(k, t)?.is_none() {
            return Ok(None);
        }
        Ok(self
            .0
            .query_row(
                "SELECT sebep, bitis, ozur_hedef, ozur_sayi, zaman FROM salon_yasak WHERE kullanici = ?1",
                [k],
                |r| {
                    Ok(json!({ "sebep": r.get::<_, String>(0)?, "bitis": r.get::<_, i64>(1)?,
                               "ozur_hedef": r.get::<_, i64>(2)?, "ozur_sayi": r.get::<_, i64>(3)?,
                               "zaman": r.get::<_, i64>(4)? }))
                },
            )
            .optional()?)
    }

    /// Duyulan özürleri sayar. Hedefe ulaşınca yasak silinir: `Some(discord)` döner (Discord yasağı da
    /// kaldırılsın mı). Özürle kalkmayan yasakta ya da yasak yoksa hata.
    pub fn ozur_ekle(&self, k: &str, adet: i64, t: i64) -> Result<(i64, i64, Option<bool>), Hata> {
        let v: Option<(i64, i64, i64, bool)> = self
            .0
            .query_row(
                "SELECT ozur_hedef, ozur_sayi, ozur_son, discord FROM salon_yasak WHERE kullanici = ?1",
                [k],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            ?;
        let Some((hedef, sayi, son, discord)) = v else {
            return Err(Hata::Gecersiz("Uzaklaştırman yok"));
        };
        if hedef <= 0 {
            return Err(Hata::Gecersiz("Bu uzaklaştırma özürle kalkmıyor"));
        }
        // Son bildirimden bu yana geçen süreye sığan kadar sayılır (ilk bildirimde en çok 3).
        let sigan = if son == 0 {
            3
        } else {
            ((t - son) / OZUR_ARA_MS).max(0)
        };
        let n = adet.clamp(0, 20).min(sigan);
        let yeni = (sayi + n).min(hedef);
        if yeni >= hedef {
            self.0
                .execute("DELETE FROM salon_yasak WHERE kullanici = ?1", [k])?;
            return Ok((yeni, hedef, Some(discord)));
        }
        if n > 0 || son == 0 {
            self.0.execute(
                "UPDATE salon_yasak SET ozur_sayi = ?2, ozur_son = ?3 WHERE kullanici = ?1",
                params![k, yeni, t],
            )?;
        }
        Ok((yeni, hedef, None))
    }
}

/// GET /api/salon/ozur: uzaklaştırma var mı, ayrıntısı (uzaklaştırılmış kişi de görebilir).
pub async fn ozur_durum(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let ben = kim(&s, &h)?;
    let y = s.db().yasak_ayrinti(&ben.id, simdi()).map_err(hata_cevir)?;
    Ok(Json(json!({ "yasak": y })))
}

#[derive(Deserialize)]
pub struct OzurIstek {
    adet: i64,
}

/// POST /api/salon/ozur {adet}: uygulamanın duyduğu "özür dilerim"ler. Hedefe varınca yasak kalkar.
pub async fn ozur(State(s): State<Arc<Sunucu>>, h: HeaderMap, Json(i): Json<OzurIstek>) -> Sonuc {
    let ben = kim(&s, &h)?;
    let (sayi, hedef, bitti) = s
        .db()
        .ozur_ekle(&ben.id, i.adet, simdi())
        .map_err(hata_cevir)?;
    let mut uyari: Option<String> = None;
    if let Some(discord) = bitti {
        eprintln!("Salon: {} özür dileyerek uzaklaştırmayı kaldırdı", ben.ad);
        if discord {
            let k = ben.id.clone();
            if let Err(e) = tokio::task::spawn_blocking(move || {
                crate::bot::discord_yasak(&k, "Özür diledi", false, "Özür sistemi")
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()))
            {
                uyari = Some(format!("Discord yasağı kaldırılamadı: {e}"));
            }
        }
    }
    Ok(Json(
        json!({ "sayi": sayi, "hedef": hedef, "bitti": bitti.is_some(), "uyari": uyari }),
    ))
}

// ---------------------------------------------------------------- Poker masaları

const KORLER: [i64; 4] = [5, 25, 100, 500];
/// Uzun süre bakmayan (uygulamayı kapatan) oyuncu masadan kaldırılır, fişi altınına döner.
const UZAK_MS: i64 = 5 * 60_000;

impl Db {
    fn masa(&self, id: i64) -> R<Option<Masa>> {
        Ok(self.masa_ani(id)?.map(|(m, _)| m))
    }

    /// Masa ve son işlendiği an. Okunamayan kayıt silinir: yoksa oturanlar "zaten bir masadasın" diye kilitli kalır.
    pub(crate) fn masa_ani(&self, id: i64) -> R<Option<(Masa, i64)>> {
        let s: Option<(String, i64)> = self
            .0
            .query_row(
                "SELECT durum, guncelleme FROM salon_masa WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((s, t)) = s else { return Ok(None) };
        match serde_json::from_str(&s) {
            Ok(m) => Ok(Some((m, t))),
            Err(e) => {
                eprintln!("[salon] {id} numaralı poker masası okunamadı, silindi: {e}");
                self.masa_sil(id)?;
                Ok(None)
            }
        }
    }

    fn masa_sil(&self, id: i64) -> R<()> {
        self.0
            .execute("DELETE FROM salon_masa WHERE id = ?1", [id])?;
        self.0
            .execute("DELETE FROM salon_oturan WHERE masa = ?1", [id])?;
        Ok(())
    }

    /// Masayı yazar; içinde insan kalmadıysa siler.
    fn masa_yaz(&self, id: i64, m: &Masa) -> R<()> {
        if m.insanlar().next().is_none() {
            self.masa_sil(id)?;
        } else {
            self.0.execute(
                "UPDATE salon_masa SET durum = ?2, guncelleme = ?3 WHERE id = ?1",
                params![id, serde_json::to_string(m).unwrap_or_default(), simdi()],
            )?;
        }
        Ok(())
    }

    pub fn oturdugu(&self, k: &str) -> R<Option<i64>> {
        Ok(self
            .0
            .query_row(
                "SELECT masa FROM salon_oturan WHERE kullanici = ?1",
                [k],
                |r| r.get(0),
            )
            .optional()?)
    }

    fn masadan_kaldir(&self, m: &mut Masa, id: i64, k: &str, t: i64, rng: &mut Rng) -> R<i64> {
        let geri = m.kalk(k, t, rng);
        self.0.execute(
            "DELETE FROM salon_oturan WHERE kullanici = ?1 AND masa = ?2",
            params![k, id],
        )?;
        if geri > 0 {
            self.ekle(k, geri, "Poker masasından kalktın")?;
        }
        self.poker_kalkti(k, geri);
        Ok(geri)
    }

    /// Masa aç ve otur.
    pub fn masa_ac(&self, ben: &Kullanici, kucuk: i64, alis: i64, ipucu: bool) -> R<i64> {
        if !KORLER.contains(&kucuk) {
            return Err(Hata::Gecersiz("Geçersiz kör"));
        }
        if self.oturdugu(&ben.id)?.is_some() {
            return Err(Hata::Gecersiz("Zaten bir masadasın; önce kalk"));
        }
        alis_denetle(kucuk * 2, alis)?;
        if self.altin(&ben.id)? < alis {
            return Err(Hata::Yetersiz);
        }
        let tx = self.0.unchecked_transaction()?;
        let mut m = Masa::yeni(&ben.id, kucuk);
        m.ipucusuz = !ipucu;
        m.otur(&ben.id, &ben.ad, ben.avatar.clone(), alis, simdi())
            .map_err(Hata::Gecersiz)?;
        self.0.execute(
            "INSERT INTO salon_masa (durum, guncelleme) VALUES (?1, ?2)",
            params![serde_json::to_string(&m).unwrap_or_default(), simdi()],
        )?;
        let id = self.0.last_insert_rowid();
        self.0.execute(
            "INSERT OR REPLACE INTO salon_oturan (kullanici, masa) VALUES (?1, ?2)",
            params![ben.id, id],
        )?;
        self.ekle(&ben.id, -alis, "Poker masasına oturdun")?;
        self.poker_oturdu(&ben.id, alis);
        tx.commit()?;
        Ok(id)
    }

    /// Masanın zamanla olanlarını işler (süre, yeni el, uzaktakileri kaldırma) ve yazar.
    pub(crate) fn masa_isle(&self, id: i64, ben: Option<&str>, rng: &mut Rng) -> R<Option<Masa>> {
        self.masa_isle_bosluk(id, ben, rng, KAPALI_MS)
    }

    pub(crate) fn masa_bak(&self, id: i64, kapali: i64) -> R<()> {
        self.masa_isle_bosluk(id, None, &mut Rng::yeni(), kapali)
            .map(drop)
    }

    /// `kapali`: son işlenişten beri bundan uzun geçtiyse sunucu o arada kapalıydı sayılır (bkz. `salon_oda`).
    fn masa_isle_bosluk(
        &self,
        id: i64,
        ben: Option<&str>,
        rng: &mut Rng,
        kapali: i64,
    ) -> R<Option<Masa>> {
        let tx = self.0.unchecked_transaction()?;
        let Some((mut m, son)) = self.masa_ani(id)? else {
            tx.commit()?;
            return Ok(None);
        };
        let t = simdi();
        let bosluk = t - son;
        if bosluk > DAGIT_MS {
            for (k, geri) in m.dagit() {
                if geri > 0 {
                    self.ekle(&k, geri, IADE)?;
                }
                self.poker_kalkti(&k, geri);
            }
            self.masa_sil(id)?;
            tx.commit()?;
            return Ok(None);
        }
        if bosluk > kapali {
            m.ertele(bosluk, t);
        }
        if let Some(i) = ben.and_then(|b| m.koltugu(b)) {
            m.oyuncular[i].gorulme = t;
        }
        let uzak: Vec<String> = m
            .oyuncular
            .iter()
            .filter(|o| !o.bot && !o.ayrildi && o.gorulme < t - UZAK_MS)
            .filter_map(|o| o.kullanici.clone())
            .collect();
        for k in uzak {
            self.masadan_kaldir(&mut m, id, &k, t, rng)?;
        }
        while m.zaman(simdi(), karisik_deste, rng) {}
        self.masa_yaz(id, &m)?;
        tx.commit()?;
        Ok(Some(m))
    }

    pub fn masa_hamle(
        &self,
        id: i64,
        ben: &Kullanici,
        eylem: &str,
        miktar: i64,
    ) -> R<Option<Masa>> {
        let mut rng = Rng::yeni();
        let Some(mut m) = self.masa_isle(id, Some(&ben.id), &mut rng)? else {
            return Err(Hata::Gecersiz("Masa kapanmış"));
        };
        let t = simdi();
        let koltuk = m.koltugu(&ben.id);
        let tx = self.0.unchecked_transaction()?;
        match eylem {
            "otur" => {
                if koltuk.is_none() && self.oturdugu(&ben.id)?.is_some() {
                    return Err(Hata::Gecersiz("Zaten başka bir masadasın; önce kalk"));
                }
                alis_denetle(m.buyuk, miktar)?;
                if self.altin(&ben.id)? < miktar {
                    return Err(Hata::Yetersiz);
                }
                m.otur(&ben.id, &ben.ad, ben.avatar.clone(), miktar, t)
                    .map_err(Hata::Gecersiz)?;
                self.0.execute(
                    "INSERT OR REPLACE INTO salon_oturan (kullanici, masa) VALUES (?1, ?2)",
                    params![ben.id, id],
                )?;
                self.ekle(&ben.id, -miktar, "Poker masasına oturdun")?;
                self.poker_oturdu(&ben.id, miktar);
            }
            "kalk" => {
                self.masadan_kaldir(&mut m, id, &ben.id, t, &mut rng)?;
                self.masa_yaz(id, &m)?;
                tx.commit()?;
                return Ok(None);
            }
            "basla" | "bot_ekle" | "bot_cikar" | "ipucu" => {
                if koltuk.is_none() {
                    return Err(Hata::Gecersiz("Önce masaya otur"));
                }
                if m.sahip != ben.id {
                    return Err(Hata::Gecersiz("Bunu yalnız masayı açan yapabilir"));
                }
                match eylem {
                    "bot_ekle" => m.bot_ekle(&mut rng).map_err(Hata::Gecersiz)?,
                    "bot_cikar" => m.bot_cikar().map_err(Hata::Gecersiz)?,
                    "ipucu" => {
                        if m.asama < 4 {
                            return Err(Hata::Gecersiz("İpucu ayarı el bitince değişir"));
                        }
                        m.ipucusuz = miktar == 0;
                    }
                    _ => {
                        if m.asama < 4 {
                            return Err(Hata::Gecersiz("El zaten sürüyor"));
                        }
                        if !m.yeni_el(karisik_deste(), t, &mut rng) {
                            return Err(Hata::Gecersiz("Başlamak için fişi olan en az 2 oyuncu gerekli (arkadaşını çağır ya da bilgisayar ekle)"));
                        }
                    }
                }
            }
            _ => {
                let Some(i) = koltuk else {
                    return Err(Hata::Gecersiz("Masada değilsin"));
                };
                if m.asama == 4 || m.sira != i {
                    return Err(Hata::Gecersiz("Sıra sende değil"));
                }
                m.uygula(i, eylem, miktar).map_err(Hata::Gecersiz)?;
                m.sira_ilerle();
                m.ilerle(t, &mut rng);
            }
        }
        self.masa_yaz(id, &m)?;
        tx.commit()?;
        Ok(Some(m))
    }

    pub fn masalar(&self) -> R<Vec<Value>> {
        let mut q = self
            .0
            .prepare("SELECT id FROM salon_masa ORDER BY id DESC LIMIT 50")?;
        let idler: Vec<i64> = q.query_map([], |r| r.get(0))?.flatten().collect();
        let mut rng = Rng::yeni();
        let mut v = Vec::new();
        for id in idler {
            // Uzaktakiler kalksın, boş masa silinsin.
            if let Some(m) = self.masa_isle(id, None, &mut rng)? {
                if m.insanlar().next().is_none() {
                    continue;
                }
                let sahip = m
                    .oyuncular
                    .iter()
                    .find(|o| o.kullanici.as_deref() == Some(m.sahip.as_str()))
                    .map(|o| o.ad.clone())
                    .unwrap_or_default();
                v.push(json!({
                    "id": id, "sahip": sahip, "kucuk": m.kucuk, "buyuk": m.buyuk,
                    "oyuncular": m.oyuncular.iter().filter(|o| !o.ayrildi).map(|o| json!({ "ad": o.ad, "avatar": o.avatar, "bot": o.bot, "kullanici": o.kullanici })).collect::<Vec<_>>(),
                    "oynaniyor": m.asama < 4, "ipucu": !m.ipucusuz,
                }));
            }
        }
        Ok(v)
    }
}

fn alis_denetle(buyuk: i64, alis: i64) -> R<()> {
    if alis < buyuk * 40 || alis > buyuk * 200 {
        return Err(Hata::Gecersiz(
            "Masaya en az 40, en çok 200 büyük kör kadar fişle oturulur",
        ));
    }
    Ok(())
}

fn masa_cevap(db: &Db, id: i64, m: &Masa, ben: &Kullanici) -> R<Value> {
    let mut rng = Rng::yeni();
    Ok(json!({
        "id": id,
        "masa": m.gorunum(m.koltugu(&ben.id), simdi(), &mut rng),
        "sahip": m.sahip == ben.id,
        "altin": db.altin(&ben.id)?,
    }))
}

/// GET /api/poker → açık masalar ve oturduğum masa.
pub async fn poker_liste(State(s): State<Arc<Sunucu>>, h: HeaderMap) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let db = s.db();
    let masalar = db.masalar().map_err(hata_cevir)?;
    let benim = db.oturdugu(&ben.id).map_err(hata_cevir)?;
    Ok(Json(json!({ "masalar": masalar, "benim": benim })))
}

#[derive(Deserialize)]
pub struct MasaAcIstek {
    kucuk: i64,
    alis: i64,
    #[serde(default = "acik")]
    ipucu: bool,
}

fn acik() -> bool {
    true
}

/// POST /api/poker {kucuk, alis, ipucu} → masa aç ve otur.
pub async fn poker_ac(
    State(s): State<Arc<Sunucu>>,
    h: HeaderMap,
    Json(i): Json<MasaAcIstek>,
) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let db = s.db();
    let id = db
        .masa_ac(&ben, i.kucuk, i.alis, i.ipucu)
        .map_err(hata_cevir)?;
    let m = db
        .masa(id)
        .map_err(hata_cevir)?
        .ok_or_else(|| hata(StatusCode::NOT_FOUND, "Masa yok"))?;
    masa_cevap(&db, id, &m, &ben).map(Json).map_err(hata_cevir)
}

/// GET /api/poker/{id}
pub async fn poker_masa(State(s): State<Arc<Sunucu>>, h: HeaderMap, Path(id): Path<i64>) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let db = s.db();
    let mut rng = Rng::yeni();
    match db
        .masa_isle(id, Some(&ben.id), &mut rng)
        .map_err(hata_cevir)?
    {
        Some(m) => masa_cevap(&db, id, &m, &ben).map(Json).map_err(hata_cevir),
        None => Err(hata(StatusCode::NOT_FOUND, "Bu masa kapanmış")),
    }
}

#[derive(Deserialize)]
pub struct HamleIstek {
    eylem: String,
    #[serde(default)]
    miktar: i64,
}

/// POST /api/poker/{id} {eylem: otur|kalk|basla|bot_ekle|bot_cikar|ipucu|cekil|gor|artir|hepsi, miktar}
pub async fn poker_hamle(
    State(s): State<Arc<Sunucu>>,
    h: HeaderMap,
    Path(id): Path<i64>,
    Json(i): Json<HamleIstek>,
) -> Sonuc {
    let ben = oyuncu(&s, &h)?;
    let db = s.db();
    match db
        .masa_hamle(id, &ben, &i.eylem, i.miktar)
        .map_err(hata_cevir)?
    {
        Some(m) => masa_cevap(&db, id, &m, &ben).map(Json).map_err(hata_cevir),
        None => Ok(Json(
            json!({ "id": id, "masa": null, "altin": db.altin(&ben.id).map_err(hata_cevir)? }),
        )),
    }
}

// ---------------------------------------------------------------- Yönetim (yalnız yöneticiler)

fn yonetici(s: &Sunucu, h: &HeaderMap) -> Result<Kullanici, (StatusCode, Json<Value>)> {
    let ben = kim(s, h)?;
    if !s.yonetici_mi(&ben.id) {
        return Err(hata(
            StatusCode::FORBIDDEN,
            "Bu bölüm yalnız yöneticiler için",
        ));
    }
    Ok(ben)
}

impl Db {
    pub fn yonetim_ozet(&self, t: i64) -> R<Value> {
        let kisi = |r: &rusqlite::Row| -> rusqlite::Result<Value> {
            Ok(
                json!({ "id": r.get::<_, String>(0)?, "ad": r.get::<_, String>(1)?, "avatar": r.get::<_, Option<String>>(2)? }),
            )
        };
        let mut q = self.0.prepare(
            "SELECT k.id, k.ad, k.avatar, c.altin, y.sebep, y.bitis, y.ozur_hedef, y.ozur_sayi
             FROM salon_cuzdan c JOIN kullanicilar k ON k.id = c.kullanici
             LEFT JOIN salon_yasak y ON y.kullanici = c.kullanici
             ORDER BY c.altin DESC LIMIT 300",
        )?;
        let oyuncular: Vec<Value> = q
            .query_map([], |r| {
                Ok(json!({ "kisi": kisi(r)?, "altin": r.get::<_, i64>(3)?,
                           "yasak": r.get::<_, Option<String>>(4)?.map(|s| json!({ "sebep": s, "bitis": r.get::<_, Option<i64>>(5).ok().flatten(),
                               "ozur_hedef": r.get::<_, Option<i64>>(6).ok().flatten(), "ozur_sayi": r.get::<_, Option<i64>>(7).ok().flatten() })) }))
            })?
            .flatten()
            .collect();
        // Son 24 saatte ödüller dışında en çok kazananlar (şüpheli hızlı kazanç).
        let mut q = self.0.prepare(
            "SELECT k.id, k.ad, k.avatar, SUM(h.miktar) AS net, COUNT(*) FROM salon_hareket h
             JOIN kullanicilar k ON k.id = h.kullanici
             WHERE h.zaman > ?1 AND h.neden NOT LIKE '%ödül%' AND h.neden NOT LIKE 'Hoş geldin%'
               AND h.neden NOT LIKE 'Poker masası%' AND h.neden NOT LIKE 'Yönetici%'
             GROUP BY h.kullanici HAVING net > 0 ORDER BY net DESC LIMIT 10",
        )?;
        let hizli: Vec<Value> = q
            .query_map([t - GUN], |r| {
                Ok(json!({ "kisi": kisi(r)?, "net": r.get::<_, i64>(3)?, "oyun": r.get::<_, i64>(4)? }))
            })?
            .flatten()
            .collect();
        Ok(json!({ "oyuncular": oyuncular, "hizli": hizli }))
    }

    /// `ozur`: bu kadar "özür dilerim" deyince kalkar (0 = kalkmaz). `discord`: Discord'dan da yasaklandı
    /// (özürle kalkınca o yasak da kaldırılır).
    #[allow(clippy::too_many_arguments)]
    pub fn yasakla(
        &self,
        k: &str,
        sebep: &str,
        gun: i64,
        yasaklayan: &str,
        t: i64,
        ozur: i64,
        discord: bool,
    ) -> R<()> {
        let bitis = if gun <= 0 { 0 } else { t + gun * GUN };
        self.0.execute(
            "INSERT OR REPLACE INTO salon_yasak (kullanici, sebep, bitis, yasaklayan, zaman, ozur_hedef, ozur_sayi, ozur_son, discord)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 0, ?7)",
            params![k, sebep, bitis, yasaklayan, t, ozur.clamp(0, OZUR_EN_COK), discord],
        )?;
        // Masadaysa kaldırılır (fişi altınına döner; gerekirse yönetici altını ayrıca sıfırlar).
        self.masadan_cikar(k, t)?;
        self.0
            .execute("DELETE FROM salon_el WHERE kullanici = ?1", [k])?;
        Ok(())
    }

    /// Poker masasındaysa kaldırır; fişi altınına döner. Masadaydıysa `true`.
    pub fn masadan_cikar(&self, k: &str, t: i64) -> R<bool> {
        let Some(id) = self.oturdugu(k)? else {
            return Ok(false);
        };
        let mut rng = Rng::yeni();
        match self.masa(id)? {
            Some(mut m) => {
                self.masadan_kaldir(&mut m, id, k, t, &mut rng)?;
                self.masa_yaz(id, &m)?;
            }
            None => {
                self.0
                    .execute("DELETE FROM salon_oturan WHERE kullanici = ?1", [k])?;
            }
        }
        Ok(true)
    }

    pub fn altin_duzelt(&self, k: &str, yeni: i64) -> R<i64> {
        let eski = self.altin(k)?;
        self.ekle(k, yeni.max(0) - eski, "Yönetici düzeltmesi")
    }
}

#[derive(Deserialize)]
pub struct KisiSorgu {
    kisi: Option<String>,
}

/// GET /api/salon/yonetim[?kisi=id]
pub async fn yonetim(
    State(s): State<Arc<Sunucu>>,
    h: HeaderMap,
    Query(q): Query<KisiSorgu>,
) -> Sonuc {
    yonetici(&s, &h)?;
    let db = s.db();
    if let Some(k) = q.kisi {
        let mut st = db
            .0
            .prepare("SELECT zaman, miktar, neden FROM salon_hareket WHERE kullanici = ?1 ORDER BY id DESC LIMIT 50")
            .map_err(|e| hata_cevir(e.into()))?;
        let v: Vec<Value> = st
            .query_map([&k], |r| Ok(json!({ "zaman": r.get::<_, i64>(0)?, "miktar": r.get::<_, i64>(1)?, "neden": r.get::<_, String>(2)? })))
            .map_err(|e| hata_cevir(e.into()))?
            .flatten()
            .collect();
        return Ok(Json(json!({ "hareketler": v })));
    }
    db.yonetim_ozet(simdi()).map(Json).map_err(hata_cevir)
}

#[derive(Deserialize)]
pub struct YonetimIstek {
    eylem: String,
    kullanici: String,
    #[serde(default)]
    sebep: String,
    #[serde(default)]
    gun: i64,
    #[serde(default)]
    miktar: i64,
    /// "uygula": işaretlenenler tek seferde.
    #[serde(default)]
    salon: bool,
    #[serde(default)]
    discord: bool,
    #[serde(default)]
    masa: bool,
    #[serde(default)]
    sifirla: bool,
    /// Hafif ceza: `ozur_hedef` kez "özür dilerim" deyince uzaklaştırma kalkar.
    #[serde(default)]
    ozur: bool,
    #[serde(default)]
    ozur_hedef: i64,
}

/// POST /api/salon/yonetim
/// - {eylem: "uygula", kullanici, salon, discord, masa, sifirla, sebep, gun (0 = süresiz)}: işaretlenenlerin hepsi
/// - {eylem: "kaldir", kullanici, discord}: uzaklaştırmayı (istenirse Discord yasağını da) kaldır
/// - {eylem: "altin", kullanici, miktar}: altını düzelt
pub async fn yonetim_islem(
    State(s): State<Arc<Sunucu>>,
    h: HeaderMap,
    Json(i): Json<YonetimIstek>,
) -> Sonuc {
    let ben = yonetici(&s, &h)?;
    let t = simdi();
    let sebep: String = i.sebep.trim().chars().take(200).collect();
    let sebep = if sebep.is_empty() {
        "Hile".to_string()
    } else {
        sebep
    };
    let mut yapilan: Vec<String> = Vec::new();
    {
        let db = s.db();
        match i.eylem.as_str() {
            "uygula" => {
                if !(i.salon || i.discord || i.masa || i.sifirla) {
                    return Err(hata(StatusCode::BAD_REQUEST, "Hiçbir şey işaretlenmedi"));
                }
                if i.salon {
                    let ozur = if i.ozur {
                        i.ozur_hedef.clamp(1, OZUR_EN_COK)
                    } else {
                        0
                    };
                    db.yasakla(
                        &i.kullanici,
                        &sebep,
                        i.gun.clamp(0, 3650),
                        &ben.id,
                        t,
                        ozur,
                        i.discord,
                    )
                    .map_err(hata_cevir)?;
                    yapilan.push(if i.gun > 0 {
                        format!("salondan {} gün uzaklaştırıldı", i.gun)
                    } else {
                        "salondan süresiz uzaklaştırıldı".into()
                    });
                    if ozur > 0 {
                        yapilan.push(format!("{ozur} kez özür dileyince kalkacak"));
                    }
                } else if i.masa && db.masadan_cikar(&i.kullanici, t).map_err(hata_cevir)? {
                    yapilan.push("masadan kaldırıldı".into());
                }
                if i.sifirla {
                    db.altin_duzelt(&i.kullanici, 0).map_err(hata_cevir)?;
                    yapilan.push("altını sıfırlandı".into());
                }
            }
            "kaldir" => {
                db.0.execute(
                    "DELETE FROM salon_yasak WHERE kullanici = ?1",
                    [&i.kullanici],
                )
                .map_err(|e| hata_cevir(e.into()))?;
                yapilan.push("uzaklaştırması kaldırıldı".into());
            }
            "altin" => {
                if !(0..=1_000_000_000).contains(&i.miktar) {
                    return Err(hata(StatusCode::BAD_REQUEST, "Geçersiz miktar"));
                }
                db.altin_duzelt(&i.kullanici, i.miktar)
                    .map_err(hata_cevir)?;
                yapilan.push(format!("altını {} yapıldı", i.miktar));
            }
            _ => return Err(hata(StatusCode::BAD_REQUEST, "Geçersiz işlem")),
        }
    }
    // Discord sunucusundan yasak / yasağı kaldırma: GMID botu (açıksa) yapar.
    let mut uyari: Option<String> = None;
    if i.discord && matches!(i.eylem.as_str(), "uygula" | "kaldir") {
        let yasakla = i.eylem == "uygula";
        let (k, sb, ad) = (i.kullanici.clone(), sebep.clone(), ben.ad.clone());
        match tokio::task::spawn_blocking(move || crate::bot::discord_yasak(&k, &sb, yasakla, &ad))
            .await
            .unwrap_or_else(|e| Err(e.to_string()))
        {
            Ok(n) => yapilan.push(if yasakla {
                format!("{n} Discord sunucusundan yasaklandı")
            } else {
                format!("{n} Discord sunucusunda yasağı kaldırıldı")
            }),
            Err(e) => uyari = Some(format!("Discord: {e}")),
        }
    }
    eprintln!(
        "Salon yönetimi: {} → {}: {} ({sebep})",
        ben.ad,
        i.kullanici,
        yapilan.join(", ")
    );
    let mut v = s.db().yonetim_ozet(t).map_err(hata_cevir)?;
    v["yapilan"] = json!(yapilan);
    v["uyari"] = json!(uyari);
    Ok(Json(v))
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

    /// Kasa kayırılmıyor mu: gerçek karıştırıcıyla binlerce el oynanır. Kitaba göre oynayan bahsinin %99'unu geri
    /// alır; ellerin yarısına yakınını yine de krupiye kazanır (oyuncu önce battığı için).
    #[test]
    fn blackjack_adil() {
        let n: usize = std::env::var("BJ_EL")
            .ok()
            .and_then(|x| x.parse().ok())
            .unwrap_or(30_000);
        let (mut yatan, mut donen) = (0i64, 0i64);
        let (mut kazanc, mut esit, mut kayip) = (0usize, 0usize, 0usize);
        let mut ilk = [0usize; 52];
        for _ in 0..n {
            let mut el = El::yeni(karisik_deste(), 100);
            ilk[el.kurpiyer[0] as usize] += 1;
            while el.sonuc.is_none() {
                match el.oneri() {
                    "ikiye" => el.ikiye(),
                    "dur" => el.dur(),
                    _ => el.kart(),
                }
            }
            yatan += el.bahis;
            donen += el.odeme;
            match el.odeme.cmp(&el.bahis) {
                std::cmp::Ordering::Greater => kazanc += 1,
                std::cmp::Ordering::Equal => esit += 1,
                std::cmp::Ordering::Less => kayip += 1,
            }
        }
        let yuzde = |x: usize| x as f64 * 100.0 / n as f64;
        let oran = donen as f64 / yatan as f64;
        println!(
            "{n} el: kazanç %{:.2}, berabere %{:.2}, kayıp %{:.2}, geri dönüş %{:.2}",
            yuzde(kazanc),
            yuzde(esit),
            yuzde(kayip),
            oran * 100.0
        );
        assert!((0.965..1.02).contains(&oran), "{oran}");
        assert!((41.0..46.0).contains(&yuzde(kazanc)), "{kazanc}");
        assert!((46.0..51.0).contains(&yuzde(kayip)), "{kayip}");
        // Deste düzgün karışıyor: krupiyenin açık kartında 52 kartın her biri eşit sıklıkta.
        let bek = n as f64 / 52.0;
        let ki: f64 = ilk.iter().map(|&x| (x as f64 - bek).powi(2) / bek).sum();
        assert!(ki < 110.0, "{ki}");
    }

    #[test]
    fn slot_odeme_ve_oran() {
        assert_eq!(slot_odemesi(100, [0, 0, 0]), 5000);
        assert_eq!(slot_odemesi(100, [5, 5, 5]), 300);
        assert_eq!(slot_odemesi(100, [2, 4, 2]), 150);
        assert_eq!(slot_odemesi(100, [0, 1, 2]), 0);
        // Tüm 21³ olasılık: oyuncuya dönüş %90-96 arası.
        let (mut top, mut n) = (0i64, 0i64);
        for a in 0..21 {
            for b in 0..21 {
                for c in 0..21 {
                    top += slot_odemesi(1000, [slot_makara(a), slot_makara(b), slot_makara(c)]);
                    n += 1000;
                }
            }
        }
        let oran = top as f64 / n as f64;
        assert!((0.90..0.96).contains(&oran), "{oran}");
        let d = db();
        let a = d.altin("u").unwrap();
        let (o, b) = d.slot("u", 100, [0, 1, 2]).unwrap();
        assert_eq!((o, b), (0, a - 100));
        let (o, b2) = d.slot("u", 100, [1, 1, 1]).unwrap();
        assert_eq!((o, b2), (2000, b + 1900));
    }

    #[test]
    fn oduller_ve_yazitura() {
        let d = db();
        assert_eq!(d.altin("u").unwrap(), 1_000);
        // Yılbaşı hediyesi: günü değilse yok; gününde bir kez, yıl kadar.
        assert!(d.odul_al("u", "yilbasi", 10 * GUN).is_err());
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
        let gece = 1_798_750_800_000; // 2027-01-01 00:00 TR
        assert_eq!(d.odul_al("u", "yilbasi", gece).unwrap().0, 2027);
        assert!(d.odul_al("u", "yilbasi", gece + 1).is_err());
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

    #[test]
    fn ozur_ile_kalkar() {
        let d = db();
        let t = 1_000_000;
        assert!(d.ozur_ekle("u", 5, t).is_err());
        d.yasakla("u", "Küfür", 0, "y", t, 10, true).unwrap();
        // İlk bildirimde en çok 3; ardından süreye sığan kadar (0,8 sn'de bir).
        assert_eq!(d.ozur_ekle("u", 20, t).unwrap(), (3, 10, None));
        assert_eq!(d.ozur_ekle("u", 20, t + 100).unwrap(), (3, 10, None));
        assert_eq!(d.ozur_ekle("u", 2, t + 4_000).unwrap(), (5, 10, None));
        assert_eq!(
            d.yasak_ayrinti("u", t + 4_000).unwrap().unwrap()["ozur_sayi"],
            5
        );
        assert_eq!(
            d.ozur_ekle("u", 20, t + 60_000).unwrap(),
            (10, 10, Some(true))
        );
        assert!(d.yasak("u", t + 60_000).unwrap().is_none());
        // Özürsüz yasak özürle kalkmaz.
        d.yasakla("u", "Hile", 0, "y", t, 0, false).unwrap();
        assert!(d.ozur_ekle("u", 1, t + 70_000).is_err());
        assert!(d.yasak("u", t + 70_000).unwrap().is_some());
    }

    #[test]
    fn duello_altini_tasir() {
        let d = db();
        d.0.execute(
            "INSERT INTO kullanicilar (id, ad, ilk, son) VALUES ('v', 'Veli', 0, 0)",
            [],
        )
        .unwrap();
        let (u, v) = (d.altin("u").unwrap(), d.altin("v").unwrap());
        assert_eq!(
            d.duello("u", "v", 100, [[6, 5], [1, 2]]).unwrap(),
            (u + 100, v - 100)
        );
        // Kaybedenin altını yetmezse kimsenin kasası değişmez.
        d.altin_duzelt("v", 50).unwrap();
        assert_eq!(
            d.duello("u", "v", 100, [[6, 5], [1, 2]]),
            Err(Hata::Yetersiz)
        );
        assert_eq!(d.altin("u").unwrap(), u + 100);
        assert_eq!(d.altin("v").unwrap(), 50);
        // Kasası olmayan (uygulamaya hiç girmemiş) kişi: kazanan taraf yazılamazsa kayıp da geri alınır.
        assert!(matches!(
            d.duello("yok", "u", 100, [[6, 5], [1, 2]]),
            Err(Hata::Db(_))
        ));
        assert_eq!(d.altin("u").unwrap(), u + 100);
        assert!(d.duello("u", "u", 100, [[6, 5], [1, 2]]).is_err());
    }

    #[test]
    fn yasak_ve_poker_masasi() {
        let d = db();
        d.0.execute(
            "INSERT INTO kullanicilar (id, ad, ilk, son) VALUES ('v', 'Veli', 0, 0)",
            [],
        )
        .unwrap();
        let ali = Kullanici {
            id: "u".into(),
            ad: "Ali".into(),
            avatar: None,
        };
        let veli = Kullanici {
            id: "v".into(),
            ad: "Veli".into(),
            avatar: None,
        };
        assert!(matches!(
            d.masa_ac(&ali, 7, 1000, true),
            Err(Hata::Gecersiz(_))
        ));
        let id = d.masa_ac(&ali, 5, 1000, true).unwrap();
        assert_eq!(d.altin("u").unwrap(), 0);
        assert!(matches!(
            d.masa_ac(&ali, 5, 500, true),
            Err(Hata::Gecersiz(_))
        ));
        d.masa_hamle(id, &veli, "otur", 600).unwrap();
        assert_eq!(d.altin("v").unwrap(), 400);
        assert!(matches!(
            d.masa_hamle(id, &veli, "basla", 0),
            Err(Hata::Gecersiz(_))
        ));
        let m = d.masa_hamle(id, &ali, "basla", 0).unwrap().unwrap();
        assert_eq!(m.asama, 0);
        assert_eq!(d.masalar().unwrap().len(), 1);
        // İpuçları: açıkken oturana gider; masa sahibi el arasında kapatınca kimseye gitmez, listede yazar.
        let ipucu = |m: &Masa| m.gorunum(m.koltugu("v"), simdi(), &mut Rng::yeni());
        assert!(ipucu(&m)["ipucu"].is_object());
        assert!(matches!(
            d.masa_hamle(id, &ali, "ipucu", 0),
            Err(Hata::Gecersiz(_))
        ));
        let mut kapali = m;
        kapali.ipucusuz = true;
        assert!(ipucu(&kapali)["ipucu"].is_null());
        assert_eq!(ipucu(&kapali)["ipucu_acik"], json!(false));
        assert_eq!(d.masalar().unwrap()[0]["ipucu"], json!(true));
        // Veli hile yaptı: uzaklaştırılır, masadan kalkar, fişi döner (el sürdüğü için koyduğu kör gider).
        d.yasakla("v", "Hile", 7, "u", simdi(), 0, false).unwrap();
        assert!(d.yasak("v", simdi()).unwrap().is_some());
        assert!(d.yasak("v", simdi() + 8 * GUN).unwrap().is_none());
        assert!(d.oturdugu("v").unwrap().is_none());
        let veli_altin = d.altin("v").unwrap();
        assert!((990..=1000).contains(&veli_altin), "{veli_altin}");
        // Ali kalkınca masa silinir; toplam altın korunur.
        d.masa_hamle(id, &ali, "kalk", 0).unwrap();
        assert_eq!(d.altin("u").unwrap() + veli_altin, 2000);
        assert!(d.masalar().unwrap().is_empty());
        assert_eq!(d.altin_duzelt("v", 50).unwrap(), 50);
    }
}
