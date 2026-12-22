// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! `/slot <bahis>`: Malikâne Slotu Discord'da. Oran ve ödeme uygulamadakiyle aynı (`salon::SLOT`), altın aynı
//! kasadan düşer. Kart ahşap bir makine olarak çizilir; "Yine çevir" düğmesine yalnız çeviren basabilir.

use super::bakiye::binlik;
use super::cizim::{self, Yazi, ALTIN, BEYAZ, SOLUK};
use super::{kayit, lfg, Bot};
use crate::salon::{self, Hata, EN_AZ_BAHIS, EN_COK_BAHIS, SLOT};
use image::{Rgba, RgbaImage};
use serde_json::{json, Value};

const DOSYA: &str = "slot.png";
const G: u32 = 840;
const Y: u32 = 430;
const AD: [&str; 6] = ["Kale", "Taç", "Şömine", "Şarap", "Zar", "Kart"];

pub fn komut() -> Value {
    json!({
        "name": "slot",
        "type": 1,
        "description": "Malikâne Slotu: üç makarayı çevir (yalnız oyun altını)",
        "contexts": [0],
        "options": [{
            "type": 4, "name": "bahis", "description": "Kaç altın (10 ile 100.000 arası)",
            "required": true, "min_value": EN_AZ_BAHIS, "max_value": EN_COK_BAHIS,
        }],
    })
}

/// "Yine çevir" düğmesinden (çeviren, bahis).
pub fn yine(d: &Value) -> Option<(&str, i64)> {
    let (kim, bahis) = d["data"]["custom_id"]
        .as_str()?
        .strip_prefix("slot:")?
        .split_once(':')?;
    Some((kim, bahis.parse().ok()?))
}

pub(super) fn renk(h: u32) -> Rgba<u8> {
    Rgba([(h >> 16) as u8, (h >> 8) as u8, h as u8, 255])
}

/// (x, y) köşesindeki `boy`luk karede, 0–100 birimlik koordinatlarla şekil (kenarlar yumuşak).
pub(super) fn sekil(t: &mut RgbaImage, k: (u32, u32, u32), c: u32, ic: &dyn Fn(f32, f32) -> bool) {
    let (x, y, boy) = k;
    let o = 100.0 / boy as f32;
    for py in 0..boy {
        for px in 0..boy {
            let n = (0..9)
                .filter(|i| {
                    let (dx, dy) = ((i % 3) as f32 / 3.0 + 0.17, (i / 3) as f32 / 3.0 + 0.17);
                    ic((px as f32 + dx) * o, (py as f32 + dy) * o)
                })
                .count();
            if n > 0 {
                let p = t.get_pixel_mut(x + px, y + py);
                *p = cizim::karistir(*p, renk(c), n as f32 / 9.0);
            }
        }
    }
}

fn dik(u: f32, v: f32, k: [f32; 4]) -> bool {
    u >= k[0] && u <= k[2] && v >= k[1] && v <= k[3]
}

pub(super) fn daire(u: f32, v: f32, x: f32, y: f32, r: f32) -> bool {
    (u - x).powi(2) + (v - y).powi(2) <= r * r
}

/// Köşeleri yuvarlak dikdörtgen.
pub(super) fn yuvarlak(u: f32, v: f32, k: [f32; 4], r: f32) -> bool {
    let dx = (k[0] + r - u).max(u - k[2] + r).max(0.0);
    let dy = (k[1] + r - v).max(v - k[3] + r).max(0.0);
    dx * dx + dy * dy <= r * r
}

/// Alev: altta yuvarlak, üstte sivri.
fn alev(u: f32, v: f32, x: f32, ust: f32, alt: f32, gen: f32) -> bool {
    let h = (v - ust) / (alt - ust);
    (0.0..=1.0).contains(&h)
        && (u - x - 3.0 * (h * 6.0).sin()).abs() <= gen * (h.powf(1.3) * (1.0 - h).sqrt()) * 2.0
}

