// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Destek talebi botu.
//!
//! - Yetkili `/destek panel` yazınca o kanala "🎫 Destek talebi aç" düğmeli kart düşer.
//! - Düğmeye basan kişiye kısa bir form çıkar (konu, ayrıntı); gönderince aynı kategoride yalnız onun ve
//!   yetkililerin gördüğü "🎫talep-0001" kanalı açılır. Kişi başı tek açık talep.
//! - Yetkili: Yönetici / Kanalları Yönet / Mesajları Yönet izni olan ya da adı "yetkili", "moderatör",
//!   "destek", "admin", "yönetici" geçen rolü olan. Adı bu kelimeleri içeren roller yeni talepte etiketlenir.
//! - "🔒 Talebi kapat" (açan ya da yetkili): konuşmanın dökümü "destek-kayıt" kanalına (yoksa denetim
//!   kaydı kanalına) yazılır, kanal 5 saniye sonra silinir.
//! - `/destek ekle kişi:@…`: talebe başka birini alır.

use super::lfg::gizli;
use super::{uye_adi, Bot, Durum, Is, BOT};
use serde_json::{json, Value};
use std::time::Duration;

const GOR: u64 = 1 << 10;
const YAZ: u64 = 1 << 11;
const BAGLANTI: u64 = 1 << 14;
const DOSYA: u64 = 1 << 15;
const GECMIS: u64 = 1 << 16;
const TAM: u64 = GOR | YAZ | BAGLANTI | DOSYA | GECMIS;

#[derive(Clone, Debug, PartialEq)]
pub struct Rol {
    pub sunucu: String,
    pub ad: String,
    pub izin: u64,
    pub yonetilen: bool,
}

pub fn rol_oku(v: &Value, sunucu: &str) -> Option<(String, Rol)> {
    Some((
        v["id"].as_str()?.to_string(),
        Rol {
            sunucu: sunucu.to_string(),
            ad: v["name"].as_str().unwrap_or("").to_string(),
            izin: v["permissions"]
                .as_str()
                .and_then(|p| p.parse().ok())
                .unwrap_or(0),
            yonetilen: v["managed"].as_bool().unwrap_or(false),
        },
    ))
}

pub(super) fn adi_yetkili(ad: &str) -> bool {
    let ad = ad.to_lowercase();
    [
        "yetkili",
        "moderat",
        "moderatör",
        "destek",
        "admin",
        "yönetici",
        "yonetici",
        "staff",
    ]
    .iter()
    .any(|x| ad.contains(x))
}

/// Yönetici, Kanalları Yönet, Mesajları Yönet.
const YETKI: u64 = (1 << 3) | (1 << 4) | (1 << 13);
/// Rol izinlerinde yetkili sayılanlar: ek olarak At, Yasakla, Zaman Aşımı.
pub(super) const ROL_YETKI: u64 = YETKI | (1 << 1) | (1 << 2) | (1 << 40);

#[derive(Clone, Debug, PartialEq)]
pub enum Talep {
    Panel {
        kanal: String,
    },
    Ac {
        sunucu: String,
        kullanici: String,
        ad: String,
        konu: String,
        ayrinti: String,
        panel: String,
    },
    Kapat {
        kanal: String,
        kullanici: String,
        ad: String,
        yetkili: bool,
    },
    Ekle {
        kanal: String,
        kullanici: String,
        yetkili: bool,
        hedef: String,
    },
}

impl Durum {
    /// Talep kanalını görecek roller ve etiketlenecekler (adıyla yetkili olanlar).
    pub(super) fn yetkili_rolleri(&self, sunucu: &str) -> (Vec<String>, Vec<String>) {
        let mut gorecek = Vec::new();
        let mut etiket = Vec::new();
        for (id, r) in &self.roller {
            if r.sunucu != sunucu || r.yonetilen || id == sunucu {
                continue;
            }
            let adla = adi_yetkili(&r.ad);
            if adla || r.izin & ROL_YETKI != 0 {
                gorecek.push(id.clone());
            }
            if adla {
                etiket.push(id.clone());
            }
        }
        gorecek.sort();
        etiket.sort();
        (gorecek, etiket)
    }

