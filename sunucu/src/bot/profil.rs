// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! `/profil [kişi]`: GMID Tool profilinin Discord'daki kartı: seviye, tanıtım, rozetler, oynama saati, puanlar,
//! altın, malikâne görkemi, kupalar ve kapak vitrini. Yalnız kişinin uygulamada paylaşmayı seçtiği bilgiler
//! (`/api/profil` ile aynı kaynak) görünür; arka plan kendi kapak resmi ya da en sevdiği oyunun kapağıdır.

use super::bakiye::binlik;
use super::cizim::{self, Yazi, BEYAZ, SOLUK};
use super::{kayit, Bot};
use crate::basarim;
use crate::sosyal::Profil;
use image::{imageops, Rgba, RgbaImage};
use serde_json::{json, Value};

const DOSYA: &str = "profil.png";
const G: u32 = 960;
const Y: u32 = 560;
const VITRIN: usize = 7;

pub fn komut() -> Value {
    json!({
        "name": "profil",
        "type": 1,
        "description": "GMID Tool profil kartın (ya da başkasınınki): oyunlar, puanlar, altın, kupalar",
        "contexts": [0],
        "options": [{ "type": 6, "name": "kişi", "description": "Kimin profili", "required": false }],
    })
}

/// Vitrindeki bir kapak.
#[derive(Clone, Debug, PartialEq)]
pub struct Kapak {
    ad: String,
    adres: Option<String>,
    puan: Option<f64>,
}

/// Uygulamadaki malikâne seviyesiyle aynı hesap (`Profile.svelte`).
fn seviye(p: &Profil) -> i64 {
    let dk: i64 = p.oyunlar.iter().map(|o| o.dakika).sum();
    let n = p.puanlar.len() as f64 * 2.0;
    ((dk as f64 / 300.0 + n).sqrt() as i64).max(1)
}

