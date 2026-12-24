// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Oyun kütüphanesi ve süre takibi (Discord gibi):
//! - **İçe aktarma:** Steam ve Epic'te kurulu oyunlar, Steam'in tuttuğu süre (`scan`).
//! - **Canlı algılama:** 5 sn'de bir çalışan programlara bakılır; bir oyunun klasöründen (ya da bilinen
//!   exe adıyla) çalışan program varsa oturum başlar, kapanınca biter (`play_sessions`).
//! - **Bilgi ve kapak:** Steam mağazasından, Türkçe (`meta`).
//!
//! Her oyunda iki süre görünür: **gerçek oynama** (GMID'in ölçtüğü) ve **Steam'deki süre** (kart toplama
//! programlarıyla şişebilir).

pub mod kunye;
pub mod meta;
pub mod procs;
pub mod scan;
pub mod suggest;
pub mod vdf;

use crate::db::Db;
use crate::paths::DataDir;
use crate::util::{new_id, now_ms};
use rusqlite::{params, OptionalExtension, Row};
use scan::Found;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// Bu kadar kısa süren oturumlar (yanlışlıkla açıp kapama, başlatıcı) kaydedilmez.
const MIN_SESSION_SECS: i64 = 30;
const TICK: Duration = Duration::from_secs(5);
/// İki tur arası bundan uzunsa bilgisayar uyumuştur (ya da saati değişmiştir): o ara oynama süresi sayılmaz.
const EN_UZUN_TUR: i64 = 60_000;
pub const TRACK_KEY: &str = "games.track";

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: String,
    pub name: String,
    pub source: String,
    pub source_id: String,
    pub install_dir: Option<String>,
    pub exes: Vec<String>,
    pub launch: Option<String>,
    pub steam_appid: Option<i64>,
    pub cover: Option<String>,
    pub header: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    /// Künye: bütün geliştiriciler, yayımcılar, tasarımcılar ve yönetmenler.
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub designers: Vec<String>,
    pub directors: Vec<String>,
    pub year: Option<i64>,
    pub description: Option<String>,
    pub genres: Vec<String>,
    pub categories: Vec<String>,
    /// Türkçe etiketler (Roguelike, Co-op, Açık dünya…): Puanlarım süzgeci.
    pub tags: Vec<String>,
    /// Kütüphanede mi (yoksa yalnızca Puanlarım'da: puanlanmış ama kurulu değil).
    pub in_library: bool,
    pub platform_minutes: i64,
    pub platform_last_played: Option<i64>,
    pub hidden: bool,
    pub added_at: i64,
    /// GMID'in ölçtüğü toplam (saniye; açık oturum dahil).
    pub played_seconds: i64,
    pub sessions: i64,
    /// Son oynama (ms): GMID'in ya da platformun bildiği en yeni.
    pub last_played: Option<i64>,
    /// Şu an açık mı (açıksa ne zamandan beri, ms).
    pub running_since: Option<i64>,
    /// Elle değil, GMID'in oyun algılaması bulup ekledi (kartta "Otomatik eklendi").
    pub auto: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub game_id: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub seconds: i64,
}

struct Running {
    session: String,
    /// Bu oturumda gerçekten oynanan (ms) ve en son sayıldığı an.
    oynanan: i64,
    son: i64,
    /// Veritabanına en son yazılan süre (sn).
    yazilan: i64,
}

impl Running {
    fn say(&mut self, now: i64) {
        let gecen = now - self.son;
        if (0..=EN_UZUN_TUR).contains(&gecen) {
            self.oynanan += gecen;
        }
        self.son = now;
    }
}

/// Algılama için oyunun izleri.
struct Matcher {
    id: String,
    /// Küçük harfli kurulum klasörü (sonu ayraçlı).
    dir: Option<String>,
    exes: Vec<String>,
    /// Pencere başlığıyla tanınanlar: (exe, başlığın başı). Minecraft: `javaw.exe@minecraft`.
    titled: Vec<(String, String)>,
}

#[derive(Default)]
pub struct Games {
    running: Mutex<HashMap<String, Running>>,
    matchers: Mutex<Option<Vec<Matcher>>>,
    meta_busy: AtomicBool,
    suggest: Mutex<SuggestState>,
}

/// "Kütüphaneye ekleyeyim mi?" için çalışma anı durumu.
#[derive(Default)]
struct SuggestState {
    list: Option<std::sync::Arc<suggest::DetectList>>,
    /// Bilinen oyun ilk ne zaman görüldü: yol → (pid, ms).
    seen: HashMap<String, (u32, i64)>,
    /// Hangi açılışında soruldu: yol → pid (aynı açılışta bir daha sorulmaz).
    asked: HashMap<String, u32>,
    /// Ön plandaki tam ekran program: (pid, başlangıç ms).
    fullscreen: Option<(u32, i64)>,
    /// Şu an kartı gösterilen öneriler (yollar).
    showing: Vec<String>,
    /// Oyun sırasında sorulanlar: tam ekran oyunun üstünde kart görünmeyebilir, oyun kapanınca yeniden
    /// gösterilir (cevaplanmadıysa). yol → pid
    after_exit: HashMap<String, u32>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub path: String,
    pub exe: String,
    pub name: String,
    pub reason: String,
    pub seen_at: i64,
}

