use std::io::{Cursor, Write};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::core::diff::{compare_texts, DiffOp};

const CONTENT_TYPES_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Override PartName="/word/comments.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml"/>
</Types>"#;

const ROOT_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

const DOCUMENT_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments" Target="comments.xml"/>
</Relationships>"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedlineComment {
    pub id: usize,
    pub anchor_snippet: String,
    pub author: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedlineExportResult {
    pub output_path: String,
    pub insertions: usize,
    pub deletions: usize,
    pub comments_count: usize,
}

/// İki metin arasındaki farkı gerçek OOXML Track Changes (`<w:del>`, `<w:ins>`, `comments.xml`) `.docx` olarak üretir.
pub fn build_track_changes_docx_bytes(
    title: &str,
    author: &str,
    original_text: &str,
    revised_text: &str,
    comments: &[RedlineComment],
) -> Result<(Vec<u8>, usize, usize), anyhow::Error> {
    let date_iso = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let safe_author = if author.trim().is_empty() { "Kukla Avukat" } else { author.trim() };
    let diff = compare_texts(original_text, revised_text);

    let mut rev_id: usize = 1;
    let mut insertions: usize = 0;
    let mut deletions: usize = 0;
    let mut body = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#,
    );

    if !title.trim().is_empty() {
        body.push_str(&format!(
            r#"<w:p><w:r><w:rPr><w:b/><w:sz w:val="28"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
            xml_escape(title.trim())
        ));
    }

    let mut attached_comments: Vec<bool> = vec![false; comments.len()];
    let mut i = 0;
    while i < diff.lines.len() {
        let line = &diff.lines[i];
        let next = diff.lines.get(i + 1);

        let (para_inner, plain_probe) = match (line.op, next.map(|n| n.op)) {
            (DiffOp::Removed, Some(DiffOp::Added)) => {
                let added = next.unwrap();
                i += 2;
                let inner = build_word_diff_runs(
                    &line.text,
                    &added.text,
                    safe_author,
                    &date_iso,
                    &mut rev_id,
                    &mut insertions,
                    &mut deletions,
                );
                (inner, format!("{} {}", line.text, added.text))
            }
            (DiffOp::Removed, _) => {
                i += 1;
                deletions += 1;
                let inner = wrap_del(&line.text, &mut rev_id, safe_author, &date_iso);
                (inner, line.text.clone())
            }
            (DiffOp::Added, _) => {
                i += 1;
                insertions += 1;
                let inner = wrap_ins(&line.text, &mut rev_id, safe_author, &date_iso);
                (inner, line.text.clone())
            }
            (DiffOp::Equal, _) => {
                i += 1;
                (format!(r#"<w:r><w:t xml:space="preserve">{}</w:t></w:r>"#, xml_escape(&line.text)), line.text.clone())
            }
        };

        let mut starts = String::new();
        let mut ends = String::new();
        for (cidx, c) in comments.iter().enumerate() {
            if !attached_comments[cidx] {
                let needle = c.anchor_snippet.trim();
                if !needle.is_empty() && plain_probe.contains(needle) {
                    starts.push_str(&format!(r#"<w:commentRangeStart w:id="{}"/>"#, c.id));
                    ends.push_str(&format!(
                        r#"<w:commentRangeEnd w:id="{}"/><w:r><w:commentReference w:id="{}"/></w:r>"#,
                        c.id, c.id
                    ));
                    attached_comments[cidx] = true;
                }
            }
        }
        body.push_str(&format!("<w:p>{starts}{para_inner}{ends}</w:p>"));
    }

    // Eşleşmeyen yorumları belge sonuna güvenli biçimde iliştir.
    for (cidx, c) in comments.iter().enumerate() {
        if !attached_comments[cidx] {
            let label = if c.anchor_snippet.trim().is_empty() {
                "Genel not"
            } else {
                c.anchor_snippet.trim()
            };
            body.push_str(&format!(
                r#"<w:p><w:commentRangeStart w:id="{0}"/><w:r><w:t xml:space="preserve">{1}</w:t></w:r><w:commentRangeEnd w:id="{0}"/><w:r><w:commentReference w:id="{0}"/></w:r></w:p>"#,
                c.id,
                xml_escape(label)
            ));
        }
    }

    body.push_str("<w:sectPr/></w:body></w:document>");
    let comments_xml = build_comments_xml(comments, safe_author, &date_iso);

    let mut buffer = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut buffer);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, xml) in [
            ("[Content_Types].xml", CONTENT_TYPES_XML),
            ("_rels/.rels", ROOT_RELS_XML),
            ("word/_rels/document.xml.rels", DOCUMENT_RELS_XML),
            ("word/document.xml", body.as_str()),
            ("word/comments.xml", comments_xml.as_str()),
        ] {
            writer.start_file(name, options)?;
            writer.write_all(xml.as_bytes())?;
        }
        writer.finish()?;
    }

    Ok((buffer.into_inner(), insertions, deletions))
}

