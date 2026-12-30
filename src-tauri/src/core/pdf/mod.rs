use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use std::path::Path;

use crate::models::PdfParseResult;

const MAX_PDF_PAGE_WARNING: u32 = 100;

pub struct PdfProcessor;

impl PdfProcessor {
    pub fn extract_text(path: &Path) -> Result<PdfParseResult> {
        let bytes = std::fs::read(path).context("Failed to read PDF file")?;
        let hash = Self::compute_hash(&bytes);

        let content = pdf_extract::extract_text_from_mem(&bytes)
            .context("Failed to extract text from PDF")?;

        let page_count = Self::estimate_page_count(&bytes);

        if page_count > MAX_PDF_PAGE_WARNING {
            tracing::warn!(
                "PDF has {} pages, performance may be degraded",
                page_count
            );
        }

        let warning = if page_count > MAX_PDF_PAGE_WARNING {
            Some(format!("PDF {} sayfa. Çok uzun PDF'lerde performans düşebilir.", page_count))
        } else {
            None
        };

        let suggested_query = build_suggested_query(&content);

        Ok(PdfParseResult {
            text: content,
            page_count,
            hash,
            warning,
            suggested_query: Some(suggested_query),
        })
    }

    pub fn page_count(path: &Path) -> Result<u32> {
        let bytes = std::fs::read(path).context("Failed to read PDF file")?;
        Ok(Self::estimate_page_count(&bytes))
    }

    pub fn validate(path: &Path) -> Result<bool> {
        let bytes = std::fs::read(path).context("Failed to read PDF file")?;
        if bytes.len() < 5 {
            return Ok(false);
        }
        let header = &bytes[..5];
        Ok(header == b"%PDF-")
    }

    fn compute_hash(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        format!("{:x}", hasher.finalize())
    }

    fn estimate_page_count(bytes: &[u8]) -> u32 {
        let text = String::from_utf8_lossy(bytes);
        let count = text.matches("/Type /Page").count();
        if count > 0 {
            count as u32
        } else {
            1
        }
    }
}

/// Yüklenen PDF'den arama önerisi üretirken KVKK/PII satırlarını ve maskeli
/// yer tutucuları temizler; yalnızca dava özeti gövdesinden kısa bir sorgu alır.
fn build_suggested_query(text: &str) -> String {
    const MAX_WORDS: usize = 40;
    const MAX_CHARS: usize = 280;
    const HEADER_PREFIXES: &[&str] = &[
        "t.c.",
        "davacı",
        "davalı",
        "vekil",
        "adres",
        "t.c. kimlik",
        "tckn",
        "tc:",
        "dosya no",
        "esas no",
        "karar no",
        "müşteki",
        "sanık",
        "şüpheli",
    ];

    let masked = crate::core::anonymizer::anonymize_text(text, &[]).masked_text;
    let body_lines: Vec<String> = masked
        .lines()
        .filter(|line| {
            let trimmed = crate::core::rag::hybrid::tr_lowercase(line.trim());
            if trimmed.is_empty() {
                return false;
            }
            if HEADER_PREFIXES.iter().any(|p| trimmed.starts_with(p)) {
                return false;
            }
            if trimmed.contains("mahkemesi") && trimmed.chars().count() < 80 {
                return false;
            }
            true
        })
        .map(|l| l.to_string())
        .collect();

    let joined = body_lines.join(" ");
    let cleaned: String = joined
        .split_whitespace()
        .filter(|tok| {
            !(tok.starts_with("[TCKN-")
                || tok.starts_with("[IBAN-")
                || tok.starts_with("[TEL-")
                || tok.starts_with("[EPOSTA-")
                || tok.starts_with("[PLAKA-")
                || tok.starts_with("[TARAF-"))
        })
        .take(MAX_WORDS)
        .collect::<Vec<_>>()
        .join(" ");

    if cleaned.chars().count() <= MAX_CHARS {
        cleaned
    } else {
        cleaned.chars().take(MAX_CHARS).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::build_suggested_query;

    #[test]
    fn suggested_query_strips_petition_header_and_pii() {
        let sample = "T.C.\nİSTANBUL 12. İŞ MAHKEMESİNE\nDAVACI: Ahmet Yılmaz\nTCKN: 10000000146\nVEKİLİ: Av. Mehmet Demir\nADRES: Kadıköy İstanbul\nFazla mesai ücreti ve kıdem tazminatının tahsili talebidir. TR33 0006 1005 1978 6457 8413 26 +90 532 123 45 67";
        let q = build_suggested_query(sample);
        assert!(q.contains("Fazla mesai"));
        assert!(q.contains("kıdem tazminatının"));
        assert!(!q.contains("Ahmet Yılmaz"));
        assert!(!q.contains("10000000146"));
        assert!(!q.contains("Mehmet Demir"));
        assert!(!q.contains("TR33"));
        assert!(!q.contains("532"));
    }
}
