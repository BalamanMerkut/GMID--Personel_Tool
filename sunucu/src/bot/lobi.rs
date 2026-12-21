// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! LFG lobi resmi: üstte oyun adı ve doluluk, altında koltuklar. Dolu koltukta kişinin profil resmi ve adı
//! (ilan sahibi altın çerçeve ve altın ad), boş koltukta gri zemin üstünde **+** ve "Boş". İlan kapanınca
//! resim soluklaşır. Profil resimleri ve adlar Discord'dan alınır, bellekte tutulur.

use super::cizim::{self, Yazi, ALTIN, BEYAZ, SOLUK};
use super::Bot;
use image::{Rgba, RgbaImage};
use std::collections::HashMap;
use std::sync::Mutex;

/// Koltuk (kare) boyu, aralık ve kenar boşluğu (px).
const KARE: u32 = 112;
const ARA: u32 = 18;
const KENAR: u32 = 22;
const BASLIK: u32 = 64;
const AD: u32 = 30;
const SUTUN: usize = 6;
const YARICAP: f32 = 22.0;

const BOS_ZEMIN: Rgba<u8> = Rgba([0x26, 0x28, 0x2D, 255]);
const BOS_CERCEVE: Rgba<u8> = Rgba([0x48, 0x4B, 0x53, 255]);
const ARTI: Rgba<u8> = Rgba([0x80, 0x84, 0x8E, 255]);

/// Kimlik → (ad, profil resmi).
type Kisiler = HashMap<String, (String, Option<RgbaImage>)>;
static KISILER: Mutex<Option<Kisiler>> = Mutex::new(None);

/// Kimlikten sabit bir renk (profil resmi yoksa).
fn yedek_renk(id: &str) -> Rgba<u8> {
    const R: [[u8; 3]; 6] = [
        [0x58, 0x65, 0xF2],
        [0x3B, 0xA5, 0x5D],
        [0xED, 0x42, 0x45],
        [0xC9, 0xA2, 0x2E],
        [0xEB, 0x45, 0x9E],
        [0x7A, 0x88, 0x96],
    ];
    let n = id
        .bytes()
        .fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize));
    let c = R[n % R.len()];
    Rgba([c[0], c[1], c[2], 255])
}

/// Dolu koltuk: kimlik, ad, profil resmi.
pub struct Kisi {
    pub id: String,
    pub ad: String,
    pub resim: Option<RgbaImage>,
}

fn arti(t: &mut RgbaImage, ox: u32, oy: u32) {
    let (uz, kal) = (KARE as f32 * 0.34, 9.0f32);
    let m = KARE as f32 / 2.0;
    for y in 0..KARE {
        for x in 0..KARE {
            let (dx, dy) = ((x as f32 + 0.5 - m).abs(), (y as f32 + 0.5 - m).abs());
            let cubuk = |a: f32, b: f32| {
                let ux = (a - (uz / 2.0 - kal / 2.0)).max(0.0);
                (kal / 2.0 - (ux * ux + b * b).sqrt() + 0.5).clamp(0.0, 1.0)
            };
            let a = cubuk(dx, dy).max(cubuk(dy, dx));
            if a > 0.0 {
                let p = t.get_pixel_mut(ox + x, oy + y);
                *p = cizim::karistir(*p, ARTI, a);
            }
        }
    }
}

