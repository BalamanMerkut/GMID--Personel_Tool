// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Discord'da topluluk puanları: `/puan ad:` bir oyun, film ya da dizinin topluluk ortalamasını kart resmiyle
//! (kapak, dev puan, 1-10 dağılım çubukları) ve son yorumlarla gösterir; `/öner [tür]` topluluğun sevdiği ama
//! sizin henüz puanlamadıklarınızı önerir. Veriler GMID Tool'da paylaşılan puanlardan gelir (`puanlar.rs`).

use super::cizim::{self, Yazi, ALTIN, BEYAZ, SOLUK};
use super::Bot;
use crate::puanlar::{self, Toplu};
use image::{imageops, Rgba, RgbaImage};
use serde_json::{json, Value};

pub fn komutlar() -> Vec<Value> {
    let tur = json!({ "type": 3, "name": "tür", "description": "Yalnız bu türden", "required": false, "choices": [
        { "name": "Oyun", "value": "game" }, { "name": "Film", "value": "movie" }, { "name": "Dizi", "value": "series" } ] });
    vec![
        json!({ "name": "puan", "type": 1, "description": "Bir oyun, film ya da dizinin topluluk puanı ve yorumları", "contexts": [0],
                "options": [{ "type": 3, "name": "ad", "description": "Adı (ör. Mad Max)", "required": true, "max_length": 100 }] }),
        json!({ "name": "öner", "type": 1, "description": "Topluluğun sevdiği, sizin henüz puanlamadıklarınız (ya da bir oyuncunun yapımları)", "contexts": [0],
                "options": [tur, { "type": 3, "name": "kişi", "description": "Oyuncu ya da yönetmen (ör. Tom Hardy)", "required": false, "max_length": 60 }] }),
    ]
}

fn tur_adi(t: &str) -> &'static str {
    match t {
        "game" => "OYUN",
        "series" => "DİZİ",
        _ => "FİLM",
    }
}

