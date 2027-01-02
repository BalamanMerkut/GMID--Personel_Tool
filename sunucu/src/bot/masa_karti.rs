// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Altın Salonu masasını Discord'da duyurma. Masada oturan "Discord'da duyur"a basınca `#oyuncu-ara` kanalına
//! koltukları gösteren bir kart düşer (masa başına tek kart, kendiliğinden atılmaz). "Masaya otur"a basanın açık
//! GMID Tool'u doğruca masaya gider (bağlantı ve adres gösterilmez); kapalıysa açılıp bağlanınca gider.
//! Biri oturunca ya da kalkınca kart güncellenir; masa dolunca soluklaşır ve 10 dakika sonra, masa kapanınca hemen silinir.

use super::{lfg, lobi, Bot, BOT};
use crate::db::{simdi, Db};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

const ARALIK: Duration = Duration::from_secs(10);
const DOLU_MS: i64 = 10 * 60_000;
/// GMID Tool'u kapalıyken basan kişi bu süre içinde açarsa masaya gider.
const BEKLE_MS: i64 = 10 * 60_000;
const DUGME: &str = "masa:git:";
const RESIM: &str = "masa.png";

pub const TABLO: &str = "CREATE TABLE IF NOT EXISTS bot_masa_karti (
    oyun TEXT NOT NULL, masa INTEGER NOT NULL, kanal TEXT NOT NULL, mesaj TEXT NOT NULL,
    ozet TEXT NOT NULL, dolu INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (oyun, masa));";

/// Kart işlemleri birbirine karışmasın (duyurma, zamanlayıcı).
static KILIT: Mutex<()> = Mutex::new(());

fn oyun_adi(oyun: &str) -> &'static str {
    match oyun {
        "okey" => "Okey",
        "okey101" => "101 Okey",
        "bjmasa" => "Blackjack",
        "kazik" => "Dost Kazığı",
        "satranc" => "Satranç",
        "dama" => "Dama",
        "tavla" => "Tavla",
        "rulet" => "Rulet",
        "emlak" => "Malikâne Emlak",
        _ => "Poker",
    }
}

/// Şimdi oturulabilir mi (uygulamadaki `masaAcik` ile aynı kural).
fn acik_mi(m: &Value) -> bool {
    let oyun = m["oyun"].as_str().unwrap_or("");
    let botlu = matches!(
        oyun,
        "okey" | "okey101" | "tavla" | "kazik" | "satranc" | "dama"
    );
    if m["oynaniyor"] == true && !matches!(oyun, "rulet" | "bjmasa" | "poker") {
        return false;
    }
    m["koltuklar"]
        .as_array()
        .is_some_and(|k| k.iter().any(|k| k.is_null() || (botlu && k["bot"] == true)))
}

/// Düğmedeki masa: ("tavla", 5).
fn dugme(d: &Value) -> Option<(&str, i64)> {
    let (oyun, id) = d["data"]["custom_id"]
        .as_str()?
        .strip_prefix(DUGME)?
        .split_once('-')?;
    Some((oyun, id.parse().ok()?))
}

pub fn dugme_mi(d: &Value) -> bool {
    dugme(d).is_some()
}

/// Addaki işaretler Discord'da biçim olmasın.
fn duz(ad: &str) -> String {
    ad.chars()
        .flat_map(|c| {
            let kac = matches!(c, '*' | '_' | '~' | '`' | '|' | '\\' | '[' | '<' | '@');
            kac.then_some('\\').into_iter().chain([c])
        })
        .collect()
}

/// Kartın değişip değişmediği buradan anlaşılır.
fn ozet(m: &Value) -> String {
    let k: Vec<&str> = m["koltuklar"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|k| k["ad"].as_str().unwrap_or("-"))
        .collect();
    format!("{}|{}|{}", acik_mi(m), m["alt"], k.join("|"))
}

