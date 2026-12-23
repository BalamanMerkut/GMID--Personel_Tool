// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Duyuru afişi: oyunun büyük görseli üstüne ad, altın "ÜCRETSİZ" / "YAMA NOTLARI" etiketi, üstü çizili eski fiyat ve
//! son gün. Kartın kendisi (başlık, yazı, düğmeler) `duyuru` ile `yayin`da kurulur; afiş ona dosya olarak eklenir.
//! Görsel indirilemezse koyu altın zemin kullanılır, afiş yine çizilir.

use super::cizim::{self, Yazi, ALTIN, BEYAZ};
use image::{Rgba, RgbaImage};
use serde_json::{json, Value};
use std::sync::Arc;

const GEN: u32 = 1200;
const YUK: u32 = 600;
const KENAR: f32 = 48.0;
pub const DOSYA: &str = "gmid-duyuru.jpg";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Afis {
    /// Denenecek görseller (ilk inen kullanılır).
    pub gorseller: Vec<String>,
    /// Sol üst: mağaza ya da oyun adı, yanındaki noktanın rengi.
    pub ust: String,
    pub renk: [u8; 3],
    pub baslik: String,
    /// Altın etiket.
    pub vurgu: String,
    pub eski_fiyat: Option<String>,
    /// Sağ alt.
    pub sag: Option<String>,
    /// Sağda bot portresi (GMID Tool sürümleri).
    pub usak: bool,
}

/// Kart ve çizilmiş afişi.
pub type Kart = (Value, Option<Arc<Vec<u8>>>);

/// Yazıyı en çok iki satıra böler; sığmayan "…" ile kısalır.
fn satirla(metin: &str, boy: f32, max: f32) -> Vec<String> {
    let sigar = |s: &str| cizim::genislik(s, Yazi::Kalin, boy) <= max;
    if sigar(metin) {
        return vec![metin.to_string()];
    }
    let kelimeler: Vec<&str> = metin.split_whitespace().collect();
    let mut n = 0;
    while n < kelimeler.len() && sigar(&kelimeler[..=n].join(" ")) {
        n += 1;
    }
    let n = n.max(1);
    let mut v = vec![cizim::sigdir(
        &kelimeler[..n].join(" "),
        Yazi::Kalin,
        boy,
        max,
    )];
    if n < kelimeler.len() {
        v.push(cizim::sigdir(
            &kelimeler[n..].join(" "),
            Yazi::Kalin,
            boy,
            max,
        ));
    }
    v
}

pub fn ciz(a: &Afis, gorsel: Option<&RgbaImage>) -> Vec<u8> {
    let mut t = match gorsel {
        Some(g) => cizim::kapla(g, GEN, YUK),
        None => cizim::degrade(GEN, YUK, [0x3A, 0x2E, 0x1C], [0x16, 0x14, 0x12]),
    };
    // Okunaklılık: üstte hafif, altta koyu perde.
    for (_, y, p) in t.enumerate_pixels_mut() {
        let o = y as f32 / YUK as f32;
        let ust = (0.22 - o).max(0.0) * 2.2;
        let alt = ((o - 0.35) / 0.5).clamp(0.0, 1.0) * 0.9;
        *p = cizim::karistir(*p, Rgba([0x10, 0x0E, 0x0C, 255]), ust.max(alt));
    }
    if a.usak {
        if let Ok(r) = image::load_from_memory(super::kimlik_resmi()) {
            cizim::yapistir_yuvarlak(&mut t, &r.to_rgba8(), GEN as i64 - 348, 96, 300, 150.0);
        }
    }
    cizim::kutu_renk(&mut t, 0, YUK as i64 - 10, GEN, 10, 1.0, ALTIN);

    // Sol üst: mağaza / oyun.
    if !a.ust.is_empty() {
        let ust = cizim::sigdir(&a.ust, Yazi::Yari, 34.0, 640.0);
        let g = cizim::genislik(&ust, Yazi::Yari, 34.0) as u32 + 88;
        cizim::kutu_renk(&mut t, 40, 36, g, 66, 33.0, Rgba([0x14, 0x12, 0x10, 225]));
        let r = Rgba([a.renk[0], a.renk[1], a.renk[2], 255]);
        cizim::kutu_renk(&mut t, 62, 58, 22, 22, 11.0, r);
        cizim::yaz(&mut t, &ust, 98.0, 81.0, Yazi::Yari, 34.0, BEYAZ);
    }

    // Alt satır: altın etiket, eski fiyat, son gün.
    let vg = cizim::genislik(&a.vurgu, Yazi::Kalin, 44.0);
    let (ex, ey) = (KENAR as i64, YUK as i64 - 118);
    cizim::kutu_renk(&mut t, ex, ey, vg as u32 + 56, 76, 18.0, ALTIN);
    cizim::yaz(
        &mut t,
        &a.vurgu,
        KENAR + 28.0,
        ey as f32 + 54.0,
        Yazi::Kalin,
        44.0,
        Rgba([0x1D, 0x17, 0x0C, 255]),
    );
    if let Some(f) = &a.eski_fiyat {
        let x = KENAR + vg + 56.0 + 30.0;
        let g = cizim::genislik(f, Yazi::Yari, 42.0);
        let gri = Rgba([0xD6, 0xD2, 0xCB, 255]);
        cizim::yaz(&mut t, f, x, ey as f32 + 53.0, Yazi::Yari, 42.0, gri);
        let cizgi = Rgba([0xF0, 0x6A, 0x5C, 255]);
        cizim::kutu_renk(&mut t, x as i64 - 6, ey + 36, g as u32 + 12, 5, 2.5, cizgi);
    }
    if let Some(s) = &a.sag {
        let g = cizim::genislik(s, Yazi::Yari, 34.0);
        cizim::yaz(
            &mut t,
            s,
            GEN as f32 - KENAR - g,
            ey as f32 + 51.0,
            Yazi::Yari,
            34.0,
            BEYAZ,
        );
    }

    // Ad: etiketin üstünde, en çok iki satır.
    let max = GEN as f32 - KENAR * 2.0 - if a.usak { 330.0 } else { 0.0 };
    let (boy, satirlar) = [76.0, 64.0, 56.0, 48.0]
        .into_iter()
        .map(|b| (b, satirla(&a.baslik, b, max)))
        .find(|(b, s)| *b <= 48.0 || !s.iter().any(|x| x.ends_with('…')))
        .unwrap_or_default();
    let son = ey as f32 - 34.0;
    for (i, s) in satirlar.iter().enumerate() {
        let taban = son - (satirlar.len() - 1 - i) as f32 * boy * 1.14;
        cizim::yaz(
            &mut t,
            s,
            KENAR + 2.0,
            taban + 3.0,
            Yazi::Kalin,
            boy,
            Rgba([0, 0, 0, 150]),
        );
        cizim::yaz(&mut t, s, KENAR, taban, Yazi::Kalin, boy, BEYAZ);
    }
    cizim::jpg(t)
}

