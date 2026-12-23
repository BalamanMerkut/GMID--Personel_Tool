// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Kayıt botu: Discord'un denetim kaydına düşen her işlem (yasak, atma, susturma, rol, kanal, izin, taşıma,
//! mesaj silme…) "denetim-kaydı" adlı gizli yazı kanalına Türkçe bir kart olarak yazılır.
//! Kaynak: `GUILD_AUDIT_LOG_ENTRY_CREATE` (GUILD_MODERATION niyeti; botun "Denetim Kaydını Görüntüle" izni).
//! Ayrıca: sese giriş/çıkış/geçiş, üye katıldı/ayrıldı (Server Members Intent açıksa), silinen ve düzenlenen
//! mesajlar (Message Content Intent açıksa içerikleriyle; bot mesajları belleğinde son 5000 mesajı tutar).
//! Kartlar ProBot tarzı: üstte sunucu ya da kişi, başlıkta ne olduğu, altta kimlik ve zaman.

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
    let kendisi = yapan.is_some_and(|u| u == kendi_id);
    let kod = d["action_type"].as_u64()?;
    let (baslik, renk, hedef) = tur(kod);
    let degisen = d["changes"].as_array().cloned().unwrap_or_default();
    // Botun açıp sildiği ses odaları ve kişiyi odasına alması kaydı doldurmasın.
    let ses_odasi = || {
        degisen
            .iter()
            .any(|c| c["key"] == "type" && (c["new_value"] == 2 || c["old_value"] == 2))
    };
    if kendisi && (kod == 26 || (matches!(kod, 10 | 12) && ses_odasi())) {
        return None;
    }
    let eski_ad = degisen
        .iter()
        .find(|c| c["key"] == "name")
        .and_then(|c| c["old_value"].as_str().or(c["new_value"].as_str()))
        .map(String::from);
    let o = &d["options"];
    let mut satirlar = vec![match yapan {
        Some(u) if kendisi => format!("**Yapan:** <@{u}> (GMID botu)"),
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
    let mut baslik = if baslik.starts_with("📝") {
        format!("{baslik} (tür {kod})")
    } else {
        baslik.to_string()
    };
    // ProBot gibi: başlıkta neyin oluşturulduğu/silindiği.
    if let Some(ad) = &eski_ad {
        match hedef {
            Hedef::Kanal => baslik += &format!(": #{}", kisa(ad, 80)),
            Hedef::Rol => baslik += &format!(": @{}", kisa(ad, 80)),
            _ => {}
        }
    }
    let id = d["target_id"].as_str().or(d["id"].as_str()).unwrap_or("");
    let ms = d["id"].as_str().and_then(kar_tanesi_ms).unwrap_or(0);
    Some(kart(&baslik, renk, &satirlar, id, ms))
}

/// Kayıt kartı: başlık, satırlar, altta "ID: …" ve zaman.
pub fn kart(baslik: &str, renk: u64, satirlar: &[String], id: &str, ms: i64) -> Value {
    let mut e = json!({
        "title": kisa(baslik, 250),
        "color": renk,
        "description": kisa(&satirlar.join("\n"), 3900),
    });
    if !id.is_empty() {
        e["footer"] = json!({ "text": format!("ID: {id}") });
    }
    if ms > 0 {
        e["timestamp"] = json!(iso(ms));
    }
    // Kayıttaki etiketler kimseye bildirim göndermesin.
    json!({ "embeds": [e], "allowed_mentions": { "parse": [] } })
}

/// Kartın üstüne sunucu ya da kişi adı ve resmi.
pub fn yazar(mut v: Value, ad: &str, resim: Option<String>) -> Value {
    if let Some(e) = v["embeds"].get_mut(0) {
        let mut y = json!({ "name": kisa(ad, 250) });
        if let Some(r) = resim {
            y["icon_url"] = json!(r);
        }
        e["author"] = y;
    }
    v
}

/// Discord kimliğinin (snowflake) oluşturulma zamanı (ms).
pub fn kar_tanesi_ms(id: &str) -> Option<i64> {
    id.parse::<u64>()
        .ok()
        .map(|n| ((n >> 22) + 1_420_070_400_000) as i64)
}

/// Unix ms → ISO 8601 (UTC).
pub fn iso(ms: i64) -> String {
    let sn = ms.div_euclid(1000);
    let (gun, kalan) = (sn.div_euclid(86_400), sn.rem_euclid(86_400));
    // civil_from_days (Howard Hinnant).
    let z = gun + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z",
        kalan / 3600,
        kalan % 3600 / 60,
        kalan % 60
    )
}

