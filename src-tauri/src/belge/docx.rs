// Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
//! En basit .docx: yalnız paragraflar ve sayfa sonları. Word ya da LibreOffice yokken PDF'in yazısını
//! düzenlenebilir belgeye aktarmak için (biçim, resim, tablo gelmez).

use std::io::Write;
use std::path::Path;

fn esc(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\t')
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `pages`: sayfa başına satırlar. Her satır bir paragraf; yalnız kayan uzun satırlar birleşir.
pub fn write(pages: &[Vec<String>], out: &Path) -> Result<(), String> {
    let mut body = String::new();
    for (i, lines) in pages.iter().enumerate() {
        let mut para: Vec<&str> = vec![];
        let flush = |para: &mut Vec<&str>, body: &mut String| {
            if !para.is_empty() {
                body.push_str(&format!(
                    "<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                    esc(&para.join(" "))
                ));
                para.clear();
            }
        };
        for (k, l) in lines.iter().enumerate() {
            let t = l.trim();
            if t.is_empty() {
                flush(&mut para, &mut body);
                continue;
            }
            para.push(t);
            // Satır yalnız uzun, cümle bitmemiş ve sonraki küçük harfle sürüyorsa (kayan paragraf) birleşir;
            // tablo satırları, başlıklar ve kısa satırlar kendi paragrafında kalır.
            let next = lines.get(k + 1).map(|n| n.trim()).unwrap_or("");
            let wraps = t.chars().count() > 50
                && !t.ends_with(['.', ':', '!', '?', ';'])
                && next.chars().next().is_some_and(char::is_lowercase);
            if !wraps {
                flush(&mut para, &mut body);
            }
        }
        flush(&mut para, &mut body);
        if i + 1 < pages.len() {
            body.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>");
        }
    }
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1134" w:header="0" w:footer="0" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    );
    let files: [(&str, String); 3] = [
        ("[Content_Types].xml", r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.into()),
        ("_rels/.rels", r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.into()),
        ("word/document.xml", doc),
    ];
    let f = std::fs::File::create(out).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(f);
    let opt = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in files {
        z.start_file(name, opt).map_err(|e| e.to_string())?;
        z.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok(())
}