/// Görseli indirir, afişi çizer ve karta bağlar.
pub fn hazirla(mut m: Value, a: &Afis) -> Kart {
    let r = a.gorseller.iter().find_map(|u| cizim::resim_indir(u));
    m["embeds"][0]["image"] = json!({ "url": format!("attachment://{DOSYA}") });
    (m, Some(Arc::new(ciz(a, r.as_ref()))))
}

/// Mesajın altına bağlantı düğmeleri: (simge, yazı, adres). Geçersiz adres atlanır.
pub fn dugmeler(m: &mut Value, liste: &[(&str, &str, &str)]) {
    let v: Vec<Value> = liste
        .iter()
        .filter(|(_, _, u)| u.starts_with("http") && u.len() <= 512)
        .map(|(simge, yazi, u)| {
            json!({ "type": 2, "style": 5, "label": yazi, "url": u, "emoji": { "name": simge } })
        })
        .collect();
    if !v.is_empty() {
        m["components"] = json!([{ "type": 1, "components": v }]);
    }
}

/// "24 Aralık" (Türkiye saatiyle).
pub fn gun(unix: i64) -> String {
    const AY: [&str; 12] = [
        "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
        "Kasım", "Aralık",
    ];
    let (_, m, d) = crate::yedek::tarih((unix + 3 * 3600).div_euclid(86_400));
    format!("{d} {}", AY[(m as usize - 1) % 12])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn afis_cizilir() {
        assert_eq!(gun(1_798_128_000), "24 Aralık");
        let uzun = Afis {
            baslik: "The Witcher 3: Wild Hunt Game of the Year Edition Complete Collection".into(),
            vurgu: "ÜCRETSİZ".into(),
            ust: "Epic Games".into(),
            ..Default::default()
        };
        assert_eq!(satirla(&uzun.baslik, 56.0, 1100.0).len(), 2);
        let j = ciz(&uzun, None);
        let r = image::load_from_memory(&j).unwrap();
        assert_eq!((r.width(), r.height()), (GEN, YUK));
        let mut m = json!({});
        dugmeler(&mut m, &[("🛒", "Aç", "steam://x")]);
        assert!(m["components"].is_null());
        dugmeler(&mut m, &[("🛒", "Aç", "https://x")]);
        assert_eq!(m["components"][0]["components"][0]["style"], 5);
    }

    /// Göz kontrolü: `AFIS=/klasor cargo test afis_ornek -- --ignored`
    #[test]
    #[ignore]
    fn afis_ornek() {
        let k = std::env::var("AFIS").unwrap();
        let g = image::open(format!("{k}/zemin.png"))
            .ok()
            .map(|x| x.to_rgba8());
        let a = Afis {
            baslik: "Sniper Elite 4".into(),
            vurgu: "ÜCRETSİZ".into(),
            ust: "Epic Games".into(),
            renk: [0x4C, 0x9A, 0xFF],
            eski_fiyat: Some("₺499,99".into()),
            sag: Some("Son gün 24 Aralık".into()),
            ..Default::default()
        };
        std::fs::write(format!("{k}/1.jpg"), ciz(&a, g.as_ref())).unwrap();
        let b = Afis {
            baslik: "Oyuncu aramada düğmeli koltuklar, onaylı kapanış ve hata düzeltmeleri".into(),
            vurgu: "YENİ SÜRÜM".into(),
            ust: "GMID Tool".into(),
            renk: [0xE3, 0xC2, 0x70],
            sag: Some("Sürüm 347".into()),
            usak: true,
            ..Default::default()
        };
        std::fs::write(format!("{k}/2.jpg"), ciz(&b, None)).unwrap();
    }
}