fn kart(m: &Value) -> Value {
    let oyun = m["oyun"].as_str().unwrap_or("");
    let ad = oyun_adi(oyun);
    let acik = acik_mi(m);
    let sahip = duz(m["sahip"].as_str().unwrap_or("Bir dost"));
    let alt = m["alt"].as_str().unwrap_or("");
    let mut v = json!({
        "embeds": [{
            "color": if acik { 0xE3C270 } else { 0x6B7280 },
            "title": if acik { format!("🎲 {ad} masasında yer var") } else { format!("🎲 {ad} masası doldu") },
            "description": if acik {
                format!("**{sahip}** sizi masaya bekliyor, efendim.\n{alt}")
            } else {
                format!("**{sahip}** ve dostları oynuyor. Yer açılırsa kart yeniden canlanır.")
            },
            "image": { "url": format!("attachment://{RESIM}") },
        }],
        "attachments": [{ "id": 0, "filename": RESIM }],
        "allowed_mentions": { "parse": [] },
        "components": [],
    });
    if acik {
        v["components"] = json!([{ "type": 1, "components": [
            { "type": 2, "style": 3, "label": "Masaya otur", "emoji": { "name": "🪑" }, "custom_id": format!("{DUGME}{oyun}-{}", m["id"]) },
            { "type": 2, "style": 5, "label": "GMID Tool'u indir", "url": crate::sayfa::KURULUM },
        ] }]);
    }
    v
}

struct Kayit {
    oyun: String,
    masa: i64,
    kanal: String,
    mesaj: String,
    ozet: String,
    /// Dolduğu an (0: yer var).
    dolu: i64,
}

impl Db {
    fn masa_kartlari(&self) -> Vec<Kayit> {
        let Ok(mut q) = self
            .0
            .prepare("SELECT oyun, masa, kanal, mesaj, ozet, dolu FROM bot_masa_karti")
        else {
            return Vec::new();
        };
        let l = q.query_map([], |r| {
            Ok(Kayit {
                oyun: r.get(0)?,
                masa: r.get(1)?,
                kanal: r.get(2)?,
                mesaj: r.get(3)?,
                ozet: r.get(4)?,
                dolu: r.get(5)?,
            })
        });
        l.map(|l| l.flatten().collect()).unwrap_or_default()
    }

    fn masa_karti_yaz(&self, k: &Kayit) {
        let r = self.0.execute(
            "INSERT OR REPLACE INTO bot_masa_karti (oyun, masa, kanal, mesaj, ozet, dolu) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![k.oyun, k.masa, k.kanal, k.mesaj, k.ozet, k.dolu],
        );
        if let Err(e) = r {
            eprintln!("[bot] Masa kartı kaydedilemedi: {e}");
        }
    }

    fn masa_karti_sil(&self, k: &Kayit) {
        let _ = self.0.execute(
            "DELETE FROM bot_masa_karti WHERE oyun = ?1 AND masa = ?2",
            rusqlite::params![k.oyun, k.masa],
        );
    }
}

/// Karta ne yapılacağı.
#[derive(Debug, PartialEq)]
enum Yapilacak {
    Dursun,
    Yenile { dolu: i64 },
    Sil,
}

fn karar(k: &Kayit, m: Option<&Value>, t: i64) -> Yapilacak {
    let Some(m) = m else { return Yapilacak::Sil };
    let acik = acik_mi(m);
    if !acik && k.dolu > 0 && t - k.dolu >= DOLU_MS {
        return Yapilacak::Sil;
    }
    if ozet(m) == k.ozet {
        return Yapilacak::Dursun;
    }
    let dolu = match (acik, k.dolu) {
        (true, _) => 0,
        (false, 0) => t,
        (false, d) => d,
    };
    Yapilacak::Yenile { dolu }
}

/// Duyurulabilir mi, zaten duyurulmuş mu.
pub fn hal(db: &Db, oyun: &str, id: i64) -> (bool, bool) {
    let var = db
        .masa_kartlari()
        .iter()
        .any(|k| k.oyun == oyun && k.masa == id);
    (BOT.get().is_some_and(|b| b.masa_kanali().is_some()), var)
}