pub(super) fn sembol(t: &mut RgbaImage, no: u32, k: (u32, u32, u32)) {
    match no {
        0 => {
            sekil(t, k, 0xE3C270, &|u, v| {
                dik(u, v, [12.0, 42.0, 88.0, 88.0])
                    || ((32.0..=42.0).contains(&v)
                        && dik(u % 20.0, v, [0.0, 32.0, 12.0, 42.0])
                        && (12.0..=88.0).contains(&u))
                    || dik(u, v, [34.0, 22.0, 66.0, 60.0])
                    || ((12.0..=22.0).contains(&v)
                        && ((34.0..=42.0).contains(&u)
                            || (46.0..=54.0).contains(&u)
                            || (58.0..=66.0).contains(&u)))
            });
            sekil(t, k, 0x4A2C14, &|u, v| {
                dik(u, v, [41.0, 68.0, 59.0, 88.0]) || daire(u, v, 50.0, 68.0, 9.0)
            });
            sekil(t, k, 0x7A5A1E, &|u, v| {
                dik(u, v, [20.0, 54.0, 27.0, 66.0])
                    || dik(u, v, [73.0, 54.0, 80.0, 66.0])
                    || dik(u, v, [46.0, 32.0, 54.0, 44.0])
            });
        }
        1 => {
            sekil(t, k, 0xF2CE62, &|u, v| {
                // Üç sivri uç: kenarlar ve orta.
                let ust = [10.0f32, 50.0, 90.0]
                    .iter()
                    .map(|x| 26.0 + (u - x).abs() * 1.7)
                    .fold(f32::MAX, f32::min);
                (12.0..=88.0).contains(&u) && v >= ust && v <= 72.0
            });
            sekil(t, k, 0xC9952F, &|u, v| {
                yuvarlak(u, v, [12.0, 70.0, 88.0, 84.0], 4.0)
            });
            sekil(t, k, 0xD8433F, &|u, v| {
                daire(u, v, 50.0, 77.0, 4.5) || daire(u, v, 50.0, 23.0, 6.0)
            });
            sekil(t, k, 0x3F8FD8, &|u, v| {
                daire(u, v, 28.0, 77.0, 4.0)
                    || daire(u, v, 72.0, 77.0, 4.0)
                    || daire(u, v, 14.0, 24.0, 5.0)
                    || daire(u, v, 86.0, 24.0, 5.0)
            });
        }
        2 => {
            sekil(t, k, 0x8A5228, &|u, v| {
                yuvarlak(u, v, [16.0, 80.0, 84.0, 91.0], 5.5)
            });
            sekil(t, k, 0xF0602A, &|u, v| alev(u, v, 50.0, 6.0, 86.0, 38.0));
            sekil(t, k, 0xFFA63C, &|u, v| alev(u, v, 50.0, 30.0, 86.0, 27.0));
            sekil(t, k, 0xFFE9A0, &|u, v| alev(u, v, 50.0, 52.0, 86.0, 16.0));
        }
        3 => {
            // Kadeh: cam, şarap, sap ve taban.
            let kadeh = |u: f32, v: f32, r: f32| {
                ((u - 50.0) / r).powi(2) + ((v - 30.0) / (r * 1.25)).powi(2) <= 1.0
            };
            sekil(t, k, 0xDCE3EA, &|u, v| {
                (v >= 12.0 && kadeh(u, v, 27.0))
                    || dik(u, v, [47.0, 60.0, 53.0, 86.0])
                    || yuvarlak(u, v, [30.0, 84.0, 70.0, 91.0], 3.5)
            });
            sekil(t, k, 0x59606C, &|u, v| v >= 12.0 && kadeh(u, v, 23.5));
            sekil(t, k, 0xA8213F, &|u, v| v >= 28.0 && kadeh(u, v, 23.5));
            sekil(t, k, 0xE0788C, &|u, v| dik(u, v, [34.0, 32.0, 37.5, 45.0]));
        }
        4 => {
            sekil(t, k, 0xF4EFE2, &|u, v| {
                yuvarlak(u, v, [16.0, 16.0, 84.0, 84.0], 13.0)
            });
            sekil(t, k, 0xB3302E, &|u, v| {
                [
                    (33.0, 33.0),
                    (67.0, 33.0),
                    (50.0, 50.0),
                    (33.0, 67.0),
                    (67.0, 67.0),
                ]
                .iter()
                .any(|(x, y)| daire(u, v, *x, *y, 7.0))
            });
        }
        _ => {
            sekil(t, k, 0xF7F3E8, &|u, v| {
                yuvarlak(u, v, [22.0, 8.0, 78.0, 92.0], 7.0)
            });
            // Maça: ters kalp ve sap.
            sekil(t, k, 0x1C1E24, &|u, v| {
                let yan = (u - 50.0).abs();
                daire(u, v, 40.0, 55.0, 11.0)
                    || daire(u, v, 60.0, 55.0, 11.0)
                    || ((28.0..=52.0).contains(&v) && yan <= (v - 28.0) * 0.85)
                    || ((55.0..=74.0).contains(&v) && yan <= 2.0 + (v - 55.0) * 0.35)
            });
        }
    }
}

