// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Oyuna yol verme: oyun açıkken GMID'in ekran kartına verdiği işler (klip kaydı, pencerelerin çizimi) oyunun
//! arkasına geçer. Yalnız GMID'in kendi alt süreçlerinin önceliği değişir; oyuna ve başka programlara dokunulmaz.
//! Ana sürecin işlemci önceliği düşürülmez: klavye dinleyicisi orada, geç kalırsa tuşlar gecikir.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Pencerelerin (WebView2) ekran kartı önceliği şu an düşük mü.
static DUSUK: AtomicBool = AtomicBool::new(false);

/// Bir sürecin ekran kartı sırasındaki yeri: `dusuk` ise oyunun arkasında. Windows'un belgelenmiş
/// `D3DKMTSetProcessSchedulingPriorityClass` çağrısı (gdi32).
#[cfg(windows)]
pub fn ekran_karti(surec: windows::Win32::Foundation::HANDLE, dusuk: bool) -> bool {
    use windows::core::{s, w};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    type Cagri = unsafe extern "system" fn(HANDLE, i32) -> i32;
    // D3DKMT_SCHEDULINGPRIORITYCLASS: 1 = normalin altı, 2 = normal.
    let sinif = if dusuk { 1 } else { 2 };
    unsafe {
        let Ok(gdi) = GetModuleHandleW(w!("gdi32.dll")) else {
            return false;
        };
        let Some(f) = GetProcAddress(gdi, s!("D3DKMTSetProcessSchedulingPriorityClass")) else {
            return false;
        };
        std::mem::transmute::<unsafe extern "system" fn() -> isize, Cagri>(f)(surec, sinif) >= 0
    }
}

/// (numara, üst süreç, ad) listesinden `kok` ve altındaki bütün süreçler.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn soy(liste: &[(u32, u32, String)], kok: u32) -> Vec<u32> {
    let mut soy = vec![kok];
    let mut i = 0;
    while i < soy.len() {
        for (p, ust, _) in liste {
            if *ust == soy[i] && !soy.contains(p) {
                soy.push(*p);
            }
        }
        i += 1;
    }
    soy
}

/// `kok`ün altındaki bütün `ad` süreçleri.
#[cfg_attr(not(windows), allow(dead_code))]
fn altindakiler(liste: &[(u32, u32, String)], kok: u32, ad: &str) -> Vec<u32> {
    let soy = soy(liste, kok);
    liste
        .iter()
        .filter(|(p, _, a)| *p != kok && soy.contains(p) && a.eq_ignore_ascii_case(ad))
        .map(|(p, _, _)| *p)
        .collect()
}

#[cfg(windows)]
pub fn surecler() -> Vec<(u32, u32, String)> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let mut l = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return l;
        };
        let mut e = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            let ad = String::from_utf16_lossy(&e.szExeFile[..n]);
            l.push((e.th32ProcessID, e.th32ParentProcessID, ad));
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    l
}

/// GMID'in pencerelerini çizen WebView2 süreçlerine uygular.
#[cfg(windows)]
fn pencereler(dusuk: bool) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_INFORMATION,
    };
    let l = altindakiler(&surecler(), std::process::id(), "msedgewebview2.exe");
    let mut olan = 0;
    for p in &l {
        unsafe {
            if let Ok(h) = OpenProcess(
                PROCESS_SET_INFORMATION | PROCESS_QUERY_INFORMATION,
                false,
                *p,
            ) {
                olan += u32::from(ekran_karti(h, dusuk));
                let _ = CloseHandle(h);
            }
        }
    }
    crate::log!(
        "Pencerelerin ekran kartı önceliği: {} ({olan}/{} süreç)",
        if dusuk { "oyunun arkasında" } else { "normal" },
        l.len()
    );
}

#[cfg(not(windows))]
fn pencereler(_dusuk: bool) {}

/// Çağıran iş parçacığı işlemciyi oyundan sonra alır (sürekli çalışan arka plan işleri için).
pub fn is_parcacigini_dusur() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
        };
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

fn uygula(dusuk: bool) {
    if DUSUK.swap(dusuk, Ordering::SeqCst) != dusuk {
        pencereler(dusuk);
    }
}

/// Oyun içi panel açılırken: panel akıcı olsun diye öncelik hemen normale döner.
pub fn panel_aciliyor() {
    if DUSUK.load(Ordering::SeqCst) {
        std::thread::spawn(|| uygula(false));
    }
}

/// Oyun açıkken (panel kapalıyken) düşük, yoksa normal.
pub fn start_watch(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("oyuna-yol-ver".into())
        .spawn(move || loop {
            std::thread::sleep(Duration::from_secs(5));
            let panel = app
                .get_webview_window(crate::panel::PANEL)
                .is_some_and(|w| w.is_visible().unwrap_or(false));
            uygula(crate::panel::oyun_acik(&app) && !panel);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yalniz_kendi_alt_surecleri() {
        let l: Vec<(u32, u32, String)> = [
            (10, 1, "gmid.exe"),
            (20, 10, "msedgewebview2.exe"),
            (21, 20, "msedgewebview2.exe"),
            (22, 20, "MSEDGEWEBVIEW2.EXE"),
            (30, 10, "ffmpeg.exe"),
            // Başka programın WebView2'si.
            (40, 1, "teams.exe"),
            (41, 40, "msedgewebview2.exe"),
            // Numara kendisini üst gösterse de döngüye girmez.
            (0, 0, "[System Process]"),
        ]
        .into_iter()
        .map(|(a, b, c)| (a, b, c.to_string()))
        .collect();
        assert_eq!(altindakiler(&l, 10, "msedgewebview2.exe"), [20, 21, 22]);
        assert!(altindakiler(&l, 99, "msedgewebview2.exe").is_empty());
        assert!(altindakiler(&l, 0, "msedgewebview2.exe").is_empty());
    }
}
