// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! "Bilgisayarın oyuna hazır mı?": oyunu yavaşlatan sık görülen Windows ve donanım ayarlarına bakar, bulduğunu tek
//! cümleyle söyler. Kendiliğinden hiçbir şey değiştirmez: düzeltme kullanıcının bastığı düğmeyle olur. Öbür
//! programların adı ve yükü yalnız ekranda gösterilir; saklanmaz, günlüğe yazılmaz, dışarı gönderilmez.

use crate::sysinfo::{Ram, RamModule, Specs};
use crate::yuk::Surec;
use serde::Serialize;
use tauri::{AppHandle, Manager};

const GB: u64 = 1 << 30;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum Onem {
    /// Oyunu belirgin yavaşlatır.
    Kotu,
    Uyari,
    Iyi,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Bulgu {
    pub id: &'static str,
    pub onem: Onem,
    pub ad: String,
    pub yazi: String,
    /// Soru işaretinde açılan ayrıntı.
    pub bilgi: Option<&'static str>,
    /// Düzeltme düğmesinin yazısı; basılınca `yap(id)`.
    pub dugme: Option<&'static str>,
}

/// Bir programın şu anki yükü (yüzde).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Program {
    pub ad: String,
    pub islemci: f32,
    pub ekran: f32,
}

#[derive(Serialize, Clone, Debug)]
pub struct Rapor {
    pub at: i64,
    pub bulgular: Vec<Bulgu>,
    pub programlar: Vec<Program>,
}

#[derive(Clone, Debug, Default)]
struct EkranHizi {
    simdi: u32,
    /// Aynı çözünürlükte çıkabildiği en yüksek hız.
    en_cok: u32,
}

/// Bilgisayardan okunanlar; okunamayan `None` kalır ve o satır hiç gösterilmez.
#[derive(Default)]
struct Girdi {
    ekranlar: Vec<EkranHizi>,
    /// Xbox Game Bar'ın "oynarken arka planda kaydet" ayarı.
    xbox_kayit: Option<bool>,
    oyun_modu: Option<bool>,
    pilde: Option<bool>,
    /// Pili var (dizüstü).
    dizustu: bool,
    tasarruf_plani: Option<bool>,
    /// (kullanılan, toplam) bayt.
    bellek: Option<(u64, u64)>,
    ram: Ram,
    /// Ana ekranın bağlı olduğu kart ve bilgisayardaki bütün kartlar.
    ana_ekran_karti: Option<String>,
    kartlar: Vec<String>,
    surucu_eski: Option<(String, String)>,
    /// Ekran kartının sıcaklığı.
    sicaklik: Option<f32>,
    /// Windows'un kurulu olduğu diskte boş yer.
    bos_disk: Option<u64>,
    acik_gun: Option<u64>,
    /// GMID klip kaydı açık mı.
    klip: bool,
}

/// İşlemcinin içindeki (oyun için zayıf) ekran kartı mı.
fn tumlesik(ad: &str) -> bool {
    let a = ad.to_lowercase();
    if a.contains("arc") {
        return false;
    }
    a.contains("intel") || (a.contains("radeon") && a.contains("graphics") && !a.contains("rx"))
}

fn harici(ad: &str) -> bool {
    let a = ad.to_lowercase();
    [
        "geforce",
        "rtx",
        "gtx",
        "radeon rx",
        "intel(r) arc",
        "intel arc",
    ]
    .iter()
    .any(|x| a.contains(x))
}

/// Parça kodunda yazan hız ("CMK16GX4M2B3200C16" → 3200). Kodda hız yazmayan modellerde `None`.
fn etiket_hizi(m: &RamModule) -> Option<u32> {
    // Yalnız XMP/EXPO ile çıkılan yaygın hızlar; DDR4 ve DDR5 ayrı (5600 gibi sayılar DDR4 kodunda başka şeydir).
    let hizlar: &[u32] = match m.kind {
        26 => &[3000, 3200, 3466, 3600, 3733, 3800, 4000, 4266, 4400],
        34 => &[5200, 5600, 6000, 6200, 6400, 6600, 6800, 7200, 7600, 8000],
        _ => return None,
    };
    let mut sayi = String::new();
    let mut sayilar = Vec::new();
    for c in m.part.chars().chain([' ']) {
        if c.is_ascii_digit() {
            sayi.push(c);
        } else if !sayi.is_empty() {
            sayilar.push(std::mem::take(&mut sayi));
        }
    }
    sayilar
        .iter()
        .filter(|s| s.len() == 4)
        .filter_map(|s| s.parse().ok())
        .find(|h| hizlar.contains(h))
}

