// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Karşılama: sunucuya biri katılınca `#hoş-geldin` kanalına Malikâne kartı (gece mavisi zemin, altın çerçeve,
//! kale silueti, profil resmi altın halkada, "Malikâneye hoş geldin", adı, kaçıncı sakin olduğu ve kâhyanın bir
//! sözü). Altında ilgi alanı rolleri: düğmeye basan rolü alır, yeniden basan bırakır (yanıt yalnız ona görünür).
//! Rol yoksa ilk basışta bot açar. Kanal `/kur yap` ile kurulur; içine kalıcı bir "rolünü seç" paneli konur.

use super::cizim::{self, Yazi, ALTIN, BEYAZ, SOLUK};
use super::Bot;
use image::{Rgba, RgbaImage};
use serde_json::{json, Value};

/// İlgi alanı rolleri: (rol adı, düğmedeki emoji, renk).
pub const ROLLER: [(&str, &str, u32); 8] = [
    ("FPS", "🎯", 0xE05D5D),
    ("Hayatta Kalma", "⛏️", 0x5CC08A),
    ("MMO & RPG", "⚔️", 0xB07CE0),
    ("Strateji", "🧩", 0x4F9DE0),
    ("Rekabetçi", "🏆", 0xE3A13A),
    ("Futbol", "⚽", 0x2A9D8F),
    ("Film & Dizi", "🎬", 0xD9708F),
    ("Müzik", "🎵", 0x8E7CC3),
];

/// Kâhyanın karşılama sözleri (kişiye göre biri seçilir).
const SOZLER: [&str; 6] = [
    "Efendim, kapılar sizin için açıldı. Şömine yanıyor, buyurun.",
    "Hoş geldiniz efendim. Paltonuzu alayım, dostlar salonda.",
    "Efendim, odanız hazır. Oyun masası da, film gecesi de sizi bekliyor.",
    "Buyurun efendim; malikânede herkes biraz oyuncu, biraz dost.",
    "Efendim, çayınız demlendi. Kendinizi evinizde hissedin.",
    "Hoş geldiniz efendim. Bir maç, bir film ya da sadece sohbet: hepsi burada.",
];

pub fn kanal_mi(ad: &str, tur: u64) -> bool {
    let a: String = ad
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    tur == 0
        && [
            "hoşgeldin",
            "hosgeldin",
            "karşılama",
            "karsilama",
            "welcome",
        ]
        .iter()
        .any(|k| a.contains(k))
}

fn soz(id: &str) -> &'static str {
    let n = id
        .bytes()
        .fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize));
    SOZLER[n % SOZLER.len()]
}

/// Rol düğmeleri (iki sıra, dörder).
pub fn dugmeler() -> Value {
    let satir = |r: &[(&str, &str, u32)], bas: usize| {
        json!({ "type": 1, "components": r.iter().enumerate().map(|(i, (ad, emoji, _))| json!({
            "type": 2, "style": 2, "label": ad, "emoji": { "name": emoji },
            "custom_id": format!("karsilama:rol:{}", bas + i),
        })).collect::<Vec<_>>() })
    };
    json!([satir(&ROLLER[..4], 0), satir(&ROLLER[4..], 4)])
}

/// Kartın altındaki mesaj (resim ayrıca eklenir).
pub fn mesaj(uye: &str) -> Value {
    json!({
        "content": format!("<@{uye}> malikâneye hoş geldin! 🏰 Neyle ilgilendiğini seç, sana uygun kanallar ve haberler gelsin:"),
        "allowed_mentions": { "users": [uye] },
        "attachments": [{ "id": 0, "filename": "hos-geldin.png" }],
        "components": dugmeler(),
    })
}

pub const PANEL_BASLIGI: &str = "🏰 Malikâneye hoş geldin";

