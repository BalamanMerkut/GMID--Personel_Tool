// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! Excel ve CSV: PDF tablolarını .xlsx'e yazma, Excel/ODS → CSV, CSV → Excel.

use super::table::{decimal_comma, number};
use rust_xlsxwriter::{Format, Workbook};
use std::path::Path;

/// Tabloları Excel'e yazar. `one`: hepsi tek sekmede (sayfalar arasında boş satır), değilse sayfa başına sekme.
pub fn write_xlsx(
    sheets: &[(String, Vec<Vec<String>>)],
    one: bool,
    out: &Path,
) -> Result<(), String> {
    let mut wb = Workbook::new();
    let bold = Format::new().set_bold();
    let all: Vec<Vec<String>> = sheets.iter().flat_map(|(_, r)| r.clone()).collect();
    let comma = decimal_comma(&all);
    let groups: Vec<(String, Vec<Vec<String>>)> = if one {
        let mut rows = vec![];
        for (i, (_, r)) in sheets.iter().enumerate() {
            if i > 0 && !r.is_empty() && !rows.is_empty() {
                rows.push(vec![]);
            }
            rows.extend(r.iter().cloned());
        }
        vec![("Tablo".to_string(), rows)]
    } else {
        sheets.to_vec()
    };
    for (name, rows) in &groups {
        let ws = wb.add_worksheet();
        ws.set_name(safe_sheet_name(name))
            .map_err(|e| e.to_string())?;
        for (r, row) in rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                if cell.is_empty() {
                    continue;
                }
                let (r, c) = (r as u32, c as u16);
                let res = match number(cell, comma) {
                    Some(v) => ws.write_number(r, c, v),
                    None if r == 0 => ws.write_string_with_format(r, c, cell, &bold),
                    None => ws.write_string(r, c, cell),
                };
                res.map_err(|e| e.to_string())?;
            }
        }
        ws.autofit();
    }
    if groups.iter().all(|(_, r)| r.is_empty()) {
        return Err("Belgede okunabilir yazı bulunamadı.".into());
    }
    wb.save(out).map_err(|e| format!("Excel yazılamadı: {e}"))
}

fn safe_sheet_name(s: &str) -> String {
    let t: String = s
        .chars()
        .filter(|c| !matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\'))
        .take(31)
        .collect();
    if t.trim().is_empty() {
        "Sayfa".into()
    } else {
        t
    }
}

/// Excel/ODS'nin sekmeleri CSV olur: tek sekmeyse `out`, çoksa `out` yanında "ad - sekme.csv".
/// Türkçe Excel'in açabilmesi için ayraç noktalı virgül, başta UTF-8 imi.
pub fn to_csv(input: &Path, out: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    use calamine::{open_workbook_auto, Data, Reader};
    let mut wb = open_workbook_auto(input).map_err(|e| format!("Tablo açılamadı: {e}"))?;
    let names = wb.sheet_names().to_vec();
    let mut written = vec![];
    for name in &names {
        let range = wb.worksheet_range(name).map_err(|e| e.to_string())?;
        if range.is_empty() && names.len() > 1 {
            continue;
        }
        let path = if names.len() == 1 {
            out.to_path_buf()
        } else {
            let stem = out
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let safe: String = name
                .chars()
                .map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c })
                .collect();
            out.with_file_name(format!("{stem} - {safe}.csv"))
        };
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        for row in range.rows() {
            let cells: Vec<String> = row
                .iter()
                .map(|c| match c {
                    Data::Empty => String::new(),
                    Data::Float(f) => {
                        if f.fract() == 0.0 && f.abs() < 1e15 {
                            format!("{}", *f as i64)
                        } else {
                            kusurat(*f).to_string().replace('.', ",")
                        }
                    }
                    Data::DateTime(d) => tarih(d),
                    Data::Bool(b) => if *b { "DOĞRU" } else { "YANLIŞ" }.into(),
                    other => other.to_string(),
                })
                .collect();
            w.write_record(&cells).map_err(|e| e.to_string())?;
        }
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend(w.into_inner().map_err(|e| e.to_string())?);
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        written.push(path);
    }
    if written.is_empty() {
        return Err("Tabloda veri yok.".into());
    }
    Ok(written)
}

/// CSV → Excel. Ayraç (; , sekme) ve kodlama (UTF-8, değilse Windows-1254) kendiliğinden bulunur; sayılar sayı olur.
pub fn from_csv(input: &Path, out: &Path) -> Result<(), String> {
    let raw = std::fs::read(input).map_err(|e| e.to_string())?;
    let text = coz(&raw);
    // Excel'in "sep=;" satırı ayracı söyler, tablonun parçası değildir.
    let (delim, text) = match text.strip_prefix("sep=").and_then(|t| t.split_once('\n')) {
        Some((a, kalan)) if a.trim_end_matches('\r').len() == 1 => (a.as_bytes()[0], kalan),
        _ => (ayrac(&text), text.as_str()),
    };
    let mut r = csv::ReaderBuilder::new()
        .delimiter(delim)
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    let rows: Vec<Vec<String>> = r
        .records()
        .filter_map(Result::ok)
        .map(|rec| rec.iter().map(|s| s.trim().to_string()).collect())
        .collect();
    let name = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    write_xlsx(&[(name, rows)], false, out)
}

/// Excel 15 anlamlı hane tutar; 0,1 + 0,2 "0,30000000000000004" diye yazılmasın.
fn kusurat(f: f64) -> f64 {
    format!("{f:.14e}").parse().unwrap_or(f)
}

