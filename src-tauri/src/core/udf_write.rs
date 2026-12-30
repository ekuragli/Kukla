use std::io::{Cursor, Write};
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const UYAP_PAGE_FORMAT: &str = r#"<pageFormat mediaSizeName="1" leftMargin="42.51968479156494" rightMargin="42.51968479156494" topMargin="42.51968479156494" bottomMargin="42.51968479156494" paperOrientation="1" headerFOffset="20.0" footerFOffset="20.0" />"#;

const UYAP_STYLES: &str = r#"<styles><style name="default" description="Geçerli" family="Times New Roman" size="12" bold="false" italic="false" foreground="-16777216" FONT_ATTRIBUTE_KEY="javax.swing.plaf.FontUIResource[family=Times New Roman,name=Times New Roman,style=plain,size=12]" /><style name="hvl-default" family="Times New Roman" size="12" description="Gövde" /></styles>"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "text", rename_all = "snake_case")]
pub enum UdfBlock {
    CourtHeader(String),
    RightMeta(String),
    SectionTitle(String),
    BodyParagraph(String),
    PrecedentQuote(String),
    ExhibitItem(String),
    SignatureBlock(String),
}

struct ParagraphSpec {
    text: String,
    alignment: u8,
    left_indent: &'static str,
    right_indent: &'static str,
    first_line_indent: Option<&'static str>,
    bold: bool,
    italic: bool,
}

/// CDATA içinde `]]>` dizisini güvenli şekilde böler.
fn escape_cdata(text: &str) -> String {
    text.replace("]]>", "]]]]><![CDATA[>")
}

/// Düz metni UYAP Doküman Editörü 1.8 uyumlu `.udf` (ZIP + `content.xml`) baytlarına çevirir.
pub fn build_udf_bytes(text: &str, title: Option<&str>) -> Result<Vec<u8>, anyhow::Error> {
    let mut specs = Vec::new();
    if let Some(title) = title.map(str::trim).filter(|value| !value.is_empty()) {
        specs.push(ParagraphSpec {
            text: title.to_string(),
            alignment: 0,
            left_indent: "0.0",
            right_indent: "0.0",
            first_line_indent: None,
            bold: true,
            italic: false,
        });
    }
    for line in text.lines() {
        specs.push(ParagraphSpec {
            text: line.to_string(),
            alignment: 0,
            left_indent: "0.0",
            right_indent: "0.0",
            first_line_indent: None,
            bold: false,
            italic: false,
        });
    }
    encode_udf_paragraphs(&specs)
}

/// Zengin mizanpaj bloklarını UYAP 1.8 uyumlu `.udf` baytlarına çevirir.
pub fn build_rich_udf_bytes(blocks: &[UdfBlock]) -> Result<Vec<u8>, anyhow::Error> {
    let mut specs = Vec::new();
    for block in blocks {
        let (raw, alignment, left_indent, right_indent, first_line_indent, bold, italic) =
            match block {
                UdfBlock::CourtHeader(s) => (s.as_str(), 1, "0.0", "0.0", None, true, false),
                UdfBlock::RightMeta(s) => (s.as_str(), 2, "0.0", "0.0", None, false, false),
                UdfBlock::SectionTitle(s) => (s.as_str(), 0, "0.0", "0.0", None, true, false),
                UdfBlock::BodyParagraph(s) => (s.as_str(), 3, "0.0", "0.0", Some("28.35"), false, false),
                UdfBlock::PrecedentQuote(s) => (s.as_str(), 3, "36.0", "18.0", None, false, true),
                UdfBlock::ExhibitItem(s) => (s.as_str(), 0, "18.0", "0.0", None, false, false),
                UdfBlock::SignatureBlock(s) => (s.as_str(), 2, "0.0", "0.0", None, false, false),
            };
        for line in raw.lines() {
            specs.push(ParagraphSpec {
                text: line.to_string(),
                alignment,
                left_indent,
                right_indent,
                first_line_indent,
                bold,
                italic,
            });
        }
    }
    encode_udf_paragraphs(&specs)
}

