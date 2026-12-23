// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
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
/// Telefon fotoğrafı yan yazıp "döndürerek göster" der; PDF bunu bilmediği için burada gerçekten döndürülür.
fn jpeg_of(path: &Path) -> Result<(Vec<u8>, u32, u32), String> {
    use image::ImageDecoder;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let fmt =
        image::guess_format(&bytes).map_err(|_| format!("{}: resim tanınmadı", name(path)))?;
    let okunamadi = |e: image::ImageError| format!("{}: resim okunamadı ({e})", name(path));
    let mut coz = image::ImageReader::with_format(std::io::Cursor::new(&bytes), fmt)
        .into_decoder()
        .map_err(okunamadi)?;
    let yon = coz
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    if fmt == image::ImageFormat::Jpeg && yon == image::metadata::Orientation::NoTransforms {
        let (w, h) = coz.dimensions();
        drop(coz);
        return Ok((bytes, w, h));
    }
    let mut img = image::DynamicImage::from_decoder(coz).map_err(okunamadi)?;
    img.apply_orientation(yon);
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
    // Tek seferde, verilen sırayla (ortak yazı tipi/resimler bir kez kopyalanır).
    let list = pages
        .iter()
        .map(|i| (i + 1).to_string())
        .collect::<Vec<_>>()
        .join(",");
    doc.pages_mut()
        .copy_pages_from_document(&src, &list, 0)
        .map_err(|e| e.to_string())?;
    doc.save_to_file(out)
        .map_err(|e| format!("PDF yazılamadı: {e}"))
}

/// Sayfa sıralama ekranı için küçük resimler (JPEG).
pub const THUMB_MAX_PAGES: i32 = 600;

pub fn thumbs(root: &Path, input: &Path, width: i32) -> Result<Vec<Vec<u8>>, String> {
    let p = engine(root)?;
    let doc = open(p, input)?;
    let n = doc.pages().len();
    if n > THUMB_MAX_PAGES {
        return Err(format!(
            "{n} sayfa var; sıralama en çok {THUMB_MAX_PAGES} sayfaya kadar."
        ));
    }
    let cfg = PdfRenderConfig::new().set_target_width(width);
    let mut out = vec![];
    for page in doc.pages().iter() {
        let img = page
            .render_with_config(&cfg)
            .and_then(|b| b.as_image())
            .map_err(|e| format!("Sayfa çizilemedi: {e}"))?;
        let mut buf = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 70)
            .encode_image(&img.to_rgb8())
            .map_err(|e| e.to_string())?;
        out.push(buf);
    }
    Ok(out)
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

/// Yazı katmanı olmayan (taranmış) sayfa mı?
fn is_scanned(page: &PdfPage) -> bool {
    pieces(page).len() < 8
}

/// (taranmış sayfa, toplam sayfa)
pub fn scanned_pages(root: &Path, input: &Path) -> Result<(usize, usize), String> {
    let p = engine(root)?;
    let doc = open(p, input)?;
    let n = doc.pages().len() as usize;
    let s = doc.pages().iter().filter(is_scanned).count();
    Ok((s, n))
}

/// Metin tanımada sayfanın çizildiği çözünürlük.
const OCR_DPI: f32 = 300.0;