fn bulgular(g: &Girdi) -> Vec<Bulgu> {
    let mut l = Vec::new();
    let mut ekle = |id, onem, ad: &str, yazi: String, bilgi, dugme| {
        l.push(Bulgu {
            id,
            onem,
            ad: ad.into(),
            yazi,
            bilgi,
            dugme,
        })
    };

    // Ekran kablosu anakarta takılıysa oyun zayıf karttan geçer. Dizüstünde bu bağlantı olağandır.
    if let Some(k) = &g.ana_ekran_karti {
        let guclu = g.kartlar.iter().find(|x| harici(x));
        if let Some(guclu) = guclu.filter(|_| !g.dizustu) {
            if tumlesik(k) {
                ekle(
                    "kablo",
                    Onem::Kotu,
                    "Ekran kablosu",
                    format!("Ekranın {guclu} yerine işlemcideki karta ({k}) bağlı görünüyor."),
                    Some("Kasanın arkasında ekran kablosunu yukarıdaki (anakart) girişten çıkarıp ekran kartının kendi girişine tak."),
                    None,
                );
            } else {
                ekle(
                    "kablo",
                    Onem::Iyi,
                    "Ekran kablosu",
                    format!("Ekranın doğru karta bağlı ({k})."),
                    None,
                    None,
                );
            }
        }
    }

    // 59/60, 143/144 gibi küçük farklar sayılmaz.
    let yavas = g
        .ekranlar
        .iter()
        .find(|e| e.simdi > 1 && e.en_cok as f32 > e.simdi as f32 * 1.15);
    if let Some(e) = yavas {
        ekle(
            "hz",
            if e.simdi <= 75 && e.en_cok >= 120 {
                Onem::Kotu
            } else {
                Onem::Uyari
            },
            "Ekran hızı",
            format!("Ekranın {} Hz yapabiliyor ama {} Hz'te.", e.en_cok, e.simdi),
            Some("Oyun yüksek FPS verse de ekran bu kadarını gösterir. Açılan sayfada \"Yenileme hızı seçin\"den en yükseğini seç."),
            Some("Ayarı aç"),
        );
    } else if let Some(en) = g.ekranlar.iter().map(|e| e.simdi).max().filter(|h| *h > 1) {
        ekle(
            "hz",
            Onem::Iyi,
            "Ekran hızı",
            format!("En yüksek hızında ({en} Hz)."),
            None,
            None,
        );
    }

    match g.xbox_kayit {
        Some(true) => ekle(
            "xbox",
            if g.klip { Onem::Kotu } else { Onem::Uyari },
            "Xbox arka plan kaydı",
            if g.klip {
                "Hem Xbox hem GMID aynı anda kaydediyor; ekran kartı iki kez yoruluyor.".into()
            } else {
                "Windows sen oynarken arkada sürekli video kaydediyor.".into()
            },
            Some("Kapatınca Windows + Alt + G ile son anı kaydetme çalışmaz; GMID'in klip kaydı etkilenmez."),
            Some("Kapat"),
        ),
        Some(false) => ekle(
            "xbox",
            Onem::Iyi,
            "Xbox arka plan kaydı",
            "Kapalı.".into(),
            None,
            None,
        ),
        None => {}
    }

    match g.oyun_modu {
        Some(false) => ekle(
            "oyunmodu",
            Onem::Uyari,
            "Windows Oyun Modu",
            "Kapalı; açıkken Windows oyuna öncelik verir.".into(),
            None,
            Some("Ayarı aç"),
        ),
        Some(true) => ekle(
            "oyunmodu",
            Onem::Iyi,
            "Windows Oyun Modu",
            "Açık.".into(),
            None,
            None,
        ),
        None => {}
    }

    if g.pilde == Some(true) {
        ekle(
            "guc",
            Onem::Kotu,
            "Güç",
            "Bilgisayar pilde çalışıyor; ekran kartı ve işlemci yavaşlar.".into(),
            Some("Oynarken bilgisayarın kendi şarj aletini tak."),
            None,
        );
    } else if g.tasarruf_plani == Some(true) {
        ekle(
            "guc",
            Onem::Kotu,
            "Güç",
            "Windows güç tasarrufu planında; işlemci yavaş çalışıyor.".into(),
            Some("Düğme planı \"Dengeli\"ye alır. GMID'in Oyun Modu oyunda bunu kendisi de yükseltir."),
            Some("Dengeli yap"),
        );
    } else if g.tasarruf_plani.is_some() {
        ekle(
            "guc",
            Onem::Iyi,
            "Güç",
            "Tasarrufta değil.".into(),
            None,
            None,
        );
    }

    if let Some((k, t)) = g.bellek.filter(|(_, t)| *t > 0) {
        let y = k * 100 / t;
        let gb = |b: u64| (b as f64 / GB as f64).round();
        if y >= 85 {
            ekle(
                "bellek",
                if y >= 92 { Onem::Kotu } else { Onem::Uyari },
                "RAM",
                format!("%{y} dolu ({} / {} GB); oyunda takılma yapabilir.", gb(k), gb(t)),
                Some("Tarayıcı sekmelerini ve kullanmadığın programları kapat. Görev Yöneticisi'nde \"Bellek\"e basınca en çok kullanan üste çıkar."),
                Some("Görev Yöneticisi"),
            );
        } else {
            ekle(
                "bellek",
                Onem::Iyi,
                "RAM",
                format!("%{y} dolu ({} / {} GB).", gb(k), gb(t)),
                None,
                None,
            );
        }
    }

    if !g.ram.modules.is_empty() {
        let yavas = g.ram.modules.iter().find_map(|m| {
            etiket_hizi(m)
                .filter(|h| m.speed > 0 && *h as f32 > m.speed as f32 * 1.1)
                .map(|h| (m.speed, h))
        });
        if let Some((simdi, etiket)) = yavas {
            ekle(
                "ramhiz",
                Onem::Uyari,
                "RAM hızı",
                format!("RAM'in {etiket} hızında görünüyor ama {simdi} hızında çalışıyor."),
                Some("Genelde BIOS'ta XMP (Intel) ya da EXPO/DOCP (AMD) kapalı olduğundandır; BIOS'a alışık birinden yardım al. Hız parça kodundan okunur, yanılabilir."),
                None,
            );
        } else if let [m] = g.ram.modules.as_slice() {
            ekle(
                "ramhiz",
                Onem::Uyari,
                "RAM",
                format!("Tek parça RAM takılı ({} GB).", m.size / GB),
                Some("Aynısından ikinci bir parça (çift kanal) birçok oyunda FPS'i artırır. Bu bir ayar değil, parça önerisi."),
                None,
            );
        } else {
            ekle(
                "ramhiz",
                Onem::Iyi,
                "RAM hızı",
                g.ram.modules[0].speed.to_string() + " hızında çalışıyor.",
                None,
                None,
            );
        }
    }

    if let Some(c) = g.sicaklik {
        if c >= 83.0 {
            ekle(
                "isi",
                if c >= 88.0 { Onem::Kotu } else { Onem::Uyari },
                "Ekran kartı sıcaklığı",
                format!("{c:.0} °C; bu kadar ısınınca kart kendini yavaşlatabilir."),
                Some("Kasanın tozunu aldır, hava giriş ve çıkışının önünü aç."),
                None,
            );
        } else {
            ekle(
                "isi",
                Onem::Iyi,
                "Ekran kartı sıcaklığı",
                format!("{c:.0} °C."),
                None,
                None,
            );
        }
    }

    if let Some((kurulu, yeni)) = &g.surucu_eski {
        ekle(
            "surucu",
            Onem::Uyari,
            "Ekran kartı sürücüsü",
            format!("Yeni sürüm var: {yeni} (sende {kurulu})."),
            None,
            Some("İndirme sayfası"),
        );
    }

    if let Some(b) = g.bos_disk {
        let gb = b / GB;
        if gb < 15 {
            ekle(
                "disk",
                if gb < 5 { Onem::Kotu } else { Onem::Uyari },
                "Windows diski",
                format!("Yalnız {gb} GB boş yer kalmış; Windows ve oyunlar takılabilir."),
                None,
                Some("Yer aç"),
            );
        } else {
            ekle(
                "disk",
                Onem::Iyi,
                "Windows diski",
                format!("{gb} GB boş."),
                None,
                None,
            );
        }
    }

    if let Some(gun) = g.acik_gun {
        if gun >= 5 {
            ekle(
                "acik",
                Onem::Uyari,
                "Yeniden başlatma",
                format!("Windows {gun} gündür yeniden başlatılmadı."),
                Some("\"Kapat\" Windows'u tam kapatmaz (hızlı başlatma). Başlat → Güç → Yeniden başlat her şeyi temizler."),
                None,
            );
        } else {
            ekle(
                "acik",
                Onem::Iyi,
                "Yeniden başlatma",
                "Son günlerde yeniden başlatılmış.".into(),
                None,
                None,
            );
        }
    }

    l.sort_by_key(|b| b.onem);
    l
}

