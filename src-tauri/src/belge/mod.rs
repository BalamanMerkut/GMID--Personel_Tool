// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Belge dönüştürme: PDF ↔ Excel/Word/resim, Office → PDF, Excel ↔ CSV, Word ↔ ODT/Markdown/HTML/yazı,
//! PDF araçları (birleştir, böl, sayfa al, döndür, sil). İşler tek sırada, arka planda yürür.
//! Gereken parçalar: PDF motoru (pdfium, ~4 MB, ilk PDF işinde iner), pandoc (~38 MB, yalnız metin
//! belgesi dönüştürmede, arayüz önce sorar), Office/LibreOffice (bilgisayarda kuruluysa; kurulmaz).

pub mod docx;
pub mod ocr;
pub mod office;
pub mod pandoc;
pub mod pdf;
pub mod secure;
pub mod sheet;
pub mod table;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter};

pub(crate) fn sha_file(p: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub fn ext(p: &Path) -> String {
    p.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

pub const IMAGES: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "jfif",
];

/// Dosya türü: "pdf" | "word" | "text" | "excel" | "csv" | "slides" | "image" | "unknown".
pub fn kind(ext: &str) -> &'static str {
    match ext {
        "pdf" => "pdf",
        "doc" | "docx" | "docm" | "odt" | "rtf" => "word",
        "md" | "markdown" | "txt" | "html" | "htm" | "epub" => "text",
        "xls" | "xlsx" | "xlsm" | "xlsb" | "ods" => "excel",
        "csv" => "csv",
        "ppt" | "pptx" | "pptm" | "pps" | "ppsx" | "odp" => "slides",
        e if IMAGES.contains(&e) => "image",
        _ => "unknown",
    }
}

/// Bir dosyanın çevrilebileceği hedefler (sırası arayüzdeki sırası).
pub fn targets_for(ext: &str) -> Vec<&'static str> {
    match kind(ext) {
        // "pdf" → "pdf": taranmış PDF'ye görünmez yazı katmanı (aranabilir PDF).
        "pdf" => vec!["xlsx", "docx", "pdf", "txt", "png", "jpg"],
        "word" => {
            let mut v = vec!["pdf"];
            if pandoc::convertible(ext) {
                v.extend(
                    ["docx", "odt", "md", "html", "txt"]
                        .iter()
                        .filter(|t| **t != ext),
                );
            }
            v
        }
        "text" => ["docx", "odt", "md", "html", "txt"]
            .into_iter()
            .filter(|t| {
                *t != ext && !(ext == "htm" && *t == "html") && !(ext == "markdown" && *t == "md")
            })
            .collect(),
        "excel" => vec!["pdf", "csv"],
        "csv" => vec!["xlsx"],
        "slides" => vec!["pdf"],
        "image" => vec!["pdf"],
        _ => vec![],
    }
}

