// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Yayıncı bildirimleri: takip edilen yayıncı canlı yayına girince ya da YouTube'a yeni video koyunca
//! "yayın-bildirim" (adında "yayın", "stream", "canlı" geçen) kanalına kart düşer.
//!
//! - **YouTube**: anahtarsız; kanalın RSS akışı (yeni video ve yayınlar), yeni girdinin sayfasından canlı mı
//!   değil mi anlaşılır. 9 dakikada bir.
//! - **Twitch**: resmî Helix API (`GMID_TWITCH_CLIENT_ID` / `GMID_TWITCH_CLIENT_SECRET`, dev.twitch.tv'den ücretsiz).
//! - **Kick**: resmî genel API (`GMID_KICK_CLIENT_ID` / `GMID_KICK_CLIENT_SECRET`, kick.com geliştirici ayarlarından).
//!
//! Twitch ve Kick 3 dakikada bir. `/yayıncı ekle|çıkar|liste` yalnız Kanalları Yönet izni olanlara.

use super::duyuru::{ajan, al_metin};
use super::{Bot, Is};
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub fn kanal_mi(ad: &str, tur: u64) -> bool {
    let ad = ad.to_lowercase();
    (tur == 0 || tur == 5)
        && ["yayın", "yayin", "stream", "canlı", "canli"]
            .iter()
            .any(|x| ad.contains(x))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Girdi {
    pub id: String,
    pub baslik: String,
}

fn xml_coz(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

fn etiket<'a>(blok: &'a str, ad: &str) -> Option<&'a str> {
    let a = format!("<{ad}>");
    let i = blok.find(&a)? + a.len();
    let j = blok[i..].find(&format!("</{ad}>"))? + i;
    Some(&blok[i..j])
}

/// YouTube RSS akışı → (kanal adı, girdiler: yeniden eskiye).
pub fn youtube_akisi(xml: &str) -> (Option<String>, Vec<Girdi>) {
    let kanal = xml
        .split("<entry>")
        .next()
        .and_then(|bas| etiket(bas, "title"))
        .map(xml_coz);
    let girdiler = xml
        .split("<entry>")
        .skip(1)
        .filter_map(|b| {
            Some(Girdi {
                id: etiket(b, "yt:videoId")?.trim().to_string(),
                baslik: xml_coz(etiket(b, "title").unwrap_or("")),
            })
        })
        .collect();
    (kanal, girdiler)
}

/// Kanal sayfasından / adresten kanal kimliği (UC…).
pub fn youtube_kimlik(metin: &str) -> Option<String> {
    for isaret in [
        "feeds/videos.xml?channel_id=",
        "\"externalId\":\"",
        "/channel/",
    ] {
        if let Some(i) = metin.find(isaret) {
            let k: String = metin[i + isaret.len()..].chars().take(24).collect();
            if k.len() == 24
                && k.starts_with("UC")
                && k.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Some(k);
            }
        }
    }
    let t = metin.trim();
    (t.len() == 24 && t.starts_with("UC")).then(|| t.to_string())
}

/// "Kanal adı" (Twitch/Kick): adres ya da @ad → küçük harf ad.
pub fn kisa_ad(girdi: &str) -> String {
    girdi
        .trim()
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim_start_matches('@')
        .to_lowercase()
}

pub struct Canli {
    pub anahtar: String,
    pub platform: &'static str,
    pub ad: String,
    pub baslik: String,
    pub oyun: Option<String>,
    pub url: String,
    pub resim: Option<String>,
}

pub fn twitch_canlilar(v: &Value) -> Vec<Canli> {
    v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let login = s["user_login"].as_str()?;
            Some(Canli {
                anahtar: format!("twitch:{}", s["id"].as_str()?),
                platform: "Twitch",
                ad: s["user_name"].as_str().unwrap_or(login).to_string(),
                baslik: s["title"].as_str().unwrap_or("").to_string(),
                oyun: s["game_name"]
                    .as_str()
                    .filter(|g| !g.is_empty())
                    .map(String::from),
                url: format!("https://www.twitch.tv/{login}"),
                resim: s["thumbnail_url"].as_str().map(|t| {
                    format!(
                        "{}?t={}",
                        t.replace("{width}", "1280").replace("{height}", "720"),
                        crate::db::simdi() / 60_000
                    )
                }),
            })
        })
        .collect()
}