/// Süre (ms) → "1 yıl 2 ay 3 gün" (ProBot'taki hesap yaşı gibi).
pub fn yas(ms: i64) -> String {
    let gun = (ms / 86_400_000).max(0);
    let (y, ay, g) = (gun / 365, gun % 365 / 30, gun % 365 % 30);
    let mut p = Vec::new();
    if y > 0 {
        p.push(format!("{y} yıl"));
    }
    if ay > 0 {
        p.push(format!("{ay} ay"));
    }
    if g > 0 || p.is_empty() {
        p.push(format!("{g} gün"));
    }
    p.join(" ")
}

/// Kişinin profil resmi adresi.
pub fn avatar(kullanici: &Value) -> Option<String> {
    let id = kullanici["id"].as_str()?;
    match kullanici["avatar"].as_str() {
        Some(h) => Some(format!(
            "https://cdn.discordapp.com/avatars/{id}/{h}.png?size=128"
        )),
        None => {
            let n = id.parse::<u64>().ok()? >> 22;
            Some(format!(
                "https://cdn.discordapp.com/embed/avatars/{}.png",
                n % 6
            ))
        }
    }
}

fn kullanici_adi(k: &Value) -> String {
    k["global_name"]
        .as_str()
        .or(k["username"].as_str())
        .unwrap_or("?")
        .to_string()
}

/// Bellekte tutulan mesaj (silinince/düzenlenince içeriği gösterilsin diye).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Mesaj {
    pub kanal: String,
    pub yazar: String,
    pub yazar_ad: String,
    pub yazar_resim: Option<String>,
    pub icerik: String,
    pub ekler: Vec<String>,
}

pub fn mesaj_oku(d: &Value) -> Option<(String, Mesaj)> {
    let a = &d["author"];
    if a["bot"].as_bool().unwrap_or(false) || d["guild_id"].is_null() {
        return None;
    }
    Some((
        d["id"].as_str()?.to_string(),
        Mesaj {
            kanal: d["channel_id"].as_str()?.to_string(),
            yazar: a["id"].as_str()?.to_string(),
            yazar_ad: kullanici_adi(a),
            yazar_resim: avatar(a),
            icerik: d["content"].as_str().unwrap_or("").to_string(),
            ekler: d["attachments"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| e["filename"].as_str().map(String::from))
                .collect(),
        },
    ))
}

pub fn uye_katildi(d: &Value, simdi_ms: i64) -> Option<Value> {
    let k = &d["user"];
    let id = k["id"].as_str()?;
    let yas_ms = kar_tanesi_ms(id).map(|t| simdi_ms - t).unwrap_or(0);
    let mut satirlar = vec![format!("<@{id}> {}", k["username"].as_str().unwrap_or(""))];
    satirlar.push(format!("**Hesap yaşı:** {}", yas(yas_ms)));
    if yas_ms < 7 * 86_400_000 {
        satirlar.push("⚠️ Hesap bir haftadan yeni".into());
    }
    let baslik = if k["bot"].as_bool().unwrap_or(false) {
        "🤖 Bot katıldı"
    } else {
        "📥 Üye katıldı"
    };
    let v = kart(baslik, YESIL, &satirlar, id, simdi_ms);
    Some(yazar(v, &kullanici_adi(k), avatar(k)))
}

pub fn uye_ayrildi(d: &Value, simdi_ms: i64) -> Option<Value> {
    let k = &d["user"];
    let id = k["id"].as_str()?;
    let satirlar = vec![format!("<@{id}> {}", k["username"].as_str().unwrap_or(""))];
    let v = kart("📤 Üye ayrıldı", KIRMIZI, &satirlar, id, simdi_ms);
    Some(yazar(v, &kullanici_adi(k), avatar(k)))
}

/// Sese giriş / çıkış / geçiş.
pub fn ses(
    uye: &Value,
    u: &str,
    eski: Option<&str>,
    yeni: Option<&str>,
    simdi_ms: i64,
) -> Option<Value> {
    let (baslik, renk, satir) = match (eski, yeni) {
        (None, Some(y)) => ("🔊 Sese katıldı", YESIL, format!("<@{u}> → <#{y}>")),
        (Some(e), None) => ("🔇 Sesten ayrıldı", KIRMIZI, format!("<@{u}> ← <#{e}>")),
        (Some(e), Some(y)) if e != y => (
            "🔀 Ses kanalını değiştirdi",
            GRI,
            format!("<@{u}>: <#{e}> → <#{y}>"),
        ),
        _ => return None,
    };
    let k = &uye["user"];
    let v = kart(baslik, renk, &[satir], u, simdi_ms);
    Some(if k.is_object() {
        yazar(v, &kullanici_adi(k), avatar(k))
    } else {
        v
    })
}

