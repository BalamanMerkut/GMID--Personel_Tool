//! PDF işleri pdfium ile (Chromium'un PDF motoru). Kütüphane uygulamayla gelmez: ilk kullanımda
//! Araclar/pdfium altına iner (~4 MB), özeti denetlenir, bir kez yüklenir.

use super::table::Piece;
use pdfium_render::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[cfg(windows)]
const PKG: (&str, &str, &str) = (
    "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F8179/pdfium-win-x64.tgz",
    "836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6",
    "bin/pdfium.dll",
);
#[cfg(not(windows))]
const PKG: (&str, &str, &str) = (
    "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F8179/pdfium-linux-x64.tgz",
    "b4766a6bf2856efbcc6c3cc7d6ae9022bdc6bb36ddc1acdd92d1f1873f773f4b",
    "lib/libpdfium.so",
);

fn dir(root: &Path) -> PathBuf {
    crate::downloader::tools::dir(root).join("pdfium")
}

fn lib_path(root: &Path) -> PathBuf {
    Pdfium::pdfium_platform_library_name_at_path(&dir(root))
}

pub fn ready(root: &Path) -> bool {
    lib_path(root).is_file()
}

/// Kütüphane yoksa indirir. `progress(done, total)`.
pub fn ensure(root: &Path, progress: impl Fn(u64, u64)) -> Result<(), String> {
    if ready(root) {
        return Ok(());
    }
    let d = dir(root);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let part = d.join("pdfium.tgz.part");
    crate::downloader::tools::download(PKG.0, &part, progress)?;
    let sum = super::sha_file(&part)?;
    if sum != PKG.1 {
        let _ = std::fs::remove_file(&part);
        return Err("PDF motoru bozuk indi (doğrulama tutmadı).".into());
    }
    let f = std::fs::File::open(&part).map_err(|e| e.to_string())?;
    let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(f));
    let want = Path::new(PKG.2);
    let mut found = false;
    for e in ar.entries().map_err(|e| e.to_string())? {
        let mut e = e.map_err(|e| e.to_string())?;
        if e.path().map(|p| p == want).unwrap_or(false) {
            let tmp = lib_path(root).with_extension("part2");
            e.unpack(&tmp).map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, lib_path(root)).map_err(|e| e.to_string())?;
            found = true;
            break;
        }
    }
    let _ = std::fs::remove_file(&part);
    if !found {
        return Err("PDF motoru paketinde kütüphane yok.".into());
    }
    crate::log::write("Belge: PDF motoru indirildi");
    Ok(())
}

static PDFIUM: OnceLock<Result<Pdfium, String>> = OnceLock::new();

