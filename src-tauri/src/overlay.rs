// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Odak çalmayan küçük pencereler:
//! - **Bildirim kartı (OSD):** sağ alttan kayıp birkaç saniye görünen bilgi ("Mikrofon kapalı", "Gol!"). Odak almaz, tıklamaları geçirir.
//! - **Uyarılar:** sağ altta hatırlatıcı/sayaç kartları ("Ertele", "Tamam").
//!
//! İkisi de oyunun ya da çalıştığın pencerenin odağını almaz; ihtiyaç olunca oluşturulur,
//! bir süre kullanılmayınca kapatılır (bellek tutmasın diye).

use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

pub const OSD: &str = "osd";
pub const ALERTS: &str = "alerts";
/// Sesle yazma göstergesi (ekranın alt ortası).
pub const DICTATION: &str = "dikte";

/// Sağ alttaki bildirim kartı (gölge ve kayma payıyla).
const OSD_SIZE: (f64, f64) = (384.0, 112.0);
/// Bildirimin ekranda kalma süresi (çıkış kayması dahil).
const OSD_MS: u64 = 3600;
const DICTATION_SIZE: (f64, f64) = (180.0, 64.0);
const ALERTS_WIDTH: f64 = 380.0;
const MARGIN: f64 = 20.0;

#[derive(Serialize, Clone)]
pub struct OsdMessage {
    pub id: u64,
    pub icon: String,
    /// Kısa başlık ("Gol!", "Sesle yazma kapalı"); boşsa simgeden türetilir.
    pub title: String,
    pub text: String,
    /// Ekranda kalma süresi (ms).
    pub ms: u64,
}

/// Sesle yazma göstergesinin durumu: "listening" | "loading" | "processing" | "error" | "hidden".
#[derive(Serialize, Clone, Default)]
pub struct DictationView {
    pub state: String,
    pub secs: u32,
}

#[derive(Default)]
pub struct Overlay {
    osd_gen: AtomicU64,
    #[cfg_attr(not(windows), allow(dead_code))]
    dictation_gen: AtomicU64,
    last_dictation: Mutex<DictationView>,
    last_osd: Mutex<Option<OsdMessage>>,
    /// Uyarı penceresinin son yüksekliği (mantıksal piksel).
    alerts_height: Mutex<Option<f64>>,
}

impl Overlay {
    /// Gösterge penceresi yeni açıldıysa son durumu buradan alır.
    pub fn last_dictation(&self) -> DictationView {
        self.last_dictation
            .lock()
            .map(|d| d.clone())
            .unwrap_or_default()
    }

    /// OSD penceresi yeni açıldıysa son mesajı buradan alır.
    pub fn last_osd(&self) -> Option<OsdMessage> {
        self.last_osd.lock().ok().and_then(|m| m.clone())
    }
}

fn tool_window(app: &AppHandle, label: &str, size: (f64, f64)) -> tauri::Result<WebviewWindow> {
    let w = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title("GMID Tool")
        .inner_size(size.0, size.1)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .visible(false)
        .build()?;
    Ok(w)
}

/// Sağ üstte kısa bir bilgi gösterir.
pub fn show_osd(app: &AppHandle, icon: &str, text: impl Into<String>) {
    show_toast(app, icon, "", text);
}

