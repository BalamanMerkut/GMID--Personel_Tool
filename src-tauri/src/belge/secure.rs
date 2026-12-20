// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! PDF sıkıştırma ve şifre (lopdf; harici program yok).
//!
//! Sıkıştırma: büyük resimler küçültülüp JPEG olarak yeniden yazılır (yalnız küçülürse),
//! sonra akışlar sıkıştırılır, kullanılmayan nesneler atılır, nesne akışlarıyla kaydedilir.
//! Şifre: AES-256 (PDF 2.0 / Acrobat X+). Açma şifresi tüm okuyucularda sorulur.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use image::{DynamicImage, ImageEncoder};
use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
use lopdf::{Document, EncryptionState, EncryptionVersion, Object, Permissions, SaveOptions};

/// Sıkıştırma düzeyi: (resmin uzun kenarı en çok, JPEG kalitesi).
fn level(l: &str) -> (u32, u8) {
    match l {
        "az" => (2400, 85),
        "cok" => (1300, 60),
        _ => (1800, 72),
    }
}

fn load(input: &Path) -> Result<Document, String> {
    let doc = Document::load(input).map_err(|e| friendly(&e.to_string()))?;
    if doc.is_encrypted() || doc.encryption_state.is_some() {
        return Err(
            "Bu PDF şifreli ya da korumalı. Önce \"Şifreyi kaldır\" ile şifresini aç.".into(),
        );
    }
    Ok(doc)
}

fn friendly(e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("password") || l.contains("decrypt") {
        "Bu PDF şifreli. Önce \"Şifreyi kaldır\" ile şifresini aç.".into()
    } else {
        format!("PDF okunamadı: {e}")
    }
}

/// Filtre listesi (tek ad ya da dizi).
fn filters(o: Option<&Object>) -> Vec<Vec<u8>> {
    match o {
        Some(Object::Name(n)) => vec![n.clone()],
        Some(Object::Array(a)) => a
            .iter()
            .filter_map(|f| f.as_name().ok().map(|n| n.to_vec()))
            .collect(),
        _ => vec![],
    }
}

/// Son filtreden önceki katmanları (ASCII85, Flate…) açar.
fn peel(s: &lopdf::Stream, keep_last: bool) -> Option<Vec<u8>> {
    let mut f = filters(s.dict.get(b"Filter").ok());
    if keep_last {
        f.pop();
    }
    if f.is_empty() {
        return Some(s.content.clone());
    }
    let mut t = s.clone();
    t.dict.remove(b"DecodeParms");
    t.dict.set(
        "Filter",
        Object::Array(f.into_iter().map(Object::Name).collect()),
    );
    if !keep_last {
        if let Ok(p) = s.dict.get(b"DecodeParms") {
            t.dict.set("DecodeParms", p.clone());
        }
    }
    t.decompressed_content().ok()
}

