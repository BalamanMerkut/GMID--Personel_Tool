// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Yazı ve düğme boyutu: ana pencerenin yakınlaştırması. "Otomatik"te pencere büyüdükçe (2K ve 4K ekranlar)
//! arayüz de büyür; elle seçilen boyut, pencere daraltılınca ekrana sığacak kadar küçülür.

use crate::db::Db;
use std::sync::atomic::{AtomicU32, Ordering};
use tauri::{Manager, WebviewWindow};

/// Yüzde olarak seçilen boyut; 0 = otomatik.
const KEY: &str = "ui.boyut";
const BASAMAK: [u32; 4] = [150, 125, 110, 100];

/// Pencereye en son uygulanan yüzde.
static SON: AtomicU32 = AtomicU32::new(100);

/// Uygulanacak yüzde. `en`, `boy`: pencerenin içi, ekran ölçeği düşülmüş piksel.
fn yuzde(secim: u32, en: f64, boy: f64) -> u32 {
    if secim == 0 {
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

/// Pencerenin boyutuna göre yakınlaştırır. `zorla`: pencere yeni açıldı ya da ayar değişti.
pub fn uygula(w: &WebviewWindow, zorla: bool) {
    let (Ok(b), Ok(olcek)) = (w.inner_size(), w.scale_factor()) else {
        return;
    };
    // Simge durumuna küçülünce boyut 0 gelir.
    if b.width == 0 || b.height == 0 || olcek <= 0.0 {
        return;
    }
    let secim = w
        .try_state::<Db>()
        .and_then(|d| d.setting_json::<u32>(KEY))
        .unwrap_or(0);
    let y = yuzde(
        secim,
        f64::from(b.width) / olcek,
        f64::from(b.height) / olcek,
    );
    if (SON.swap(y, Ordering::SeqCst) != y || zorla) && w.set_zoom(f64::from(y) / 100.0).is_err() {
        crate::log!("Yazı boyutu uygulanamadı (%{y})");
    }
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
    fn elle_secilen_pencereye_sigar() {
        assert_eq!(yuzde(125, 1280.0, 800.0), 125);
        assert_eq!(yuzde(150, 1280.0, 800.0), 133);
        assert_eq!(yuzde(150, 900.0, 600.0), 100);
        assert_eq!(yuzde(100, 3840.0, 2080.0), 100);
        assert_eq!(yuzde(900, 3840.0, 2080.0), 150, "bozuk ayar");
    }
}