    fn yetkili_mi(&self, sunucu: &str, uye: &Value) -> bool {
        let izin = uye["permissions"]
            .as_str()
            .and_then(|p| p.parse::<u64>().ok())
            .unwrap_or(0);
        if izin & YETKI != 0 {
            return true;
        }
        let (gorecek, _) = self.yetkili_rolleri(sunucu);
        uye["roles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| r.as_str())
            .any(|r| gorecek.iter().any(|g| g == r))
    }

    fn kayit_kanali_destek(&self, sunucu: &str) -> Option<String> {
        self.kanallar
            .iter()
            .filter(|(_, k)| {
                let ad = k.ad.to_lowercase();
                k.sunucu == sunucu
                    && k.tur == 0
                    && (ad.contains("destek") || ad.contains("talep"))
                    && ["kayıt", "kayit", "log", "arşiv", "arsiv"]
                        .iter()
                        .any(|x| ad.contains(x))
            })
            .map(|(id, _)| id.clone())
            .min()
            .or_else(|| self.kayit_kanali(sunucu))
    }

    /// Destek ile ilgili etkileşimse işler; değilse `None`.
    pub(super) fn destek_etkilesim(&self, d: &Value) -> Option<Vec<Is>> {
        let (id, token) = (d["id"].as_str()?, d["token"].as_str()?);
        let g = d["guild_id"].as_str().unwrap_or("");
        let uye = &d["member"];
        let u = uye["user"]["id"].as_str().unwrap_or("");
        let kanal = d["channel_id"].as_str().unwrap_or("").to_string();
        let cevap = |govde: Value| Is::Cevap {
            id: id.to_string(),
            token: token.to_string(),
            govde,
        };
        let is = |talep: Talep| Is::Destek {
            id: id.to_string(),
            token: token.to_string(),
            talep,
        };
        let cid = d["data"]["custom_id"].as_str().unwrap_or("");
        let talep = match d["type"].as_u64() {
            Some(2) if d["data"]["name"] == "destek" => {
                let alt = &d["data"]["options"][0];
                match alt["name"].as_str() {
                    Some("panel") if !self.yetkili_mi(g, uye) => {
                        return Some(vec![cevap(gizli(
                            "Destek panelini yalnız yetkililer kurabilir.",
                        ))])
                    }
                    Some("panel") => Talep::Panel { kanal },
                    _ => Talep::Ekle {
                        kanal,
                        kullanici: u.to_string(),
                        yetkili: self.yetkili_mi(g, uye),
                        hedef: alt["options"][0]["value"]
                            .as_str()
                            .unwrap_or("")
                            .to_string(),
                    },
                }
            }
            Some(3) if cid == "destek:ac" => return Some(vec![cevap(form())]),
            Some(3) if cid == "destek:kapat" => Talep::Kapat {
                kanal,
                kullanici: u.to_string(),
                ad: uye_adi(uye, u),
                yetkili: self.yetkili_mi(g, uye),
            },
            Some(5) if cid == "destek:form" => {
                let deger = |ad: &str| form_degeri(&d["data"], ad);
                Talep::Ac {
                    sunucu: g.to_string(),
                    kullanici: u.to_string(),
                    ad: uye_adi(uye, u),
                    konu: deger("konu"),
                    ayrinti: deger("ayrinti"),
                    panel: kanal,
                }
            }
            _ => return None,
        };
        Some(vec![is(talep)])
    }
}

fn form() -> Value {
    json!({ "type": 9, "data": {
        "custom_id": "destek:form",
        "title": "Destek talebi",
        "components": [
            { "type": 1, "components": [{ "type": 4, "custom_id": "konu", "label": "Konu", "style": 1,
              "min_length": 3, "max_length": 100, "required": true, "placeholder": "Örn. Rol almak istiyorum" }] },
            { "type": 1, "components": [{ "type": 4, "custom_id": "ayrinti", "label": "Ayrıntı", "style": 2,
              "max_length": 1000, "required": false, "placeholder": "Ne oldu, ne istiyorsun? (isteğe bağlı)" }] },
        ],
    } })
}

/// Form yanıtından alan (eski "satır" biçimi de yeni "etiket" biçimi de).
pub fn form_degeri(data: &Value, ad: &str) -> String {
    data["components"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|satir| {
            let mut v: Vec<&Value> = satir["components"]
                .as_array()
                .into_iter()
                .flatten()
                .collect();
            if satir["component"].is_object() {
                v.push(&satir["component"]);
            }
            v
        })
        .find(|c| c["custom_id"] == ad)
        .and_then(|c| c["value"].as_str())
        .unwrap_or("")
        .trim()
        .to_string()
}

pub fn panel_mesaji() -> Value {
    json!({
        "embeds": [{
            "title": "🎫 Destek",
            "description": "Bir sorunun, şikâyetin ya da önerin mi var?\nAşağıdaki düğmeye bas; yalnız senin ve yetkililerin göreceği bir kanal açılır.",
            "color": 0x5865F2,
        }],
        "components": [{ "type": 1, "components": [
            { "type": 2, "style": 1, "label": "Destek talebi aç", "emoji": { "name": "🎫" }, "custom_id": "destek:ac" } ] }],
    })
}

pub fn talep_mesaji(
    no: i64,
    kullanici: &str,
    konu: &str,
    ayrinti: &str,
    etiket: &[String],
) -> Value {
    let roller: String = etiket.iter().map(|r| format!(" <@&{r}>")).collect();
    json!({
        "content": format!("<@{kullanici}> talebin açıldı.{roller}"),
        "embeds": [{
            "title": format!("🎫 Talep #{no:04} · {konu}"),
            "description": if ayrinti.is_empty() { "_Ayrıntı yazılmadı._" } else { ayrinti },
            "color": 0x5865F2,
            "footer": { "text": "Derdini buraya yaz; yetkililer bu kanalı görüyor. İş bitince 🔒 Talebi kapat." },
        }],
        "components": [{ "type": 1, "components": [
            { "type": 2, "style": 4, "label": "Talebi kapat", "emoji": { "name": "🔒" }, "custom_id": "destek:kapat" } ] }],
        "allowed_mentions": { "users": [kullanici], "roles": etiket },
    })
}

/// Kanal mesajları (yeniden eskiye) → döküm metni, en fazla `sinir` karakter (sığmazsa baştan kısalır).
pub fn dokum(mesajlar: &Value, sinir: usize) -> String {
    let mut satirlar: Vec<String> = mesajlar
        .as_array()
        .into_iter()
        .flatten()
        .rev()
        .filter(|m| m["author"]["bot"].as_bool() != Some(true))
        .map(|m| {
            let a = &m["author"];
            let ad = a["global_name"]
                .as_str()
                .or(a["username"].as_str())
                .unwrap_or("?");
            let mut metin = m["content"].as_str().unwrap_or("").replace('\n', " ");
            for e in m["attachments"].as_array().into_iter().flatten() {
                if let Some(u) = e["url"].as_str() {
                    metin += &format!(" [ek]({u})");
                }
            }
            format!("**{ad}:** {}", metin.trim())
        })
        .collect();
    if satirlar.is_empty() {
        return "_Kimse yazmadı._".into();
    }
    let mut toplam: usize = satirlar.iter().map(|s| s.chars().count() + 1).sum();
    let mut kesildi = false;
    while toplam > sinir && satirlar.len() > 1 {
        toplam -= satirlar.remove(0).chars().count() + 1;
        kesildi = true;
    }
    let mut s = satirlar.join("\n");
    if s.chars().count() > sinir {
        s = s.chars().take(sinir.saturating_sub(1)).collect::<String>() + "…";
    }
    if kesildi {
        s = format!("_…önceki mesajlar sığmadı_\n{s}");
    }
    s
}

impl Bot {
    fn yanitla_gizli(&self, id: &str, token: &str, metin: &str) {
        let yol = format!("/interactions/{id}/{token}/callback");
        if let Err(e) = self.rest.iste("POST", &yol, Some(&gizli(metin))) {
            eprintln!("[bot] Yanıt verilemedi: {e}");
        }
    }