pub const PANEL_YAZISI: &str = "Efendim, burası Game Mansion In Discord: oyun oynayan, film ve dizi konuşan arkadaşların malikânesi.\n\n**İlgi alanların** girişte seçtiklerinle geldi. Fikrin değişirse aşağıdan ekle ya da çıkar: basınca rolün eklenir, yeniden basınca kalkar. Oyuncu aramada (`/lfg`) ve duyurularda seni bulmamızı kolaylaştırır.\n\nHepsi bir arada: <id:customize>";

/// Kanalın başındaki kalıcı panel (eski üyeler de rol seçebilsin).
pub fn panel_mesaji() -> Value {
    json!({
        "embeds": [{
            "title": PANEL_BASLIGI,
            "description": PANEL_YAZISI,
            "color": 0xE3C270,
        }],
        "components": dugmeler(),
    })
}

/// Düğmeye basılınca: hangi rol (sırası) ve basan kişide şimdiden var mı.
pub fn rol_secimi(d: &Value) -> Option<usize> {
    d["data"]["custom_id"]
        .as_str()?
        .strip_prefix("karsilama:rol:")?
        .parse::<usize>()
        .ok()
        .filter(|i| *i < ROLLER.len())
}

pub fn rol_yaniti(i: usize, eklendi: bool) -> Value {
    let (ad, emoji, _) = ROLLER[i];
    json!({ "type": 4, "data": { "flags": 64, "content": if eklendi {
        format!("{emoji} Efendim, **{ad}** rolünüz eklendi. Bırakmak isterseniz yeniden basmanız yeter.")
    } else {
        format!("{emoji} **{ad}** rolünüz kaldırıldı efendim.")
    } } })
}

/// Kale silueti (siper dişli üç kule); kapsama 0..1.
fn kale(x: f32, y: f32, gen: f32, yuk: f32) -> bool {
    let u = x / gen;
    let taban = yuk;
    let ust = |h: f32| taban - h * yuk;
    let disli = |h: f32, adim: f32| {
        let d = ((x / adim).floor() as i64).rem_euclid(2) == 0;
        y >= ust(h) - if d { 0.06 * yuk } else { 0.0 }
    };
    if (0.0..0.22).contains(&u) || (0.78..1.0).contains(&u) {
        return disli(0.78, gen * 0.04);
    }
    if (0.40..0.60).contains(&u) {
        // Orta kule ve sivri çatı.
        let orta = (u - 0.5).abs() / 0.10;
        if y >= ust(1.0 - orta * 0.18) {
            return true;
        }
        return false;
    }
    disli(0.5, gen * 0.035)
}

