use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::core::anonymizer::anonymize_text;
use crate::core::encryption::EncryptionService;
use crate::core::rag::hybrid::tr_lowercase;
use crate::utils::path_validation::validate_input_path;

pub const ALLOWED_PRACTICE_EXTS: &[&str] = &[
    "udf", "pdf", "docx", "txt", "md", "png", "jpg", "jpeg",
];

#[derive(Debug, Clone)]
pub struct ExtractedDocFile {
    pub file_name: String,
    pub orig_ext: String,
    pub raw_bytes: Vec<u8>,
    pub sha256_hex: String,
    pub text: String,
    pub ocr_applied: bool,
    pub has_signature: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkeletonResult {
    pub skeleton_text: String,
    pub masked_count: usize,
    pub party_lines_masked: usize,
    pub amounts_masked: usize,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

pub fn read_document_text(path_str: &str) -> Result<ExtractedDocFile, String> {
    let canonical = validate_input_path(path_str, ALLOWED_PRACTICE_EXTS)?;
    let ext = canonical
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let file_name = canonical
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("belge")
        .to_string();
    let raw_bytes = std::fs::read(&canonical)
        .map_err(|e| format!("Dosya okunamadı: {e}"))?;
    let hash = sha256_hex(&raw_bytes);

    let mut ocr_applied = false;
    let mut has_signature = false;

    let text = match ext.as_str() {
        "udf" => {
            let doc = crate::core::udf::parse_udf(&canonical)?;
            has_signature = doc.has_signature;
            doc.text
        }
        "docx" => crate::core::docx_read::read_docx_text(&canonical)?,
        "pdf" => {
            let parsed = crate::core::pdf::PdfProcessor::extract_text(&canonical)
                .map_err(|e| format!("PDF metni çıkarılamadı: {e}"))?;
            if parsed.text.trim().is_empty() {
                match crate::core::ocr::ocr_pdf_file(&canonical, 30) {
                    Ok(ocr_text) => {
                        ocr_applied = true;
                        ocr_text
                    }
                    Err(e) => return Err(format!("Taranmış PDF OCR hatası: {e}")),
                }
            } else {
                parsed.text
            }
        }
        "png" | "jpg" | "jpeg" => {
            ocr_applied = true;
            crate::core::ocr::ocr_image_file(&canonical)
                .map_err(|e| format!("Görsel OCR hatası: {e}"))?
        }
        _ => String::from_utf8_lossy(&raw_bytes).to_string(),
    };

    Ok(ExtractedDocFile {
        file_name,
        orig_ext: ext,
        raw_bytes,
        sha256_hex: hash,
        text,
        ocr_applied,
        has_signature,
    })
}

/// İçerik-adresli şifreli blob deposuna yazar (`blobs/<sha256>.enc`).
/// Aynı dosya daha önce saklandıysa yeniden şifrelemez.
pub fn store_encrypted_blob(
    data_dir: &Path,
    key: &[u8; 32],
    raw_bytes: &[u8],
    hash: &str,
) -> Result<String, String> {
    let blobs_dir = data_dir.join("blobs");
    std::fs::create_dir_all(&blobs_dir)
        .map_err(|e| format!("Blob klasörü oluşturulamadı: {e}"))?;
    let rel = format!("blobs/{hash}.enc");
    let dest = data_dir.join(&rel);
    if dest.exists() {
        return Ok(rel);
    }
    let encrypted = EncryptionService::encrypt_bytes(key, raw_bytes)
        .map_err(|e| format!("Belge şifrelenemedi: {e}"))?;
    let tmp = blobs_dir.join(format!("{hash}.enc.tmp"));
    std::fs::write(&tmp, encrypted)
        .map_err(|e| format!("Geçici blob yazılamadı: {e}"))?;
    std::fs::rename(&tmp, &dest)
        .map_err(|e| format!("Şifreli blob taşınamadı: {e}"))?;
    Ok(rel)
}

/// Eski bir `.udf`/dilekçeyi KVKK-güvenli yeniden kullanılabilir iskelete dönüştürür.
pub fn skeletonize_document(full_text: &str) -> SkeletonResult {
    let anon = anonymize_text(full_text, &[]);
    let mut party_lines_masked = 0usize;
    let mut lines_out = Vec::new();

    for line in anon.masked_text.lines() {
        let low = tr_lowercase(line.trim());
        let replaced = mask_party_line(line, &low);
        if let Some(new_line) = replaced {
            party_lines_masked += 1;
            lines_out.push(new_line);
        } else {
            lines_out.push(line.to_string());
        }
    }

    let joined = lines_out.join("\n");
    let (skeleton_text, amounts_masked) = mask_tl_amounts(&joined);
    let masked_count = anon.counts.total + party_lines_masked + amounts_masked;

    SkeletonResult {
        skeleton_text,
        masked_count,
        party_lines_masked,
        amounts_masked,
    }
}

fn mask_party_line(line: &str, low: &str) -> Option<String> {
    if !line.contains(':') {
        return None;
    }
    const HEADERS: &[(&str, &str)] = &[
        ("davacı", "DAVACI: [DAVACI]"),
        ("davalı", "DAVALI: [DAVALI]"),
        ("alacaklı", "ALACAKLI: [ALACAKLI]"),
        ("borçlu", "BORÇLU: [BORÇLU]"),
        ("vekili", "VEKİLİ: [VEKİL]"),
        ("adres", "ADRES: [ADRES]"),
        ("tckn", "TCKN: [TCKN]"),
        ("tc:", "TC: [TCKN]"),
    ];
    for (prefix, replacement) in HEADERS {
        if low.starts_with(prefix) {
            return Some((*replacement).to_string());
        }
    }
    None
}

fn mask_tl_amounts(text: &str) -> (String, usize) {
    let mut out = String::with_capacity(text.len());
    let mut count = 0usize;
    for line in text.split_inclusive('\n') {
        let (body, ending) = match line.strip_suffix('\n') {
            Some(b) => (b, "\n"),
            None => (line, ""),
        };
        let tokens: Vec<&str> = body.split(' ').collect();
        let mut i = 0;
        let mut rebuilt = Vec::with_capacity(tokens.len());
        while i < tokens.len() {
            if i + 1 < tokens.len() {
                let unit = tr_lowercase(tokens[i + 1])
                    .trim_matches(|c: char| !c.is_alphanumeric())
                    .to_string();
                let num = tokens[i].trim_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != ',');
                if matches!(unit.as_str(), "tl" | "try" | "lira" | "lirası")
                    && !num.is_empty()
                    && num.chars().any(|c| c.is_ascii_digit())
                    && num.len() >= 2
                {
                    rebuilt.push("[TUTAR]".to_string());
                    count += 1;
                    i += 2;
                    continue;
                }
            }
            rebuilt.push(tokens[i].to_string());
            i += 1;
        }
        out.push_str(&rebuilt.join(" "));
        out.push_str(ending);
    }
    (out, count)
}
