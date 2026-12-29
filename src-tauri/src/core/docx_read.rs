use std::fs::File;
use std::io::Read;
use std::path::Path;

/// DOCX içindeki açılmış `word/document.xml` için üst sınır (ZIP bomb koruması).
pub const MAX_EXTRACTED_XML_BYTES: u64 = 32 * 1024 * 1024;

/// DOCX (WordprocessingML) dosyasından düz metin çıkarır.
///
/// DOCX de bir ZIP arşividir; belge `word/document.xml` içinde tutulur.
pub fn read_docx_text(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|e| format!("Dosya açılamadı: {}", e))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|_| "Dosya bir DOCX (ZIP) arşivi değil.".to_string())?;

    let entry = archive
        .by_name("word/document.xml")
        .map_err(|_| "DOCX içinde word/document.xml bulunamadı.".to_string())?;
    let mut buf = Vec::new();
    entry
        .take(MAX_EXTRACTED_XML_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("DOCX içeriği okunamadı: {}", e))?;
    if buf.len() as u64 > MAX_EXTRACTED_XML_BYTES {
        return Err("DOCX içeriği güvenlik sınırını (32 MB) aşıyor.".to_string());
    }
    let xml = String::from_utf8(buf).map_err(|e| format!("DOCX içeriği okunamadı: {}", e))?;

    Ok(xml_to_text(&xml))
}

fn xml_to_text(xml: &str) -> String {
    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut out = String::with_capacity(xml.len());
    let mut skip_depth: usize = 0;
    let mut pending_break = false;

    while let Ok(event) = reader.read_event() {
        let is_empty = matches!(event, quick_xml::events::Event::Empty(_));
        match event {
            quick_xml::events::Event::Start(tag) | quick_xml::events::Event::Empty(tag) => {
                let name = tag.name().as_ref().to_ascii_lowercase();
                if skip_depth > 0 {
                    if !is_empty {
                        skip_depth += 1;
                    }
                    continue;
                }
                match name.as_str() {
                    "w:p" | "w:tr" | "w:br" | "w:cr" => {
                        if !out.is_empty() && !out.ends_with('\n') && !out.ends_with('\t') {
                            out.push('\n');
                        }
                        pending_break = false;
                    }
                    "w:tab" => out.push('\t'),
                    "w:tc" => out.push('\t'),
                    "w:sectPr" | "w:tblPr" | "w:trPr" | "w:pPr" if !is_empty => {
                        skip_depth = 1;
                    }
                    _ => {}
                }
            }
            quick_xml::events::Event::End(tag) => {
                let name = tag.name().as_ref().to_ascii_lowercase();
                if skip_depth > 0 {
                    skip_depth -= 1;
                    continue;
                }
                match name.as_str() {
                    "w:p" | "w:tr" => pending_break = true,
                    "w:tc" => pending_break = true,
                    _ => {}
                }
            }
            quick_xml::events::Event::Text(text) => {
                if skip_depth > 0 {
                    continue;
                }
                let raw = text.as_ref();
                if raw.trim().is_empty()
                    && (raw.contains('\n') || raw.contains('\r') || out.is_empty() || out.ends_with('\n'))
                {
                    continue;
                }
                if pending_break {
                    if !out.is_empty() && !out.ends_with('\n') {
                        out.push('\n');
                    }
                    pending_break = false;
                }
                out.push_str(raw);
            }
            quick_xml::events::Event::GeneralRef(entity) => {
                if skip_depth > 0 {
                    continue;
                }
                if pending_break {
                    if !out.is_empty() && !out.ends_with('\n') {
                        out.push('\n');
                    }
                    pending_break = false;
                }
                if let Ok(Some(ch)) = entity.resolve_char_ref() {
                    out.push(ch);
                } else {
                    match entity.as_ref() {
                        "amp" => out.push('&'),
                        "lt" => out.push('<'),
                        "gt" => out.push('>'),
                        "quot" => out.push('"'),
                        "apos" => out.push('\''),
                        other => {
                            out.push('&');
                            out.push_str(other);
                            out.push(';');
                        }
                    }
                }
            }
            quick_xml::events::Event::Eof => break,
            _ => {}
        }
    }

    out.lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}
