// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! `/malikane [kişi]`: Malikânem'in (idle oyun) kartı Discord'da: gece manzarasında, kurulan odalarla büyüyen
//! kale; saatlik gelir, depo ve oda seviyeleri. Altında "Topla" düğmesi (yalnız sahibi basabilir): depodaki
//! altın cüzdana geçer, kart yerinde yenilenir. Başkasına bakmak ona malikâne açmaz.

use super::bakiye::binlik;
use super::cizim::{self, Yazi, ALTIN, BEYAZ, SOLUK};
use super::{kayit, lfg, Bot};
use crate::malikane::{Malikane, ODALAR};
use image::{Rgba, RgbaImage};
use serde_json::{json, Value};

const DOSYA: &str = "malikane.png";
/// Uygulamadaki çizimin (600×230) büyütme oranı.
const O: f32 = 1.6;
const G: u32 = 960;
const MANZARA: u32 = 368;
const Y: u32 = 500;

pub fn komut() -> Value {
    json!({
        "name": "malikane",
        "type": 1,
        "description": "Malikânen (ya da başkasınınki): odalar, saatlik altın ve depo",
        "contexts": [0],
        "options": [{ "type": 6, "name": "kişi", "description": "Kimin malikânesi", "required": false }],
    })
}

/// "Topla" düğmesinden malikâne sahibinin kimliği.
pub fn topla_sahibi(d: &Value) -> Option<&str> {
    d["data"]["custom_id"]
        .as_str()?
        .strip_prefix("malikane:topla:")
}

fn renk(h: u32) -> Rgba<u8> {
    Rgba([(h >> 16) as u8, (h >> 8) as u8, h as u8, 255])
}

/// Uygulama çizimindeki koordinatlarla (600×230) şekil: `ic` içindeyse boyanır (kenarlar yumuşak).
fn sekil(t: &mut RgbaImage, k: [f32; 4], c: Rgba<u8>, a: f32, ic: &dyn Fn(f32, f32) -> bool) {
    let [x0, y0, x1, y1] = k.map(|v| v * O);
    for py in y0.max(0.0) as u32..(y1.ceil().max(0.0) as u32).min(MANZARA) {
        for px in x0.max(0.0) as u32..(x1.ceil().max(0.0) as u32).min(G) {
            let mut n = 0;
            for i in 0..9 {
                let (dx, dy) = ((i % 3) as f32 / 3.0 + 0.17, (i / 3) as f32 / 3.0 + 0.17);
                n += ic((px as f32 + dx) / O, (py as f32 + dy) / O) as i32;
            }
            if n > 0 {
                let p = t.get_pixel_mut(px, py);
                *p = cizim::karistir(*p, c, a * n as f32 / 9.0);
            }
        }
    }
}

fn daire(t: &mut RgbaImage, x: f32, y: f32, r: f32, c: Rgba<u8>, a: f32) {
    sekil(t, [x - r, y - r, x + r, y + r], c, a, &|u, v| {
        (u - x).powi(2) + (v - y).powi(2) <= r * r
    });
}

fn dik(t: &mut RgbaImage, x: f32, y: f32, gen: f32, yuk: f32, c: Rgba<u8>) {
    sekil(t, [x, y, x + gen, y + yuk], c, 1.0, &|u, v| {
        u >= x && u <= x + gen && v >= y && v <= y + yuk
    });
}

/// Yarıçapı dışa doğru sönen ışıma.
fn isima(t: &mut RgbaImage, x: f32, y: f32, rx: f32, ry: f32, guc: f32) {
    let (px, py, prx, pry) = (x * O, y * O, rx * O, ry * O);
    for (u, v, p) in t.enumerate_pixels_mut().filter(|(_, v, _)| *v < MANZARA) {
        let d = (((u as f32 - px) / prx).powi(2) + ((v as f32 - py) / pry).powi(2)).sqrt();
        if d < 1.0 {
            *p = cizim::karistir(*p, renk(0xFFCF7A), guc * (1.0 - d).powi(2));
        }
    }
}