/// Makine: ışıklı ahşap kasa, fildişi makaralar, altta sonuç.
pub fn ciz(makara: [u32; 3], bahis: i64, odeme: i64, altin: i64) -> Vec<u8> {
    let mut t = cizim::degrade(G, Y, [30, 24, 20], [16, 15, 18]);
    cizim::kutu_renk(&mut t, 24, 20, G - 48, 300, 28.0, renk(0xB8892A));
    cizim::kutu_renk(&mut t, 28, 24, G - 56, 292, 25.0, renk(0x5A3018));
    cizim::kutu_renk(&mut t, 48, 78, G - 96, 220, 18.0, renk(0x120D0B));
    cizim::yaz_orta(
        &mut t,
        "MALİKÂNE SLOTU",
        G as f32 / 2.0,
        62.0,
        Yazi::Kalin,
        27.0,
        ALTIN,
    );
    for i in 0..9 {
        for x in [60 + i * 22, G as i64 - 72 - i * 22] {
            let c = if odeme > 0 || i % 2 == 0 {
                0xFFE3A0
            } else {
                0x7A5A2A
            };
            cizim::kutu_renk(&mut t, x, 45, 11, 11, 5.5, renk(c));
        }
    }
    let gen = (G - 96 - 4 * 14) / 3;
    for (i, no) in makara.into_iter().enumerate() {
        let x = 48 + 14 + i as u32 * (gen + 14);
        // Kazandıran makaralar altın çerçeveli.
        let es = makara.iter().filter(|m| **m == no).count() > 1;
        if es {
            cizim::kutu_renk(&mut t, x as i64 - 4, 88, gen + 8, 200, 16.0, renk(0xF2CE62));
        }
        cizim::kutu_renk(&mut t, x as i64, 92, gen, 192, 13.0, renk(0x34363E));
        cizim::kutu_renk(&mut t, x as i64, 124, gen, 128, 0.0, renk(0x3F424C));
        sembol(&mut t, no, (x + (gen - 140) / 2, 118, 140));
    }
    let orta = G as f32 / 2.0;
    let (yazi, c) = if odeme > 0 {
        let uclu = makara[0] == makara[1] && makara[1] == makara[2];
        let ne = if uclu {
            format!(
                "ÜÇLÜ {}",
                AD[makara[0] as usize].replace('i', "İ").to_uppercase()
            )
        } else {
            "İKİLİ".into()
        };
        (format!("{ne} · +{} altın", binlik(odeme)), ALTIN)
    } else {
        ("Bu sefer olmadı".to_string(), BEYAZ)
    };
    cizim::yaz_orta(&mut t, &yazi, orta, 368.0, Yazi::Kalin, 32.0, c);
    let alt = format!("Bahis {} · Kasa {} altın", binlik(bahis), binlik(altin));
    cizim::yaz_orta(&mut t, &alt, orta, 404.0, Yazi::Yari, 20.0, SOLUK);
    cizim::png(t)
}

fn mesaj(kim: &str, ad: &str, resim: Option<String>, bahis: i64) -> Value {
    let oranlar: Vec<String> = AD
        .iter()
        .zip(SLOT)
        .map(|(a, (_, k))| format!("{a} {k}×"))
        .collect();
    kayit::yazar(
        json!({
            "embeds": [{
                "color": super::oda::RENK,
                "image": { "url": format!("attachment://{DOSYA}") },
                "footer": { "text": format!("Üçlü: {} · İkili 1,5× · Gerçek para yok", oranlar.join(", ")) },
            }],
            "attachments": [{ "id": 0, "filename": DOSYA }],
            "allowed_mentions": { "parse": [] },
            "components": [{ "type": 1, "components": [{
                "type": 2, "style": 1, "label": format!("Yine çevir ({})", binlik(bahis)),
                "emoji": { "name": "🎰" }, "custom_id": format!("slot:{kim}:{bahis}"),
            }] }],
        }),
        ad,
        resim,
    )
}

