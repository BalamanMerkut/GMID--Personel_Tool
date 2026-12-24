// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Malikâne Ödülleri'nin Discord yüzü: `/ödüller` (törene kadar şimdilik önde olanlar) ve 31 Aralık 20:00'de genel
//! sohbete tek duyuru; kimse etiketlenmez. Kart bir tören sahnesi: kadife perdeler, altın çerçevede yılın oyunu ve
//! yapımı, altında kazananların resimleri.

use super::cizim::{self, Yazi, ALTIN, BEYAZ, SOLUK};
use super::{kalici_hata, tek_sefer, Bot};
use crate::db::simdi;
use crate::odul::{self, Odul, Toren};
use crate::Sunucu;
use image::{Rgba, RgbaImage};
use serde_json::{json, Value};

const DOSYA: &str = "oduller.png";
const G: u32 = 1200;
/// Perdelerin eni.
const PERDE: u32 = 74;
const BASLIK: u32 = 214;
const TABLO: u32 = 306;
const SATIR: u32 = 132;

pub fn komut() -> Value {
    json!({
        "name": "ödüller",
        "type": 1,
        "description": "Malikâne Ödülleri: yılın oyunu, klibi, düellocusu… (31 Aralık 20:00'de açıklanır)",
        "contexts": [0],
    })
}

fn koyu(a: u8) -> Rgba<u8> {
    Rgba([0, 0, 0, a])
}

/// Koyu ahşap zemin, üstten sahne ışığı, iki yanda pileli kadife perde.
fn sahne(yuk: u32) -> RgbaImage {
    let mut t = cizim::degrade(G, yuk, [0x2A, 0x20, 0x17], [0x12, 0x0E, 0x0B]);
    let orta = G as f32 / 2.0;
    for (x, y, p) in t.enumerate_pixels_mut() {
        let (fx, fy) = (x as f32, y as f32);
        let d = (((fx - orta) / 620.0).powi(2) + ((fy - 60.0) / 520.0).powi(2)).sqrt();
        if d < 1.0 {
            *p = cizim::karistir(*p, Rgba([0xFF, 0xC4, 0x6B, 255]), 0.26 * (1.0 - d).powi(2));
        }
        let kenar = x.min(G - 1 - x);
        if kenar < PERDE {
            // Pileler: açık sırt, koyu dip; dışa doğru kararır.
            let pile = 0.5 + 0.5 * (kenar as f32 / 24.0 * std::f32::consts::TAU).cos();
            let k = 0.45 + 0.55 * pile;
            let k = k * (0.72 + 0.28 * kenar as f32 / PERDE as f32);
            *p = Rgba([
                (0x9C as f32 * k) as u8,
                (0x22 as f32 * k) as u8,
                (0x33 as f32 * k) as u8,
                255,
            ]);
        } else if kenar < PERDE + 4 {
            *p = ALTIN;
        } else if kenar < PERDE + 26 {
            let a = 1.0 - (kenar - PERDE - 4) as f32 / 22.0;
            *p = cizim::karistir(*p, koyu(255), 0.4 * a);
        }
    }
    t
}

/// Sözcüklerden bölerek en çok iki satır; ikinci satır sığmazsa "…".
fn iki_satir(metin: &str, y: Yazi, boy: f32, en: f32) -> Vec<String> {
    let mut l: Vec<String> = Vec::new();
    for s in metin.split_whitespace() {
        let sayi = l.len();
        match l.last_mut() {
            Some(son) if sayi == 2 || cizim::genislik(&format!("{son} {s}"), y, boy) <= en => {
                *son += &format!(" {s}");
            }
            _ => l.push(s.to_string()),
        }
    }
    l.iter().map(|s| cizim::sigdir(s, y, boy, en)).collect()
}

