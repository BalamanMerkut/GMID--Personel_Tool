// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Kart resimleri için ortak çizim: yazı (Montserrat, SIL OFL), yumuşak kenarlı yuvarlak kare, degrade,
//! resim yapıştırma, PNG'ye yazma ve adresten resim indirme (bellekte önbellekli).

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::{imageops, Rgba, RgbaImage};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

static KALIN: &[u8] = include_bytes!("../../varlik/yazi/Montserrat-ExtraBold.ttf");
static YARI: &[u8] = include_bytes!("../../varlik/yazi/Montserrat-SemiBold.ttf");

pub const ALTIN: Rgba<u8> = Rgba([0xE3, 0xC2, 0x70, 255]);
pub const BEYAZ: Rgba<u8> = Rgba([0xF2, 0xF3, 0xF5, 255]);
pub const SOLUK: Rgba<u8> = Rgba([0xB5, 0xBA, 0xC1, 255]);

#[derive(Clone, Copy)]
pub enum Yazi {
    Kalin,
    Yari,
}

fn yazi_tipi(y: Yazi) -> &'static FontRef<'static> {
    static K: OnceLock<FontRef<'static>> = OnceLock::new();
    static Y: OnceLock<FontRef<'static>> = OnceLock::new();
    match y {
        Yazi::Kalin => K.get_or_init(|| FontRef::try_from_slice(KALIN).expect("yazı tipi")),
        Yazi::Yari => Y.get_or_init(|| FontRef::try_from_slice(YARI).expect("yazı tipi")),
    }
}

pub fn karistir(alt: Rgba<u8>, ust: Rgba<u8>, a: f32) -> Rgba<u8> {
    let a = (a * ust[3] as f32 / 255.0).clamp(0.0, 1.0);
    let ao = alt[3] as f32 / 255.0;
    let out = a + ao * (1.0 - a);
    if out <= 0.0 {
        return Rgba([0, 0, 0, 0]);
    }
    let k = |i: usize| ((ust[i] as f32 * a + alt[i] as f32 * ao * (1.0 - a)) / out).round() as u8;
    Rgba([k(0), k(1), k(2), (out * 255.0).round() as u8])
}

fn nokta(t: &mut RgbaImage, x: i64, y: i64, c: Rgba<u8>, a: f32) {
    if x >= 0 && y >= 0 && (x as u32) < t.width() && (y as u32) < t.height() && a > 0.0 {
        let p = t.get_pixel_mut(x as u32, y as u32);
        *p = karistir(*p, c, a);
    }
}

/// Yazının genişliği (px).
pub fn genislik(metin: &str, y: Yazi, boy: f32) -> f32 {
    let f = yazi_tipi(y).as_scaled(PxScale::from(boy));
    let mut g = 0.0;
    let mut once = None;
    for c in metin.chars() {
        let id = f.glyph_id(c);
        if let Some(o) = once {
            g += f.kern(o, id);
        }
        g += f.h_advance(id);
        once = Some(id);
    }
    g
}

/// Yazıyı `boy` px ile `max` genişliğe sığacak kadar kısaltır ("…").
pub fn sigdir(metin: &str, y: Yazi, boy: f32, max: f32) -> String {
    if genislik(metin, y, boy) <= max {
        return metin.to_string();
    }
    let mut s: Vec<char> = metin.chars().collect();
    while !s.is_empty() {
        s.pop();
        let aday: String = s.iter().collect::<String>().trim_end().to_string() + "…";
        if genislik(&aday, y, boy) <= max {
            return aday;
        }
    }
    String::new()
}

/// Yazı yazar; `x` sol kenar, `taban` satır tabanı.
pub fn yaz(t: &mut RgbaImage, metin: &str, x: f32, taban: f32, y: Yazi, boy: f32, c: Rgba<u8>) {
    let font = yazi_tipi(y);
    let f = font.as_scaled(PxScale::from(boy));
    let mut kalem = x;
    let mut once = None;
    for ch in metin.chars() {
        let id = f.glyph_id(ch);
        if let Some(o) = once {
            kalem += f.kern(o, id);
        }
        let g = id.with_scale_and_position(PxScale::from(boy), ab_glyph::point(kalem, taban));
        kalem += f.h_advance(id);
        once = Some(id);
        if let Some(o) = font.outline_glyph(g) {
            let b = o.px_bounds();
            o.draw(|gx, gy, a| {
                nokta(
                    t,
                    b.min.x as i64 + gx as i64,
                    b.min.y as i64 + gy as i64,
                    c,
                    a,
                )
            });
        }
    }
}

