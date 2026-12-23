// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Yayıncı bildirimleri: takip edilen yayıncı canlı yayına girince ya da YouTube'a yeni video koyunca
//! "yayın-bildirim" (adında "yayın", "stream", "canlı" geçen) kanalına kart düşer.
//!
//! - **YouTube**: anahtarsız; kanalın RSS akışı (yeni video ve yayınlar), yeni girdinin sayfasından canlı mı
//!   değil mi anlaşılır. 9 dakikada bir.
//! - **Twitch**: resmî Helix API (`GMID_TWITCH_CLIENT_ID` / `GMID_TWITCH_CLIENT_SECRET`, dev.twitch.tv'den ücretsiz).
//! - **Kick**: resmî genel API (`GMID_KICK_CLIENT_ID` / `GMID_KICK_CLIENT_SECRET`, kick.com geliştirici ayarlarından).
//!
//! - **X ve Instagram**: ücretsiz resmî erişim yok; hesabın RSS adresi (rss.app, RSSHub gibi bir servisten)
//!   eklenir, yeni paylaşımlar resmiyle kart olarak düşer. 9 dakikada bir.
//!
//! Sunucuda adı tam "youtube", "twitch", "kick", "x", "instagram" olan kanal varsa (Sosyal Medya kategorisi)
//! o platformun bildirimleri oraya, yoksa "yayın-bildirim" / "bildirimler" kanalına gider.
//! Twitch ve Kick 3 dakikada bir. `/yayın ekle|çıkar|liste` yalnız Kanalları Yönet izni olanlara.

use super::afis::dugmeler;
use super::duyuru::{ajan, al_metin};
use super::{Bot, Is};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub fn kanal_mi(ad: &str, tur: u64) -> bool {
    let ad = ad.to_lowercase();
    (tur == 0 || tur == 5)
        && (["yayın", "yayin", "stream", "canlı", "canli"]
            .iter()
            .any(|x| ad.contains(x))
            || sade_ad(&ad) == "bildirimler")
}

/// Kanal adının harf ve rakamları ("📺│youtube" → "youtube").
fn sade_ad(ad: &str) -> String {
    ad.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Bu platformun kendi kanalı mı?
pub fn platform_kanali_mi(ad: &str, tur: u64, platform: &str) -> bool {
    let a = sade_ad(ad);
    (tur == 0 || tur == 5) && (a == platform || (platform == "x" && a == "twitter"))
}

/// RSS / Atom girdisi.
#[derive(Clone, Debug, PartialEq)]
pub struct RssGirdi {
    pub id: String,
    pub baslik: String,
    pub baglanti: String,
    pub ozet: String,
    pub resim: Option<String>,
}

fn cdata(s: &str) -> &str {
    s.trim()
        .trim_start_matches("<![CDATA[")
        .trim_end_matches("]]>")
}

/// Etiketleri atar, boşlukları sadeleştirir.
fn duz_metin(html: &str) -> String {
    let mut o = String::new();
    let mut ic = false;
    for c in xml_coz(html).chars() {
        match c {
            '<' => ic = true,
            '>' => {
                ic = false;
                o.push(' ');
            }
            c if !ic => o.push(c),
            _ => {}
        }
    }
    o.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `ad="…"` özniteliği.
fn oznitelik(blok: &str, etiket_ad: &str, oz: &str) -> Option<String> {
    let i = blok.find(&format!("<{etiket_ad}"))?;
    let son = blok[i..].find('>')? + i;
    let parca = &blok[i..son];
    let a = format!("{oz}=\"");
    let j = parca.find(&a)? + a.len();
    let k = parca[j..].find('"')? + j;
    Some(xml_coz(&parca[j..k]))
}

/// Etiketin içi (öznitelikli açılışı da tanır).
fn etiket_ici<'a>(blok: &'a str, ad: &str) -> Option<&'a str> {
    let mut i = 0;
    loop {
        let j = blok[i..].find(&format!("<{ad}"))? + i;
        let sonra = blok[j + ad.len() + 1..].chars().next()?;
        if sonra == '>' || sonra == ' ' {
            let bas = blok[j..].find('>')? + j + 1;
            let son = blok[bas..].find(&format!("</{ad}>"))? + bas;
            return Some(&blok[bas..son]);
        }
        i = j + 1;
    }
}

