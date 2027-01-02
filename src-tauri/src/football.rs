// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Futbol: lig maçları (saat, canlı dakika, skor, gol ve kırmızı kartlar) ve puan durumu.
//!
//! Veri ESPN'in sitesinin kullandığı açık, anahtarsız JSON servisinden gelir:
//! - maçlar: `site.api.espn.com/apis/site/v2/sports/soccer/<lig>/scoreboard?dates=YYYYMMDD` (gün gün)
//! - puan durumu: `site.api.espn.com/apis/v2/sports/soccer/<lig>/standings`
//!
//! Yanıtlar kısa süre bellekte tutulur (bugün/canlı 30 sn, diğer günler 10 dk); okuma esnek yapılır, eksik alan
//! hata değildir.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Ligler: (ESPN kodu, görünen ad).
pub const LEAGUES: [(&str, &str); 11] = [
    ("tur.1", "Süper Lig"),
    ("uefa.champions", "Şampiyonlar Ligi"),
    ("uefa.europa", "Avrupa Ligi"),
    ("uefa.europa.conf", "Konferans Ligi"),
    ("eng.1", "Premier Lig"),
    ("esp.1", "La Liga"),
    ("ita.1", "Serie A"),
    ("ger.1", "Bundesliga"),
    ("fra.1", "Ligue 1"),
    ("ned.1", "Eredivisie"),
    ("por.1", "Liga Portugal"),
];

/// Takım sayfasında ligin yanında bakılan kupalar (ESPN kısa adı, Türkçe adı). Kenar menüde yoklar;
/// takımın Avrupa ve kupa maçları da "Maçlar"da görünsün diye.
/// (Türkiye Kupası ESPN'de yok.)
pub const CUPS: [(&str, &str); 12] = [
    ("eng.fa", "FA Cup"),
    ("eng.league_cup", "Lig Kupası"),
    ("esp.copa_del_rey", "Kral Kupası"),
    ("ita.coppa_italia", "İtalya Kupası"),
    ("ger.dfb_pokal", "Almanya Kupası"),
    ("fra.coupe_de_france", "Fransa Kupası"),
    ("ned.cup", "Hollanda Kupası"),
    ("por.taca.portugal", "Portekiz Kupası"),
    ("uefa.super_cup", "UEFA Süper Kupa"),
    ("uefa.champions_qual", "Şampiyonlar Ligi elemeleri"),
    ("uefa.europa_qual", "Avrupa Ligi elemeleri"),
    ("uefa.europa.conf_qual", "Konferans Ligi elemeleri"),
];

/// Milli takımların turnuvaları.
pub const MILLI: [(&str, &str); 6] = [
    ("uefa.euroq", "EURO elemeleri"),
    ("uefa.nations", "Uluslar Ligi"),
    ("fifa.friendly", "Hazırlık maçı"),
    ("fifa.worldq.uefa", "Dünya Kupası elemeleri"),
    ("fifa.world", "Dünya Kupası"),
    ("uefa.euro", "Avrupa Şampiyonası"),
];

fn milli(league: &str) -> bool {
    MILLI.iter().any(|(s, _)| *s == league)
}