/// Tanınan kelimeleri satırlara dizer (soldan sağa).
fn ocr_lines(ps: &[Piece]) -> Vec<String> {
    super::table::grid(ps)
        .into_iter()
        .map(|r| {
            r.into_iter()
                .filter(|c| !c.trim().is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|l| !l.is_empty())
        .collect()
}

/// Sayfa sayfa düz yazı (Word/TXT için). Yazı katmanı olmayan sayfa `ocr` ile okunur.
/// Dönen ikinci değer: metin tanımayla okunan sayfa sayısı.
pub fn text_lines(
    root: &Path,
    input: &Path,
    ocr: Option<Ocr>,
    tick: &dyn Fn(f32),
) -> Result<(Vec<Vec<String>>, usize), String> {
    let p = engine(root)?;
    let doc = open(p, input)?;
    let n = doc.pages().len() as usize;
    let mut out = vec![];
    let mut read = 0;
    for (i, page) in doc.pages().iter().enumerate() {
        match ocr {
            Some(ocr) if is_scanned(&page) => {
                let img = render(&page, OCR_DPI)?;
                out.push(ocr_lines(&ocr(&img)?));
                read += 1;
            }
            _ => {
                let t = page.text().map(|t| t.all()).unwrap_or_default();
                out.push(t.lines().map(|l| l.trim_end().to_string()).collect());
            }
        }
        tick((i + 1) as f32 / n as f32);
    }
    Ok((out, read))
}

/// Görünmez yazı katmanı için Türkçe harfleri olan küçük bir yazı tipi.
fn layer_font() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = vec![];
    if let Some(w) = std::env::var_os("WINDIR") {
        let f = PathBuf::from(w).join("Fonts");
        for n in ["verdana.ttf", "tahoma.ttf", "arial.ttf", "segoeui.ttf"] {
            c.push(f.join(n));
        }
    }
    c.push("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".into());
    c.push("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf".into());
    c.into_iter().find(|p| p.is_file())
}

/// Taranmış sayfalara görünmez yazı katmanı ekler: görüntü aynı kalır, yazı seçilir, aranır, kopyalanır.
/// Yazısı zaten olan sayfalara dokunulmaz. (tanınan sayfa, toplam sayfa) döner.
pub fn searchable(
    root: &Path,
    input: &Path,
    out: &Path,
    ocr: Ocr,
    tick: &dyn Fn(f32),
) -> Result<(usize, usize), String> {
    let p = engine(root)?;
    let mut doc = open(p, input)?;
    let font_path =
        layer_font().ok_or("Yazı katmanı için yazı tipi bulunamadı (Verdana/Arial).")?;
    let font = doc
        .fonts_mut()
        .load_true_type_from_file(&font_path, true)
        .map_err(|e| format!("Yazı tipi yüklenemedi: {e}"))?;
    let n = doc.pages().len();
    let mut done = 0;
    for i in 0..n {
        let mut page = doc.pages().get(i).map_err(|e| e.to_string())?;
        if !is_scanned(&page) {
            tick((i + 1) as f32 / n as f32);
            continue;
        }
        let img = render(&page, OCR_DPI)?;
        let words = ocr(&img)?;
        if words.is_empty() {
            tick((i + 1) as f32 / n as f32);
            continue;
        }
        let rot = page.rotation().unwrap_or(PdfPageRenderRotation::None);
        let b = page
            .boundaries()
            .crop()
            .or_else(|_| page.boundaries().media())
            .map(|b| b.bounds)
            .map(|r| {
                (
                    r.left().value,
                    r.bottom().value,
                    r.right().value,
                    r.top().value,
                )
            })
            .unwrap_or((0.0, 0.0, page.width().value, page.height().value));
        let (l, bt, r, t) = b;
        let quarter = matches!(
            rot,
            PdfPageRenderRotation::Degrees90 | PdfPageRenderRotation::Degrees270
        );
        let disp_w = if quarter { t - bt } else { r - l };
        let k = disp_w / img.width() as f32;
        page.set_content_regeneration_strategy(PdfPageContentRegenerationStrategy::Manual);
        for wd in &words {
            let text = wd.t.trim();
            if text.is_empty() {
                continue;
            }
            let (dx, dy, w, h) = (wd.x * k, wd.y * k, wd.w * k, wd.h * k);
            if w <= 0.5 || h <= 0.5 {
                continue;
            }
            let fs = h * 0.85;
            let Ok(mut obj) = PdfPageTextObject::new(&doc, text, font, PdfPoints::new(fs)) else {
                continue;
            };
            let _ = obj.set_render_mode(PdfPageTextRenderMode::Invisible);
            let mw = obj.width().map(|v| v.value).unwrap_or(0.0);
            if mw <= 0.0 {
                continue;
            }
            let sx = w / mw;
            // Taban çizgisi kutunun altından biraz yukarıda (kuyruklu harfler için).
            let base = dy + h - h * 0.18;
            let (a, bb, c, d, e, f) = match rot {
                PdfPageRenderRotation::Degrees90 => (0.0, sx, -1.0, 0.0, l + base, bt + dx),
                PdfPageRenderRotation::Degrees180 => (-sx, 0.0, 0.0, -1.0, r - dx, bt + base),
                PdfPageRenderRotation::Degrees270 => (0.0, -sx, 1.0, 0.0, r - base, t - dx),
                _ => (sx, 0.0, 0.0, 1.0, l + dx, t - base),
            };
            if obj.transform(a, bb, c, d, e, f).is_err() {
                continue;
            }
            let _ = page.objects_mut().add_text_object(obj);
        }
        page.regenerate_content()
            .map_err(|e| format!("Sayfa yazılamadı: {e}"))?;
        done += 1;
        tick((i + 1) as f32 / n as f32);
    }
    if done == 0 {
        return Err("Taranmış sayfa bulunamadı ya da sayfalarda okunacak yazı yok; bu PDF'nin yazısı zaten seçilebiliyor olabilir.".into());
    }
    doc.save_to_file(out)
        .map_err(|e| format!("PDF yazılamadı: {e}"))?;
    Ok((done, n as usize))
}

#[cfg(test)]
mod yon_testi {
    /// Yan kaydedilmiş telefon fotoğrafı (EXIF 6) PDF'e dik girer.
    #[test]
    fn telefon_fotografi_dik_girer() {
        let mut img = image::RgbImage::from_pixel(40, 20, image::Rgb([255, 0, 0]));
        for (x, _, p) in img.enumerate_pixels_mut() {
            if x < 20 {
                *p = image::Rgb([0, 0, 255]);
            }
        }
        let mut j = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut j, 95)
            .encode_image(&img)
            .unwrap();
        let f = std::env::temp_dir().join(format!("gmid-yon-{}.jpg", std::process::id()));
        std::fs::write(&f, &j).unwrap();
        let duz = super::jpeg_of(&f).unwrap();
        assert_eq!((duz.0 == j, duz.1, duz.2), (true, 40, 20));
        let exif = b"\xFF\xE1\x00\x22Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let yan = [&j[..2], exif, &j[2..]].concat();
        std::fs::write(&f, yan).unwrap();
        let (b, w, h) = super::jpeg_of(&f).unwrap();
        let _ = std::fs::remove_file(&f);
        assert_eq!((w, h), (20, 40));
        let p = *image::load_from_memory(&b)
            .unwrap()
            .to_rgb8()
            .get_pixel(10, 5);
        assert!(p[2] > 200 && p[0] < 60, "üst mavi olmalı: {p:?}");
    }
}
