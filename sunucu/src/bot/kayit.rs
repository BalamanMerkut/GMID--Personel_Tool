// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Kayıt botu: Discord'un denetim kaydına düşen her işlem (yasak, atma, susturma, rol, kanal, izin, taşıma,
//! mesaj silme…) "denetim-kaydı" adlı gizli yazı kanalına Türkçe bir kart olarak yazılır.
//! Kaynak: `GUILD_AUDIT_LOG_ENTRY_CREATE` (GUILD_MODERATION niyeti; botun "Denetim Kaydını Görüntüle" izni).

use serde_json::{json, Value};

const KIRMIZI: u64 = 0xE5484D;
const SARI: u64 = 0xF5B841;
const YESIL: u64 = 0x46A758;
const GRI: u64 = 0x8B8D98;

/// Kayıt kanalı mı? (yazı kanalı; "denetim-kaydı", "mod-log", "gmid-kayıt"…)
pub fn kanal_mi(ad: &str, tur: u64) -> bool {
    if tur != 0 {
        return false;
    }
    let ad = ad.to_lowercase();
    [
        "denetim",
        "mod-log",
        "modlog",
        "gmid-log",
        "gmid-kayıt",
        "gmid-kayit",
        "audit",
    ]
    .iter()
    .any(|x| ad.contains(x))
}

#[derive(Clone, Copy, PartialEq)]
enum Hedef {
    Uye,
    Kanal,
    Rol,
    Yok,
}

/// İşlem türü → (başlık, renk, hedef türü).
fn tur(kod: u64) -> (&'static str, u64, Hedef) {
    use Hedef::*;
    match kod {
        1 => ("⚙️ Sunucu ayarları değiştirildi", SARI, Yok),
        10 => ("📁 Kanal oluşturuldu", YESIL, Kanal),
        11 => ("📁 Kanal değiştirildi", SARI, Kanal),
        12 => ("📁 Kanal silindi", KIRMIZI, Kanal),
        13 => ("🔐 Kanal izni eklendi", SARI, Kanal),
        14 => ("🔐 Kanal izni değiştirildi", SARI, Kanal),
        15 => ("🔐 Kanal izni kaldırıldı", KIRMIZI, Kanal),
        20 => ("👢 Üye atıldı", KIRMIZI, Uye),
        21 => ("🧹 Etkisiz üyeler temizlendi", KIRMIZI, Yok),
        22 => ("🔨 Üye yasaklandı", KIRMIZI, Uye),
        23 => ("🕊️ Yasak kaldırıldı", YESIL, Uye),
        24 => ("👤 Üye bilgisi değiştirildi", SARI, Uye),
        25 => ("🎭 Üyenin rolleri değiştirildi", SARI, Uye),
        26 => ("🔀 Üye ses kanalında taşındı", GRI, Yok),
        27 => ("🔌 Üye sesten çıkarıldı", KIRMIZI, Yok),
        28 => ("🤖 Bot eklendi", SARI, Uye),
        30 => ("🎭 Rol oluşturuldu", YESIL, Rol),
        31 => ("🎭 Rol değiştirildi", SARI, Rol),
        32 => ("🎭 Rol silindi", KIRMIZI, Rol),
        40 => ("✉️ Davet oluşturuldu", GRI, Yok),
        41 => ("✉️ Davet değiştirildi", GRI, Yok),
        42 => ("✉️ Davet silindi", SARI, Yok),
        50 => ("🪝 Webhook oluşturuldu", SARI, Yok),
        51 => ("🪝 Webhook değiştirildi", SARI, Yok),
        52 => ("🪝 Webhook silindi", KIRMIZI, Yok),
        60 => ("😀 Emoji eklendi", GRI, Yok),
        61 => ("😀 Emoji değiştirildi", GRI, Yok),
        62 => ("😀 Emoji silindi", SARI, Yok),
        72 => ("🗑️ Mesaj silindi", KIRMIZI, Uye),
        73 => ("🗑️ Toplu mesaj silindi", KIRMIZI, Kanal),
        74 => ("📌 Mesaj sabitlendi", GRI, Uye),
        75 => ("📌 Mesaj sabitlemesi kaldırıldı", GRI, Uye),
        80 => ("🔗 Entegrasyon eklendi", SARI, Yok),
        81 => ("🔗 Entegrasyon değiştirildi", SARI, Yok),
        82 => ("🔗 Entegrasyon kaldırıldı", SARI, Yok),
        90 => ("🏷️ Çıkartma eklendi", GRI, Yok),
        91 => ("🏷️ Çıkartma değiştirildi", GRI, Yok),
        92 => ("🏷️ Çıkartma silindi", SARI, Yok),
        100 => ("📅 Etkinlik oluşturuldu", GRI, Yok),
        101 => ("📅 Etkinlik değiştirildi", GRI, Yok),
        102 => ("📅 Etkinlik silindi", SARI, Yok),
        110 => ("🧵 Alt başlık açıldı", GRI, Kanal),
        111 => ("🧵 Alt başlık değiştirildi", GRI, Kanal),
        112 => ("🧵 Alt başlık silindi", SARI, Kanal),
        140 => ("🛡️ AutoMod kuralı oluşturuldu", SARI, Yok),
        141 => ("🛡️ AutoMod kuralı değiştirildi", SARI, Yok),
        142 => ("🛡️ AutoMod kuralı silindi", KIRMIZI, Yok),
        143 => ("🛡️ AutoMod mesajı engelledi", KIRMIZI, Uye),
        144 => ("🛡️ AutoMod mesajı işaretledi", SARI, Uye),
        145 => ("🛡️ AutoMod üyeyi susturdu", KIRMIZI, Uye),
        _ => ("📝 Sunucuda bir değişiklik", GRI, Yok),
    }
}

