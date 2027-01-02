// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Oyun Modu: tek tıkla (ya da kütüphanedeki bir oyun açılınca kendiliğinden) oyuna hazırlanır,
//! kapanınca her şeyi eski haline getirir.
//!
//! - Güç planı → Yüksek performans (önceki plan hatırlanır)
//! - Ses çıkışı → seçilen cihaz (ör. kulaklık)
//! - Mikrofon seviyesi kilidi açılır
//! - GMID'in sesleri ve Windows bildirimleri susar (ekran göstergesi kalır)
//! - Hareketli arka plan durur
//! - Seçilen uygulamalar (ör. tarayıcı) kapatılır (yeniden açılmaz)
//!
//! Profiller: "Genel" ayarların yanında oyuna özel profiller (ör. "Valorant") olabilir. Profilin oyunlarından
//! biri açıksa o profil kullanılır (ör. Steam oyununda Steam kapatılmaz); yoksa Genel.

use crate::audio::{Audio, MicOp};
use crate::db::Db;
use crate::overlay::show_osd;
use crate::util::{hide_console, now_ms};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

pub const PROFILE_KEY: &str = "gamemode.profile";
pub const PROFILES_KEY: &str = "gamemode.profiles";

/// Oyuna özel profil: adı, hangi oyunlarda kullanılacağı ve ayarları.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Named {
    pub id: String,
    pub name: String,
    /// Kütüphanedeki oyun kimlikleri.
    pub games: Vec<String>,
    pub profile: Profile,
}

/// Hangi profil kullanılacak: `wanted` elle seçilen ("default" = Genel, `None`/"auto" = oyuna göre).
/// Oyuna göre seçimde açık oyunlardan birini içeren ilk profil, yoksa Genel.
pub fn pick(
    default: Profile,
    named: Vec<Named>,
    running: &[String],
    wanted: Option<&str>,
) -> (Option<String>, Profile) {
    match wanted {
        Some("default") => return (None, default),
        Some(id) if id != "auto" => {
            if let Some(n) = named.iter().find(|n| n.id == id) {
                return (Some(n.name.clone()), n.profile.clone());
            }
        }
        _ => {}
    }
    named
        .into_iter()
        .find(|n| n.games.iter().any(|g| running.contains(g)))
        .map_or((None, default), |n| (Some(n.name), n.profile))
}

fn profiles(db: &Db) -> Vec<Named> {
    db.setting_json(PROFILES_KEY).unwrap_or_default()
}

fn running_games(app: &AppHandle) -> Vec<String> {
    app.state::<crate::games::Games>().running_ids()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    /// Kütüphanedeki bir oyun açılınca kendiliğinden aç, kapanınca kapat.
    pub auto: bool,
    pub power: bool,
    /// Geçilecek ses çıkışı (cihaz kimliği); `None` değiştirme.
    pub output: Option<String>,
    pub mic_lock: bool,
    pub quiet: bool,
    pub stop_background: bool,
    /// Ses modelleri bellekten çıksın; kapatınca geri yüklenir.
    pub modeller: bool,
    /// Kapatılacak programlar (exe adları).
    pub close_apps: Vec<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            auto: false,
            power: true,
            output: None,
            mic_lock: true,
            quiet: true,
            stop_background: true,
            modeller: true,
            close_apps: Vec::new(),
        }
    }
}

const HATIRLAT_KEY: &str = "gamemode.hatirlat";
/// Süren Oyun Modu'nun geri alınacakları (`Saved`): bilgisayar oyun sırasında kapanırsa ya da GMID çökerse
/// açılışta buradan geri alınır.
const GERI_KEY: &str = "gamemode.geri";
/// Windows'un "Yüksek performans" planı (SCHEME_MIN).
const YUKSEK: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

/// Açılırken değiştirilenlerin eski halleri.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
struct Saved {
    power: Option<String>,
    output: Option<String>,
    /// Oyun Modu'nun geçtiği ses çıkışı.
    yeni_output: Option<String>,
    /// Mikrofon kilidini Oyun Modu açtı (önceden kapalıydı).
    kilit: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub active: bool,
    /// manual | auto
    pub reason: Option<String>,
    pub since: Option<i64>,
    pub quiet: bool,
    pub stop_background: bool,
    pub modeller: bool,
    /// Kullanılan profilin adı (`None`: Genel).
    pub profile: Option<String>,
}

#[derive(Default)]
pub struct GameMode {
    state: Mutex<Option<(Saved, Status)>>,
}

pub fn profile(db: &Db) -> Profile {
    db.setting_json(PROFILE_KEY).unwrap_or_default()
}