pub fn kick_canlilar(v: &Value) -> Vec<Canli> {
    v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["stream"]["is_live"].as_bool() == Some(true))
        .filter_map(|c| {
            let slug = c["slug"].as_str()?;
            let st = &c["stream"];
            let basla = st["start_time"].as_str().unwrap_or("");
            Some(Canli {
                anahtar: format!("kick:{slug}:{basla}"),
                platform: "Kick",
                ad: slug.to_string(),
                baslik: c["stream_title"].as_str().unwrap_or("").to_string(),
                oyun: c["category"]["name"]
                    .as_str()
                    .filter(|g| !g.is_empty())
                    .map(String::from),
                url: format!("https://kick.com/{slug}"),
                resim: st["thumbnail"].as_str().map(String::from),
            })
        })
        .collect()
}

pub fn canli_mesaji(c: &Canli) -> Value {
    let renk = match c.platform {
        "Twitch" => 0x9146FF,
        "Kick" => 0x53FC18,
        _ => 0xFF0033,
    };
    let mut aciklama = format!(
        "**{}**",
        if c.baslik.is_empty() {
            "Canlı yayın"
        } else {
            &c.baslik
        }
    );
    if let Some(o) = &c.oyun {
        aciklama += &format!("\n🎮 {o}");
    }
    let mut gomulu = json!({
        "author": { "name": format!("{} · {}", c.ad, c.platform) },
        "title": format!("🔴 {} canlı yayında!", c.ad),
        "url": c.url,
        "color": renk,
        "description": aciklama,
    });
    if let Some(r) = &c.resim {
        gomulu["image"] = json!({ "url": r });
    }
    json!({
        "content": format!("🔴 **{}** canlı yayında: {}", c.ad, c.url),
        "embeds": [gomulu],
        "allowed_mentions": { "parse": [] },
    })
}

pub fn youtube_mesaji(kanal: &str, g: &Girdi, sayfa: &str) -> Value {
    let canli = sayfa.contains("\"isLiveNow\":true");
    let yakinda = !canli && sayfa.contains("\"isUpcoming\":true");
    let (simge, ne) = if canli {
        ("🔴", "canlı yayında!")
    } else if yakinda {
        ("📅", "yayın planladı")
    } else {
        ("🎬", "yeni video yükledi")
    };
    let url = format!("https://www.youtube.com/watch?v={}", g.id);
    json!({
        "content": format!("{simge} **{kanal}** {ne} {url}"),
        "embeds": [{
            "author": { "name": format!("{kanal} · YouTube") },
            "title": g.baslik,
            "url": url,
            "color": 0xFF0033,
            "image": { "url": format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", g.id) },
        }],
        "allowed_mentions": { "parse": [] },
    })
}

// ---------------------------------------------------------------- Anahtarlar

fn ortam(ad: &str) -> Option<String> {
    std::env::var(ad)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

static TWITCH: Mutex<Option<(String, Instant)>> = Mutex::new(None);
static KICK: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// İstemci kimliği ile uygulama belirteci (süresi dolunca yenilenir).
fn belirtec(
    kutu: &Mutex<Option<(String, Instant)>>,
    url: &str,
    kimlik: &str,
    gizli: &str,
) -> Result<String, String> {
    let mut k = kutu.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, son)) = k.as_ref() {
        if Instant::now() < *son {
            return Ok(t.clone());
        }
    }
    let mut r = ajan()
        .post(url)
        .send_form([
            ("client_id", kimlik),
            ("client_secret", gizli),
            ("grant_type", "client_credentials"),
        ])
        .map_err(|e| e.to_string())?;
    let v: Value = r.body_mut().read_json().map_err(|e| e.to_string())?;
    let t = v["access_token"]
        .as_str()
        .ok_or_else(|| format!("belirteç alınamadı ({})", r.status().as_u16()))?
        .to_string();
    let omur = v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(120);
    *k = Some((t.clone(), Instant::now() + Duration::from_secs(omur)));
    Ok(t)
}