/// Renk uzayının bileşen sayısı (1 gri, 3 RGB); desteklenmeyen (CMYK, Indexed, Lab…) için None.
fn components(doc: &Document, cs: Option<&Object>) -> Option<u8> {
    let cs = match cs? {
        Object::Reference(r) => doc.get_object(*r).ok()?,
        o => o,
    };
    match cs {
        Object::Name(n) if n == b"DeviceRGB" => Some(3),
        Object::Name(n) if n == b"DeviceGray" => Some(1),
        Object::Array(a)
            if a.len() == 2 && matches!(&a[0], Object::Name(n) if n == b"ICCBased") =>
        {
            let s = match &a[1] {
                Object::Reference(r) => doc.get_object(*r).ok()?,
                o => o,
            };
            match s.as_stream().ok()?.dict.get(b"N").ok()?.as_i64().ok()? {
                1 => Some(1),
                3 => Some(3),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Tek bir resim akışını küçültür; küçülmezse ya da desteklenmiyorsa None.
fn shrink(doc: &Document, s: &lopdf::Stream, max: u32, q: u8) -> Option<(Vec<u8>, u32, u32, u8)> {
    let d = &s.dict;
    if !matches!(d.get(b"Subtype"), Ok(Object::Name(n)) if n == b"Image") {
        return None;
    }
    if d.get(b"ImageMask")
        .and_then(Object::as_bool)
        .unwrap_or(false)
        || d.has(b"Decode")
        || d.has(b"Mask")
        || d.get(b"BitsPerComponent")
            .and_then(Object::as_i64)
            .unwrap_or(0)
            != 8
    {
        return None;
    }
    let n = components(doc, d.get(b"ColorSpace").ok())?;
    let w = d.get(b"Width").and_then(Object::as_i64).ok()? as u32;
    let h = d.get(b"Height").and_then(Object::as_i64).ok()? as u32;
    if w < 64 || h < 64 {
        return None;
    }
    let fl = filters(d.get(b"Filter").ok());
    let big = w.max(h) > max;
    let img: DynamicImage = match fl.last().map(|v| v.as_slice()) {
        Some(b"DCTDecode") => {
            image::load_from_memory_with_format(&peel(s, true)?, image::ImageFormat::Jpeg).ok()?
        }
        // Kayıpsız (çoğu zaman ekran görüntüsü): yalnız gerçekten büyükse JPEG'e çevrilir.
        Some(b"FlateDecode") | Some(b"ASCII85Decode") | Some(b"LZWDecode") | None if big => {
            let raw = peel(s, false)?;
            if raw.len() < (w * h * n as u32) as usize {
                return None;
            }
            if n == 3 {
                DynamicImage::ImageRgb8(image::RgbImage::from_raw(
                    w,
                    h,
                    raw[..(w * h * 3) as usize].to_vec(),
                )?)
            } else {
                DynamicImage::ImageLuma8(image::GrayImage::from_raw(
                    w,
                    h,
                    raw[..(w * h) as usize].to_vec(),
                )?)
            }
        }
        _ => return None,
    };
    let img = if big {
        let f = max as f32 / w.max(h) as f32;
        img.resize_exact(
            ((w as f32 * f).round() as u32).max(1),
            ((h as f32 * f).round() as u32).max(1),
            image::imageops::FilterType::Triangle,
        )
    } else {
        img
    };
    let (img, n) = if n == 1 {
        (DynamicImage::ImageLuma8(img.to_luma8()), 1)
    } else {
        (DynamicImage::ImageRgb8(img.to_rgb8()), 3)
    };
    let mut out = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, q);
    enc.write_image(
        img.as_bytes(),
        img.width(),
        img.height(),
        img.color().into(),
    )
    .ok()?;
    // Yeniden kodlama %10'dan az kazandırıyorsa dokunma (kaliteyi boşuna düşürme).
    if out.len() * 10 >= s.content.len() * 9 {
        return None;
    }
    Some((out, img.width(), img.height(), n))
}

/// PDF'yi küçültür; (önceki, sonraki) bayt döner. Küçülmezse hata.
pub fn compress(
    input: &Path,
    out: &Path,
    lvl: &str,
    tick: &dyn Fn(f32),
) -> Result<(u64, u64), String> {
    let before = std::fs::metadata(input).map_err(|e| e.to_string())?.len();
    let mut doc = load(input)?;
    let (max, q) = level(lvl);
    let ids: Vec<_> = doc
        .objects
        .iter()
        .filter(|(_, o)| matches!(o, Object::Stream(s) if matches!(s.dict.get(b"Subtype"), Ok(Object::Name(n)) if n == b"Image")))
        .map(|(id, _)| *id)
        .collect();
    let total = ids.len().max(1);
    for (i, id) in ids.iter().enumerate() {
        let new = match doc.objects.get(id) {
            Some(Object::Stream(s)) => shrink(&doc, s, max, q),
            _ => None,
        };
        if let (Some((bytes, w, h, n)), Some(Object::Stream(s))) = (new, doc.objects.get_mut(id)) {
            let d = &mut s.dict;
            d.set("Filter", Object::Name(b"DCTDecode".to_vec()));
            d.remove(b"DecodeParms");
            d.set("Width", w as i64);
            d.set("Height", h as i64);
            d.set("BitsPerComponent", 8);
            d.set(
                "ColorSpace",
                Object::Name(if n == 1 {
                    b"DeviceGray".to_vec()
                } else {
                    b"DeviceRGB".to_vec()
                }),
            );
            s.allows_compression = false;
            s.set_content(bytes);
        }
        tick(0.85 * (i + 1) as f32 / total as f32);
    }
    doc.compress();
    doc.prune_objects();
    doc.delete_zero_length_streams();
    doc.renumber_objects();
    let mut buf = Vec::new();
    doc.save_with_options(
        &mut buf,
        SaveOptions::builder()
            .use_object_streams(true)
            .use_xref_streams(true)
            .compression_level(9)
            .build(),
    )
    .map_err(|e| format!("PDF yazılamadı: {e}"))?;
    let after = buf.len() as u64;
    if after * 100 >= before * 97 {
        return Err(
            "Bu PDF zaten sıkıştırılmış; daha fazla küçültülemedi. Daha güçlü düzey seçebilirsin."
                .into(),
        );
    }
    std::fs::write(out, &buf).map_err(|e| format!("Dosya yazılamadı: {e}"))?;
    tick(1.0);
    Ok((before, after))
}

/// AES-256 ile açma şifresi koyar.
pub fn protect(input: &Path, out: &Path, password: &str) -> Result<(), String> {
    if password.chars().count() < 4 {
        return Err("Şifre en az 4 karakter olmalı.".into());
    }
    let mut doc = load(input)?;
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|e| e.to_string())?;
    let filter: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let state = EncryptionState::try_from(EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), filter)]),
        file_encryption_key: &key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: password,
        user_password: password,
        permissions: Permissions::all(),
    })
    .map_err(|e| format!("Şifre hazırlanamadı: {e}"))?;
    doc.encrypt(&state)
        .map_err(|e| format!("Şifrelenemedi: {e}"))?;
    if doc.version.as_str() < "1.7" {
        doc.version = "1.7".into();
    }
    doc.save(out)
        .map_err(|e| format!("Dosya yazılamadı: {e}"))?;
    Ok(())
}