/// Hedefin gerektirdiği parça: "pdfium" | "pandoc" | "office" | "".
pub fn needs(ext: &str, target: &str) -> &'static str {
    match (kind(ext), target) {
        ("pdf", _) | ("image", "pdf") => "pdfium",
        ("word" | "excel" | "slides", "pdf") => "office",
        ("word" | "text", _) => "pandoc",
        _ => "",
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Opts {
    /// "1-3, 5" (sayfa al / döndür / sil)
    pub pages: String,
    pub deg: u16,
    /// PDF → Excel: hepsi tek sekmede.
    pub one_sheet: bool,
    /// Resim → PDF: A4 sayfa.
    pub a4: bool,
    /// PDF → resim çözünürlüğü.
    pub dpi: u32,
    /// Sıkıştırma düzeyi: "az" | "orta" | "cok".
    pub level: String,
    /// Sayfa sıralama: yeni sıradaki sayfalar (0 tabanlı); listede olmayan sayfa atılır.
    pub order: Vec<i32>,
    /// Şifre koy / kaldır. İş bitince bellekten silinir; listede gösterilmez.
    pub password: String,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// "convert" | "merge" | "images" | "split" | "extract" | "rotate" | "delete" | "compress" | "protect" | "unlock" | "reorder"
    pub op: String,
    pub paths: Vec<String>,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub opts: Opts,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub name: String,
    /// Ne yapıldığı ("PDF → Excel", "Birleştir"…).
    pub label: String,
    pub output: String,
    /// "queued" | "running" | "done" | "error" | "cancelled"
    pub status: String,
    pub progress: f32,
    /// Çalışırken: ne yapılıyor; bitince: hangi yolla yapıldı ya da uyarı.
    pub note: String,
    pub error: String,
    #[serde(skip)]
    item: Option<Item>,
}

#[derive(Default, Clone)]
pub struct Belge {
    jobs: Arc<Mutex<Vec<Job>>>,
    busy: Arc<Mutex<bool>>,
}

fn label(it: &Item) -> String {
    let src = it
        .paths
        .first()
        .map(|p| ext(Path::new(p)))
        .unwrap_or_default();
    let up = |s: &str| match s {
        "xlsx" | "xls" | "xlsm" | "xlsb" => "Excel".to_string(),
        "docx" | "doc" => "Word".to_string(),
        "md" => "Markdown".to_string(),
        "txt" => "Yazı".to_string(),
        "jpg" | "jpeg" | "png" if it.op == "convert" && src == "pdf" => "Resim".to_string(),
        s => s.to_uppercase(),
    };
    match it.op.as_str() {
        "merge" => format!("{} PDF birleştir", it.paths.len()),
        "images" => format!("{} resim → PDF", it.paths.len()),
        "split" => "Sayfalara böl".into(),
        "extract" => format!("Sayfa al ({})", it.opts.pages),
        "rotate" => format!("Döndür {}°", it.opts.deg),
        "delete" => format!("Sayfa sil ({})", it.opts.pages),
        "compress" => "Sıkıştır".into(),
        "reorder" => "Sayfaları sırala".into(),
        "protect" => "Şifre koy".into(),
        "unlock" => "Şifreyi kaldır".into(),
        _ => format!("{} → {}", up(&src), up(&it.target)),
    }
}

/// Aynı adla dosya varsa " (1)" eklenmiş klasör.
fn out_dir(input: &Path, suffix: &str) -> PathBuf {
    let dir = input.parent().unwrap_or(Path::new("."));
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let first = dir.join(format!("{stem} - {suffix}"));
    if !first.exists() {
        return first;
    }
    (1..)
        .map(|n| dir.join(format!("{stem} - {suffix} ({n})")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

fn with_suffix(input: &Path, suffix: &str, ext: &str) -> PathBuf {
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let p = input.with_file_name(format!("{stem} - {suffix}.{ext}"));
    crate::convert::output_path(&p, ext)
}

impl Belge {
    pub fn list(&self) -> Vec<Job> {
        self.jobs.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn emit(&self, app: &AppHandle) {
        let _ = app.emit("belge-progress", self.list());
    }

    fn set(&self, id: &str, f: impl FnOnce(&mut Job)) {
        if let Some(j) = self
            .jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter_mut()
            .find(|j| j.id == id)
        {
            f(j);
        }
    }

    pub fn enqueue(&self, app: &AppHandle, root: PathBuf, items: Vec<Item>) -> Vec<String> {
        let mut ids = vec![];
        {
            let mut jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
            for it in items {
                let id = crate::util::new_id();
                let first = it.paths.first().cloned().unwrap_or_default();
                let name = Path::new(&first)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                jobs.push(Job {
                    id: id.clone(),
                    name,
                    label: label(&it),
                    output: String::new(),
                    status: "queued".into(),
                    progress: 0.0,
                    note: String::new(),
                    error: String::new(),
                    item: Some(it),
                });
                ids.push(id);
            }
        }
        self.emit(app);
        self.kick(app, root);
        ids
    }

    fn kick(&self, app: &AppHandle, root: PathBuf) {
        {
            let mut busy = self.busy.lock().unwrap_or_else(|e| e.into_inner());
            if *busy {
                return;
            }
            *busy = true;
        }
        let me = self.clone();
        let app = app.clone();
        std::thread::spawn(move || {
            loop {
                let next = {
                    let mut jobs = me.jobs.lock().unwrap_or_else(|e| e.into_inner());
                    jobs.iter_mut().find(|j| j.status == "queued").map(|j| {
                        j.status = "running".into();
                        j.clone()
                    })
                };
                let Some(job) = next else { break };
                me.emit(&app);
                let t0 = Instant::now();
                let res = me.run(&app, &root, &job);
                let secs = t0.elapsed().as_secs_f32();
                me.set(&job.id, |j| {
                    // Şifre işi bitince bellekte tutulmaz.
                    if let Some(it) = j.item.as_mut() {
                        it.opts.password.clear();
                    }
                    match res {
                        Ok((out, note)) => {
                            j.status = "done".into();
                            j.progress = 1.0;
                            j.output = out.to_string_lossy().into_owned();
                            j.note = note;
                        }
                        Err(e) => {
                            j.status = "error".into();
                            j.error = e;
                            j.note.clear();
                        }
                    }
                });
                crate::log::write(&format!(
                    "Belge: {} · {} · {secs:.1} sn",
                    job.label, job.name
                ));
                me.emit(&app);
            }
            *me.busy.lock().unwrap_or_else(|e| e.into_inner()) = false;
        });
    }

    /// Bir işi yapar. Dönen: çıktı yolu (dosya ya da klasör) ve not.
    fn run(&self, app: &AppHandle, root: &Path, job: &Job) -> Result<(PathBuf, String), String> {
        let it = job.item.clone().ok_or("İş bilgisi yok")?;
        let paths: Vec<PathBuf> = it.paths.iter().map(PathBuf::from).collect();
        let input = paths.first().cloned().ok_or("Dosya seçilmedi.")?;
        for p in &paths {
            if !p.is_file() {
                return Err(format!("Dosya bulunamadı: {}", p.display()));
            }
        }
        let last = Mutex::new(Instant::now());
        let tick = |f: f32| {
            self.set(&job.id, |j| j.progress = f.clamp(0.0, 1.0));
            let mut l = last.lock().unwrap_or_else(|e| e.into_inner());
            if l.elapsed().as_millis() > 200 || f >= 1.0 {
                *l = Instant::now();
                self.emit(app);
            }
        };
        let note = |t: &str| {
            self.set(&job.id, |j| j.note = t.to_string());
            self.emit(app);
        };
        let src = ext(&input);
        let need = match it.op.as_str() {
            "convert" => needs(&src, &it.target),
            "compress" | "protect" | "unlock" => "",
            _ => "pdfium",
        };
        if need == "pdfium" && !pdf::ready(root) {
            note("PDF motoru indiriliyor (bir kez, ~4 MB)…");
            pdf::ensure(root, |d, t| {
                tick(if t > 0 { d as f32 / t as f32 } else { 0.0 })
            })?;
            tick(0.0);
        }
        if need == "pandoc" && !pandoc::ready(root) {
            note(&format!(
                "pandoc indiriliyor (bir kez, ~{} MB)…",
                pandoc::MB
            ));
            pandoc::ensure(root, |d, t| {
                tick(if t > 0 { d as f32 / t as f32 } else { 0.0 })
            })?;
            tick(0.0);
        }
        note("");
        let pages_of = |s: &str| -> Result<Vec<i32>, String> {
            let n = pdf::page_count(root, &input)?;
            pdf::parse_range(s, n)
        };
        match it.op.as_str() {
            "merge" => {
                let out = with_suffix(&input, "birleşik", "pdf");
                pdf::merge(root, &paths, &out, &tick)?;
                Ok((out, String::new()))
            }
            "images" => {
                let out = crate::convert::output_path(&input, "pdf");
                pdf::from_images(root, &paths, &out, it.opts.a4, &tick)?;
                Ok((out, String::new()))
            }
            "split" => {
                let dir = out_dir(&input, "sayfalar");
                let n = pdf::split(root, &input, &dir, &tick)?;
                Ok((dir, format!("{n} ayrı PDF")))
            }
            "extract" => {
                let pages = pages_of(&it.opts.pages)?;
                let out = with_suffix(
                    &input,
                    &format!("sayfa {}", it.opts.pages.replace(' ', "")),
                    "pdf",
                );
                pdf::extract(root, &input, &pages, &out)?;
                Ok((out, format!("{} sayfa", pages.len())))
            }
            "rotate" => {
                let pages = if it.opts.pages.trim().is_empty() {
                    vec![]
                } else {
                    pages_of(&it.opts.pages)?
                };
                let out = with_suffix(&input, "döndürülmüş", "pdf");
                pdf::rotate(root, &input, &pages, it.opts.deg as i32, &out)?;
                Ok((out, String::new()))
            }
            "delete" => {
                let pages = pages_of(&it.opts.pages)?;
                let out = with_suffix(&input, "düzenlenmiş", "pdf");
                pdf::delete(root, &input, &pages, &out)?;
                Ok((out, format!("{} sayfa silindi", pages.len())))
            }
            "reorder" => {
                let n = pdf::page_count(root, &input)?;
                let order = &it.opts.order;
                if order.is_empty() {
                    return Err("En az bir sayfa kalmalı.".into());
                }
                if order.iter().any(|i| *i < 0 || *i >= n) {
                    return Err("Sayfa sırası geçersiz (PDF değişmiş olabilir; yeniden aç).".into());
                }
                let out = with_suffix(&input, "sıralı", "pdf");
                pdf::extract(root, &input, order, &out)?;
                let gone = n as usize - order.len();
                Ok((
                    out,
                    if gone > 0 {
                        format!("{} sayfa, {gone} sayfa çıkarıldı", order.len())
                    } else {
                        format!("{} sayfa", order.len())
                    },
                ))
            }
            "compress" => {
                let out = with_suffix(&input, "küçük", "pdf");
                note("Resimler küçültülüyor…");
                let (a, b) = secure::compress(&input, &out, &it.opts.level, &tick)?;
                let pct = 100 - (b * 100 / a.max(1));
                Ok((
                    out,
                    format!("{} → {} (%{pct} küçüldü)", secure::mb(a), secure::mb(b)),
                ))
            }
            "protect" => {
                let out = with_suffix(&input, "şifreli", "pdf");
                secure::protect(&input, &out, &it.opts.password)?;
                Ok((out, "AES-256 ile şifrelendi".into()))
            }
            "unlock" => {
                let out = with_suffix(&input, "şifresiz", "pdf");
                secure::unlock(&input, &out, &it.opts.password)?;
                Ok((out, String::new()))
            }
            _ => self.convert(root, &input, &src, &it, &tick, &note),
        }
    }

    fn convert(
        &self,
        root: &Path,
        input: &Path,
        src: &str,
        it: &Item,
        tick: &dyn Fn(f32),
        note: &dyn Fn(&str),
    ) -> Result<(PathBuf, String), String> {
        let target = it.target.as_str();
        let out = if kind(src) == "pdf" && target == "pdf" {
            with_suffix(input, "aranabilir", "pdf")
        } else {
            crate::convert::output_path(input, target)
        };
        let ocr_fn = |img: &image::DynamicImage| {
            note("Taranmış sayfa okunuyor (metin tanıma)…");
            ocr::recognize(img)
        };
        let ocr: Option<pdf::Ocr> = ocr::available().then_some(&ocr_fn as pdf::Ocr);
        match (kind(src), target) {
            ("pdf", "xlsx") => {
                let pages = pdf::tables(root, input, ocr, tick)?;
                let scanned = pages.iter().filter(|p| p.scanned).count();
                let empty = pages.iter().filter(|p| p.rows.is_empty()).count();
                let sheets: Vec<(String, Vec<Vec<String>>)> = pages
                    .into_iter()
                    .enumerate()
                    .map(|(i, s)| (format!("Sayfa {}", i + 1), s.rows))
                    .collect();
                sheet::write_xlsx(&sheets, it.opts.one_sheet, &out)?;
                let mut n = vec![];
                if scanned > 0 {
                    n.push(format!(
                        "{scanned} taranmış sayfa metin tanımayla okundu; rakamları kontrol et"
                    ));
                }
                if empty > 0 && !ocr::available() {
                    n.push(format!("{empty} sayfada yazı yok (taranmış olabilir)"));
                }
                Ok((out, n.join(" · ")))
            }
            ("pdf", "docx") => {
                let (sc, n) = pdf::scanned_pages(root, input)?;
                // Çoğu taranmışsa Word de yalnız resim aktarır; metin tanımayla yazıya çevrilir.
                let mostly = sc > 0 && sc * 2 >= n && ocr.is_some();
                if !mostly {
                    if let Some(r) = office::pdf_to_docx(input, &out) {
                        let via = r?;
                        let mut t = format!("{via} ile");
                        if sc > 0 {
                            t.push_str(&format!(" · {sc} taranmış sayfa resim olarak geldi"));
                        }
                        return Ok((out, t));
                    }
                }
                let (lines, read) = pdf::text_lines(root, input, ocr, tick)?;
                if lines.iter().all(|p| p.iter().all(|l| l.trim().is_empty())) {
                    return Err(if ocr.is_some() {
                        "PDF'te okunacak yazı bulunamadı.".into()
                    } else {
                        "PDF'te yazı yok (taranmış olabilir).".into()
                    });
                }
                docx::write(&lines, &out)?;
                Ok((
                    out,
                    if read > 0 {
                        format!("{read} taranmış sayfa metin tanımayla yazıya çevrildi; yazım hatalarını kontrol et (resimler ve biçim gelmez)")
                    } else {
                        "Word/LibreOffice yok: yalnız yazı aktarıldı (biçim, resim ve tablolar gelmez)".into()
                    },
                ))
            }
            ("pdf", "pdf") => {
                let ocr = ocr.ok_or("Metin tanıma yalnız Windows'ta var.")?;
                let (done, n) = pdf::searchable(root, input, &out, ocr, tick)?;
                Ok((
                    out,
                    if done < n {
                        format!("{done}/{n} sayfa tanındı (diğerlerinin yazısı zaten vardı)")
                    } else {
                        format!("{done} sayfa tanındı; yazı artık seçilip aranabilir")
                    },
                ))
            }
            ("pdf", "png" | "jpg") => {
                let dir = out_dir(input, "sayfalar");
                let dpi = if it.opts.dpi > 0 { it.opts.dpi } else { 150 } as f32;
                let n = pdf::to_images(root, input, &dir, target, dpi, tick)?;
                Ok((dir, format!("{n} sayfa")))
            }
            ("pdf", "txt") => {
                let (lines, read) = pdf::text_lines(root, input, ocr, tick)?;
                let text = lines
                    .iter()
                    .map(|p| p.join("\r\n"))
                    .collect::<Vec<_>>()
                    .join("\r\n\r\n");
                if text.trim().is_empty() {
                    return Err("PDF'te okunacak yazı bulunamadı.".into());
                }
                std::fs::write(&out, text).map_err(|e| e.to_string())?;
                Ok((
                    out,
                    if read > 0 {
                        format!("{read} taranmış sayfa metin tanımayla okundu; kontrol et")
                    } else {
                        String::new()
                    },
                ))
            }
            ("image", "pdf") => {
                pdf::from_images(root, &[input.to_path_buf()], &out, it.opts.a4, tick)?;
                Ok((out, String::new()))
            }
            ("word" | "excel" | "slides", "pdf") => {
                note("Office ile çevriliyor…");
                let via = office::to_pdf(input, &out)?;
                Ok((out, format!("{via} ile")))
            }
            ("excel", "csv") => {
                let files = sheet::to_csv(input, &out)?;
                let first = files[0].clone();
                Ok((
                    first,
                    if files.len() > 1 {
                        format!("{} sekme, ayrı CSV dosyaları", files.len())
                    } else {
                        String::new()
                    },
                ))
            }
            ("csv", "xlsx") => {
                sheet::from_csv(input, &out)?;
                Ok((out, String::new()))
            }
            ("word" | "text", _) => {
                pandoc::convert(root, input, &out, target)?;
                Ok((out, String::new()))
            }
            _ => Err("Bu dönüşüm desteklenmiyor.".into()),
        }
    }

    pub fn cancel(&self, app: &AppHandle, id: &str) {
        self.set(id, |j| {
            if j.status == "queued" {
                j.status = "cancelled".into();
            }
        });
        self.emit(app);
    }

    pub fn clear(&self, app: &AppHandle) {
        self.jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|j| matches!(j.status.as_str(), "queued" | "running"));
        self.emit(app);
    }

    pub fn output_of(&self, id: &str) -> Option<PathBuf> {
        self.jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|j| j.id == id && j.status == "done")
            .map(|j| PathBuf::from(&j.output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_and_needs() {
        assert_eq!(targets_for("pdf")[0], "xlsx");
        assert!(targets_for("docx").contains(&"md") && !targets_for("docx").contains(&"docx"));
        assert_eq!(targets_for("doc"), ["pdf"]);
        assert_eq!(needs("pdf", "docx"), "pdfium");
        assert_eq!(targets_for("pdf")[2], "pdf");
        assert_eq!(needs("md", "docx"), "pandoc");
        assert_eq!(needs("xlsx", "csv"), "");
    }
}

/// Gerçek pdfium ile uçtan uca deneme: `GMID_BELGE=<klasör>` (içinde Araclar/pdfium kütüphanesi ve ekstre.pdf).
#[cfg(test)]
mod live {
    use super::*;

    /// Windows OCR yerine tesseract (yalnız Linux denemesi).
    fn tess(img: &image::DynamicImage) -> Result<Vec<table::Piece>, String> {
        let tmp = std::env::temp_dir().join("gmid-ocr-test.png");
        img.save(&tmp).map_err(|e| e.to_string())?;
        let o = std::process::Command::new("tesseract")
            .arg(&tmp)
            .args(["stdout", "tsv"])
            .output()
            .map_err(|e| e.to_string())?;
        let txt = String::from_utf8_lossy(&o.stdout).into_owned();
        Ok(txt
            .lines()
            .skip(1)
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                if c.len() < 12 || c[0] != "5" || c[11].trim().is_empty() {
                    return None;
                }
                let n = |i: usize| c[i].parse::<f32>().ok();
                Some(table::Piece {
                    x: n(6)?,
                    y: n(7)?,
                    w: n(8)?,
                    h: n(9)?,
                    t: c[11].to_string(),
                })
            })
            .collect())
    }

    #[test]
    #[ignore]
    fn reorder_pages() {
        let base = PathBuf::from(std::env::var("GMID_BELGE").expect("GMID_BELGE"));
        let root = base.join("root");
        let input = base.join("ekstre.pdf");
        let th = pdf::thumbs(&root, &input, 180).unwrap();
        assert_eq!(th.len(), 3);
        let (orig, _) = pdf::text_lines(&root, &input, None, &|_| {}).unwrap();
        let out = base.join("sirali.pdf");
        pdf::extract(&root, &input, &[2, 0], &out).unwrap();
        let (got, _) = pdf::text_lines(&root, &out, None, &|_| {}).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], orig[2]);
        assert_eq!(got[1], orig[0]);
    }

    #[test]
    #[ignore]
    fn scanned_pipeline() {
        let base = PathBuf::from(std::env::var("GMID_BELGE").expect("GMID_BELGE"));
        let root = base.join("root");
        let input = base.join("scan.pdf");
        assert_eq!(pdf::scanned_pages(&root, &input).unwrap(), (2, 2));
        let (lines, read) = pdf::text_lines(&root, &input, Some(&tess), &|_| {}).unwrap();
        println!("{lines:?}");
        assert_eq!(read, 2);
        assert!(lines[0].iter().any(|l| l.contains("Invoice")));
        let out = base.join("scan-aranabilir.pdf");
        let (done, n) = pdf::searchable(&root, &input, &out, &tess, &|_| {}).unwrap();
        assert_eq!((done, n), (2, 2));
        assert_eq!(pdf::scanned_pages(&root, &out).unwrap(), (0, 2));
        // Aranabilir PDF'den yazı geri okunur.
        let (back, read) = pdf::text_lines(&root, &out, Some(&tess), &|_| {}).unwrap();
        assert_eq!(read, 0);
        println!("{back:?}");
        assert!(back[0].join(" ").contains("Customer"));
        assert!(back[1].join(" ").contains("Customer"));
    }

    #[test]
    #[ignore]
    fn secure_pipeline() {
        let base = PathBuf::from(std::env::var("GMID_BELGE").expect("GMID_BELGE"));
        let root = base.join("root");
        let big = base.join("big.pdf");
        for l in ["az", "orta", "cok"] {
            let out = base.join(format!("small-{l}.pdf"));
            let (a, b) = secure::compress(&big, &out, l, &|_| {}).unwrap();
            println!("{l}: {} -> {}", secure::mb(a), secure::mb(b));
            assert_eq!(pdf::page_count(&root, &out).unwrap(), 3);
        }
        let locked = base.join("locked.pdf");
        secure::protect(&big, &locked, "gizli123").unwrap();
        assert!(pdf::page_count(&root, &locked).is_err());
        assert!(secure::compress(&locked, &base.join("x.pdf"), "orta", &|_| {}).is_err());
        assert_eq!(
            secure::unlock(&locked, &base.join("u.pdf"), "yanlis").unwrap_err(),
            "Şifre yanlış."
        );
        let open = base.join("open.pdf");
        secure::unlock(&locked, &open, "gizli123").unwrap();
        assert_eq!(pdf::page_count(&root, &open).unwrap(), 3);
        assert!(secure::unlock(&open, &base.join("u.pdf"), "").is_err());
    }

    #[test]
    #[ignore]
    fn pdf_pipeline() {
        let base = PathBuf::from(std::env::var("GMID_BELGE").expect("GMID_BELGE"));
        let root = base.join("root");
        let input = base.join("ekstre.pdf");
        let n = pdf::page_count(&root, &input).unwrap();
        assert!(n >= 2);
        let pages = pdf::tables(&root, &input, None, &|_| {}).unwrap();
        for r in pages[0].rows.iter().take(5) {
            println!("{r:?}");
        }
        let sheets: Vec<_> = pages
            .into_iter()
            .enumerate()
            .map(|(i, s)| (format!("Sayfa {}", i + 1), s.rows))
            .collect();
        sheet::write_xlsx(&sheets, true, &base.join("out.xlsx")).unwrap();
        sheet::to_csv(&base.join("out.xlsx"), &base.join("out.csv")).unwrap();
        docx::write(
            &pdf::text_lines(&root, &input, None, &|_| {}).unwrap().0,
            &base.join("out.docx"),
        )
        .unwrap();
        let _ = std::fs::remove_dir_all(base.join("img"));
        pdf::to_images(&root, &input, &base.join("img"), "png", 100.0, &|_| {}).unwrap();
        pdf::from_images(
            &root,
            &[base.join("img/sayfa-01.png"), base.join("img/sayfa-02.png")],
            &base.join("img.pdf"),
            true,
            &|_| {},
        )
        .unwrap();
        pdf::merge(
            &root,
            &[input.clone(), base.join("img.pdf")],
            &base.join("merged.pdf"),
            &|_| {},
        )
        .unwrap();
        assert_eq!(
            pdf::page_count(&root, &base.join("merged.pdf")).unwrap(),
            n + 2
        );
        pdf::rotate(
            &root,
            &base.join("merged.pdf"),
            &[],
            90,
            &base.join("rot.pdf"),
        )
        .unwrap();
        pdf::delete(
            &root,
            &base.join("merged.pdf"),
            &pdf::parse_range("2-3", n + 2).unwrap(),
            &base.join("del.pdf"),
        )
        .unwrap();
        assert_eq!(pdf::page_count(&root, &base.join("del.pdf")).unwrap(), n);
        let _ = std::fs::remove_dir_all(base.join("split"));
        assert_eq!(
            pdf::split(
                &root,
                &base.join("merged.pdf"),
                &base.join("split"),
                &|_| {}
            )
            .unwrap(),
            n as usize + 2
        );
    }
}