fn twitch_al(yol: &str) -> Result<Value, String> {
    let (Some(id), Some(gizli)) = (
        ortam("GMID_TWITCH_CLIENT_ID"),
        ortam("GMID_TWITCH_CLIENT_SECRET"),
    ) else {
        return Err("Twitch anahtarı yok".into());
    };
    let t = belirtec(&TWITCH, "https://id.twitch.tv/oauth2/token", &id, &gizli)?;
    let mut r = ajan()
        .get(&format!("https://api.twitch.tv/helix/{yol}"))
        .header("Client-Id", &id)
        .header("Authorization", &format!("Bearer {t}"))
        .call()
        .map_err(|e| e.to_string())?;
    if r.status().as_u16() == 401 {
        *TWITCH.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    r.body_mut().read_json().map_err(|e| e.to_string())
}

fn kick_al(yol: &str) -> Result<Value, String> {
    let (Some(id), Some(gizli)) = (
        ortam("GMID_KICK_CLIENT_ID"),
        ortam("GMID_KICK_CLIENT_SECRET"),
    ) else {
        return Err("Kick anahtarı yok".into());
    };
    let t = belirtec(&KICK, "https://id.kick.com/oauth/token", &id, &gizli)?;
    let mut r = ajan()
        .get(&format!("https://api.kick.com/public/v1/{yol}"))
        .header("Authorization", &format!("Bearer {t}"))
        .call()
        .map_err(|e| e.to_string())?;
    if r.status().as_u16() == 401 {
        *KICK.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    r.body_mut().read_json().map_err(|e| e.to_string())
}

fn sorgu(ad: &str, degerler: &[String]) -> String {
    degerler
        .iter()
        .map(|d| format!("{ad}={d}"))
        .collect::<Vec<_>>()
        .join("&")
}

fn youtube_sayfa(url: &str) -> String {
    al_metin(url).unwrap_or_default()
}

impl Bot {
    fn yayin_kanallari(&self) -> Vec<String> {
        let d = self.durum();
        let mut bulunan: std::collections::HashMap<&str, &str> = Default::default();
        for (id, k) in &d.kanallar {
            if kanal_mi(&k.ad, k.tur) {
                let e = bulunan.entry(k.sunucu.as_str()).or_insert(id.as_str());
                if id.as_str() < *e {
                    *e = id.as_str();
                }
            }
        }
        bulunan.values().map(|s| s.to_string()).collect()
    }

    fn yayincilar(&self) -> Vec<(String, String, String)> {
        let db = self.s.db();
        let Ok(mut q) =
            db.0.prepare("SELECT platform, kimlik, ad FROM bot_yayinci ORDER BY platform, ad")
        else {
            return Vec::new();
        };
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map(|x| x.flatten().collect())
            .unwrap_or_default()
    }

    /// `tur` 3 dakikada bir artar: Twitch/Kick her tur, YouTube 3 turda bir.
    pub(super) fn yayin_tara(&self, tur: u64) -> Vec<Is> {
        let kanallar = self.yayin_kanallari();
        if kanallar.is_empty() {
            return Vec::new();
        }
        let liste = self.yayincilar();
        let mut mesajlar = Vec::new();
        let secili = |p: &str| -> Vec<String> {
            liste
                .iter()
                .filter(|(pl, _, _)| pl == p)
                .map(|(_, k, _)| k.clone())
                .collect()
        };
        let mut canlilar = Vec::new();
        for parca in secili("twitch").chunks(100) {
            if let Ok(v) = twitch_al(&format!("streams?{}", sorgu("user_login", parca))) {
                canlilar.extend(twitch_canlilar(&v));
            }
        }
        for parca in secili("kick").chunks(50) {
            if let Ok(v) = kick_al(&format!("channels?{}", sorgu("slug", parca))) {
                canlilar.extend(kick_canlilar(&v));
            }
        }
        for c in canlilar {
            if !self.goruldu(&c.anahtar) {
                self.gor(&c.anahtar);
                mesajlar.push(canli_mesaji(&c));
            }
        }
        if tur.is_multiple_of(3) {
            for (_, kimlik, ad) in liste.iter().filter(|(p, _, _)| p == "youtube") {
                let Ok(xml) = al_metin(&format!(
                    "https://www.youtube.com/feeds/videos.xml?channel_id={kimlik}"
                )) else {
                    continue;
                };
                let (_, girdiler) = youtube_akisi(&xml);
                // En eskisinden başla; aynı anda birden çok yeni varsa sırayla düşsün.
                for g in girdiler.iter().take(5).rev() {
                    let k = format!("yt:{}", g.id);
                    if !self.goruldu(&k) {
                        self.gor(&k);
                        let sayfa =
                            youtube_sayfa(&format!("https://www.youtube.com/watch?v={}", g.id));
                        mesajlar.push(youtube_mesaji(ad, g, &sayfa));
                    }
                }
            }
        }
        let mut isler = Vec::new();
        for kanal in kanallar {
            for m in &mesajlar {
                isler.push(Is::Yaz {
                    kanal: kanal.clone(),
                    govde: m.clone(),
                });
            }
        }
        isler
    }

    /// `/yayıncı ekle|çıkar|liste`; yanıt metni.
    pub(super) fn yayinci_komutu(&self, eylem: &str, platform: &str, girdi: &str) -> String {
        let kanal = self.yayin_kanallari().first().map(|k| format!("<#{k}>"));
        let nereye = match &kanal {
            Some(k) => format!("bildirimleri {k} kanalına düşecek"),
            None => "bildirimlerin düşmesi için \"yayın-bildirim\" adlı bir yazı kanalı aç".into(),
        };
        match eylem {
            "ekle" => {
                let bulunan: Result<(String, String), String> = match platform {
                    "youtube" => {
                        let g = girdi.trim();
                        let kimlik = youtube_kimlik(g).or_else(|| {
                            let adres = if g.starts_with("http") {
                                g.to_string()
                            } else {
                                format!("https://www.youtube.com/@{}", g.trim_start_matches('@'))
                            };
                            youtube_kimlik(&youtube_sayfa(&adres))
                        });
                        match kimlik {
                            None => Err("YouTube kanalı bulunamadı. Kanalın adresini (youtube.com/@ad) yapıştır.".into()),
                            Some(k) => {
                                let xml = al_metin(&format!(
                                    "https://www.youtube.com/feeds/videos.xml?channel_id={k}"
                                ))
                                .unwrap_or_default();
                                let (ad, girdiler) = youtube_akisi(&xml);
                                // Eski videolar yağmasın.
                                for g in &girdiler {
                                    self.gor(&format!("yt:{}", g.id));
                                }
                                Ok((k, ad.unwrap_or_else(|| girdi.trim().to_string())))
                            }
                        }
                    }
                    "twitch" => {
                        let ad = kisa_ad(girdi);
                        match twitch_al(&format!("users?login={ad}")) {
                            Err(e) if e.contains("anahtarı yok") => Err("Twitch için sunucu ayarına GMID_TWITCH_CLIENT_ID ve GMID_TWITCH_CLIENT_SECRET eklenmeli (dev.twitch.tv → Console → uygulama).".into()),
                            Err(e) => Err(format!("Twitch'e ulaşılamadı: {e}")),
                            Ok(v) => match v["data"][0]["login"].as_str() {
                                Some(l) => Ok((l.to_string(), v["data"][0]["display_name"].as_str().unwrap_or(l).to_string())),
                                None => Err(format!("Twitch'te \"{ad}\" bulunamadı.")),
                            },
                        }
                    }
                    "kick" => {
                        let ad = kisa_ad(girdi);
                        match kick_al(&format!("channels?slug={ad}")) {
                            Err(e) if e.contains("anahtarı yok") => Err("Kick için sunucu ayarına GMID_KICK_CLIENT_ID ve GMID_KICK_CLIENT_SECRET eklenmeli (kick.com → Ayarlar → Geliştirici).".into()),
                            Err(e) => Err(format!("Kick'e ulaşılamadı: {e}")),
                            Ok(v) => match v["data"][0]["slug"].as_str() {
                                Some(s) => Ok((s.to_string(), s.to_string())),
                                None => Err(format!("Kick'te \"{ad}\" bulunamadı.")),
                            },
                        }
                    }
                    _ => Err("Platform youtube, twitch ya da kick olmalı.".into()),
                };
                match bulunan {
                    Err(e) => e,
                    Ok((kimlik, ad)) => {
                        let _ = self.s.db().0.execute(
                            "INSERT OR REPLACE INTO bot_yayinci (platform, kimlik, ad) VALUES (?1, ?2, ?3)",
                            [platform, &kimlik, &ad],
                        );
                        format!("✅ **{ad}** ({platform}) takipte; {nereye}.")
                    }
                }
            }
            "çıkar" => {
                let g = girdi.trim().to_lowercase();
                let k = kisa_ad(&g);
                let hedef = self.yayincilar().into_iter().find(|(_, kimlik, ad)| {
                    !g.is_empty() && (kimlik.to_lowercase() == k || ad.to_lowercase().contains(&g))
                });
                match hedef {
                    Some((p, kimlik, ad)) => {
                        let _ = self.s.db().0.execute(
                            "DELETE FROM bot_yayinci WHERE platform = ?1 AND kimlik = ?2",
                            [&p, &kimlik],
                        );
                        format!("🗑️ **{ad}** ({p}) takipten çıktı.")
                    }
                    None => "Listede böyle bir yayıncı yok. `/yayıncı liste` ile bak.".into(),
                }
            }
            _ => {
                let l = self.yayincilar();
                if l.is_empty() {
                    format!("Takip edilen yayıncı yok. `/yayıncı ekle platform:youtube kanal:youtube.com/@ad` gibi ekle; {nereye}.")
                } else {
                    let satirlar: Vec<String> =
                        l.iter().map(|(p, _, ad)| format!("• {ad} · {p}")).collect();
                    format!(
                        "Takip edilen yayıncılar ({nereye}):\n{}",
                        satirlar.join("\n")
                    )
                }
            }
        }
    }
}

pub fn komut() -> Value {
    let kanal = json!({ "type": 3, "name": "kanal", "description": "Kanal adresi ya da adı",
                        "required": true, "max_length": 120 });
    json!({
        "name": "yayıncı",
        "type": 1,
        "description": "Canlı yayın ve yeni video bildirimleri",
        "contexts": [0],
        "default_member_permissions": "16",
        "options": [
            { "type": 1, "name": "ekle", "description": "Yayıncıyı takibe al", "options": [
                { "type": 3, "name": "platform", "description": "Nerede yayın yapıyor?", "required": true,
                  "choices": [
                    { "name": "YouTube", "value": "youtube" },
                    { "name": "Twitch", "value": "twitch" },
                    { "name": "Kick", "value": "kick" } ] },
                kanal.clone() ] },
            { "type": 1, "name": "çıkar", "description": "Yayıncıyı takipten çıkar", "options": [kanal] },
            { "type": 1, "name": "liste", "description": "Takip edilen yayıncılar" },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_akisi_okunur() {
        let xml = r#"<feed><title>Merkut &amp; Dostları</title><link rel="alternate"/>
            <entry><yt:videoId>AAA</yt:videoId><title>Yeni &quot;video&quot;</title></entry>
            <entry><yt:videoId>BBB</yt:videoId><title>Eski</title></entry></feed>"#;
        let (ad, g) = youtube_akisi(xml);
        assert_eq!(ad.as_deref(), Some("Merkut & Dostları"));
        assert_eq!(
            g,
            vec![
                Girdi {
                    id: "AAA".into(),
                    baslik: "Yeni \"video\"".into()
                },
                Girdi {
                    id: "BBB".into(),
                    baslik: "Eski".into()
                },
            ]
        );
        let m = youtube_mesaji("Merkut", &g[0], r#"..."isLiveNow":true..."#);
        assert!(m["content"]
            .as_str()
            .unwrap()
            .starts_with("🔴 **Merkut** canlı yayında!"));
        assert!(youtube_mesaji("M", &g[1], "")["content"]
            .as_str()
            .unwrap()
            .contains("yeni video"));
    }

    #[test]
    fn kimlik_ve_ad_cikarilir() {
        let k = "UCabcdefghijklmnopqrstuv";
        assert_eq!(
            youtube_kimlik(&format!(
                "<link href=\"https://www.youtube.com/feeds/videos.xml?channel_id={k}\">"
            )),
            Some(k.into())
        );
        assert_eq!(
            youtube_kimlik(&format!("https://www.youtube.com/channel/{k}")),
            Some(k.into())
        );
        assert_eq!(youtube_kimlik("https://www.youtube.com/@merkut"), None);
        assert_eq!(kisa_ad("https://www.twitch.tv/Merkut/"), "merkut");
        assert_eq!(kisa_ad("@Merkut"), "merkut");
        assert!(kanal_mi("🔴yayın-bildirim", 0));
        assert!(!kanal_mi("yayın", 2));
    }

    #[test]
    fn twitch_ve_kick_canlilari() {
        let t = twitch_canlilar(
            &json!({ "data": [{ "id": "9", "user_login": "merkut", "user_name": "Merkut",
            "title": "CS2", "game_name": "Counter-Strike 2", "thumbnail_url": "https://x/{width}x{height}.jpg" }] }),
        );
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].anahtar, "twitch:9");
        assert!(t[0]
            .resim
            .as_deref()
            .unwrap()
            .starts_with("https://x/1280x720.jpg?t="));
        let k = kick_canlilar(&json!({ "data": [
            { "slug": "a", "stream_title": "Selam", "category": { "name": "Just Chatting" },
              "stream": { "is_live": true, "start_time": "2026-12-21T10:00:00Z", "thumbnail": "https://k/a.jpg" } },
            { "slug": "b", "stream": { "is_live": false } } ] }));
        assert_eq!(k.len(), 1);
        assert_eq!(k[0].anahtar, "kick:a:2026-12-21T10:00:00Z");
        let m = canli_mesaji(&k[0]);
        assert_eq!(m["embeds"][0]["title"], "🔴 a canlı yayında!");
        assert!(m["embeds"][0]["description"]
            .as_str()
            .unwrap()
            .contains("Just Chatting"));
    }
}