/// Düz dilekçe metnini ve ek listesini otomatik mizanpaj bloklarına ayırır.
pub fn draft_text_to_udf_blocks(title: &str, body: &str, exhibits: &[String]) -> Vec<UdfBlock> {
    let mut blocks = Vec::new();
    let trimmed_title = title.trim();
    if !trimmed_title.is_empty() {
        blocks.push(UdfBlock::CourtHeader(trimmed_title.to_string()));
    }
    for raw_line in body.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if is_section_heading(line) {
            blocks.push(UdfBlock::SectionTitle(line.to_string()));
        } else if line.starts_with('>') || line.starts_with('"') || is_precedent_line(line) {
            blocks.push(UdfBlock::PrecedentQuote(line.trim_start_matches('>').trim().to_string()));
        } else {
            blocks.push(UdfBlock::BodyParagraph(line.to_string()));
        }
    }
    if !exhibits.is_empty() {
        blocks.push(UdfBlock::SectionTitle("EKLER:".to_string()));
        for (idx, item) in exhibits.iter().enumerate() {
            let label = item.trim();
            if label.to_uppercase().starts_with("EK-") {
                blocks.push(UdfBlock::ExhibitItem(label.to_string()));
            } else {
                blocks.push(UdfBlock::ExhibitItem(format!("EK-{}: {}", idx + 1, label)));
            }
        }
    }
    blocks
}

fn is_section_heading(line: &str) -> bool {
    let upper_known = [
        "AÇIKLAMALAR",
        "HUKUKİ NEDENLER",
        "HUKUKI NEDENLER",
        "DELİLLER",
        "DELILLER",
        "SONUÇ VE İSTEM",
        "SONUC VE ISTEM",
        "NETİCE-İ TALEP",
        "EKLER",
    ];
    let normalized = line.trim_end_matches(':').trim().to_uppercase();
    if upper_known.contains(&normalized.as_str()) {
        return true;
    }
    let letters: Vec<char> = line.chars().filter(|c| c.is_alphabetic()).collect();
    !letters.is_empty() && letters.len() <= 40 && letters.iter().all(|c| c.is_uppercase())
}

fn is_precedent_line(line: &str) -> bool {
    let has_court = line.contains("Yargıtay") || line.contains("Danıştay") || line.contains("AYM");
    has_court && (line.contains("E.") || line.contains("K."))
}

fn encode_udf_paragraphs(specs: &[ParagraphSpec]) -> Result<Vec<u8>, anyhow::Error> {
    let fallback = ParagraphSpec {
        text: String::new(),
        alignment: 0,
        left_indent: "0.0",
        right_indent: "0.0",
        first_line_indent: None,
        bold: false,
        italic: false,
    };
    let slice: &[ParagraphSpec] = if specs.is_empty() {
        std::slice::from_ref(&fallback)
    } else {
        specs
    };

    let mut content = String::new();
    let mut elements = String::from(r#"<elements resolver="hvl-default">"#);
    let mut utf16_offset: usize = 0;

    for (idx, spec) in slice.iter().enumerate() {
        let len_utf16 = spec.text.encode_utf16().count();
        let has_newline = idx + 1 < slice.len();
        content.push_str(&spec.text);
        if has_newline {
            content.push('\n');
        }
        let run_len = len_utf16 + usize::from(has_newline);
        let first_attr = spec
            .first_line_indent
            .map(|v| format!(r#" FirstLineIndent="{v}""#))
            .unwrap_or_default();
        elements.push_str(&format!(
            r#"<paragraph Alignment="{}" LeftIndent="{}" RightIndent="{}"{}>"#,
            spec.alignment, spec.left_indent, spec.right_indent, first_attr
        ));
        let bold_attr = if spec.bold { r#" bold="true""# } else { "" };
        let italic_attr = if spec.italic { r#" italic="true""# } else { "" };
        elements.push_str(&format!(
            r#"<content startOffset="{}" length="{}" family="Times New Roman" size="12"{}{} />"#,
            utf16_offset, run_len, bold_attr, italic_attr
        ));
        elements.push_str("</paragraph>");
        utf16_offset += run_len;
    }
    elements.push_str("</elements>");

    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" ?><template format_id="1.8"><content><![CDATA[{}]]></content><properties>{}</properties>{}{}</template>"#,
        escape_cdata(&content),
        UYAP_PAGE_FORMAT,
        elements,
        UYAP_STYLES
    );

    let mut buffer = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut buffer);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        writer.start_file("content.xml", options)?;
        writer.write_all(xml.as_bytes())?;
        writer.finish()?;
    }

    Ok(buffer.into_inner())
}