fn build_word_diff_runs(
    old_line: &str,
    new_line: &str,
    author: &str,
    date_iso: &str,
    rev_id: &mut usize,
    insertions: &mut usize,
    deletions: &mut usize,
) -> String {
    let a: Vec<&str> = old_line.split_whitespace().collect();
    let b: Vec<&str> = new_line.split_whitespace().collect();
    let (n, m) = (a.len(), b.len());
    let w = m + 1;
    let mut dp = vec![0u32; (n + 1) * w];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i * w + j] = if a[i] == b[j] {
                dp[(i + 1) * w + (j + 1)] + 1
            } else {
                dp[(i + 1) * w + j].max(dp[i * w + (j + 1)])
            };
        }
    }
    let mut out = String::new();
    let (mut i, mut j) = (0usize, 0usize);
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            out.push_str(&format!(r#"<w:r><w:t xml:space="preserve">{} </w:t></w:r>"#, xml_escape(a[i])));
            i += 1;
            j += 1;
        } else if i < n && (j == m || dp[(i + 1) * w + j] >= dp[i * w + (j + 1)]) {
            *deletions += 1;
            out.push_str(&wrap_del(&format!("{} ", a[i]), rev_id, author, date_iso));
            i += 1;
        } else {
            *insertions += 1;
            out.push_str(&wrap_ins(&format!("{} ", b[j]), rev_id, author, date_iso));
            j += 1;
        }
    }
    out
}

fn wrap_del(text: &str, rev_id: &mut usize, author: &str, date_iso: &str) -> String {
    let id = *rev_id;
    *rev_id += 1;
    format!(
        r#"<w:del w:id="{id}" w:author="{}" w:date="{date_iso}"><w:r><w:delText xml:space="preserve">{}</w:delText></w:r></w:del>"#,
        xml_escape(author),
        xml_escape(text)
    )
}

fn wrap_ins(text: &str, rev_id: &mut usize, author: &str, date_iso: &str) -> String {
    let id = *rev_id;
    *rev_id += 1;
    format!(
        r#"<w:ins w:id="{id}" w:author="{}" w:date="{date_iso}"><w:r><w:t xml:space="preserve">{}</w:t></w:r></w:ins>"#,
        xml_escape(author),
        xml_escape(text)
    )
}

fn build_comments_xml(comments: &[RedlineComment], default_author: &str, date_iso: &str) -> String {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:comments xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    );
    for c in comments {
        let author = if c.author.trim().is_empty() { default_author } else { c.author.trim() };
        xml.push_str(&format!(
            r#"<w:comment w:id="{}" w:author="{}" w:date="{date_iso}"><w:p><w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p></w:comment>"#,
            c.id,
            xml_escape(author),
            xml_escape(&c.text)
        ));
    }
    xml.push_str("</w:comments>");
    xml
}

fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch < '\u{20}' && !matches!(ch, '\t' | '\n' | '\r') {
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}