/// Lobi resmi (PNG). İlk koltuk ilan sahibi; `None` boş koltuk.
pub fn ciz(oyun: &str, durum: &str, koltuklar: &[Option<Kisi>], kapali: bool) -> Vec<u8> {
    let n = koltuklar.len().max(1);
    let sutun = n.clamp(3, SUTUN) as u32;
    let satir = n.div_ceil(SUTUN) as u32;
    let gen = KENAR * 2 + sutun * KARE + (sutun - 1) * ARA;
    let yuk = BASLIK + KENAR + satir * (KARE + AD) + (satir - 1) * ARA + 6;
    // Zemin: koyu, hafif sıcak degrade; üstte altın ince çizgi.
    let mut t = RgbaImage::from_pixel(gen, yuk, Rgba([0, 0, 0, 0]));
    let zemin = cizim::degrade(gen, yuk, [0x24, 0x22, 0x20], [0x18, 0x19, 0x1C]);
    cizim::kutu(&mut t, 0, 0, gen, yuk, 26.0, &|x, y| *zemin.get_pixel(x, y));
    cizim::kutu_renk(
        &mut t,
        24,
        0,
        gen - 48,
        3,
        1.5,
        Rgba([0xE3, 0xC2, 0x70, 200]),
    );
    // Başlık: oyun adı (altın) ve sağda doluluk.
    let sag = cizim::genislik(durum, Yazi::Yari, 22.0);
    let oyun = cizim::sigdir(
        oyun,
        Yazi::Kalin,
        30.0,
        gen as f32 - KENAR as f32 * 2.0 - sag - 24.0,
    );
    cizim::yaz(&mut t, &oyun, KENAR as f32, 46.0, Yazi::Kalin, 30.0, ALTIN);
    cizim::yaz(
        &mut t,
        durum,
        gen as f32 - KENAR as f32 - sag,
        45.0,
        Yazi::Yari,
        22.0,
        BEYAZ,
    );
    for (i, k) in koltuklar.iter().enumerate() {
        let ox = KENAR + (i as u32 % sutun) * (KARE + ARA);
        let oy = BASLIK + KENAR + (i as u32 / sutun) * (KARE + AD + ARA);
        let orta = ox as f32 + KARE as f32 / 2.0;
        let ad_taban = (oy + KARE + 24) as f32;
        match k {
            Some(kisi) => {
                let (cerceve, kalin) = if i == 0 {
                    (ALTIN, 5)
                } else {
                    (Rgba([0x3A, 0x3C, 0x43, 255]), 3)
                };
                cizim::kutu_renk(&mut t, ox as i64, oy as i64, KARE, KARE, YARICAP, cerceve);
                let ic = KARE - kalin * 2;
                let r = YARICAP - kalin as f32;
                match &kisi.resim {
                    Some(res) => cizim::yapistir_yuvarlak(
                        &mut t,
                        res,
                        (ox + kalin) as i64,
                        (oy + kalin) as i64,
                        ic,
                        r,
                    ),
                    None => {
                        let c = yedek_renk(&kisi.id);
                        cizim::kutu_renk(
                            &mut t,
                            (ox + kalin) as i64,
                            (oy + kalin) as i64,
                            ic,
                            ic,
                            r,
                            c,
                        );
                        let harf: String = kisi
                            .ad
                            .chars()
                            .next()
                            .unwrap_or('?')
                            .to_uppercase()
                            .collect();
                        cizim::yaz_orta(
                            &mut t,
                            &harf,
                            orta,
                            (oy + KARE / 2 + 18) as f32,
                            Yazi::Kalin,
                            50.0,
                            BEYAZ,
                        );
                    }
                }
                let ad = cizim::sigdir(&kisi.ad, Yazi::Yari, 16.0, (KARE + ARA - 6) as f32);
                cizim::yaz_orta(
                    &mut t,
                    &ad,
                    orta,
                    ad_taban,
                    Yazi::Yari,
                    16.0,
                    if i == 0 { ALTIN } else { BEYAZ },
                );
            }
            None => {
                cizim::kutu_renk(
                    &mut t,
                    ox as i64,
                    oy as i64,
                    KARE,
                    KARE,
                    YARICAP,
                    BOS_CERCEVE,
                );
                cizim::kutu_renk(
                    &mut t,
                    ox as i64 + 2,
                    oy as i64 + 2,
                    KARE - 4,
                    KARE - 4,
                    YARICAP - 2.0,
                    BOS_ZEMIN,
                );
                arti(&mut t, ox, oy);
                cizim::yaz_orta(&mut t, "Boş", orta, ad_taban, Yazi::Yari, 16.0, SOLUK);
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
    cizim::png(t)
}

impl Bot {
    /// Kişinin adı ve profil resmi (önbellekten ya da Discord'dan).
    fn kisi(&self, id: &str) -> (String, Option<RgbaImage>) {
        if let Some(k) = KISILER
            .lock()
            .ok()
            .and_then(|m| m.as_ref().and_then(|m| m.get(id).cloned()))
        {
            return k;
        }
        let u = self
            .rest
            .iste("GET", &format!("/users/{id}"), None)
            .unwrap_or_default();
        let ad = u["global_name"]
            .as_str()
            .or(u["username"].as_str())
            .unwrap_or("Üye")
            .to_string();
        let resim = super::kayit::avatar(&u).and_then(|a| cizim::resim_indir(&a));
        let k = (ad, resim);
        if let Ok(mut m) = KISILER.lock() {
            let m = m.get_or_insert_with(HashMap::new);
            if m.len() > 500 {
                m.clear();
            }
            m.insert(id.to_string(), k.clone());
        }
        k
    }

    /// İlanın lobi resmi.
    pub(super) fn lobi_resmi(&self, i: &super::lfg::Ilan) -> Vec<u8> {
        let koltuklar: Vec<Option<Kisi>> = i
            .koltuklar()
            .into_iter()
            .enumerate()
            .map(|(n, k)| {
                k.map(|id| {
                    let (ad, resim) = self.kisi(&id);
                    let ad = if n == 0 { i.sahip_ad.clone() } else { ad };
                    Kisi { id, ad, resim }
                })
            })
            .collect();
        let dolu = koltuklar.iter().filter(|k| k.is_some()).count();
        let durum = if i.kapandi {
            "Kapandı".to_string()
        } else {
            match i.kapasite {
                Some(k) => format!("{dolu} / {}", k + 1),
                None => format!("{dolu} kişi"),
            }
        };
        ciz(&i.oyun, &durum, &koltuklar, i.kapandi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lobi_ciziliyor() {
        let k = |id: &str, ad: &str, c: Option<[u8; 3]>| {
            Some(Kisi {
                id: id.into(),
                ad: ad.into(),
                resim: c.map(|c| RgbaImage::from_pixel(64, 64, Rgba([c[0], c[1], c[2], 255]))),
            })
        };
        let png = ciz(
            "Counter-Strike 2",
            "3 / 5",
            &[
                k("a", "Merkut", Some([200, 120, 80])),
                k("b", "Ayşe", Some([80, 140, 220])),
                k("c", "Çağrı", None),
                None,
                None,
            ],
            false,
        );
        let r = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(r.width(), KENAR * 2 + 5 * KARE + 4 * ARA);
        let orta = (KENAR + KARE / 2, BASLIK + KENAR + KARE / 2);
        assert_eq!(*r.get_pixel(orta.0, orta.1), Rgba([200, 120, 80, 255]));
        assert_eq!(r.get_pixel(0, 0)[3], 0);
        let png = ciz(
            "X",
            "Kapandı",
            &(0..8).map(|_| None).collect::<Vec<_>>(),
            true,
        );
        let r = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(r.height(), BASLIK + KENAR + 2 * (KARE + AD) + ARA + 6);
        if let Ok(yol) = std::env::var("LOBI_ORNEK") {
            let png = ciz(
                "Counter-Strike 2",
                "3 / 5",
                &[
                    k("a", "Merkut", Some([200, 120, 80])),
                    k("b", "Ayşe", Some([80, 140, 220])),
                    k("c", "Çağrı", None),
                    None,
                    None,
                ],
                false,
            );
            std::fs::write(yol, png).unwrap();
        }
    }
}