/// Sağ alttan kayarak gelen, birkaç saniye sonra kendiliğinden giden bildirim (MSN bildirimi gibi). Odak
/// almaz, tıklamalar alttaki pencereye geçer; oyunun üstünde de görünür. Sağ altta uyarı kartları açıksa
/// onların üstünde durur.
pub fn show_toast(app: &AppHandle, icon: &str, title: &str, text: impl Into<String>) {
    // Ayarlardan kapatılabilir (Ayarlar → Ses & Mikrofon).
    let enabled = app
        .state::<crate::db::Db>()
        .setting_json::<bool>("ui.osd")
        .unwrap_or(true);
    if !enabled {
        return;
    }
    let overlay = app.state::<Overlay>();
    let id = overlay.osd_gen.fetch_add(1, Ordering::SeqCst) + 1;
    let text: String = text.into();
    // Uzun yazı biraz daha uzun kalsın (okunabilsin).
    let ms = OSD_MS + (text.chars().count().saturating_sub(60) as u64 * 25).min(2500);
    let msg = OsdMessage {
        id,
        icon: icon.into(),
        title: title.into(),
        text,
        ms,
    };
    if let Ok(mut last) = overlay.last_osd.lock() {
        *last = Some(msg.clone());
    }

    crate::window::on_ui_thread(app, "Gösterge", move |app| {
        // Bu arada daha yeni bir mesaj geldiyse ya da gösterge gizlendiyse eskisini gösterme
        // (iş parçacıkları sırayla çalışmayabilir).
        if app.state::<Overlay>().osd_gen.load(Ordering::SeqCst) != id {
            return Ok(());
        }
        let w = match app.get_webview_window(OSD) {
            Some(w) => w,
            None => tool_window(app, OSD, OSD_SIZE)?,
        };
        let _ = app.emit_to(OSD, "osd", &msg);
        // Sağ altta uyarı kartları açıksa onların üstüne.
        let above = app
            .get_webview_window(ALERTS)
            .filter(|a| a.is_visible().unwrap_or(false))
            .and_then(|a| a.outer_size().ok())
            .map_or(0, |s| s.height as i32);
        place_above(&w, OSD_SIZE, above);
        show_no_activate(&w);
        // Tıklamalar alttaki oyuna/pencereye geçsin. Pencere ekrana çıktıktan sonra yapılmalı
        // (bazı sistemlerde gizli pencerede bu işlem başarısız olur).
        let _ = w.set_ignore_cursor_events(true);
        // Gizleme sayacı pencere gerçekten göründükten sonra başlar: ilk açılışta pencerenin
        // oluşması 2 saniyeden uzun sürerse gösterge ekranda takılı kalıyordu.
        let app = app.clone();
        std::thread::spawn(move || {
            let current = || app.state::<Overlay>().osd_gen.load(Ordering::SeqCst) == id;
            std::thread::sleep(Duration::from_millis(ms + 250));
            if current() {
                if let Some(w) = app.get_webview_window(OSD) {
                    hide_window(&w);
                }
            }
            // Bir dakika kullanılmazsa pencereyi tamamen kapat (sesle yazma açıksa hazır beklesin).
            std::thread::sleep(Duration::from_secs(60));
            let dictation = app
                .state::<crate::db::Db>()
                .setting_json::<bool>(crate::dictation::ENABLED_KEY)
                .unwrap_or(false);
            if current() && !dictation {
                if let Some(w) = app.get_webview_window(OSD) {
                    let _ = w.destroy();
                }
            }
        });
        Ok(())
    });
}

/// Sesle yazma göstergesi: dinlerken ses dalgası ve süre, yazıya dökerken bekleme işareti.
/// Zamanlayıcıyla değil durumla kapanır ("hidden"); yine de yazıya dökme çok uzarsa kendiliğinden gizlenir.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn dictation_view(app: &AppHandle, state: &str, secs: u32) {
    let overlay = app.state::<Overlay>();
    let id = overlay.dictation_gen.fetch_add(1, Ordering::SeqCst) + 1;
    let view = DictationView {
        state: state.into(),
        secs,
    };
    if let Ok(mut last) = overlay.last_dictation.lock() {
        *last = view.clone();
    }
    let hide = state == "hidden";
    crate::window::on_ui_thread(app, "Dikte göstergesi", move |app| {
        // Bu arada daha yeni bir durum geldiyse eskisini uygulama (iş parçacıkları sırasız çalışabilir).
        if app.state::<Overlay>().dictation_gen.load(Ordering::SeqCst) != id {
            return Ok(());
        }
        if hide {
            if let Some(w) = app.get_webview_window(DICTATION) {
                hide_window(&w);
            }
            return Ok(());
        }
        let w = match app.get_webview_window(DICTATION) {
            Some(w) => w,
            None => tool_window(app, DICTATION, DICTATION_SIZE)?,
        };
        let _ = app.emit_to(DICTATION, "dikte", &view);
        place(&w, DICTATION_SIZE, Corner::BottomCenter);
        show_no_activate(&w);
        let _ = w.set_ignore_cursor_events(true);
        Ok(())
    });
    // Takılı kalmasın: hata 2 sn, yazıya dökme en fazla 2 dk görünür.
    let limit = match state {
        "error" => Some(Duration::from_secs(2)),
        // Tuşlar bırakılmadan kalırsa (kaçırılan olay) görünmez gösterge açık kalmasın.
        "armed" => Some(Duration::from_secs(3)),
        "processing" => Some(Duration::from_secs(120)),
        // İlk açılışta model yüklemesi ve ekran kartı hazırlığı uzun sürebilir.
        "loading" => Some(Duration::from_secs(300)),
        _ => None,
    };
    if let Some(limit) = limit {
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(limit);
            if app.state::<Overlay>().dictation_gen.load(Ordering::SeqCst) == id {
                dictation_view(&app, "hidden", 0);
            }
        });
    }
}