/// "Güç Düzeni GUID'si: 381b4222-f694-41f0-9685-ff5bb260df2e  (Dengeli)" → GUID (dil fark etmez).
pub fn parse_guid(text: &str) -> Option<String> {
    let b = text.as_bytes();
    let shape = [8, 4, 4, 4, 12];
    (0..b.len()).find_map(|start| {
        let mut i = start;
        for (n, len) in shape.iter().enumerate() {
            if i + len > b.len() || !b[i..i + len].iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            i += len;
            if n < 4 {
                if b.get(i) != Some(&b'-') {
                    return None;
                }
                i += 1;
            }
        }
        // Daha uzun bir onaltılık dizinin parçası olmasın.
        (start == 0 || !b[start - 1].is_ascii_hexdigit()).then(|| text[start..i].to_lowercase())
    })
}

fn powercfg(args: &[&str]) -> Result<String, String> {
    let mut cmd = std::process::Command::new("powercfg");
    cmd.args(args);
    hide_console(&mut cmd);
    let o = cmd.output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    if o.status.success() {
        Ok(text)
    } else {
        Err(format!("{text}{}", String::from_utf8_lossy(&o.stderr))
            .trim()
            .to_string())
    }
}

/// Windows "Güç tasarrufu" planında mı; okunamazsa `None`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn tasarruf_plani() -> Option<bool> {
    const TASARRUF: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
    parse_guid(&powercfg(&["/getactivescheme"]).ok()?).map(|g| g == TASARRUF)
}

/// Windows'un varsayılan "Dengeli" planına geçer.
pub fn dengeli_plan() -> Result<(), String> {
    powercfg(&["/setactive", "381b4222-f694-41f0-9685-ff5bb260df2e"]).map(|_| ())
}

fn close_app(exe: &str) {
    // /F yok: programa "kapan" denir (kaydetmesi gereken bir şey varsa sorar).
    let mut cmd = std::process::Command::new("taskkill");
    cmd.args(["/IM", exe]);
    hide_console(&mut cmd);
    let _ = cmd.output();
}

/// Oyun Modu'nun değiştirdiklerini eski haline getirir. Kullanıcı bu arada kendisi değiştirdiyse (başka güç
/// planı, oyun içinde takılan kulaklık) onun seçimi kalır.
fn geri_al(app: &AppHandle, saved: Saved) {
    if let Some(guid) = saved.power {
        let simdiki = powercfg(&["/getactivescheme"])
            .ok()
            .and_then(|t| parse_guid(&t));
        if bizim_mi(simdiki.as_deref(), Some(YUKSEK)) {
            if let Err(e) = powercfg(&["/setactive", &guid]) {
                crate::log!("Oyun Modu: güç planı geri alınamadı: {e}");
            }
        }
    }
    let audio = app.state::<Audio>();
    let ses = audio.state().ok();
    if let Some(prev) = saved.output {
        let simdiki = ses
            .as_ref()
            .and_then(|s| s.outputs.iter().find(|d| d.is_default))
            .map(|d| d.id.as_str());
        if bizim_mi(simdiki, saved.yeni_output.as_deref()) {
            let _ = audio.set_default(prev);
        }
    }
    if saved.kilit && ses.as_ref().map_or(true, |s| s.lock.is_some()) {
        let _ = audio.mic(MicOp::SetLock(None));
    }
    let _ = app.state::<Db>().set_setting(GERI_KEY, "null");
}

/// Şu anki ayar hâlâ Oyun Modu'nun koyduğu mu (okunamadıysa evet sayılır, geri alınır).
fn bizim_mi(simdiki: Option<&str>, konan: Option<&str>) -> bool {
    match (simdiki, konan) {
        (Some(s), Some(k)) => s.eq_ignore_ascii_case(k),
        _ => true,
    }
}

/// Açılışta: önceki sefer Oyun Modu açıkken kapanıldıysa değiştirilenler geri alınır.
pub fn acilis(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || kalani_geri_al(&app));
}

/// Yarım kalmış Oyun Modu varsa geri alır. Oyun Modu yeniden açılmadan da çağrılır: yoksa "eski hal" diye
/// Oyun Modu'nun kendi ayarları saklanırdı.
fn kalani_geri_al(app: &AppHandle) {
    static SIRA: Mutex<()> = Mutex::new(());
    let _sira = SIRA.lock().unwrap_or_else(|e| e.into_inner());
    let Some(saved) = app
        .state::<Db>()
        .setting_json::<Option<Saved>>(GERI_KEY)
        .flatten()
    else {
        return;
    };
    crate::log!("Oyun Modu açıkken kapanılmış; Windows ayarları geri alınıyor");
    geri_al(app, saved);
}

