// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Oyun açıkken görünmeyen GMID pencereleri uyur. Windows bir pencereyi gizlese, küçültse ya da oyunun arkasında
//! bıraksa da içindeki WebView2 bunu bilmez: ekran kartında yer tutmaya, videoyu çözmeye ve çizmeye devam eder.
//! Burada `SetIsVisible(false)` ile söylenir; sayfa çalışmayı sürdürür (müzik, bağlantı, bildirim kesilmez),
//! yalnız çizim durur. Pencere görünür olunca hemen uyanır.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewWindow};

/// Uyuyan pencereler (etiket) ve görünmeden geçen tur sayısı.
static GORUNMEYEN: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Mutex::default);
/// Oyunun arkasına alınan sabit pencereler (etiket).
#[cfg_attr(not(windows), allow(dead_code))]
static GERIDE: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);
/// FPS testi: GMID'in tamamı uykuda (pencereler ve sesli komut dinleyicisi).
static DURGUN: AtomicBool = AtomicBool::new(false);

const TUR: Duration = Duration::from_millis(500);
/// Bu kadar tur (2 sn) görünmeyen pencere uyur; Alt+Tab arasında yanıp sönmesin.
const UYKU_TURU: u32 = 4;

pub fn durgun() -> bool {
    DURGUN.load(Ordering::SeqCst)
}

pub fn durgun_yap(app: &AppHandle, on: bool) {
    DURGUN.store(on, Ordering::SeqCst);
    tur(app);
}

/// (sol, üst, sağ, alt)
type Dikdortgen = (i32, i32, i32, i32);

/// `ust` penceresi `alt`ı tamamen örtüyor mu; `alt`ın ekrandan taşan kısmı (büyütülmüş pencerenin kenarları)
/// sayılmaz.
#[cfg_attr(not(windows), allow(dead_code))]
fn ortuyor(ust: Dikdortgen, alt: Dikdortgen, ekran: Dikdortgen) -> bool {
    let a = (
        alt.0.max(ekran.0),
        alt.1.max(ekran.1),
        alt.2.min(ekran.2),
        alt.3.min(ekran.3),
    );
    a.0 < a.2 && a.1 < a.3 && ust.0 <= a.0 && ust.1 <= a.1 && ust.2 >= a.2 && ust.3 >= a.3
}

/// Kullanıcının üstte bıraktığı pencere mi (bildirim, panel ve alarm değil: onlar oyunda görünmeli).
#[cfg_attr(not(windows), allow(dead_code))]
fn sabit(ad: &str) -> bool {
    ad == crate::window::QUICK_NOTE
        || ad == crate::window::DRAW
        || ad.starts_with(crate::window::STICKY_PREFIX)
}

/// Tam ekran oyunun üstünde duran yarı saydam bir pencere, Windows'un oyunu ekrana doğrudan vermesini
/// engeller (her kare masaüstüyle birleştirilir, FPS düşer). Oyun öndeyken aynı ekrandaki yapışkan not,
/// hızlı not ve çizim tahtası oyunun arkasına geçer; oyundan çıkınca ya da Alt+Tab'da geri gelir.
#[cfg(windows)]
fn sabitleri_yerlestir(oyun: bool, pencereler: &HashMap<String, WebviewWindow>) {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, SetWindowPos, GWL_EXSTYLE,
        HWND_TOPMOST, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_LAYERED,
    };
    let mut geride = GERIDE.lock().unwrap_or_else(|e| e.into_inner());
    geride.retain(|ad| pencereler.contains_key(ad));
    if !oyun && geride.is_empty() {
        return;
    }
    let tasi = |h: HWND, nereye: HWND| unsafe {
        SetWindowPos(
            h,
            Some(nereye),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        )
        .is_ok()
    };
    unsafe {
        let on = GetForegroundWindow();
        let ekran = MonitorFromWindow(on, MONITOR_DEFAULTTONEAREST);
        // Öndeki pencere bütün ekranı kaplıyor mu (büyütülmüş sıradan pencere görev çubuğunu açık bırakır)?
        let kapliyor = oyun && !on.is_invalid() && {
            let (mut r, mut mi) = (
                RECT::default(),
                MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                },
            );
            let m = GetMonitorInfoW(ekran, &mut mi).as_bool();
            let e = (
                mi.rcMonitor.left,
                mi.rcMonitor.top,
                mi.rcMonitor.right,
                mi.rcMonitor.bottom,
            );
            m && GetWindowRect(on, &mut r).is_ok()
                && ortuyor((r.left, r.top, r.right, r.bottom), e, e)
                && GetWindowLongPtrW(on, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 == 0
        };
        for (ad, w) in pencereler.iter().filter(|(ad, _)| sabit(ad)) {
            let Ok(h) = w.hwnd() else { continue };
            let olmali =
                kapliyor && on != h && MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) == ekran;
            if olmali && !geride.contains(ad) {
                if tasi(h, on) {
                    geride.insert(ad.clone());
                }
            } else if !olmali && geride.remove(ad) {
                tasi(h, HWND_TOPMOST);
            }
        }
    }
}

#[cfg(not(windows))]
fn sabitleri_yerlestir(_oyun: bool, _pencereler: &HashMap<String, WebviewWindow>) {}

