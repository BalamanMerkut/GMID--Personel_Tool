// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! `/anket`: Simple Poll benzeri düğmeli anket. Her seçenekte dolan çubuk, yüzde ve oy sayısı; oy verildikçe
//! mesaj yerinde güncellenir (WhatsApp anketindeki gibi oy verenler de görünür, gizli oyda görünmez).
//!
//! - Tek seçim: başka seçeneğe basınca oy oraya geçer, aynı seçeneğe yeniden basınca oy geri alınır.
//! - Çoklu seçim: her düğme aç/kapa.
//! - Süre verilirse süre dolunca kendiliğinden kapanır (dakikada bir bakılır); "Kapat" yalnız anketi açana
//!   ve mesaj yönetme yetkisi olanlara açıktır. Kapanınca kazanan 🏆 ile işaretlenir, düğmeler kalkar.

use super::lfg::gizli;
use super::{kalici_hata, kayit, Bot};
use serde_json::{json, Value};

pub const TABLO: &str = "CREATE TABLE IF NOT EXISTS bot_anket (
   id TEXT PRIMARY KEY, sunucu TEXT NOT NULL, kanal TEXT NOT NULL, mesaj TEXT NOT NULL DEFAULT '',
   sahip TEXT NOT NULL, sahip_ad TEXT NOT NULL, sahip_resim TEXT, soru TEXT NOT NULL, secenekler TEXT NOT NULL,
   coklu INTEGER NOT NULL, gizli INTEGER NOT NULL, bitis INTEGER NOT NULL, kapali INTEGER NOT NULL DEFAULT 0);
 CREATE TABLE IF NOT EXISTS bot_anket_oy (
   anket TEXT NOT NULL, kullanici TEXT NOT NULL, secim INTEGER NOT NULL, PRIMARY KEY (anket, kullanici, secim));
";

const HARFLER: [&str; 10] = ["🇦", "🇧", "🇨", "🇩", "🇪", "🇫", "🇬", "🇭", "🇮", "🇯"];

pub fn komut() -> Value {
    json!({
        "name": "anket",
        "type": 1,
        "description": "Düğmeli anket aç (çubuklar oy geldikçe dolar)",
        "contexts": [0],
        "options": [
            { "type": 3, "name": "soru", "description": "Ne soruyorsunuz?", "required": true, "max_length": 250 },
            { "type": 3, "name": "seçenekler", "description": "Noktalı virgülle ayırın: Pizza; Döner; Lahmacun (boşsa Evet; Hayır)", "required": false, "max_length": 900 },
            { "type": 5, "name": "çoklu", "description": "Birden çok seçenek seçilebilsin", "required": false },
            { "type": 5, "name": "gizli", "description": "Kimin neye oy verdiği görünmesin", "required": false },
            { "type": 4, "name": "süre", "description": "Kendiliğinden kapanma", "required": false, "choices": [
                { "name": "10 dakika", "value": 10 }, { "name": "1 saat", "value": 60 },
                { "name": "6 saat", "value": 360 }, { "name": "1 gün", "value": 1440 },
                { "name": "3 gün", "value": 4320 }, { "name": "1 hafta", "value": 10080 },
            ]},
        ],
    })
}

