// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Duyuru botu: kanallara kendiliğinden düşen kartlar. Kanal adla bulunur (yazı ya da duyuru kanalı):
//!
//! - **Ücretsiz oyunlar** ("ücretsiz-oyunlar", "bedava"…): GamerPower + Epic'in kendi listesi (uygulamadaki
//!   Fırsatlar ile aynı kaynaklar, anahtarsız). Saatte bir.
//! - **Yama notları** ("yama-notları", "patch"…): takip edilen oyunların resmî duyuruları: Steam (GetNewsForApp),
//!   LoL ve VALORANT (Riot'un haber sayfası), Fortnite (oyun içi duyurular, fortnite-api.com). Varsayılan CS2; `/yama ekle|çıkar|liste` (yalnız Kanalları Yönet izni olanlar). Yarım saatte bir.
//! - **GMID Tool güncellemeleri** ("gmid-güncelleme", "gmid-duyuru"): bu deponun en son GitHub sürümü. 3 saatte bir
//!   (her derleme sürüm olduğu için ara sürümler atlanır, yalnız en yenisi yazılır).
//!
//! Kart: çizilmiş büyük afiş (`afis`), üstü çizili eski fiyat, bitiş sayacı ve altında bağlantı düğmeleri.
//!
//! Görülenler `bot_gorulen` tablosunda; bir kaynağa ilk bakışta mevcutlar sessizce "görüldü" sayılır (kanal yağmuru olmasın).

use super::afis::{self, Afis, Kart};
use super::{kayit, Bot, Is};
use serde_json::{json, Value};
use std::time::Duration;

const GAMERPOWER: &str = "https://www.gamerpower.com/api/giveaways?type=game";
const EPIC: &str = "https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions?locale=tr&country=TR&allowCountries=TR";
const GMID_SURUM: &str =
    "https://api.github.com/repos/BalamanMerkut/GMID--Personel_Tool/releases/latest";
const GMID_INDIR: &str = "https://github.com/BalamanMerkut/GMID--Personel_Tool/releases/latest/download/GMID-Tool-Kurulum.exe";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tur {
    Ucretsiz,
    Yama,
    Gmid,
}

/// Kanal adından duyuru türü (yazı: 0, duyuru: 5).
pub fn kanal_turu(ad: &str, tur: u64) -> Option<Tur> {
    if tur != 0 && tur != 5 {
        return None;
    }
    let ad = ad.to_lowercase();
    let var = |l: &[&str]| l.iter().any(|x| ad.contains(x));
    if var(&["gmid-güncelleme", "gmid-guncelleme", "gmid-duyuru"]) {
        Some(Tur::Gmid)
    } else if var(&["ücretsiz", "ucretsiz", "bedava", "free-game"]) {
        Some(Tur::Ucretsiz)
    } else if var(&["yama", "patch"]) {
        Some(Tur::Yama)
    } else {
        None
    }
}

// ---------------------------------------------------------------- Ücretsiz oyunlar

#[derive(Clone, Debug, PartialEq)]
pub struct Hediye {
    pub id: String,
    pub ad: String,
    pub magaza: &'static str,
    pub deger: Option<String>,
    pub resim: Option<String>,
    pub url: String,
    /// Oyunun kısa tanıtımı (Türkçe varsa).
    pub tanitim: Option<String>,
    /// Bitiş (unix saniye).
    pub bitis: Option<i64>,
}

fn magaza(platformlar: &str, ad: &str) -> &'static str {
    let p = format!("{platformlar} {ad}").to_lowercase();
    let var = |s: &str| p.contains(s);
    if var("epic") {
        "Epic Games"
    } else if var("steam") {
        "Steam"
    } else if var("gog") {
        "GOG"
    } else if var("ubisoft") || var("uplay") {
        "Ubisoft"
    } else if var("origin") || var("ea app") {
        "EA"
    } else if var("prime") || var("amazon") {
        "Prime Gaming"
    } else if var("itch") {
        "itch.io"
    } else if var("battle.net") {
        "Battle.net"
    } else if var("playstation") || var("ps4") || var("ps5") {
        "PlayStation"
    } else if var("xbox") {
        "Xbox"
    } else {
        ""
    }
}

/// "Sniper Elite 4 (Epic Games) Giveaway" → "Sniper Elite 4"
fn ad_temizle(t: &str) -> String {
    let mut s = t.trim().to_string();
    for son in [" Key Giveaway", " Giveaway", " giveaway", " (Steam Key)"] {
        if let Some(x) = s.strip_suffix(son) {
            s = x.trim().to_string();
        }
    }
    if s.ends_with(')') {
        if let Some(i) = s.rfind(" (") {
            let ic = s[i + 2..s.len() - 1].to_lowercase();
            if [
                "epic",
                "steam",
                "gog",
                "ubisoft",
                "origin",
                "itch",
                "prime",
                "xbox",
                "playstation",
            ]
            .iter()
            .any(|k| ic.contains(k))
            {
                s.truncate(i);
            }
        }
    }
    s
}

/// Rastgele sitelerin anahtar dağıtımları (Alienware, Gleam…) değil, mağazanın kendi ücretsizleri.
fn guvenilir(metin: &str) -> bool {
    let t = metin.to_lowercase();
    !["alienware", "steelseries", "keyhub", "gleam", "mobile"]
        .iter()
        .any(|k| t.contains(k))
}

pub fn gamerpower(v: &Value) -> Vec<Hediye> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter(|g| {
            g["status"]
                .as_str()
                .is_none_or(|s| s.eq_ignore_ascii_case("active"))
        })
        .filter_map(|g| {
            let ham = g["title"].as_str()?;
            let platform = g["platforms"].as_str().unwrap_or("");
            let hakkinda = format!(
                "{ham} {} {}",
                g["description"].as_str().unwrap_or(""),
                g["instructions"].as_str().unwrap_or("")
            );
            let m = magaza(platform, ham);
            if m.is_empty() || !guvenilir(&hakkinda) {
                return None;
            }
            Some(Hediye {
                id: format!(
                    "gp-{}",
                    g["id"]
                        .as_i64()
                        .map(|i| i.to_string())
                        .or_else(|| g["id"].as_str().map(String::from))?
                ),
                ad: ad_temizle(ham),
                magaza: m,
                deger: g["worth"]
                    .as_str()
                    .filter(|w| !w.is_empty() && !w.eq_ignore_ascii_case("n/a"))
                    .map(String::from),
                resim: g["image"].as_str().map(String::from),
                url: g["open_giveaway_url"]
                    .as_str()
                    .or(g["gamerpower_url"].as_str())?
                    .to_string(),
                tanitim: None,
                bitis: g["end_date"].as_str().and_then(kayit::unix),
            })
        })
        .collect()
}