/// Altın çerçeveli tablo ve sağında ödülün adı.
fn tablo(t: &mut RgbaImage, o: &Odul, kapak: Option<&RgbaImage>, x: u32, y: u32, en: u32) {
    let (gen, yuk) = (174u32, 248u32);
    let (fx, fy) = (x as i64, y as i64);
    cizim::kutu_renk(t, fx + 5, fy + 9, gen, yuk, 8.0, koyu(110));
    cizim::kutu(t, fx, fy, gen, yuk, 7.0, &|x, y| {
        // Yaldız: köşegen boyunca parlayıp sönen altın.
        let k = 0.5 + 0.5 * ((x + y) as f32 / 62.0).sin();
        let c = |a: f32, b: f32| (a + (b - a) * k) as u8;
        Rgba([c(138.0, 240.0), c(104.0, 214.0), c(44.0, 122.0), 255])
    });
    cizim::kutu_renk(
        t,
        fx + 9,
        fy + 9,
        gen - 18,
        yuk - 18,
        3.0,
        Rgba([0x17, 0x12, 0x0D, 255]),
    );
    let (ig, iy) = (gen - 24, yuk - 24);
    match kapak {
        Some(r) => cizim::yapistir_kapla(t, r, fx + 12, fy + 12, ig, iy, 2.0),
        None => {
            let h: String = o.ad.chars().take(1).collect();
            let orta = x as f32 + gen as f32 / 2.0;
            cizim::yaz_orta(
                t,
                &h.to_uppercase(),
                orta,
                y as f32 + 156.0,
                Yazi::Kalin,
                92.0,
                ALTIN,
            );
        }
    }
    let sol = (x + gen + 28) as f32;
    let kalan = (en - gen - 28) as f32;
    let adlar = iki_satir(&o.ad, Yazi::Kalin, 37.0, kalan);
    let mut taban = y as f32 + 128.0 - (adlar.len() as f32 - 1.0) * 21.0;
    cizim::yaz(t, o.odul_adi(), sol, taban - 48.0, Yazi::Kalin, 24.0, ALTIN);
    for a in &adlar {
        cizim::yaz(t, a, sol, taban, Yazi::Kalin, 37.0, BEYAZ);
        taban += 43.0;
    }
    for n in iki_satir(&o.neden, Yazi::Yari, 23.0, kalan) {
        cizim::yaz(t, &n, sol, taban - 3.0, Yazi::Yari, 23.0, SOLUK);
        taban += 29.0;
    }
}

/// Altın halkalı kişi resmi ve sağında ödülü.
fn kazanan(t: &mut RgbaImage, o: &Odul, resim: Option<&RgbaImage>, x: u32, y: u32, en: u32) {
    let (fx, fy) = (x as i64, y as i64);
    cizim::kutu_renk(t, fx, fy, 100, 100, 50.0, ALTIN);
    match resim {
        Some(r) => cizim::yapistir_yuvarlak(t, r, fx + 4, fy + 4, 92, 46.0),
        None => {
            cizim::kutu_renk(
                t,
                fx + 4,
                fy + 4,
                92,
                92,
                46.0,
                Rgba([0x2B, 0x23, 0x1B, 255]),
            );
            let h: String = o.ad.chars().take(1).collect();
            cizim::yaz_orta(
                t,
                &h.to_uppercase(),
                x as f32 + 50.0,
                y as f32 + 66.0,
                Yazi::Kalin,
                44.0,
                BEYAZ,
            );
        }
    }
    let sol = x as f32 + 120.0;
    let kalan = en as f32 - 120.0;
    let yazi = |s: &str, tip, boy| cizim::sigdir(s, tip, boy, kalan);
    cizim::yaz(
        t,
        &yazi(o.odul_adi(), Yazi::Kalin, 22.0),
        sol,
        y as f32 + 26.0,
        Yazi::Kalin,
        22.0,
        ALTIN,
    );
    cizim::yaz(
        t,
        &yazi(&o.ad, Yazi::Kalin, 32.0),
        sol,
        y as f32 + 60.0,
        Yazi::Kalin,
        32.0,
        BEYAZ,
    );
    cizim::yaz(
        t,
        &yazi(&o.neden, Yazi::Yari, 21.0),
        sol,
        y as f32 + 89.0,
        Yazi::Yari,
        21.0,
        SOLUK,
    );
}