/// Süreç adından tanıdık ad ("chrome.exe" → "Chrome"); GMID'in süreçleri tek ad altında.
pub(crate) fn program_adi(exe: &str) -> String {
    let e = exe.to_lowercase();
    let e = e.strip_suffix(".exe").unwrap_or(&e);
    let bilinen = [
        ("msedgewebview2", "Edge bileşenleri (başka programların)"),
        ("msedge", "Edge"),
        ("chrome", "Chrome"),
        ("firefox", "Firefox"),
        ("opera", "Opera"),
        ("brave", "Brave"),
        ("discord", "Discord"),
        ("spotify", "Spotify"),
        ("steamwebhelper", "Steam"),
        ("steam", "Steam"),
        ("obs64", "OBS"),
        ("medal", "Medal (kendi klip kaydı var)"),
        ("overwolf", "Overwolf"),
        ("wallpaper64", "Wallpaper Engine"),
        ("wallpaper32", "Wallpaper Engine"),
        ("nvidia share", "NVIDIA kaydı"),
        ("nvidia overlay", "NVIDIA kaydı"),
        ("msmpeng", "Windows Güvenliği (tarama)"),
        ("searchindexer", "Windows araması"),
        ("tiworker", "Windows Update"),
        ("trustedinstaller", "Windows Update"),
        ("epicgameslauncher", "Epic Games"),
        ("explorer", "Windows Gezgini"),
    ];
    if let Some((_, ad)) = bilinen.iter().find(|(k, _)| e == *k) {
        return (*ad).into();
    }
    let mut c = e.chars();
    c.next()
        .map(|i| i.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Bu listede yeri olmayanlar: Windows'un çekirdeği ve görüntü yöneticisi (kapatılamaz).
fn gosterilmez(exe: &str) -> bool {
    [
        "",
        "[system process]",
        "system",
        "registry",
        "secure system",
        "memory compression",
        "dwm.exe",
        "csrss.exe",
        "taskmgr.exe",
    ]
    .contains(&exe.to_lowercase().as_str())
}

/// En çok yoran beş program.
pub(crate) fn en_yoranlar(l: Vec<Surec>) -> Vec<Program> {
    let mut v: Vec<Program> = Vec::new();
    for Surec {
        exe,
        islemci: i,
        ekran: e,
        gmid,
        ..
    } in l
    {
        if gosterilmez(&exe) {
            continue;
        }
        let ad = if gmid {
            "GMID".into()
        } else {
            program_adi(&exe)
        };
        match v.iter_mut().find(|p| p.ad == ad) {
            Some(p) => {
                p.islemci += i as f32;
                p.ekran += e as f32;
            }
            None => v.push(Program {
                ad,
                islemci: i as f32,
                ekran: e as f32,
            }),
        }
    }
    v.retain(|p| p.islemci >= 1.0 || p.ekran >= 1.0);
    v.sort_by(|a, b| (b.islemci + b.ekran).total_cmp(&(a.islemci + a.ekran)));
    v.truncate(5);
    v
}

/// Bilgisayara bakar (3-4 saniye). `None` kalanlar okunamamıştır.
pub fn bak(app: &AppHandle) -> Rapor {
    let olcum = crate::yuk::Olcum::herkes();
    let bas = std::time::Instant::now();
    let specs = app
        .state::<crate::sysinfo::SysInfo>()
        .get(&app.state::<crate::db::Db>(), false)
        .unwrap_or_else(|e| {
            crate::log!("Oyuna hazır mı: donanım okunamadı: {e}");
            Specs::default()
        });
    let mut g = Girdi {
        ram: specs.ram,
        kartlar: specs.gpu.into_iter().map(|g| g.name).collect(),
        klip: app.state::<crate::replay::Replay>().acik_mi(app),
        surucu_eski: app
            .state::<crate::drivers::Drivers>()
            .last()
            .filter(|s| s.newer)
            .and_then(|s| Some((s.installed, s.latest?))),
        ..Default::default()
    };
    oku(&mut g);
    std::thread::sleep(std::time::Duration::from_secs(3).saturating_sub(bas.elapsed()));
    Rapor {
        at: crate::util::now_ms(),
        bulgular: bulgular(&g),
        programlar: en_yoranlar(olcum.ham()),
    }
}

/// Kullanıcının bastığı düzeltme.
pub fn yap(app: &AppHandle, id: &str) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let ac = |url: &str| {
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|e| format!("Açılamadı: {e}"))
    };
    match id {
        "hz" => ac("ms-settings:display-advanced"),
        "oyunmodu" => ac("ms-settings:gaming-gamemode"),
        "disk" => ac("ms-settings:storagesense"),
        "surucu" => {
            let s = app.state::<crate::drivers::Drivers>().last();
            ac(&s
                .filter(|s| !s.url.is_empty())
                .ok_or("Sayfa bulunamadı")?
                .url)
        }
        "bellek" => {
            let mut c = std::process::Command::new("cmd");
            c.args(["/c", "start", "", "taskmgr"]);
            crate::util::hide_console(&mut c);
            c.spawn().map(|_| ()).map_err(|e| e.to_string())
        }
        "guc" => crate::gamemode::dengeli_plan(),
        "xbox" => xbox_kaydini_kapat(),
        _ => Err("Bilinmeyen işlem".into()),
    }
}