/// Epic'in şu an ücretsiz olanları.
pub fn epic(v: &Value, simdi: i64) -> Vec<Hediye> {
    let mut out = Vec::new();
    for e in v["data"]["Catalog"]["searchStore"]["elements"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let Some(ad) = e["title"].as_str() else {
            continue;
        };
        let donem = e["promotions"]["promotionalOffers"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|o| o["promotionalOffers"].as_array().into_iter().flatten())
            .filter(|o| o["discountSetting"]["discountPercentage"].as_i64() == Some(0))
            .map(|o| {
                (
                    o["startDate"].as_str().and_then(kayit::unix),
                    o["endDate"].as_str().and_then(kayit::unix),
                )
            })
            .find(|(b, s)| b.is_none_or(|b| b <= simdi) && s.is_none_or(|s| s > simdi));
        let Some((_, bitis)) = donem else { continue };
        let slug = e["offerMappings"][0]["pageSlug"]
            .as_str()
            .or(e["catalogNs"]["mappings"][0]["pageSlug"].as_str())
            .or(e["productSlug"].as_str())
            .map(|s| s.trim_end_matches("/home").to_string())
            .filter(|s| !s.is_empty());
        let resim = ["OfferImageWide", "DieselStoreFrontWide", "Thumbnail"]
            .iter()
            .find_map(|k| {
                e["keyImages"]
                    .as_array()?
                    .iter()
                    .find(|i| i["type"].as_str() == Some(k))?["url"]
                    .as_str()
                    .map(String::from)
            });
        out.push(Hediye {
            id: format!("epic-{}", e["id"].as_str().unwrap_or(ad)),
            ad: ad.to_string(),
            magaza: "Epic Games",
            deger: e["price"]["totalPrice"]["fmtPrice"]["originalPrice"]
                .as_str()
                .filter(|p| *p != "0" && !p.is_empty())
                .map(String::from),
            resim,
            url: match slug {
                Some(s) => format!("https://store.epicgames.com/tr/p/{s}"),
                None => "https://store.epicgames.com/tr/free-games".into(),
            },
            // Epic'te tanıtım yoksa oyunun adı yazılı gelir.
            tanitim: e["description"]
                .as_str()
                .map(|t| temizle(t, 220))
                .filter(|t| t.chars().count() > 20 && t != ad),
            bitis,
        });
    }
    out
}

fn sade(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Epic'in kendi kaydı önce; aynı oyun (aynı mağazada) bir kez.
pub fn birlestir(epic: Vec<Hediye>, diger: Vec<Hediye>) -> Vec<Hediye> {
    let mut out: Vec<Hediye> = Vec::new();
    for h in epic.into_iter().chain(diger) {
        if !out
            .iter()
            .any(|x| x.magaza == h.magaza && sade(&x.ad) == sade(&h.ad))
        {
            out.push(h);
        }
    }
    out
}

fn magaza_rengi(m: &str) -> [u8; 3] {
    match m {
        "Steam" => [0x66, 0xC0, 0xF4],
        "GOG" => [0xA8, 0x55, 0xF7],
        "Ubisoft" => [0x3B, 0x82, 0xF6],
        "EA" => [0xFF, 0x4B, 0x4B],
        "Prime Gaming" => [0x00, 0xA8, 0xE1],
        "itch.io" => [0xFA, 0x5C, 0x5C],
        "PlayStation" => [0x2E, 0x6D, 0xF6],
        "Xbox" => [0x3C, 0xC2, 0x3C],
        _ => [0xF2, 0xF3, 0xF5],
    }
}

/// "$29.99" → "$29,99"
fn fiyat(d: &str) -> String {
    d.trim().replace('.', ",")
}

pub fn hediye_mesaji(h: &Hediye) -> Value {
    let mut satir = vec![match &h.deger {
        Some(d) => format!("~~{}~~ → **ÜCRETSİZ**", fiyat(d)),
        None => "**ÜCRETSİZ**".to_string(),
    }];
    satir.push(match h.bitis {
        Some(b) => format!("⏳ <t:{b}:R> bitiyor · <t:{b}:f>"),
        None => "⏳ Bitiş tarihi belirtilmemiş, geç kalmayın".to_string(),
    });
    satir.push("♾️ Alınca hesabınızda **sonsuza dek** kalır".into());
    if let Some(t) = &h.tanitim {
        satir.push(format!("\n> {t}"));
    }
    let mut gomulu = json!({
        "title": h.ad,
        "url": h.url,
        "description": satir.join("\n"),
    });
    if let Some(r) = &h.resim {
        gomulu["image"] = json!({ "url": r });
    }
    let mut m = json!({ "embeds": [gomulu], "allowed_mentions": { "parse": [] } });
    let yazi = match h.magaza {
        "" => "Hemen al".to_string(),
        x => format!("{x} sayfasında al"),
    };
    afis::dugmeler(&mut m, &[("🎁", &yazi, &h.url)]);
    m
}

fn hediye_afisi(h: &Hediye) -> Afis {
    Afis {
        gorseller: h.resim.clone().into_iter().collect(),
        ust: h.magaza.to_string(),
        renk: magaza_rengi(h.magaza),
        baslik: h.ad.clone(),
        vurgu: "ÜCRETSİZ".into(),
        eski_fiyat: h.deger.as_deref().map(fiyat),
        sag: h.bitis.map(|b| format!("Son gün {}", afis::gun(b))),
        usak: false,
    }
}

// ---------------------------------------------------------------- Yama notları

#[derive(Clone, Debug, PartialEq)]
pub struct Haber {
    pub gid: String,
    pub baslik: String,
    pub url: String,
    pub tarih: i64,
    pub ozet: String,
    pub tur: &'static str,
    /// Duyurunun kendi görseli (yoksa Steam kapağı).
    pub gorsel: Option<String>,
}

/// Steam'de olmayan oyunlar: (kimlik, ad, haber sayfası, arama adları). Steam kimlikleri 10'dan başlar.
const OZEL: [(u64, &str, &str, &[&str]); 3] = [
    (
        1,
        "League of Legends",
        "https://www.leagueoflegends.com/tr-tr/news/",
        &["lol", "league of legends", "league"],
    ),
    (
        2,
        "VALORANT",
        "https://playvalorant.com/tr-tr/news/",
        &["valorant", "valo"],
    ),
    (
        FORTNITE,
        "Fortnite",
        "https://fortnite-api.com/v2/news/br?language=tr",
        &["fortnite", "fn"],
    ),
];
const FORTNITE: u64 = 3;

/// Steam haber metnini (BBCode/HTML) kısa bir özete çevirir.
pub fn temizle(metin: &str, en_cok: usize) -> String {
    let mut out = String::with_capacity(metin.len());
    let (mut koseli, mut acili) = (0usize, 0usize);
    for c in metin.chars() {
        match c {
            '[' => koseli += 1,
            ']' if koseli > 0 => koseli -= 1,
            '<' => acili += 1,
            '>' if acili > 0 => acili -= 1,
            _ if koseli == 0 && acili == 0 => out.push(c),
            _ => {}
        }
    }
    let s = out
        .split_whitespace()
        .filter(|w| !w.starts_with("http") && !w.starts_with("{STEAM_") && !w.starts_with("www."))
        .collect::<Vec<_>>()
        .join(" ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    if s.chars().count() <= en_cok {
        return s;
    }
    let kes: String = s.chars().take(en_cok).collect();
    let kes = kes
        .rsplit_once(' ')
        .map_or(kes.as_str(), |(a, _)| a)
        .trim_end_matches(['.', ',', ';', ':']);
    format!("{kes}…")
}

/// Haber metni → okunur satırlar: maddeler "•" ile, başlıklar kalın; en çok 8 satır.
fn maddele(metin: &str, en_cok: usize) -> String {
    let mut t = metin.replace("[*]", "\n• ").replace("<li>", "\n• ");
    for k in ["[/h1]", "[/h2]", "[/h3]", "</h1>", "</h2>", "</h3>"] {
        t = t.replace(k, "\u{1}\n");
    }
    for k in [
        "[p]", "[/p]", "[list]", "[/list]", "[h1]", "[h2]", "[h3]", "<p>", "</p>", "<br>", "<br/>",
        "<br />", "<ul>", "</ul>", "<h1>", "<h2>", "<h3>",
    ] {
        t = t.replace(k, "\n");
    }
    let mut out: Vec<String> = Vec::new();
    let (mut boy, mut madde) = (0, false);
    let mut kalan = false;
    for l in t.lines() {
        let baslik = l.contains('\u{1}');
        let mut l = temizle(&l.replace('\u{1}', ""), 180);
        if l == "•" {
            // "[*][p]yazı[/p]": madde işareti sonraki satıra ait.
            madde = true;
            continue;
        }
        if !l.chars().any(char::is_alphanumeric) {
            continue;
        }
        if std::mem::take(&mut madde) {
            l = format!("• {l}");
        }
        if baslik {
            l = format!("**{l}**");
        }
        boy += l.chars().count();
        if out.len() >= 8 || (boy > en_cok && !out.is_empty()) {
            kalan = true;
            break;
        }
        out.push(l);
    }
    // Altında maddesi kalmayan başlık yarım durur.
    if kalan && out.last().is_some_and(|l| l.starts_with("**")) {
        out.pop();
    }
    if kalan {
        out.push("*… devamı duyuruda*".into());
    }
    out.join("\n")
}

fn haber_turu(baslik: &str, govde: &str, etiketler: &[&str]) -> &'static str {
    let t = baslik.to_lowercase();
    let hepsi = format!("{t} {}", govde.to_lowercase());
    if hepsi.contains("twitch drop") || t.contains("drops") {
        "drops"
    } else if ["season", "sezon", "battle pass", "operation", "episode"]
        .iter()
        .any(|k| t.contains(k))
    {
        "sezon"
    } else if etiketler.contains(&"patchnotes")
        || ["patch", "update", "hotfix", "güncelleme", "yama"]
            .iter()
            .any(|k| t.contains(k))
    {
        "yama"
    } else {
        "haber"
    }
}