/// Şifreyi kaldırır (şifre doğruysa).
pub fn unlock(input: &Path, out: &Path, password: &str) -> Result<(), String> {
    let probe = Document::load(input);
    let mut doc = match probe {
        // Açma şifresi yok, yalnız kısıtlama (yazdırma/kopyalama) şifresi var ya da hiç yok.
        Ok(d) if d.encryption_state.is_none() && !d.is_encrypted() => {
            return Err("Bu PDF şifreli değil.".into());
        }
        Ok(d) if !d.is_encrypted() => d,
        _ => Document::load_with_password(input, password).map_err(|e| {
            let l = e.to_string().to_lowercase();
            if password.is_empty() {
                "Bu PDF'nin şifresini yaz.".to_string()
            } else if l.contains("password") || l.contains("decrypt") || l.contains("auth") {
                "Şifre yanlış.".to_string()
            } else {
                format!("PDF açılamadı: {e}")
            }
        })?,
    };
    if doc.is_encrypted() {
        doc.decrypt(password)
            .map_err(|_| "Şifre yanlış.".to_string())?;
    }
    doc.trailer.remove(b"Encrypt");
    doc.encryption_state = None;
    doc.save(out)
        .map_err(|e| format!("Dosya yazılamadı: {e}"))?;
    Ok(())
}

pub fn mb(b: u64) -> String {
    if b >= 1_000_000 {
        format!("{:.1} MB", b as f64 / 1e6).replace('.', ",")
    } else {
        format!("{} KB", (b / 1000).max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels() {
        assert!(level("cok").0 < level("orta").0 && level("orta").0 < level("az").0);
        assert_eq!(mb(2_500_000), "2,5 MB");
        assert_eq!(mb(800), "1 KB");
    }
}