#[cfg(windows)]
use win::{oku, xbox_kaydini_kapat};

#[cfg(not(windows))]
fn oku(_g: &mut Girdi) {}

#[cfg(not(windows))]
fn xbox_kaydini_kapat() -> Result<(), String> {
    Err("Yalnız Windows'ta".into())
}

#[cfg(windows)]
mod win {
    use super::{EkranHizi, Girdi};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayDevicesW, EnumDisplaySettingsW, DEVMODEW, DISPLAY_DEVICEW,
        DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICE_PRIMARY_DEVICE, ENUM_CURRENT_SETTINGS,
        ENUM_DISPLAY_SETTINGS_MODE,
    };
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use windows::Win32::System::Registry::{
        RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD,
    };
    use windows::Win32::System::SystemInformation::GetTickCount64;

    const DVR: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR");
    const ARKADA: PCWSTR = w!("HistoricalCaptureEnabled");

    fn dword(yol: PCWSTR, ad: PCWSTR) -> Option<u32> {
        let mut v = 0u32;
        let mut n = 4u32;
        unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                yol,
                ad,
                RRF_RT_REG_DWORD,
                None,
                Some(&mut v as *mut u32 as *mut _),
                Some(&mut n),
            )
        }
        .is_ok()
        .then_some(v)
    }

    pub fn xbox_kaydini_kapat() -> Result<(), String> {
        let v = 0u32;
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                DVR,
                ARKADA,
                REG_DWORD.0,
                Some(&v as *const u32 as *const _),
                4,
            )
        }
        .ok()
        .map_err(|e| format!("Kapatılamadı: {e}"))
    }

    fn metin(b: &[u16]) -> String {
        let n = b.iter().position(|c| *c == 0).unwrap_or(b.len());
        String::from_utf16_lossy(&b[..n]).trim().to_string()
    }

    fn ekranlar(g: &mut Girdi) {
        for i in 0..32 {
            let mut d = DISPLAY_DEVICEW {
                cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            if !unsafe { EnumDisplayDevicesW(None, i, &mut d, 0) }.as_bool() {
                break;
            }
            if (d.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP).0 == 0 {
                continue;
            }
            if (d.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE).0 != 0 {
                g.ana_ekran_karti = Some(metin(&d.DeviceString)).filter(|s| !s.is_empty());
            }
            let ad = PCWSTR(d.DeviceName.as_ptr());
            let kip = |n: ENUM_DISPLAY_SETTINGS_MODE| {
                let mut m = DEVMODEW {
                    dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                    ..Default::default()
                };
                unsafe { EnumDisplaySettingsW(ad, n, &mut m) }
                    .as_bool()
                    .then_some((m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency))
            };
            let Some((en, boy, simdi)) = kip(ENUM_CURRENT_SETTINGS) else {
                continue;
            };
            let en_cok = (0..4096)
                .map_while(|n| kip(ENUM_DISPLAY_SETTINGS_MODE(n)))
                .filter(|m| (m.0, m.1) == (en, boy))
                .map(|m| m.2)
                .max()
                .unwrap_or(simdi);
            g.ekranlar.push(EkranHizi { simdi, en_cok });
        }
    }

    pub fn oku(g: &mut Girdi) {
        ekranlar(g);
        // Ayar hiç açılmadıysa değer yoktur: kapalı demektir.
        g.xbox_kayit =
            Some(dword(DVR, ARKADA) == Some(1) && dword(DVR, w!("AppCaptureEnabled")) != Some(0));
        // Windows Oyun Modu varsayılan açıktır; kapatılınca 0 yazılır.
        g.oyun_modu = Some(
            dword(
                w!("Software\\Microsoft\\GameBar"),
                w!("AutoGameModeEnabled"),
            ) != Some(0),
        );
        let mut p = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut p) }.is_ok() {
            // 128: pil yok, 255: bilinmiyor.
            g.dizustu = p.BatteryFlag != 255 && p.BatteryFlag & 128 == 0;
            g.pilde = Some(g.dizustu && p.ACLineStatus == 0);
        }
        g.tasarruf_plani = crate::gamemode::tasarruf_plani();
        g.bellek = crate::perf::bellek();
        g.sicaklik = crate::perf::ekran_sicakligi();
        let mut bos = 0u64;
        let kok = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\";
        if unsafe {
            GetDiskFreeSpaceExW(
                &windows::core::HSTRING::from(kok),
                Some(&mut bos),
                None,
                None,
            )
        }
        .is_ok()
        {
            g.bos_disk = Some(bos);
        }
        g.acik_gun = Some(unsafe { GetTickCount64() } / 86_400_000);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modul(part: &str, kind: u32, speed: u32) -> RamModule {
        RamModule {
            part: part.into(),
            kind,
            speed,
            size: 8 * GB,
            ..Default::default()
        }
    }

    fn onem(g: &Girdi, id: &str) -> Option<Onem> {
        bulgular(g).iter().find(|b| b.id == id).map(|b| b.onem)
    }

    #[test]
    fn ekran_hizi() {
        let g = |simdi, en_cok| Girdi {
            ekranlar: vec![EkranHizi { simdi, en_cok }],
            ..Default::default()
        };
        assert_eq!(onem(&g(60, 240), "hz"), Some(Onem::Kotu));
        assert_eq!(onem(&g(144, 240), "hz"), Some(Onem::Uyari));
        assert_eq!(onem(&g(143, 144), "hz"), Some(Onem::Iyi));
        // 0/1: Windows "varsayılan" diyor, bilinmiyor.
        assert_eq!(onem(&g(1, 1), "hz"), None);
        assert_eq!(onem(&Girdi::default(), "hz"), None);
    }

    #[test]
    fn ekran_kablosu_yalniz_masaustunde() {
        let mut g = Girdi {
            ana_ekran_karti: Some("Intel(R) UHD Graphics 770".into()),
            kartlar: vec![
                "NVIDIA GeForce RTX 4070".into(),
                "Intel(R) UHD Graphics 770".into(),
            ],
            ..Default::default()
        };
        assert_eq!(onem(&g, "kablo"), Some(Onem::Kotu));
        g.dizustu = true;
        assert_eq!(onem(&g, "kablo"), None);
        g.dizustu = false;
        g.ana_ekran_karti = Some("NVIDIA GeForce RTX 4070".into());
        assert_eq!(onem(&g, "kablo"), Some(Onem::Iyi));
        assert!(tumlesik("AMD Radeon(TM) Graphics"));
        assert!(!tumlesik("AMD Radeon RX 7800 XT"));
        assert!(!tumlesik("Intel(R) Arc(TM) A750 Graphics"));
    }

    #[test]
    fn ram_hizi_parca_kodundan() {
        assert_eq!(
            etiket_hizi(&modul("CMK16GX4M2B3200C16", 26, 2133)),
            Some(3200)
        );
        assert_eq!(
            etiket_hizi(&modul("F5-6000J3038F16G", 34, 4800)),
            Some(6000)
        );
        assert_eq!(etiket_hizi(&modul("KF432C16BB/8", 26, 2400)), None);
        // DDR5 hızı DDR4 kodunda aranmaz.
        assert_eq!(etiket_hizi(&modul("XX5600YY", 26, 2666)), None);
        let g = |speed| Girdi {
            ram: Ram {
                total: 16 * GB,
                modules: vec![modul("CMK16GX4M2B3200C16", 26, speed); 2],
            },
            ..Default::default()
        };
        assert_eq!(onem(&g(2133), "ramhiz"), Some(Onem::Uyari));
        assert_eq!(onem(&g(3200), "ramhiz"), Some(Onem::Iyi));
    }

    #[test]
    fn onemli_olan_uste_cikar() {
        let g = Girdi {
            xbox_kayit: Some(true),
            klip: true,
            oyun_modu: Some(false),
            bellek: Some((4 * GB, 16 * GB)),
            pilde: Some(false),
            tasarruf_plani: Some(false),
            ..Default::default()
        };
        let b = bulgular(&g);
        assert_eq!(
            b.iter().map(|b| b.id).collect::<Vec<_>>(),
            ["xbox", "oyunmodu", "guc", "bellek"]
        );
        assert_eq!(b[0].onem, Onem::Kotu);
        // Hiçbir şey okunamadıysa uydurma satır yok.
        assert!(bulgular(&Girdi::default()).is_empty());
    }

    #[test]
    fn programlar_ada_gore_toplanir() {
        let s = |exe: &str, islemci, ekran, gmid| Surec {
            pid: 0,
            exe: exe.into(),
            islemci,
            ekran,
            gmid,
        };
        let l = vec![
            s("chrome.exe", 2.0, 1.0, false),
            s("Chrome.exe", 3.0, 0.0, false),
            s("dwm.exe", 9.0, 9.0, false),
            s("gmid-tool.exe", 0.6, 0.0, true),
            s("msedgewebview2.exe", 0.6, 0.0, true),
            s("svchost.exe", 0.4, 0.0, false),
            s("valheim.exe", 20.0, 80.0, false),
        ];
        let v = en_yoranlar(l);
        assert_eq!(
            v.iter().map(|p| p.ad.as_str()).collect::<Vec<_>>(),
            ["Valheim", "Chrome", "GMID"]
        );
        assert!((v[1].islemci - 5.0).abs() < 1e-4);
    }
}