/// GetNewsForApp → eskiden yeniye resmî duyurular.
pub fn steam_haberleri(v: &Value) -> Vec<Haber> {
    let mut out: Vec<Haber> = v["appnews"]["newsitems"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|i| i["feedname"].as_str() == Some("steam_community_announcements"))
        .filter_map(|i| {
            let baslik = i["title"].as_str()?.trim().to_string();
            let govde = i["contents"].as_str().unwrap_or("");
            let etiketler: Vec<&str> = i["tags"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str())
                .collect();
            Some(Haber {
                gid: i["gid"].as_str()?.to_string(),
                tur: haber_turu(&baslik, govde, &etiketler),
                url: i["url"].as_str().unwrap_or("").to_string(),
                tarih: i["date"].as_i64().unwrap_or(0),
                ozet: maddele(govde, 700),
                baslik,
                gorsel: None,
            })
        })
        .collect();
    out.sort_by_key(|h| h.tarih);
    out
}

/// Riot haber sayfasının içindeki veri → eskiden yeniye son 10 haber (ürün satışı ve espor hariç).
pub fn riot_haberleri(html: &str, sayfa: &str) -> Vec<Haber> {
    let veri = html
        .split_once("id=\"__NEXT_DATA__\"")
        .and_then(|(_, k)| k.split_once('>'))
        .and_then(|(_, k)| k.split_once("</script>"))
        .and_then(|(j, _)| serde_json::from_str::<Value>(j).ok())
        .unwrap_or_default();
    let kok = sayfa.split('/').take(3).collect::<Vec<_>>().join("/");
    let mut out: Vec<Haber> = veri["props"]["pageProps"]["page"]["blades"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["type"] == "articleCardGrid")
        .flat_map(|b| b["items"].as_array().into_iter().flatten())
        .filter(|i| {
            !["merch", "riotstore", "esports"]
                .contains(&i["category"]["machineName"].as_str().unwrap_or(""))
        })
        .filter_map(|i| {
            let baslik = i["title"].as_str()?.trim().to_string();
            let adres = i["action"]["payload"]["url"].as_str().unwrap_or("");
            Some(Haber {
                gid: i["analytics"]["contentId"].as_str()?.to_string(),
                tur: haber_turu(&baslik, "", &[]),
                url: if adres.starts_with('/') {
                    format!("{kok}{adres}")
                } else {
                    adres.to_string()
                },
                tarih: kayit::unix(i["publishedAt"].as_str()?)?,
                ozet: temizle(i["description"]["body"].as_str().unwrap_or(""), 350),
                gorsel: i["media"]["url"].as_str().map(|u| {
                    if u.contains('?') {
                        format!("{u}&w=1200")
                    } else {
                        u.to_string()
                    }
                }),
                baslik,
            })
        })
        .collect();
    out.sort_by_key(|h| h.tarih);
    out.split_off(out.len().saturating_sub(10))
}