/// Kemerli, yanık (ya da karanlık) pencere.
fn pencere(t: &mut RgbaImage, x: f32, y: f32, gen: f32, yuk: f32, yanik: bool) {
    if yanik {
        isima(t, x + gen / 2.0, y + yuk / 2.0, gen * 1.6, yuk * 1.2, 0.5);
    }
    let c = renk(if yanik { 0xFFCF7A } else { 0x1A1E26 });
    let (ox, oy) = ((x * O) as i64, (y * O) as i64);
    let (g, h) = ((gen * O) as u32, (yuk * O) as u32);
    cizim::kutu_renk(t, ox, oy, g, h, gen * O / 2.0, c);
}

/// Mazgallı taş duvar.
fn duvar(t: &mut RgbaImage, x: f32, y: f32, gen: f32, disler: &[f32], dis: (f32, f32)) {
    dik(t, x, y, gen, 196.0 - y, renk(0x3C414C));
    for d in disler {
        dik(t, x + d, y - dis.1, dis.0, dis.1, renk(0x4A4F5C));
    }
}

fn manzara(t: &mut RgbaImage, m: &Malikane) {
    let [mutfak, mahzen, kutup, sinema, oyun, kule] = m.seviye;
    let toplam: i64 = m.seviye.iter().sum();
    for i in 0..34u32 {
        let (x, y) = (((i * 173) % 600) as f32, (8 + (i * 97) % 110) as f32);
        daire(t, x, y, if i % 5 == 0 { 1.5 } else { 0.9 }, BEYAZ, 0.75);
    }
    daire(t, 552.0, 34.0, 16.0, renk(0xF6EDD0), 1.0);
    daire(t, 558.0, 28.0, 14.0, renk(0x0E1830), 0.95);
    let tepe =
        |u: f32, taban: f32, yuk: f32| taban - yuk * (u / 600.0 * std::f32::consts::PI).sin();
    sekil(
        t,
        [0.0, 160.0, 600.0, 230.0],
        renk(0x14241C),
        1.0,
        &|u, v| v >= tepe(u, 196.0, 18.0),
    );
    isima(
        t,
        330.0,
        186.0,
        230.0,
        48.0,
        (0.25 + toplam as f32 * 0.015).min(0.6),
    );
    // Kale, adın altında kalmasın diye biraz sağda.
    let k = 40.0;
    if kule > 0 {
        let ust = 150.0 - kule as f32 * 8.0;
        dik(t, 452.0 + k, ust, 30.0, 196.0 - ust, renk(0x3C414C));
        sekil(
            t,
            [447.0 + k, ust - 30.0, 487.0 + k, ust],
            renk(0x6B2A33),
            1.0,
            &|u, v| (u - 467.0 - k).abs() <= (v - ust + 30.0) * 20.0 / 30.0,
        );
        dik(t, 466.3 + k, ust - 48.0, 1.5, 18.0, ALTIN);
        sekil(
            t,
            [467.0 + k, ust - 48.0, 484.0 + k, ust - 37.0],
            ALTIN,
            1.0,
            &|u, v| (v - ust + 42.5).abs() <= 5.5 * (1.0 - (u - 467.0 - k) / 17.0),
        );
        pencere(t, 462.0 + k, ust + 14.0, 10.0, 14.0, true);
    }
    if kutup > 0 {
        duvar(t, 168.0 + k, 126.0, 76.0, &[10.0, 32.0, 54.0], (10.0, 8.0));
        for i in 0..6 {
            let (x, y) = (178.0 + (i % 3) as f32 * 20.0, 140.0 + (i / 3) as f32 * 26.0);
            pencere(t, x + k, y, 10.0, 16.0, i < kutup);
        }
    }
    if sinema > 0 {
        duvar(t, 356.0 + k, 126.0, 74.0, &[10.0, 32.0, 54.0], (10.0, 8.0));
        let (ox, oy) = (((366.0 + k) * O) as i64, (150.0 * O) as i64);
        cizim::kutu_renk(t, ox - 2, oy - 2, 84, 36, 6.0, ALTIN);
        cizim::kutu_renk(t, ox, oy, 80, 32, 5.0, renk(0x2A0D12));
        cizim::yaz_orta(
            t,
            "SİNEMA",
            ox as f32 + 40.0,
            oy as f32 + 21.0,
            Yazi::Kalin,
            14.0,
            ALTIN,
        );
        for i in 0..9 {
            daire(
                t,
                368.0 + k + i as f32 * 5.8,
                146.0,
                1.5,
                renk(0xFFE3A0),
                1.0,
            );
        }
        dik(t, 381.0 + k, 176.0, 20.0, 20.0, renk(0xE0B66C));
    }
    // Ana bina (altın kubbe ve baca arkasında kalır).
    if mutfak > 0 {
        dik(t, 324.0 + k, 62.0, 12.0, 32.0, renk(0x33373F));
        for (dx, y, r, a) in [
            (2.0, 54.0, 5.0, 0.4),
            (6.0, 43.0, 7.0, 0.28),
            (12.0, 30.0, 9.0, 0.16),
        ] {
            daire(t, 330.0 + k + dx, y, r, renk(0xC8CDD7), a);
        }
    }
    duvar(t, 244.0 + k, 92.0, 104.0, &[12.0, 38.0, 64.0], (12.0, 12.0));
    if oyun > 0 {
        sekil(
            t,
            [262.0 + k, 60.0, 338.0 + k, 92.0],
            renk(0xC9A14A),
            1.0,
            &|u, v| ((u - 300.0 - k) / 38.0).powi(2) + ((v - 92.0) / 30.0).powi(2) <= 1.0,
        );
        dik(t, 299.0 + k, 50.0, 2.0, 13.0, ALTIN);
        daire(t, 300.0 + k, 48.0, 3.0, renk(0xFFE9A8), 1.0);
    }
    for i in 0..4 {
        pencere(
            t,
            258.0 + k + i as f32 * 22.0,
            110.0,
            10.0,
            18.0,
            toplam > i,
        );
    }
    let kapi = |t: &mut RgbaImage, x: f32, y: f32, gen: f32, c: Rgba<u8>| {
        let r = gen / 2.0;
        sekil(t, [x, y, x + gen, 196.0], c, 1.0, &|u, v| {
            v >= y + r || (u - x - r).powi(2) + (v - y - r).powi(2) <= r * r
        });
    };
    kapi(t, 284.0 + k, 150.0, 32.0, renk(0x3B2412));
    daire(t, 309.0 + k, 182.0, 2.0, ALTIN, 1.0);
    if mahzen > 0 {
        kapi(t, 250.0 + k, 174.0, 16.0, renk(0x7A4E26));
        kapi(t, 251.5 + k, 175.5, 13.0, renk(0x2A1A0E));
        isima(t, 274.0 + k, 174.0, 14.0, 14.0, 0.6);
        dik(t, 272.0 + k, 171.0, 4.0, 6.0, renk(0xFFCF7A));
    }
}

