use std::io::{Cursor, Write};

use printpdf::{
    BuiltinFont, Mm, Op, ParsedFont, PdfDocument, PdfFontHandle, PdfPage, PdfSaveOptions, Point,
    Pt, TextItem,
};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const CONTENT_TYPES_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;

const ROOT_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

const DOCUMENT_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>"#;

const FONT_SIZE: f32 = 9.0;
const LINE_HEIGHT_MM: f32 = 5.0;
const LEFT_MARGIN: f32 = 15.0;
const TOP_MARGIN: f32 = 280.0;
const BOTTOM_MARGIN: f32 = 20.0;
const MAX_CHARS_PER_LINE: usize = 88;

fn xml_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch < '\u{20}' && !matches!(ch, '\t' | '\n' | '\r') {
            continue;
        }
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

pub fn build_docx_bytes(
    report_text: &str,
    title: Option<&str>,
) -> Result<Vec<u8>, anyhow::Error> {
    let mut body = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#,
    );

    if let Some(title) = title.map(str::trim).filter(|value| !value.is_empty()) {
        body.push_str(
            r#"<w:p><w:r><w:rPr><w:b/><w:sz w:val="28"/><w:szCs w:val="28"/></w:rPr><w:t xml:space="preserve">"#,
        );
        body.push_str(&xml_escape(title));
        body.push_str("</w:t></w:r></w:p>");
    }

    for line in report_text.lines() {
        body.push_str(r#"<w:p><w:r><w:t xml:space="preserve">"#);
        body.push_str(&xml_escape(line));
        body.push_str("</w:t></w:r></w:p>");
    }

    body.push_str("<w:sectPr/></w:body></w:document>");

    let mut buffer = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut buffer);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        for (name, xml) in [
            ("[Content_Types].xml", CONTENT_TYPES_XML),
            ("_rels/.rels", ROOT_RELS_XML),
            ("word/_rels/document.xml.rels", DOCUMENT_RELS_XML),
            ("word/document.xml", body.as_str()),
        ] {
            writer.start_file(name, options)?;
            writer.write_all(xml.as_bytes())?;
        }
        writer.finish()?;
    }

    Ok(buffer.into_inner())
}

fn load_pdf_font(doc: &mut PdfDocument) -> PdfFontHandle {
    #[cfg(windows)]
    {
        for path in [
            r"C:\Windows\Fonts\arial.ttf",
            r"C:\Windows\Fonts\segoeui.ttf",
        ] {
            if let Ok(bytes) = std::fs::read(path) {
                let mut font_warnings = Vec::new();
                if let Some(font) = ParsedFont::from_bytes(&bytes, 0, &mut font_warnings) {
                    return PdfFontHandle::External(doc.add_font(&font));
                }
            }
        }
    }

    PdfFontHandle::Builtin(BuiltinFont::Helvetica)
}

pub fn char_count(text: &str) -> usize {
    text.chars().count()
}

pub fn wrap_text_line(line: &str, max_chars: usize) -> Vec<String> {
    if line.is_empty() {
        return vec![String::new()];
    }
    if char_count(line) <= max_chars {
        return vec![line.to_string()];
    }

    let mut lines = Vec::new();
    let mut current = String::new();

    for word in line.split_whitespace() {
        if char_count(word) > max_chars {
            if !current.is_empty() {
                lines.push(current);
                current = String::new();
            }
            let mut chunk = String::new();
            for ch in word.chars() {
                chunk.push(ch);
                if char_count(&chunk) >= max_chars {
                    lines.push(chunk);
                    chunk = String::new();
                }
            }
            if !chunk.is_empty() {
                current = chunk;
            }
            continue;
        }

        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };

        if char_count(&candidate) > max_chars && !current.is_empty() {
            lines.push(current);
            current = word.to_string();
        } else {
            current = candidate;
        }
    }

    if !current.is_empty() {
        lines.push(current);
    }

    if lines.is_empty() {
        vec![line.to_string()]
    } else {
        lines
    }
}

fn wrap_report_for_pdf(report_text: &str) -> Vec<String> {
    report_text
        .lines()
        .flat_map(|line| wrap_text_line(line, MAX_CHARS_PER_LINE))
        .collect()
}

pub fn build_pdf_bytes(report_text: &str) -> Result<Vec<u8>, anyhow::Error> {
    let mut doc = PdfDocument::new("Kukla İçtihat Raporu");
    let font_handle = load_pdf_font(&mut doc);
    let lines = wrap_report_for_pdf(report_text);
    let max_lines_per_page =
        ((TOP_MARGIN - BOTTOM_MARGIN) / LINE_HEIGHT_MM).floor().max(1.0) as usize;

    let mut pages = Vec::new();
    let chunks: Vec<&[String]> = if lines.is_empty() {
        vec![&[]]
    } else {
        lines.chunks(max_lines_per_page).collect()
    };

    for chunk in chunks {
        let mut ops = vec![
            Op::StartTextSection,
            Op::SetTextCursor {
                pos: Point {
                    x: Mm(LEFT_MARGIN).into(),
                    y: Mm(TOP_MARGIN).into(),
                },
            },
            Op::SetLineHeight { lh: Pt(14.0) },
            Op::SetFont {
                font: font_handle.clone(),
                size: Pt(FONT_SIZE),
            },
        ];

        for (index, line) in chunk.iter().enumerate() {
            if index > 0 {
                ops.push(Op::AddLineBreak);
            }
            if !line.is_empty() {
                ops.push(Op::ShowText {
                    items: vec![TextItem::Text(line.clone())],
                });
            }
        }
        ops.push(Op::EndTextSection);

        pages.push(PdfPage::new(Mm(210.0), Mm(297.0), ops));
    }

    let mut warnings = Vec::new();
    let bytes = doc.with_pages(pages).save(
        &PdfSaveOptions {
            subset_fonts: true,
            ..Default::default()
        },
        &mut warnings,
    );
    Ok(bytes)
}