/// RSS 2.0 ya da Atom → (akış adı, girdiler: yeniden eskiye).
pub fn rss_akisi(xml: &str) -> (Option<String>, Vec<RssGirdi>) {
    let (ayrac, atom) = if xml.contains("<item") {
        ("<item", false)
    } else {
        ("<entry", true)
    };
    let mut parcalar = xml.split(ayrac);
    let ad = parcalar
        .next()
        .and_then(|b| etiket_ici(b, "title"))
        .map(|t| duz_metin(cdata(t)));
    let girdiler = parcalar
        .filter_map(|b| {
            let baglanti = if atom {
                oznitelik(b, "link", "href")?
            } else {
                xml_coz(cdata(etiket_ici(b, "link")?)).trim().to_string()
            };
            let ham_ozet = etiket_ici(b, "description")
                .or_else(|| etiket_ici(b, "content"))
                .or_else(|| etiket_ici(b, "summary"))
                .map(cdata)
                .unwrap_or("");
            let ozet_coz = xml_coz(ham_ozet);
            let resim = oznitelik(b, "media:content", "url")
                .or_else(|| oznitelik(b, "media:thumbnail", "url"))
                .or_else(|| oznitelik(b, "enclosure", "url"))
                .or_else(|| oznitelik(&ozet_coz, "img", "src"));
            let id = etiket_ici(b, "guid")
                .or_else(|| etiket_ici(b, "id"))
                .map(|g| cdata(g).trim().to_string())
                .unwrap_or_else(|| baglanti.clone());
            Some(RssGirdi {
                id,
                baslik: duz_metin(cdata(etiket_ici(b, "title").unwrap_or(""))),
                baglanti,
                ozet: duz_metin(ham_ozet),
                resim,
            })
        })
        .collect();
    (ad, girdiler)
}