/// Malikâne kartı (PNG).
pub fn ciz(ad: &str, m: &Malikane, t_ms: i64) -> Vec<u8> {
    let mut t = RgbaImage::from_pixel(G, Y, renk(0x15181E));
    let gok = cizim::degrade(G, MANZARA, [0x0B, 0x13, 0x26], [0x1E, 0x2B, 0x4A]);
    image::imageops::replace(&mut t, &gok, 0, 0);
    manzara(&mut t, m);
    // Sol üst: kimin malikânesi, gelir ve depo.
    cizim::yaz(&mut t, "MALİKÂNE", 32.0, 48.0, Yazi::Kalin, 17.0, ALTIN);
    let ad = cizim::sigdir(ad, Yazi::Kalin, 34.0, 300.0);
    cizim::yaz(
        &mut t,
        &ad,
        33.5,
        90.0,
        Yazi::Kalin,
        34.0,
        Rgba([0, 0, 0, 150]),
    );
    cizim::yaz(&mut t, &ad, 32.0, 88.0, Yazi::Kalin, 34.0, BEYAZ);
    let gelir = format!("Saatte +{} altın", binlik(m.saatlik()));
    cizim::yaz(&mut t, &gelir, 32.0, 122.0, Yazi::Yari, 19.0, ALTIN);
    let gorkem = format!("Görkem {}", binlik(m.gorkem));
    cizim::yaz(&mut t, &gorkem, 32.0, 148.0, Yazi::Yari, 16.0, SOLUK);
    // Depo çubuğu (manzaranın altında, tam genişlik).
    let (biriken, depo) = (m.biriken(t_ms), m.saatlik() * m.depo_ms() / 3_600_000);
    let oran = if depo > 0 {
        biriken as f32 / depo as f32
    } else {
        0.0
    };
    let gen = G - 64;
    cizim::kutu_renk(&mut t, 32, 384, gen, 30, 15.0, renk(0x262A31));
    let dolu = (gen as f32 * oran) as u32;
    if dolu >= 30 {
        cizim::kutu_renk(&mut t, 32, 384, dolu, 30, 15.0, renk(0xB8892A));
    }
    let depo_yazi = format!("Depo {} / {}", binlik(biriken), binlik(depo));
    cizim::yaz_orta(
        &mut t,
        &depo_yazi,
        G as f32 / 2.0,
        405.0,
        Yazi::Kalin,
        17.0,
        BEYAZ,
    );
    // Oda seviyeleri.
    let hucre = gen as f32 / ODALAR.len() as f32;
    for (i, ((_, oda, ..), s)) in ODALAR.iter().zip(m.seviye).enumerate() {
        let x = 32.0 + hucre * (i as f32 + 0.5);
        let c = if s > 0 { ALTIN } else { SOLUK };
        let sev = if s > 0 { s.to_string() } else { "–".into() };
        cizim::yaz_orta(&mut t, &sev, x, 452.0, Yazi::Kalin, 24.0, c);
        let oda = cizim::sigdir(oda, Yazi::Yari, 15.0, hucre - 8.0);
        cizim::yaz_orta(&mut t, &oda, x, 478.0, Yazi::Yari, 15.0, SOLUK);
    }
    cizim::png(t)
}