fn engine(root: &Path) -> Result<&'static Pdfium, String> {
    PDFIUM
        .get_or_init(|| {
            Pdfium::bind_to_library(lib_path(root))
                .map(Pdfium::new)
                .map_err(|e| format!("PDF motoru yüklenemedi: {e}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn open<'a>(p: &'a Pdfium, path: &Path) -> Result<PdfDocument<'a>, String> {
    p.load_pdf_from_file(path, None).map_err(|e| match e {
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
            "PDF şifreli: önce PDF araçlarındaki \"Şifreyi kaldır\" ile aç.".to_string()
        }
        e => format!("PDF açılamadı: {e}"),
    })
}

pub fn page_count(root: &Path, path: &Path) -> Result<i32, String> {
    let p = engine(root)?;
    Ok(open(p, path)?.pages().len())
}

/// "1-3, 5, 8-" gibi yazıyı 0 tabanlı sayfa sırasına çevirir.
pub fn parse_range(s: &str, count: i32) -> Result<Vec<i32>, String> {
    let mut out = vec![];
    for part in s.split([',', ';']).map(str::trim).filter(|x| !x.is_empty()) {
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (a.trim(), b.trim()),
            None => (part, part),
        };
        let a: i32 = if a.is_empty() {
            1
        } else {
            a.parse()
                .map_err(|_| format!("Sayfa aralığı anlaşılamadı: {part}"))?
        };
        let b: i32 = if b.is_empty() {
            count
        } else {
            b.parse()
                .map_err(|_| format!("Sayfa aralığı anlaşılamadı: {part}"))?
        };
        if a == 0 || b == 0 || a > count || b > count {
            return Err(format!("Belgede {count} sayfa var: {part} yok."));
        }
        let (lo, hi) = (a.min(b), a.max(b));
        for i in lo..=hi {
            if !out.contains(&(i - 1)) {
                out.push(i - 1);
            }
        }
    }
    if out.is_empty() {
        return Err("Sayfa seçilmedi.".into());
    }
    Ok(out)
}

/// Sayfaları PNG ya da JPG olarak klasöre yazar (sayfa-01.png …). `dpi`: 150 ekran, 300 baskı.
pub fn to_images(
    root: &Path,
    path: &Path,
    out_dir: &Path,
    fmt: &str,
    dpi: f32,
    tick: &dyn Fn(f32),
) -> Result<usize, String> {
    let p = engine(root)?;
    let doc = open(p, path)?;
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let n = doc.pages().len() as usize;
    let digits = n.to_string().len().max(2);
    for (i, page) in doc.pages().iter().enumerate() {
        let img = render(&page, dpi)?;
        let file = out_dir.join(format!("sayfa-{:0digits$}.{fmt}", i + 1));
        let res = if fmt == "jpg" {
            image::DynamicImage::ImageRgb8(img.to_rgb8())
                .save_with_format(&file, image::ImageFormat::Jpeg)
        } else {
            img.save_with_format(&file, image::ImageFormat::Png)
        };
        res.map_err(|e| format!("Resim yazılamadı: {e}"))?;
        tick((i + 1) as f32 / n as f32);
    }
    Ok(n)
}

fn render(page: &PdfPage, dpi: f32) -> Result<image::DynamicImage, String> {
    let scale = dpi / 72.0;
    let cfg = PdfRenderConfig::new()
        .scale_page_by_factor(scale)
        .set_maximum_width(8000)
        .set_maximum_height(8000);
    page.render_with_config(&cfg)
        .and_then(|b| b.as_image())
        .map_err(|e| format!("Sayfa çizilemedi: {e}"))
}

/// Resimleri her biri bir sayfa olacak şekilde PDF yapar. `a4`: sayfa A4, resim ortalanır; değilse sayfa resim boyutunda.
pub fn from_images(
    root: &Path,
    images: &[PathBuf],
    out: &Path,
    a4: bool,
    tick: &dyn Fn(f32),
) -> Result<(), String> {
    let p = engine(root)?;
    let mut doc = p.create_new_pdf().map_err(|e| e.to_string())?;
    for (i, path) in images.iter().enumerate() {
        let (jpeg, w, h) = jpeg_of(path)?;
        let (pw, ph) = if a4 {
            if w > h {
                (842.0, 595.0)
            } else {
                (595.0, 842.0)
            }
        } else {
            // 150 dpi kabul edilir: piksel → nokta.
            (w as f32 * 72.0 / 150.0, h as f32 * 72.0 / 150.0)
        };
        let margin = if a4 { 24.0 } else { 0.0 };
        let k = ((pw - margin * 2.0) / w as f32).min((ph - margin * 2.0) / h as f32);
        let (iw, ih) = (w as f32 * k, h as f32 * k);
        let mut page = doc
            .pages_mut()
            .create_page_at_end(PdfPagePaperSize::Custom(
                PdfPoints::new(pw),
                PdfPoints::new(ph),
            ))
            .map_err(|e| e.to_string())?;
        let mut obj = PdfPageImageObject::new_from_jpeg_reader(&doc, std::io::Cursor::new(jpeg))
            .map_err(|e| format!("Resim eklenemedi: {e}"))?;
        obj.scale(iw, ih).map_err(|e| e.to_string())?;
        obj.translate(
            PdfPoints::new((pw - iw) / 2.0),
            PdfPoints::new((ph - ih) / 2.0),
        )
        .map_err(|e| e.to_string())?;
        page.objects_mut()
            .add_image_object(obj)
            .map_err(|e| e.to_string())?;
        tick((i + 1) as f32 / images.len() as f32);
    }
    doc.save_to_file(out)
        .map_err(|e| format!("PDF yazılamadı: {e}"))
}

/// JPEG baytları ve boyutu. JPEG ise olduğu gibi (kalite kaybı yok), değilse beyaz zemine %92 JPEG.
fn jpeg_of(path: &Path) -> Result<(Vec<u8>, u32, u32), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let fmt =
        image::guess_format(&bytes).map_err(|_| format!("{}: resim tanınmadı", name(path)))?;
    if fmt == image::ImageFormat::Jpeg {
        if let Ok((w, h)) =
            image::ImageReader::with_format(std::io::Cursor::new(&bytes), fmt).into_dimensions()
        {
            return Ok((bytes, w, h));
        }
    }
    let img = image::load_from_memory(&bytes)
        .map_err(|e| format!("{}: resim okunamadı ({e})", name(path)))?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut rgb = image::RgbImage::new(w, h);
    for (x, y, px) in rgba.enumerate_pixels() {
        let a = px[3] as u32;
        let mix = |c: u8| ((c as u32 * a + 255 * (255 - a)) / 255) as u8;
        rgb.put_pixel(x, y, image::Rgb([mix(px[0]), mix(px[1]), mix(px[2])]));
    }
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92)
        .encode_image(&rgb)
        .map_err(|e| e.to_string())?;
    Ok((out, w, h))
}