fn json_list(s: Option<String>) -> Vec<String> {
    s.and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

const COLUMNS: &str = "g.id, g.name, g.source, g.source_id, g.install_dir, g.exes, g.launch,
    g.steam_appid, g.cover, g.header, g.developer, g.publisher, g.year, g.description, g.genres,
    g.categories, g.platform_minutes, g.platform_last_played, g.hidden, g.added_at,
    COALESCE(SUM(s.seconds), 0), COUNT(s.id), MAX(COALESCE(s.ended_at, s.started_at)),
    g.tags, g.in_library,
    EXISTS(SELECT 1 FROM game_suggestions gs WHERE g.source = 'manual' AND gs.path = g.source_id),
    g.developers, g.publishers, g.designers, g.directors";

fn from_row(r: &Row) -> rusqlite::Result<Game> {
    let platform_last: Option<i64> = r.get(17)?;
    let ours: Option<i64> = r.get(22)?;
    Ok(Game {
        id: r.get(0)?,
        name: r.get(1)?,
        source: r.get(2)?,
        source_id: r.get(3)?,
        install_dir: r.get(4)?,
        exes: json_list(r.get(5)?),
        launch: r.get(6)?,
        steam_appid: r.get(7)?,
        cover: r.get(8)?,
        header: r.get(9)?,
        developer: r.get(10)?,
        publisher: r.get(11)?,
        developers: json_list(r.get(26)?),
        publishers: json_list(r.get(27)?),
        designers: json_list(r.get(28)?),
        directors: json_list(r.get(29)?),
        year: r.get(12)?,
        description: r.get(13)?,
        genres: json_list(r.get(14)?),
        categories: json_list(r.get(15)?),
        tags: json_list(r.get(23)?),
        in_library: r.get::<_, i64>(24)? != 0,
        platform_minutes: r.get(16)?,
        platform_last_played: platform_last,
        hidden: r.get::<_, i64>(18)? != 0,
        added_at: r.get(19)?,
        played_seconds: r.get(20)?,
        sessions: r.get(21)?,
        last_played: ours.max(platform_last),
        running_since: None,
        auto: r.get::<_, i64>(25)? != 0,
    })
}

/// Oyun adı karşılaştırması: harf ve rakamlar, küçük harf ("Unturned™" = "unturned").
fn same_name(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Kütüphanedeki aynı oyunun kopyalarını birleştirir (aynı Steam kimliği ya da aynı ad). Süreler, klipler
/// ve puanlar kalan karta taşınır; Steam'den gelen kart tercih edilir. Dönen: kaldırılan kopya sayısı.
pub(crate) fn dedupe(conn: &rusqlite::Connection) -> usize {
    let by_path = merge_manual_into_installed(conn);
    by_path + dedupe_by_name(conn)
}

/// Genel adlı exe'ler (birçok oyunda aynı): bunlarla eşleştirme yapılmaz.
const GENERIC_EXES: &[&str] = &[
    "launcher.exe",
    "game.exe",
    "start.exe",
    "play.exe",
    "setup.exe",
    "unins000.exe",
    "crashreporter.exe",
    "crashhandler.exe",
    "unitycrashhandler64.exe",
    "unitycrashhandler32.exe",
    "uninstall.exe",
    "updater.exe",
    "client.exe",
    "main.exe",
    "app.exe",
];

/// Elle eklenmiş oyun, taramada bulunan bir oyunun kurulum klasöründeki exe'yse (ya da exe adı o oyunun
/// exe'leriyle aynıysa) adları farklı olsa da aynı oyundur ("RustClient" ↔ "Rust", "cs2" ↔ "Counter-Strike 2").
fn merge_manual_into_installed(conn: &rusqlite::Connection) -> usize {
    type Row = (String, String, String, String, Option<String>, String);
    let rows: Vec<Row> = match conn.prepare(
        "SELECT id, name, source, source_id, install_dir, exes FROM games WHERE in_library = 1
         ORDER BY (source = 'steam') DESC, added_at ASC",
    ) {
        Ok(mut st) => st
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })
            .map(|it| it.filter_map(Result::ok).collect())
            .unwrap_or_default(),
        Err(_) => return 0,
    };
    let mut exes: Vec<Vec<String>> = rows
        .iter()
        .map(|r| serde_json::from_str(&r.5).unwrap_or_default())
        .collect();
    let mut merged = 0;
    for (i, (id, name, source, source_id, _, _)) in rows.iter().enumerate() {
        if source != "manual" {
            continue;
        }
        let keeper = rows.iter().enumerate().position(|(k, r)| {
            r.2 != "manual"
                && k != i
                && manual_matches(source_id, &rows[i].5, r.4.as_deref(), &exes[k])
        });
        let Some(k) = keeper else { continue };
        let kid = rows[k].0.clone();
        let extra = std::mem::take(&mut exes[i]);
        let mut target = std::mem::take(&mut exes[k]);
        if merge_into(conn, id, &kid, &mut target, extra, source, name) {
            merged += 1;
        }
        exes[k] = target;
    }
    merged
}

/// Elle eklenen oyun (exe yolu, exe listesi JSON) bu kurulu oyunla aynı mı?
fn manual_matches(path: &str, exes_json: &str, dir: Option<&str>, exes: &[String]) -> bool {
    let norm = |p: &str| p.replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let path = norm(path);
    let inside = dir
        .map(norm)
        .is_some_and(|d| !d.is_empty() && path.starts_with(&format!("{d}\\")));
    let own: Vec<String> = serde_json::from_str(exes_json).unwrap_or_default();
    inside
        || own.iter().any(|e| {
            !GENERIC_EXES.contains(&e.to_lowercase().as_str())
                && exes.iter().any(|x| x.eq_ignore_ascii_case(e))
        })
}

/// `id` kartını `kid` kartına taşır (süreler, klipler, puanlar, exe'ler) ve siler.
fn merge_into(
    conn: &rusqlite::Connection,
    id: &str,
    kid: &str,
    kid_exes: &mut Vec<String>,
    extra: Vec<String>,
    source: &str,
    name: &str,
) -> bool {
    for e in extra {
        if !kid_exes.contains(&e) {
            kid_exes.push(e);
        }
    }
    let _ = conn.execute(
        "UPDATE play_sessions SET game_id = ?2 WHERE game_id = ?1",
        params![id, kid],
    );
    let _ = conn.execute(
        "UPDATE captures SET game_id = ?2 WHERE game_id = ?1",
        params![id, kid],
    );
    let _ = conn.execute(
            "UPDATE OR IGNORE reviews SET subject_id = ?2 WHERE subject_kind = 'game' AND subject_id = ?1",
            params![id, kid],
        );
    let _ = conn.execute(
        "DELETE FROM reviews WHERE subject_kind = 'game' AND subject_id = ?1",
        [id],
    );
    let _ = conn.execute(
            "UPDATE games SET exes = ?2,
                platform_minutes = MAX(platform_minutes, (SELECT platform_minutes FROM games WHERE id = ?3))
             WHERE id = ?1",
            params![kid, serde_json::to_string(kid_exes).unwrap_or_else(|_| "[]".into()), id],
        );
    // Elle eklenmiş kopya: o exe bir daha kendiliğinden ayrı oyun olarak önerilmesin.
    if source == "manual" {
        let _ = conn.execute(
            "INSERT INTO game_suggestions (path, exe, name, reason, state, seen_at)
                 SELECT source_id, '', name, 'merged', 'ignored', ?2 FROM games WHERE id = ?1
                 ON CONFLICT(path) DO UPDATE SET state = 'ignored'",
            params![id, now_ms()],
        );
    }
    let ok = conn
        .execute("DELETE FROM games WHERE id = ?1", [id])
        .is_ok();
    if ok {
        crate::log!("Kütüphane: çift oyun birleştirildi ({name})");
    }
    ok
}

fn dedupe_by_name(conn: &rusqlite::Connection) -> usize {
    type Row = (String, String, String, Option<i64>, String);
    let rows: Vec<Row> = match conn.prepare(
        "SELECT id, name, source, steam_appid, exes FROM games WHERE in_library = 1
         ORDER BY (source = 'steam') DESC, hidden ASC, added_at ASC",
    ) {
        Ok(mut st) => st
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .map(|it| it.filter_map(Result::ok).collect())
            .unwrap_or_default(),
        Err(_) => return 0,
    };
    let mut by_app: HashMap<i64, usize> = HashMap::new();
    let mut by_name: HashMap<String, usize> = HashMap::new();
    let mut exes: Vec<Vec<String>> = rows
        .iter()
        .map(|r| serde_json::from_str(&r.4).unwrap_or_default())
        .collect();
    let mut merged = 0;
    for (i, (id, name, source, appid, _)) in rows.iter().enumerate() {
        let key = same_name(name);
        let keeper = appid.and_then(|a| by_app.get(&a).copied()).or_else(|| {
            (!key.is_empty())
                .then(|| by_name.get(&key).copied())
                .flatten()
        });
        let Some(k) = keeper else {
            if let Some(a) = appid {
                by_app.insert(*a, i);
            }
            if !key.is_empty() {
                by_name.entry(key).or_insert(i);
            }
            continue;
        };
        let kid = rows[k].0.clone();
        let extra = std::mem::take(&mut exes[i]);
        if merge_into(conn, id, &kid, &mut exes[k], extra, source, name) {
            merged += 1;
        }
    }
    merged
}