/// Puan kartı resmi.
pub fn kart_resmi(t: &Toplu, kapak: Option<&RgbaImage>) -> Vec<u8> {
    let (gen, yuk) = (960u32, 420u32);
    // Zemin: kapağın bulanık, kararmış büyütmesi; yoksa sıcak degrade.
    let zemin = match kapak {
        Some(k) => {
            let kucuk = cizim::kapla(k, gen / 4, yuk / 4);
            let b = imageops::blur(&kucuk, 6.0);
            let mut b = imageops::resize(&b, gen, yuk, imageops::FilterType::Triangle);
            for p in b.pixels_mut() {
                *p = Rgba([
                    (p[0] as f32 * 0.32) as u8,
                    (p[1] as f32 * 0.30) as u8,
                    (p[2] as f32 * 0.28) as u8,
                    255,
                ]);
            }
            b
        }
        None => cizim::degrade(gen, yuk, [0x2A, 0x24, 0x1E], [0x15, 0x16, 0x19]),
    };
    let mut c = RgbaImage::from_pixel(gen, yuk, Rgba([0, 0, 0, 0]));
    cizim::kutu(&mut c, 0, 0, gen, yuk, 28.0, &|x, y| *zemin.get_pixel(x, y));
    cizim::kutu_renk(
        &mut c,
        24,
        0,
        gen - 48,
        3,
        1.5,
        Rgba([0xE3, 0xC2, 0x70, 200]),
    );
    // Kapak: dikeyse afiş (200×300), yataysa geniş (300×140).
    let yatay = kapak.is_some_and(|k| k.width() > k.height());
    let (kw, kh) = if yatay {
        (300u32, 140u32)
    } else {
        (210u32, 315u32)
    };
    let (kx, ky) = (44i64, if yatay { 60 } else { 52 });
    cizim::kutu_renk(&mut c, kx + 4, ky + 8, kw, kh, 18.0, Rgba([0, 0, 0, 110]));
    match kapak {
        Some(k) => cizim::yapistir_kapla(&mut c, k, kx, ky, kw, kh, 16.0),
        None => {
            cizim::kutu_renk(&mut c, kx, ky, kw, kh, 16.0, Rgba([0x34, 0x30, 0x2B, 255]));
            let harf: String = t.ad.chars().next().unwrap_or('?').to_uppercase().collect();
            cizim::yaz_orta(
                &mut c,
                &harf,
                kx as f32 + kw as f32 / 2.0,
                ky as f32 + kh as f32 / 2.0 + 28.0,
                Yazi::Kalin,
                80.0,
                ALTIN,
            );
        }
    }
    // Sağ taraf.
    let x = (kx + kw as i64 + 44) as f32;
    let genislik = gen as f32 - x - 40.0;
    let etiket = match t.yil {
        Some(y) => format!("{}  ·  {y}", tur_adi(&t.tur)),
        None => tur_adi(&t.tur).to_string(),
    };
    let eg = cizim::genislik(&etiket, Yazi::Yari, 15.0) as u32 + 28;
    cizim::kutu_renk(
        &mut c,
        x as i64,
        52,
        eg,
        30,
        15.0,
        Rgba([0xE3, 0xC2, 0x70, 40]),
    );
    cizim::yaz(&mut c, &etiket, x + 14.0, 72.0, Yazi::Yari, 15.0, ALTIN);
    let ad = cizim::sigdir(&t.ad, Yazi::Kalin, 40.0, genislik);
    cizim::yaz(&mut c, &ad, x, 132.0, Yazi::Kalin, 40.0, BEYAZ);
    let sayi = t.puanlar().len();
    match t.ortalama() {
        Some(o) => {
            let p = format!("{o:.1}").replace('.', ",");
            cizim::yaz(&mut c, &p, x - 4.0, 250.0, Yazi::Kalin, 104.0, ALTIN);
            let pg = cizim::genislik(&p, Yazi::Kalin, 104.0);
            cizim::yaz(&mut c, "/ 10", x + pg + 8.0, 248.0, Yazi::Yari, 28.0, SOLUK);
            cizim::yaz(
                &mut c,
                &format!("{sayi} kişi puanladı"),
                x,
                288.0,
                Yazi::Yari,
                19.0,
                BEYAZ,
            );
        }
        None => cizim::yaz(&mut c, "Henüz puan yok", x, 230.0, Yazi::Kalin, 40.0, SOLUK),
    }
    // Dağılım: 1..10, en çok oy alan altın, diğerleri soluk altın.
    let d = t.dagilim();
    let en = (*d.iter().max().unwrap_or(&0)).max(1);
    let (bx, by, bh) = (x, 384.0f32, 62.0f32);
    let bw = ((genislik - 9.0 * 8.0) / 10.0).min(40.0);
    for (i, n) in d.iter().enumerate() {
        let h = if *n == 0 {
            4.0
        } else {
            (bh * *n as f32 / en as f32).max(8.0)
        };
        let renk = if *n == en && *n > 0 {
            ALTIN
        } else {
            Rgba([0xE3, 0xC2, 0x70, if *n > 0 { 110 } else { 45 }])
        };
        let ox = bx + i as f32 * (bw + 8.0);
        cizim::kutu_renk(
            &mut c,
            ox as i64,
            (by - h) as i64,
            bw as u32,
            h as u32,
            4.0_f32.min(h / 2.0),
            renk,
        );
        cizim::yaz_orta(
            &mut c,
            &(i + 1).to_string(),
            ox + bw / 2.0,
            by + 20.0,
            Yazi::Yari,
            13.0,
            SOLUK,
        );
    }
    cizim::png(c)
}

impl Bot {
    fn kisi_adi(&self, id: &str) -> String {
        self.s
            .db()
            .kullanici(id)
            .map(|k| k.ad)
            .unwrap_or_else(|| "Bir üye".into())
    }