/// Önce kişinin seçtiği vitrin, sonra en yüksek puanlıları (oyun, film, dizi), sonra en çok oynadıkları.
fn vitrin(p: &Profil, secili: &[String]) -> Vec<Kapak> {
    let ayni = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    let mut v: Vec<Kapak> = Vec::new();
    let mut ekle = |k: Kapak| {
        if v.len() < VITRIN && !v.iter().any(|x| ayni(&x.ad, &k.ad)) {
            v.push(k);
        }
    };
    for ad in secili {
        let puan = p.puanlar.iter().find(|x| ayni(&x.ad, ad));
        let oyun = p.oyunlar.iter().find(|x| ayni(&x.ad, ad));
        ekle(Kapak {
            ad: ad.clone(),
            adres: puan
                .and_then(|x| x.kapak.clone())
                .or(oyun.and_then(|x| x.kapak.clone())),
            puan: puan.and_then(|x| x.puan),
        });
    }
    let mut puanli: Vec<_> = p.puanlar.iter().filter(|x| x.puan.is_some()).collect();
    puanli.sort_by(|a, b| {
        b.puan
            .partial_cmp(&a.puan)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for x in puanli {
        ekle(Kapak {
            ad: x.ad.clone(),
            adres: x.kapak.clone(),
            puan: x.puan,
        });
    }
    let mut oyunlar: Vec<_> = p.oyunlar.iter().collect();
    oyunlar.sort_by_key(|o| -o.dakika);
    for o in oyunlar {
        ekle(Kapak {
            ad: o.ad.clone(),
            adres: o.kapak.clone(),
            puan: None,
        });
    }
    v
}

/// Karta yazılacaklar.
pub struct Kunye {
    ad: String,
    renk: Rgba<u8>,
    tanitim: String,
    seviye: i64,
    rozetler: Vec<String>,
    sayilar: [(&'static str, String); 6],
    vitrin: Vec<Kapak>,
}

fn renk_oku(r: Option<&str>) -> Rgba<u8> {
    r.and_then(|r| u32::from_str_radix(r.strip_prefix('#')?, 16).ok())
        .map(|h| Rgba([(h >> 16) as u8, (h >> 8) as u8, h as u8, 255]))
        .unwrap_or(cizim::ALTIN)
}

fn puan_yaz(p: f64) -> String {
    let s = format!("{p:.1}").replace('.', ",");
    s.strip_suffix(",0").map(String::from).unwrap_or(s)
}

fn saydam(c: Rgba<u8>, a: u8) -> Rgba<u8> {
    Rgba([c[0], c[1], c[2], a])
}

/// Kapağın bulanık, karartılmış hali; kapak yoksa vurgu renginden loş zemin.
fn zemin(arka: Option<&RgbaImage>, renk: Rgba<u8>) -> RgbaImage {
    let mut t = match arka {
        Some(r) => {
            let kucuk = cizim::kapla(r, 32, 19);
            imageops::resize(&kucuk, G, Y, imageops::FilterType::CatmullRom)
        }
        None => RgbaImage::from_pixel(G, Y, Rgba([0x20, 0x22, 0x29, 255])),
    };
    let siyah = Rgba([0x0F, 0x10, 0x14, 255]);
    for (x, y, p) in t.enumerate_pixels_mut() {
        p[3] = 255;
        *p = cizim::karistir(*p, siyah, 0.5 + 0.38 * y as f32 / Y as f32);
        // Sol üstten vurgu ışığı.
        let d = ((x as f32 / 620.0).powi(2) + (y as f32 / 320.0).powi(2)).sqrt();
        if d < 1.0 {
            *p = cizim::karistir(*p, renk, 0.2 * (1.0 - d).powi(2));
        }
    }
    t
}

pub fn ciz(
    k: &Kunye,
    avatar: Option<&RgbaImage>,
    arka: Option<&RgbaImage>,
    kapaklar: &[Option<RgbaImage>],
) -> Vec<u8> {
    let mut t = zemin(arka, k.renk);
    let cam = Rgba([0, 0, 0, 96]);
    // Avatar ve çerçevesi.
    cizim::kutu_renk(&mut t, 36, 34, 160, 160, 80.0, k.renk);
    match avatar {
        Some(r) => cizim::yapistir_yuvarlak(&mut t, r, 41, 39, 150, 75.0),
        None => {
            cizim::kutu_renk(
                &mut t,
                41,
                39,
                150,
                150,
                75.0,
                Rgba([0x2B, 0x2F, 0x38, 255]),
            );
            let h: String = k.ad.chars().take(1).collect();
            cizim::yaz_orta(
                &mut t,
                &h.to_uppercase(),
                116.0,
                138.0,
                Yazi::Kalin,
                66.0,
                BEYAZ,
            );
        }
    }
    // Ad, tanıtım, rozetler.
    let ad = cizim::sigdir(&k.ad, Yazi::Kalin, 42.0, 560.0);
    cizim::yaz(&mut t, &ad, 220.0, 84.0, Yazi::Kalin, 42.0, BEYAZ);
    let tanitim = if k.tanitim.is_empty() {
        "Malikâne sakini"
    } else {
        &k.tanitim
    };
    let tanitim = cizim::sigdir(&tanitim.replace('\n', " "), Yazi::Yari, 20.0, 560.0);
    cizim::yaz(&mut t, &tanitim, 221.0, 118.0, Yazi::Yari, 20.0, SOLUK);
    let mut x = 220.0;
    for (i, r) in k.rozetler.iter().enumerate() {
        let gen = cizim::genislik(r, Yazi::Yari, 17.0) + 28.0;
        let kalan = k.rozetler.len() - i;
        if x + gen > 780.0 {
            cizim::yaz(
                &mut t,
                &format!("+{kalan}"),
                x + 4.0,
                166.0,
                Yazi::Yari,
                17.0,
                SOLUK,
            );
            break;
        }
        cizim::kutu_renk(
            &mut t,
            x as i64,
            144,
            gen as u32,
            32,
            16.0,
            saydam(k.renk, 60),
        );
        cizim::yaz(&mut t, r, x + 14.0, 166.0, Yazi::Yari, 17.0, BEYAZ);
        x += gen + 8.0;
    }
    // Seviye.
    cizim::yaz_orta(&mut t, "SEVİYE", 868.0, 58.0, Yazi::Kalin, 16.0, k.renk);
    cizim::kutu_renk(&mut t, 820, 70, 96, 96, 48.0, k.renk);
    cizim::kutu_renk(&mut t, 824, 74, 88, 88, 44.0, Rgba([0x17, 0x19, 0x1F, 255]));
    cizim::yaz_orta(
        &mut t,
        &k.seviye.to_string(),
        868.0,
        132.0,
        Yazi::Kalin,
        40.0,
        BEYAZ,
    );
    // Sayılar.
    let hucre = (G - 72 - 5 * 10) / 6;
    for (i, (etiket, deger)) in k.sayilar.iter().enumerate() {
        let x = 36 + i as u32 * (hucre + 10);
        cizim::kutu_renk(&mut t, x as i64, 216, hucre, 82, 16.0, cam);
        let orta = x as f32 + hucre as f32 / 2.0;
        let d = cizim::sigdir(deger, Yazi::Kalin, 27.0, hucre as f32 - 12.0);
        cizim::yaz_orta(&mut t, &d, orta, 255.0, Yazi::Kalin, 27.0, BEYAZ);
        cizim::yaz_orta(&mut t, etiket, orta, 282.0, Yazi::Yari, 16.0, SOLUK);
    }
    // Kapak vitrini.
    let (gen, yuk) = (118u32, 177u32);
    let ara = (G - 72 - VITRIN as u32 * gen) / (VITRIN as u32 - 1);
    cizim::yaz(&mut t, "VİTRİN", 36.0, 337.0, Yazi::Kalin, 18.0, k.renk);
    if k.vitrin.is_empty() {
        cizim::kutu_renk(&mut t, 36, 352, G - 72, yuk, 16.0, cam);
        let orta = G as f32 / 2.0;
        cizim::yaz_orta(
            &mut t,
            "Vitrin henüz boş",
            orta,
            436.0,
            Yazi::Kalin,
            24.0,
            BEYAZ,
        );
        let s = "GMID Tool'da oyun ve film puanladıkça burası dolar";
        cizim::yaz_orta(&mut t, s, orta, 466.0, Yazi::Yari, 18.0, SOLUK);
    }
    for (i, v) in k.vitrin.iter().enumerate() {
        let x = (36 + i as u32 * (gen + ara)) as i64;
        match kapaklar.get(i).and_then(Option::as_ref) {
            Some(r) => cizim::yapistir_kapla(&mut t, r, x, 352, gen, yuk, 12.0),
            None => {
                cizim::kutu_renk(
                    &mut t,
                    x,
                    352,
                    gen,
                    yuk,
                    12.0,
                    Rgba([0x2B, 0x2F, 0x38, 235]),
                );
                kapaksiz(
                    &mut t,
                    &v.ad,
                    x as f32 + gen as f32 / 2.0,
                    gen as f32 - 16.0,
                );
            }
        }
        if let Some(p) = v.puan {
            let s = puan_yaz(p);
            let g = (cizim::genislik(&s, Yazi::Kalin, 18.0) + 16.0) as u32;
            let sx = x + (gen - g) as i64 - 7;
            cizim::kutu_renk(&mut t, sx, 359, g, 28, 8.0, Rgba([0x0F, 0x10, 0x14, 225]));
            cizim::yaz_orta(
                &mut t,
                &s,
                sx as f32 + g as f32 / 2.0,
                379.0,
                Yazi::Kalin,
                18.0,
                k.renk,
            );
        }
    }
    cizim::png(t)
}

/// Kapağı olmayan yapımın adı: sözcük sözcük, en çok 4 satır.
fn kapaksiz(t: &mut RgbaImage, ad: &str, orta: f32, en: f32) {
    let mut satirlar: Vec<String> = Vec::new();
    for s in ad.split_whitespace() {
        match satirlar.last_mut() {
            Some(l) if cizim::genislik(&format!("{l} {s}"), Yazi::Yari, 17.0) <= en => {
                *l += &format!(" {s}");
            }
            _ => satirlar.push(s.to_string()),
        }
    }
    satirlar.truncate(4);
    let ust = 446.0 - (satirlar.len() as f32 - 1.0) * 11.0;
    for (i, l) in satirlar.iter().enumerate() {
        let l = cizim::sigdir(l, Yazi::Yari, 17.0, en);
        cizim::yaz_orta(t, &l, orta, ust + i as f32 * 22.0, Yazi::Yari, 17.0, SOLUK);
    }
}

impl Bot {
    /// Kart bilgisi ve arka plan adresi; kişi uygulamaya hiç girmemişse `None`.
    fn kunye(&self, kim: &str, ad: &str) -> Option<(Kunye, Option<String>)> {
        let db = self.s.db();
        db.kullanici(kim)?;
        let p = db.profil(kim).map(|(p, _)| p).unwrap_or_default();
        let g = db.gorunum(kim);
        let dk: i64 = p.oyunlar.iter().map(|o| o.dakika).sum();
        let puanlar: Vec<f64> = p.puanlar.iter().filter_map(|x| x.puan).collect();
        let ortalama = match puanlar.len() {
            0 => "–".to_string(),
            n => puan_yaz(puanlar.iter().sum::<f64>() / n as f64),
        };
        let gorkem = db.malikane_oku(kim).ok().flatten().map_or(0, |m| m.gorkem);
        let kupa = db.basarim_sayisi(kim).unwrap_or(0);
        let v = vitrin(&p, &g.vitrin);
        let arka = g
            .kapak
            .clone()
            .or_else(|| v.iter().find_map(|k| k.adres.clone()));
        let k = Kunye {
            ad: ad.to_string(),
            renk: renk_oku(g.renk.as_deref()),
            tanitim: g.biyografi,
            seviye: seviye(&p),
            rozetler: db.rozetler(kim).into_iter().map(|r| r.ad).collect(),
            sayilar: [
                ("saat oyun", binlik(dk / 60)),
                ("puanladığı", binlik(puanlar.len() as i64)),
                ("ortalama puan", ortalama),
                ("altın", binlik(db.altin(kim).unwrap_or(0))),
                ("görkem", binlik(gorkem)),
                ("kupa", format!("{kupa} / {}", basarim::LISTE.len())),
            ],
            vitrin: v,
        };
        Some((k, arka))
    }

    /// Kapak adresi: internet adresi ya da uygulamadan yüklenen "/resim/…".
    fn kapak_yukle(&self, adres: &str) -> Option<RgbaImage> {
        match adres.strip_prefix("/resim/") {
            Some(ad) => {
                let b = crate::sosyal_api::resim_oku(&self.s, ad)?;
                Some(image::load_from_memory(&b).ok()?.to_rgba8())
            }
            None => adres
                .starts_with("https://")
                .then(|| cizim::resim_indir(adres))?,
        }
    }

    pub(super) fn profil(&self, d: &Value) {
        let (Some(id), Some(token), Some(uyg), Some(basan)) = (
            d["id"].as_str(),
            d["token"].as_str(),
            d["application_id"].as_str(),
            d["member"]["user"]["id"].as_str(),
        ) else {
            return;
        };
        // Kapakların inmesi sürebilir: önce "düşünüyor", sonra kart.
        let _ = self.rest.iste(
            "POST",
            &format!("/interactions/{id}/{token}/callback"),
            Some(&json!({ "type": 5 })),
        );
        let yol = format!("/webhooks/{uyg}/{token}/messages/@original");
        let hedef = d["data"]["options"][0]["value"].as_str();
        let kim = hedef.unwrap_or(basan);
        let u = match hedef {
            Some(h) => &d["data"]["resolved"]["users"][h],
            None => &d["member"]["user"],
        };
        let ad = u["global_name"]
            .as_str()
            .or(u["username"].as_str())
            .unwrap_or("Üye");
        let sonuc = match self.kunye(kim, ad) {
            None => {
                let m = if kim == basan {
                    "GMID Tool profiliniz henüz yok, efendim. Uygulamada Topluluk → Discord ile giriş yap demeniz yeterli.".to_string()
                } else {
                    format!("<@{kim}> henüz GMID Tool'a giriş yapmamış, efendim.")
                };
                let g = json!({ "content": m, "allowed_mentions": { "parse": [] } });
                self.rest.iste("PATCH", &yol, Some(&g))
            }
            Some((k, arka)) => {
                // Kapaklar aynı anda iner (tek tek inerse kart geç gelir).
                let kapaklar: Vec<Option<RgbaImage>> = std::thread::scope(|s| {
                    let l: Vec<_> = k
                        .vitrin
                        .iter()
                        .map(|v| s.spawn(|| self.kapak_yukle(v.adres.as_deref()?)))
                        .collect();
                    l.into_iter().map(|h| h.join().ok().flatten()).collect()
                });
                let avatar = kayit::avatar(u).and_then(|a| cizim::resim_indir(&a));
                let arka = arka.and_then(|a| self.kapak_yukle(&a));
                let png = ciz(&k, avatar.as_ref(), arka.as_ref(), &kapaklar);
                let renk = u32::from_be_bytes([0, k.renk[0], k.renk[1], k.renk[2]]);
                let g = json!({
                    "embeds": [{
                        "color": renk,
                        "image": { "url": format!("attachment://{DOSYA}") },
                        "footer": { "text": "GMID Tool profili · Neyin görüneceğini uygulamada sen seçersin" },
                    }],
                    "attachments": [{ "id": 0, "filename": DOSYA }],
                    "allowed_mentions": { "parse": [] },
                });
                self.rest.iste_dosya("PATCH", &yol, &g, DOSYA, &png)
            }
        };
        if let Err(e) = sonuc {
            eprintln!("[bot] Profil kartı gönderilemedi: {e}");
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn profil() -> Profil {
        serde_json::from_value(json!({
            "oyunlar": [
                { "ad": "Rust", "dakika": 60_000, "kapak": "https://x/rust.jpg" },
                { "ad": "Hades II", "dakika": 3_000 },
            ],
            "puanlar": [
                { "anahtar": "a", "tur": "movie", "ad": "Oldboy", "puan": 9.5 },
                { "anahtar": "b", "tur": "game", "ad": "Hades II", "puan": 9.0 },
                { "anahtar": "c", "tur": "series", "ad": "Dark", "puan": 9.8 },
                { "anahtar": "d", "tur": "game", "ad": "İstediğim", "durum": "wishlist" },
            ],
        }))
        .unwrap()
    }

    #[test]
    fn vitrin_sirasi_ve_seviye() {
        let v = vitrin(&profil(), &["rust".into()]);
        let adlar: Vec<_> = v.iter().map(|k| k.ad.as_str()).collect();
        assert_eq!(adlar, ["rust", "Dark", "Oldboy", "Hades II"]);
        assert_eq!(v[0].adres.as_deref(), Some("https://x/rust.jpg"));
        assert_eq!(seviye(&profil()), 14);
        assert_eq!(seviye(&Profil::default()), 1);
        assert_eq!(puan_yaz(9.0), "9");
        assert_eq!(puan_yaz(8.25), "8,2");
    }

    #[test]
    fn kart_cizilir() {
        let k = |v: Vec<Kapak>, renk: Option<&str>| Kunye {
            ad: "Emirhan".into(),
            renk: renk_oku(renk),
            tanitim: "Akşamları Rust, geceleri film. Çay varsa ben de varım.".into(),
            seviye: 14,
            rozetler: [
                "Kurucu Üye",
                "Büyük İkramiye",
                "Taş Ustası",
                "Emlak Kralı",
                "Yıldız",
            ]
            .map(String::from)
            .into(),
            sayilar: [
                ("saat oyun", "1.050".into()),
                ("puanladığı", "148".into()),
                ("ortalama puan", "7,8".into()),
                ("altın", "12.450".into()),
                ("görkem", "48.200".into()),
                ("kupa", "7 / 18".into()),
            ],
            vitrin: v,
        };
        let renkli = |i: u32| {
            RgbaImage::from_fn(200, 300, |x, y| {
                let c =
                    [[150, 40, 40], [40, 60, 150], [30, 110, 80], [150, 110, 40]][i as usize % 4];
                let f = 1.0 - y as f32 / 420.0 + (x as f32 / 90.0).sin() * 0.12;
                Rgba([
                    (c[0] as f32 * f) as u8,
                    (c[1] as f32 * f) as u8,
                    (c[2] as f32 * f) as u8,
                    255,
                ])
            })
        };
        let mut p = profil();
        for i in 0..4 {
            p.oyunlar.push(crate::sosyal::Oyun {
                ad: format!("Çok Uzun Adlı Oyun {i}"),
                kapak: None,
                dakika: 10,
                son: None,
            });
        }
        let v = vitrin(&p, &[]);
        assert_eq!(v.len(), VITRIN);
        let kapaklar: Vec<_> = (0..7).map(|i| (i < 5).then(|| renkli(i))).collect();
        let ornekler = [
            ciz(&k(v, Some("#ff8a5c")), None, Some(&renkli(0)), &kapaklar),
            ciz(&k(vec![], None), None, None, &[]),
        ];
        for (n, png) in ornekler.into_iter().enumerate() {
            assert!(image::load_from_memory(&png).is_ok());
            if let Some(d) = std::env::var_os("GMID_PROFIL_ORNEK") {
                let _ = std::fs::write(std::path::Path::new(&d).join(format!("prf{n}.png")), png);
            }
        }
    }
}