/// "Pizza; Döner" → ["Pizza", "Döner"]. `;` ya da `|` yoksa virgül. En çok 10, tekrarsız.
pub fn secenekler(s: &str) -> Vec<String> {
    let ayrac = if s.contains(';') || s.contains('|') {
        &[';', '|'][..]
    } else {
        &[','][..]
    };
    let mut v: Vec<String> = Vec::new();
    for p in s.split(ayrac) {
        let p: String = p.trim().chars().take(80).collect();
        if !p.is_empty() && !v.iter().any(|x| x.to_lowercase() == p.to_lowercase()) {
            v.push(p);
        }
    }
    if v.len() < 2 {
        v = vec!["Evet".into(), "Hayır".into()];
    }
    v.truncate(10);
    v
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Anket {
    pub id: String,
    pub sahip_ad: String,
    pub sahip_resim: Option<String>,
    pub soru: String,
    pub secenekler: Vec<String>,
    pub coklu: bool,
    pub gizli: bool,
    pub bitis: i64,
    pub kapali: bool,
}

fn cubuk(oran: f64) -> String {
    let dolu = (oran * 12.0).round() as usize;
    "▰".repeat(dolu) + &"▱".repeat(12 - dolu.min(12))
}

/// Anket mesajı. `oylar`: (kullanıcı, seçenek).
pub fn govde(a: &Anket, oylar: &[(String, usize)]) -> Value {
    let mut kisiler: Vec<&str> = oylar.iter().map(|(k, _)| k.as_str()).collect();
    kisiler.sort();
    kisiler.dedup();
    let kisi = kisiler.len();
    let sayilar: Vec<usize> = (0..a.secenekler.len())
        .map(|i| oylar.iter().filter(|(_, s)| *s == i).count())
        .collect();
    let en = sayilar.iter().copied().max().unwrap_or(0);
    let mut satirlar = Vec::new();
    for (i, ad) in a.secenekler.iter().enumerate() {
        let n = sayilar[i];
        let oran = if kisi == 0 {
            0.0
        } else {
            n as f64 / kisi as f64
        };
        let kupa = if a.kapali && n > 0 && n == en {
            "  🏆"
        } else {
            ""
        };
        satirlar.push(format!("{} **{}**{kupa}", HARFLER[i], ad));
        let mut alt = format!(
            "`{}` **%{}** · {n} oy",
            cubuk(oran),
            (oran * 100.0).round() as i64
        );
        if !a.gizli && n > 0 {
            let adlar: Vec<String> = oylar
                .iter()
                .filter(|(_, s)| *s == i)
                .take(5)
                .map(|(k, _)| format!("<@{k}>"))
                .collect();
            alt += &format!(" · {}", adlar.join(" "));
            if n > 5 {
                alt += &format!(" +{}", n - 5);
            }
        }
        satirlar.push(alt);
        satirlar.push(String::new());
    }
    let mut alt = vec![format!("{kisi} kişi oy verdi")];
    alt.push(
        if a.coklu {
            "Çoklu seçim"
        } else {
            "Tek seçim"
        }
        .into(),
    );
    if a.gizli {
        alt.push("Gizli oy".into());
    }
    if a.kapali {
        alt.push("Anket kapandı".into());
    } else if a.bitis > 0 {
        alt.push("Bitiş".into());
    }
    let mut e = json!({
        "color": super::oda::RENK,
        "title": format!("📊 {}", a.soru),
        "description": satirlar.join("\n").trim_end().to_string(),
        "footer": { "text": alt.join(" · ") },
    });
    if a.bitis > 0 && !a.kapali {
        e["timestamp"] = json!(kayit::iso(a.bitis));
    }
    let mut v = json!({ "embeds": [e], "allowed_mentions": { "parse": [] }, "components": [] });
    v = kayit::yazar(
        v,
        &format!("{} bir anket açtı", a.sahip_ad),
        a.sahip_resim.clone(),
    );
    if !a.kapali {
        let dugmeler: Vec<Value> = a
            .secenekler
            .iter()
            .enumerate()
            .map(|(i, ad)| {
                json!({ "type": 2, "style": 2, "label": ad, "emoji": { "name": HARFLER[i] },
                        "custom_id": format!("anket:{}:{i}", a.id) })
            })
            .collect();
        let mut satir: Vec<Value> = dugmeler
            .chunks(5)
            .map(|c| json!({ "type": 1, "components": c }))
            .collect();
        satir.push(json!({ "type": 1, "components": [
            { "type": 2, "style": 4, "label": "Kapat", "emoji": { "name": "🔒" }, "custom_id": format!("anket:{}:kapat", a.id) },
        ]}));
        v["components"] = json!(satir);
    }
    v
}

fn secenek_bul<'a>(d: &'a Value, ad: &str) -> Option<&'a Value> {
    d["data"]["options"]
        .as_array()?
        .iter()
        .find(|o| o["name"] == ad)
        .map(|o| &o["value"])
}

/// (anket, sahip, kanal, mesaj, oylar)
type Okunan = (Anket, String, String, String, Vec<(String, usize)>);