/// Ortalanmış yazı (`orta` yatay merkez).
pub fn yaz_orta(
    t: &mut RgbaImage,
    metin: &str,
    orta: f32,
    taban: f32,
    y: Yazi,
    boy: f32,
    c: Rgba<u8>,
) {
    let g = genislik(metin, y, boy);
    yaz(t, metin, orta - g / 2.0, taban, y, boy, c);
}

/// Gölgeli yazı (koyu zemin üstünde okunaklı).
pub fn yaz_golgeli(
    t: &mut RgbaImage,
    metin: &str,
    orta: f32,
    taban: f32,
    y: Yazi,
    boy: f32,
    c: Rgba<u8>,
) {
    let g = genislik(metin, y, boy);
    let golge = Rgba([0, 0, 0, 150]);
    yaz(t, metin, orta - g / 2.0 + 2.0, taban + 3.0, y, boy, golge);
    yaz(t, metin, orta - g / 2.0, taban, y, boy, c);
}

/// (x, y) noktası köşeleri yuvarlatılmış dikdörtgende mi? 0..1 kapsama.
pub fn kapsama(x: f32, y: f32, gen: f32, yuk: f32, r: f32) -> f32 {
    let cx = x.clamp(r, gen - r);
    let cy = y.clamp(r, yuk - r);
    let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
    (r - d + 0.5).clamp(0.0, 1.0)
}

/// Yuvarlatılmış dikdörtgen; renk her nokta için `doldur(x, y)`.
pub fn kutu(
    t: &mut RgbaImage,
    ox: i64,
    oy: i64,
    gen: u32,
    yuk: u32,
    r: f32,
    doldur: &dyn Fn(u32, u32) -> Rgba<u8>,
) {
    for y in 0..yuk {
        for x in 0..gen {
            let a = kapsama(x as f32 + 0.5, y as f32 + 0.5, gen as f32, yuk as f32, r);
            if a > 0.0 {
                nokta(t, ox + x as i64, oy + y as i64, doldur(x, y), a);
            }
        }
    }
}

/// Düz renkli yuvarlatılmış dikdörtgen.
pub fn kutu_renk(t: &mut RgbaImage, ox: i64, oy: i64, gen: u32, yuk: u32, r: f32, c: Rgba<u8>) {
    kutu(t, ox, oy, gen, yuk, r, &|_, _| c);
}

/// Resmi `boy`a sığdırıp (oranı koruyarak) ortalı yapıştırır.
pub fn yapistir_sigdir(t: &mut RgbaImage, r: &RgbaImage, ox: i64, oy: i64, boy: u32) {
    let (w, h) = r.dimensions();
    if w == 0 || h == 0 {
        return;
    }
    let o = boy as f32 / w.max(h) as f32;
    let (nw, nh) = (
        ((w as f32 * o).round() as u32).max(1),
        ((h as f32 * o).round() as u32).max(1),
    );
    let k = imageops::resize(r, nw, nh, imageops::FilterType::Lanczos3);
    let (dx, dy) = ((boy - nw) as i64 / 2, (boy - nh) as i64 / 2);
    for (x, y, p) in k.enumerate_pixels() {
        nokta(t, ox + dx + x as i64, oy + dy + y as i64, *p, 1.0);
    }
}

/// Resmi kare olarak keser, `boy`a ölçekler, köşelerini yuvarlar.
pub fn yapistir_yuvarlak(
    t: &mut RgbaImage,
    r: &RgbaImage,
    ox: i64,
    oy: i64,
    boy: u32,
    yaricap: f32,
) {
    let (w, h) = r.dimensions();
    let k = w.min(h);
    if k == 0 {
        return;
    }
    let kirp = imageops::crop_imm(r, (w - k) / 2, (h - k) / 2, k, k).to_image();
    let rs = imageops::resize(&kirp, boy, boy, imageops::FilterType::Triangle);
    kutu(t, ox, oy, boy, boy, yaricap, &|x, y| *rs.get_pixel(x, y));
}

