// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! LFG lobi resmi: koltuklar yuvarlatılmış kareler halinde; dolu koltukta kişinin profil resmi (ilan sahibi
//! altın çerçeveli), boş koltukta gri zemin üstünde **+**. İlan kapanınca resim soluklaşır.
//! Profil resimleri Discord CDN'den indirilir ve bellekte tutulur (kişi başı bir kez).

use super::Bot;
use image::{imageops, Rgba, RgbaImage};
use std::collections::HashMap;
use std::sync::Mutex;

/// Koltuk (kare) boyu, aralık ve iç boşluk (px).
const KARE: u32 = 112;
const ARA: u32 = 14;
const KENAR: u32 = 10;
const SUTUN: usize = 6;
const YARICAP: f32 = 22.0;

const ALTIN: Rgba<u8> = Rgba([0xE3, 0xC2, 0x70, 255]);
const BOS_ZEMIN: Rgba<u8> = Rgba([0x2B, 0x2D, 0x31, 255]);
const BOS_CERCEVE: Rgba<u8> = Rgba([0x4E, 0x50, 0x58, 255]);
const ARTI: Rgba<u8> = Rgba([0x80, 0x84, 0x8E, 255]);

static RESIMLER: Mutex<Option<HashMap<String, RgbaImage>>> = Mutex::new(None);

/// (x, y) noktası köşeleri yuvarlatılmış karenin içinde mi? Kenar yumuşatması için 0..1 kapsama.
fn kapsama(x: u32, y: u32, boy: u32, r: f32) -> f32 {
    let (fx, fy, b) = (x as f32 + 0.5, y as f32 + 0.5, boy as f32);
    let cx = fx.clamp(r, b - r);
    let cy = fy.clamp(r, b - r);
    let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
    (r - d + 0.5).clamp(0.0, 1.0)
}

fn karistir(alt: Rgba<u8>, ust: Rgba<u8>, a: f32) -> Rgba<u8> {
    let a = a * ust[3] as f32 / 255.0;
    let k = |i: usize| (alt[i] as f32 * (1.0 - a) + ust[i] as f32 * a).round() as u8;
    let alfa = (alt[3] as f32 + (255.0 - alt[3] as f32) * a).round() as u8;
    Rgba([k(0), k(1), k(2), alfa])
}

/// Yuvarlatılmış kare: `doldur(x, y)` rengini verir.
fn kare_ciz(
    tuval: &mut RgbaImage,
    ox: u32,
    oy: u32,
    boy: u32,
    r: f32,
    doldur: &dyn Fn(u32, u32) -> Rgba<u8>,
) {
    for y in 0..boy {
        for x in 0..boy {
            let a = kapsama(x, y, boy, r);
            if a > 0.0 {
                let p = tuval.get_pixel_mut(ox + x, oy + y);
                *p = karistir(*p, doldur(x, y), a);
            }
        }
    }
}

/// Kimlikten sabit bir renk (profil resmi yoksa).
fn yedek_renk(id: &str) -> Rgba<u8> {
    const R: [[u8; 3]; 6] = [
        [0x58, 0x65, 0xF2],
        [0x3B, 0xA5, 0x5D],
        [0xED, 0x42, 0x45],
        [0xFE, 0xE7, 0x5C],
        [0xEB, 0x45, 0x9E],
        [0x99, 0xAA, 0xB5],
    ];
    let n = id
        .bytes()
        .fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize));
    let c = R[n % R.len()];
    Rgba([c[0], c[1], c[2], 255])
}

/// Koltuk: `Some((kimlik, resim))` dolu, `None` boş.
pub type Koltuk = Option<(String, Option<RgbaImage>)>;

