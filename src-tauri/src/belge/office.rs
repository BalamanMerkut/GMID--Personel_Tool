// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Office belgeleri: bilgisayarda Microsoft Office varsa onun kendisiyle (PowerShell üzerinden, görünmez),
//! yoksa kuruluysa LibreOffice ile. İkisi de yoksa açıkça söylenir; hiçbir şey kendiliğinden kurulmaz.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(serde::Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Apps {
    pub word: bool,
    pub excel: bool,
    pub powerpoint: bool,
    pub libreoffice: bool,
}

#[cfg(windows)]
fn com_registered(prog_id: &str) -> bool {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CLASSES_ROOT, RRF_RT_ANY};
    let mut buf = [0u16; 256];
    let mut size = (buf.len() * 2) as u32;
    unsafe {
        RegGetValueW(
            HKEY_CLASSES_ROOT,
            &HSTRING::from(format!("{prog_id}\\CLSID")),
            None,
            RRF_RT_ANY,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
        .is_ok()
    }
}
#[cfg(not(windows))]
fn com_registered(_: &str) -> bool {
    false
}

pub fn soffice() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = vec![];
    for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        if let Some(p) = std::env::var_os(var) {
            c.push(
                PathBuf::from(p)
                    .join("LibreOffice")
                    .join("program")
                    .join("soffice.exe"),
            );
        }
    }
    if !cfg!(windows) {
        c.push("/usr/bin/soffice".into());
        c.push("/usr/bin/libreoffice".into());
    }
    c.into_iter().find(|p| p.is_file())
}

pub fn apps() -> Apps {
    Apps {
        word: com_registered("Word.Application"),
        excel: com_registered("Excel.Application"),
        powerpoint: com_registered("PowerPoint.Application"),
        libreoffice: soffice().is_some(),
    }
}

/// Hangi Office uygulaması açar: "word" | "excel" | "powerpoint".
pub fn family(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "doc" | "docx" | "docm" | "rtf" | "odt" | "dot" | "dotx" | "wpd" => "word",
        "xls" | "xlsx" | "xlsm" | "xlsb" | "ods" | "csv" => "excel",
        "ppt" | "pptx" | "pptm" | "pps" | "ppsx" | "odp" => "powerpoint",
        _ => return None,
    })
}

const TIMEOUT: Duration = Duration::from_secs(240);

fn run(mut cmd: Command, what: &str) -> Result<(), String> {
    crate::util::hide_console(&mut cmd);
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{what} başlatılamadı: {e}"))?;
    let t0 = Instant::now();
    loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            if st.success() {
                return Ok(());
            }
            let mut err = String::new();
            if let Some(mut e) = child.stderr.take() {
                use std::io::Read;
                let _ = e.read_to_string(&mut err);
            }
            let line = err
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with("At line") && !l.starts_with('+'))
                .unwrap_or("bilinmeyen hata")
                .to_string();
            return Err(format!("{what} dönüştüremedi: {line}"));
        }
        if t0.elapsed() > TIMEOUT {
            crate::util::kill_tree(child.id());
            return Err(format!("{what} yanıt vermedi (4 dk). Açık bir uyarı penceresi olabilir; uygulamayı kapatıp yeniden dene."));
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Word/Excel/PowerPoint'in kendisiyle PDF'e (en doğru sonuç).
fn office_to_pdf(fam: &str, input: &Path, out: &Path) -> Result<(), String> {
    let script = match fam {
        "word" => "$ErrorActionPreference='Stop';$a=New-Object -ComObject Word.Application;$a.Visible=$false;$a.DisplayAlerts=0;try{$d=$a.Documents.Open($env:GMID_IN,$false,$true,$false);$d.ExportAsFixedFormat($env:GMID_OUT,17);$d.Close(0)}finally{$a.Quit()}",
        "excel" => "$ErrorActionPreference='Stop';$a=New-Object -ComObject Excel.Application;$a.Visible=$false;$a.DisplayAlerts=$false;try{$w=$a.Workbooks.Open($env:GMID_IN,0,$true);$w.ExportAsFixedFormat(0,$env:GMID_OUT);$w.Close($false)}finally{$a.Quit()}",
        _ => "$ErrorActionPreference='Stop';$a=New-Object -ComObject PowerPoint.Application;try{$p=$a.Presentations.Open($env:GMID_IN,-1,0,0);$p.SaveAs($env:GMID_OUT,32);$p.Close()}finally{$a.Quit()}",
    };
    ps(
        script,
        input,
        out,
        match fam {
            "word" => "Word",
            "excel" => "Excel",
            _ => "PowerPoint",
        },
    )
}

fn ps(script: &str, input: &Path, out: &Path, what: &str) -> Result<(), String> {
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        script,
    ])
    // Yollar komuta yazılmaz, ortam değişkeniyle geçer (tırnak/özel karakter sorunu olmasın).
    .env("GMID_IN", input)
    .env("GMID_OUT", out);
    run(cmd, what)?;
    if out.is_file() {
        Ok(())
    } else {
        Err(format!("{what} dosyayı yazmadı."))
    }
}