impl Games {
    pub fn list(&self, db: &Db) -> Result<Vec<Game>, String> {
        // Veritabanı kilidi, oturum kilidinden önce bırakılır (algılama turu ters sırayla alıyor).
        let mut games: Vec<Game> = {
            let conn = db.conn();
            let mut stmt = conn
                .prepare(&format!(
                    "SELECT {COLUMNS} FROM games g LEFT JOIN play_sessions s ON s.game_id = g.id
                     GROUP BY g.id ORDER BY g.name COLLATE NOCASE"
                ))
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], from_row)
                .map_err(|e| e.to_string())?
                .filter_map(Result::ok)
                .collect();
            rows
        };
        let running = self.running.lock().unwrap_or_else(|e| e.into_inner());
        for g in &mut games {
            if let Some(r) = running.get(&g.id) {
                // Arayüz "şu an − başlangıç" gösterir; uykuda geçen süre çıkmasın diye başlangıç oynanan süreden bulunur.
                g.running_since = Some(r.son - r.oynanan);
                // Veritabanındaki süre dakikada bir yazılır; arayüz anlık görsün.
                g.played_seconds += r.oynanan / 1000 - r.yazilan;
                g.last_played = Some(now_ms());
            }
        }
        Ok(games)
    }

    fn invalidate(&self) {
        *self.matchers.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Taramada bulunanlar; kütüphanede olanlar işaretli.
    pub fn scan(&self, db: &Db) -> Vec<Found> {
        let have: Vec<(String, String, String)> = {
            let conn = db.conn();
            let mut stmt = match conn
                .prepare("SELECT source, source_id, exes FROM games WHERE in_library = 1")
            {
                Ok(s) => s,
                Err(_) => return Vec::new(),
            };
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map(|rows| rows.filter_map(Result::ok).collect())
                .unwrap_or_default()
        };
        scan::all()
            .into_iter()
            .map(|mut f| {
                f.already = have.iter().any(|(s, i, ex)| {
                    (*s == f.source && *i == f.source_id)
                        || (s == "manual"
                            && manual_matches(i, ex, f.install_dir.as_deref(), &f.exes))
                });
                f
            })
            .collect()
    }

    /// Seçilenleri kütüphaneye ekler (varsa kurulum bilgisi ve Steam süresi güncellenir).
    pub fn import(&self, app: &AppHandle, found: &[Found]) -> Result<usize, String> {
        let db = app.state::<Db>();
        let mut added = 0;
        {
            let conn = db.conn();
            for f in found {
                // Elle eklenen oyun kütüphanede aynı adla zaten varsa yenisi açılmaz; exe'si o karta eklenir.
                if f.source == "manual" {
                    let want = same_name(&f.name);
                    let twin: Option<(String, String)> = conn
                        .prepare("SELECT id, name, exes FROM games WHERE in_library = 1")
                        .ok()
                        .and_then(|mut st| {
                            st.query_map([], |r| {
                                Ok((
                                    r.get::<_, String>(0)?,
                                    r.get::<_, String>(1)?,
                                    r.get::<_, String>(2)?,
                                ))
                            })
                            .ok()
                            .and_then(|mut it| {
                                it.find_map(|r| {
                                    r.ok()
                                        .filter(|(_, n, _)| {
                                            same_name(n) == want && !want.is_empty()
                                        })
                                        .map(|(id, _, ex)| (id, ex))
                                })
                            })
                        });
                    if let Some((id, ex)) = twin {
                        let mut list: Vec<String> = serde_json::from_str(&ex).unwrap_or_default();
                        for e in &f.exes {
                            if !list.contains(e) {
                                list.push(e.clone());
                            }
                        }
                        conn.execute(
                            "UPDATE games SET exes = ?2, hidden = 0 WHERE id = ?1",
                            params![
                                id,
                                serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
                            ],
                        )
                        .map_err(|e| e.to_string())?;
                        continue;
                    }
                }
                let n = conn
                    .execute(
                        "INSERT INTO games (id, name, source, source_id, install_dir, exes, launch,
                            steam_appid, platform_minutes, platform_last_played, added_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                         ON CONFLICT(source, source_id) DO UPDATE SET
                            install_dir = excluded.install_dir, exes = excluded.exes,
                            launch = excluded.launch, hidden = 0, in_library = 1,
                            platform_minutes = MAX(platform_minutes, excluded.platform_minutes),
                            platform_last_played = COALESCE(excluded.platform_last_played, platform_last_played)",
                        params![
                            new_id(),
                            f.name,
                            f.source,
                            f.source_id,
                            f.install_dir,
                            serde_json::to_string(&f.exes).unwrap_or_else(|_| "[]".into()),
                            f.launch,
                            f.steam_appid,
                            f.platform_minutes,
                            f.last_played,
                            now_ms()
                        ],
                    )
                    .map_err(|e| e.to_string())?;
                added += n;
            }
            dedupe(&conn);
        }
        self.invalidate();
        let _ = app.emit("games-changed", ());
        self.fetch_meta(app);
        Ok(added)
    }

    /// Elle ekleme (çalışan uygulamalardan ya da exe seçerek).
    pub fn add_manual(&self, app: &AppHandle, name: &str, exe: &str) -> Result<(), String> {
        let path = Path::new(exe);
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .filter(|n| n.ends_with(".exe") || !cfg!(windows))
            .ok_or("Bir .exe dosyası seç")?;
        let name = name.trim();
        let name = if name.is_empty() {
            path.file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| file.clone())
        } else {
            name.to_string()
        };
        self.import(
            app,
            &[Found {
                source: "manual".into(),
                source_id: exe.to_lowercase(),
                name,
                install_dir: None,
                exes: vec![file],
                launch: Some(exe.to_string()),
                steam_appid: None,
                platform_minutes: 0,
                last_played: None,
                already: false,
            }],
        )
        .map(|_| ())
    }

    /// Puanlarım'a kütüphanede olmayan bir oyun ekler (konsolda oynanan, silinmiş, istek listesi…).
    /// Steam'de bulunduysa onun kimliğiyle (bilgi ve kapak gelir); yoksa yalnızca adıyla.
    pub fn add_archive(
        &self,
        app: &AppHandle,
        appid: Option<i64>,
        name: &str,
    ) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Oyunun adını yaz".into());
        }
        let id = {
            let db = app.state::<Db>();
            let conn = db.conn();
            let (source, source_id) = match appid {
                Some(a) => ("steam".to_string(), a.to_string()),
                None => ("archive".to_string(), new_id()),
            };
            conn.execute(
                "INSERT INTO games (id, name, source, source_id, steam_appid, in_library, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6) ON CONFLICT(source, source_id) DO NOTHING",
                params![new_id(), name, source, source_id, appid, now_ms()],
            )
            .map_err(|e| e.to_string())?;
            conn.query_row(
                "SELECT id FROM games WHERE source = ?1 AND source_id = ?2",
                params![source, source_id],
                |r| r.get::<_, String>(0),
            )
            .map_err(|e| e.to_string())?
        };
        let _ = app.emit("games-changed", ());
        self.fetch_meta(app);
        Ok(id)
    }

    pub fn set_hidden(&self, app: &AppHandle, id: &str, hidden: bool) -> Result<(), String> {
        app.state::<Db>()
            .conn()
            .execute(
                "UPDATE games SET hidden = ?2 WHERE id = ?1",
                params![id, hidden as i64],
            )
            .map_err(|e| e.to_string())?;
        self.invalidate();
        let _ = app.emit("games-changed", ());
        Ok(())
    }

    pub fn rename(&self, app: &AppHandle, id: &str, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Ad boş olamaz".into());
        }
        app.state::<Db>()
            .conn()
            .execute(
                "UPDATE games SET name = ?2 WHERE id = ?1",
                params![id, name],
            )
            .map_err(|e| e.to_string())?;
        let _ = app.emit("games-changed", ());
        Ok(())
    }

    /// Kütüphaneden kaldırır (oturumları da). Oyunun kendisine dokunulmaz. Puanlanmışsa
    /// Puanlarım'da kalır (puanı ve süreleri durur), yalnızca algılanmaz olur.
    pub fn remove(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        if let Some(r) = self
            .running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id)
        {
            finish(&app.state::<Db>(), &r, now_ms());
        }
        {
            let db = app.state::<Db>();
            let conn = db.conn();
            // Elle ya da kendiliğinden eklenmiş (exe yoluyla) oyun kaldırılınca bir daha kendiliğinden eklenmesin.
            let manual: Option<(String, String)> = conn
                .query_row(
                    "SELECT source_id, name FROM games WHERE id = ?1 AND source = 'manual'",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .ok();
            if let Some((path, name)) = manual {
                let exe = Path::new(&path)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let _ = conn.execute(
                    "INSERT INTO game_suggestions (path, exe, name, reason, state, seen_at)
                     VALUES (?1, ?2, ?3, 'removed', 'ignored', ?4)
                     ON CONFLICT(path) DO UPDATE SET state = 'ignored'",
                    params![path, exe, name, now_ms()],
                );
            }
            let reviewed: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM reviews WHERE subject_kind = 'game' AND subject_id = ?1)",
                    [id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if reviewed {
                conn.execute(
                    "UPDATE games SET in_library = 0, install_dir = NULL, exes = '[]', launch = NULL
                     WHERE id = ?1",
                    [id],
                )
            } else {
                conn.execute("DELETE FROM games WHERE id = ?1", [id])
            }
            .map_err(|e| e.to_string())?;
        }
        self.invalidate();
        let _ = app.emit("games-changed", ());
        Ok(())
    }

    /// Bilgisi henüz alınmamış oyunlar için arka planda Steam mağazasına sorar.
    pub fn fetch_meta(&self, app: &AppHandle) {
        if self.meta_busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = app.clone();
        std::thread::spawn(move || {
            let games = app.state::<Games>();
            let db = app.state::<Db>();
            let covers = app
                .state::<DataDir>()
                .folder(Some("Kapaklar"))
                .join("Oyunlar");
            loop {
                crate::panel::oyun_bitsin(&app);
                let next: Option<(String, String, Option<i64>)> = db
                    .conn()
                    .query_row(
                        "SELECT id, name, steam_appid FROM games WHERE meta_at IS NULL LIMIT 1",
                        [],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()
                    .ok()
                    .flatten();
                let Some((id, name, appid)) = next else {
                    break;
                };
                match fill_meta(&db, &covers, &id, &name, appid) {
                    Ok(()) => {
                        let _ = app.emit("games-changed", ());
                    }
                    Err(e) => {
                        // İnternet yoksa sonra yeniden denenir (açılışta ya da yeni taramada).
                        crate::log!("Oyun bilgisi alınamadı ({name}): {e}");
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(1200));
            }
            fetch_credits(&app, &db);
            // Bilgisi gelince Steam kimliği belli olur: aynı oyunun elle eklenmiş kopyası artık birleştirilebilir.
            if dedupe(&db.conn()) > 0 {
                games.invalidate();
                let _ = app.emit("games-changed", ());
            }
            games.meta_busy.store(false, Ordering::SeqCst);
        });
    }

    /// Bilgileri yeniden alır (yanlış eşleşme ya da güncel kapak için).
    pub fn refresh_meta(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        app.state::<Db>()
            .conn()
            .execute(
                "UPDATE games SET meta_at = NULL, credits_at = NULL, steam_appid = CASE WHEN source = 'steam'
                    THEN steam_appid ELSE NULL END WHERE id = ?1",
                [id],
            )
            .map_err(|e| e.to_string())?;
        self.fetch_meta(app);
        Ok(())
    }

    /// Künyeyi elle düzeltir (kaynaklarda olmayan bağımsız oyunlar için).
    pub fn set_credits(&self, db: &Db, id: &str, k: &kunye::Kunye) -> Result<(), String> {
        let temiz = |v: &[String]| -> Vec<String> {
            let mut out: Vec<String> = Vec::new();
            for x in v.iter().map(|x| x.trim()).filter(|x| !x.is_empty()) {
                if out.len() < 12 && !out.iter().any(|o| o == x) {
                    out.push(x.chars().take(80).collect());
                }
            }
            out
        };
        let (g, y) = (temiz(&k.gelistirici), temiz(&k.yayimci));
        db.conn()
            .execute(
                "UPDATE games SET designers = ?2, directors = ?3, developers = ?4, publishers = ?5,
                    developer = ?6, publisher = ?7, credits_at = ?8 WHERE id = ?1",
                params![
                    id,
                    liste_yaz(&temiz(&k.tasarimci)),
                    liste_yaz(&temiz(&k.yonetmen)),
                    liste_yaz(&g),
                    liste_yaz(&y),
                    g.first(),
                    y.first(),
                    now_ms()
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn sessions(&self, db: &Db, since: i64) -> Result<Vec<Session>, String> {
        let conn = db.conn();
        let mut stmt = conn
            .prepare(
                "SELECT s.id, s.game_id, s.started_at, s.ended_at, s.seconds FROM play_sessions s
                 JOIN games g ON g.id = s.game_id
                 WHERE COALESCE(s.ended_at, s.started_at) >= ?1 ORDER BY s.started_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let mut out: Vec<Session> = stmt
            .query_map([since], |r| {
                Ok(Session {
                    id: r.get(0)?,
                    game_id: r.get(1)?,
                    started_at: r.get(2)?,
                    ended_at: r.get(3)?,
                    seconds: r.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        let now = now_ms();
        for s in out.iter_mut().filter(|s| s.ended_at.is_none()) {
            s.seconds = (now - s.started_at) / 1000;
        }
        Ok(out)
    }

    fn matchers(&self, db: &Db) -> std::sync::MutexGuard<'_, Option<Vec<Matcher>>> {
        let mut guard = self.matchers.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            let conn = db.conn();
            let list = conn
                .prepare("SELECT id, source, install_dir, exes FROM games WHERE hidden = 0 AND in_library = 1")
                .and_then(|mut stmt| {
                    stmt.query_map([], |r| {
                        let source: String = r.get(1)?;
                        let dir: Option<String> = r.get(2)?;
                        Ok(Matcher {
                            id: r.get(0)?,
                            // Elle eklenenlerde klasör ortak olabilir (ör. D:\Oyunlar): yalnızca exe adı.
                            dir: dir.filter(|d| source != "manual" && d.len() > 3).map(|d| {
                                let d = d.to_lowercase().replace('/', "\\");
                                if d.ends_with('\\') {
                                    d
                                } else {
                                    format!("{d}\\")
                                }
                            }),
                            exes: json_list(r.get(3)?)
                                .into_iter()
                                .filter(|e: &String| !e.contains('@'))
                                .collect(),
                            titled: json_list(r.get(3)?)
                                .into_iter()
                                .filter_map(|e: String| {
                                    e.split_once('@')
                                        .map(|(x, t)| (x.to_string(), t.to_lowercase()))
                                })
                                .collect(),
                        })
                    })
                    .map(|rows| rows.filter_map(Result::ok).collect::<Vec<_>>())
                })
                .unwrap_or_default();
            *guard = Some(list);
        }
        guard
    }

    /// Bir tur: çalışan oyunları bulur, oturumları açar/kapatır.
    fn tick(&self, app: &AppHandle) {
        let procs = procs::list();
        // Liste bir an alınamadıysa (hiç program yok olamaz) açık oyunlar kapanmış sayılmaz.
        if procs.is_empty() {
            return;
        }
        // Pencere başlıkları yalnızca başlıkla tanınan bir oyun varsa okunur.
        let need_titles = self
            .matchers(&app.state::<Db>())
            .as_deref()
            .unwrap_or_default()
            .iter()
            .any(|m| !m.titled.is_empty());
        let titles: HashMap<u32, String> = if need_titles {
            procs::windowed().into_iter().collect()
        } else {
            HashMap::new()
        };
        self.suggest_tick(app, &procs, &titles);
        if self.step(&app.state::<Db>(), &procs, &titles, now_ms()) {
            let _ = app.emit("games-changed", ());
        }
        let running = self.running_ids();
        app.state::<crate::gamemode::GameMode>()
            .follow_games(app, &running);
    }

    /// Algılamanın kendisi; bir oyun açıldı ya da kapandıysa `true`.
    fn step(
        &self,
        db: &Db,
        procs: &[procs::Proc],
        titles: &HashMap<u32, String>,
        now: i64,
    ) -> bool {
        let me = std::process::id();
        let now_running: Vec<String> = {
            let guard = self.matchers(db);
            guard
                .as_deref()
                .unwrap_or_default()
                .iter()
                .filter(|m| procs.iter().any(|p| p.pid != me && matches(m, p, titles)))
                .map(|m| m.id.clone())
                .collect()
        };
        let mut changed = false;
        let mut running = self.running.lock().unwrap_or_else(|e| e.into_inner());
        for r in running.values_mut() {
            r.say(now);
        }
        for id in &now_running {
            if !running.contains_key(id) {
                let session = new_id();
                let _ = db.conn().execute(
                    "INSERT INTO play_sessions (id, game_id, started_at, seconds) VALUES (?1, ?2, ?3, 0)",
                    params![session, id, now],
                );
                running.insert(
                    id.clone(),
                    Running {
                        session,
                        oynanan: 0,
                        son: now,
                        yazilan: 0,
                    },
                );
                changed = true;
            }
        }
        let stopped: Vec<String> = running
            .keys()
            .filter(|id| !now_running.contains(id))
            .cloned()
            .collect();
        for id in stopped {
            if let Some(r) = running.remove(&id) {
                finish(db, &r, now);
                changed = true;
            }
        }
        // Çökme ya da kapanmaya karşı süre dakikada bir yazılır.
        for r in running.values_mut() {
            if r.oynanan / 1000 - r.yazilan >= 60 {
                r.yazilan = r.oynanan / 1000;
                let _ = db.conn().execute(
                    "UPDATE play_sessions SET seconds = ?2 WHERE id = ?1",
                    params![r.session, r.yazilan],
                );
            }
        }
        changed
    }

    /// Kütüphanede olmayan bir oyun açıldıysa sormadan kütüphaneye ekler (süresi hemen işlesin); köşede kısa
    /// bir bildirim çıkar. Kütüphaneden kaldırılan bir daha eklenmez.
    fn suggest_tick(&self, app: &AppHandle, procs: &[procs::Proc], titles: &HashMap<u32, String>) {
        let db = app.state::<Db>();
        if !db.setting_json::<bool>(suggest::ASK_KEY).unwrap_or(true) {
            return;
        }
        let me = std::process::id();
        let now = now_ms();
        let mut st = self.suggest.lock().unwrap_or_else(|e| e.into_inner());
        let mut candidates: Vec<(&procs::Proc, String, &'static str)> = Vec::new();
        if let Some(list) = st.list.clone() {
            for p in procs {
                if p.path.is_empty() || suggest::system_path(&p.path) {
                    continue;
                }
                if let Some(name) = list.find(p) {
                    candidates.push((p, name.to_string(), "discord"));
                }
            }
        }
        match procs::foreground_fullscreen() {
            Some((pid, title)) => {
                let since = match st.fullscreen {
                    Some((p, t)) if p == pid => t,
                    _ => {
                        st.fullscreen = Some((pid, now));
                        now
                    }
                };
                if let Some(p) = procs.iter().find(|p| p.pid == pid) {
                    if now - since >= suggest::FULLSCREEN_AFTER_MS
                        && !p.path.is_empty()
                        && !suggest::not_a_game(p)
                        && !candidates.iter().any(|(c, _, _)| c.pid == pid)
                    {
                        candidates.push((p, suggest::clean_title(&title, &p.path), "fullscreen"));
                    }
                }
            }
            None => st.fullscreen = None,
        }
        // Görülmeyenleri unut.
        st.seen
            .retain(|path, _| procs.iter().any(|p| &p.path == path));
        let mut raised = false;
        // Oyun kapandı: cevaplanmadıysa kart yeniden (artık masaüstündesin, görünür).
        let closed: Vec<String> = st
            .after_exit
            .iter()
            .filter(|(_, pid)| !procs.iter().any(|p| p.pid == **pid))
            .map(|(path, _)| path.clone())
            .collect();
        for path in closed {
            st.after_exit.remove(&path);
            let pending: bool = db
                .conn()
                .query_row(
                    "SELECT state = 'pending' FROM game_suggestions WHERE path = ?1",
                    [&path],
                    |r| r.get(0),
                )
                .unwrap_or(false);
            if pending {
                if !st.showing.contains(&path) {
                    st.showing.push(path);
                }
                raised = true;
            }
        }
        let guard = self.matchers(&db);
        let matchers = guard.as_deref().unwrap_or_default();
        let mut to_add: Vec<(String, String)> = Vec::new();
        for (p, name, reason) in candidates {
            if p.pid == me || matchers.iter().any(|m| matches(m, p, titles)) {
                continue;
            }
            let key = p.path.clone();
            if reason == "discord" {
                let first = match st.seen.get(&key) {
                    Some((pid, t)) if *pid == p.pid => *t,
                    _ => {
                        st.seen.insert(key.clone(), (p.pid, now));
                        now
                    }
                };
                if now - first < suggest::KNOWN_AFTER_MS {
                    continue;
                }
            }
            if st.asked.get(&key) == Some(&p.pid) {
                continue;
            }
            st.asked.insert(key.clone(), p.pid);
            let ignored: bool = db
                .conn()
                .query_row(
                    "SELECT state = 'ignored' FROM game_suggestions WHERE path = ?1",
                    [&key],
                    |r| r.get(0),
                )
                .unwrap_or(false);
            if ignored {
                continue;
            }
            to_add.push((name, key));
        }
        drop(guard);
        drop(st);
        for (name, path) in to_add {
            match self.add_manual(app, &name, &path) {
                Ok(()) => {
                    let _ = db
                        .conn()
                        .execute("DELETE FROM game_suggestions WHERE path = ?1", [&path]);
                    crate::log!("Yeni oyun kütüphaneye eklendi: {name} ({path})");
                    crate::overlay::show_osd(
                        app,
                        "library",
                        format!("Kütüphaneye eklendi: {name}"),
                    );
                    let _ = app.emit("games-suggestions", ());
                }
                Err(e) => crate::log!("Yeni oyun eklenemedi ({name}): {e}"),
            }
        }
        if raised {
            crate::overlay::raise_alerts_quiet(app);
            let _ = app.emit("games-suggestions", ());
        }
    }

    fn suggestion_rows(db: &Db, only: Option<&[String]>) -> Vec<Suggestion> {
        let conn = db.conn();
        let mut stmt = match conn.prepare(
            "SELECT path, exe, name, reason, seen_at FROM game_suggestions
             WHERE state = 'pending' ORDER BY seen_at DESC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map([], |r| {
            Ok(Suggestion {
                path: r.get(0)?,
                exe: r.get(1)?,
                name: r.get(2)?,
                reason: r.get(3)?,
                seen_at: r.get(4)?,
            })
        })
        .map(|rows| {
            rows.filter_map(Result::ok)
                .filter(|s| match only {
                    None => true,
                    Some(o) => o.contains(&s.path),
                })
                .collect()
        })
        .unwrap_or_default()
    }

    /// Kütüphane'de gösterilen, henüz cevaplanmamış öneriler.
    pub fn suggestions(&self, db: &Db) -> Vec<Suggestion> {
        Self::suggestion_rows(db, None)
    }

    /// Sağ altta kartı açık olanlar.
    pub fn showing_suggestions(&self, db: &Db) -> Vec<Suggestion> {
        let showing = self
            .suggest
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .showing
            .clone();
        Self::suggestion_rows(db, Some(&showing))
    }

    /// Cevap: `add` (kütüphaneye ekle), `later` (şimdi değil), `never` (bir daha sorma).
    pub fn answer_suggestion(
        &self,
        app: &AppHandle,
        path: &str,
        action: &str,
        name: Option<String>,
    ) -> Result<(), String> {
        let db = app.state::<Db>();
        {
            let mut st = self.suggest.lock().unwrap_or_else(|e| e.into_inner());
            st.showing.retain(|p| p != path);
            st.after_exit.remove(path);
        }
        match action {
            "add" => {
                let row = Self::suggestion_rows(&db, Some(&[path.to_string()]))
                    .into_iter()
                    .next()
                    .ok_or("Öneri bulunamadı")?;
                let name = name
                    .map(|n| n.trim().to_string())
                    .filter(|n| !n.is_empty())
                    .unwrap_or(row.name);
                self.add_manual(app, &name, &row.path)?;
                db.conn()
                    .execute("DELETE FROM game_suggestions WHERE path = ?1", [path])
                    .map_err(|e| e.to_string())?;
            }
            "never" => {
                db.conn()
                    .execute(
                        "UPDATE game_suggestions SET state = 'ignored' WHERE path = ?1",
                        [path],
                    )
                    .map_err(|e| e.to_string())?;
            }
            _ => {}
        }
        let _ = app.emit_to(crate::overlay::ALERTS, "alerts-changed", ());
        let _ = app.emit("games-suggestions", ());
        Ok(())
    }

    /// Bu süreç kütüphanedeki bir oyunun mu?
    pub fn oyun_mu(&self, db: &Db, pid: u32) -> bool {
        let Some(p) = procs::list().into_iter().find(|p| p.pid == pid) else {
            return false;
        };
        let titles = procs::windowed().into_iter().collect();
        self.matchers(db)
            .as_deref()
            .unwrap_or_default()
            .iter()
            .any(|m| matches(m, &p, &titles))
    }

    /// Kütüphanedeki oyunların çalışan süreçleri.
    pub fn surecler(&self, db: &Db) -> Vec<u32> {
        let titles = procs::windowed().into_iter().collect();
        let m = self.matchers(db);
        let m = m.as_deref().unwrap_or_default();
        procs::list()
            .into_iter()
            .filter(|p| m.iter().any(|m| matches(m, p, &titles)))
            .map(|p| p.pid)
            .collect()
    }

    /// Şu an açık oyunların kimlikleri (klipleri o anki oyuna bağlamak için).
    pub fn running_ids(&self) -> Vec<String> {
        self.running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keys()
            .cloned()
            .collect()
    }

    /// Uygulama kapanırken açık oturumları bitirir.
    pub fn shutdown(&self, db: &Db) {
        let now = now_ms();
        for (_, mut r) in self
            .running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain()
        {
            r.say(now);
            finish(db, &r, now);
        }
    }

    /// Çalışan, pencereli uygulamalar (kütüphanede olmayanlar): "Oyun ekle" listesi.
    pub fn running_apps(&self, db: &Db) -> Vec<RunningApp> {
        let have: Vec<String> = self
            .matchers(db)
            .as_deref()
            .unwrap_or_default()
            .iter()
            .flat_map(|m| m.exes.clone())
            .collect();
        let procs = procs::list();
        let me = std::process::id();
        let mut out: Vec<RunningApp> = procs::windowed()
            .into_iter()
            .filter_map(|(pid, title)| {
                let p = procs.iter().find(|p| p.pid == pid && p.pid != me)?;
                let sys = p.path.starts_with("c:\\windows\\")
                    || [
                        "explorer.exe",
                        "applicationframehost.exe",
                        "textinputhost.exe",
                        "gmid-tool.exe",
                    ]
                    .contains(&p.name.as_str());
                (!sys && !p.path.is_empty() && !have.contains(&p.name)).then(|| RunningApp {
                    name: p.name.clone(),
                    path: p.path.clone(),
                    title,
                })
            })
            .collect();
        out.sort_by_key(|a| a.title.to_lowercase());
        out.dedup_by(|a, b| a.path == b.path);
        out
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RunningApp {
    pub name: String,
    pub path: String,
    /// Pencere başlığı (çoğu oyunda oyunun adı).
    pub title: String,
}

fn matches(m: &Matcher, p: &procs::Proc, titles: &HashMap<u32, String>) -> bool {
    if m.titled.iter().any(|(exe, prefix)| {
        *exe == p.name
            && titles
                .get(&p.pid)
                .is_some_and(|t| t.to_lowercase().starts_with(prefix.as_str()))
    }) {
        return true;
    }
    match (&m.dir, p.path.is_empty()) {
        (Some(dir), false) => p.path.starts_with(dir.as_str()),
        // Korumalı süreçlerin yolu okunamaz: exe adıyla.
        _ => m.exes.contains(&p.name),
    }
}

fn finish(db: &Db, r: &Running, now: i64) {
    let secs = r.oynanan / 1000;
    if secs < MIN_SESSION_SECS {
        let _ = db
            .conn()
            .execute("DELETE FROM play_sessions WHERE id = ?1", [&r.session]);
    } else {
        let _ = db.conn().execute(
            "UPDATE play_sessions SET ended_at = ?2, seconds = ?3 WHERE id = ?1",
            params![r.session, now, secs],
        );
    }
}

fn liste_yaz(v: &[String]) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "[]".into())
}

/// Künyesi olmayan oyunları sırayla tamamlar. Bağlantı yoksa kalanlar sonraki açılışa kalır.
fn fetch_credits(app: &AppHandle, db: &Db) {
    type Sira = (String, String, Option<i64>, Option<i64>, String);
    loop {
        crate::panel::oyun_bitsin(app);
        // Puanlananlar önce: künye en çok orada görünür.
        let next: Option<Sira> = db
            .conn()
            .query_row(
                "SELECT id, name, steam_appid, year, developers FROM games
                 WHERE credits_at IS NULL AND meta_at IS NOT NULL AND hidden = 0
                 ORDER BY EXISTS(SELECT 1 FROM reviews r WHERE r.subject_id = games.id) DESC, added_at
                 LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .ok()
            .flatten();
        let Some((id, name, appid, year, firmalar)) = next else {
            return;
        };
        // Eski kayıtlarda yalnızca ilk firma vardı: hepsi Steam'den bir kez daha sorulur.
        let steam = match appid {
            Some(a) if json_list(Some(firmalar)).is_empty() => {
                meta::details(a).ok().flatten().unwrap_or_default()
            }
            _ => meta::Meta::default(),
        };
        let k = match kunye::getir(&name, appid, year) {
            Ok(k) => k,
            Err(e) => {
                crate::log!("Künye alınamadı ({name}): {e}");
                return;
            }
        };
        if write_credits(&db.conn(), &id, &steam, &k, now_ms()).is_err() {
            return;
        }
        let _ = app.emit("games-changed", ());
        std::thread::sleep(Duration::from_millis(1200));
    }
}

/// Firmalarda Steam önceliklidir; Steam'de yoksa künyedekiler yazılır. Kişiler hep künyeden.
fn write_credits(
    conn: &rusqlite::Connection,
    id: &str,
    steam: &meta::Meta,
    k: &kunye::Kunye,
    now: i64,
) -> rusqlite::Result<usize> {
    let sec = |a: &[String], b: &[String]| liste_yaz(if a.is_empty() { b } else { a });
    conn.execute(
        "UPDATE games SET credits_at = ?2,
            designers = CASE WHEN ?3 = '[]' THEN designers ELSE ?3 END,
            directors = CASE WHEN ?4 = '[]' THEN directors ELSE ?4 END,
            developers = CASE WHEN developers = '[]' THEN ?5 ELSE developers END,
            publishers = CASE WHEN publishers = '[]' THEN ?6 ELSE publishers END WHERE id = ?1",
        params![
            id,
            now,
            liste_yaz(&k.tasarimci),
            liste_yaz(&k.yonetmen),
            sec(&steam.developers, &k.gelistirici),
            sec(&steam.publishers, &k.yayimci)
        ],
    )?;
    // Tek adlık eski alanlar (arama) da dolsun.
    conn.execute(
        "UPDATE games SET developer = COALESCE(developer, json_extract(developers, '$[0]')),
            publisher = COALESCE(publisher, json_extract(publishers, '$[0]')) WHERE id = ?1",
        [id],
    )
}

fn fill_meta(
    db: &Db,
    covers: &Path,
    id: &str,
    name: &str,
    appid: Option<i64>,
) -> Result<(), String> {
    let appid = match appid {
        Some(a) => Some(a),
        None => meta::search(name)?,
    };
    let Some(appid) = appid else {
        // Steam'de yok: kapak Microsoft Store'un dikey posterinden, yoksa Wikipedia'dan (VALORANT, LoL,
        // Minecraft…). Elle seçilen kapağa dokunulmaz; Wikipedia'dan gelen (çoğu zaman yatay logo) yenilenebilir.
        // Bir daha sorulmasın (elle "Bilgileri yenile" ile tekrar denenir).
        let manual_cover: bool = db
            .conn()
            .query_row(
                "SELECT cover IS NOT NULL AND cover NOT LIKE '%wiki-%' FROM games WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap_or(false);
        let cover = if manual_cover {
            None
        } else {
            let ms = meta::ms_store_image(name)
                .map_err(|e| crate::log!("Microsoft Store'a ulaşılamadı ({name}): {e}"))
                .ok()
                .flatten()
                .map(|u| (u, "ms"));
            let found = ms.or_else(|| {
                meta::wiki_image(name)
                    .map_err(|e| crate::log!("Wikipedia'ya ulaşılamadı ({name}): {e}"))
                    .ok()
                    .flatten()
                    .map(|u| (u, "wiki"))
            });
            let cover = found.and_then(|(url, kind)| {
                let ext = if url.to_lowercase().ends_with(".png") {
                    "png"
                } else {
                    "jpg"
                };
                let dest = covers.join(format!("{kind}-{id}.{ext}"));
                meta::download_image(&url, &dest)
                    .map(|_| dest.to_string_lossy().into_owned())
                    .map_err(|e| crate::log!("Kapak indirilemedi ({name}): {e}"))
                    .ok()
            });
            if cover.is_none() {
                crate::log!("Kapak bulunamadı: {name}");
            }
            cover
        };
        db.conn()
            .execute(
                "UPDATE games SET meta_at = ?2, cover = COALESCE(?3, cover) WHERE id = ?1",
                params![id, now_ms(), cover],
            )
            .map_err(|e| e.to_string())?;
        return Ok(());
    };
    let m = meta::details(appid)?.unwrap_or_default();
    let tags = meta::tr_tags(&meta::store_tags(appid), &m.categories);
    let cover_path: PathBuf = covers.join(format!("{appid}.jpg"));
    let cover = meta::download_cover(appid, m.header.as_deref(), &cover_path)
        .map(|_| cover_path.to_string_lossy().into_owned())
        .ok();
    db.conn()
        .execute(
            "UPDATE games SET steam_appid = ?2, cover = COALESCE(?3, cover), header = ?4,
                developer = ?5, publisher = ?6, year = ?7, description = ?8, genres = ?9,
                categories = ?10, meta_at = ?11, tags = ?12, developers = ?13, publishers = ?14
                WHERE id = ?1",
            params![
                id,
                appid,
                cover,
                m.header,
                m.developers.first(),
                m.publishers.first(),
                m.year,
                m.description,
                serde_json::to_string(&m.genres).unwrap_or_else(|_| "[]".into()),
                serde_json::to_string(&m.categories).unwrap_or_else(|_| "[]".into()),
                now_ms(),
                liste_yaz(&tags),
                liste_yaz(&m.developers),
                liste_yaz(&m.publishers)
            ],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Açılışta: yarım kalan oturumları kapatır, algılamayı ve eksik bilgileri başlatır.
pub fn start(app: &AppHandle) {
    {
        let db = app.state::<Db>();
        let conn = db.conn();
        let _ = conn.execute(
            "UPDATE play_sessions SET ended_at = started_at + seconds * 1000 WHERE ended_at IS NULL",
            [],
        );
        let _ = conn.execute(
            "DELETE FROM play_sessions WHERE seconds < ?1",
            [MIN_SESSION_SECS],
        );
        dedupe(&conn);
    }
    app.state::<Games>().fetch_meta(app);
    // Bilinen oyunlar listesi (Discord) arka planda; gelene kadar yalnızca tam ekran ipucu çalışır.
    {
        let app = app.clone();
        std::thread::spawn(move || {
            let cache = app
                .state::<DataDir>()
                .root()
                .join("Araclar")
                .join("oyun-listesi.json");
            if let Some(list) = suggest::load_list(&cache) {
                crate::log!("Bilinen oyun listesi hazır ({} exe)", list.len());
                app.state::<Games>()
                    .suggest
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .list = Some(std::sync::Arc::new(list));
            }
        });
    }
    let app = app.clone();
    std::thread::Builder::new()
        .name("oyun-algilama".into())
        .spawn(move || loop {
            std::thread::sleep(TICK);
            let enabled = app
                .state::<Db>()
                .setting_json::<bool>(TRACK_KEY)
                .unwrap_or(true);
            if enabled {
                app.state::<Games>().tick(&app);
            } else {
                // Algılama kapatıldıysa açık oturumlar hemen kapanır.
                app.state::<Games>().shutdown(&app.state::<Db>());
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    #[test]
    fn credits_keep_store_studios_and_fill_missing_ones() {
        let dir = std::env::temp_dir().join(format!("gmid-kunye-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("gmid.db")).unwrap();
        db.conn()
            .execute_batch(
                "INSERT INTO games (id, name, source, source_id, developer, added_at) VALUES
                   ('s', 'Elden Ring', 'steam', '1245620', 'FromSoftware', 1),
                   ('v', 'VALORANT', 'riot', 'v', NULL, 2);",
            )
            .unwrap();
        let k = |t: &str, g: &str| kunye::Kunye {
            tasarimci: vec![t.into()],
            gelistirici: vec![g.into()],
            yayimci: vec![g.into()],
            ..Default::default()
        };
        let steam = meta::Meta {
            developers: vec!["FromSoftware, Inc.".into()],
            ..Default::default()
        };
        write_credits(&db.conn(), "s", &steam, &k("Miyazaki", "FromSoftware"), 5).unwrap();
        write_credits(
            &db.conn(),
            "v",
            &meta::Meta::default(),
            &k("Trevor", "Riot"),
            5,
        )
        .unwrap();
        let games = Games::default().list(&db).unwrap();
        let g = |id: &str| games.iter().find(|g| g.id == id).unwrap().clone();
        assert_eq!(g("s").developers, ["FromSoftware, Inc."]);
        assert_eq!(g("s").publishers, ["FromSoftware"]);
        assert_eq!(g("s").developer.as_deref(), Some("FromSoftware"));
        assert_eq!(g("s").designers, ["Miyazaki"]);
        assert_eq!(g("v").developer.as_deref(), Some("Riot"));
        assert!(g("v").directors.is_empty());
        // Elle yazılan künye, kaynakta kimse yoksa yenilemede silinmez.
        let elle = kunye::Kunye {
            tasarimci: vec![" Ayşe ".into(), "Ayşe".into(), "".into()],
            gelistirici: vec!["Ev".into()],
            ..Default::default()
        };
        Games::default().set_credits(&db, "v", &elle).unwrap();
        let bos = kunye::Kunye::default();
        write_credits(&db.conn(), "v", &meta::Meta::default(), &bos, 9).unwrap();
        let games = Games::default().list(&db).unwrap();
        let v = games.iter().find(|g| g.id == "v").unwrap();
        assert_eq!(v.designers, ["Ayşe"]);
        assert_eq!(v.developer.as_deref(), Some("Ev"));
        assert!(v.publishers.is_empty());
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_games_are_merged() {
        let dir = std::env::temp_dir().join(format!("gmid-dedupe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("gmid.db")).unwrap();
        let conn = db.conn();
        conn.execute_batch(
            "INSERT INTO games (id, name, source, source_id, steam_appid, exes, added_at) VALUES
               ('s', 'Unturned', 'steam', '304930', 304930, '[\"unturned.exe\"]', 1),
               ('m1', 'Unturned', 'manual', 'c:\\a\\unturned.exe', NULL, '[\"unturned.exe\"]', 2),
               ('m2', 'Unturned™', 'manual', 'd:\\b\\unturned_be.exe', 304930, '[\"unturned_be.exe\"]', 3),
               ('x', 'Squad', 'manual', 'e:\\squad.exe', NULL, '[]', 4);
             INSERT INTO play_sessions (id, game_id, started_at, ended_at, seconds) VALUES ('p', 'm1', 1, 2, 300);",
        )
        .unwrap();
        assert_eq!(dedupe(&conn), 2);
        let left: i64 = conn
            .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 2);
        let owner: String = conn
            .query_row("SELECT game_id FROM play_sessions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(owner, "s");
        let exes: String = conn
            .query_row("SELECT exes FROM games WHERE id = 's'", [], |r| r.get(0))
            .unwrap();
        assert!(exes.contains("unturned_be.exe"));
        assert_eq!(dedupe(&conn), 0);
        // Adı farklı ama exe'si kurulu oyunun klasöründe: aynı oyun.
        conn.execute_batch(
            "INSERT INTO games (id, name, source, source_id, install_dir, exes, added_at) VALUES
               ('r', 'Rust', 'steam', '252490', 'D:\\Steam\\common\\Rust', '[\"rust.exe\",\"rustclient.exe\"]', 5),
               ('rm', 'RustClient', 'manual', 'd:\\steam\\common\\rust\\rustclient.exe', NULL, '[\"rustclient.exe\"]', 6),
               ('g', 'Başka', 'manual', 'c:\\x\\launcher.exe', NULL, '[\"launcher.exe\"]', 7),
               ('e', 'Epic Oyun', 'epic', 'abc', 'C:\\Epic\\Oyun', '[\"launcher.exe\"]', 8);",
        )
        .unwrap();
        assert_eq!(dedupe(&conn), 1);
        let ids: Vec<String> = conn
            .prepare("SELECT id FROM games ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(ids, ["e", "g", "r", "s", "x"]);
    }

    use super::*;

    #[test]
    fn sessions_open_and_close() {
        let dir = std::env::temp_dir().join(format!("gmid-games-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("gmid.db")).unwrap();
        db.conn()
            .execute(
                "INSERT INTO games (id, name, source, source_id, install_dir, exes, added_at)
                 VALUES ('g', 'Hades II', 'steam', '1', 'D:/Steam/common/Hades II', '[\"hades2.exe\"]', 0)",
                [],
            )
            .unwrap();
        let games = Games::default();
        let game = procs::Proc {
            pid: 99_999,
            name: "hades2.exe".into(),
            path: r"d:\steam\common\hades ii\hades2.exe".into(),
        };
        let bos = HashMap::new();
        let acik = |t: i64| games.step(&db, std::slice::from_ref(&game), &bos, t);
        let kapali = |t: i64| games.step(&db, &[], &bos, t);
        assert!(acik(0), "oyun açıldı");
        assert!(!acik(5_000), "değişiklik yok");
        assert_eq!(games.list(&db).unwrap()[0].running_since, Some(0));
        // Kısa oturum (yanlışlıkla açma) kaydedilmez.
        assert!(kapali(10_000));
        assert!(games.sessions(&db, 0).unwrap().is_empty());
        // 20 dk oyun, 8 saat uyku, 20 dk oyun daha: uyku oynama süresi sayılmaz.
        let t0 = 1_000_000;
        let uyku = 8 * 3_600_000;
        acik(t0);
        for k in 1..=240 {
            acik(t0 + k * 5_000);
        }
        for k in 240..480 {
            acik(t0 + uyku + k * 5_000);
        }
        let g = &games.list(&db).unwrap()[0];
        assert_eq!(g.played_seconds, 2395);
        let son = t0 + uyku + 479 * 5_000;
        assert_eq!(g.running_since, Some(son - 2_395_000));
        kapali(son + 5_000);
        let s = games.sessions(&db, 0).unwrap();
        assert_eq!((s.len(), s[0].seconds), (1, 2400));
        // Saat geri alınırsa süre eksiye düşmez.
        acik(t0);
        for k in 1..=10 {
            acik(t0 + k * 5_000);
        }
        acik(t0 - 9_000_000);
        kapali(t0 - 9_000_000 + 5_000);
        assert_eq!(games.list(&db).unwrap()[0].played_seconds, 2455);
        let g = &games.list(&db).unwrap()[0];
        assert_eq!((g.sessions, g.running_since), (2, None));
        // Gizlenen oyun izlenmez.
        db.conn()
            .execute("UPDATE games SET hidden = 1", [])
            .unwrap();
        games.invalidate();
        assert!(!acik(t0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn processes_are_matched_by_folder_or_name() {
        let steam = Matcher {
            id: "a".into(),
            dir: Some(r"d:\steam\steamapps\common\hades ii\".into()),
            exes: vec!["hades2.exe".into()],
            titled: vec![],
        };
        let manual = Matcher {
            id: "b".into(),
            dir: None,
            exes: vec!["valorant-win64-shipping.exe".into()],
            titled: vec![],
        };
        let mc = Matcher {
            id: "c".into(),
            dir: Some(r"c:\users\a\appdata\roaming\.minecraft\".into()),
            exes: vec![],
            titled: vec![("javaw.exe".into(), "minecraft".into())],
        };
        let p = |name: &str, path: &str| procs::Proc {
            pid: 10,
            name: name.into(),
            path: path.into(),
        };
        let none = HashMap::new();
        let m = |m: &Matcher, name: &str, path: &str| matches(m, &p(name, path), &none);
        assert!(m(
            &steam,
            "hades2.exe",
            r"d:\steam\steamapps\common\hades ii\bin\hades2.exe"
        ));
        assert!(m(
            &steam,
            "eac.exe",
            r"d:\steam\steamapps\common\hades ii\eac.exe"
        ));
        assert!(
            !m(&steam, "hades2.exe", r"c:\başka\hades2.exe"),
            "klasör dışı sayılmaz"
        );
        assert!(m(&steam, "hades2.exe", ""), "yol okunamazsa ad");
        assert!(m(&manual, "valorant-win64-shipping.exe", r"c:\riot\x.exe"));
        assert!(!m(&manual, "chrome.exe", r"c:\x\chrome.exe"));
        // Minecraft: hangi Java ile açılırsa açılsın, penceresi "Minecraft…" olan javaw.
        let java = p("javaw.exe", r"c:\program files\java\bin\javaw.exe");
        assert!(!matches(&mc, &java, &none));
        let titles: HashMap<u32, String> =
            [(10, "Minecraft* 1.21.4 - Singleplayer".to_string())].into();
        assert!(matches(&mc, &java, &titles));
        let other: HashMap<u32, String> = [(10, "IntelliJ IDEA".to_string())].into();
        assert!(!matches(&mc, &java, &other));
    }
}