/// Bir takımın maçlarına bakılacak turnuvalar: kendi ligi, Avrupa kupaları, ülkesinin kupası.
pub fn competitions(league: &str) -> Vec<&'static str> {
    if milli(league) {
        return MILLI.iter().map(|(s, _)| *s).collect();
    }
    let country = league.split('.').next().unwrap_or_default();
    let mut v: Vec<&'static str> = LEAGUES
        .iter()
        .chain(CUPS.iter())
        .map(|(s, _)| *s)
        .filter(|s| {
            *s == league
                || s.starts_with("uefa.")
                || (country != "uefa" && s.starts_with(&format!("{country}.")))
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    pub id: String,
    pub name: String,
    pub short: String,
    pub logo: String,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Side {
    pub team: Team,
    pub score: Option<u32>,
    pub winner: bool,
}

/// Maçtaki olay: gol (penaltı, kendi kalesine) ya da kırmızı kart.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    /// goal | pen | own | red
    pub kind: String,
    pub minute: String,
    pub player: String,
    /// home | away
    pub side: String,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    pub id: String,
    pub league: String,
    /// Başlama zamanı (UTC, ISO 8601).
    pub date: String,
    /// pre (başlamadı) | in (oynanıyor) | post (bitti, ertelendi…)
    pub state: String,
    /// Kısa durum: "67'", "İY", "MS", "Ertelendi"; başlamamışsa boş.
    pub status: String,
    pub home: Side,
    pub away: Side,
    pub events: Vec<Event>,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub rank: u32,
    pub team: Team,
    pub played: i64,
    pub won: i64,
    pub draw: i64,
    pub lost: i64,
    pub gf: i64,
    pub ga: i64,
    pub points: i64,
    /// Sıranın anlamı (ör. Avrupa kupası, küme düşme) ve rengi.
    pub note: String,
    pub color: String,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub name: String,
    pub rows: Vec<Row>,
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// ESPN'in İngilizce yazdığı takım ve ülke adı → Türkçe (sunucu da aynı listeyi kullanır).
pub fn turkce(ad: String) -> String {
    include_str!("../assets/takim-adlari.txt")
        .lines()
        .filter_map(|l| l.split_once('='))
        .find(|(e, _)| *e == ad)
        .map(|(_, t)| t.to_string())
        .unwrap_or(ad)
}

fn team(v: &Value) -> Team {
    let name = turkce(text(&v["displayName"]));
    let short = turkce(text(&v["shortDisplayName"]));
    Team {
        id: text(&v["id"]),
        short: if short.is_empty() {
            name.clone()
        } else {
            short
        },
        name,
        logo: v["logo"]
            .as_str()
            .or_else(|| v["logos"][0]["href"].as_str())
            .unwrap_or_default()
            .to_string(),
    }
}

/// Durumun kısa Türkçe karşılığı (ESPN durum adı, oynanıyorsa saat).
pub fn status_text(name: &str, state: &str, clock: &str) -> String {
    let fixed = match name {
        "STATUS_HALFTIME" => "İY",
        "STATUS_FULL_TIME" | "STATUS_FINAL" => "MS",
        "STATUS_FINAL_AET" => "UZ",
        "STATUS_FINAL_PEN" => "PEN",
        "STATUS_POSTPONED" => "Ertelendi",
        "STATUS_CANCELED" => "İptal",
        "STATUS_SUSPENDED" | "STATUS_ABANDONED" => "Durduruldu",
        "STATUS_DELAYED" => "Gecikti",
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.into();
    }
    match state {
        "in" if !clock.is_empty() => clock.into(),
        "in" => "Canlı".into(),
        "post" => "MS".into(),
        _ => String::new(),
    }
}

/// Olayın türü: ESPN'in işaretlerine, yoksa yazısına bakılır. Sarı kartlar listeye alınmaz.
fn event_kind(d: &Value) -> Option<&'static str> {
    let t = text(&d["type"]["text"]).to_lowercase();
    let flag = |k: &str| d[k].as_bool().unwrap_or(false);
    if flag("redCard") || t.contains("red card") {
        Some("red")
    } else if flag("ownGoal") || t.contains("own goal") {
        Some("own")
    } else if flag("scoringPlay") || t.contains("goal") || t.contains("penalty - scored") {
        if flag("penaltyKick") || t.contains("penalty") {
            Some("pen")
        } else {
            Some("goal")
        }
    } else {
        None
    }
}

/// Skor: "2", 2 ya da (takım fikstüründe) {"value": 2.0, "displayValue": "2"}.
fn score_of(v: &Value) -> Option<u32> {
    let t = if v.is_object() {
        let d = text(&v["displayValue"]);
        if d.is_empty() {
            text(&v["value"])
        } else {
            d
        }
    } else {
        text(v)
    };
    t.split('.').next()?.trim().parse().ok()
}

/// Olayın dakikası: "23'" ya da (yazı yoksa) saniyeden ("value": 1380 → "23'").
fn minute_of(clock: &Value) -> String {
    let d = text(&clock["displayClock"]);
    if !d.is_empty() {
        return d;
    }
    match clock["value"].as_f64() {
        Some(sec) if sec > 0.0 => format!("{}'", (sec / 60.0).ceil() as u32),
        _ => String::new(),
    }
}

/// Bir maç: ESPN `events[]` öğesinden.
pub fn parse_match(league: &str, ev: &Value) -> Option<Match> {
    let comp = &ev["competitions"][0];
    let sides = comp["competitors"].as_array()?;
    let side_of = |which: &str| sides.iter().find(|c| c["homeAway"] == which);
    let (h, a) = (side_of("home")?, side_of("away")?);
    let st = if comp["status"].is_object() {
        &comp["status"]
    } else {
        &ev["status"]
    };
    let state = text(&st["type"]["state"]);
    let make = |c: &Value| Side {
        team: team(&c["team"]),
        score: if state == "pre" {
            None
        } else {
            score_of(&c["score"])
        },
        winner: c["winner"].as_bool().unwrap_or(false),
    };
    let (home, away) = (make(h), make(a));
    let events = comp["details"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|d| {
                    let kind = event_kind(d)?;
                    let tid = text(&d["team"]["id"]);
                    Some(Event {
                        kind: kind.into(),
                        minute: minute_of(&d["clock"]),
                        player: text(&d["athletesInvolved"][0]["displayName"]),
                        side: if tid == home.team.id { "home" } else { "away" }.into(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(Match {
        id: text(&ev["id"]),
        league: league.into(),
        date: text(&ev["date"]),
        status: status_text(
            &text(&st["type"]["name"]),
            &state,
            &text(&st["displayClock"]),
        ),
        state,
        home,
        away,
        events,
    })
}

pub fn parse_scoreboard(league: &str, v: &Value) -> Vec<Match> {
    v["events"]
        .as_array()
        .map(|l| l.iter().filter_map(|e| parse_match(league, e)).collect())
        .unwrap_or_default()
}

fn stat(stats: &Value, names: &[&str]) -> i64 {
    stats
        .as_array()
        .and_then(|l| {
            l.iter().find(|s| {
                names
                    .iter()
                    .any(|n| s["name"] == *n || s["abbreviation"] == *n)
            })
        })
        .and_then(|s| s["value"].as_f64())
        .map(|x| x as i64)
        .unwrap_or(0)
}

fn rows(entries: &Value) -> Vec<Row> {
    let mut out: Vec<Row> = entries
        .as_array()
        .map(|l| {
            l.iter()
                .map(|e| {
                    let s = &e["stats"];
                    Row {
                        rank: stat(s, &["rank"]) as u32,
                        team: team(&e["team"]),
                        played: stat(s, &["gamesPlayed", "GP"]),
                        won: stat(s, &["wins", "W"]),
                        draw: stat(s, &["ties", "D"]),
                        lost: stat(s, &["losses", "L"]),
                        gf: stat(s, &["pointsFor", "F"]),
                        ga: stat(s, &["pointsAgainst", "A"]),
                        points: stat(s, &["points", "P"]),
                        note: text(&e["note"]["description"]),
                        color: text(&e["note"]["color"]),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    // Sıra yoksa puana, sonra averaja göre.
    if out.iter().all(|r| r.rank == 0) {
        out.sort_by_key(|r| (-r.points, -(r.gf - r.ga), -r.gf));
        for (i, r) in out.iter_mut().enumerate() {
            r.rank = i as u32 + 1;
        }
    } else {
        out.sort_by_key(|r| r.rank);
    }
    out
}

/// Puan durumu: tek tablo ya da gruplar (`children`).
pub fn parse_standings(v: &Value) -> Vec<Group> {
    if let Some(children) = v["children"].as_array() {
        return children
            .iter()
            .map(|c| Group {
                name: text(&c["name"]),
                rows: rows(&c["standings"]["entries"]),
            })
            .filter(|g| !g.rows.is_empty())
            .collect();
    }
    let r = rows(&v["standings"]["entries"]);
    if r.is_empty() {
        Vec::new()
    } else {
        vec![Group {
            name: text(&v["name"]),
            rows: r,
        }]
    }
}

/// Kadrodaki oyuncu.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub id: String,
    pub name: String,
    pub jersey: String,
    /// G (kaleci) | D (defans) | M (orta saha) | F (forvet) | "" (bilinmiyor)
    pub pos: String,
    pub age: Option<u32>,
    pub nation: String,
    pub photo: String,
}

/// Takım sayfası: bilgi, kadro, son ve gelecek maçlar.
#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct TeamPage {
    pub team: Team,
    pub league: String,
    /// "1st in Turkish Super Lig" gibi; yoksa boş.
    pub standing: String,
    pub venue: String,
    pub players: Vec<Player>,
    pub results: Vec<Match>,
    pub fixtures: Vec<Match>,
}

/// Krallık listesinde bir oyuncu (gol, asist).
#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Leader {
    pub name: String,
    pub photo: String,
    pub team: Team,
    pub value: u32,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Leaders {
    pub goals: Vec<Leader>,
    pub assists: Vec<Leader>,
}

/// Mevki kısaltması: ESPN'in adı ya da kısaltmasından (G/D/M/F).
pub fn position(v: &Value) -> String {
    let a = text(&v["abbreviation"]).to_uppercase();
    let n = text(&v["name"]).to_lowercase();
    let hit = |w: &[&str]| w.iter().any(|x| n.contains(x));
    if a.starts_with('G') || hit(&["goal"]) {
        "G"
    } else if a.starts_with('D') || hit(&["defen", "back"]) {
        "D"
    } else if a.starts_with('M') || hit(&["midfield"]) {
        "M"
    } else if a.starts_with('F') || a == "ST" || hit(&["forward", "striker", "wing"]) {
        "F"
    } else {
        ""
    }
    .into()
}

fn player(v: &Value) -> Player {
    Player {
        id: text(&v["id"]),
        name: text(&v["displayName"]),
        jersey: text(&v["jersey"]),
        pos: position(&v["position"]),
        age: v["age"].as_u64().map(|a| a as u32),
        nation: {
            let c = text(&v["citizenship"]);
            if c.is_empty() {
                text(&v["birthPlace"]["country"])
            } else {
                c
            }
        },
        photo: text(&v["headshot"]["href"]),
    }
}

/// Kadro: düz liste ya da mevkilere göre gruplu (`[{ position, items: [...] }]`).
pub fn parse_roster(v: &Value) -> Vec<Player> {
    let mut out = Vec::new();
    for a in v["athletes"].as_array().into_iter().flatten() {
        if let Some(items) = a["items"].as_array() {
            out.extend(items.iter().map(player));
        } else {
            out.push(player(a));
        }
    }
    out.retain(|p| !p.name.is_empty());
    let order = |p: &str| match p {
        "G" => 0,
        "D" => 1,
        "M" => 2,
        "F" => 3,
        _ => 4,
    };
    out.sort_by_key(|p| (order(&p.pos), p.jersey.parse::<u32>().unwrap_or(999)));
    out
}

/// Takımın maçları (fikstür uçları): bitenler yeniden eskiye, gelecekler yakından uzağa.
pub fn split_schedule(league: &str, v: &Value) -> (Vec<Match>, Vec<Match>) {
    let all = parse_scoreboard(league, v);
    let (mut done, mut next): (Vec<Match>, Vec<Match>) =
        all.into_iter().partition(|m| m.state == "post");
    done.sort_by(|a, b| b.date.cmp(&a.date));
    next.sort_by(|a, b| a.date.cmp(&b.date));
    (done, next)
}

/// Krallık listesi: `categories[]` içinden adı tutan kategori; oyuncu ve takım çoğu zaman `$ref` bağlantısıdır.
pub fn leader_refs(v: &Value, want: &str) -> Vec<(u32, String, String)> {
    let cats = v["categories"].as_array().cloned().unwrap_or_default();
    let cat = cats.iter().find(|c| {
        let n = format!("{} {}", text(&c["name"]), text(&c["displayName"])).to_lowercase();
        n.contains(want)
    });
    cat.and_then(|c| c["leaders"].as_array())
        .map(|l| {
            l.iter()
                .take(10)
                .map(|x| {
                    (
                        x["value"].as_f64().unwrap_or(0.0) as u32,
                        text(&x["athlete"]["$ref"]),
                        text(&x["team"]["$ref"]),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `$ref` bağlantısı yalnız ESPN'in çekirdek servisine gidebilir (https'e çevrilir).
pub fn safe_ref(r: &str) -> Option<String> {
    let r = r.replacen("http://", "https://", 1);
    r.starts_with("https://sports.core.api.espn.com/")
        .then_some(r)
}

/// Transfer: oyuncu, eski ve yeni takım, tür ("Loan", "Free", "Undisclosed" ya da bedel).
#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Transfer {
    pub date: String,
    pub player: String,
    pub player_id: String,
    pub from: Team,
    pub to: Team,
    /// loan | free | undisclosed | fee | diğer (ham tür)
    pub kind: String,
    /// Bedel (sitenin verdiği para birimiyle); bilinmiyorsa 0.
    pub amount: f64,
}

fn transfer_team(v: &Value) -> Team {
    let id = v["id"].as_str().unwrap_or("").to_string();
    let logo = v["logos"][0]["href"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| {
            if id.is_empty() {
                String::new()
            } else {
                format!("https://a.espncdn.com/i/teamlogos/soccer/500/{id}.png")
            }
        });
    Team {
        name: turkce(text(&v["displayName"])),
        short: v["abbreviation"].as_str().unwrap_or("").to_string(),
        id,
        logo,
    }
}

/// Lig transferleri (yeniden eskiye).
pub fn parse_transfers(v: &Value) -> Vec<Transfer> {
    let mut out: Vec<Transfer> = v["transactions"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|t| {
                    let player = t["athlete"]["displayName"].as_str()?.to_string();
                    let amount = t["amount"].as_f64().unwrap_or(0.0);
                    let raw = t["type"].as_str().unwrap_or("").to_lowercase();
                    let kind = if amount > 0.0 {
                        "fee".to_string()
                    } else if raw.contains("loan") {
                        "loan".into()
                    } else if raw.contains("free") {
                        "free".into()
                    } else if raw.contains("undisclosed") || raw.is_empty() {
                        "undisclosed".into()
                    } else {
                        raw
                    };
                    Some(Transfer {
                        date: t["date"].as_str().unwrap_or("").to_string(),
                        player,
                        player_id: t["athlete"]["id"].as_str().unwrap_or("").to_string(),
                        from: transfer_team(&t["from"]),
                        to: transfer_team(&t["to"]),
                        kind,
                        amount,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.date.cmp(&a.date));
    out
}

const SITE: &str = "https://site.api.espn.com/apis/site/v2/sports/soccer";
const V2: &str = "https://site.api.espn.com/apis/v2/sports/soccer";
const CORE: &str = "https://sports.core.api.espn.com/v2/sports/soccer/leagues";
/// Bugün/yakın günler ve canlı maçlar.
const SHORT: Duration = Duration::from_secs(30);
/// Geçmiş ve ileri günler, puan durumu.
const LONG: Duration = Duration::from_secs(600);

/// Alındığı an ve o ayın maçları.
type Ay = (Instant, Vec<Match>);

#[derive(Default)]
pub struct Football {
    cache: Mutex<HashMap<String, (Instant, Duration, Value)>>,
    /// Ay ay maçlar (lig, "202612"): ayrıştırılmış hâliyle, bellekte az yer tutsun.
    aylar: Mutex<HashMap<(String, String), Ay>>,
    /// Favori takımların izlenen maçlarının son hâli (bildirim için karşılaştırılır).
    seen: Mutex<HashMap<String, Snap>>,
    /// Favorilerin canlı / bugünkü maçları (oyun içi panel için).
    live: Mutex<Vec<Match>>,
}

/// Favori takım (`football.favs` ayarı).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Fav {
    pub league: String,
    pub id: String,
    pub name: String,
    pub logo: String,
}

pub const FAVS_KEY: &str = "football.favs";
/// Gol / başladı / bitti bildirimi (varsayılan açık).
pub const NOTIFY_KEY: &str = "football.notify";
/// Oyun içi panelde canlı skor (varsayılan açık).
pub const PANEL_KEY: &str = "panel.football";

/// Maçın bildirim için hatırlanan hâli.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snap {
    pub state: String,
    pub home: Option<u32>,
    pub away: Option<u32>,
}

impl Snap {
    pub fn of(m: &Match) -> Snap {
        Snap {
            state: m.state.clone(),
            home: m.home.score,
            away: m.away.score,
        }
    }
}

/// Önceki hâle göre bildirilecek değişiklikler: başladı, gol (atanla), bitti. İlk görülen maç için hiçbiri
/// (uygulama açılırken eski goller bildirilmesin).
pub fn changes(prev: Option<&Snap>, m: &Match) -> Vec<String> {
    let Some(p) = prev else {
        return Vec::new();
    };
    let (h, a) = (&m.home.team.short, &m.away.team.short);
    let score = |m: &Match| {
        format!(
            "{} {}–{} {}",
            h,
            m.home.score.unwrap_or(0),
            m.away.score.unwrap_or(0),
            a
        )
    };
    let mut out = Vec::new();
    if p.state == "pre" && m.state == "in" {
        out.push(format!("Maç başladı: {h} – {a}"));
    }
    for (side, before, now) in [
        ("home", p.home, m.home.score),
        ("away", p.away, m.away.score),
    ] {
        let (before, now) = (before.unwrap_or(0), now.unwrap_or(0));
        if now > before && m.state != "pre" {
            let who = m
                .events
                .iter()
                .rev()
                .find(|e| e.side == side && e.kind != "red")
                .map(|e| {
                    format!(" · {} {}", e.player, e.minute)
                        .trim_end()
                        .to_string()
                })
                .unwrap_or_default();
            out.push(format!("GOL! {}{who}", score(m)));
        }
    }
    if p.state != "post" && m.state == "post" && m.home.score.is_some() {
        out.push(format!("Maç bitti: {}", score(m)));
    }
    out
}

/// "2026-10-18T17:00Z" ya da tam RFC 3339 → Unix saniye.
pub fn kickoff(date: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(date)
        .map(|d| d.timestamp())
        .ok()
        .or_else(|| {
            chrono::NaiveDateTime::parse_from_str(date, "%Y-%m-%dT%H:%MZ")
                .ok()
                .map(|d| d.and_utc().timestamp())
        })
}

/// Favori takımın maçı mı. Takım kimliği ESPN'de her turnuvada aynıdır: Süper Lig'den eklenen favorinin
/// Avrupa maçı da sayılır.
pub fn is_fav(favs: &[Fav], m: &Match) -> bool {
    favs.iter()
        .any(|f| m.home.team.id == f.id || m.away.team.id == f.id)
}

fn known(league: &str) -> bool {
    LEAGUES.iter().any(|(s, _)| *s == league)
}

/// Kenar menüde olmayan ama maçlarına bakılan turnuvalar.
fn gecerli(league: &str) -> bool {
    known(league) || izlenir(league)
}

fn izlenir(league: &str) -> bool {
    milli(league) || CUPS.iter().any(|(s, _)| *s == league)
}

fn fetch(url: &str) -> Result<Value, String> {
    if let Some(v) = crate::ortak::json(url) {
        return Ok(v);
    }
    let mut r = crate::net::agent(Duration::from_secs(8), Duration::from_secs(20))
        .get(url)
        .header("Accept", "application/json")
        .call()
        .map_err(|e| format!("Bağlanılamadı ({e})"))?;
    if r.status() != 200 {
        return Err(format!("Sunucu {} döndü", r.status()));
    }
    let body = r
        .body_mut()
        .with_config()
        .limit(24 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&body).map_err(|e| e.to_string())
}

/// Gün bugüne bir günden yakınsa kısa önbellek (skorlar değişir).
fn near_today(day: &str) -> bool {
    let now = chrono::Utc::now().date_naive();
    chrono::NaiveDate::parse_from_str(day, "%Y%m%d")
        .map(|d| (d - now).num_days().abs() <= 1)
        .unwrap_or(true)
}

impl Football {
    fn cached(&self, url: &str) -> Option<Value> {
        let c = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        c.get(url)
            .filter(|(t, ttl, _)| t.elapsed() < *ttl)
            .map(|(_, _, v)| v.clone())
    }

    fn store(&self, url: &str, ttl: Duration, v: &Value) {
        let mut c = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        c.retain(|_, (t, ttl, _)| t.elapsed() < *ttl);
        c.insert(url.to_string(), (Instant::now(), ttl, v.clone()));
    }

    fn day(&self, league: &str, day: &str) -> Result<Vec<Match>, String> {
        let url = format!("{SITE}/{league}/scoreboard?dates={day}&limit=200");
        if let Some(v) = self.cached(&url) {
            return Ok(parse_scoreboard(league, &v));
        }
        let v = fetch(&url)?;
        let list = parse_scoreboard(league, &v);
        let live = list.iter().any(|m| m.state == "in");
        self.store(&url, if live || near_today(day) { SHORT } else { LONG }, &v);
        Ok(list)
    }

    /// Seçilen ligler ve günler (YYYYMMDD) için maçlar, başlama saatine göre. İstekler aynı anda gider;
    /// bazıları başarısız olursa gelenler gösterilir, hiçbiri gelmezse hata döner.
    pub fn matches(&self, leagues: &[String], days: &[String]) -> Result<Vec<Match>, String> {
        let jobs: Vec<(&str, &str)> = leagues
            .iter()
            .filter(|l| gecerli(l))
            .flat_map(|l| {
                days.iter()
                    .filter(|d| d.len() == 8 && d.chars().all(|c| c.is_ascii_digit()))
                    .map(move |d| (l.as_str(), d.as_str()))
            })
            .take(60)
            .collect();
        if jobs.is_empty() {
            return Ok(Vec::new());
        }
        let results: Vec<Result<Vec<Match>, String>> = std::thread::scope(|s| {
            let handles: Vec<_> = jobs
                .iter()
                .map(|(l, d)| s.spawn(move || self.day(l, d)))
                .collect();
            handles
                .into_iter()
                .map(|h| {
                    h.join()
                        .unwrap_or_else(|_| Err("İstek yarıda kaldı".into()))
                })
                .collect()
        });
        let mut out: Vec<Match> = Vec::new();
        let mut first_err = None;
        let mut ok = false;
        for r in results {
            match r {
                Ok(list) => {
                    ok = true;
                    for m in list {
                        if !out.iter().any(|x| x.id == m.id && x.league == m.league) {
                            out.push(m);
                        }
                    }
                }
                Err(e) => {
                    first_err.get_or_insert(e);
                }
            }
        }
        if !ok {
            return Err(first_err.unwrap_or_else(|| "Maçlar alınamadı".into()));
        }
        out.sort_by(|a, b| a.date.cmp(&b.date).then(a.league.cmp(&b.league)));
        Ok(out)
    }

    pub fn standings(&self, league: &str) -> Result<Vec<Group>, String> {
        if !gecerli(league) {
            return Err("Bilinmeyen lig".into());
        }
        let url = format!("{V2}/{league}/standings");
        let v = match self.cached(&url) {
            Some(v) => v,
            None => {
                let v = fetch(&url)?;
                self.store(&url, LONG, &v);
                v
            }
        };
        Ok(parse_standings(&v))
    }

    /// Ligin en yeni transferleri (en çok 200). Liste eskiden yeniye sayfalı geldiği için son iki sayfa alınır.
    /// Bu yılın listesi boşsa (site henüz doldurmadıysa) geçen yılınki.
    pub fn transfers(&self, league: &str) -> Result<(i32, Vec<Transfer>), String> {
        if !gecerli(league) {
            return Err("Bilinmeyen lig".into());
        }
        let year = chrono::Utc::now()
            .format("%Y")
            .to_string()
            .parse::<i32>()
            .unwrap_or(2026);
        for y in [year, year - 1] {
            let first = self.get_cached(
                &format!("{SITE}/{league}/transactions?season={y}&limit=100"),
                LONG,
            )?;
            let pages = first["pageCount"].as_u64().unwrap_or(0);
            if pages == 0 {
                continue;
            }
            let urls: Vec<String> = [pages.saturating_sub(1), pages]
                .into_iter()
                .filter(|p| *p >= 1)
                .map(|p| format!("{SITE}/{league}/transactions?season={y}&limit=100&page={p}"))
                .collect();
            let mut all = Vec::new();
            for v in self.get_all(&urls).into_iter().flatten() {
                all.extend(parse_transfers(&v));
            }
            if all.is_empty() {
                all = parse_transfers(&first);
            }
            all.sort_by(|a, b| b.date.cmp(&a.date));
            all.dedup_by(|a, b| {
                a.player_id == b.player_id && a.date == b.date && !a.player_id.is_empty()
            });
            all.truncate(200);
            return Ok((y, all));
        }
        Ok((year, Vec::new()))
    }

    /// Adresleri aynı anda ister (önbellekli); sonuçlar aynı sırada.
    fn get_all(&self, urls: &[String]) -> Vec<Result<Value, String>> {
        std::thread::scope(|s| {
            let hs: Vec<_> = urls
                .iter()
                .map(|u| s.spawn(move || self.get_cached(u, LONG)))
                .collect();
            hs.into_iter()
                .map(|h| {
                    h.join()
                        .unwrap_or_else(|_| Err("İstek yarıda kaldı".into()))
                })
                .collect()
        })
    }

    fn get_cached(&self, url: &str, ttl: Duration) -> Result<Value, String> {
        if let Some(v) = self.cached(url) {
            return Ok(v);
        }
        let v = fetch(url)?;
        self.store(url, ttl, &v);
        Ok(v)
    }

    /// Takım sayfası: kadro, son maçlar ve fikstür aynı anda istenir; gelmeyen bölüm boş kalır.
    pub fn team(&self, league: &str, id: &str) -> Result<TeamPage, String> {
        if !gecerli(league) || id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
            return Err("Bilinmeyen takım".into());
        }
        let base = format!("{SITE}/{league}/teams/{id}");
        let got = self.get_all(&[base.clone(), format!("{base}/roster")]);
        if got.iter().all(|r| r.is_err()) {
            return Err(got
                .into_iter()
                .find_map(|r| r.err())
                .unwrap_or_else(|| "Takım bilgisi alınamadı".into()));
        }
        let empty = Value::Null;
        let val = |i: usize| got[i].as_ref().unwrap_or(&empty);
        let info = &val(0)["team"];
        // Kupa sayfasından açıldıysa takımın kendi ligi bilgiden bulunur (Fenerbahçe: tur.1).
        let home = text(&info["defaultLeague"]["slug"]);
        let league = if milli(league) {
            league
        } else if !known(league) || league.starts_with("uefa.") {
            if known(&home) && !home.starts_with("uefa.") {
                home.as_str()
            } else {
                league
            }
        } else {
            league
        };
        // Lig, Avrupa kupaları ve ülke kupası: her birinde biten (schedule) ve gelecek (fixture) maçlar.
        // Takım o turnuvada yoksa ESPN boş liste ya da hata döner; o turnuva atlanır.
        let comps = competitions(league);
        let urls: Vec<String> = comps
            .iter()
            .flat_map(|c| {
                let b = format!("{SITE}/{c}/teams/{id}/schedule");
                [b.clone(), format!("{b}?fixture=true")]
            })
            .collect();
        let sched = self.get_all(&urls);
        let (mut results, mut fixtures) = (Vec::<Match>::new(), Vec::<Match>::new());
        for (i, r) in sched.iter().enumerate() {
            let Ok(v) = r else { continue };
            let (r, f) = split_schedule(comps[i / 2], v);
            for m in r {
                if !results.iter().any(|x| x.id == m.id) {
                    results.push(m);
                }
            }
            for m in f {
                if !fixtures.iter().any(|x| x.id == m.id) {
                    fixtures.push(m);
                }
            }
        }
        results.sort_by(|a, b| b.date.cmp(&a.date));
        fixtures.sort_by(|a, b| a.date.cmp(&b.date));
        results.truncate(20);
        fixtures.truncate(10);
        let mut t = team(info);
        if t.id.is_empty() {
            t.id = id.to_string();
        }
        Ok(TeamPage {
            team: t,
            league: league.into(),
            standing: text(&info["standingSummary"]),
            venue: text(&info["venue"]["fullName"]),
            players: parse_roster(val(1)),
            results,
            fixtures,
        })
    }

    /// Gol ve asist krallığı (ilk 10). Önce ESPN'in krallık servisi (birkaç adres biçimi; bazı ligler sezon
    /// yılı ya da dil istiyor); olmazsa gol krallığı sezonun maçlarındaki gollerden sayılır.
    pub fn leaders(&self, league: &str) -> Result<Leaders, String> {
        if !gecerli(league) {
            return Err("Bilinmeyen lig".into());
        }
        let y = season_year();
        let urls = [
            format!("{CORE}/{league}/leaders?lang=en&region=us"),
            format!("{CORE}/{league}/seasons/{y}/types/1/leaders?lang=en&region=us"),
            format!("{CORE}/{league}/seasons/{y}/leaders?lang=en&region=us"),
        ];
        let mut last_err = String::new();
        for u in &urls {
            match self.get_cached(u, LONG) {
                Ok(v) => {
                    let l = self.leaders_from(&v);
                    if !l.goals.is_empty() || !l.assists.is_empty() {
                        return Ok(l);
                    }
                }
                Err(e) => last_err = e,
            }
        }
        // Yedek: sezonun bütün maçlarındaki goller (asist bilgisi bu yoldan gelmez).
        let today = chrono::Utc::now().format("%Y%m%d").to_string();
        match self.range(league, &format!("{y}0701"), &today) {
            Ok(list) => Ok(Leaders {
                goals: scorers(&list, 15),
                assists: Vec::new(),
            }),
            Err(e) => Err(if last_err.is_empty() { e } else { last_err }),
        }
    }

    fn leaders_from(&self, v: &Value) -> Leaders {
        let lists = [leader_refs(v, "goal"), leader_refs(v, "assist")];
        let refs: Vec<String> = lists
            .iter()
            .flatten()
            .flat_map(|(_, a, t)| [a.clone(), t.clone()])
            .filter_map(|r| safe_ref(&r))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let resolved: HashMap<String, Value> = std::thread::scope(|s| {
            let hs: Vec<_> = refs
                .iter()
                .map(|r| s.spawn(move || (r.clone(), self.get_cached(r, LONG * 6))))
                .collect();
            hs.into_iter()
                .filter_map(|h| h.join().ok())
                .filter_map(|(r, v)| v.ok().map(|v| (r, v)))
                .collect()
        });
        let build = |list: &[(u32, String, String)]| -> Vec<Leader> {
            list.iter()
                .filter_map(|(value, a, t)| {
                    let ath = resolved.get(&safe_ref(a)?)?;
                    let tm = safe_ref(t)
                        .and_then(|t| resolved.get(&t))
                        .map(team)
                        .unwrap_or_default();
                    Some(Leader {
                        name: text(&ath["displayName"]),
                        photo: text(&ath["headshot"]["href"]),
                        team: tm,
                        value: *value,
                    })
                })
                .filter(|l| !l.name.is_empty())
                .collect()
        };
        Leaders {
            goals: build(&lists[0]),
            assists: build(&lists[1]),
        }
    }

    /// Bir ayın maçları (en çok 10 dk'lık; geçmiş aylar 6 saatlik).
    fn month(&self, league: &str, month: &str) -> Result<Vec<Match>, String> {
        let key = (league.to_string(), month.to_string());
        let ttl = if month < chrono::Utc::now().format("%Y%m").to_string().as_str() {
            LONG * 36
        } else {
            LONG
        };
        {
            let mut c = self.aylar.lock().unwrap_or_else(|e| e.into_inner());
            c.retain(|_, (t, _)| t.elapsed() < LONG * 36);
            if let Some((_, l)) = c.get(&key).filter(|(t, _)| t.elapsed() < ttl) {
                return Ok(l.clone());
            }
        }
        let v = fetch(&format!(
            "{SITE}/{league}/scoreboard?dates={month}&limit=1000"
        ))?;
        let l = parse_scoreboard(league, &v);
        self.aylar
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key, (Instant::now(), l.clone()));
        Ok(l)
    }

    /// Ligin iki tarih (YYYYMMDD, dahil) arasındaki maçları. Site tarih aralığı kabul etmiyor: ay ay alınır;
    /// dün, bugün ve yarının maçları (varsa) günlük listeden tazelenir ki skorlar canlı olsun.
    fn range(&self, league: &str, from: &str, to: &str) -> Result<Vec<Match>, String> {
        let days = days_between(from, to);
        let mut months: Vec<&str> = days.iter().map(|d| &d[..6]).collect();
        months.dedup();
        let got: Vec<Result<Vec<Match>, String>> = std::thread::scope(|s| {
            let hs: Vec<_> = months
                .iter()
                .map(|m| s.spawn(move || self.month(league, m)))
                .collect();
            hs.into_iter()
                .map(|h| {
                    h.join()
                        .unwrap_or_else(|_| Err("İstek yarıda kaldı".into()))
                })
                .collect()
        });
        let mut out = Vec::new();
        for r in got {
            match r {
                Ok(l) => out.extend(l),
                Err(e) if days.is_empty() || days.len() > 10 => return Err(e),
                Err(_) => return self.matches(&[league.to_string()], &days),
            }
        }
        // Sitenin günü Amerika saatiyle: aralığın bir gün sonrasına taşan UTC tarihleri de içeride.
        let son = chrono::NaiveDate::parse_from_str(to, "%Y%m%d")
            .ok()
            .and_then(|d| d.succ_opt())
            .map(|d| d.format("%Y%m%d").to_string())
            .unwrap_or_else(|| to.to_string());
        let gun = |m: &Match| m.date.get(..10).unwrap_or("").replace('-', "");
        out.retain(|m| (from..=son.as_str()).contains(&gun(m).as_str()));
        let canli: Vec<String> = days
            .into_iter()
            .filter(|d| near_today(d) && out.iter().any(|m| gun(m) == *d))
            .collect();
        if !canli.is_empty() {
            for taze in self
                .matches(&[league.to_string()], &canli)
                .unwrap_or_default()
            {
                match out.iter_mut().find(|m| m.id == taze.id) {
                    Some(m) => *m = taze,
                    None => out.push(taze),
                }
            }
        }
        Ok(out)
    }

    /// Hafta görünümü: seçilen ligler, iki tarih arası (en çok 10 gün). Ligler aynı anda istenir.
    pub fn week(&self, leagues: &[String], from: &str, to: &str) -> Result<Vec<Match>, String> {
        let days = days_between(from, to);
        if days.is_empty() || days.len() > 10 {
            return Err("Geçersiz tarih aralığı".into());
        }
        let list: Vec<&String> = leagues.iter().filter(|l| gecerli(l)).collect();
        let results: Vec<Result<Vec<Match>, String>> = std::thread::scope(|s| {
            let hs: Vec<_> = list
                .iter()
                .map(|l| s.spawn(move || self.range(l, from, to)))
                .collect();
            hs.into_iter()
                .map(|h| {
                    h.join()
                        .unwrap_or_else(|_| Err("İstek yarıda kaldı".into()))
                })
                .collect()
        });
        let mut out: Vec<Match> = Vec::new();
        let mut first_err = None;
        let mut ok = list.is_empty();
        for r in results {
            match r {
                Ok(ms) => {
                    ok = true;
                    for m in ms {
                        if !out.iter().any(|x| x.id == m.id && x.league == m.league) {
                            out.push(m);
                        }
                    }
                }
                Err(e) => {
                    first_err.get_or_insert(e);
                }
            }
        }
        if !ok {
            return Err(first_err.unwrap_or_else(|| "Maçlar alınamadı".into()));
        }
        out.sort_by(|a, b| a.date.cmp(&b.date).then(a.league.cmp(&b.league)));
        Ok(out)
    }
}

/// Sezonun başladığı yıl (Temmuz'dan önceyse bir önceki yıl): 2025-26 sezonu → 2025.
fn season_year() -> i32 {
    use chrono::Datelike;
    let now = chrono::Utc::now();
    if now.month() >= 7 {
        now.year()
    } else {
        now.year() - 1
    }
}

/// İki tarih arasındaki günler (YYYYMMDD, ikisi dahil); bozuksa boş.
pub fn days_between(from: &str, to: &str) -> Vec<String> {
    let p = |d: &str| chrono::NaiveDate::parse_from_str(d, "%Y%m%d").ok();
    let (Some(a), Some(b)) = (p(from), p(to)) else {
        return Vec::new();
    };
    if b < a || (b - a).num_days() > 400 {
        return Vec::new();
    }
    a.iter_days()
        .take_while(|d| *d <= b)
        .map(|d| d.format("%Y%m%d").to_string())
        .collect()
}

/// Maçlardaki gollerden gol krallığı (kendi kalesine sayılmaz); eşitlikte ada göre.
pub fn scorers(matches: &[Match], top: usize) -> Vec<Leader> {
    let mut map: HashMap<(String, String), (u32, Team)> = HashMap::new();
    for m in matches {
        for e in &m.events {
            if !(e.kind == "goal" || e.kind == "pen") || e.player.is_empty() {
                continue;
            }
            let t = if e.side == "home" {
                &m.home.team
            } else {
                &m.away.team
            };
            let entry = map
                .entry((e.player.clone(), t.id.clone()))
                .or_insert((0, t.clone()));
            entry.0 += 1;
        }
    }
    let mut out: Vec<Leader> = map
        .into_iter()
        .map(|((name, _), (value, team))| Leader {
            name,
            photo: String::new(),
            team,
            value,
        })
        .collect();
    out.sort_by(|a, b| b.value.cmp(&a.value).then(a.name.cmp(&b.name)));
    out.truncate(top);
    out
}

/// Favorilerin izlenmesi: oynanan maç varken 45 sn'de, yakında başlayacak maç yokken 10 dk'da bir bakılır.
impl Football {
    /// Bir tur: favorilerin bugünkü maçlarını alır, değişiklikleri bildirir, paneli günceller; bir sonraki
    /// bakışa kadar beklenecek süreyi (sn) döner.
    fn tick(&self, app: &tauri::AppHandle, favs: &[Fav]) -> u64 {
        use tauri::{Emitter, Manager};
        let now = chrono::Utc::now();
        let leagues = watch_leagues(favs, chrono::Datelike::month(&now));
        let days = [
            (now - chrono::Duration::days(1))
                .format("%Y%m%d")
                .to_string(),
            now.format("%Y%m%d").to_string(),
        ];
        let Ok(list) = self.matches(&leagues, &days) else {
            return 120;
        };
        let t = now.timestamp();
        let mine: Vec<Match> = list
            .into_iter()
            .filter(|m| is_fav(favs, m))
            .filter(|m| {
                let k = kickoff(&m.date).unwrap_or(t);
                // Oynanan; 12 saat içinde başlayacak; ya da 3 saat önce bitmiş.
                m.state == "in"
                    || (m.state == "pre" && k - t < 12 * 3600)
                    || (m.state == "post" && t - k < 5 * 3600)
            })
            .collect();
        let notify = app
            .state::<crate::db::Db>()
            .setting_json::<bool>(NOTIFY_KEY)
            .unwrap_or(true);
        {
            let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
            for m in &mine {
                let key = format!("{}:{}", m.league, m.id);
                if notify {
                    for text in changes(seen.get(&key), m) {
                        deliver(app, &text);
                    }
                }
                seen.insert(key, Snap::of(m));
            }
            seen.retain(|k, _| mine.iter().any(|m| format!("{}:{}", m.league, m.id) == *k));
        }
        *self.live.lock().unwrap_or_else(|e| e.into_inner()) = mine.clone();
        let _ = app.emit("football-live", &mine);
        let soon = mine.iter().any(|m| {
            m.state == "in"
                || (m.state == "pre" && kickoff(&m.date).is_some_and(|k| k - t < 20 * 60))
        });
        if soon {
            45
        } else {
            600
        }
    }

    /// Favorilerin canlı / bugünkü maçları (panel açılınca).
    pub fn live(&self) -> Vec<Match> {
        self.live.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// Favorilerin maç oynayabileceği turnuvalar: kendi ligi, ülkesinin kupası, Avrupa kupaları; milli takımda milli
/// turnuvalar. Favori bir Avrupa kupası sayfasından eklendiyse ligi bilinmediğinden bütün liglere de bakılır.
/// Elemeler ve süper kupa yalnız temmuz–ağustosta (`ay`).
fn watch_leagues(favs: &[Fav], ay: u32) -> Vec<String> {
    let mut v: Vec<&str> = favs.iter().flat_map(|f| competitions(&f.league)).collect();
    if favs
        .iter()
        .any(|f| f.league.starts_with("uefa.") && !milli(&f.league))
    {
        v.extend(LEAGUES.iter().map(|(s, _)| *s));
    }
    v.retain(|s| (7..=8).contains(&ay) || !(s.ends_with("_qual") || *s == "uefa.super_cup"));
    v.sort();
    v.dedup();
    v.into_iter().map(str::to_string).collect()
}

/// Bildirimi gösterir: oyun ön plandaysa ekran göstergesi (oyunun üstünde), değilse Windows bildirimi.
fn deliver(app: &tauri::AppHandle, text: &str) {
    use tauri::Manager;
    crate::log!("Futbol: {text}");
    // Sağ alttan kayan GMID bildirimi (oyunda da görünür); bildirim kartları kapatıldıysa Windows bildirimi.
    let cards = app
        .state::<crate::db::Db>()
        .setting_json::<bool>("ui.osd")
        .unwrap_or(true);
    if cards {
        let (title, body) = toast_parts(text);
        crate::overlay::show_toast(app, "trophy", &title, body);
    } else {
        crate::overlay::system_notification(app, NOTIFY_KEY, "⚽ GMID Futbol", text);
    }
}

/// "GOL! Fenerbahçe 1-0 …" → ("Gol!", "Fenerbahçe 1-0 …"); "Maç başladı: A – B" → ("Maç başladı", "A – B").
pub fn toast_parts(text: &str) -> (String, String) {
    if let Some(rest) = text.strip_prefix("GOL!") {
        return ("Gol!".into(), rest.trim().to_string());
    }
    match text.split_once(": ") {
        Some((t, b)) if t.chars().count() <= 24 => (t.to_string(), b.to_string()),
        _ => ("Futbol".into(), text.to_string()),
    }
}

/// Açılıştan 40 sn sonra başlar; favori yoksa 10 dk'da bir yalnızca ayara bakar.
pub fn start(app: &tauri::AppHandle) {
    use tauri::Manager;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(40));
        loop {
            let favs: Vec<Fav> = app
                .state::<crate::db::Db>()
                .setting_json(FAVS_KEY)
                .unwrap_or_default();
            let wait = if favs.is_empty() {
                600
            } else {
                app.state::<Football>().tick(&app, &favs)
            };
            crate::util::bekle(Duration::from_secs(wait));
        }
    });
}

/// Favoriler değişince (ya da elle) hemen bir tur.
pub fn refresh_now(app: &tauri::AppHandle) {
    use tauri::Manager;
    let app = app.clone();
    std::thread::spawn(move || {
        let favs: Vec<Fav> = app
            .state::<crate::db::Db>()
            .setting_json(FAVS_KEY)
            .unwrap_or_default();
        app.state::<Football>().tick(&app, &favs);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfers_are_parsed() {
        let v: Value = serde_json::from_str(r#"{"transactions":[
            {"date":"2025-01-22T08:00Z","athlete":{"id":"1","displayName":"Wilfried Zaha"},"from":{"id":"432","displayName":"Galatasaray","abbreviation":"GS"},"to":{"id":"9","displayName":"Charlotte FC"},"type":"Loan","amount":0.0},
            {"date":"2025-02-05T08:00Z","athlete":{"id":"2","displayName":"Mario Lemina"},"from":{"displayName":"Wolves"},"to":{"id":"432","displayName":"Galatasaray"},"type":"Fee","amount":7500000.0}
        ]}"#).unwrap();
        let t = parse_transfers(&v);
        assert_eq!(t[0].player, "Mario Lemina");
        assert_eq!(t[0].kind, "fee");
        assert_eq!(t[0].from.logo, "");
        assert_eq!(t[1].kind, "loan");
        assert!(t[1].from.logo.ends_with("/432.png"));
    }
    use serde_json::json;

    fn sample() -> Value {
        json!({ "events": [
          { "id": "701", "date": "2026-10-18T17:00Z", "competitions": [{
            "status": { "displayClock": "67'", "type": { "name": "STATUS_SECOND_HALF", "state": "in" } },
            "competitors": [
              { "homeAway": "home", "score": "2", "team": { "id": "1", "displayName": "Galatasaray", "shortDisplayName": "Galatasaray", "logo": "https://x/gs.png" } },
              { "homeAway": "away", "score": "1", "team": { "id": "2", "displayName": "Fenerbahce", "shortDisplayName": "Fenerbahce" } }
            ],
            "details": [
              { "type": { "text": "Goal" }, "scoringPlay": true, "clock": { "displayClock": "12'" }, "team": { "id": "1" }, "athletesInvolved": [{ "displayName": "Icardi" }] },
              { "type": { "text": "Yellow Card" }, "yellowCard": true, "clock": { "displayClock": "30'" }, "team": { "id": "2" } },
              { "type": { "text": "Penalty - Scored" }, "scoringPlay": true, "penaltyKick": true, "clock": { "displayClock": "45'+2'" }, "team": { "id": "2" }, "athletesInvolved": [{ "displayName": "Dzeko" }] },
              { "type": { "text": "Own Goal" }, "scoringPlay": true, "ownGoal": true, "clock": { "displayClock": "60'" }, "team": { "id": "1" }, "athletesInvolved": [{ "displayName": "Kim" }] },
              { "type": { "text": "Red Card" }, "redCard": true, "clock": { "displayClock": "61'" }, "team": { "id": "2" }, "athletesInvolved": [{ "displayName": "Fred" }] }
            ] }] },
          { "id": "702", "date": "2026-10-19T16:00Z", "competitions": [{
            "status": { "displayClock": "0'", "type": { "name": "STATUS_SCHEDULED", "state": "pre" } },
            "competitors": [
              { "homeAway": "away", "score": "0", "team": { "id": "3", "displayName": "Besiktas" } },
              { "homeAway": "home", "score": "0", "team": { "id": "4", "displayName": "Trabzonspor" } }
            ] }] }
        ]})
    }

    #[test]
    fn notifications_have_a_title() {
        assert_eq!(
            toast_parts("GOL! Fenerbahçe 1-0 Galatasaray · 23' Dzeko"),
            (
                "Gol!".to_string(),
                "Fenerbahçe 1-0 Galatasaray · 23' Dzeko".to_string()
            )
        );
        assert_eq!(
            toast_parts("Maç başladı: Fenerbahçe – Galatasaray").0,
            "Maç başladı"
        );
        assert_eq!(toast_parts("Kırmızı kart").0, "Futbol");
    }

    #[test]
    fn cups_are_watched_too() {
        let f = |league: &str| Fav {
            league: league.into(),
            id: "436".into(),
            name: "Fenerbahçe".into(),
            logo: String::new(),
        };
        let l = watch_leagues(&[f("tur.1")], 11);
        assert!(!l.iter().any(|x| x.ends_with("_qual")));
        assert!(watch_leagues(&[f("tur.1")], 8).contains(&"uefa.champions_qual".to_string()));
        assert_eq!(watch_leagues(&[f("uefa.nations")], 11).len(), MILLI.len());
        // Süper Lig'den eklenen favorinin Avrupa maçı da bildirilir (kimlik her turnuvada aynı).
        let mut m = parse_scoreboard("uefa.champions", &sample()).remove(0);
        m.home.team.id = "436".into();
        assert!(is_fav(&[f("tur.1")], &m));
        assert!(l.contains(&"tur.1".to_string()) && l.contains(&"uefa.europa".to_string()));
        assert!(!l.contains(&"eng.1".to_string()));
        assert!(watch_leagues(&[f("uefa.europa")], 11).len() == LEAGUES.len());
    }

    #[test]
    fn scoreboard_is_read() {
        let m = parse_scoreboard("tur.1", &sample());
        assert_eq!(m.len(), 2);
        let a = &m[0];
        assert_eq!((a.state.as_str(), a.status.as_str()), ("in", "67'"));
        assert_eq!(a.home.team.name, "Galatasaray");
        assert_eq!(a.home.team.logo, "https://x/gs.png");
        assert_eq!((a.home.score, a.away.score), (Some(2), Some(1)));
        // Sarı kart listeye girmez; gol, penaltı, kendi kalesine, kırmızı girer.
        let kinds: Vec<_> = a
            .events
            .iter()
            .map(|e| (e.kind.as_str(), e.side.as_str()))
            .collect();
        assert_eq!(
            kinds,
            [
                ("goal", "home"),
                ("pen", "away"),
                ("own", "home"),
                ("red", "away")
            ]
        );
        assert_eq!(a.events[1].minute, "45'+2'");
        assert_eq!(a.events[1].player, "Dzeko");
        // Başlamamış maçta skor yok; ev sahibi sırası "homeAway"e göre.
        let b = &m[1];
        assert_eq!(b.home.team.name, "Trabzonspor");
        assert_eq!((b.home.score, b.status.as_str()), (None, ""));
    }

    #[test]
    fn statuses() {
        assert_eq!(status_text("STATUS_HALFTIME", "in", "45'"), "İY");
        assert_eq!(status_text("STATUS_FULL_TIME", "post", "90'"), "MS");
        assert_eq!(status_text("STATUS_POSTPONED", "post", ""), "Ertelendi");
        assert_eq!(status_text("STATUS_FIRST_HALF", "in", "23'"), "23'");
        assert_eq!(status_text("STATUS_SCHEDULED", "pre", "0'"), "");
        assert_eq!(status_text("BILINMEYEN", "post", ""), "MS");
    }

    #[test]
    fn standings_are_read() {
        let entry = |id: &str, name: &str, rank: f64, pts: f64, note: Value| {
            json!({ "team": { "id": id, "displayName": name, "logos": [{ "href": format!("https://x/{id}.png") }] },
                    "note": note,
                    "stats": [
                      { "name": "rank", "value": rank }, { "name": "gamesPlayed", "value": 8.0 },
                      { "name": "wins", "value": 6.0 }, { "name": "ties", "value": 1.0 }, { "name": "losses", "value": 1.0 },
                      { "name": "pointsFor", "value": 18.0 }, { "name": "pointsAgainst", "value": 6.0 },
                      { "name": "points", "value": pts } ] })
        };
        let v = json!({ "children": [{ "name": "Super Lig", "standings": { "entries": [
            entry("2", "Fenerbahce", 2.0, 19.0, json!({})),
            entry("1", "Galatasaray", 1.0, 22.0, json!({ "description": "Champions League", "color": "#81D6AC" }))
        ] } }] });
        let g = parse_standings(&v);
        assert_eq!(g.len(), 1);
        let r = &g[0].rows;
        assert_eq!(r[0].team.name, "Galatasaray");
        assert_eq!(
            (r[0].rank, r[0].points, r[0].played, r[0].gf, r[0].ga),
            (1, 22, 8, 18, 6)
        );
        assert_eq!(r[0].team.logo, "https://x/1.png");
        assert_eq!(
            (r[0].note.as_str(), r[0].color.as_str()),
            ("Champions League", "#81D6AC")
        );
        assert_eq!(r[1].note, "");
        assert!(parse_standings(&json!({})).is_empty());
    }

    #[test]
    fn only_known_leagues_and_days() {
        let f = Football::default();
        // Bilinmeyen lig ve bozuk gün ağa hiç gitmez.
        assert!(f
            .matches(&["../evil".into()], &["20261018".into()])
            .unwrap()
            .is_empty());
        assert!(f
            .matches(&["tur.1".into()], &["2026-10".into()])
            .unwrap()
            .is_empty());
        assert!(f.standings("x").is_err());
    }

    #[test]
    fn minutes_and_object_scores() {
        assert_eq!(minute_of(&json!({ "value": 1380.0 })), "23'");
        assert_eq!(
            minute_of(&json!({ "value": 1380.0, "displayClock": "23'" })),
            "23'"
        );
        assert_eq!(minute_of(&json!({})), "");
        assert_eq!(
            score_of(&json!({ "value": 2.0, "displayValue": "2" })),
            Some(2)
        );
        assert_eq!(score_of(&json!({ "value": 3.0 })), Some(3));
        assert_eq!(score_of(&json!("1")), Some(1));
        assert_eq!(score_of(&json!(null)), None);
    }

    #[test]
    fn roster_flat_and_grouped() {
        let flat = json!({ "athletes": [
            { "id": "9", "displayName": "M. Icardi", "jersey": "9", "age": 32, "citizenship": "Argentina",
              "position": { "name": "Forward", "abbreviation": "F" }, "headshot": { "href": "https://x/9.png" } },
            { "id": "1", "displayName": "F. Muslera", "jersey": "1", "position": { "name": "Goalkeeper", "abbreviation": "G" } },
            { "id": "4", "displayName": "D. Sanchez", "jersey": "6", "position": { "name": "Center Back" } }
        ]});
        let r = parse_roster(&flat);
        let names: Vec<_> = r
            .iter()
            .map(|p| (p.pos.as_str(), p.name.as_str()))
            .collect();
        assert_eq!(
            names,
            [("G", "F. Muslera"), ("D", "D. Sanchez"), ("F", "M. Icardi")]
        );
        assert_eq!(r[2].age, Some(32));
        assert_eq!(r[2].nation, "Argentina");
        assert_eq!(r[2].photo, "https://x/9.png");
        let grouped = json!({ "athletes": [
            { "position": "Midfielders", "items": [ { "id": "8", "displayName": "L. Torreira", "jersey": "34", "position": { "abbreviation": "M" } } ] }
        ]});
        assert_eq!(parse_roster(&grouped)[0].pos, "M");
        assert!(parse_roster(&json!({})).is_empty());
    }

    #[test]
    fn team_pages_look_at_cups_too() {
        let c = competitions("tur.1");
        for want in [
            "tur.1",
            "uefa.europa_qual",
            "uefa.champions",
            "uefa.europa",
            "uefa.europa.conf",
        ] {
            assert!(c.contains(&want), "{want} yok");
        }
        assert!(!c.contains(&"eng.fa"));
        assert!(competitions("eng.1").contains(&"eng.league_cup"));
        // Avrupa kupasından açılınca başka ülkelerin kupalarına bakılmaz.
        assert!(competitions("uefa.europa")
            .iter()
            .all(|s| s.starts_with("uefa.")));
    }

    /// Gerçek ESPN (ağ ister): `cargo test futbol_canli -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn futbol_canli() {
        let f = Football::default();
        let now = chrono::Utc::now();
        let g = |n: i64| {
            (now + chrono::Duration::days(n))
                .format("%Y%m%d")
                .to_string()
        };
        let hepsi: Vec<String> = LEAGUES.iter().map(|(s, _)| s.to_string()).collect();
        for (a, b) in [(-9, -2), (-6, 1), (-6, 1), (2, 9)] {
            let t = Instant::now();
            let l = f.week(&hepsi, &g(a), &g(b)).unwrap();
            println!("{a}..{b}: {} maç, {} ms", l.len(), t.elapsed().as_millis());
        }
        for (lig, id) in [("tur.1", "432"), ("uefa.nations", "465")] {
            let p = f.team(lig, id).unwrap();
            println!("{} ({}) kadro {}", p.team.name, p.league, p.players.len());
            for m in p.results.iter().take(4).chain(p.fixtures.iter().take(4)) {
                println!(
                    "  {} {} {:?} {}-{}",
                    m.date, m.league, m.state, m.home.team.name, m.away.team.name
                );
            }
            assert!(p.results.len() > 3 && !p.fixtures.is_empty());
        }
        for (l, _) in LEAGUES {
            let s = f
                .standings(l)
                .map(|g| g.iter().map(|x| x.rows.len()).sum::<usize>());
            let k = f.leaders(l).map(|k| {
                (
                    k.goals.len(),
                    k.assists.len(),
                    k.goals.first().map(|x| x.name.clone()),
                )
            });
            println!(
                "{l}: puan {s:?} krallık {k:?} transfer {:?}",
                f.transfers(l).map(|(y, t)| (y, t.len()))
            );
        }
    }

    #[test]
    fn schedule_is_split() {
        let ev = |id: &str, date: &str, state: &str| {
            json!({ "id": id, "date": date, "competitions": [{
            "status": { "type": { "name": "", "state": state } },
            "competitors": [
              { "homeAway": "home", "score": { "value": 1.0, "displayValue": "1" }, "team": { "id": "1", "displayName": "A" } },
              { "homeAway": "away", "score": { "value": 0.0, "displayValue": "0" }, "team": { "id": "2", "displayName": "B" } } ] }] })
        };
        let v = json!({ "events": [ev("a", "2026-09-01T18:00Z", "post"), ev("b", "2026-10-01T18:00Z", "post"), ev("c", "2026-11-01T18:00Z", "pre")] });
        let (done, next) = split_schedule("tur.1", &v);
        assert_eq!(
            done.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["b", "a"]
        );
        assert_eq!(done[0].home.score, Some(1));
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].home.score, None);
    }

    #[test]
    fn leaders_and_refs() {
        let v = json!({ "categories": [
            { "name": "goalsLeaders", "displayName": "Goals", "leaders": [
                { "value": 9.0, "athlete": { "$ref": "http://sports.core.api.espn.com/v2/sports/soccer/leagues/tur.1/seasons/2025/athletes/1" },
                  "team": { "$ref": "http://sports.core.api.espn.com/v2/sports/soccer/leagues/tur.1/seasons/2025/teams/2" } } ] },
            { "name": "assistsLeaders", "displayName": "Assists", "leaders": [] }
        ]});
        let g = leader_refs(&v, "goal");
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].0, 9);
        assert!(leader_refs(&v, "assist").is_empty());
        assert_eq!(
            safe_ref(&g[0].1).as_deref(),
            Some("https://sports.core.api.espn.com/v2/sports/soccer/leagues/tur.1/seasons/2025/athletes/1")
        );
        // Başka bir adrese asla gidilmez.
        assert_eq!(safe_ref("https://evil.example/x"), None);
        assert_eq!(safe_ref("file:///C:/x"), None);
        let f = Football::default();
        assert!(f.team("tur.1", "../1").is_err());
        assert!(f.leaders("x").is_err());
    }

    #[test]
    fn days_and_scorers() {
        assert_eq!(
            days_between("20261012", "20261014"),
            ["20261012", "20261013", "20261014"]
        );
        assert_eq!(days_between("20261229", "20270102").len(), 5);
        assert!(days_between("20261014", "20261012").is_empty());
        assert!(days_between("bozuk", "20261012").is_empty());
        let m = parse_scoreboard("tur.1", &sample());
        let s = scorers(&m, 10);
        // Icardi (gol) ve Dzeko (penaltı) sayılır; kendi kalesine (Kim) ve kırmızı kart (Fred) sayılmaz.
        let names: Vec<_> = s
            .iter()
            .map(|l| (l.name.as_str(), l.value, l.team.name.as_str()))
            .collect();
        assert_eq!(
            names,
            [("Dzeko", 1, "Fenerbahçe"), ("Icardi", 1, "Galatasaray")]
        );
        let twice = [m.clone(), m].concat();
        assert_eq!(scorers(&twice, 1)[0].value, 2);
        assert!(Football::default()
            .week(&["tur.1".into()], "20261020", "20261001")
            .is_err());
    }

    #[test]
    fn notifications_on_changes() {
        let m0 = &parse_scoreboard("tur.1", &sample())[0]; // canlı, 2–1
                                                           // İlk görülen maç: bildirim yok.
        assert!(changes(None, m0).is_empty());
        // Başlamamıştı, şimdi 2–1: başladı + iki ev sahibi golü… değil: skor farkı başına bir bildirim.
        let pre = Snap {
            state: "pre".into(),
            home: None,
            away: None,
        };
        let c = changes(Some(&pre), m0);
        assert_eq!(c[0], "Maç başladı: Galatasaray – Fenerbahçe");
        assert!(
            c[1].starts_with("GOL! Galatasaray 2–1 Fenerbahçe · Kim"),
            "{c:?}"
        );
        assert!(
            c[2].starts_with("GOL! Galatasaray 2–1 Fenerbahçe · Dzeko 45'+2'"),
            "{c:?}"
        );
        // Aynı hâl: bildirim yok.
        assert!(changes(Some(&Snap::of(m0)), m0).is_empty());
        // Bitti.
        let mut end = m0.clone();
        end.state = "post".into();
        assert_eq!(
            changes(Some(&Snap::of(m0)), &end),
            ["Maç bitti: Galatasaray 2–1 Fenerbahçe"]
        );
        assert_eq!(kickoff("2026-10-18T17:00Z"), Some(1_792_342_800));
        assert_eq!(kickoff("2026-10-18T17:00:00Z"), Some(1_792_342_800));
        let favs = [Fav {
            league: "tur.1".into(),
            id: "2".into(),
            ..Default::default()
        }];
        assert!(is_fav(&favs, m0));
        let other = [Fav {
            league: "eng.1".into(),
            id: "99".into(),
            ..Default::default()
        }];
        assert!(!is_fav(&other, m0));
    }
}
