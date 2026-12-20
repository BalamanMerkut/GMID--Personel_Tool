// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Taranmış PDF sayfaları için Windows'un kendi metin tanıması (Windows.Media.Ocr). Ek indirme yok;
//! Windows'ta yüklü dillerle (Türkçe/İngilizce) çalışır. Windows dışında yok.

use super::table::Piece;

#[cfg(windows)]
pub fn recognize(img: &image::DynamicImage) -> Result<Vec<Piece>, String> {
    use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;

    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    // OCR'ın kabul ettiği en büyük kenar sınırı.
    let max = OcrEngine::MaxImageDimension().map_err(|e| e.to_string())?;
    let (rgba, k) = if w.max(h) > max {
        let k = max as f32 / w.max(h) as f32;
        let r = image::imageops::resize(
            &rgba,
            (w as f32 * k) as u32,
            (h as f32 * k) as u32,
            image::imageops::FilterType::Triangle,
        );
        (r, k)
    } else {
        (rgba, 1.0)
    };
    let (w, h) = rgba.dimensions();
    // RGBA → BGRA
    let mut bgra = rgba.into_raw();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let writer = DataWriter::new().map_err(|e| e.to_string())?;
    writer.WriteBytes(&bgra).map_err(|e| e.to_string())?;
    let buf = writer.DetachBuffer().map_err(|e| e.to_string())?;
    let bmp = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buf,
        BitmapPixelFormat::Bgra8,
        w as i32,
        h as i32,
        BitmapAlphaMode::Premultiplied,
    )
    .map_err(|e| e.to_string())?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| {
        "Windows metin tanıması bu bilgisayarda kullanılamıyor (dil paketi yok).".to_string()
    })?;
    let res = engine
        .RecognizeAsync(&bmp)
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|e| format!("Metin tanıma olmadı: {e}"))?;
    let mut out = vec![];
    for line in res.Lines().map_err(|e| e.to_string())? {
        for word in line.Words().map_err(|e| e.to_string())? {
            let r = word.BoundingRect().map_err(|e| e.to_string())?;
            out.push(Piece {
                x: r.X / k,
                y: r.Y / k,
                w: r.Width / k,
                h: r.Height / k,
                t: word.Text().map(|t| t.to_string()).unwrap_or_default(),
            });
        }
    }
    Ok(out)
}

#[cfg(not(windows))]
pub fn recognize(_img: &image::DynamicImage) -> Result<Vec<Piece>, String> {
    Err("Metin tanıma yalnız Windows'ta var.".into())
}

pub fn available() -> bool {
    cfg!(windows)
}