/// `resimler`: her ödülün kapağı ya da kişi resmi, aynı sırayla.
fn ciz(x: &Toren, resimler: &[Option<RgbaImage>]) -> Vec<u8> {
    let resim = |o: &Odul| {
        let i = x.oduller.iter().position(|y| y.id == o.id)?;
        resimler.get(i)?.as_ref()
    };
    let (yapim, kisi): (Vec<&Odul>, Vec<&Odul>) = x.oduller.iter().partition(|o| o.kisi.is_none());
    let satir = kisi.len().div_ceil(2) as u32;
    let kisi_ust = BASLIK + if yapim.is_empty() { 0 } else { TABLO };
    let yuk = kisi_ust + satir * SATIR + 74;
    let mut t = sahne(yuk);
    let orta = G as f32 / 2.0;
    cizim::yaz_golgeli(
        &mut t,
        "MALİKÂNE ÖDÜLLERİ",
        orta,
        62.0,
        Yazi::Kalin,
        34.0,
        ALTIN,
    );
    cizim::yaz_golgeli(
        &mut t,
        &x.yil.to_string(),
        orta,
        156.0,
        Yazi::Kalin,
        104.0,
        BEYAZ,
    );
    if !x.kesin {
        cizim::yaz_orta(
            &mut t,
            "Şimdilik önde olanlar",
            orta,
            190.0,
            Yazi::Yari,
            24.0,
            SOLUK,
        );
    }
    let ic = G - 2 * (PERDE + 38);
    let en = (ic - 36) / 2;
    let sol = PERDE + 38;
    // Tek kalan ortaya gelir.
    let yer = |i: usize, toplam: usize| {
        if i.is_multiple_of(2) && i + 1 == toplam {
            (G - en) / 2
        } else {
            sol + (i as u32 % 2) * (en + 36)
        }
    };
    for (i, o) in yapim.iter().enumerate() {
        tablo(&mut t, o, resim(o), yer(i, yapim.len()), BASLIK + 6, en);
    }
    for (i, o) in kisi.iter().enumerate() {
        let y = kisi_ust + (i as u32 / 2) * SATIR;
        kazanan(&mut t, o, resim(o), yer(i, kisi.len()), y, en);
    }
    let b = super::bakiye::binlik;
    let ozet = format!(
        "{} sakin   ·   {} puan   ·   {} klip   ·   {} oyun gecesi",
        b(x.sakin),
        b(x.puan),
        b(x.klip),
        b(x.gece)
    );
    cizim::yaz_orta(
        &mut t,
        &ozet,
        orta,
        yuk as f32 - 30.0,
        Yazi::Yari,
        22.0,
        SOLUK,
    );
    cizim::png(t)
}

/// Resimleri (aynı anda) indirip kartı çizer. Veritabanı kilidi tutulurken çağrılmaz.
pub fn kart(s: &Sunucu, x: &Toren) -> Vec<u8> {
    let resimler: Vec<Option<RgbaImage>> = std::thread::scope(|k| {
        let l: Vec<_> = x
            .oduller
            .iter()
            .map(|o| {
                let adres = o
                    .kapak
                    .as_deref()
                    .or(o.kisi.as_ref().and_then(|k| k.avatar.as_deref()));
                k.spawn(move || super::profil::resim_yukle(s, adres?))
            })
            .collect();
        l.into_iter().map(|h| h.join().ok().flatten()).collect()
    });
    ciz(x, &resimler)
}

/// Kazananların listesi (kart açılmasa da okunur; etiketlemez).
fn liste(x: &Toren) -> String {
    let satir = |o: &Odul| {
        let kim = o
            .kisi
            .as_ref()
            .map_or(format!("**{}**", o.ad), |k| format!("<@{}>", k.id));
        format!("**{}**: {kim} · {}", o.odul_adi(), o.neden)
    };
    x.oduller.iter().map(satir).collect::<Vec<_>>().join("\n")
}

fn mesaj(x: &Toren) -> Value {
    let (baslik, ust, alt) = if x.kesin {
        (
            format!("🏆 {} Malikâne Ödülleri", x.yil),
            "Kadehler kalksın, efendim: yılın kazananları belli oldu. Rozetler profillere işlendi.",
            "GMID Malikânesi",
        )
    } else {
        (
            format!("🏆 {} Malikâne Ödülleri · şimdilik", x.yil),
            "Yarış sürüyor, efendim. Şu an önde olanlar:",
            "Kazananlar 31 Aralık 20.00'de açıklanır",
        )
    };
    json!({
        "embeds": [{
            "color": super::oda::RENK,
            "title": baslik,
            "description": format!("{ust}\n\n{}", liste(x)),
            "image": { "url": format!("attachment://{DOSYA}") },
            "footer": { "text": alt },
        }],
        "attachments": [{ "id": 0, "filename": DOSYA }],
        "allowed_mentions": { "parse": [] },
    })
}

