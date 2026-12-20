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
                            f.to_string().replace('.', ",")
                        }
                    }
                    Data::DateTime(d) => d
                        .as_datetime()
                        .map(|t| {
                            t.format("%d.%m.%Y %H:%M")
                                .to_string()
                                .trim_end_matches(" 00:00")
                                .to_string()
                        })
                        .unwrap_or_else(|| d.to_string()),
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
    let text = match String::from_utf8(raw.clone()) {
        Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
        Err(_) => raw.iter().map(|b| cp1254(*b)).collect(),
    };
    let first = text.lines().take(5).collect::<Vec<_>>().join("\n");
    let delim = b";,\t|"
        .iter()
        .copied()
        .max_by_key(|d| first.bytes().filter(|b| b == d).count())
        .unwrap_or(b';');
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
}