/// LibreOffice ile dönüştürür: çıktı geçici klasöre yazılır, sonra yerine taşınır.
fn lo_convert(
    soffice: &Path,
    input: &Path,
    out: &Path,
    target: &str,
    pdf_in: bool,
) -> Result<(), String> {
    let tmp = std::env::temp_dir().join(format!("gmid-lo-{}", crate::util::new_id()));
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let mut cmd = Command::new(soffice);
    // Ayrı profil: açık bir LibreOffice penceresi varsa ona takılmasın.
    let profile = format!(
        "-env:UserInstallation=file:///{}",
        tmp.join("profil").to_string_lossy().replace('\\', "/")
    );
    cmd.arg(profile)
        .args(["--headless", "--norestore", "--nologo"]);
    if pdf_in {
        cmd.arg("--infilter=writer_pdf_import");
    }
    cmd.arg("--convert-to")
        .arg(target)
        .arg("--outdir")
        .arg(&tmp)
        .arg(input);
    let r = run(cmd, "LibreOffice");
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = target.split(':').next().unwrap_or(target);
    let made = tmp.join(format!("{stem}.{ext}"));
    let res = r.and_then(|_| {
        if made.is_file() {
            std::fs::rename(&made, out)
                .or_else(|_| std::fs::copy(&made, out).map(|_| ()))
                .map_err(|e| e.to_string())
        } else {
            Err("LibreOffice dosyayı yazmadı.".into())
        }
    });
    let _ = std::fs::remove_dir_all(&tmp);
    res
}

/// Office belgesi → PDF. Hangi yolla yapıldığı döner (bilgi için).
pub fn to_pdf(input: &Path, out: &Path) -> Result<&'static str, String> {
    let ext = super::ext(input);
    let fam = family(&ext).ok_or("Bu dosya türü PDF'e çevrilemiyor.")?;
    let a = apps();
    let has = match fam {
        "word" => a.word,
        "excel" => a.excel,
        _ => a.powerpoint,
    };
    if has && cfg!(windows) {
        match office_to_pdf(fam, input, out) {
            Ok(()) => return Ok("Microsoft Office"),
            Err(e) if soffice().is_none() => return Err(e),
            Err(e) => {
                crate::log::write(&format!("Belge: Office olmadı, LibreOffice deneniyor: {e}"))
            }
        }
    }
    if let Some(s) = soffice() {
        lo_convert(&s, input, out, "pdf", false)?;
        return Ok("LibreOffice");
    }
    Err("PDF'e çevirmek için Microsoft Office ya da ücretsiz LibreOffice gerekiyor (libreoffice.org).".into())
}

/// PDF → Word. Word 2013 ve sonrası PDF'i düzenlenebilir belgeye kendisi çevirir; yoksa LibreOffice;
/// o da yoksa `None` (çağıran yalnız yazıyı aktaran yedek yolu kullanır).
pub fn pdf_to_docx(input: &Path, out: &Path) -> Option<Result<&'static str, String>> {
    let a = apps();
    if a.word && cfg!(windows) {
        let script = "$ErrorActionPreference='Stop';$a=New-Object -ComObject Word.Application;$a.Visible=$false;$a.DisplayAlerts=0;try{$d=$a.Documents.Open($env:GMID_IN,$false,$true,$false);$d.SaveAs2($env:GMID_OUT,16);$d.Close(0)}finally{$a.Quit()}";
        match ps(script, input, out, "Word") {
            Ok(()) => return Some(Ok("Microsoft Word")),
            Err(e) if soffice().is_none() => return Some(Err(e)),
            Err(e) => crate::log::write(&format!("Belge: Word olmadı, LibreOffice deneniyor: {e}")),
        }
    }
    let s = soffice()?;
    Some(lo_convert(&s, input, out, "docx:MS Word 2007 XML", true).map(|_| "LibreOffice"))
}