/// Resmi `gen`×`yuk` kutuyu dolduracak şekilde ortadan keser, ölçekler, köşelerini yuvarlar.
pub fn yapistir_kapla(
    t: &mut RgbaImage,
    r: &RgbaImage,
    ox: i64,
    oy: i64,
    gen: u32,
    yuk: u32,
    yaricap: f32,
) {
    let k = kapla(r, gen, yuk);
    kutu(t, ox, oy, gen, yuk, yaricap, &|x, y| *k.get_pixel(x, y));
}

/// Resmi kutuyu dolduracak şekilde keser ve ölçekler.
pub fn kapla(r: &RgbaImage, gen: u32, yuk: u32) -> RgbaImage {
    let (w, h) = r.dimensions();
    if w == 0 || h == 0 {
        return RgbaImage::from_pixel(gen, yuk, Rgba([0x30, 0x30, 0x30, 255]));
    }
    let hedef = gen as f32 / yuk as f32;
    let (kw, kh) = if w as f32 / h as f32 > hedef {
        (((h as f32 * hedef) as u32).max(1), h)
    } else {
        (w, ((w as f32 / hedef) as u32).max(1))
    };
    let kirp = imageops::crop_imm(r, (w - kw) / 2, (h - kh) / 2, kw, kh).to_image();
    imageops::resize(&kirp, gen, yuk, imageops::FilterType::Triangle)
}

/// Dikey degrade zemin.
pub fn degrade(gen: u32, yuk: u32, ust: [u8; 3], alt: [u8; 3]) -> RgbaImage {
    RgbaImage::from_fn(gen, yuk, |_, y| {
        let o = y as f32 / (yuk.max(2) - 1) as f32;
        let k = |i: usize| (ust[i] as f32 * (1.0 - o) + alt[i] as f32 * o).round() as u8;
        Rgba([k(0), k(1), k(2), 255])
    })
}

pub fn png(t: RgbaImage) -> Vec<u8> {
    let mut v = Vec::new();
    let _ = image::DynamicImage::ImageRgba8(t)
        .write_to(&mut std::io::Cursor::new(&mut v), image::ImageFormat::Png);
    v
}

/// Fotoğraflı afişler için (PNG'nin yaklaşık onda biri boyutunda).
pub fn jpg(t: RgbaImage) -> Vec<u8> {
    let mut v = Vec::new();
    let rgb = image::DynamicImage::ImageRgba8(t).to_rgb8();
    let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut v, 90).encode_image(&rgb);
    v
}

/// Adresten resim (en çok 6 MB). Bellekte tutulur; 300'ü geçince önbellek boşalır.
pub fn resim_indir(adres: &str) -> Option<RgbaImage> {
    static ONBELLEK: Mutex<Option<HashMap<String, RgbaImage>>> = Mutex::new(None);
    if let Some(r) = ONBELLEK.lock().ok()?.as_ref().and_then(|m| m.get(adres)) {
        return Some(r.clone());
    }
    let ajan: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(10)))
        .build()
        .into();
    let mut c = ajan.get(adres).call().ok()?;
    let b = c
        .body_mut()
        .with_config()
        .limit(6 << 20)
        .read_to_vec()
        .ok()?;
    let r = image::load_from_memory(&b).ok()?.to_rgba8();
    let mut m = ONBELLEK.lock().ok()?;
    let m = m.get_or_insert_with(HashMap::new);
    if m.len() > 300 {
        m.clear();
    }
    m.insert(adres.to_string(), r.clone());
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yazi_ve_kutu() {
        assert!(genislik("Galatasaray", Yazi::Kalin, 30.0) > genislik("GS", Yazi::Kalin, 30.0));
        let s = sigdir("Çok uzun bir takım adı burada", Yazi::Yari, 20.0, 120.0);
        assert!(s.ends_with('…') && genislik(&s, Yazi::Yari, 20.0) <= 120.0);
        let mut t = RgbaImage::from_pixel(200, 60, Rgba([0, 0, 0, 255]));
        yaz(&mut t, "Şğİ 2–1", 10.0, 45.0, Yazi::Kalin, 40.0, BEYAZ);
        assert!(t.pixels().any(|p| p[0] > 200));
        kutu_renk(&mut t, 0, 0, 20, 20, 8.0, ALTIN);
        assert_eq!(*t.get_pixel(10, 10), ALTIN);
    }
}