/// Fortnite'ın oyun içi duyuruları.
pub fn fortnite_haberleri(v: &Value) -> Vec<Haber> {
    let tarih = v["data"]["date"]
        .as_str()
        .and_then(kayit::unix)
        .unwrap_or(0);
    let mut out: Vec<Haber> = v["data"]["motds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["hidden"] != true)
        .filter_map(|m| {
            let baslik = m["title"].as_str()?.trim().to_string();
            // Bazı kartların başlığı yalnız "-" (salt görsel).
            if !baslik.chars().any(char::is_alphanumeric) {
                return None;
            }
            Some(Haber {
                gid: m["id"].as_str()?.to_string(),
                tur: haber_turu(&baslik, "", &[]),
                url: "https://www.fortnite.com/news?lang=tr".into(),
                tarih,
                ozet: temizle(m["body"].as_str().unwrap_or(""), 350),
                gorsel: m["image"].as_str().map(str::to_string),
                baslik,
            })
        })
        .collect();
    // Oyundaki ilk kart en önemlisi: "eskiden yeniye" sırada sona gelir.
    out.reverse();
    out
}

/// Türün (simgesi, adı, afişteki etiketi).
fn tur_adi(tur: &str) -> (&'static str, &'static str, &'static str) {
    match tur {
        "yama" => ("🛠️", "Yama notları", "YAMA NOTLARI"),
        "sezon" => ("🏆", "Yeni sezon", "YENİ SEZON"),
        "drops" => ("🎁", "Ödül etkinliği", "ÖDÜL ETKİNLİĞİ"),
        _ => ("📰", "Duyuru", "DUYURU"),
    }
}

pub fn haber_mesaji(oyun: &str, appid: u64, h: &Haber) -> Value {
    let (simge, ne, _) = tur_adi(h.tur);
    let mut aciklama = format!("{simge} **{oyun}** · {ne}");
    if h.tarih > 0 {
        aciklama += &format!(" · <t:{}:R>", h.tarih);
    }
    if !h.ozet.is_empty() {
        aciklama += &format!("\n\n{}", h.ozet);
    }
    let mut gomulu = json!({
        "title": h.baslik.chars().take(240).collect::<String>(),
        "description": aciklama,
        "image": { "url": h.gorsel.clone().unwrap_or_else(|| steam_gorseli(appid, "header")) },
    });
    if h.url.starts_with("http") {
        gomulu["url"] = json!(h.url);
    }
    let mut m = json!({ "embeds": [gomulu], "allowed_mentions": { "parse": [] } });
    let magaza = format!("https://store.steampowered.com/app/{appid}");
    let mut d = vec![("📖", "Tamamını oku", h.url.as_str())];
    if appid >= 10 {
        d.push(("🎮", "Steam sayfası", magaza.as_str()));
    }
    afis::dugmeler(&mut m, &d);
    m
}

fn steam_gorseli(appid: u64, ad: &str) -> String {
    format!("https://cdn.akamai.steamstatic.com/steam/apps/{appid}/{ad}.jpg")
}

fn haber_afisi(oyun: &str, appid: u64, h: &Haber) -> Afis {
    let mut gorseller: Vec<String> = h.gorsel.clone().into_iter().collect();
    if appid >= 10 {
        gorseller.push(steam_gorseli(appid, "library_hero"));
        gorseller.push(steam_gorseli(appid, "header"));
    }
    Afis {
        gorseller,
        ust: oyun.to_string(),
        renk: match h.tur {
            "yama" => [0xF5, 0xB8, 0x41],
            "sezon" => [0xB0, 0x7C, 0xF0],
            "drops" => [0x55, 0xC2, 0x6B],
            _ => [0xB5, 0xBA, 0xC1],
        },
        baslik: h.baslik.clone(),
        vurgu: tur_adi(h.tur).2.into(),
        sag: (h.tarih > 0).then(|| afis::gun(h.tarih)),
        ..Default::default()
    }
}

/// GMID çerçevesi: altın kenar, "GMID Malikânesi · bölüm" başlığı ve alt bilgi (logo varsa ikonlu).
pub fn cercevele(mut m: Value, bolum: &str, logo: Option<&str>) -> Value {
    if let Some(e) = m["embeds"].get_mut(0) {
        e["color"] = json!(0xE3C270);
        let mut yazar = json!({ "name": format!("GMID Malikânesi · {bolum}") });
        let mut alt = json!({ "text": "GMID Malikânesi · şömine başında iyi eğlenceler, efendim" });
        if let Some(l) = logo {
            yazar["icon_url"] = json!(l);
            alt["icon_url"] = json!(l);
        }
        e["author"] = yazar;
        e["footer"] = alt;
    }
    m
}

fn hediye_karti(h: &Hediye, logo: Option<&str>) -> Kart {
    let m = cercevele(hediye_mesaji(h), "Ücretsiz oyun", logo);
    afis::hazirla(m, &hediye_afisi(h))
}

fn haber_karti(oyun: &str, appid: u64, h: &Haber, logo: Option<&str>) -> Kart {
    let m = cercevele(haber_mesaji(oyun, appid, h), tur_adi(h.tur).1, logo);
    afis::hazirla(m, &haber_afisi(oyun, appid, h))
}

/// Steam mağaza aramasının ilk sonucu: (appid, ad).
pub fn steam_arama(v: &Value) -> Option<(u64, String)> {
    let i = v["items"].as_array()?.first()?;
    Some((i["id"].as_u64()?, i["name"].as_str()?.to_string()))
}

// ---------------------------------------------------------------- GMID Tool güncellemeleri

/// GitHub "en son sürüm" → (etiket, mesaj, afiş).
pub fn gmid_mesaji(v: &Value) -> Option<(String, Value, Afis)> {
    let etiket = v["tag_name"].as_str()?.to_string();
    let govde = v["body"].as_str().unwrap_or("");
    // Kayıt mesajının ilk satırı başlık, gerisi madde madde; imza satırları atılır.
    let mut satirlar = govde.lines().map(str::trim).filter(|l| {
        !l.is_empty() && !l.starts_with("Co-Authored-By") && !l.starts_with("Claude-Session")
    });
    let baslik = satirlar.next().unwrap_or("Yeni sürüm").to_string();
    // Satır sonuna sarılmış maddeler birleşir.
    let mut maddeler: Vec<String> = Vec::new();
    for l in satirlar {
        match maddeler.last_mut() {
            Some(son) if !l.starts_with("- ") => {
                son.push(' ');
                son.push_str(l);
            }
            _ => maddeler.push(l.to_string()),
        }
    }
    let ayrinti = maddeler.into_iter().take(8).collect::<Vec<_>>().join("\n");
    let ayrinti = temizle_satir(&ayrinti, 1200);
    let derleme = etiket.trim_start_matches("build-");
    // "v0.306: Başlık" → "Başlık"
    let kisa = match baslik.split_once(": ") {
        Some((v, k)) if v.starts_with('v') => k.to_string(),
        _ => baslik,
    };
    let sayfa = v["html_url"].as_str().unwrap_or(GMID_INDIR);
    let mut m = json!({
        "embeds": [{
            "title": format!("GMID Tool · Sürüm {derleme}"),
            "description": format!(
                "**{kisa}**\n{ayrinti}\n\n💡 Yüklüyse uygulama kendisi günceller."
            ),
            "url": sayfa,
        }],
        "allowed_mentions": { "parse": [] },
    });
    afis::dugmeler(
        &mut m,
        &[("⬇️", "İndir", GMID_INDIR), ("📜", "Sürüm sayfası", sayfa)],
    );
    let a = Afis {
        ust: "GMID Tool".into(),
        renk: [0xE3, 0xC2, 0x70],
        baslik: kisa,
        vurgu: "YENİ SÜRÜM".into(),
        sag: Some(format!("Sürüm {derleme}")),
        usak: true,
        ..Default::default()
    };
    Some((etiket, m, a))
}

fn temizle_satir(s: &str, en_cok: usize) -> String {
    let mut t: String = s.chars().take(en_cok).collect();
    if s.chars().count() > en_cok {
        t.push('…');
    }
    t
}

// ---------------------------------------------------------------- Ağ ve kayıt

pub(super) fn ajan() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .http_status_as_error(false)
        .build()
        .into()
}