/// Dinlerken mikrofon seviyesi (0..1); gösterge dalgayı buna göre çizer.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn dictation_level(app: &AppHandle, level: f32) {
    let _ = app.emit_to(DICTATION, "dikte-level", level);
}

/// Gösterge penceresini görünmez olarak önceden oluşturur.
pub fn prepare_osd(app: &AppHandle) {
    crate::window::on_ui_thread(app, "Gösterge", |app| {
        if app.get_webview_window(DICTATION).is_none() {
            tool_window(app, DICTATION, DICTATION_SIZE)?;
        }
        Ok(())
    });
}

/// Zamanı gelen hatırlatıcı/sayaç kartlarını sağ altta gösterir.
pub fn raise_alerts(app: &AppHandle) {
    show_alerts(app);
    play_notification_sound(app);
}

/// Sessiz: oyundayken "kütüphaneye ekleyeyim mi?" kartı ses çıkarmasın.
pub fn raise_alerts_quiet(app: &AppHandle) {
    show_alerts(app);
}

fn show_alerts(app: &AppHandle) {
    crate::window::on_ui_thread(app, "Uyarı penceresi", |app| {
        let w = match app.get_webview_window(ALERTS) {
            Some(w) => w,
            None => tool_window(app, ALERTS, (ALERTS_WIDTH, 160.0))?,
        };
        let _ = app.emit_to(ALERTS, "alerts-changed", ());
        let height = app
            .state::<Overlay>()
            .alerts_height
            .lock()
            .ok()
            .and_then(|h| *h)
            .unwrap_or(160.0);
        place(&w, (ALERTS_WIDTH, height), Corner::BottomRight);
        show_no_activate(&w);
        Ok(())
    });
}

/// Windows'un kendi bildirimi (bildirim merkezinde de kalır). `setting` ayarı `false` ise gönderilmez
/// (hatırlatıcılar: `reminders.toast`, indirmeler: `videos.notify`).
pub fn system_notification(app: &AppHandle, setting: &str, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    let enabled = app
        .state::<crate::db::Db>()
        .setting_json::<bool>(setting)
        .unwrap_or(true)
        && !app.state::<crate::gamemode::GameMode>().is_quiet();
    if !enabled {
        return;
    }
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        crate::log!("Windows bildirimi gönderilemedi: {e}");
    }
}

/// Uyarı penceresini içeriğin yüksekliğine göre boyutlandırır.
pub fn fit_alerts(app: &AppHandle, height: f64) {
    let height = height.clamp(60.0, 640.0);
    if let Ok(mut h) = app.state::<Overlay>().alerts_height.lock() {
        *h = Some(height);
    }
    if let Some(w) = app.get_webview_window(ALERTS) {
        // Bazı sistemlerde boyutu sabit pencereler yeniden boyutlandırılamaz; kısa süreliğine aç.
        let _ = w.set_resizable(true);
        let _ = w.set_size(LogicalSize::new(ALERTS_WIDTH, height));
        let _ = w.set_resizable(false);
        // Bazı sistemler boyutu hemen ya da tam uygulamaz; yerleşimi gerçek boyuta göre yap.
        let actual = w
            .outer_size()
            .ok()
            .zip(w.scale_factor().ok())
            .map(|(s, f)| s.height as f64 / f)
            .filter(|h| *h > 0.0)
            .unwrap_or(height);
        place(&w, (ALERTS_WIDTH, actual), Corner::BottomRight);
    }
}

pub fn close_alerts(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(ALERTS) {
        // Pencere kendi düğmesinden kapatılıyor; işi bitsin diye önce gizle, sonra kapat.
        hide_window(&w);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            let _ = w.destroy();
        });
    }
}