impl GameMode {
    pub fn status(&self) -> Status {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|(_, s)| s.clone())
            .unwrap_or_default()
    }

    pub fn is_quiet(&self) -> bool {
        let s = self.status();
        s.active && s.quiet
    }

    /// `wanted`: elle seçilen profil kimliği ("default" = Genel; `None` = açık oyuna göre).
    pub fn enable(&self, app: &AppHandle, reason: &str, wanted: Option<&str>) -> Status {
        if self.status().active {
            return self.status();
        }
        kalani_geri_al(app);
        let db = app.state::<Db>();
        let (name, p) = pick(profile(&db), profiles(&db), &running_games(app), wanted);
        let audio = app.state::<Audio>();
        let mut saved = Saved::default();
        if p.power && cfg!(windows) {
            match powercfg(&["/getactivescheme"]).map(|t| parse_guid(&t)) {
                Ok(Some(prev)) => {
                    saved.power = Some(prev);
                    // SCHEME_MIN: Yüksek performans (bazı dizüstülerde yok; o zaman dokunulmaz).
                    if let Err(e) = powercfg(&["/setactive", "SCHEME_MIN"]) {
                        crate::log!("Oyun Modu: güç planı değiştirilemedi: {e}");
                        saved.power = None;
                    }
                }
                Ok(None) => {}
                Err(e) => crate::log!("Oyun Modu: güç planı okunamadı: {e}"),
            }
        }
        if let Ok(st) = audio.state() {
            if let Some(target) = p.output.as_ref() {
                let current = st
                    .outputs
                    .iter()
                    .find(|d| d.is_default)
                    .map(|d| d.id.clone());
                if current.as_ref() != Some(target)
                    && st.outputs.iter().any(|d| &d.id == target)
                    && audio.set_default(target.clone()).is_ok()
                {
                    saved.output = current;
                    saved.yeni_output = Some(target.clone());
                }
            }
            if p.mic_lock && st.lock.is_none() {
                let level = crate::hotkeys::lock_target(app);
                if audio.mic(MicOp::SetLock(Some(level))).is_ok() {
                    saved.kilit = true;
                }
            }
        }
        if saved != Saved::default() {
            if let Ok(j) = serde_json::to_string(&saved) {
                let _ = db.set_setting(GERI_KEY, &j);
            }
        }
        for exe in &p.close_apps {
            close_app(exe);
        }
        let status = Status {
            active: true,
            reason: Some(reason.to_string()),
            since: Some(now_ms()),
            quiet: p.quiet,
            stop_background: p.stop_background,
            modeller: p.modeller,
            profile: name.clone(),
        };
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = Some((saved, status.clone()));
        let text = match &name {
            Some(n) => format!("Oyun Modu açık · {n}"),
            None => "Oyun Modu açık".to_string(),
        };
        show_osd(app, "bolt", text);
        let _ = app.emit("gamemode", &status);
        if p.modeller {
            let app = app.clone();
            std::thread::spawn(move || crate::dictation::modelleri_birak(&app, 10));
        }
        status
    }

    /// Kapatır ve değiştirilenleri geri alır. `notify`: ekran göstergesi (uygulama kapanırken gösterilmez).
    pub fn disable(&self, app: &AppHandle) -> Status {
        self.restore(app, true)
    }

    pub fn restore(&self, app: &AppHandle, notify: bool) -> Status {
        let Some((saved, _)) = self.state.lock().unwrap_or_else(|e| e.into_inner()).take() else {
            return Status::default();
        };
        geri_al(app, saved);
        if notify {
            show_osd(app, "bolt", "Oyun Modu kapandı · ayarlar geri alındı");
        }
        let status = Status::default();
        let _ = app.emit("gamemode", &status);
        status
    }

    pub fn toggle(&self, app: &AppHandle) -> Status {
        if self.status().active {
            self.disable(app)
        } else {
            self.enable(app, "manual", None)
        }
    }

    /// Oyun algılama turundan: kendiliğinden açma/kapama (elle açılana dokunmaz).
    /// Kendiliğinden açma, açılacak profilin ayarına bağlı (oyun profili varsa onunki, yoksa Genel'inki).
    pub fn follow_games(&self, app: &AppHandle, running: &[String]) {
        let s = self.status();
        if !running.is_empty() && !s.active {
            let db = app.state::<Db>();
            if pick(profile(&db), profiles(&db), running, None).1.auto {
                self.enable(app, "auto", None);
            }
        } else if running.is_empty() && s.active && s.reason.as_deref() == Some("auto") {
            self.disable(app);
        }
        static SOYLENDI: AtomicBool = AtomicBool::new(false);
        if running.is_empty() {
            SOYLENDI.store(false, Ordering::SeqCst);
        } else if !SOYLENDI.swap(true, Ordering::SeqCst) {
            hatirlat(app);
        }
    }
}