fn name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// PDF'leri sırayla tek dosyada birleştirir.
pub fn merge(
    root: &Path,
    inputs: &[PathBuf],
    out: &Path,
    tick: &dyn Fn(f32),
) -> Result<(), String> {
    let p = engine(root)?;
    let mut doc = p.create_new_pdf().map_err(|e| e.to_string())?;
    for (i, path) in inputs.iter().enumerate() {
        let src = open(p, path)?;
        doc.pages_mut()
            .append(&src)
            .map_err(|e| format!("{}: eklenemedi ({e})", name(path)))?;
        tick((i + 1) as f32 / inputs.len() as f32);
    }
    doc.save_to_file(out)
        .map_err(|e| format!("PDF yazılamadı: {e}"))
}

/// Seçilen sayfalardan (verilen sırayla) yeni PDF.
pub fn extract(root: &Path, input: &Path, pages: &[i32], out: &Path) -> Result<(), String> {
    let p = engine(root)?;
    let src = open(p, input)?;
    let mut doc = p.create_new_pdf().map_err(|e| e.to_string())?;
    for (k, i) in pages.iter().enumerate() {
        doc.pages_mut()
            .copy_page_from_document(&src, *i, k as i32)
            .map_err(|e| e.to_string())?;
    }
    doc.save_to_file(out)
        .map_err(|e| format!("PDF yazılamadı: {e}"))
}

/// Her sayfayı ayrı PDF olarak klasöre yazar.
pub fn split(
    root: &Path,
    input: &Path,
    out_dir: &Path,
    tick: &dyn Fn(f32),
) -> Result<usize, String> {
    let p = engine(root)?;
    let n = open(p, input)?.pages().len();
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let digits = n.to_string().len().max(2);
    for i in 0..n {
        extract(
            root,
            input,
            &[i],
            &out_dir.join(format!("sayfa-{:0digits$}.pdf", i + 1)),
        )?;
        tick((i + 1) as f32 / n as f32);
    }
    Ok(n as usize)
}