pub(super) fn al(url: &str) -> Result<Value, String> {
    // Uygulamayla ortak kaynaklar depodan: aynı şey iki kez çekilmez.
    if let Some(r) = crate::veri::getir(url) {
        return r.and_then(|m| serde_json::from_str(&m).map_err(|e| e.to_string()));
    }
    let mut r = ajan()
        .get(url)
        .header("User-Agent", "gmid-sunucu")
        .header("Accept", "application/json")
        .call()
        .map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("HTTP {}", r.status().as_u16()));
    }
    r.body_mut()
        .with_config()
        .limit(16 * 1024 * 1024)
        .read_json()
        .map_err(|e| e.to_string())
}

/// Sayfa / RSS metni (YouTube için tarayıcı gibi görünür, çerez onayı geçilir).
pub(super) fn al_metin(url: &str) -> Result<String, String> {
    if let Some(r) = crate::veri::getir(url) {
        return r;
    }
    let mut r = ajan()
        .get(url)
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36",
        )
        .header("Accept-Language", "tr-TR,tr;q=0.9,en;q=0.8")
        .header("Cookie", "CONSENT=YES+")
        .call()
        .map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("HTTP {}", r.status().as_u16()));
    }
    r.body_mut()
        .with_config()
        .limit(8 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())
}

fn haberler(appid: u64) -> Result<Vec<Haber>, String> {
    if let Some((_, _, sayfa, _)) = OZEL.iter().find(|o| o.0 == appid) {
        return if appid == FORTNITE {
            al(sayfa).map(|v| fortnite_haberleri(&v))
        } else {
            al_metin(sayfa).map(|h| riot_haberleri(&h, sayfa))
        };
    }
    al(&format!(
        "https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/?appid={appid}&count=10&maxlength=0&feeds=steam_community_announcements"
    ))
    .map(|v| steam_haberleri(&v))
}

impl Bot {
    pub(super) fn goruldu(&self, anahtar: &str) -> bool {
        self.s
            .db()
            .0
            .query_row(
                "SELECT 1 FROM bot_gorulen WHERE anahtar = ?1",
                [anahtar],
                |_| Ok(()),
            )
            .is_ok()
    }

    pub(super) fn gor(&self, anahtar: &str) {
        let _ = self.s.db().0.execute(
            "INSERT OR IGNORE INTO bot_gorulen (anahtar, zaman) VALUES (?1, ?2)",
            rusqlite::params![anahtar, crate::db::simdi()],
        );
    }

    /// Bu önekle hiç kayıt yok mu (kaynağa ilk bakış).
    pub(super) fn ilk_bakis(&self, onek: &str) -> bool {
        self.s
            .db()
            .0
            .query_row(
                "SELECT 1 FROM bot_gorulen WHERE anahtar >= ?1 AND anahtar < ?2 LIMIT 1",
                [onek.to_string(), format!("{onek}\u{10FFFF}")],
                |_| Ok(()),
            )
            .is_err()
    }

    /// Her Discord sunucusunda bu türün kanalı (birden çoksa ilki).
    fn duyuru_kanallari(&self, tur: Tur) -> Vec<String> {
        let d = self.durum();
        let mut bulunan: std::collections::HashMap<&str, &str> = Default::default();
        for (id, k) in &d.kanallar {
            if kanal_turu(&k.ad, k.tur) == Some(tur) {
                let e = bulunan.entry(k.sunucu.as_str()).or_insert(id.as_str());
                if id.as_str() < *e {
                    *e = id.as_str();
                }
            }
        }
        bulunan.values().map(|s| s.to_string()).collect()
    }

    fn yazilacak(&self, tur: Tur, mesajlar: Vec<Kart>, isler: &mut Vec<Is>) {
        for kanal in self.duyuru_kanallari(tur) {
            for m in &mesajlar {
                isler.push(Is::YazAfis {
                    kanal: kanal.clone(),
                    kart: m.clone(),
                });
            }
        }
    }

    pub(super) fn kart_gonder(&self, kanal: &str, (m, png): &Kart) -> Result<(), String> {
        self.rest.duyur(
            kanal,
            m.clone(),
            png.clone().map(|p| (afis::DOSYA, p)),
            std::time::Duration::from_secs(24 * 3600),
        )
    }

    pub(super) fn takip_edilen(&self) -> Vec<(u64, String)> {
        let db = self.s.db();
        let Ok(mut q) = db.0.prepare("SELECT appid, ad FROM bot_yama ORDER BY ad") else {
            return Vec::new();
        };
        q.query_map([], |r| Ok((r.get::<_, i64>(0)? as u64, r.get(1)?)))
            .map(|x| x.flatten().collect())
            .unwrap_or_default()
    }