/// Masayı Discord'da duyurur (Discord'a istek atar; `spawn_blocking` içinde çağrılır).
pub fn duyur(oyun: &str, id: i64) -> Result<(), &'static str> {
    BOT.get()
        .ok_or("Discord botu bu sunucuda açık değil")?
        .masa_duyur(oyun, id)
}

impl Bot {
    /// Kartın düşeceği (sunucu, kanal).
    fn masa_kanali(&self) -> Option<(String, String)> {
        let d = self.durum();
        let mut l: Vec<&String> = d.kanallar.values().map(|k| &k.sunucu).collect();
        l.sort();
        l.dedup();
        l.into_iter()
            .find_map(|g| d.lfg_kanali(g).map(|k| (g.clone(), k)))
    }

    fn masa_resmi(&self, m: &Value) -> Vec<u8> {
        let koltuklar: Vec<Option<lobi::Kisi>> = m["koltuklar"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|k| {
                let ad = k["ad"].as_str()?.to_string();
                let id = k["kullanici"].as_str();
                Some(lobi::Kisi {
                    resim: id.and_then(|id| self.kisi(id).1),
                    id: id.unwrap_or(&ad).to_string(),
                    ad,
                })
            })
            .collect();
        let dolu = koltuklar.iter().flatten().count();
        lobi::ciz(
            oyun_adi(m["oyun"].as_str().unwrap_or("")),
            &format!("{dolu} / {}", koltuklar.len()),
            &koltuklar,
            !acik_mi(m),
        )
    }

    fn masa_duyur(&self, oyun: &str, id: i64) -> Result<(), &'static str> {
        let (sunucu, kanal) = self
            .masa_kanali()
            .ok_or("Discord'da oyuncu arama kanalı yok")?;
        let _k = KILIT.lock().unwrap_or_else(|e| e.into_inner());
        let m = {
            let db = self.s.db();
            if db
                .masa_kartlari()
                .iter()
                .any(|k| k.oyun == oyun && k.masa == id)
            {
                return Err("Bu masa zaten Discord'da duyuruldu");
            }
            masa_bul(&db, oyun, id).ok_or("Masa bulunamadı")?
        };
        if !acik_mi(&m) {
            return Err("Masada boş yer yok");
        }
        let png = self.masa_resmi(&m);
        let v = self
            .rest
            .iste_dosya(
                "POST",
                &format!("/channels/{kanal}/messages"),
                &kart(&m),
                RESIM,
                &png,
            )
            .map_err(|e| {
                eprintln!("[bot] Masa duyurulamadı: {e}");
                "Discord'a yazılamadı, biraz sonra yeniden dene"
            })?;
        self.s.db().masa_karti_yaz(&Kayit {
            oyun: oyun.into(),
            masa: id,
            kanal,
            mesaj: v["id"].as_str().unwrap_or("").into(),
            ozet: ozet(&m),
            dolu: 0,
        });
        // Oyuncu arama paneli kanalın en altında kalsın.
        self.lfg_paneli(&sunucu, true);
        Ok(())
    }

    /// Duyurulmuş masaların kartlarını masanın hâline getirir.
    fn masa_kartlarini_isle(&self) {
        let _k = KILIT.lock().unwrap_or_else(|e| e.into_inner());
        let (kartlar, masalar) = {
            let db = self.s.db();
            let k = db.masa_kartlari();
            if k.is_empty() {
                return;
            }
            let Ok(m) = db.butun_masalar() else { return };
            (k, m)
        };
        for mut k in kartlar {
            let m = masalar
                .iter()
                .find(|m| m["oyun"] == k.oyun.as_str() && m["id"] == k.masa);
            let yol = format!("/channels/{}/messages/{}", k.kanal, k.mesaj);
            match (karar(&k, m, simdi()), m) {
                (Yapilacak::Yenile { dolu }, Some(m)) => {
                    let png = self.masa_resmi(m);
                    match self.rest.iste_dosya("PATCH", &yol, &kart(m), RESIM, &png) {
                        Ok(_) => {
                            k.ozet = ozet(m);
                            k.dolu = dolu;
                            self.s.db().masa_karti_yaz(&k);
                        }
                        // Kartı biri elle silmiş.
                        Err(e) if e.starts_with("HTTP 404") => self.s.db().masa_karti_sil(&k),
                        Err(e) => eprintln!("[bot] Masa kartı güncellenemedi: {e}"),
                    }
                }
                (Yapilacak::Sil, _) => match self.rest.iste("DELETE", &yol, None) {
                    Err(e) if !e.starts_with("HTTP 404") => {
                        eprintln!("[bot] Masa kartı silinemedi: {e}");
                    }
                    _ => self.s.db().masa_karti_sil(&k),
                },
                _ => {}
            }
        }
    }

    /// "Masaya otur": basanın GMID Tool'u masaya gider, yanıtı yalnız o görür.
    pub(super) fn masa_dugmesi(&self, d: &Value) {
        let (Some(id), Some(token), Some((oyun, no))) =
            (d["id"].as_str(), d["token"].as_str(), dugme(d))
        else {
            return;
        };
        let m = masa_bul(&self.s.db(), oyun, no);
        let govde = match m {
            None => lfg::gizli("Bu masa kapandı, efendim."),
            Some(m) if !acik_mi(&m) => lfg::gizli("Masa az önce doldu, efendim."),
            Some(_) => match d["member"]["user"]["id"].as_str() {
                Some(kisi) => lfg::gizli(self.masaya_gotur(kisi, oyun, no)),
                None => return,
            },
        };
        let yol = format!("/interactions/{id}/{token}/callback");
        if let Err(e) = self.rest.iste("POST", &yol, Some(&govde)) {
            eprintln!("[bot] Masa yanıtı gönderilemedi: {e}");
        }
    }

    fn masaya_gotur(&self, kisi: &str, oyun: &str, no: i64) -> &'static str {
        if self.s.durum.kisi(kisi).is_some() {
            self.s.durum.kisiye(kisi, &masaya(oyun, no));
            return "Masanız GMID Tool'da açıldı, efendim.";
        }
        beklet(kisi, oyun, no, simdi());
        "GMID Tool'u açın, efendim; Discord ile girince doğruca masaya gidersiniz."
    }
}