impl Bot {
    /// `/slot` (yeni kart) ya da "Yine çevir" (kart yerinde yenilenir).
    pub(super) fn slot(&self, d: &Value) {
        let u = &d["member"]["user"];
        let (Some(id), Some(token), Some(kim)) =
            (d["id"].as_str(), d["token"].as_str(), u["id"].as_str())
        else {
            return;
        };
        let dugme = yine(d);
        let bahis = match dugme {
            Some((_, b)) => b,
            None => d["data"]["options"][0]["value"].as_i64().unwrap_or(0),
        };
        let yol = format!("/interactions/{id}/{token}/callback");
        let sonuc = if dugme.is_some_and(|(sahip, _)| sahip != kim) {
            Err("Bu makinede başkası oynuyor, efendim. Kendi makineniz için `/slot` yazın.".into())
        } else {
            self.slot_oyna(kim, bahis)
        };
        let gonderim = match sonuc {
            Ok((makara, odeme, altin)) => {
                let ad = u["global_name"]
                    .as_str()
                    .or(u["username"].as_str())
                    .unwrap_or("Üye");
                let tur = if dugme.is_some() { 7 } else { 4 };
                let govde = json!({ "type": tur, "data": mesaj(kim, ad, kayit::avatar(u), bahis) });
                let png = ciz(makara, bahis, odeme, altin);
                self.rest.iste_dosya("POST", &yol, &govde, DOSYA, &png)
            }
            Err(neden) => self.rest.iste("POST", &yol, Some(&lfg::gizli(&neden))),
        };
        if let Err(e) = gonderim {
            eprintln!("[bot] Slot kartı gönderilemedi: {e}");
        }
    }

    fn slot_oyna(&self, kim: &str, bahis: i64) -> Result<([u32; 3], i64, i64), String> {
        let db = self.s.db();
        if db.yasak(kim, crate::db::simdi()).is_ok_and(|y| y.is_some()) {
            return Err(
                "Altın Salonu'ndan uzaklaştırıldınız, efendim; şimdilik oynayamazsınız.".into(),
            );
        }
        let makara = salon::slot_cevir();
        match db.slot(kim, bahis, makara) {
            Ok((odeme, altin)) => Ok((makara, odeme, altin)),
            Err(Hata::Yetersiz) => Err(format!(
                "Kasanızda {} altın yok, efendim. `/bakiye` ile bakabilirsiniz.",
                binlik(bahis)
            )),
            Err(Hata::Gecersiz(m)) => Err(m.into()),
            Err(_) => Err("Kasanız henüz açılmadı, efendim. GMID Tool'da bir kez Discord ile giriş yapmanız yeterli.".into()),
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn dugme_ve_mesaj() {
        let d = json!({ "data": { "custom_id": "slot:42:250" } });
        assert_eq!(yine(&d), Some(("42", 250)));
        assert_eq!(yine(&json!({ "data": { "custom_id": "slot:42" } })), None);
        let v = mesaj("42", "Ali", None, 2_500);
        let b = &v["components"][0]["components"][0];
        assert_eq!(b["custom_id"], "slot:42:2500");
        assert_eq!(b["label"], "Yine çevir (2.500)");
    }

    #[test]
    fn kart_cizilir() {
        for (n, m) in [[0, 1, 2], [3, 4, 5], [2, 2, 2]].into_iter().enumerate() {
            let png = ciz(m, 100, salon::slot_odemesi(100, m), 12_450);
            assert!(image::load_from_memory(&png).is_ok());
            if let Some(k) = std::env::var_os("GMID_SLOT_ORNEK") {
                let _ = std::fs::write(std::path::Path::new(&k).join(format!("slot{n}.png")), png);
            }
        }
    }
}