    /// Kaynaklara bakar; yeni olanlar için kanallara yazılacak mesajlar. `tur_sayisi`: kaçıncı tur
    /// (yarım saatte bir artar): yamalar her tur, ücretsizler 2, GMID sürümü 6 turda bir.
    pub(super) fn duyuru_tara(&self, tur_sayisi: u64) -> Vec<Is> {
        let mut isler = Vec::new();
        let logo = self.logo();
        let _ = self.s.db().0.execute(
            "DELETE FROM bot_gorulen WHERE zaman > 0 AND zaman < ?1",
            [crate::db::simdi() - 180 * 24 * 3600 * 1000],
        );
        if !self.duyuru_kanallari(Tur::Yama).is_empty() {
            for (appid, ad) in self.takip_edilen() {
                let Ok(liste) = haberler(appid) else { continue };
                let onek = format!("yama:{appid}:");
                let ilk = self.ilk_bakis(&onek);
                let mut yeni = Vec::new();
                for h in liste {
                    let k = format!("{onek}{}", h.gid);
                    if !self.goruldu(&k) {
                        self.gor(&k);
                        if !ilk {
                            yeni.push(haber_karti(&ad, appid, &h, logo.as_deref()));
                        }
                    }
                }
                self.yazilacak(Tur::Yama, yeni, &mut isler);
            }
        }
        if tur_sayisi.is_multiple_of(2) && !self.duyuru_kanallari(Tur::Ucretsiz).is_empty() {
            let simdi = crate::db::simdi() / 1000;
            let e = al(EPIC).map(|v| epic(&v, simdi)).unwrap_or_default();
            let g = al(GAMERPOWER).map(|v| gamerpower(&v)).unwrap_or_default();
            let ilk = self.ilk_bakis("free:");
            let mut yeni = Vec::new();
            for h in birlestir(e, g) {
                let k = format!("free:{}", h.id);
                if !self.goruldu(&k) {
                    self.gor(&k);
                    if !ilk {
                        yeni.push(hediye_karti(&h, logo.as_deref()));
                    }
                }
            }
            self.yazilacak(Tur::Ucretsiz, yeni, &mut isler);
        }
        if tur_sayisi.is_multiple_of(6) && !self.duyuru_kanallari(Tur::Gmid).is_empty() {
            if let Some((etiket, m, a)) = al(GMID_SURUM).ok().as_ref().and_then(gmid_mesaji) {
                let k = format!("gmid:{etiket}");
                let ilk = self.ilk_bakis("gmid:");
                if !self.goruldu(&k) {
                    self.gor(&k);
                    if !ilk {
                        let m = cercevele(m, "Güncelleme", logo.as_deref());
                        self.yazilacak(Tur::Gmid, vec![afis::hazirla(m, &a)], &mut isler);
                    }
                }
            }
        }
        isler
    }

    /// GMID logosunun adresi (uygulama emojisi yüklendiyse).
    pub(super) fn logo(&self) -> Option<String> {
        self.muzikler[0]
            .emojiler
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get("gmid_logo")
            .map(|id| format!("https://cdn.discordapp.com/emojis/{id}.png"))
    }

    /// `/yama dene`: son duyuruyu GMID çerçevesiyle (görüldü saymadan) yeniden gönderir. Oyun yazılmazsa
    /// takipteki ilk oyunun yaması, güncel bir ücretsiz oyun ve son GMID sürümü: üç çerçeve birden.
    fn yama_dene(&self, oyun: &str) -> String {
        let logo = self.logo();
        let Some(yama_kanali) = self.duyuru_kanallari(Tur::Yama).first().cloned() else {
            return "\"yama-notları\" kanalı yok, efendim. `/yama ekle` ile bir oyun ekleyince kendim açarım.".into();
        };
        let gonder = |kanal: &str, m: &Kart| self.kart_gonder(kanal, m).is_ok();
        let o = oyun.trim();
        let hedef = if o.is_empty() {
            self.takip_edilen().into_iter().next()
        } else {
            let k = o.to_lowercase();
            self.takip_edilen()
                .into_iter()
                .find(|(id, ad)| id.to_string() == k || ad.to_lowercase().contains(&k))
                .or_else(|| steam_bul(o))
        };
        let mut olan = Vec::new();
        match hedef {
            Some((appid, ad)) => match haberler(appid).ok().and_then(|l| l.into_iter().last()) {
                Some(h) => {
                    let m = haber_karti(&ad, appid, &h, logo.as_deref());
                    if gonder(&yama_kanali, &m) {
                        olan.push(format!("**{ad}** yaması → <#{yama_kanali}>"));
                    }
                }
                None => olan.push(format!("**{ad}** için duyuru bulunamadı")),
            },
            None if !o.is_empty() => olan.push(format!("Steam'de \"{o}\" bulunamadı")),
            None => {}
        }
        if o.is_empty() {
            let simdi = crate::db::simdi() / 1000;
            let e = al(EPIC).map(|v| epic(&v, simdi)).unwrap_or_default();
            let g = al(GAMERPOWER).map(|v| gamerpower(&v)).unwrap_or_default();
            let kanal = self
                .duyuru_kanallari(Tur::Ucretsiz)
                .first()
                .cloned()
                .unwrap_or_else(|| yama_kanali.clone());
            if let Some(h) = birlestir(e, g).first() {
                if gonder(&kanal, &hediye_karti(h, logo.as_deref())) {
                    olan.push(format!("ücretsiz oyun **{}** → <#{kanal}>", h.ad));
                }
            }
            if let Some((_, m, a)) = al(GMID_SURUM).ok().as_ref().and_then(gmid_mesaji) {
                let kanal = self
                    .duyuru_kanallari(Tur::Gmid)
                    .first()
                    .cloned()
                    .unwrap_or_else(|| yama_kanali.clone());
                let m = cercevele(m, "Güncelleme", logo.as_deref());
                if gonder(&kanal, &afis::hazirla(m, &a)) {
                    olan.push(format!("GMID sürümü → <#{kanal}>"));
                }
            }
        }
        if olan.is_empty() {
            "Gönderecek bir duyuru bulamadım, efendim. `/yama dene oyun:Rust` gibi deneyin.".into()
        } else {
            format!("🧪 Deneme gönderildi, efendim:\n• {}", olan.join("\n• "))
        }
    }