/// Değişen alanın Türkçe adı; gösterilmeyecekse `None`.
fn alan(anahtar: &str) -> Option<&'static str> {
    Some(match anahtar {
        "name" => "Ad",
        "topic" => "Konu",
        "nick" => "Takma ad",
        "communication_disabled_until" => "Susturma bitişi",
        "mute" => "Sesi kapatıldı",
        "deaf" => "Sağırlaştırıldı",
        "user_limit" => "Kişi sınırı",
        "bitrate" => "Ses kalitesi",
        "rate_limit_per_user" => "Yavaş mod (sn)",
        "nsfw" => "+18",
        "parent_id" => "Kategori",
        "permissions" => "İzinler",
        "allow" => "Verilen izinler",
        "deny" => "Kapatılan izinler",
        "color" => "Renk",
        "hoist" => "Ayrı göster",
        "mentionable" => "Etiketlenebilir",
        "$add" => "Verilen roller",
        "$remove" => "Alınan roller",
        "code" => "Davet kodu",
        "channel_id" => "Kanal",
        "max_uses" => "En çok kullanım",
        "max_age" => "Süre (sn)",
        "temporary" => "Geçici üyelik",
        "description" => "Açıklama",
        "icon_hash" | "icon" => "Simge",
        "vanity_url_code" => "Özel davet adresi",
        "verification_level" => "Doğrulama düzeyi",
        "explicit_content_filter" => "İçerik filtresi",
        "afk_channel_id" => "AFK kanalı",
        "system_channel_id" => "Sistem kanalı",
        "owner_id" => "Sunucu sahibi",
        "enabled" => "Açık",
        "archived" => "Arşivlendi",
        "locked" => "Kilitli",
        "region" | "rtc_region" => "Ses bölgesi",
        "video_quality_mode" => "Görüntü kalitesi",
        _ => return None,
    })
}

fn kisa(s: &str, n: usize) -> String {
    let mut t: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        t.push('…');
    }
    t
}

fn deger(anahtar: &str, v: &Value) -> String {
    match v {
        Value::Null => "—".into(),
        Value::Bool(b) => if *b { "Evet" } else { "Hayır" }.into(),
        Value::Number(n) => {
            if anahtar == "color" {
                format!("#{:06X}", n.as_u64().unwrap_or(0))
            } else {
                n.to_string()
            }
        }
        Value::String(s) if anahtar.ends_with("channel_id") || anahtar == "parent_id" => {
            format!("<#{s}>")
        }
        Value::String(s) if anahtar == "owner_id" => format!("<@{s}>"),
        Value::String(s) if anahtar == "communication_disabled_until" => zaman(s),
        Value::String(s) => kisa(s, 200),
        Value::Array(a) => {
            let adlar: Vec<String> = a
                .iter()
                .filter_map(|x| x["name"].as_str().or(x.as_str()))
                .map(|x| kisa(x, 60))
                .collect();
            if adlar.is_empty() {
                format!("{} öğe", a.len())
            } else {
                adlar.join(", ")
            }
        }
        Value::Object(_) => "değişti".into(),
    }
}