    /// (sahip, no, konu, açılış) — açık talep kanalıysa.
    fn talep(&self, kanal: &str) -> Option<(String, i64, String, i64)> {
        self.s
            .db()
            .0
            .query_row(
                "SELECT sahip, no, konu, acilis FROM bot_talepler WHERE kanal = ?1 AND kapandi = 0",
                [kanal],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .ok()
    }

    pub(super) fn destek(&self, id: String, token: String, talep: Talep) {
        match talep {
            Talep::Panel { kanal } => {
                let sonuc = self.rest.iste(
                    "POST",
                    &format!("/channels/{kanal}/messages"),
                    Some(&panel_mesaji()),
                );
                let metin = match sonuc {
                    Ok(_) => "✅ Destek paneli kuruldu. Düğmeye basan herkese özel bir talep kanalı açılacak.".to_string(),
                    Err(e) => format!("Bu kanala yazamadım ({e}). Botun bu kanalda Mesaj Gönder izni var mı?"),
                };
                self.yanitla_gizli(&id, &token, &metin);
            }
            Talep::Ac {
                sunucu,
                kullanici,
                ad,
                konu,
                ayrinti,
                panel,
            } => {
                let bekle = json!({ "type": 5, "data": { "flags": 64 } });
                let yol = format!("/interactions/{id}/{token}/callback");
                if self.rest.iste("POST", &yol, Some(&bekle)).is_err() {
                    return;
                }
                let metin = self.talep_ac(&sunucu, &kullanici, &ad, &konu, &ayrinti, &panel);
                let uyg = self.durum().uygulama.clone();
                let govde = json!({ "content": metin, "allowed_mentions": { "parse": [] } });
                let yol = format!("/webhooks/{uyg}/{token}/messages/@original");
                if let Err(e) = self.rest.iste("PATCH", &yol, Some(&govde)) {
                    eprintln!("[bot] Yanıt verilemedi: {e}");
                }
            }
            Talep::Kapat {
                kanal,
                kullanici,
                ad,
                yetkili,
            } => {
                let Some((sahip, no, konu, acilis)) = self.talep(&kanal) else {
                    return self.yanitla_gizli(&id, &token, "Bu talep zaten kapalı.");
                };
                if sahip != kullanici && !yetkili {
                    return self.yanitla_gizli(
                        &id,
                        &token,
                        "Talebi yalnız açan kişi ya da bir yetkili kapatabilir.",
                    );
                }
                let govde = json!({ "type": 4, "data": {
                    "content": format!("🔒 Talep **{ad}** tarafından kapatıldı; kanal 5 saniye içinde silinecek."),
                    "allowed_mentions": { "parse": [] } } });
                let _ = self.rest.iste(
                    "POST",
                    &format!("/interactions/{id}/{token}/callback"),
                    Some(&govde),
                );
                let _ = self.s.db().0.execute(
                    "UPDATE bot_talepler SET kapandi = 1 WHERE kanal = ?1",
                    [&kanal],
                );
                let mesajlar = self
                    .rest
                    .iste(
                        "GET",
                        &format!("/channels/{kanal}/messages?limit=100"),
                        None,
                    )
                    .unwrap_or(Value::Null);
                let sunucu = self
                    .durum()
                    .kanallar
                    .get(&kanal)
                    .map(|k| k.sunucu.clone())
                    .unwrap_or_default();
                let kayit = self.durum().kayit_kanali_destek(&sunucu);
                if let Some(k) = kayit {
                    let dakika = (crate::db::simdi() - acilis).max(0) / 60_000;
                    let govde = json!({
                        "embeds": [{
                            "title": format!("🎫 Talep #{no:04} kapandı · {konu}"),
                            "description": dokum(&mesajlar, 3800),
                            "color": 0x99AAB5,
                            "fields": [
                                { "name": "Açan", "value": format!("<@{sahip}>"), "inline": true },
                                { "name": "Kapatan", "value": format!("<@{kullanici}>"), "inline": true },
                                { "name": "Süre", "value": format!("{dakika} dk"), "inline": true },
                            ],
                        }],
                        "allowed_mentions": { "parse": [] },
                    });
                    if let Err(e) =
                        self.rest
                            .iste("POST", &format!("/channels/{k}/messages"), Some(&govde))
                    {
                        eprintln!("[bot] Talep dökümü yazılamadı: {e}");
                    }
                }
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(5));
                    if let Some(b) = BOT.get() {
                        if let Err(e) = b.rest.iste("DELETE", &format!("/channels/{kanal}"), None) {
                            eprintln!("[bot] Talep kanalı silinemedi: {e}");
                        }
                    }
                });
            }
            Talep::Ekle {
                kanal,
                kullanici,
                yetkili,
                hedef,
            } => {
                let metin = match self.talep(&kanal) {
                    None => "Bu komut yalnız açık bir destek talebi kanalında çalışır.".to_string(),
                    Some((sahip, ..)) if sahip != kullanici && !yetkili => {
                        "Talebe yalnız açan kişi ya da bir yetkili kişi ekleyebilir.".to_string()
                    }
                    Some(_) => {
                        let govde = json!({ "type": 1, "allow": TAM.to_string() });
                        let yol = format!("/channels/{kanal}/permissions/{hedef}");
                        match self.rest.iste("PUT", &yol, Some(&govde)).or_else(|_| {
                            let govde = json!({ "type": 1, "allow": (GOR | YAZ).to_string() });
                            self.rest.iste("PUT", &yol, Some(&govde))
                        }) {
                            Ok(_) => format!("✅ <@{hedef}> talebe eklendi."),
                            Err(e) => format!("Eklenemedi: {e}"),
                        }
                    }
                };
                self.yanitla_gizli(&id, &token, &metin);
            }
        }
    }

    /// Yalnız `kisiler`, `roller` ve botun gördüğü yazı kanalı açar; kanalın kimliği.
    pub(super) fn ozel_kanal_ac(
        &self,
        sunucu: &str,
        ad: &str,
        konu: &str,
        ust: Option<&str>,
        kisiler: &[&str],
        roller: &[String],
    ) -> Result<String, String> {
        let kendi = self.durum().kendi_id.clone();
        let izinler = |kisi: u64, bot: u64| {
            let izin = |id: &str, tur: u8, a: u64| json!({ "id": id, "type": tur, "allow": a.to_string() });
            let mut v = vec![json!({ "id": sunucu, "type": 0, "deny": GOR.to_string() })];
            v.extend(kisiler.iter().map(|k| izin(k, 1, kisi)));
            if !kendi.is_empty() {
                v.push(izin(&kendi, 1, bot));
            }
            v.extend(roller.iter().map(|r| izin(r, 0, kisi)));
            v
        };
        let mut govde = json!({
            "name": ad,
            "type": 0,
            "topic": konu,
            "permission_overwrites": izinler(TAM, TAM),
        });
        if let Some(u) = ust {
            govde["parent_id"] = json!(u);
        }
        let yol = format!("/guilds/{sunucu}/channels");
        // Bot Dosya Ekle / Geçmişi Oku iznini veremiyorsa (eski davet) yalnız görme izniyle dene.
        let v = self.rest.iste("POST", &yol, Some(&govde)).or_else(|_| {
            govde["permission_overwrites"] = json!(izinler(GOR, GOR | YAZ | BAGLANTI));
            self.rest.iste("POST", &yol, Some(&govde))
        })?;
        v["id"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| "kanal kimliği gelmedi".into())
    }

    fn talep_ac(
        &self,
        sunucu: &str,
        kullanici: &str,
        ad: &str,
        konu: &str,
        ayrinti: &str,
        panel: &str,
    ) -> String {
        let (ust, gorecek, etiket, acik) = {
            let d = self.durum();
            let (gorecek, etiket) = d.yetkili_rolleri(sunucu);
            let ust = d.kanallar.get(panel).and_then(|k| k.ust.clone());
            let acik: Vec<String> = d.kanallar.keys().cloned().collect();
            (ust, gorecek, etiket, acik)
        };
        let db = self.s.db();
        let eski: Option<String> =
            db.0.prepare(
                "SELECT kanal FROM bot_talepler WHERE sunucu = ?1 AND sahip = ?2 AND kapandi = 0",
            )
            .ok()
            .and_then(|mut q| {
                q.query_map([sunucu, kullanici], |r| r.get::<_, String>(0))
                    .ok()
                    .map(|x| x.flatten().collect::<Vec<_>>())
            })
            .unwrap_or_default()
            .into_iter()
            .find(|k| acik.contains(k));
        if let Some(k) = eski {
            return format!("Zaten açık bir talebin var: <#{k}>. Önce onu kapat.");
        }
        // Silinmiş kanalda kalmış kayıtlar kapansın.
        let _ = db.0.execute(
            "UPDATE bot_talepler SET kapandi = 1 WHERE sunucu = ?1 AND sahip = ?2",
            [sunucu, kullanici],
        );
        let no: i64 =
            db.0.query_row(
                "SELECT COALESCE(MAX(no), 0) + 1 FROM bot_talepler WHERE sunucu = ?1",
                [sunucu],
                |r| r.get(0),
            )
            .unwrap_or(1);
        drop(db);
        let konu = if konu.is_empty() { "Destek" } else { konu };
        let kanal = match self.ozel_kanal_ac(
            sunucu,
            &format!("🎫talep-{no:04}"),
            &format!("Talep #{no:04} · {ad} · {konu}"),
            ust.as_deref(),
            &[kullanici],
            &gorecek,
        ) {
            Ok(k) => k,
            Err(e) => {
                eprintln!("[bot] Talep kanalı açılamadı: {e}");
                return "Talep kanalı açılamadı. Botun Kanalları Yönet ve Rolleri Yönet izni olmalı.".into();
            }
        };
        let _ = self.s.db().0.execute(
            "INSERT OR REPLACE INTO bot_talepler (kanal, sunucu, sahip, no, konu, acilis, kapandi)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
            rusqlite::params![kanal, sunucu, kullanici, no, konu, crate::db::simdi()],
        );
        let mesaj = talep_mesaji(no, kullanici, konu, ayrinti, &etiket);
        if let Err(e) = self
            .rest
            .iste("POST", &format!("/channels/{kanal}/messages"), Some(&mesaj))
        {
            eprintln!("[bot] Talep mesajı yazılamadı: {e}");
        }
        format!("✅ Talebin açıldı: <#{kanal}>")
    }
}