    /// `/yama ekle|çıkar|liste|dene`; yanıt metni.
    pub(super) fn yama_komutu(&self, eylem: &str, oyun: &str) -> String {
        let kanal = self
            .duyuru_kanallari(Tur::Yama)
            .first()
            .map(|k| format!("<#{k}>"));
        match eylem {
            "dene" => self.yama_dene(oyun),
            "ekle" => {
                let o = oyun.trim();
                let bulunan = steam_bul(o);
                let Some((appid, ad)) = bulunan else {
                    return format!("Steam'de \"{o}\" bulunamadı. Steam mağazasındaki adını ya da sayı kimliğini (ör. 730) yaz.");
                };
                let _ = self.s.db().0.execute(
                    "INSERT OR REPLACE INTO bot_yama (appid, ad) VALUES (?1, ?2)",
                    rusqlite::params![appid as i64, ad],
                );
                // Eski duyurular yağmasın: şimdiye kadarkiler görüldü sayılır.
                for h in haberler(appid).unwrap_or_default() {
                    self.gor(&format!("yama:{appid}:{}", h.gid));
                }
                self.gor(&format!("yama:{appid}:+"));
                match kanal {
                    Some(k) => format!("✅ **{ad}** takipte; yeni duyuruları {k} kanalına düşecek."),
                    None => format!("✅ **{ad}** takipte. Duyuruların düşmesi için \"yama-notları\" adlı bir yazı kanalı aç."),
                }
            }
            "çıkar" => {
                let o = oyun.trim().to_lowercase();
                let hedef = self
                    .takip_edilen()
                    .into_iter()
                    .find(|(id, ad)| id.to_string() == o || ad.to_lowercase().contains(&o));
                match hedef {
                    Some((id, ad)) if !o.is_empty() => {
                        let _ = self
                            .s
                            .db()
                            .0
                            .execute("DELETE FROM bot_yama WHERE appid = ?1", [id as i64]);
                        format!("🗑️ **{ad}** takipten çıktı.")
                    }
                    _ => "Takip listesinde böyle bir oyun yok. `/yama liste` ile bak.".into(),
                }
            }
            _ => {
                let l = self.takip_edilen();
                if l.is_empty() {
                    "Takip edilen oyun yok. `/yama ekle oyun:Counter-Strike 2` gibi ekle.".into()
                } else {
                    let adlar: Vec<String> = l
                        .iter()
                        .map(|(id, ad)| {
                            if *id < 10 {
                                format!("• {ad}")
                            } else {
                                format!("• {ad} ({id})")
                            }
                        })
                        .collect();
                    format!(
                        "Takip edilen oyunlar{}:\n{}",
                        kanal.map(|k| format!(" → {k}")).unwrap_or_default(),
                        adlar.join("\n")
                    )
                }
            }
        }
    }
}

