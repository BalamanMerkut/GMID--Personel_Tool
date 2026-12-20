// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Metin belgeleri arası (Word, ODT, Markdown, HTML, düz yazı, EPUB) pandoc ile. pandoc uygulamayla gelmez:
//! ilk kullanımda Araclar/pandoc altına iner (~38 MB), özeti denetlenir.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
const PKG: (&str, &str, &str) = (
    "https://github.com/jgm/pandoc/releases/download/3.6.4/pandoc-3.6.4-windows-x86_64.zip",
    "a9e5feb3d56d2fb0e3e765d1c33b8ee6b72e6963d7de31504edeec8cd1be34b1",
    "pandoc-3.6.4/pandoc.exe",
);
#[cfg(not(windows))]
const PKG: (&str, &str, &str) = ("", "", "");

pub const MB: u32 = 38;

fn exe(root: &Path) -> PathBuf {
    crate::downloader::tools::dir(root)
        .join("pandoc")
        .join(if cfg!(windows) {
            "pandoc.exe"
        } else {
            "pandoc"
        })
}

fn found(root: &Path) -> Option<PathBuf> {
    let p = exe(root);
    if p.is_file() {
        return Some(p);
    }
    // Geliştirme/deneme: sistemde kuruluysa.
    (!cfg!(windows))
        .then(|| PathBuf::from("/usr/bin/pandoc"))
        .filter(|p| p.is_file())
        .or_else(|| {
            std::env::var_os("GMID_PANDOC")
                .map(PathBuf::from)
                .filter(|p| p.is_file())
        })
}

pub fn ready(root: &Path) -> bool {
    found(root).is_some()
}

pub fn ensure(root: &Path, progress: impl Fn(u64, u64)) -> Result<(), String> {
    if ready(root) {
        return Ok(());
    }
    if PKG.0.is_empty() {
        return Err("pandoc bu sistemde indirilemiyor.".into());
    }
    let d = exe(root)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let part = d.join("pandoc.zip.part");
    crate::downloader::tools::download(PKG.0, &part, progress)?;
    if super::sha_file(&part)? != PKG.1 {
        let _ = std::fs::remove_file(&part);
        return Err("pandoc bozuk indi (doğrulama tutmadı).".into());
    }
    let res = (|| {
        let f = std::fs::File::open(&part).map_err(|e| e.to_string())?;
        let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
        let mut e = z
            .by_name(PKG.2)
            .map_err(|_| "pandoc paketinde program yok.".to_string())?;
        let tmp = exe(root).with_extension("part2");
        let mut o = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        std::io::copy(&mut e, &mut o).map_err(|e| e.to_string())?;
        drop(o);
        std::fs::rename(&tmp, exe(root)).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_file(&part);
    res?;
    crate::log::write("Belge: pandoc indirildi");
    Ok(())
}

/// pandoc'un okuduğu biçim adı.
fn reader(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "docx" => "docx",
        "odt" => "odt",
        "md" | "markdown" => "markdown",
        "html" | "htm" => "html",
        "txt" => "markdown",
        "epub" => "epub",
        "rtf" => "rtf",
        _ => return None,
    })
}

fn writer(target: &str) -> Option<&'static str> {
    Some(match target {
        "docx" => "docx",
        "odt" => "odt",
        "md" => "gfm",
        "html" => "html5",
        "txt" => "plain",
        "epub" => "epub3",
        _ => return None,
    })
}

pub fn convertible(ext: &str) -> bool {
    reader(ext).is_some()
}

pub fn convert(root: &Path, input: &Path, out: &Path, target: &str) -> Result<(), String> {
    let exe = found(root).ok_or("pandoc kurulu değil.")?;
    let from = reader(&super::ext(input)).ok_or("Bu dosya türü okunamıyor.")?;
    let to = writer(target).ok_or("Bu hedef desteklenmiyor.")?;
    let mut cmd = Command::new(exe);
    cmd.arg("-f").arg(from).arg("-t").arg(to).arg("-o").arg(out);
    if to == "html5" {
        // Tek dosya: resimler içine gömülür, Türkçe karakterler doğru görünür.
        cmd.args(["--standalone", "--embed-resources", "--metadata", "lang=tr"]);
        let title = input
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        cmd.arg("--metadata").arg(format!("title={title}"));
    }
    if to == "gfm" || to == "html5" {
        // Belgedeki resimler dosyanın yanındaki klasöre çıkarılır (Markdown'da bağlantıyla görünür).
        if to == "gfm" {
            let media = out.with_extension("").to_string_lossy().into_owned() + " - resimler";
            cmd.arg(format!("--extract-media={media}"));
        }
    }
    cmd.arg(input)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    crate::util::hide_console(&mut cmd);
    let o = cmd
        .output()
        .map_err(|e| format!("pandoc başlatılamadı: {e}"))?;
    if o.status.success() && out.is_file() {
        Ok(())
    } else {
        let e = String::from_utf8_lossy(&o.stderr);
        Err(format!(
            "Dönüştürülemedi: {}",
            e.lines().next().unwrap_or("bilinmeyen hata")
        ))
    }
}