    /// `/puan` ya da `/öner` (önce "düşünüyor", sonra yanıt).
    pub(super) fn puan_komutu(&self, d: &Value) {
        let (Some(id), Some(token)) = (d["id"].as_str(), d["token"].as_str()) else {
            return;
        };
        let _ = self.rest.iste(
            "POST",
            &format!("/interactions/{id}/{token}/callback"),
            Some(&json!({ "type": 5 })),
        );
        let uyg = self.durum().uygulama.clone();
        let yol = format!("/webhooks/{uyg}/{token}/messages/@original");
        let m = puanlar::hepsi(&self.s.db());
        let secenek = |ad: &str| {
            d["data"]["options"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|o| o["name"] == ad)
                .and_then(|o| o["value"].as_str())
        };
        let r = if d["data"]["name"] == "puan" {
            let aranan = secenek("ad").unwrap_or("");
            match puanlar::bul(&m, aranan) {
                None => self.rest.iste("PATCH", &yol, Some(&json!({ "content": format!(
                    "\"{aranan}\" için toplulukta henüz puan yok, efendim. GMID Tool'da Puanlarım ya da Film ve Dizi ekranından puanlayıp paylaşan ilk kişi siz olun."
                ) }))),
                Some(t) => {
                    let kapak = t.kapak.as_deref().and_then(cizim::resim_indir);
                    let png = kart_resmi(t, kapak.as_ref());
                    let yorumlar: Vec<String> = t
                        .oylar
                        .iter()
                        .filter(|o| o.yorum.is_some() || o.puan.is_some())
                        .take(6)
                        .map(|o| {
                            let p = o.puan.map(|p| format!(" · **{}**", format!("{p:.1}").replace('.', ","))).unwrap_or_default();
                            let y = o.yorum.as_deref().map(|y| format!(" — “{}”", y.chars().take(140).collect::<String>())).unwrap_or_default();
                            format!("**{}**{p}{y}", self.kisi_adi(&o.kullanici))
                        })
                        .collect();
                    let g = json!({
                        "embeds": [{ "color": 0xE3C270, "title": t.ad, "description": yorumlar.join("\n"),
                                     "image": { "url": "attachment://puan.png" },
                                     "footer": { "text": "GMID Tool'da puanlayıp paylaşınca buraya eklenir" } }],
                        "attachments": [{ "id": 0, "filename": "puan.png" }],
                        "allowed_mentions": { "parse": [] },
                    });
                    self.rest.iste_dosya("PATCH", &yol, &g, "puan.png", &png)
                }
            }
        } else {
            let kisi = d["member"]["user"]["id"].as_str().unwrap_or("");
            let oyuncu = secenek("kişi").filter(|k| !k.trim().is_empty());
            let (baslik, aciklama, liste) = match oyuncu {
                Some(o) => match puanlar::kisiyle(&m, o) {
                    Some((ad, l)) => (
                        format!("🎬 {ad} · arşivden"),
                        format!("Toplulukta puanlanmış **{ad}** yapımları, efendim:"),
                        l.into_iter().take(10).collect::<Vec<_>>(),
                    ),
                    None => (String::new(), String::new(), Vec::new()),
                },
                None => (
                    "🎩 Malikâne önerileri".to_string(),
                    "Topluluğun sevdiği, sizin henüz puanlamadıklarınız, efendim:".to_string(),
                    puanlar::oneriler(&m, kisi, secenek("tür"), 8),
                ),
            };
            let g = if liste.is_empty() && oyuncu.is_some() {
                json!({ "content": format!("Toplulukta \"{}\" oynayan ya da yöneten puanlanmış bir yapım bulamadım, efendim.", oyuncu.unwrap_or("")) })
            } else if liste.is_empty() {
                json!({ "content": "Şimdilik önerecek bir şey bulamadım, efendim: en az iki kişinin puanladığı ve sizin puanlamadığınız bir şey yok." })
            } else {
                let satirlar: Vec<String> = liste
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        let o = format!("{:.1}", t.ortalama().unwrap_or(0.0)).replace('.', ",");
                        let yil = t.yil.map(|y| format!(" ({y})")).unwrap_or_default();
                        format!(
                            "`{}.` **{}**{yil} · {} · ⭐ **{o}** ({} kişi)",
                            i + 1,
                            t.ad,
                            tur_adi(&t.tur).to_lowercase(),
                            t.puanlar().len()
                        )
                    })
                    .collect();
                let mut e = json!({ "color": 0xE3C270, "title": baslik,
                    "description": format!("{aciklama}\n\n{}", satirlar.join("\n")),
                    "footer": { "text": "/puan ad:… ile ayrıntısını görebilirsiniz" } });
                if let Some(k) = liste[0].kapak.as_deref() {
                    e["thumbnail"] = json!({ "url": k });
                }
                json!({ "embeds": [e] })
            };
            self.rest.iste("PATCH", &yol, Some(&g))
        };
        if let Err(e) = r {
            eprintln!("[bot] /puan yanıtı verilemedi: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puanlar::Oy;

    #[test]
    fn puan_karti() {
        let oy = |p: f64| Oy {
            kullanici: "a".into(),
            puan: Some(p),
            yorum: None,
            durum: None,
            zaman: 0,
        };
        let t = Toplu {
            anahtar: "title:1".into(),
            ad: "Mad Max: Fury Road".into(),
            tur: "movie".into(),
            kapak: None,
            yil: Some(2015),
            oylar: vec![oy(9.0), oy(8.0), oy(9.0), oy(10.0)],
            kisiler: vec![],
        };
        let kapak = RgbaImage::from_fn(200, 300, |x, y| {
            Rgba([(x % 255) as u8, 90, (y % 255) as u8, 255])
        });
        let png = kart_resmi(&t, Some(&kapak));
        assert!(image::load_from_memory(&png).is_ok());
        assert!(image::load_from_memory(&kart_resmi(&t, None)).is_ok());
        if let Ok(yol) = std::env::var("PUAN_ORNEK") {
            std::fs::write(yol, png).unwrap();
        }
    }
}