/// Uygulamaya giden "bu masaya git" iletisi.
fn masaya(oyun: &str, no: i64) -> Value {
    json!({ "tip": "masaya", "oyun": oyun, "masa": no })
}

/// Kişi → (gidilecek masanın iletisi, düğmeye bastığı an).
type Bekleyenler = Mutex<HashMap<String, (Value, i64)>>;

fn bekleyenler() -> &'static Bekleyenler {
    static B: OnceLock<Bekleyenler> = OnceLock::new();
    B.get_or_init(Default::default)
}

fn beklet(kisi: &str, oyun: &str, no: i64, t: i64) {
    let mut b = bekleyenler().lock().unwrap_or_else(|e| e.into_inner());
    b.retain(|_, (_, z)| t - *z < BEKLE_MS);
    b.insert(kisi.to_string(), (masaya(oyun, no), t));
}

/// Az önce Discord'da "Masaya otur"a basan kişi bağlandı: gideceği masa (bir kez verilir).
pub fn bekleyen(kisi: &str, t: i64) -> Option<Value> {
    let mut b = bekleyenler().lock().unwrap_or_else(|e| e.into_inner());
    let (v, z) = b.remove(kisi)?;
    (t - z < BEKLE_MS).then_some(v)
}

fn masa_bul(db: &Db, oyun: &str, id: i64) -> Option<Value> {
    db.butun_masalar()
        .ok()?
        .into_iter()
        .find(|m| m["oyun"] == oyun && m["id"] == id)
}

pub(super) fn zamanla(bot: Arc<Bot>) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(ARALIK).await;
            let b = bot.clone();
            let _ = tokio::task::spawn_blocking(move || b.masa_kartlarini_isle()).await;
        }
    });
}