/// Kartın mesajı (resim ayrıca eklenir).
fn mesaj(kim: &str, ad: &str, resim: Option<String>, toplanan: Option<i64>) -> Value {
    let yazi = match toplanan {
        Some(0) => "Depo şimdilik boş, efendim. Ocak yanıyor, birazdan dolar.".to_string(),
        Some(n) => format!("🪙 **+{}** altın kasanıza kondu, efendim.", binlik(n)),
        None => format!("<@{kim}> malikânesine buyurun, efendim."),
    };
    kayit::yazar(
        json!({
            "embeds": [{
                "color": super::oda::RENK,
                "description": yazi,
                "image": { "url": format!("attachment://{DOSYA}") },
                "footer": { "text": "Odaları GMID Tool → Altın Salonu → Malikânem'den geliştirirsin" },
            }],
            "attachments": [{ "id": 0, "filename": DOSYA }],
            "allowed_mentions": { "parse": [] },
            "components": [{ "type": 1, "components": [{
                "type": 2, "style": 1, "label": "Topla", "emoji": { "name": "🪙" },
                "custom_id": format!("malikane:topla:{kim}"),
            }] }],
        }),
        ad,
        resim,
    )
}

impl Bot {
    /// `/malikane` (yeni kart) ya da "Topla" düğmesi (kart yerinde yenilenir).
    pub(super) fn malikane(&self, d: &Value) {
        let (Some(id), Some(token), Some(basan)) = (
            d["id"].as_str(),
            d["token"].as_str(),
            d["member"]["user"]["id"].as_str(),
        ) else {
            return;
        };
        let topla = topla_sahibi(d);
        let hedef = d["data"]["options"][0]["value"].as_str();
        let kim = topla.or(hedef).unwrap_or(basan);
        let k = match hedef {
            Some(h) => &d["data"]["resolved"]["users"][h],
            None => &d["member"]["user"],
        };
        let ad = k["global_name"]
            .as_str()
            .or(k["username"].as_str())
            .unwrap_or("Üye");
        let yol = format!("/interactions/{id}/{token}/callback");
        let sonuc = match self.malikane_durumu(kim, basan, topla.is_some()) {
            Ok((m, toplanan, t)) => {
                let tur = if topla.is_some() { 7 } else { 4 };
                let govde =
                    json!({ "type": tur, "data": mesaj(kim, ad, kayit::avatar(k), toplanan) });
                self.rest
                    .iste_dosya("POST", &yol, &govde, DOSYA, &ciz(ad, &m, t))
            }
            Err(neden) => self.rest.iste("POST", &yol, Some(&lfg::gizli(neden))),
        };
        if let Err(e) = sonuc {
            eprintln!("[bot] Malikâne kartı gönderilemedi: {e}");
        }
    }