/// X / Instagram paylaşım kartı.
pub fn rss_mesaji(platform: &str, ad: &str, g: &RssGirdi) -> Value {
    let (renk, etiket_ad) = match platform {
        "instagram" => (0xE1306C, "Instagram"),
        _ => (0x0F1419, "X"),
    };
    let metin = if g.ozet.is_empty() {
        &g.baslik
    } else {
        &g.ozet
    };
    let metin: String = metin.chars().take(600).collect();
    let mut e = json!({
        "author": { "name": format!("{ad} · {etiket_ad}"), "url": g.baglanti },
        "description": metin,
        "url": g.baglanti,
        "color": renk,
        "footer": { "text": format!("Yeni paylaşım · {etiket_ad}") },
    });
    if let Some(r) = &g.resim {
        e["image"] = json!({ "url": r });
    }
    let mut m = json!({
        "content": format!("📣 **{ad}** yeni bir şey paylaştı"),
        "embeds": [e],
        "allowed_mentions": { "parse": [] },
    });
    let yazi = format!("{etiket_ad}'da aç").replace("X'da", "X'te");
    dugmeler(&mut m, &[("🔗", &yazi, &g.baglanti)]);
    m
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
    let baslik = if c.baslik.is_empty() {
        "Canlı yayın"
    } else {
        &c.baslik
    };
    let mut aciklama = format!("🔴 **{}** şu an **canlı yayında**", c.ad);
    if let Some(o) = &c.oyun {
        aciklama += &format!("\n🎮 {o}");
    }
    let mut gomulu = json!({
        "author": { "name": format!("{} · {}", c.ad, c.platform) },
        "title": baslik.chars().take(250).collect::<String>(),
        "url": c.url,
        "color": renk,
        "description": aciklama,
    });
    if let Some(r) = &c.resim {
        gomulu["image"] = json!({ "url": r });
    }
    let mut m = json!({
        "content": format!("🔴 **{}** canlı yayında!", c.ad),
        "embeds": [gomulu],
        "allowed_mentions": { "parse": [] },
    });
    dugmeler(&mut m, &[("▶️", "Yayını izle", &c.url)]);
    m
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
    let mut m = json!({
        "content": format!("{simge} **{kanal}** {ne}"),
        "embeds": [{
            "author": { "name": format!("{kanal} · YouTube") },
            "title": g.baslik,
            "url": url,
            "color": 0xFF0033,
            "image": { "url": format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", g.id) },
        }],
        "allowed_mentions": { "parse": [] },
    });
    let yazi = if yakinda {
        "Hatırlatıcı kur"
    } else {
        "İzle"
    };
    dugmeler(&mut m, &[("▶️", yazi, &url)]);
    m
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
    /// Sunucu → (genel bildirim kanalı, platform → kanal).
    fn bildirim_hedefleri(
        &self,
    ) -> HashMap<String, (Option<String>, HashMap<&'static str, String>)> {
        let d = self.durum();
        let mut m: HashMap<String, (Option<String>, HashMap<&'static str, String>)> =
            HashMap::new();
        let mut idler: Vec<(&String, &super::Kanal)> = d.kanallar.iter().collect();
        idler.sort_by(|a, b| a.0.cmp(b.0));
        for (id, k) in idler {
            for p in ["youtube", "twitch", "kick", "x", "instagram"] {
                if platform_kanali_mi(&k.ad, k.tur, p) {
                    m.entry(k.sunucu.clone())
                        .or_default()
                        .1
                        .entry(p)
                        .or_insert_with(|| id.clone());
                }
            }
            if kanal_mi(&k.ad, k.tur) {
                let e = m.entry(k.sunucu.clone()).or_default();
                if e.0.is_none() {
                    e.0 = Some(id.clone());
                }
            }
        }
        m
    }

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
        let hedefler = self.bildirim_hedefleri();
        if hedefler.is_empty() {
            return Vec::new();
        }
        let liste = self.yayincilar();
        let mut mesajlar: Vec<(&'static str, Value)> = Vec::new();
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
                let p = if c.platform == "Twitch" {
                    "twitch"
                } else {
                    "kick"
                };
                mesajlar.push((p, canli_mesaji(&c)));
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
                        mesajlar.push(("youtube", youtube_mesaji(ad, g, &sayfa)));
                    }
                }
            }
        }
        if tur.is_multiple_of(3) {
            for (p, kimlik, ad) in liste
                .iter()
                .filter(|(p, _, _)| p == "x" || p == "instagram")
            {
                let Ok(xml) = al_metin(kimlik) else { continue };
                let (_, girdiler) = rss_akisi(&xml);
                for g in girdiler.iter().take(5).rev() {
                    let k = format!("rss:{p}:{}", g.id);
                    if !self.goruldu(&k) {
                        self.gor(&k);
                        let pl = if p == "x" { "x" } else { "instagram" };
                        mesajlar.push((pl, rss_mesaji(p, ad, g)));
                    }
                }
            }
        }
        let mut isler = Vec::new();
        for (genel, platformlar) in hedefler.values() {
            for (p, m) in &mesajlar {
                if let Some(kanal) = platformlar.get(p).or(genel.as_ref()) {
                    isler.push(Is::Yaz {
                        kanal: kanal.clone(),
                        govde: m.clone(),
                    });
                }
            }
        }
        isler
    }

    /// `/yayın ekle|çıkar|liste`; yanıt metni.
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
                    "x" | "instagram" => {
                        let g = girdi.trim();
                        if !g.starts_with("http") {
                            Err("X ve Instagram ücretsiz resmî erişim vermiyor. Hesabın RSS adresini yapıştır (rss.app ya da RSSHub gibi bir servisten; https://… ile başlar).".into())
                        } else {
                            match al_metin(g) {
                                Err(e) => Err(format!("RSS adresine ulaşılamadı: {e}")),
                                Ok(xml) => {
                                    let (ad, girdiler) = rss_akisi(&xml);
                                    if girdiler.is_empty() && ad.is_none() {
                                        Err("Bu adres bir RSS akışı gibi görünmüyor.".into())
                                    } else {
                                        for x in &girdiler {
                                            self.gor(&format!("rss:{platform}:{}", x.id));
                                        }
                                        Ok((
                                            g.to_string(),
                                            ad.unwrap_or_else(|| platform.to_string()),
                                        ))
                                    }
                                }
                            }
                        }
                    }
                    _ => Err("Platform youtube, twitch, kick, x ya da instagram olmalı.".into()),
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
                    None => "Listede böyle bir yayıncı yok. `/yayın liste` ile bak.".into(),
                }
            }
            _ => {
                let l = self.yayincilar();
                if l.is_empty() {
                    format!("Takip edilen yayıncı yok. `/yayın ekle platform:youtube kanal:youtube.com/@ad` gibi ekle; {nereye}.")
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
    let kanal = json!({ "type": 3, "name": "kanal", "description": "Kanal adresi ya da adı (X/Instagram için RSS adresi)",
                        "required": true, "max_length": 300 });
    json!({
        "name": "yayın",
        "type": 1,
        "description": "Canlı yayın, yeni video ve sosyal medya paylaşım bildirimleri",
        "contexts": [0],
        "default_member_permissions": "16",
        "options": [
            { "type": 1, "name": "ekle", "description": "Yayıncıyı takibe al", "options": [
                { "type": 3, "name": "platform", "description": "Nerede yayın yapıyor?", "required": true,
                  "choices": [
                    { "name": "YouTube", "value": "youtube" },
                    { "name": "Twitch", "value": "twitch" },
                    { "name": "Kick", "value": "kick" },
                    { "name": "X (RSS adresiyle)", "value": "x" },
                    { "name": "Instagram (RSS adresiyle)", "value": "instagram" } ] },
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
    fn rss_ve_atom_okunur() {
        let rss = r#"<rss><channel><title>GMID (@gmid) / X</title>
          <item><title><![CDATA[Yeni güncelleme çıktı!]]></title><link>https://x.com/gmid/status/1</link>
          <guid>https://x.com/gmid/status/1</guid><description><![CDATA[<p>Yeni güncelleme &amp; çıktı!</p><img src="https://pbs.twimg.com/a.jpg">]]></description></item>
          <item><title>İkinci</title><link>https://x.com/gmid/status/0</link></item></channel></rss>"#;
        let (ad, g) = rss_akisi(rss);
        assert_eq!(ad.as_deref(), Some("GMID (@gmid) / X"));
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].ozet, "Yeni güncelleme & çıktı!");
        assert_eq!(g[0].resim.as_deref(), Some("https://pbs.twimg.com/a.jpg"));
        assert_eq!(g[1].id, "https://x.com/gmid/status/0");
        let atom = r#"<feed><title>Insta</title><entry><id>p1</id><title>Gönderi</title>
          <link rel="alternate" href="https://instagram.com/p/abc/"/><media:thumbnail url="https://cdn/x.jpg"/></entry></feed>"#;
        let (_, g) = rss_akisi(atom);
        assert_eq!(
            (g[0].id.as_str(), g[0].baglanti.as_str()),
            ("p1", "https://instagram.com/p/abc/")
        );
        assert_eq!(g[0].resim.as_deref(), Some("https://cdn/x.jpg"));
        let m = rss_mesaji("instagram", "GMID", &g[0]);
        assert_eq!(m["embeds"][0]["color"], 0xE1306C);
        assert!(
            platform_kanali_mi("📺│youtube", 0, "youtube") && platform_kanali_mi("twitter", 0, "x")
        );
        assert!(!platform_kanali_mi("youtube-sohbet", 0, "youtube"));
        assert!(kanal_mi("🔔│bildirimler", 0));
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
        assert_eq!(m["embeds"][0]["title"], "Selam");
        assert_eq!(m["components"][0]["components"][0]["label"], "Yayını izle");
        assert!(m["embeds"][0]["description"]
            .as_str()
            .unwrap()
            .contains("Just Chatting"));
    }
}