/// Karşılama kartı (PNG).
pub fn ciz(ad: &str, uye_id: &str, resim: Option<&RgbaImage>, sira: Option<u64>) -> Vec<u8> {
    const G: u32 = 1100;
    const Y: u32 = 420;
    let mut t = cizim::degrade(G, Y, [0x1A, 0x2B, 0x4F], [0x0E, 0x10, 0x15]);
    // Profil resminin arkasında sıcak altın ışıma, sağ altta kale silueti.
    let (ix, iy) = (200.0f32, 210.0f32);
    for (x, y, p) in t.enumerate_pixels_mut() {
        let d = ((x as f32 - ix).powi(2) + (y as f32 - iy).powi(2)).sqrt();
        let a = (1.0 - d / 340.0).max(0.0).powi(2) * 0.28;
        *p = cizim::karistir(*p, Rgba([0xE3, 0xA8, 0x4A, 255]), a);
        let (kx, ky, kg, kyuk) = (720.0, 262.0, 350.0, 140.0);
        let (lx, ly) = (x as f32 - kx, y as f32 - ky);
        if (0.0..kg).contains(&lx) && (0.0..kyuk).contains(&ly) && kale(lx, ly, kg, kyuk) {
            *p = cizim::karistir(*p, Rgba([0xE3, 0xC2, 0x70, 255]), 0.055);
        }
    }
    // Altın çerçeve (iç çizgi).
    let zemin = t.clone();
    cizim::kutu_renk(
        &mut t,
        16,
        16,
        G - 32,
        Y - 32,
        26.0,
        Rgba([0xE3, 0xC2, 0x70, 150]),
    );
    cizim::kutu(&mut t, 18, 18, G - 36, Y - 36, 24.0, &|x, y| {
        *zemin.get_pixel(x + 18, y + 18)
    });
    // Profil resmi: altın halka.
    let boy = 210u32;
    let (ox, oy) = (
        (ix - boy as f32 / 2.0) as i64,
        (iy - boy as f32 / 2.0) as i64,
    );
    cizim::kutu_renk(
        &mut t,
        ox - 9,
        oy - 9,
        boy + 18,
        boy + 18,
        (boy + 18) as f32 / 2.0,
        ALTIN,
    );
    cizim::kutu_renk(
        &mut t,
        ox - 4,
        oy - 4,
        boy + 8,
        boy + 8,
        (boy + 8) as f32 / 2.0,
        Rgba([0x14, 0x18, 0x22, 255]),
    );
    match resim {
        Some(r) => cizim::yapistir_yuvarlak(&mut t, r, ox, oy, boy, boy as f32 / 2.0),
        None => {
            cizim::kutu_renk(
                &mut t,
                ox,
                oy,
                boy,
                boy,
                boy as f32 / 2.0,
                Rgba([0x34, 0x50, 0x8F, 255]),
            );
            let bas: String = ad
                .chars()
                .next()
                .map(|c| c.to_uppercase().collect())
                .unwrap_or_default();
            cizim::yaz_orta(&mut t, &bas, ix, iy + 34.0, Yazi::Kalin, 96.0, BEYAZ);
        }
    }
    // Yazılar.
    let x0 = 360.0;
    let genis = G as f32 - x0 - 70.0;
    cizim::yaz(
        &mut t,
        "MALİKÂNEYE HOŞ GELDİN",
        x0,
        128.0,
        Yazi::Kalin,
        26.0,
        ALTIN,
    );
    let ad_boy = if cizim::genislik(ad, Yazi::Kalin, 64.0) > genis {
        50.0
    } else {
        64.0
    };
    let ad_k = cizim::sigdir(ad, Yazi::Kalin, ad_boy, genis);
    cizim::yaz(
        &mut t,
        &ad_k,
        x0 + 2.0,
        200.0 + 3.0,
        Yazi::Kalin,
        ad_boy,
        Rgba([0, 0, 0, 140]),
    );
    cizim::yaz(&mut t, &ad_k, x0, 200.0, Yazi::Kalin, ad_boy, BEYAZ);
    // İnce altın ayraç.
    cizim::kutu_renk(&mut t, x0 as i64, 226, 120, 3, 1.5, ALTIN);
    let alt = match sira {
        Some(n) => format!("Malikânenin {n}. sakini"),
        None => "Malikânenin yeni sakini".to_string(),
    };
    cizim::yaz(&mut t, &alt, x0, 272.0, Yazi::Yari, 26.0, BEYAZ);
    let s = cizim::sigdir(
        &format!("\u{201C}{}\u{201D}", soz(uye_id)),
        Yazi::Yari,
        21.0,
        genis,
    );
    cizim::yaz(&mut t, &s, x0, 318.0, Yazi::Yari, 21.0, SOLUK);
    cizim::yaz(
        &mut t,
        "— Kâhya",
        x0,
        350.0,
        Yazi::Yari,
        18.0,
        Rgba([0xC9, 0xA9, 0x5C, 255]),
    );
    cizim::png(t)
}

impl Bot {
    pub(super) fn karsilama(
        &self,
        kanal: &str,
        uye: &str,
        ad: &str,
        resim: Option<String>,
        sira: Option<u64>,
    ) {
        let r = resim.as_deref().and_then(cizim::resim_indir);
        let png = ciz(ad, uye, r.as_ref(), sira);
        let yol = format!("/channels/{kanal}/messages");
        if let Err(e) = self
            .rest
            .iste_dosya("POST", &yol, &mesaj(uye), "hos-geldin.png", &png)
        {
            eprintln!("[bot] Karşılama kartı gönderilemedi: {e}");
        }
    }

