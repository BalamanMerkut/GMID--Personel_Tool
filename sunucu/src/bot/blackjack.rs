// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! `/blackjack <bahis>`: krupiyeye karşı 21, Discord'da. Kurallar, kasa ve süren el uygulamadakiyle aynı
//! (`salon::El`): uygulamada başlanan el burada, buradaki orada bitirilebilir. Masa çuha olarak çizilir;
//! düğmelere yalnız oynayan basabilir.

use super::bakiye::binlik;
use super::cizim::{self, Yazi, ALTIN, BEYAZ, SOLUK};
use super::slot::{daire, renk, sekil};
use super::{kayit, lfg, Bot};
use crate::salon::{self, El, Hata, EN_AZ_BAHIS, EN_COK_BAHIS};
use image::RgbaImage;
use serde_json::{json, Value};

const DOSYA: &str = "blackjack.png";
const G: u32 = 840;
const Y: u32 = 530;
const KG: u32 = 104;
const KY: u32 = 146;
const DEGER: [&str; 13] = [
    "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
];

pub fn komut() -> Value {
    json!({
        "name": "blackjack",
        "type": 1,
        "description": "Krupiyeye karşı 21 (yalnız oyun altını)",
        "contexts": [0],
        "options": [{
            "type": 4, "name": "bahis", "description": "Kaç altın (10 ile 100.000 arası)",
            "required": true, "min_value": EN_AZ_BAHIS, "max_value": EN_COK_BAHIS,
        }],
    })
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hamle {
    Basla(i64),
    Kart,
    Dur,
    Ikiye,
}

/// Karttaki düğmeden (oynayan, hamle).
pub fn dugme(d: &Value) -> Option<(&str, Hamle)> {
    let (kim, h) = d["data"]["custom_id"]
        .as_str()?
        .strip_prefix("bj:")?
        .split_once(':')?;
    let h = match h {
        "kart" => Hamle::Kart,
        "dur" => Hamle::Dur,
        "ikiye" => Hamle::Ikiye,
        _ => Hamle::Basla(h.strip_prefix("yine:")?.parse().ok()?),
    };
    Some((kim, h))
}

/// Takım işareti: 0 ♠, 1 ♥, 2 ♦, 3 ♣ (yazı tipinde yok, çiziliyor).
fn takim(t: &mut RgbaImage, no: u8, k: (u32, u32, u32)) {
    let c = if no == 1 || no == 2 {
        0xC0392B
    } else {
        0x1C1E24
    };
    let sap = |u: f32, v: f32| {
        (60.0..=92.0).contains(&v) && (u - 50.0).abs() <= 3.0 + (v - 60.0).max(0.0) * 0.35
    };
    sekil(t, k, c, &|u, v| {
        let yan = (u - 50.0).abs();
        match no {
            0 => {
                daire(u, v, 30.0, 56.0, 20.0)
                    || daire(u, v, 70.0, 56.0, 20.0)
                    || ((8.0..=50.0).contains(&v) && yan <= (v - 8.0) * 0.84)
                    || ((50.0..=64.0).contains(&v) && yan <= 14.0)
                    || sap(u, v)
            }
            1 => {
                daire(u, v, 30.0, 34.0, 21.0)
                    || daire(u, v, 70.0, 34.0, 21.0)
                    || ((45.0..=92.0).contains(&v) && yan <= (92.0 - v) * 0.8)
                    || ((36.0..=45.0).contains(&v) && yan <= 14.0)
            }
            2 => yan / 34.0 + (v - 50.0).abs() / 44.0 <= 1.0,
            _ => {
                daire(u, v, 50.0, 28.0, 20.0)
                    || daire(u, v, 29.0, 58.0, 20.0)
                    || daire(u, v, 71.0, 58.0, 20.0)
                    || daire(u, v, 50.0, 50.0, 12.0)
                    || sap(u, v)
            }
        }
    });
}

/// Bir oyun kartı; `None` kapalı (altın çizgili sırt).
fn kart(t: &mut RgbaImage, k: Option<u8>, x: u32, y: u32) {
    let (ox, oy) = (x as i64, y as i64);
    let golge = image::Rgba([0, 0, 0, 90]);
    cizim::kutu_renk(t, ox + 3, oy + 5, KG, KY, 11.0, golge);
    let Some(k) = k else {
        cizim::kutu_renk(t, ox, oy, KG, KY, 11.0, renk(0xF0D58C));
        cizim::kutu(t, ox + 4, oy + 4, KG - 8, KY - 8, 8.0, &|px, py| {
            renk(if (px + py) / 9 % 2 == 0 {
                0x9A6F1E
            } else {
                0xB8892A
            })
        });
        return;
    };
    cizim::kutu_renk(t, ox, oy, KG, KY, 11.0, renk(0xBDB6A4));
    cizim::kutu_renk(t, ox + 1, oy + 1, KG - 2, KY - 2, 10.0, renk(0xF7F3E8));
    let (d, no) = (DEGER[k as usize % 13], k / 13);
    let c = renk(if no == 1 || no == 2 {
        0xC0392B
    } else {
        0x1C1E24
    });
    cizim::yaz_orta(t, d, x as f32 + 23.0, y as f32 + 36.0, Yazi::Kalin, 32.0, c);
    takim(t, no, (x + 12, y + 42, 22));
    takim(t, no, (x + 34, y + 72, 60));
}

/// Bir elin kartları, ortalı; çok kart olunca üst üste biner.
fn sira(t: &mut RgbaImage, kartlar: &[Option<u8>], y: u32) {
    let n = kartlar.len() as u32;
    let adim = match n {
        0 | 1 => 0,
        _ => (KG + 12).min((G - 140 - KG) / (n - 1)),
    };
    let bas = (G - KG - adim * n.saturating_sub(1)) / 2;
    for (i, k) in kartlar.iter().enumerate() {
        kart(t, *k, bas + adim * i as u32, y);
    }
}

fn sonuc_yazisi(el: &El) -> Option<(String, u32)> {
    let net = el.odeme - el.bahis;
    Some(match el.sonuc.as_deref()? {
        "blackjack" => (format!("BLACKJACK! +{} altın", binlik(net)), 0xE3C270),
        "kazandi" => (format!("Kazandınız · +{} altın", binlik(net)), 0x7FE0A0),
        "krupiye_batti" => (format!("Krupiye battı · +{} altın", binlik(net)), 0x7FE0A0),
        "berabere" => ("Berabere · bahsiniz geri döndü".into(), 0xF4EFE2),
        "batti" => (format!("Battınız · −{} altın", binlik(-net)), 0xFF9A8C),
        _ => (
            format!("Krupiye kazandı · −{} altın", binlik(-net)),
            0xFF9A8C,
        ),
    })
}

/// Masa: üstte krupiye, altta oynayan, ortada sonuç.
pub fn ciz(el: &El, ad: &str, altin: i64) -> Vec<u8> {
    let bitti = el.sonuc.is_some();
    let mut t = cizim::degrade(G, Y, [30, 24, 20], [16, 15, 18]);
    cizim::kutu_renk(&mut t, 16, 14, G - 32, Y - 66, 40.0, renk(0xB8892A));
    cizim::kutu_renk(&mut t, 19, 17, G - 38, Y - 72, 37.0, renk(0x5A3018));
    let (g, y) = (G - 60, Y - 94);
    cizim::kutu(&mut t, 30, 28, g, y, 28.0, &|px, py| {
        // Ortası aydınlık çuha.
        let (dx, dy) = (
            px as f32 / g as f32 * 2.0 - 1.0,
            py as f32 / y as f32 * 2.0 - 1.0,
        );
        let a = (1.0 - (dx * dx + dy * dy) * 0.5).clamp(0.0, 1.0);
        cizim::karistir(renk(0x0F3B2A), renk(0x25794F), a)
    });
    let orta = G as f32 / 2.0;
    let krupiye: Vec<Option<u8>> = el
        .kurpiyer
        .iter()
        .enumerate()
        .map(|(i, k)| (bitti || i == 0).then_some(*k))
        .collect();
    let kd = if bitti {
        salon::el_degeri(&el.kurpiyer)
    } else {
        salon::el_degeri(&el.kurpiyer[..1])
    };
    let ust = format!("Kâhya Rıfat · {kd}");
    cizim::yaz_golgeli(&mut t, &ust, orta, 60.0, Yazi::Yari, 21.0, BEYAZ);
    sira(&mut t, &krupiye, 72);
    let (yazi, c) = sonuc_yazisi(el).unwrap_or_else(|| ("Kart mı, dur mu?".into(), 0xF4EFE2));
    let gen = cizim::genislik(&yazi, Yazi::Kalin, 27.0) as u32 + 48;
    let koyu = image::Rgba([8, 20, 15, 190]);
    cizim::kutu_renk(&mut t, ((G - gen) / 2) as i64, 226, gen, 42, 21.0, koyu);
    cizim::yaz_orta(&mut t, &yazi, orta, 256.0, Yazi::Kalin, 27.0, renk(c));
    let oyuncu: Vec<Option<u8>> = el.oyuncu.iter().map(|k| Some(*k)).collect();
    sira(&mut t, &oyuncu, 276);
    let ad = cizim::sigdir(ad, Yazi::Yari, 21.0, 420.0);
    let alt = format!("{ad} · {}", salon::el_degeri(&el.oyuncu));
    cizim::yaz_golgeli(&mut t, &alt, orta, 450.0, Yazi::Yari, 21.0, ALTIN);
    let bilgi = format!("Bahis {} · Kasa {} altın", binlik(el.bahis), binlik(altin));
    cizim::yaz_orta(&mut t, &bilgi, orta, 503.0, Yazi::Yari, 20.0, SOLUK);
    cizim::png(t)
}

/// Kartın durumu: el, "Yeni el"in bahsi, kasa, el önceden sürüyor muydu.
struct Durum {
    el: El,
    bahis: i64,
    altin: i64,
    surdu: bool,
}

fn mesaj(kim: &str, ad: &str, resim: Option<String>, d: &Durum) -> Value {
    let dugme = |ad: &str, stil: u8, is: String, kapali: bool| {
        json!({
            "type": 2, "style": stil, "label": ad, "custom_id": format!("bj:{kim}:{is}"), "disabled": kapali,
        })
    };
    let dugmeler = if d.el.sonuc.is_some() {
        let ad = format!("Yeni el ({})", binlik(d.bahis));
        vec![dugme(
            &ad,
            1,
            format!("yine:{}", d.bahis),
            d.altin < d.bahis,
        )]
    } else {
        vec![
            dugme("Kart", 1, "kart".into(), false),
            dugme("Dur", 2, "dur".into(), false),
            dugme(
                "İkiye katla",
                2,
                "ikiye".into(),
                d.el.oyuncu.len() != 2 || d.altin < d.el.bahis,
            ),
        ]
    };
    let not = if d.surdu {
        "Süren eliniz vardı, önce o bitiyor · Gerçek para yok"
    } else {
        "Krupiye 17'de durur · Blackjack 3:2 öder · Gerçek para yok"
    };
    kayit::yazar(
        json!({
            "embeds": [{
                "color": super::oda::RENK,
                "image": { "url": format!("attachment://{DOSYA}") },
                "footer": { "text": not },
            }],
            "attachments": [{ "id": 0, "filename": DOSYA }],
            "allowed_mentions": { "parse": [] },
            "components": [{ "type": 1, "components": dugmeler }],
        }),
        ad,
        resim,
    )
}

impl Bot {
    /// `/blackjack` (yeni kart) ya da düğmeler (kart yerinde yenilenir).
    pub(super) fn blackjack(&self, d: &Value) {
        let u = &d["member"]["user"];
        let (Some(id), Some(token), Some(kim)) =
            (d["id"].as_str(), d["token"].as_str(), u["id"].as_str())
        else {
            return;
        };
        let basilan = dugme(d);
        let hamle = match basilan {
            Some((_, h)) => h,
            None => Hamle::Basla(d["data"]["options"][0]["value"].as_i64().unwrap_or(0)),
        };
        let yol = format!("/interactions/{id}/{token}/callback");
        let sonuc = if basilan.is_some_and(|(sahip, _)| sahip != kim) {
            Err(
                "Bu masada başkası oynuyor, efendim. Kendi masanız için `/blackjack` yazın."
                    .to_string(),
            )
        } else {
            self.blackjack_oyna(kim, hamle)
        };
        let gonderim = match sonuc {
            Ok(durum) => {
                let ad = u["global_name"]
                    .as_str()
                    .or(u["username"].as_str())
                    .unwrap_or("Üye");
                let tur = if basilan.is_some() { 7 } else { 4 };
                let govde =
                    json!({ "type": tur, "data": mesaj(kim, ad, kayit::avatar(u), &durum) });
                let png = ciz(&durum.el, ad, durum.altin);
                self.rest.iste_dosya("POST", &yol, &govde, DOSYA, &png)
            }
            Err(neden) => self.rest.iste("POST", &yol, Some(&lfg::gizli(&neden))),
        };
        if let Err(e) = gonderim {
            eprintln!("[bot] Blackjack kartı gönderilemedi: {e}");
        }
    }

    fn blackjack_oyna(&self, kim: &str, hamle: Hamle) -> Result<Durum, String> {
        let db = self.s.db();
        // Uzaklaştırılan yeni el açamaz; bahsi yatmış eli bitirebilir.
        if matches!(hamle, Hamle::Basla(_))
            && db.yasak(kim, crate::db::simdi()).is_ok_and(|y| y.is_some())
        {
            return Err(
                "Altın Salonu'ndan uzaklaştırıldınız, efendim; şimdilik oynayamazsınız.".into(),
            );
        }
        let kapali = || {
            "Kasanız henüz açılmadı, efendim. GMID Tool'da bir kez Discord ile giriş yapmanız yeterli.".to_string()
        };
        let suren = db.el(kim).map_err(|_| kapali())?;
        let surdu = suren.is_some() && matches!(hamle, Hamle::Basla(_));
        let sonuc = match (hamle, suren) {
            (Hamle::Basla(_), Some(el)) => Ok(el),
            (Hamle::Basla(b), None) => db.blackjack(kim, "basla", b, salon::karisik_deste()),
            (Hamle::Kart, _) => db.blackjack(kim, "kart", 0, vec![]),
            (Hamle::Dur, _) => db.blackjack(kim, "dur", 0, vec![]),
            (Hamle::Ikiye, _) => db.blackjack(kim, "ikiye", 0, vec![]),
        };
        match sonuc {
            Ok(el) => Ok(Durum {
                bahis: if hamle == Hamle::Ikiye {
                    el.bahis / 2
                } else {
                    el.bahis
                },
                altin: db.altin(kim).unwrap_or(0),
                surdu,
                el,
            }),
            Err(Hata::Yetersiz) => {
                Err("Kasanızda bu kadar altın yok, efendim. `/bakiye` ile bakabilirsiniz.".into())
            }
            Err(Hata::Gecersiz("Süren el yok")) => {
                Err("Bu el bitmiş, efendim. `/blackjack` ile yenisini açabilirsiniz.".into())
            }
            Err(Hata::Gecersiz(m)) => Err(m.into()),
            Err(_) => Err(kapali()),
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn el(oyuncu: Vec<u8>, kurpiyer: Vec<u8>, sonuc: Option<&str>, odeme: i64) -> El {
        El {
            deste: vec![],
            oyuncu,
            kurpiyer,
            bahis: 100,
            sonuc: sonuc.map(Into::into),
            odeme,
        }
    }

    fn durum(el: El, altin: i64) -> Durum {
        Durum {
            el,
            bahis: 100,
            altin,
            surdu: false,
        }
    }

    #[test]
    fn dugmeler() {
        let d = |c: &str| json!({ "data": { "custom_id": c } });
        assert_eq!(dugme(&d("bj:42:kart")), Some(("42", Hamle::Kart)));
        assert_eq!(dugme(&d("bj:42:yine:250")), Some(("42", Hamle::Basla(250))));
        assert_eq!(dugme(&d("bj:42:sil")), None);
        assert_eq!(dugme(&d("slot:42:250")), None);
        let b = |d: &Durum| mesaj("42", "Ali", None, d)["components"][0]["components"].clone();
        let suren = b(&durum(el(vec![9, 5], vec![8, 22], None, 0), 50));
        assert_eq!(suren[0]["custom_id"], "bj:42:kart");
        // Kasada ek bahis yoksa ikiye katlanamaz.
        assert_eq!(suren[2]["disabled"], true);
        let biten = b(&durum(
            el(vec![9, 10], vec![8, 22], Some("kazandi"), 200),
            500,
        ));
        assert_eq!(biten[0]["custom_id"], "bj:42:yine:100");
    }

    #[test]
    fn masa_cizilir() {
        let ornekler = [
            el(vec![9, 18], vec![26, 44], None, 0),
            el(vec![0, 25], vec![34, 44], Some("blackjack"), 250),
            el(
                vec![1, 14, 27, 40, 2, 15, 28],
                vec![8, 22, 50],
                Some("batti"),
                0,
            ),
        ];
        for (n, e) in ornekler.iter().enumerate() {
            let png = ciz(e, "Emirhan", 12_450);
            assert!(image::load_from_memory(&png).is_ok());
            if let Some(k) = std::env::var_os("GMID_SLOT_ORNEK") {
                let _ = std::fs::write(std::path::Path::new(&k).join(format!("bj{n}.png")), png);
            }
        }
    }
}