pub fn mesaj_silindi(id: &str, kanal: &str, m: Option<&Mesaj>, simdi_ms: i64) -> Value {
    let mut satirlar = Vec::new();
    match m {
        Some(m) => {
            satirlar.push(format!(
                "<@{}> kişisinin <#{kanal}> kanalındaki mesajı silindi",
                m.yazar
            ));
            if !m.icerik.is_empty() {
                satirlar.push(format!("\n{}", kisa(&m.icerik, 1800)));
            }
            if !m.ekler.is_empty() {
                satirlar.push(format!("**Ekler:** {}", m.ekler.join(", ")));
            }
        }
        None => satirlar.push(format!(
            "<#{kanal}> kanalında bir mesaj silindi (içeriği bilinmiyor)"
        )),
    }
    let v = kart("🗑️ Mesaj silindi", KIRMIZI, &satirlar, id, simdi_ms);
    match m {
        Some(m) => yazar(v, &m.yazar_ad, m.yazar_resim.clone()),
        None => v,
    }
}

pub fn mesaj_duzenlendi(d: &Value, eski: &Mesaj, simdi_ms: i64) -> Option<Value> {
    let yeni = d["content"].as_str()?;
    if yeni == eski.icerik {
        return None;
    }
    let id = d["id"].as_str().unwrap_or("");
    let g = d["guild_id"].as_str().unwrap_or("");
    let satirlar = vec![
        format!(
            "<@{}> <#{}> kanalındaki [mesajını](https://discord.com/channels/{g}/{}/{id}) düzenledi",
            eski.yazar, eski.kanal, eski.kanal
        ),
        format!("**Önce:** {}", if eski.icerik.is_empty() { "—".into() } else { kisa(&eski.icerik, 900) }),
        format!("**Sonra:** {}", kisa(yeni, 900)),
    ];
    let v = kart("✏️ Mesaj düzenlendi", SARI, &satirlar, id, simdi_ms);
    Some(yazar(v, &eski.yazar_ad, eski.yazar_resim.clone()))
}

pub fn toplu_silindi(kanal: &str, sayi: usize, simdi_ms: i64) -> Value {
    kart(
        "🗑️ Toplu mesaj silindi",
        KIRMIZI,
        &[format!("<#{kanal}> kanalında {sayi} mesaj silindi")],
        kanal,
        simdi_ms,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aciklama(v: &Value) -> String {
        v["embeds"][0]["description"].as_str().unwrap().to_string()
    }

    #[test]
    fn zaman_ve_yas() {
        assert_eq!(iso(1_797_847_200_000), "2026-12-21T10:00:00.000Z");
        assert_eq!(unix(&iso(1_700_000_123_000)), Some(1_700_000_123));
        assert_eq!(yas(50 * 86_400_000), "1 ay 20 gün");
        assert_eq!(yas(0), "0 gün");
        let u = json!({ "user": { "id": "1566516066589347960", "username": "gmid" } });
        let k = uye_katildi(
            &u,
            kar_tanesi_ms("1566516066589347960").unwrap() + 51 * 86_400_000,
        )
        .unwrap();
        assert!(aciklama(&k).contains("**Hesap yaşı:** 1 ay 21 gün"));
        assert!(k["embeds"][0]["author"]["icon_url"]
            .as_str()
            .unwrap()
            .contains("embed/avatars"));
        let m = Mesaj {
            kanal: "c".into(),
            yazar: "u".into(),
            icerik: "selam".into(),
            ..Default::default()
        };
        let d = mesaj_duzenlendi(
            &json!({ "id": "m", "guild_id": "g", "content": "merhaba" }),
            &m,
            0,
        )
        .unwrap();
        assert!(aciklama(&d).contains("**Önce:** selam\n**Sonra:** merhaba"));
        assert!(mesaj_duzenlendi(&json!({ "id": "m", "content": "selam" }), &m, 0).is_none());
        assert!(aciklama(&mesaj_silindi("m", "c", Some(&m), 0)).contains("selam"));
        assert!(ses(&json!({}), "u", None, Some("c"), 0).is_some());
        assert!(ses(&json!({}), "u", Some("c"), Some("c"), 0).is_none());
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
        let k = mesaj(&json!({ "action_type": 10, "user_id": "bot", "target_id": "c1", "id": "1584679531598315631",
            "changes": [{ "key": "name", "new_value": "yetkili-sohbet" }] }), "bot").unwrap();
        assert_eq!(
            k["embeds"][0]["title"],
            "📁 Kanal oluşturuldu: #yetkili-sohbet"
        );
        assert!(aciklama(&k).starts_with("**Yapan:** <@bot> (GMID botu)"));
        assert_eq!(k["embeds"][0]["footer"]["text"], "ID: c1");
        assert!(k["embeds"][0]["timestamp"]
            .as_str()
            .unwrap()
            .starts_with("2026-"));
        assert!(kanal_mi("📋denetim-kaydı", 0));
        assert!(kanal_mi("mod-log", 0));
        assert!(!kanal_mi("denetim", 2));
        assert!(!kanal_mi("kayıt", 0));
    }
}