    /// İlgi alanı rolü; yoksa açılır.
    pub(super) fn ilgi_rolu(&self, g: &str, i: usize) -> Option<String> {
        let (ad, _, renk) = ROLLER[i];
        let mevcut = self
            .durum()
            .roller
            .iter()
            .find(|(_, r)| r.sunucu == g && r.ad == ad)
            .map(|(k, _)| k.clone());
        mevcut.or_else(|| {
            let govde = json!({ "name": ad, "color": renk, "hoist": false, "mentionable": true, "permissions": "0" });
            self.rest
                .iste("POST", &format!("/guilds/{g}/roles"), Some(&govde))
                .map_err(|e| eprintln!("[bot] Rol açılamadı ({ad}): {e}"))
                .ok()
                .and_then(|v| v["id"].as_str().map(String::from))
        })
    }

    /// Rol düğmesi: rol yoksa açar, kişide varsa kaldırır, yoksa ekler; yanıt yalnız ona görünür.
    pub(super) fn karsilama_rol(&self, d: &Value) {
        let (Some(id), Some(token), Some(g), Some(u), Some(i)) = (
            d["id"].as_str(),
            d["token"].as_str(),
            d["guild_id"].as_str(),
            d["member"]["user"]["id"].as_str(),
            rol_secimi(d),
        ) else {
            return;
        };
        let cevap = match self.ilgi_rolu(g, i) {
            Some(r) => {
                let var = d["member"]["roles"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(r.as_str())));
                let yontem = if var { "DELETE" } else { "PUT" };
                match self
                    .rest
                    .iste(yontem, &format!("/guilds/{g}/members/{u}/roles/{r}"), None)
                {
                    Ok(_) => rol_yaniti(i, !var),
                    Err(e) => hata_yaniti(&e),
                }
            }
            None => hata_yaniti("rol açılamadı"),
        };
        let yol = format!("/interactions/{id}/{token}/callback");
        if let Err(e) = self.rest.iste("POST", &yol, Some(&cevap)) {
            eprintln!("[bot] Rol yanıtı verilemedi: {e}");
        }
    }
}

fn hata_yaniti(e: &str) -> Value {
    json!({ "type": 4, "data": { "flags": 64, "content": format!(
        "Efendim, rolü veremedim ({e}). Botun **Rolleri Yönet** izni olmalı ve rolü bu ilgi rollerinden yukarıda olmalı."
    ) } })
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kanal_ve_dugmeler() {
        assert!(kanal_mi("👋│hoş-geldin", 0));
        assert!(kanal_mi("welcome", 0));
        assert!(!kanal_mi("hoş-geldin", 2));
        assert!(!kanal_mi("genel", 0));
        let d = dugmeler();
        assert_eq!(d.as_array().unwrap().len(), 2);
        assert_eq!(d[1]["components"][3]["custom_id"], "karsilama:rol:7");
        let v = json!({ "data": { "custom_id": "karsilama:rol:3" } });
        assert_eq!(rol_secimi(&v), Some(3));
        assert_eq!(
            rol_secimi(&json!({ "data": { "custom_id": "karsilama:rol:9" } })),
            None
        );
    }

    #[test]
    fn kart_cizilir() {
        let png = ciz("Emirhan", "123", None, Some(42));
        assert!(image::load_from_memory(&png).is_ok());
        if let Ok(yol) = std::env::var("GMID_KARSILAMA_ORNEK") {
            let avatar = image::open("varlik/bot-avatar.png")
                .ok()
                .map(|i| i.to_rgba8());
            let _ = std::fs::write(
                &yol,
                ciz(
                    "Malikâne Sakini Uzun Adlı Biri",
                    "77",
                    avatar.as_ref(),
                    Some(128),
                ),
            );
        }
    }
}