#[cfg(test)]
mod testler {
    use super::*;

    fn masa(oyun: &str, oynaniyor: bool, koltuklar: Value) -> Value {
        json!({ "oyun": oyun, "id": 5, "sahip": "Mer*kut", "alt": "3'e kadar", "oynaniyor": oynaniyor, "koltuklar": koltuklar })
    }

    #[test]
    fn acik_kurali() {
        let dolu = json!({ "ad": "A", "kullanici": "1", "bot": false });
        let bot = json!({ "ad": "Hayri", "bot": true });
        assert!(acik_mi(&masa("tavla", false, json!([dolu, null]))));
        assert!(acik_mi(&masa("tavla", false, json!([dolu, bot]))));
        assert!(!acik_mi(&masa("tavla", true, json!([dolu, bot]))));
        assert!(!acik_mi(&masa("emlak", false, json!([dolu, bot]))));
        assert!(acik_mi(&masa("rulet", true, json!([dolu, null]))));
        assert!(!acik_mi(&masa("okey", false, json!([dolu, dolu]))));
    }

    #[test]
    fn kart_ve_dugme() {
        let m = masa("tavla", false, json!([{ "ad": "Merkut" }, null]));
        let k = kart(&m);
        let d =
            json!({ "data": { "custom_id": k["components"][0]["components"][0]["custom_id"] } });
        assert_eq!(dugme(&d), Some(("tavla", 5)));
        assert!(!dugme_mi(&json!({ "data": { "custom_id": "davet:al" } })));
        assert!(k["embeds"][0]["description"]
            .as_str()
            .unwrap()
            .contains("Mer\\*kut"));
        let dolu = kart(&masa("tavla", true, json!([{ "ad": "A" }, { "ad": "B" }])));
        assert_eq!(dolu["components"], json!([]));
    }

    #[test]
    fn bekleyen_masa_bir_kez_verilir() {
        beklet("masa-bekler", "tavla", 5, 0);
        assert_eq!(bekleyen("masa-bekler", 1), Some(masaya("tavla", 5)));
        assert_eq!(bekleyen("masa-bekler", 2), None);
        beklet("masa-bekler", "okey", 7, 0);
        assert_eq!(bekleyen("masa-bekler", BEKLE_MS), None);
    }

    #[test]
    fn kart_masayi_izler() {
        let bos = masa("tavla", false, json!([{ "ad": "A" }, null]));
        let dolu = masa("tavla", true, json!([{ "ad": "A" }, { "ad": "B" }]));
        let mut k = Kayit {
            oyun: "tavla".into(),
            masa: 5,
            kanal: "k".into(),
            mesaj: "m".into(),
            ozet: ozet(&bos),
            dolu: 0,
        };
        assert_eq!(karar(&k, Some(&bos), 100), Yapilacak::Dursun);
        assert_eq!(karar(&k, Some(&dolu), 100), Yapilacak::Yenile { dolu: 100 });
        k.ozet = ozet(&dolu);
        k.dolu = 100;
        assert_eq!(karar(&k, Some(&dolu), 200), Yapilacak::Dursun);
        assert_eq!(karar(&k, Some(&bos), 200), Yapilacak::Yenile { dolu: 0 });
        assert_eq!(karar(&k, Some(&dolu), 100 + DOLU_MS), Yapilacak::Sil);
        assert_eq!(karar(&k, None, 200), Yapilacak::Sil);
    }

    #[test]
    fn kayit_saklanir() {
        let db = Db::bellekte();
        db.0.execute_batch(TABLO).unwrap();
        let k = Kayit {
            oyun: "okey".into(),
            masa: 3,
            kanal: "k".into(),
            mesaj: "m".into(),
            ozet: "o".into(),
            dolu: 0,
        };
        db.masa_karti_yaz(&k);
        assert!(hal(&db, "okey", 3).1);
        assert!(!hal(&db, "tavla", 3).1);
        db.masa_karti_sil(&k);
        assert!(db.masa_kartlari().is_empty());
    }
}