/// Oyunu adından ya da sayı kimliğinden bulur (önce Steam'de olmayanlar): (appid, ad).
fn steam_bul(o: &str) -> Option<(u64, String)> {
    let k = o.to_lowercase();
    if let Some(x) = OZEL
        .iter()
        .find(|x| x.3.contains(&k.as_str()) || x.0.to_string() == k)
    {
        return Some((x.0, x.1.to_string()));
    }
    if !o.is_empty() && o.chars().all(|c| c.is_ascii_digit()) {
        let id: u64 = o.parse().unwrap_or(0);
        al(&format!(
            "https://store.steampowered.com/api/appdetails?appids={id}&filters=basic&l=turkish"
        ))
        .ok()
        .and_then(|v| v[o]["data"]["name"].as_str().map(|n| (id, n.to_string())))
    } else {
        let mut q = String::new();
        for b in o.bytes() {
            if b.is_ascii_alphanumeric() {
                q.push(b as char);
            } else {
                q += &format!("%{b:02X}");
            }
        }
        al(&format!(
            "https://store.steampowered.com/api/storesearch/?l=turkish&cc=TR&term={q}"
        ))
        .ok()
        .as_ref()
        .and_then(steam_arama)
    }
}
/// `/yama` komutu (yalnız Kanalları Yönet izni olanlar görür).
pub fn komut() -> Value {
    let oyun = json!({ "type": 3, "name": "oyun", "description": "Oyunun adı: Steam oyunları, Valorant, LoL, Fortnite",
                       "required": true, "max_length": 80 });
    json!({
        "name": "yama",
        "type": 1,
        "description": "Yama notları kanalına düşecek oyunlar",
        "contexts": [0],
        "default_member_permissions": "16",
        "options": [
            { "type": 1, "name": "ekle", "description": "Oyunu takibe al", "options": [oyun.clone()] },
            { "type": 1, "name": "çıkar", "description": "Oyunu takipten çıkar", "options": [oyun] },
            { "type": 1, "name": "liste", "description": "Takip edilen oyunlar" },
            { "type": 1, "name": "dene", "description": "Geliştirici: son duyuruyu GMID çerçevesiyle yeniden gönder (görüldü sayılmaz)",
              "options": [{ "type": 3, "name": "oyun", "description": "Boş bırakılırsa yama + ücretsiz oyun + GMID sürümü", "max_length": 80 }] },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gmid_cercevesi() {
        let h = Haber {
            gid: "1".into(),
            baslik: "Patch 1.2".into(),
            url: "https://store.steampowered.com/news/1".into(),
            tarih: 1_700_000_000,
            ozet: "Düzeltmeler".into(),
            tur: "yama",
            gorsel: None,
        };
        let m = cercevele(
            haber_mesaji("Rust", 252490, &h),
            "Yama notları",
            Some("https://l/x.png"),
        );
        let e = &m["embeds"][0];
        assert_eq!(e["color"], 0xE3C270);
        assert_eq!(e["author"]["name"], "GMID Malikânesi · Yama notları");
        assert_eq!(e["footer"]["icon_url"], "https://l/x.png");
        assert!(e["image"]["url"]
            .as_str()
            .unwrap()
            .contains("/252490/header.jpg"));
        assert!(e["description"]
            .as_str()
            .unwrap()
            .starts_with("🛠️ **Rust** · Yama notları · <t:1700000000:R>\n\nDüzeltmeler"));
        assert_eq!(
            m["components"][0]["components"].as_array().unwrap().len(),
            1 + 1
        );
        assert!(
            cercevele(json!({ "embeds": [{}] }), "x", None)["embeds"][0]["author"]["icon_url"]
                .is_null()
        );
    }

    #[test]
    fn steam_disi_oyunlar() {
        assert_eq!(steam_bul("LoL"), Some((1, "League of Legends".into())));
        assert_eq!(steam_bul("Valorant"), Some((2, "VALORANT".into())));
        let html = r#"<script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"page":{"blades":[
          {"type":"articleCardGrid","items":[
          {"title":"VCT","category":{"machineName":"esports"},"analytics":{"contentId":"e"},"publishedAt":"2026-12-20T00:00:00.000Z"},
          {"title":"VALORANT 13.11 Yama Notları","category":{"machineName":"game_updates"},"analytics":{"contentId":"y"},
           "publishedAt":"2026-12-01T14:00:00.000Z","action":{"payload":{"url":"/tr-tr/news/x"}},"media":{"url":"https://c/a.png?t=V"}}
          ]}]}}}}</script>"#;
        let l = riot_haberleri(html, OZEL[1].2);
        assert_eq!((l.len(), l[0].tur), (1, "yama"));
        assert_eq!(l[0].url, "https://playvalorant.com/tr-tr/news/x");
        assert!(l[0].tarih > 1_790_000_000);
        let m = haber_mesaji("VALORANT", 2, &l[0]);
        assert_eq!(m["embeds"][0]["image"]["url"], "https://c/a.png?t=V&w=1200");
        let f = fortnite_haberleri(&json!({"data":{"date":"2026-12-22T14:00:44Z","motds":[
            {"id":"1","title":"Drop Day","body":"b","image":"https://i"},{"id":"2","title":"-","body":"-"}]}}));
        assert_eq!((f.len(), f[0].gorsel.as_deref()), (1, Some("https://i")));
    }

    /// Gerçek sayfalar (ağ ister): `cargo test riot_canli -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn riot_canli() {
        for o in OZEL {
            let l = haberler(o.0).unwrap();
            assert!(l.len() >= 3);
            let h = l.last().unwrap();
            println!("{} {} {} {:?}", o.1, h.baslik, h.url, h.gorsel);
        }
    }

    #[test]
    fn kanal_turleri() {
        assert_eq!(kanal_turu("🎁ücretsiz-oyunlar", 0), Some(Tur::Ucretsiz));
        assert_eq!(kanal_turu("yama-notları", 5), Some(Tur::Yama));
        assert_eq!(kanal_turu("gmid-güncelleme", 0), Some(Tur::Gmid));
        assert_eq!(kanal_turu("yama-notları", 2), None);
        assert_eq!(kanal_turu("genel", 0), None);
    }

    #[test]
    fn gamerpower_ve_epic_birlesir() {
        let gp = json!([
            { "id": 1, "title": "Sniper Elite 4 (Epic Games) Giveaway", "platforms": "PC, Epic Games Store",
              "worth": "$29.99", "image": "i.jpg", "open_giveaway_url": "https://g/1", "status": "Active",
              "end_date": "2026-12-24 15:00:00" },
            { "id": 2, "title": "Keyhub Game", "platforms": "PC, Steam", "description": "via Keyhub",
              "open_giveaway_url": "https://g/2", "status": "Active" },
            { "id": 3, "title": "Phone Game", "platforms": "Android", "open_giveaway_url": "https://g/3", "status": "Active" },
        ]);
        let g = gamerpower(&gp);
        assert_eq!(g.len(), 1);
        assert_eq!(
            (g[0].ad.as_str(), g[0].magaza),
            ("Sniper Elite 4", "Epic Games")
        );
        assert_eq!(g[0].bitis, kayit::unix("2026-12-24T15:00:00Z"));
        let ep = json!({ "data": { "Catalog": { "searchStore": { "elements": [
            { "id": "x", "title": "Sniper Elite 4", "productSlug": "sniper-elite-4",
              "promotions": { "promotionalOffers": [{ "promotionalOffers": [{
                  "startDate": "2026-12-17T16:00:00.000Z", "endDate": "2026-12-24T16:00:00.000Z",
                  "discountSetting": { "discountPercentage": 0 } }] }] } },
            { "id": "y", "title": "Gelecek", "promotions": { "promotionalOffers": [] } },
        ] } } } });
        let e = epic(&ep, kayit::unix("2026-12-21T00:00:00Z").unwrap());
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].url, "https://store.epicgames.com/tr/p/sniper-elite-4");
        let g_ilk = g[0].clone();
        let hepsi = birlestir(e, g);
        assert_eq!(hepsi.len(), 1);
        assert_eq!(hepsi[0].id, "epic-x");
        let gd = hediye_mesaji(&g_ilk)["embeds"][0]["description"].to_string();
        assert!(gd.contains("~~$29,99~~ → **ÜCRETSİZ**"));
        let a = hediye_afisi(&hepsi[0]);
        assert_eq!(a.sag.as_deref(), Some("Son gün 24 Aralık"));
        let m = hediye_mesaji(&hepsi[0]);
        assert_eq!(
            m["components"][0]["components"][0]["label"],
            "Epic Games sayfasında al"
        );
        assert!(m["embeds"][0]["description"]
            .as_str()
            .unwrap()
            .contains("bitiyor"));
    }

    #[test]
    fn steam_haberleri_ve_gmid_surumu() {
        let v = json!({ "appnews": { "newsitems": [
            { "gid": "2", "title": "Counter-Strike 2 Update", "contents": "[p]Fixed <b>bugs</b>[/p] https://x",
              "feedname": "steam_community_announcements", "date": 20, "url": "https://s/2", "tags": ["patchnotes"] },
            { "gid": "1", "title": "Basın", "contents": "x", "feedname": "pcgamer", "date": 10 },
            { "gid": "0", "title": "New Operation", "contents": "y", "feedname": "steam_community_announcements", "date": 5 },
        ] } });
        let h = steam_haberleri(&v);
        assert_eq!(
            h.iter().map(|x| x.gid.as_str()).collect::<Vec<_>>(),
            ["0", "2"]
        );
        assert_eq!(
            (h[0].tur, h[1].tur, h[1].ozet.as_str()),
            ("sezon", "yama", "Fixed bugs")
        );
        assert_eq!(
            maddele("[h2]Maps[/h2][list][*][p]Bir[/p][*]İki[/list]", 300),
            "**Maps**\n• Bir\n• İki"
        );
        let (etiket, m, a) = gmid_mesaji(&json!({ "tag_name": "build-261", "html_url": "https://r",
            "body": "v0.222: Duyuru botu\n\n- Ücretsiz oyunlar,\n  yamalar\n\nCo-Authored-By: X\nClaude-Session: y" })).unwrap();
        assert_eq!(etiket, "build-261");
        let d = m["embeds"][0]["description"].as_str().unwrap();
        assert!(d.starts_with("**Duyuru botu**\n- Ücretsiz oyunlar, yamalar\n"));
        assert!(!d.contains("Co-Authored"));
        assert_eq!(m["embeds"][0]["title"], "GMID Tool · Sürüm 261");
        assert_eq!(
            (a.baslik.as_str(), a.sag.as_deref()),
            ("Duyuru botu", Some("Sürüm 261"))
        );
        assert_eq!(
            steam_arama(&json!({ "items": [{ "id": 730, "name": "Counter-Strike 2" }] })),
            Some((730, "Counter-Strike 2".into()))
        );
    }
}
