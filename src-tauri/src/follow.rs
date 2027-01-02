// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Takip ettiğim oyunlar: her oyunun son 3 resmi duyurusu (yama notu, Twitch/Kick Drops, sezon).
//! Kaynak Steam'in herkese açık haber listesi (anahtar gerekmez); yalnız geliştiricinin kendi duyuruları alınır.
//! Steam'de olmayanlar [`OZEL`] kimlikleriyle: LoL ve VALORANT Riot'un Türkçe haber sayfasından, Fortnite oyunun
//! içindeki duyurulardan (fortnite-api.com).
//! Açılıştan 2 dk sonra ve 4 saatte bir denetlenir; yeni duyuru gelince Windows bildirimi çıkar.

use crate::db::Db;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const KEY: &str = "follow.games";
const NOTIFY_KEY: &str = "follow.toast";
/// Steam'de olmayan oyunlar: (kimlik, haber sayfası). Steam kimlikleri 10'dan başlar, çakışmaz.
pub const OZEL: [(i64, &str); 3] = [
    (1, "https://www.leagueoflegends.com/tr-tr/news/"),
    (2, "https://playvalorant.com/tr-tr/news/"),
    (3, "https://fortnite-api.com/v2/news/br?language=tr"),
];
const FORTNITE: i64 = 3;
const FORTNITE_SAYFA: &str = "https://www.fortnite.com/news?lang=tr";
/// Oyun başına tutulan duyuru sayısı: yenisi gelince en eskisi silinir.
pub const KEEP: usize = 3;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Update {
    pub gid: String,
    pub title: String,
    pub url: String,
    /// Unix saniye.
    pub date: i64,
    pub summary: String,
    /// patch | drops | season | news
    pub kind: String,
    /// Duyurunun görseli (Steam dışındakilerde).
    pub image: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Followed {
    pub appid: i64,
    pub name: String,
    pub updates: Vec<Update>,
    /// Son denetim (ms).
    pub checked: Option<i64>,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Follow {
    busy: AtomicBool,
}

pub fn list(db: &Db) -> Vec<Followed> {
    db.setting_json(KEY).unwrap_or_default()
}

fn save(app: &AppHandle, list: &[Followed]) -> Result<(), String> {
    let json = serde_json::to_string(list).map_err(|e| e.to_string())?;
    app.state::<Db>()
        .set_setting(KEY, &json)
        .map_err(|e| e.to_string())?;
    let _ = app.emit("follow-changed", ());
    Ok(())
}

/// Steam haber metnini (BBCode/HTML, resim yer tutucuları) okunur kısa bir özete çevirir.
pub fn clean(text: &str, max: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth_sq = 0usize;
    let mut depth_angle = 0usize;
    for c in text.chars() {
        match c {
            '[' => depth_sq += 1,
            ']' if depth_sq > 0 => depth_sq -= 1,
            '<' => depth_angle += 1,
            '>' if depth_angle > 0 => depth_angle -= 1,
            _ if depth_sq == 0 && depth_angle == 0 => out.push(c),
            _ => {}
        }
    }
    let words: Vec<&str> = out
        .split_whitespace()
        .filter(|w| !w.starts_with("http") && !w.starts_with("{STEAM_") && !w.starts_with("www."))
        .collect();
    let mut s = words.join(" ");
    s = s
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    if s.chars().count() > max {
        let cut: String = s.chars().take(max).collect();
        let cut = cut
            .rsplit_once(' ')
            .map_or(cut.as_str(), |(a, _)| a)
            .trim_end_matches(['.', ',', ';', ':']);
        s = format!("{cut}…");
    }
    s
}

/// Duyurunun türü: başlık ve etiketlerden.
pub fn kind_of(title: &str, body: &str, tags: &[String]) -> &'static str {
    let t = title.to_lowercase();
    let all = format!("{t} {}", body.to_lowercase());
    if all.contains("twitch drop") || all.contains("kick drop") || t.contains("drops") {
        "drops"
    } else if [
        "season",
        "sezon",
        "battle pass",
        "savaş bileti",
        "operation",
        "episode",
        "act ",
    ]
    .iter()
    .any(|k| t.contains(k))
    {
        "season"
    } else if tags.iter().any(|x| x == "patchnotes")
        || ["patch", "update", "hotfix", "güncelleme", "yama", "devblog"]
            .iter()
            .any(|k| t.contains(k))
    {
        "patch"
    } else {
        "news"
    }
}

/// GetNewsForApp yanıtı → yeniden eskiye resmi duyurular.
pub fn parse(json: &Value) -> Vec<Update> {
    let mut out: Vec<Update> = json["appnews"]["newsitems"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter(|i| i["feedname"].as_str() == Some("steam_community_announcements"))
                .filter_map(|i| {
                    let title = i["title"].as_str()?.trim().to_string();
                    let body = i["contents"].as_str().unwrap_or_default();
                    let tags: Vec<String> = i["tags"]
                        .as_array()
                        .map(|t| {
                            t.iter()
                                .filter_map(|x| x.as_str().map(str::to_string))
                                .collect()
                        })
                        .unwrap_or_default();
                    Some(Update {
                        gid: i["gid"].as_str()?.to_string(),
                        kind: kind_of(&title, body, &tags).to_string(),
                        url: i["url"].as_str().unwrap_or_default().to_string(),
                        date: i["date"].as_i64().unwrap_or(0),
                        summary: clean(body, 320),
                        title,
                        image: String::new(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|u| std::cmp::Reverse(u.date));
    out
}

/// Riot haber sayfasının içindeki veri → yeniden eskiye haberler (ürün satışı ve espor hariç).
pub fn riot(html: &str, sayfa: &str) -> Vec<Update> {
    let veri = html
        .split_once("id=\"__NEXT_DATA__\"")
        .and_then(|(_, k)| k.split_once('>'))
        .and_then(|(_, k)| k.split_once("</script>"))
        .and_then(|(j, _)| serde_json::from_str::<Value>(j).ok())
        .unwrap_or_default();
    let kok = sayfa.split('/').take(3).collect::<Vec<_>>().join("/");
    let mut out: Vec<Update> = veri["props"]["pageProps"]["page"]["blades"]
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
            let title = i["title"].as_str()?.trim().to_string();
            let adres = i["action"]["payload"]["url"].as_str().unwrap_or("");
            let gorsel = i["media"]["url"].as_str().unwrap_or("");
            Some(Update {
                gid: i["analytics"]["contentId"].as_str()?.to_string(),
                kind: kind_of(&title, "", &[]).to_string(),
                url: if adres.starts_with('/') {
                    format!("{kok}{adres}")
                } else {
                    adres.to_string()
                },
                date: chrono::DateTime::parse_from_rfc3339(i["publishedAt"].as_str()?)
                    .ok()?
                    .timestamp(),
                summary: clean(i["description"]["body"].as_str().unwrap_or(""), 320),
                image: if gorsel.contains('?') {
                    format!("{gorsel}&w=800")
                } else {
                    gorsel.to_string()
                },
                title,
            })
        })
        .collect();
    out.sort_by_key(|u| std::cmp::Reverse(u.date));
    out
}

/// Fortnite'ın oyun içi duyuruları (hepsi aynı güncelleme tarihini taşır).
pub fn fortnite(json: &Value) -> Vec<Update> {
    let d = &json["data"];
    let date = d["date"]
        .as_str()
        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
        .map_or(0, |t| t.timestamp());
    d["motds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["hidden"] != true)
        .filter_map(|m| {
            let title = m["title"].as_str()?.trim().to_string();
            // Bazı kartların başlığı yalnız "-" (salt görsel).
            if !title.chars().any(char::is_alphanumeric) {
                return None;
            }
            Some(Update {
                gid: m["id"].as_str()?.to_string(),
                kind: kind_of(&title, "", &[]).to_string(),
                url: FORTNITE_SAYFA.into(),
                date,
                summary: clean(m["body"].as_str().unwrap_or(""), 320),
                image: m["image"].as_str().unwrap_or("").to_string(),
                title,
            })
        })
        .take(KEEP)
        .collect()
}

/// Eski listeyle birleştirir: en yeni 3 kalır (aralarında yama notu yoksa sonuncunun yerine en son yama notu). İkinci değer: daha önce görülmemiş olanlar.
pub fn merge(old: &[Update], fresh: Vec<Update>) -> (Vec<Update>, Vec<Update>) {
    let mut all: Vec<Update> = fresh;
    for o in old {
        if !all.iter().any(|n| n.gid == o.gid) {
            all.push(o.clone());
        }
    }
    all.sort_by_key(|u| std::cmp::Reverse(u.date));
    if let Some(yama) = all.iter().position(|u| u.kind == "patch") {
        if yama >= KEEP {
            all.swap(KEEP - 1, yama);
        }
    }
    all.truncate(KEEP);
    let new = all
        .iter()
        .filter(|n| !old.iter().any(|o| o.gid == n.gid))
        .cloned()
        .collect();
    (all, new)
}

fn fetch(appid: i64) -> Result<Vec<Update>, String> {
    if let Some((_, sayfa)) = OZEL.iter().find(|(i, _)| *i == appid) {
        let metin = indir(sayfa)?;
        let l = if appid == FORTNITE {
            fortnite(&serde_json::from_str(&metin).map_err(|e| e.to_string())?)
        } else {
            riot(&metin, sayfa)
        };
        return if l.is_empty() {
            Err("haber sayfası okunamadı".into())
        } else {
            Ok(l)
        };
    }
    let url = format!(
        "https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/?appid={appid}&count=15&maxlength=0\
         &feeds=steam_community_announcements&format=json"
    );
    let json: Value = serde_json::from_str(&indir(&url)?).map_err(|e| e.to_string())?;
    Ok(parse(&json))
}

fn indir(url: &str) -> Result<String, String> {
    if let Some(m) = crate::ortak::metin(url) {
        return Ok(m);
    }
    let mut r = crate::net::agent(Duration::from_secs(10), Duration::from_secs(30))
        .get(url)
        .call()
        .map_err(|e| e.to_string())?;
    if r.status() != 200 {
        return Err(format!("site {} döndü", r.status().as_u16()));
    }
    r.body_mut()
        .with_config()
        .limit(16 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())
}

impl Follow {
    /// Hepsini (ya da yalnız `only` oyununu) denetler; yeni duyurular için bildirim.
    pub fn refresh(&self, app: &AppHandle, only: Option<i64>) -> Vec<Followed> {
        if self.busy.swap(true, Ordering::SeqCst) {
            return list(&app.state::<Db>());
        }
        let targets: Vec<(i64, Vec<Update>)> = list(&app.state::<Db>())
            .into_iter()
            .filter(|f| only.map_or(true, |a| a == f.appid))
            .map(|f| (f.appid, f.updates))
            .collect();
        let mut results = Vec::new();
        for (appid, old) in targets {
            results.push((appid, old.is_empty(), fetch(appid)));
        }
        // Ağ beklenirken liste değişmiş olabilir (oyun eklendi/çıkarıldı): son haline yazılır.
        let mut current = list(&app.state::<Db>());
        let mut lines = Vec::new();
        for (appid, first, res) in results {
            let Some(f) = current.iter_mut().find(|f| f.appid == appid) else {
                continue;
            };
            f.checked = Some(crate::util::now_ms());
            match res {
                Ok(fresh) => {
                    let (keep, new) = merge(&f.updates, fresh);
                    f.updates = keep;
                    f.error = None;
                    if !first {
                        lines.extend(new.iter().map(|u| format!("{}: {}", f.name, u.title)));
                    }
                }
                Err(e) => f.error = Some(e),
            }
        }
        let _ = save(app, &current);
        self.busy.store(false, Ordering::SeqCst);
        if !lines.is_empty() {
            let title = if lines.len() == 1 {
                "Takip ettiğin oyunda yeni duyuru".to_string()
            } else {
                format!("Takip ettiğin oyunlarda {} yeni duyuru", lines.len())
            };
            let body = lines.iter().take(4).cloned().collect::<Vec<_>>().join("\n");
            crate::overlay::system_notification(app, NOTIFY_KEY, &title, &body);
        }
        current
    }

    pub fn add(&self, app: &AppHandle, appid: i64, name: String) -> Result<Vec<Followed>, String> {
        let mut l = list(&app.state::<Db>());
        if !l.iter().any(|f| f.appid == appid) {
            l.push(Followed {
                appid,
                name: name.trim().chars().take(80).collect(),
                ..Followed::default()
            });
            save(app, &l)?;
        }
        Ok(self.refresh(app, Some(appid)))
    }

    pub fn remove(&self, app: &AppHandle, appid: i64) -> Result<Vec<Followed>, String> {
        let mut l = list(&app.state::<Db>());
        l.retain(|f| f.appid != appid);
        save(app, &l)?;
        Ok(l)
    }
}

pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(120));
        loop {
            crate::panel::oyun_bitsin(&app);
            let mut olmadi = false;
            if !list(&app.state::<Db>()).is_empty() {
                let l = app.state::<Follow>().refresh(&app, None);
                olmadi = !l.is_empty() && l.iter().all(|f| f.error.is_some());
            }
            crate::util::bekle(Duration::from_secs(if olmadi { 15 * 60 } else { 4 * 3600 }));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(gid: &str, date: i64) -> Update {
        Update {
            gid: gid.into(),
            date,
            ..Update::default()
        }
    }

    #[test]
    fn steam_news_is_parsed_and_cleaned() {
        let j: Value = serde_json::from_str(
            r#"{"appnews":{"appid":252490,"newsitems":[
              {"gid":"1","title":"Twitch Drops Round 30","url":"https://store.steampowered.com/news/app/252490/view/1",
               "contents":"[img]{STEAM_CLAN_IMAGE}/a.png[/img] Watch streams &amp; earn skins. [url=https://twitch.facepunch.com]Details[/url]",
               "date":1700000300,"feedname":"steam_community_announcements","tags":[]},
              {"gid":"2","title":"December Update","url":"u2","contents":"<p>New <b>monument</b></p>\n\nhttps://rust.facepunch.com/blog",
               "date":1700000500,"feedname":"steam_community_announcements","tags":["patchnotes"]},
              {"gid":"3","title":"PC Gamer: Rust review","url":"u3","contents":"x","date":1700000900,"feedname":"pcgamer","tags":[]},
              {"gid":"4","title":"Season 5 is here","url":"u4","contents":"New battle pass","date":1700000100,"feedname":"steam_community_announcements"}
            ]}}"#,
        )
        .unwrap();
        let u = parse(&j);
        assert_eq!(
            u.iter().map(|x| x.gid.as_str()).collect::<Vec<_>>(),
            ["2", "1", "4"]
        );
        assert_eq!(u[0].kind, "patch");
        assert_eq!(u[0].summary, "New monument");
        assert_eq!(u[1].kind, "drops");
        assert_eq!(u[1].summary, "Watch streams & earn skins. Details");
        assert_eq!(u[2].kind, "season");
    }

    #[test]
    fn riot_ve_fortnite_haberleri() {
        let html = r#"<script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"page":{"blades":[
          {"type":"riotbar"},{"type":"articleCardGrid","items":[
          {"title":"Tişört","category":{"machineName":"merch"},"analytics":{"contentId":"m"},"publishedAt":"2026-12-20T00:00:00.000Z"},
          {"title":"26.24 Yama Notları","category":{"machineName":"game-updates"},"analytics":{"contentId":"y"},"publishedAt":"2026-12-08T19:00:00.000Z",
           "action":{"payload":{"url":"/tr-tr/news/game-updates/x"}},"description":{"body":"<p>Yeni &amp; güzel</p>"},"media":{"url":"https://c/a.png?t=LoL"}},
          {"title":"Fragman","category":{"machineName":"dev"},"analytics":{"contentId":"f"},"publishedAt":"2026-12-10T19:00:00.000Z",
           "action":{"payload":{"url":"https://www.youtube.com/watch?v=1"}}}
          ]}]}}}}</script>"#;
        let l = riot(html, OZEL[0].1);
        assert_eq!(
            l.iter().map(|u| u.gid.as_str()).collect::<Vec<_>>(),
            ["f", "y"]
        );
        assert_eq!(
            l[1].url,
            "https://www.leagueoflegends.com/tr-tr/news/game-updates/x"
        );
        assert_eq!(
            (l[1].kind.as_str(), l[1].summary.as_str()),
            ("patch", "Yeni & güzel")
        );
        assert_eq!(l[1].image, "https://c/a.png?t=LoL&w=800");
        assert!(l[0].url.starts_with("https://www.youtube.com"));
        assert!(riot("<html>", OZEL[0].1).is_empty());

        let f = fortnite(
            &serde_json::json!({"data":{"date":"2026-12-22T14:00:44Z","motds":[
            {"id":"1","title":"Yeni Sezon","body":"b","image":"https://i"},{"id":"2","title":"-","body":"-"},{"id":"3","title":"x","hidden":true}]}}),
        );
        assert_eq!(f.len(), 1);
        assert_eq!((f[0].kind.as_str(), f[0].date), ("season", 1_797_948_044));
    }

    /// Gerçek sayfalar (ağ ister): `cargo test riot_canli -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn riot_canli() {
        for (id, _) in OZEL {
            let l = fetch(id).unwrap();
            assert!(l.len() >= 3);
            for u in merge(&[], l).0 {
                println!("{id} {} {} | {} | {}", u.date, u.kind, u.title, u.url);
            }
        }
    }

    #[test]
    fn son_yama_notu_listede_kalir() {
        let mut p = up("p", 1);
        p.kind = "patch".into();
        let l = vec![up("a", 9), up("b", 8), up("c", 7), up("d", 6), p];
        let (keep, _) = merge(&[], l.clone());
        assert_eq!(
            keep.iter().map(|x| x.gid.as_str()).collect::<Vec<_>>(),
            ["a", "b", "p"]
        );
        assert!(merge(&keep, l).1.is_empty());
    }

    #[test]
    fn long_text_is_cut_at_a_word() {
        let s = clean(&"kelime ".repeat(100), 30);
        assert!(s.ends_with('…') && s.chars().count() <= 31, "{s}");
        assert!(!s.contains("  "));
    }

    #[test]
    fn only_three_newest_are_kept() {
        let old = vec![up("a", 10), up("b", 20), up("c", 30)];
        let (keep, new) = merge(&old, vec![up("d", 40), up("c", 30)]);
        assert_eq!(
            keep.iter().map(|x| x.gid.as_str()).collect::<Vec<_>>(),
            ["d", "c", "b"]
        );
        assert_eq!(new.len(), 1);
        assert_eq!(new[0].gid, "d");
        // Steam eski bir duyuruyu geri getirse de yeni sayılmaz, liste değişmez.
        let (keep2, new2) = merge(&keep, vec![up("a", 10)]);
        assert_eq!(keep2, keep);
        assert!(new2.is_empty());
    }
}