impl Bot {
    fn anket_oku(&self, id: &str) -> Option<Okunan> {
        let db = self.s.db();
        let (a, sahip, kanal, mesaj) = db
            .0
            .query_row(
                "SELECT sahip_ad, sahip_resim, soru, secenekler, coklu, gizli, bitis, kapali, sahip, kanal, mesaj
                 FROM bot_anket WHERE id = ?1",
                [id],
                |r| {
                    let sec: String = r.get(3)?;
                    Ok((
                        Anket {
                            id: id.to_string(),
                            sahip_ad: r.get(0)?,
                            sahip_resim: r.get(1)?,
                            soru: r.get(2)?,
                            secenekler: serde_json::from_str(&sec).unwrap_or_default(),
                            coklu: r.get::<_, i64>(4)? != 0,
                            gizli: r.get::<_, i64>(5)? != 0,
                            bitis: r.get(6)?,
                            kapali: r.get::<_, i64>(7)? != 0,
                        },
                        r.get::<_, String>(8)?,
                        r.get::<_, String>(9)?,
                        r.get::<_, String>(10)?,
                    ))
                },
            )
            .ok()?;
        let mut q = db
            .0
            .prepare("SELECT kullanici, secim FROM bot_anket_oy WHERE anket = ?1 ORDER BY rowid")
            .ok()?;
        let oylar = q
            .query_map([id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as usize))
            })
            .ok()?
            .filter_map(Result::ok)
            .collect();
        Some((a, sahip, kanal, mesaj, oylar))
    }

    /// `/anket` komutu ya da anket düğmesi.
    pub(super) fn anket(&self, d: &Value) {
        let (Some(id), Some(token)) = (d["id"].as_str(), d["token"].as_str()) else {
            return;
        };
        let cevap = if d["type"] == 2 {
            self.anket_ac(d)
        } else {
            self.anket_dugme(d)
        };
        let yol = format!("/interactions/{id}/{token}/callback");
        if let Err(e) = self.rest.iste("POST", &yol, Some(&cevap)) {
            eprintln!("[bot] Anket yanıtı verilemedi: {e}");
        }
    }

    fn anket_ac(&self, d: &Value) -> Value {
        let (Some(id), Some(g), Some(kanal)) = (
            d["id"].as_str(),
            d["guild_id"].as_str(),
            d["channel_id"].as_str(),
        ) else {
            return gizli("Anket yalnız sunucu kanallarında açılabilir, efendim.");
        };
        let u = &d["member"]["user"];
        let sure = secenek_bul(d, "süre").and_then(Value::as_i64).unwrap_or(0);
        let a = Anket {
            id: id.to_string(),
            sahip_ad: d["member"]["nick"]
                .as_str()
                .or(u["global_name"].as_str())
                .or(u["username"].as_str())
                .unwrap_or("Bir üye")
                .to_string(),
            sahip_resim: kayit::avatar(u),
            soru: secenek_bul(d, "soru")
                .and_then(Value::as_str)
                .unwrap_or("?")
                .to_string(),
            secenekler: secenekler(
                secenek_bul(d, "seçenekler")
                    .and_then(Value::as_str)
                    .unwrap_or(""),
            ),
            coklu: secenek_bul(d, "çoklu")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            gizli: secenek_bul(d, "gizli")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            bitis: if sure > 0 {
                crate::db::simdi() + sure * 60_000
            } else {
                0
            },
            kapali: false,
        };
        let mesaj = match self.rest.iste(
            "POST",
            &format!("/channels/{kanal}/messages"),
            Some(&govde(&a, &[])),
        ) {
            Ok(m) => m["id"].as_str().unwrap_or("").to_string(),
            Err(e) => {
                eprintln!("[bot] Anket gönderilemedi: {e}");
                return gizli("Bu kanala yazamadım, efendim (botun mesaj gönderme izni var mı?).");
            }
        };
        let r = self.s.db().0.execute(
            "INSERT INTO bot_anket (id, sunucu, kanal, mesaj, sahip, sahip_ad, sahip_resim, soru, secenekler, coklu, gizli, bitis)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            rusqlite::params![
                a.id, g, kanal, mesaj, u["id"].as_str().unwrap_or(""), a.sahip_ad, a.sahip_resim, a.soru,
                json!(a.secenekler).to_string(), a.coklu as i64, a.gizli as i64, a.bitis
            ],
        );
        if let Err(e) = r {
            eprintln!("[bot] Anket kaydedilemedi: {e}");
        }
        gizli("Anket açıldı, efendim. Oylar geldikçe çubuklar dolacak.")
    }

    fn anket_dugme(&self, d: &Value) -> Value {
        let cid = d["data"]["custom_id"].as_str().unwrap_or("");
        let mut p = cid.trim_start_matches("anket:").rsplitn(2, ':');
        let (Some(eylem), Some(aid)) = (p.next(), p.next()) else {
            return gizli("Bu anket bulunamadı, efendim.");
        };
        let kim = d["member"]["user"]["id"].as_str().unwrap_or("");
        let Some((a, sahip, _, _, _)) = self.anket_oku(aid) else {
            return gizli("Bu anket bulunamadı, efendim.");
        };
        if a.kapali {
            return gizli("Bu anket kapandı, efendim.");
        }
        {
            let db = self.s.db();
            if eylem == "kapat" {
                let izin: u64 = d["member"]["permissions"]
                    .as_str()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                if kim != sahip && izin & ((1 << 3) | (1 << 13)) == 0 {
                    return gizli("Anketi yalnız açan kişi ya da yetkililer kapatabilir, efendim.");
                }
                let _ =
                    db.0.execute("UPDATE bot_anket SET kapali = 1 WHERE id = ?1", [aid]);
            } else {
                let Some(i) = eylem
                    .parse::<usize>()
                    .ok()
                    .filter(|i| *i < a.secenekler.len())
                else {
                    return gizli("Bu seçenek bulunamadı, efendim.");
                };
                let vardi: bool = db
                    .0
                    .query_row(
                        "SELECT COUNT(*) FROM bot_anket_oy WHERE anket = ?1 AND kullanici = ?2 AND secim = ?3",
                        rusqlite::params![aid, kim, i as i64],
                        |r| r.get::<_, i64>(0),
                    )
                    .unwrap_or(0)
                    > 0;
                if vardi {
                    let _ = db.0.execute(
                        "DELETE FROM bot_anket_oy WHERE anket = ?1 AND kullanici = ?2 AND secim = ?3",
                        rusqlite::params![aid, kim, i as i64],
                    );
                } else {
                    if !a.coklu {
                        let _ = db.0.execute(
                            "DELETE FROM bot_anket_oy WHERE anket = ?1 AND kullanici = ?2",
                            rusqlite::params![aid, kim],
                        );
                    }
                    let _ = db.0.execute(
                        "INSERT OR IGNORE INTO bot_anket_oy (anket, kullanici, secim) VALUES (?1, ?2, ?3)",
                        rusqlite::params![aid, kim, i as i64],
                    );
                }
            }
        }
        match self.anket_oku(aid) {
            Some((a, _, _, _, oylar)) => json!({ "type": 7, "data": govde(&a, &oylar) }),
            None => gizli("Bu anket bulunamadı, efendim."),
        }
    }

    /// Süresi dolan anketleri kapatır (dakikada bir).
    pub(super) fn anket_suresi_dolan(&self) {
        let ids: Vec<String> = {
            let db = self.s.db();
            let Ok(mut q) = db
                .0
                .prepare("SELECT id FROM bot_anket WHERE kapali = 0 AND bitis > 0 AND bitis <= ?1")
            else {
                return;
            };
            q.query_map([crate::db::simdi()], |r| r.get(0))
                .map(|x| x.filter_map(Result::ok).collect())
                .unwrap_or_default()
        };
        for id in ids {
            let _ = self
                .s
                .db()
                .0
                .execute("UPDATE bot_anket SET kapali = 1 WHERE id = ?1", [&id]);
            if let Some((a, _, kanal, mesaj, oylar)) = self.anket_oku(&id) {
                if mesaj.is_empty() {
                    continue;
                }
                let yol = format!("/channels/{kanal}/messages/{mesaj}");
                if let Err(e) = self.rest.iste("PATCH", &yol, Some(&govde(&a, &oylar))) {
                    eprintln!("[bot] Anket kapatılamadı: {e}");
                    if !kalici_hata(&e) {
                        // İnternet gelince yeniden denenir.
                        let _ = self
                            .s
                            .db()
                            .0
                            .execute("UPDATE bot_anket SET kapali = 0 WHERE id = ?1", [&id]);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secenek_ayirma() {
        assert_eq!(
            secenekler("Pizza; Döner ;pizza; ; Lahmacun"),
            ["Pizza", "Döner", "Lahmacun"]
        );
        assert_eq!(secenekler("a, b"), ["a", "b"]);
        assert_eq!(secenekler(""), ["Evet", "Hayır"]);
        assert_eq!(
            secenekler(&(0..15).map(|i| i.to_string()).collect::<Vec<_>>().join(";")).len(),
            10
        );
    }

    #[test]
    fn anket_govdesi() {
        let mut a = Anket {
            id: "1".into(),
            sahip_ad: "Ali".into(),
            soru: "Akşam ne yiyelim?".into(),
            secenekler: vec!["Pizza".into(), "Döner".into(), "Lahmacun".into()],
            ..Default::default()
        };
        let oylar = vec![
            ("u1".to_string(), 0),
            ("u2".to_string(), 0),
            ("u3".to_string(), 1),
        ];
        let v = govde(&a, &oylar);
        let d = v["embeds"][0]["description"].as_str().unwrap();
        assert!(
            d.contains("`▰▰▰▰▰▰▰▰▱▱▱▱` **%67** · 2 oy · <@u1> <@u2>"),
            "{d}"
        );
        assert!(d.contains("**%0** · 0 oy"));
        assert_eq!(
            v["embeds"][0]["footer"]["text"],
            "3 kişi oy verdi · Tek seçim"
        );
        assert_eq!(v["components"].as_array().unwrap().len(), 2);
        assert_eq!(
            v["components"][0]["components"][2]["custom_id"],
            "anket:1:2"
        );
        a.gizli = true;
        a.kapali = true;
        let v = govde(&a, &oylar);
        let d = v["embeds"][0]["description"].as_str().unwrap();
        assert!(d.contains("**Pizza**  🏆") && !d.contains("<@u1>"));
        assert!(v["components"].as_array().unwrap().is_empty());
    }
}