/// Kullanıcı bu pencereyi görebiliyor mu: açık, küçültülmemiş ve öndeki pencerenin arkasında kalmamış.
#[cfg(windows)]
fn gorunuyor(w: &WebviewWindow) -> bool {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, IsIconic, IsWindowVisible,
        GWL_EXSTYLE, WS_EX_LAYERED, WS_EX_TOPMOST,
    };
    let Ok(h) = w.hwnd() else {
        return true;
    };
    let kutu = |h: HWND| unsafe {
        let mut r = RECT::default();
        GetWindowRect(h, &mut r)
            .is_ok()
            .then_some((r.left, r.top, r.right, r.bottom))
    };
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return false;
        }
        let on = GetForegroundWindow();
        // Hep üstte duran pencere (panel, bildirim, yapışkan not) örtülmez.
        let ustte = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0
            && !GERIDE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .contains(w.label());
        if on.is_invalid() || on == h || ustte {
            return true;
        }
        // Yarı saydam bir katman (ekran alıntısı aracı gibi) örtmüş sayılmaz.
        if GetWindowLongPtrW(on, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 != 0 {
            return true;
        }
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
            return true;
        }
        let m = mi.rcMonitor;
        match (kutu(on), kutu(h)) {
            (Some(ust), Some(alt)) => !ortuyor(ust, alt, (m.left, m.top, m.right, m.bottom)),
            _ => true,
        }
    }
}

#[cfg(not(windows))]
fn gorunuyor(w: &WebviewWindow) -> bool {
    w.is_visible().unwrap_or(true)
}

#[cfg_attr(not(windows), allow(unused_variables))]
fn cizsin(w: &WebviewWindow, on: bool) {
    // En hafif kipte uyuyan pencere belleğini de bırakır; dönüşte biraz geç açılabildiği için hep yapılmaz.
    #[cfg(windows)]
    let bellek = on || crate::oyunda::etkin();
    #[cfg(windows)]
    let _ = w.with_webview(move |v| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        };
        use windows::core::Interface;
        if bellek {
            // Eski WebView2 sürümlerinde yoktur; olmazsa da olur.
            if let Ok(c) = v
                .controller()
                .CoreWebView2()
                .and_then(|c| c.cast::<ICoreWebView2_19>())
            {
                let _ = c.SetMemoryUsageTargetLevel(if on {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                });
            }
        }
        if let Err(e) = v.controller().SetIsVisible(on) {
            crate::log!("Pencere uykusu uygulanamadı: {e}");
        }
    });
}

/// Pencere gösterilirken: uyuyorsa beklemeden uyanır.
pub fn uyandir(w: &WebviewWindow) {
    let mut g = GORUNMEYEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = g.remove(w.label()) {
        if n >= UYKU_TURU {
            cizsin(w, true);
        }
    }
}

fn tur(app: &AppHandle) {
    let durgun = durgun();
    let oyun = durgun || crate::panel::oyun_acik(app);
    let pencereler = app.webview_windows();
    sabitleri_yerlestir(oyun, &pencereler);
    {
        let mut m = GORUNMEYEN.lock().unwrap_or_else(|e| e.into_inner());
        if !oyun && m.is_empty() {
            return;
        }
        // Kapanan pencerenin kaydı silinir (aynı adla yeniden açılırsa uyanık başlar).
        m.retain(|ad, _| pencereler.contains_key(ad));
    }
    for (ad, w) in &pencereler {
        // Test bildirimi oyunun üstünde görünebilsin.
        let gor = if durgun && ad != crate::overlay::OSD {
            false
        } else {
            !oyun || gorunuyor(w)
        };
        if gor {
            uyandir(w);
            continue;
        }
        let uyusun = {
            let mut g = GORUNMEYEN.lock().unwrap_or_else(|e| e.into_inner());
            let n = g.entry(ad.clone()).or_insert(0);
            let once = *n;
            *n = if durgun {
                UYKU_TURU
            } else {
                (once + 1).min(UYKU_TURU)
            };
            once < UYKU_TURU && *n >= UYKU_TURU
        };
        if uyusun {
            cizsin(w, false);
        }
    }
}

pub fn start_watch(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("pencere-uykusu".into())
        .spawn(move || loop {
            std::thread::sleep(TUR);
            tur(&app);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oyunda_arkaya_gecenler() {
        assert!(sabit(&format!("{}abc", crate::window::STICKY_PREFIX)));
        assert!(sabit(crate::window::QUICK_NOTE));
        // Bildirim, panel ve alarm oyunun üstünde kalır.
        assert!(!sabit(crate::overlay::OSD));
        assert!(!sabit(crate::panel::PANEL));
        assert!(!sabit("main"));
    }

    #[test]
    fn oyunun_arkasinda_kalan_pencere() {
        let ekran = (0, 0, 1920, 1080);
        assert!(ortuyor(ekran, (100, 100, 1380, 900), ekran));
        // Büyütülmüş pencerenin kenarları ekrandan 8 piksel taşar.
        assert!(ortuyor(ekran, (-8, -8, 1928, 1048), ekran));
        // İkinci ekrandaki pencere görünür kalır.
        let iki = (1920, 0, 3840, 1080);
        assert!(!ortuyor(ekran, (2000, 100, 3000, 900), iki));
        // Pencereli oyun yalnız bir kısmını örtüyor.
        assert!(!ortuyor((0, 0, 1280, 720), (100, 100, 1380, 900), ekran));
        // Tamamen ekran dışında: örtülü sayılmaz.
        assert!(!ortuyor(ekran, (5000, 0, 6000, 500), ekran));
    }
}