/// Lobi resmi (PNG baytları). İlk koltuk ilan sahibi.
pub fn ciz(koltuklar: &[Koltuk], kapali: bool) -> Vec<u8> {
    let n = koltuklar.len().max(1);
    let sutun = n.min(SUTUN) as u32;
    let satir = n.div_ceil(SUTUN) as u32;
    let gen = KENAR * 2 + sutun * KARE + (sutun - 1) * ARA;
    let yuk = KENAR * 2 + satir * KARE + (satir - 1) * ARA;
    let mut t = RgbaImage::from_pixel(gen, yuk, Rgba([0, 0, 0, 0]));
    for (i, k) in koltuklar.iter().enumerate() {
        let ox = KENAR + (i as u32 % sutun) * (KARE + ARA);
        let oy = KENAR + (i as u32 / sutun) * (KARE + ARA);
        match k {
            Some((id, resim)) => {
                let cerceve = if i == 0 {
                    ALTIN
                } else {
                    Rgba([0x3A, 0x3C, 0x43, 255])
                };
                let kalin = if i == 0 { 5 } else { 3 };
                kare_ciz(&mut t, ox, oy, KARE, YARICAP, &|_, _| cerceve);
                let ic = KARE - kalin * 2;
                let r = YARICAP - kalin as f32;
                match resim {
                    Some(r0) => {
                        let rs = imageops::resize(r0, ic, ic, imageops::FilterType::Triangle);
                        kare_ciz(&mut t, ox + kalin, oy + kalin, ic, r, &|x, y| {
                            *rs.get_pixel(x, y)
                        });
                    }
                    None => {
                        let c = yedek_renk(id);
                        kare_ciz(&mut t, ox + kalin, oy + kalin, ic, r, &|_, _| c);
                    }
                }
            }
            None => {
                kare_ciz(&mut t, ox, oy, KARE, YARICAP, &|_, _| BOS_CERCEVE);
                kare_ciz(&mut t, ox + 2, oy + 2, KARE - 4, YARICAP - 2.0, &|_, _| {
                    BOS_ZEMIN
                });
                // Artı: iki yuvarlak uçlu çubuk.
                let (uz, kal) = (KARE as f32 * 0.36, 9.0f32);
                let m = KARE as f32 / 2.0;
                for y in 0..KARE {
                    for x in 0..KARE {
                        let (dx, dy) = ((x as f32 + 0.5 - m).abs(), (y as f32 + 0.5 - m).abs());
                        let cubuk = |a: f32, b: f32| {
                            let ux = (a - (uz / 2.0 - kal / 2.0)).max(0.0);
                            let d = (ux * ux + b * b).sqrt();
                            (kal / 2.0 - d + 0.5).clamp(0.0, 1.0)
                        };
                        let a = cubuk(dx, dy).max(cubuk(dy, dx));
                        if a > 0.0 {
                            let p = t.get_pixel_mut(ox + x, oy + y);
                            *p = karistir(*p, ARTI, a);
                        }
                    }
                }
            }
        }
    }
    if kapali {
        for p in t.pixels_mut() {
            let g = (p[0] as u32 * 30 + p[1] as u32 * 59 + p[2] as u32 * 11) / 100;
            let g = (g as f32 * 0.6) as u8;
            *p = Rgba([g, g, g, p[3]]);
        }
    }
    let mut v = Vec::new();
    let _ = image::DynamicImage::ImageRgba8(t)
        .write_to(&mut std::io::Cursor::new(&mut v), image::ImageFormat::Png);
    v
}

impl Bot {
    /// Kişinin profil resmi (önbellekten ya da Discord'dan).
    fn profil_resmi(&self, id: &str) -> Option<RgbaImage> {
        if let Some(r) = RESIMLER.lock().ok()?.as_ref().and_then(|m| m.get(id)) {
            return Some(r.clone());
        }
        let u = self.rest.iste("GET", &format!("/users/{id}"), None).ok()?;
        let adres = super::kayit::avatar(&u)?;
        let mut cevap = ureq::get(&adres).call().ok()?;
        let baytlar = cevap
            .body_mut()
            .with_config()
            .limit(4 << 20)
            .read_to_vec()
            .ok()?;
        let resim = image::load_from_memory(&baytlar).ok()?.to_rgba8();
        let mut m = RESIMLER.lock().ok()?;
        let m = m.get_or_insert_with(HashMap::new);
        if m.len() > 500 {
            m.clear();
        }
        m.insert(id.to_string(), resim.clone());
        Some(resim)
    }

    /// İlanın lobi resmi.
    pub(super) fn lobi_resmi(&self, i: &super::lfg::Ilan) -> Vec<u8> {
        let koltuklar: Vec<Koltuk> = i
            .koltuklar()
            .into_iter()
            .map(|k| k.map(|id| (id.clone(), self.profil_resmi(&id))))
            .collect();
        ciz(&koltuklar, i.kapandi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lobi_ciziliyor() {
        let kirmizi = RgbaImage::from_pixel(64, 64, Rgba([255, 0, 0, 255]));
        let png = ciz(
            &[
                Some(("a".into(), Some(kirmizi))),
                Some(("b".into(), None)),
                None,
                None,
            ],
            false,
        );
        let r = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(
            r.dimensions(),
            (KENAR * 2 + 4 * KARE + 3 * ARA, KENAR * 2 + KARE)
        );
        // Sahibin karesinin ortası profil resmi, köşesi saydam; boş koltuğun ortası artı.
        let orta = KENAR + KARE / 2;
        assert_eq!(*r.get_pixel(orta, orta), Rgba([255, 0, 0, 255]));
        assert_eq!(r.get_pixel(KENAR, KENAR)[3], 0);
        assert_eq!(
            *r.get_pixel(KENAR + 2 * (KARE + ARA) + KARE / 2, orta),
            ARTI
        );
        // 8 koltuk iki satıra iner.
        let png = ciz(&vec![None; 8], true);
        let r = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(r.height(), KENAR * 2 + 2 * KARE + ARA);
        if std::env::var("LOBI_ORNEK").is_ok() {
            let k = |c: [u8; 3]| Some(RgbaImage::from_pixel(8, 8, Rgba([c[0], c[1], c[2], 255])));
            let png = ciz(
                &[
                    Some(("a".into(), k([200, 120, 80]))),
                    Some(("b".into(), k([80, 140, 220]))),
                    Some(("c".into(), None)),
                    None,
                    None,
                ],
                false,
            );
            std::fs::write(std::env::var("LOBI_ORNEK").unwrap(), png).unwrap();
        }
    }
}
