// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Yazı ve düğme boyutu: ana pencerenin yakınlaştırması. "Otomatik"te pencere büyüdükçe (2K ve 4K ekranlar)
//! arayüz de büyür, küçük monitörde küçülür; elle seçilen boyut, pencere daraltılınca ekrana sığacak kadar küçülür. Oyun İçi Panel,
//! bildirimler, uyarılar ve sesle yazma göstergesi de aynı ayara uyar.

use crate::db::Db;
use std::sync::atomic::{AtomicU32, Ordering};
use tauri::{LogicalSize, Manager, WebviewWindow};

/// Yüzde olarak seçilen boyut; 0 = otomatik.
const KEY: &str = "ui.boyut";
const BASAMAK: [u32; 4] = [150, 125, 110, 100];

/// Pencereye en son uygulanan yüzde.
static SON: AtomicU32 = AtomicU32::new(100);

/// Uygulanacak yüzde. `en`, `boy`: pencerenin içi, ekran ölçeği düşülmüş piksel.
fn yuzde(secim: u32, en: f64, boy: f64) -> u32 {
    if secim == 0 {
        // Küçük monitör ya da küçük pencere: ekranlar 1280×720'ye göre çizildi, daha darında arayüz de küçülür.
        let dar = (en / 1280.0).min(boy / 720.0) * 100.0;
        if dar < 96.0 {
            return if dar >= 88.0 { 90 } else { 85 };
        }
        let sigan = (en / 2048.0).min(boy / 1000.0) * 100.0;
        return BASAMAK
            .into_iter()
            .find(|b| f64::from(*b) <= sigan + 0.5)
            .unwrap_or(100);
    }
    // Arayüzün en küçük hali 900×600: bundan darına yakınlaştırılmaz.
    let sigan = ((en / 900.0).min(boy / 600.0) * 100.0) as u32;
    secim.clamp(100, 150).min(sigan.max(100))
}

fn secim(w: &WebviewWindow) -> u32 {
    w.try_state::<Db>()
        .and_then(|d| d.setting_json::<u32>(KEY))
        .unwrap_or(0)
}

/// Pencerenin şu anki boyutuna göre yüzde; simge durumundaysa `None`.
fn pencereye_gore(w: &WebviewWindow) -> Option<u32> {
    let (b, olcek) = (w.inner_size().ok()?, w.scale_factor().ok()?);
    // Simge durumuna küçülünce boyut 0 gelir.
    if b.width == 0 || b.height == 0 || olcek <= 0.0 {
        return None;
    }
    Some(yuzde(
        secim(w),
        f64::from(b.width) / olcek,
        f64::from(b.height) / olcek,
    ))
}

fn yakinlastir(w: &WebviewWindow, y: u32) {
    if w.set_zoom(f64::from(y) / 100.0).is_err() {
        crate::log!("Yazı boyutu uygulanamadı ({}: %{y})", w.label());
    }
}

/// Ana pencereyi boyutuna göre yakınlaştırır. `zorla`: pencere yeni açıldı ya da ayar değişti.
pub fn uygula(w: &WebviewWindow, zorla: bool) {
    if let Some(y) = pencereye_gore(w) {
        if SON.swap(y, Ordering::SeqCst) != y || zorla {
            yakinlastir(w, y);
        }
    }
}

/// Oyun İçi Panel ekranı kaplar: yerine konduktan sonra çağrılır.
pub fn panele(w: &WebviewWindow) {
    if let Some(y) = pencereye_gore(w) {
        // Küçük ekranda panel kendini sığdırır (GamePanel.svelte, `sigdir`).
        yakinlastir(w, y.max(100));
    }
}

/// Bildirim, uyarı ve gösterge gibi küçük pencereler ekrana göre büyür. Pencerenin boyutu da bu oranla
/// çarpılmalı (`mantiksal`: %100'deki boyutu); büyütülmüş boyutu döner.
pub fn kucuge(w: &WebviewWindow, mantiksal: (f64, f64)) -> (f64, f64) {
    let Ok(Some(m)) = w.primary_monitor() else {
        return mantiksal;
    };
    let olcek = m.scale_factor();
    let y = yuzde(
        secim(w),
        f64::from(m.size().width) / olcek,
        f64::from(m.size().height) / olcek,
    )
    .max(100);
    yakinlastir(w, y);
    let k = f64::from(y) / 100.0;
    let yeni = (mantiksal.0 * k, mantiksal.1 * k);
    let ayni = w.inner_size().is_ok_and(|b| {
        (f64::from(b.width) - yeni.0 * olcek).abs() < 2.0
            && (f64::from(b.height) - yeni.1 * olcek).abs() < 2.0
    });
    if !ayni {
        // Bazı sistemlerde boyutu sabit pencereler yeniden boyutlandırılamaz; kısa süreliğine açılır.
        let _ = w.set_resizable(true);
        let _ = w.set_size(LogicalSize::new(yeni.0, yeni.1));
        let _ = w.set_resizable(false);
    }
    yeni
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn otomatik_buyuk_pencerede_buyutur() {
        assert_eq!(yuzde(0, 1280.0, 800.0), 100);
        assert_eq!(yuzde(0, 1920.0, 1010.0), 100, "Full HD aynı kalır");
        assert_eq!(yuzde(0, 2560.0, 1360.0), 125, "2K tam ekran");
        assert_eq!(yuzde(0, 2560.0, 900.0), 100, "geniş ama basık");
        assert_eq!(yuzde(0, 3440.0, 1360.0), 125);
        assert_eq!(yuzde(0, 3840.0, 2080.0), 150);
    }

    #[test]
    fn otomatik_kucuk_pencerede_kuculur() {
        assert_eq!(yuzde(0, 1366.0, 728.0), 100, "dizüstü, tam ekran");
        assert_eq!(yuzde(0, 1280.0, 680.0), 90, "%150 ölçekli Full HD");
        assert_eq!(yuzde(0, 1093.0, 576.0), 85, "%125 ölçekli 1366×768");
        assert_eq!(yuzde(0, 900.0, 600.0), 85, "en küçük pencere");
    }

    #[test]
    fn elle_secilen_pencereye_sigar() {
        assert_eq!(yuzde(125, 1280.0, 800.0), 125);
        assert_eq!(yuzde(150, 1280.0, 800.0), 133);
        assert_eq!(yuzde(150, 900.0, 600.0), 100);
        assert_eq!(yuzde(100, 3840.0, 2080.0), 100);
        assert_eq!(yuzde(900, 3840.0, 2080.0), 150, "bozuk ayar");
    }
}