    fn malikane_durumu(
        &self,
        kim: &str,
        basan: &str,
        topla: bool,
    ) -> Result<(Malikane, Option<i64>, i64), &'static str> {
        const OLMADI: &str = "Malikâne şu an okunamadı, efendim.";
        if topla && kim != basan {
            return Err(
                "Bu depo size ait değil, efendim. Kendi malikâneniz için `/malikane` yazın.",
            );
        }
        let db = self.s.db();
        let t = crate::db::simdi();
        let mut toplanan = None;
        if topla {
            if db.yasak(kim, t).map_err(|_| OLMADI)?.is_some() {
                return Err(
                    "Altın Salonu'ndan uzaklaştırıldınız, efendim; şimdilik altın toplayamazsınız.",
                );
            }
            toplanan = Some(db.malikane_topla(kim, t).map_err(|_| OLMADI)?.0);
        }
        match db.malikane_oku(kim).map_err(|_| OLMADI)? {
            Some(m) => Ok((m, toplanan, t)),
            None if kim == basan => Err("Malikâneniz henüz açılmadı, efendim. GMID Tool'da Discord ile giriş yapıp Altın Salonu → Malikânem'e bir kez uğrayın."),
            None => Err("Bu kişinin malikânesi henüz yok, efendim."),
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn ornek(seviye: [i64; 6]) -> Malikane {
        Malikane {
            seviye,
            son: 0,
            gorkem: 48_200,
        }
    }

    #[test]
    fn dugme_ve_mesaj() {
        let d = json!({ "data": { "custom_id": "malikane:topla:42" } });
        assert_eq!(topla_sahibi(&d), Some("42"));
        assert_eq!(
            topla_sahibi(&json!({ "data": { "custom_id": "muzik:dur" } })),
            None
        );
        let v = mesaj("42", "Ali", None, Some(1_250));
        assert!(v["embeds"][0]["description"]
            .as_str()
            .unwrap()
            .contains("+1.250"));
        assert_eq!(
            v["components"][0]["components"][0]["custom_id"],
            "malikane:topla:42"
        );
    }

    #[test]
    fn kart_cizilir() {
        for s in [[1, 0, 0, 0, 0, 0], [20, 20, 20, 20, 20, 10]] {
            assert!(image::load_from_memory(&ciz("Ali", &ornek(s), 7_200_000)).is_ok());
        }
        if let Ok(yol) = std::env::var("GMID_MALIKANE_ORNEK") {
            let _ = std::fs::write(
                yol,
                ciz("Emirhan", &ornek([6, 3, 4, 1, 1, 3]), 4 * 3_600_000),
            );
        }
    }
}