/// Oyun Modu açık ve ses modelleri bellekte durmasın isteniyor.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn modeller_kapali(app: &AppHandle) -> bool {
    let s = app.state::<GameMode>().status();
    s.active && s.modeller
}

/// Oyuna girince, Oyun Modu kapalıysa, nasıl açılacağı bir kez söylenir (`gamemode.hatirlat`, hazır açık).
fn hatirlat(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        // Oyunun penceresi açılsın, bildirim altında kalmasın.
        std::thread::sleep(std::time::Duration::from_secs(8));
        let acik = app.state::<GameMode>().status().active;
        let istenir = app
            .state::<Db>()
            .setting_json::<bool>(HATIRLAT_KEY)
            .unwrap_or(true);
        if acik || !istenir || running_games(&app).is_empty() {
            return;
        }
        let tus = crate::hotkeys::list(&app)
            .into_iter()
            .find(|h| h.id == "panel.toggle" && h.error.is_none())
            .map(|h| h.accel)
            .filter(|a| !a.is_empty());
        let yazi = match tus {
            Some(t) => format!("{t} ile paneli açıp Oyun Modu'nu başlatabilirsin"),
            None => "GMID'den Oyun Modu'nu başlatabilirsin".to_string(),
        };
        crate::overlay::show_toast(&app, "bolt", "Oyun Modu kapalı", yazi);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_scheme_guid_is_parsed_in_any_language() {
        assert_eq!(
            parse_guid("Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)")
                .as_deref(),
            Some("381b4222-f694-41f0-9685-ff5bb260df2e")
        );
        assert_eq!(
            parse_guid(
                "Güç Düzeni GUID'si: 8C5E7FDA-E8BF-4A96-9A85-A6E23A8C635C  (Yüksek performans)"
            )
            .as_deref(),
            Some("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c")
        );
        assert_eq!(parse_guid("hiç yok"), None);
        assert_eq!(parse_guid("381b4222-f694-41f0-9685"), None);
    }

    #[test]
    fn profile_is_picked_by_running_game() {
        let general = Profile::default();
        let val = Named {
            id: "p1".into(),
            name: "Valorant".into(),
            games: vec!["g-val".into()],
            profile: Profile {
                close_apps: vec!["chrome.exe".into()],
                ..Profile::default()
            },
        };
        let steam = Named {
            id: "p2".into(),
            name: "Steam oyunları".into(),
            games: vec!["g-cs2".into(), "g-rust".into()],
            profile: Profile {
                power: false,
                ..Profile::default()
            },
        };
        let list = vec![val.clone(), steam.clone()];
        let run = |r: &[&str], w: Option<&str>| {
            let r: Vec<String> = r.iter().map(|x| x.to_string()).collect();
            pick(general.clone(), list.clone(), &r, w)
        };
        assert_eq!(
            run(&["g-rust"], None),
            (Some("Steam oyunları".into()), steam.profile.clone())
        );
        assert_eq!(run(&["g-val"], Some("auto")).0.as_deref(), Some("Valorant"));
        assert_eq!(run(&["g-other"], None), (None, general.clone()));
        assert_eq!(run(&[], None).0, None);
        // Elle seçilen her zaman kazanır; bilinmeyen kimlik oyuna göre seçime düşer.
        assert_eq!(run(&["g-rust"], Some("default")).0, None);
        assert_eq!(run(&[], Some("p1")).0.as_deref(), Some("Valorant"));
        assert_eq!(
            run(&["g-val"], Some("silinmis")).0.as_deref(),
            Some("Valorant")
        );
    }

    #[test]
    fn kullanicinin_degistirdigi_geri_alinmaz() {
        assert!(bizim_mi(
            Some("8C5E7FDA-e8bf-4a96-9a85-a6e23a8c635c"),
            Some(YUKSEK)
        ));
        assert!(!bizim_mi(Some("kulaklik"), Some("hoparlor")));
        assert!(bizim_mi(None, Some("hoparlor")), "okunamadıysa geri alınır");
        // Diske yazılan kayıt aynen geri okunur; "null" kapatılmış demektir.
        let s: Option<Saved> = serde_json::from_str("null").unwrap();
        assert_eq!(s, None);
        let s = Saved {
            power: Some("p".into()),
            kilit: true,
            ..Default::default()
        };
        let j = serde_json::to_string(&s).unwrap();
        let o: Option<Saved> = serde_json::from_str(&j).unwrap();
        assert_eq!(o, Some(s));
    }

    #[test]
    fn profile_defaults() {
        let p: Profile = serde_json::from_str(r#"{"auto":true}"#).unwrap();
        assert!(p.auto && p.power && p.mic_lock && p.quiet);
        assert!(p.close_apps.is_empty());
    }
}