pub fn komut() -> Value {
    json!({
        "name": "destek",
        "type": 1,
        "description": "Destek talepleri",
        "contexts": [0],
        "options": [
            { "type": 1, "name": "panel", "description": "Bu kanala \"Destek talebi aç\" düğmesini koy (yetkililer)" },
            { "type": 1, "name": "ekle", "description": "Bu talebe birini ekle", "options": [
                { "type": 6, "name": "kişi", "description": "Eklenecek kişi", "required": true } ] },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn durum() -> Durum {
        let mut d = Durum::default();
        for (id, ad, izin) in [
            ("g", "@everyone", "0"),
            ("r1", "Yetkili", "0"),
            ("r2", "Mod", "8192"),
            ("r3", "Oyuncu", "0"),
        ] {
            let (id, r) =
                rol_oku(&json!({ "id": id, "name": ad, "permissions": izin }), "g").unwrap();
            d.roller.insert(id, r);
        }
        d
    }

    #[test]
    fn yetkililer_bulunur() {
        let d = durum();
        assert_eq!(
            d.yetkili_rolleri("g"),
            (vec!["r1".into(), "r2".into()], vec!["r1".into()])
        );
        assert!(d.yetkili_mi("g", &json!({ "roles": ["r2"], "permissions": "0" })));
        assert!(d.yetkili_mi("g", &json!({ "roles": [], "permissions": "16" })));
        assert!(!d.yetkili_mi("g", &json!({ "roles": ["r3"], "permissions": "0" })));
    }

    #[test]
    fn etkilesimler_yonlenir() {
        let d = durum();
        let uye =
            json!({ "user": { "id": "u", "username": "ali" }, "roles": [], "permissions": "0" });
        let dugme = |cid: &str| {
            json!({ "id": "i", "token": "t", "type": 3, "guild_id": "g",
            "channel_id": "c", "member": uye, "data": { "custom_id": cid } })
        };
        let ac = d.destek_etkilesim(&dugme("destek:ac")).unwrap();
        assert!(matches!(&ac[0], Is::Cevap { govde, .. } if govde["type"] == 9));
        assert!(d.destek_etkilesim(&dugme("lfg:k:1")).is_none());
        let panel = json!({ "id": "i", "token": "t", "type": 2, "guild_id": "g", "channel_id": "c",
            "member": uye, "data": { "name": "destek", "options": [{ "name": "panel" }] } });
        assert!(matches!(
            &d.destek_etkilesim(&panel).unwrap()[0],
            Is::Cevap { .. }
        ));
        let form = json!({ "id": "i", "token": "t", "type": 5, "guild_id": "g", "channel_id": "c",
            "member": uye, "data": { "custom_id": "destek:form", "components": [
                { "type": 1, "components": [{ "custom_id": "konu", "value": " Rol " }] },
                { "type": 18, "component": { "custom_id": "ayrinti", "value": "Lütfen" } } ] } });
        match &d.destek_etkilesim(&form).unwrap()[0] {
            Is::Destek {
                talep: Talep::Ac {
                    konu, ayrinti, ad, ..
                },
                ..
            } => {
                assert_eq!(
                    (konu.as_str(), ayrinti.as_str(), ad.as_str()),
                    ("Rol", "Lütfen", "ali")
                );
            }
            x => panic!("{x:?}"),
        }
    }

    #[test]
    fn dokum_kisalir() {
        let m = json!([
            { "author": { "username": "b" }, "content": "ikinci" },
            { "author": { "username": "GMID", "bot": true }, "content": "kart" },
            { "author": { "global_name": "Ali" }, "content": "ilk\nsatır", "attachments": [{ "url": "https://x/y.png" }] },
        ]);
        assert_eq!(
            dokum(&m, 1000),
            "**Ali:** ilk satır [ek](https://x/y.png)\n**b:** ikinci"
        );
        assert!(dokum(&m, 20).ends_with("**b:** ikinci"));
        assert_eq!(dokum(&json!([]), 100), "_Kimse yazmadı._");
        let t = talep_mesaji(7, "u", "Rol", "", &["r1".into()]);
        assert_eq!(t["embeds"][0]["title"], "🎫 Talep #0007 · Rol");
        assert_eq!(t["content"], "<@u> talebin açıldı. <@&r1>");
    }
}