impl Bot {
    pub(super) fn oduller(&self, d: &Value) {
        let (Some(id), Some(token), Some(uyg)) = (
            d["id"].as_str(),
            d["token"].as_str(),
            d["application_id"].as_str(),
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
        let x = self.s.db().yilin_odulleri(simdi());
        let sonuc = match x {
            Ok(x) if !x.oduller.is_empty() => {
                self.rest
                    .iste_dosya("PATCH", &yol, &mesaj(&x), DOSYA, &kart(&self.s, &x))
            }
            x => {
                if let Err(e) = x {
                    eprintln!("[bot] Ödüller: {e}");
                }
                let m = "Henüz aday yok, efendim. Oyunlar, puanlar, klipler ve düellolar geldikçe liste dolar.";
                self.rest
                    .iste("PATCH", &yol, Some(&json!({ "content": m })))
            }
        };
        if let Err(e) = sonuc {
            eprintln!("[bot] Ödüller gönderilemedi: {e}");
        }
    }

    /// Dakikada bir: tören yapıldıysa her sunucunun genel sohbetine bir kez duyurur.
    pub(super) fn odul_duyur(&self) {
        let Some(yil) = odul::toren_yili(simdi()) else {
            return;
        };
        let Some(x) = self
            .s
            .db()
            .toren_oku(yil)
            .filter(|x| x.kesin && x.yeterli())
        else {
            return;
        };
        let mut png = None;
        for (sunucu, kanal) in self.sohbet_kanallari() {
            let anahtar = format!("odul:{yil}:{sunucu}");
            if self.s.db().ayar_oku(&anahtar).is_some() {
                continue;
            }
            let png = png.get_or_insert_with(|| kart(&self.s, &x));
            let yol = format!("/channels/{kanal}/messages");
            let govde = tek_sefer(mesaj(&x), &format!("od{yil}{sunucu}"));
            if let Err(e) = self.rest.iste_dosya("POST", &yol, &govde, DOSYA, png) {
                eprintln!("[bot] Ödül duyurusu yazılamadı: {e}");
                if !kalici_hata(&e) {
                    continue;
                }
            }
            self.s.db().ayar_yaz(&anahtar, "1");
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::db::Kullanici;

    fn toren(kisi: usize, yapim: usize, kesin: bool) -> Toren {
        let k = [
            ("yilin-klibi", "Emirhan", "Counter-Strike 2, 14 beğeni"),
            ("yilin-duellocusu", "ŞahMat", "31 düello zaferi"),
            ("yilin-elestirmeni", "Gülçin", "148 yapım puanladı"),
            (
                "yilin-ev-sahibi",
                "Çok Uzun Takma Adlı Bir Sakin",
                "9 oyun gecesi ve turnuva düzenledi",
            ),
            ("yilin-kupa-avcisi", "Bora", "12 salon kupası kazandı"),
            ("yilin-sampiyonu", "İlker", "2 turnuva kazandı"),
        ];
        let y = [
            ("yilin-oyunu", "The Witcher 3: Wild Hunt", "17 sakin oynadı"),
            ("yilin-yapimi", "Dark", "6 sakinin ortalaması 9,4"),
        ];
        let yap = |(id, ad, neden): (&str, &str, &str), kisi: bool| Odul {
            id: id.into(),
            kisi: kisi.then(|| Kullanici {
                id: "1".into(),
                ad: ad.into(),
                avatar: None,
            }),
            ad: ad.into(),
            kapak: None,
            neden: neden.into(),
        };
        let mut oduller: Vec<Odul> = y.into_iter().take(yapim).map(|o| yap(o, false)).collect();
        oduller.extend(k.into_iter().take(kisi).map(|o| yap(o, true)));
        Toren {
            yil: 2026,
            kesin,
            oduller,
            sakin: 38,
            puan: 1214,
            klip: 56,
            gece: 12,
        }
    }

    #[test]
    fn kart_ve_mesaj() {
        let renkli = |i: usize| {
            let c = [
                [150u32, 40, 40],
                [40, 60, 150],
                [30, 110, 80],
                [150, 110, 40],
            ][i % 4];
            RgbaImage::from_fn(200, 300, |_, y| {
                let k = |j: usize| (c[j] * (420 - y) / 420) as u8;
                Rgba([k(0), k(1), k(2), 255])
            })
        };
        for (n, x) in [toren(6, 2, true), toren(3, 1, false), toren(2, 0, true)]
            .iter()
            .enumerate()
        {
            let r: Vec<_> = (0..x.oduller.len())
                .map(|i| (i % 4 != 3 && n != 1).then(|| renkli(i)))
                .collect();
            let png = ciz(x, &r);
            assert!(image::load_from_memory(&png).is_ok());
            if let Some(d) = std::env::var_os("GMID_ODUL_ORNEK") {
                let _ = std::fs::write(std::path::Path::new(&d).join(format!("odul{n}.png")), png);
            }
        }
        let m = mesaj(&toren(6, 2, true));
        assert!(m["embeds"][0]["description"]
            .as_str()
            .unwrap()
            .contains("<@1>"));
        assert_eq!(m["allowed_mentions"]["parse"], json!([]));
        assert!(mesaj(&toren(3, 1, false))["embeds"][0]["footer"]["text"]
            .as_str()
            .unwrap()
            .contains("31 Aralık"));
    }

    #[test]
    fn uzun_ad_iki_satira_bolunur() {
        let l = iki_satir(
            "The Witcher 3: Wild Hunt Complete Edition Remastered",
            Yazi::Kalin,
            37.0,
            260.0,
        );
        assert_eq!(l.len(), 2);
        assert!(l[1].ends_with('…'));
        assert_eq!(iki_satir("Dark", Yazi::Kalin, 37.0, 260.0), ["Dark"]);
    }
}