/// Tarih hücresi "05.03.2026", tarih ve saat "05.03.2026 09:05", yalnız saat "14:30" olur.
fn tarih(d: &calamine::ExcelDateTime) -> String {
    let Some(t) = d.as_datetime() else {
        return d.to_string();
    };
    let saat = t.format("%H:%M:%S").to_string();
    let saat = saat.strip_suffix(":00").unwrap_or(&saat);
    if (0.0..1.0).contains(&d.as_f64()) {
        saat.to_string()
    } else if saat == "00:00" {
        t.format("%d.%m.%Y").to_string()
    } else {
        format!("{} {saat}", t.format("%d.%m.%Y"))
    }
}

/// Dosyanın yazısı: UTF-8, UTF-16 (Excel'in "Unicode metin" kaydı), hiçbiri değilse Windows-1254.
fn coz(raw: &[u8]) -> String {
    let utf16 = |f: fn([u8; 2]) -> u16| {
        let v: Vec<u16> = raw[2..].chunks_exact(2).map(|c| f([c[0], c[1]])).collect();
        String::from_utf16_lossy(&v)
    };
    if raw.starts_with(&[0xFF, 0xFE]) {
        return utf16(u16::from_le_bytes);
    }
    if raw.starts_with(&[0xFE, 0xFF]) {
        return utf16(u16::from_be_bytes);
    }
    match std::str::from_utf8(raw) {
        Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
        Err(_) => raw.iter().map(|b| cp1254(*b)).collect(),
    }
}

/// Sütun ayracı: ilk satırların en çoğunda aynı sayıda geçen işaret. Tırnak içi sayılmaz. Eşitlikte virgül
/// en sona kalır, çünkü "Çay;1,50" satırındaki virgül kuruşundur.
fn ayrac(text: &str) -> u8 {
    const ADAY: [u8; 4] = *b";\t|,";
    let mut satirlar = vec![[0usize; 4]];
    let mut tirnak = false;
    for b in text.bytes() {
        match b {
            b'"' => tirnak = !tirnak,
            b'\n' if !tirnak => {
                if satirlar.len() == 20 {
                    break;
                }
                satirlar.push([0; 4]);
            }
            _ if !tirnak => {
                if let Some(k) = ADAY.iter().position(|a| *a == b) {
                    satirlar.last_mut().unwrap()[k] += 1;
                }
            }
            _ => {}
        }
    }
    let puan = |k: usize| {
        satirlar
            .iter()
            .filter(|s| s[k] > 0)
            .map(|s| satirlar.iter().filter(|x| x[k] == s[k]).count())
            .max()
            .unwrap_or(0)
    };
    let en = (0..4).rev().max_by_key(|k| puan(*k)).unwrap_or(0);
    ADAY[en]
}

/// Windows-1254 (Türkçe) tek bayt → karakter (yalnız Türkçe harfler ve sık işaretler; gerisi Latin-1).
fn cp1254(b: u8) -> char {
    match b {
        0xD0 => 'Ğ',
        0xDD => 'İ',
        0xDE => 'Ş',
        0xF0 => 'ğ',
        0xFD => 'ı',
        0xFE => 'ş',
        0x80 => '€',
        0x96 => '–',
        0x97 => '—',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        _ => b as char,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_roundtrip() {
        let d = std::env::temp_dir().join(format!("gmid-belge-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let csv_in = d.join("a.csv");
        std::fs::write(&csv_in, "Ad;Tutar\nÇay;1.234,50\nŞeker;12\n").unwrap();
        let x = d.join("a.xlsx");
        from_csv(&csv_in, &x).unwrap();
        let back = to_csv(&x, &d.join("b.csv")).unwrap();
        let s = std::fs::read_to_string(&back[0]).unwrap();
        assert!(s.contains("Çay;1234,5"), "{s}");
        assert!(s.contains("Şeker;12"), "{s}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn zor_csv_dosyalari() {
        assert_eq!(ayrac("Çay;1,50\nŞeker;2,75\n"), b';');
        assert_eq!(ayrac("\"Çay, demli\";3\n\"Su, soğuk, büyük\";4\n"), b';');
        assert_eq!(ayrac("name,amount\ntea,3\n"), b',');
        assert_eq!(ayrac("a\t1,5\nb\t2,5"), b'\t');
        assert_eq!(ayrac("Ad,Not\nAli,\"iyi; çalışkan\"\n"), b',');
        let mut u = vec![0xFF, 0xFE];
        u.extend("Ad\tŞeker\n".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(coz(&u), "Ad\tŞeker\n");
        assert_eq!(coz(b"\xDEehir"), "Şehir");
        assert_eq!(coz("\u{feff}Çay".as_bytes()), "Çay");
        assert_eq!(kusurat(0.1 + 0.2).to_string(), "0.3");
        assert_eq!(kusurat(-1234.5).to_string(), "-1234.5");
    }

    #[test]
    fn saat_ve_tarih_hucreleri() {
        let f = |v: f64| {
            tarih(&calamine::ExcelDateTime::new(
                v,
                calamine::ExcelDateTimeType::DateTime,
                false,
            ))
        };
        assert_eq!(f(0.604_166_666_7), "14:30");
        assert_eq!(f(46_086.0), "05.03.2026");
        assert_eq!(f(46_086.378_472_222_2), "05.03.2026 09:05");
    }

    #[test]
    fn sep_satiri_tabloya_girmez() {
        let d = std::env::temp_dir().join(format!("gmid-sep-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.csv"), "sep=;\r\nÇay;1,50\r\n").unwrap();
        from_csv(&d.join("a.csv"), &d.join("a.xlsx")).unwrap();
        let y = to_csv(&d.join("a.xlsx"), &d.join("b.csv")).unwrap();
        let s = std::fs::read_to_string(&y[0]).unwrap();
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(s, "\u{feff}Çay;1,5\n");
    }
}