/// Sayfaları döndürür (`pages` boşsa hepsi). `deg`: 90, 180, 270 (saat yönünde).
pub fn rotate(
    root: &Path,
    input: &Path,
    pages: &[i32],
    deg: i32,
    out: &Path,
) -> Result<(), String> {
    let p = engine(root)?;
    let doc = open(p, input)?;
    let n = doc.pages().len();
    let all: Vec<i32> = (0..n).collect();
    let list = if pages.is_empty() { &all } else { pages };
    for i in list {
        let mut page = doc.pages().get(*i).map_err(|e| e.to_string())?;
        let cur = match page.rotation().unwrap_or(PdfPageRenderRotation::None) {
            PdfPageRenderRotation::None => 0,
            PdfPageRenderRotation::Degrees90 => 90,
            PdfPageRenderRotation::Degrees180 => 180,
            PdfPageRenderRotation::Degrees270 => 270,
        };
        page.set_rotation(match (cur + deg) % 360 {
            90 => PdfPageRenderRotation::Degrees90,
            180 => PdfPageRenderRotation::Degrees180,
            270 => PdfPageRenderRotation::Degrees270,
            _ => PdfPageRenderRotation::None,
        });
    }
    doc.save_to_file(out)
        .map_err(|e| format!("PDF yazılamadı: {e}"))
}

/// Seçilen sayfaları siler.
pub fn delete(root: &Path, input: &Path, pages: &[i32], out: &Path) -> Result<(), String> {
    let p = engine(root)?;
    let n = open(p, input)?.pages().len();
    let keep: Vec<i32> = (0..n).filter(|i| !pages.contains(i)).collect();
    if keep.is_empty() {
        return Err("Bütün sayfalar silinemez.".into());
    }
    extract(root, input, &keep, out)
}

/// Bir sayfanın yazı parçaları (harf harf, sol üst kökenli). Yazı katmanı yoksa (taranmış sayfa) boş.
fn pieces(page: &PdfPage) -> Vec<Piece> {
    let Ok(text) = page.text() else { return vec![] };
    let ph = page.height().value;
    text.chars()
        .iter()
        .filter_map(|c| {
            let t = c.unicode_string()?;
            if t.trim().is_empty() {
                return None;
            }
            let b = c.loose_bounds().ok()?;
            Some(Piece {
                x: b.left().value,
                y: ph - b.top().value,
                w: (b.right().value - b.left().value).max(0.1),
                h: (b.top().value - b.bottom().value).max(0.1),
                t,
            })
        })
        .collect()
}

/// Her sayfanın tablosu. Yazı katmanı olmayan sayfa `ocr` ile (taranmış PDF) okunur; `ocr` yoksa boş kalır.
pub type Ocr<'a> = &'a dyn Fn(&image::DynamicImage) -> Result<Vec<Piece>, String>;

pub struct Sheet {
    pub rows: Vec<Vec<String>>,
    pub scanned: bool,
}

pub fn tables(
    root: &Path,
    input: &Path,
    ocr: Option<Ocr>,
    tick: &dyn Fn(f32),
) -> Result<Vec<Sheet>, String> {
    let p = engine(root)?;
    let doc = open(p, input)?;
    let n = doc.pages().len() as usize;
    let mut out = vec![];
    for (i, page) in doc.pages().iter().enumerate() {
        let mut ps = pieces(&page);
        let mut scanned = false;
        if ps.len() < 8 {
            if let Some(ocr) = ocr {
                // Taranmış sayfa: ~200 dpi çizilip Windows'un metin tanımasıyla okunur.
                let img = render(&page, 200.0)?;
                ps = ocr(&img)?;
                scanned = true;
            }
        }
        out.push(Sheet {
            rows: super::table::grid(&ps),
            scanned,
        });
        tick((i + 1) as f32 / n as f32);
    }
    Ok(out)
}

/// Sayfa sayfa düz yazı (Word yedeği için): satırlar, sayfalar arasında boş satır.
pub fn text_lines(root: &Path, input: &Path) -> Result<Vec<Vec<String>>, String> {
    let p = engine(root)?;
    let doc = open(p, input)?;
    let mut out = vec![];
    for page in doc.pages().iter() {
        let t = page.text().map(|t| t.all()).unwrap_or_default();
        out.push(t.lines().map(|l| l.trim_end().to_string()).collect());
    }
    Ok(out)
}
