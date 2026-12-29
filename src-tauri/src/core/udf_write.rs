use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const UYAP_PAGE_FORMAT: &str = r#"<pageFormat mediaSizeName="1" leftMargin="42.51968479156494" rightMargin="42.51968479156494" topMargin="42.51968479156494" bottomMargin="42.51968479156494" paperOrientation="1" headerFOffset="20.0" footerFOffset="20.0" />"#;

const UYAP_STYLES: &str = r#"<styles><style name="default" description="Geçerli" family="Times New Roman" size="12" bold="false" italic="false" foreground="-16777216" FONT_ATTRIBUTE_KEY="javax.swing.plaf.FontUIResource[family=Times New Roman,name=Times New Roman,style=plain,size=12]" /><style name="hvl-default" family="Times New Roman" size="12" description="Gövde" /></styles>"#;

/// CDATA içinde `]]>` dizisini güvenli şekilde böler.
fn escape_cdata(text: &str) -> String {
    text.replace("]]>", "]]]]><![CDATA[>")
}

/// Düz metni UYAP Doküman Editörü 1.8 uyumlu `.udf` (ZIP + `content.xml`) baytlarına çevirir.
pub fn build_udf_bytes(text: &str, title: Option<&str>) -> Result<Vec<u8>, anyhow::Error> {
    let mut lines: Vec<(&str, bool)> = Vec::new();
    if let Some(title) = title.map(str::trim).filter(|value| !value.is_empty()) {
        lines.push((title, true));
    }
    for line in text.lines() {
        lines.push((line, false));
    }
    if lines.is_empty() {
        lines.push(("", false));
    }

    let mut content = String::new();
    let mut elements = String::from(r#"<elements resolver="hvl-default">"#);
    let mut utf16_offset: usize = 0;

    for (idx, (line, is_bold)) in lines.iter().enumerate() {
        let len_utf16 = line.encode_utf16().count();
        let has_newline = idx + 1 < lines.len();

        content.push_str(line);
        if has_newline {
            content.push('\n');
        }

        let run_len = len_utf16 + usize::from(has_newline);
        elements.push_str(r#"<paragraph Alignment="0" LeftIndent="0.0" RightIndent="0.0">"#);
        if *is_bold {
            elements.push_str(&format!(
                r#"<content startOffset="{}" length="{}" family="Times New Roman" size="12" bold="true" />"#,
                utf16_offset, run_len
            ));
        } else {
            elements.push_str(&format!(
                r#"<content startOffset="{}" length="{}" family="Times New Roman" size="12" />"#,
                utf16_offset, run_len
            ));
        }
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