enum Corner {
    BottomRight,
    /// Ekranın alt ortası (görev çubuğunun biraz üstü).
    #[cfg_attr(not(windows), allow(dead_code))]
    BottomCenter,
}

/// Pencereyi birincil ekranın köşesine yerleştirir. Boyut, pencereden okunmaz (yeni açılmış
/// gizli pencerede henüz doğru olmayabilir); verdiğimiz mantıksal boyuttan hesaplanır.
fn place(w: &WebviewWindow, size: (f64, f64), corner: Corner) {
    let Ok(Some(m)) = w.primary_monitor() else {
        return;
    };
    let scale = m.scale_factor();
    let (width, height) = ((size.0 * scale) as i32, (size.1 * scale) as i32);
    let margin = (MARGIN * scale) as i32;
    let pos = match corner {
        // Görev çubuğunun üstünde kalsın diye çalışma alanı kullanılır.
        Corner::BottomRight => {
            let area = m.work_area();
            PhysicalPosition::new(
                area.position.x + area.size.width as i32 - width - margin,
                area.position.y + area.size.height as i32 - height - margin,
            )
        }
        Corner::BottomCenter => {
            let area = m.work_area();
            PhysicalPosition::new(
                area.position.x + (area.size.width as i32 - width) / 2,
                area.position.y + area.size.height as i32 - height - margin * 3,
            )
        }
    };
    let _ = w.set_position(pos);
}

/// Sağ alt köşeye, `above` (fiziksel piksel) kadar yukarıya yerleştirir.
fn place_above(w: &WebviewWindow, size: (f64, f64), above: i32) {
    let Ok(Some(m)) = w.primary_monitor() else {
        return;
    };
    let scale = m.scale_factor();
    let (width, height) = ((size.0 * scale) as i32, (size.1 * scale) as i32);
    let area = m.work_area();
    let _ = w.set_position(PhysicalPosition::new(
        area.position.x + area.size.width as i32 - width,
        area.position.y + area.size.height as i32 - height - above,
    ));
}

/// Pencereyi öne getirir ama odağı almaz: oyun ya da yazdığın şey kesilmez.
#[cfg(windows)]
pub(crate) fn show_no_activate(w: &WebviewWindow) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, IsWindowVisible, SetWindowLongPtrW, SetWindowPos, ShowWindow,
        GWL_EXSTYLE, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_SHOWNOACTIVATE,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };
    let Ok(hwnd) = w.hwnd() else {
        let _ = w.show();
        return;
    };
    crate::uyku::uyandir(w);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            ex | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        // Bir sebeple görünmediyse Tauri'nin kendi yolunu dene (odak alsa da kart görünsün).
        if !IsWindowVisible(hwnd).as_bool() {
            crate::log!("Pencere odaksız gösterilemedi, normal gösteriliyor");
            let _ = w.show();
        }
    }
}

/// Gizler. Pencere `show_no_activate` ile doğrudan Windows'a gösterildiği için Tauri onu hâlâ gizli sanıyor
/// ve kendi `hide()` çağrısı hiçbir şey yapmıyordu: gösterge ekranda takılı kalıyordu. Önce Windows'a
/// doğrudan gizlet, sonra Tauri'nin durumunu da eşitle.
#[cfg(windows)]
pub(crate) fn hide_window(w: &WebviewWindow) {
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
    if let Ok(hwnd) = w.hwnd() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
    let _ = w.hide();
}

#[cfg(not(windows))]
pub(crate) fn hide_window(w: &WebviewWindow) {
    let _ = w.hide();
}

#[cfg(not(windows))]
pub(crate) fn show_no_activate(w: &WebviewWindow) {
    let _ = w.show();
}

/// Windows'un kendi bildirim sesi (ayarlardan kapatılabilir).
fn play_notification_sound(app: &AppHandle) {
    // Oyun Modu "sessiz" ise çalmaz.
    let enabled = app
        .state::<crate::db::Db>()
        .setting_json::<bool>("reminders.sound")
        .unwrap_or(true)
        && !app.state::<crate::gamemode::GameMode>().is_quiet();
    #[cfg(windows)]
    if enabled {
        unsafe {
            use windows::core::w;
            use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_NODEFAULT};
            let _ = PlaySoundW(
                w!("SystemNotification"),
                None,
                SND_ALIAS | SND_ASYNC | SND_NODEFAULT,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = enabled;
}