/// ISO tarih ("2026-12-21T10:00:00.000+00:00") → Discord zaman etiketi (izleyenin saatinde gösterilir).
fn zaman(iso: &str) -> String {
    match unix(iso) {
        Some(t) => format!("<t:{t}:f>"),
        None => kisa(iso, 40),
    }
}

/// "2026-12-21T10:00:00.000Z" / "2026-12-21 10:00:00" (UTC) → unix saniye.
pub(super) fn unix(iso: &str) -> Option<i64> {
    let p = |a: usize, b: usize| iso.get(a..b).and_then(|x| x.parse::<i64>().ok());
    let (y, m, d, h, dk, sn) = (
        p(0, 4)?,
        p(5, 7)?,
        p(8, 10)?,
        p(11, 13)?,
        p(14, 16)?,
        p(17, 19)?,
    );
    // Tarihten gün sayısı (Howard Hinnant, days_from_civil).
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let gun = era * 146_097 + doe - 719_468;
    Some(gun * 86_400 + h * 3600 + dk * 60 + sn)
}

/// Denetim kaydı girdisinden kanala gönderilecek mesaj. Botun kendi işlemleri (ses odası aç/sil) `None`.
pub fn mesaj(d: &Value, kendi_id: &str) -> Option<Value> {
    let yapan = d["user_id"].as_str();
    if yapan.is_some_and(|u| u == kendi_id) {
        return None;
    }
    let kod = d["action_type"].as_u64()?;
    let (baslik, renk, hedef) = tur(kod);
    let degisen = d["changes"].as_array().cloned().unwrap_or_default();
    let eski_ad = degisen
        .iter()
        .find(|c| c["key"] == "name")
        .and_then(|c| c["old_value"].as_str().or(c["new_value"].as_str()))
        .map(String::from);
    let o = &d["options"];
    let mut satirlar = vec![match yapan {
        Some(u) => format!("**Yapan:** <@{u}>"),
        None => "**Yapan:** Discord".into(),
    }];
    if let Some(t) = d["target_id"].as_str() {
        let silindi = matches!(kod, 12 | 32);
        let h = match (hedef, silindi) {
            (Hedef::Uye, _) => Some(format!("<@{t}>")),
            (Hedef::Kanal, false) => Some(format!("<#{t}>")),
            (Hedef::Rol, false) => Some(format!("<@&{t}>")),
            (Hedef::Kanal, true) => Some(format!("#{}", eski_ad.clone().unwrap_or_default())),
            (Hedef::Rol, true) => Some(format!("@{}", eski_ad.clone().unwrap_or_default())),
            (Hedef::Yok, _) => None,
        };
        if let Some(h) = h {
            satirlar.push(format!("**Hedef:** {h}"));
        }
    }
    // İzin değişikliği kime yapıldı (rol ya da üye).
    if matches!(kod, 13..=15) {
        if let Some(id) = o["id"].as_str() {
            let kim = if o["type"] == "0" || o["type"] == 0 {
                o["role_name"]
                    .as_str()
                    .map(|r| format!("@{r}"))
                    .unwrap_or(format!("<@&{id}>"))
            } else {
                format!("<@{id}>")
            };
            satirlar.push(format!("**Kime:** {kim}"));
        }
    }
    if let Some(c) = o["channel_id"].as_str() {
        let etiket = if kod == 26 { "Nereye" } else { "Kanal" };
        satirlar.push(format!("**{etiket}:** <#{c}>"));
    }
    if let Some(n) = o["count"].as_str().or(o["members_removed"].as_str()) {
        satirlar.push(format!("**Sayı:** {n}"));
    }
    if let Some(r) = o["auto_moderation_rule_name"].as_str() {
        satirlar.push(format!("**Kural:** {}", kisa(r, 100)));
    }
    for c in &degisen {
        let k = c["key"].as_str().unwrap_or("");
        // Silinen kanal/rolün adı zaten hedefte yazıyor.
        if k == "name" && matches!(kod, 12 | 32) {
            continue;
        }
        let Some(ad) = alan(k) else { continue };
        let (eski, yeni) = (&c["old_value"], &c["new_value"]);
        if k == "$add" || k == "$remove" || eski.is_null() {
            satirlar.push(format!("**{ad}:** {}", deger(k, yeni)));
        } else if yeni.is_null() && matches!(kod, 12 | 15 | 32 | 42 | 52 | 62 | 92 | 102) {
            satirlar.push(format!("**{ad}:** {}", deger(k, eski)));
        } else {
            satirlar.push(format!("**{ad}:** {} → {}", deger(k, eski), deger(k, yeni)));
        }
    }
    if let Some(r) = d["reason"].as_str().filter(|r| !r.trim().is_empty()) {
        satirlar.push(format!("**Sebep:** {}", kisa(r, 400)));
    }
    let baslik = if baslik.starts_with("📝") {
        format!("{baslik} (tür {kod})")
    } else {
        baslik.to_string()
    };
    Some(json!({
        "embeds": [{
            "title": baslik,
            "color": renk,
            "description": kisa(&satirlar.join("\n"), 3900),
        }],
        // Kayıttaki etiketler kimseye bildirim göndermesin.
        "allowed_mentions": { "parse": [] },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aciklama(v: &Value) -> String {
        v["embeds"][0]["description"].as_str().unwrap().to_string()
    }

    #[test]
    fn yasak_karti() {
        let v = mesaj(
            &json!({ "action_type": 22, "user_id": "mod", "target_id": "u1", "reason": "küfür" }),
            "bot",
        )
        .unwrap();
        assert_eq!(v["embeds"][0]["title"], "🔨 Üye yasaklandı");
        assert_eq!(
            aciklama(&v),
            "**Yapan:** <@mod>\n**Hedef:** <@u1>\n**Sebep:** küfür"
        );
        assert_eq!(v["allowed_mentions"]["parse"], json!([]));
    }

    #[test]
    fn rol_susturma_kanal_silme_tasima() {
        let rol = mesaj(
            &json!({ "action_type": 25, "user_id": "mod", "target_id": "u1",
            "changes": [{ "key": "$add", "new_value": [{ "id": "r1", "name": "Yetkili" }] }] }),
            "bot",
        )
        .unwrap();
        assert!(aciklama(&rol).ends_with("**Verilen roller:** Yetkili"));
        let sus = mesaj(&json!({ "action_type": 24, "user_id": "mod", "target_id": "u1",
            "changes": [{ "key": "communication_disabled_until", "new_value": "2026-12-21T10:00:00.000000+00:00" }] }), "bot").unwrap();
        assert!(aciklama(&sus).ends_with("**Susturma bitişi:** <t:1797847200:f>"));
        let sil = mesaj(&json!({ "action_type": 12, "user_id": "mod", "target_id": "c1",
            "changes": [{ "key": "name", "old_value": "genel" }, { "key": "type", "old_value": 0 }] }), "bot").unwrap();
        assert_eq!(aciklama(&sil), "**Yapan:** <@mod>\n**Hedef:** #genel");
        let tasi = mesaj(
            &json!({ "action_type": 26, "user_id": "mod",
            "options": { "channel_id": "c2", "count": "2" } }),
            "bot",
        )
        .unwrap();
        assert_eq!(
            aciklama(&tasi),
            "**Yapan:** <@mod>\n**Nereye:** <#c2>\n**Sayı:** 2"
        );
        let ad = mesaj(
            &json!({ "action_type": 11, "user_id": "mod", "target_id": "c1",
            "changes": [{ "key": "name", "old_value": "a", "new_value": "b" }] }),
            "bot",
        )
        .unwrap();
        assert!(aciklama(&ad).ends_with("**Ad:** a → b"));
    }

    #[test]
    fn botun_kendi_islemleri_yazilmaz_ve_kanal_adlari() {
        assert!(mesaj(&json!({ "action_type": 10, "user_id": "bot" }), "bot").is_none());
        assert!(kanal_mi("📋denetim-kaydı", 0));
        assert!(kanal_mi("mod-log", 0));
        assert!(!kanal_mi("denetim", 2));
        assert!(!kanal_mi("kayıt", 0));
    }
}
