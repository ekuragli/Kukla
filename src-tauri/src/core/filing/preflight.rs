use std::collections::HashSet;
use std::path::Path;

use printpdf::{
    BuiltinFont, Mm, Op, ParsedFont, PdfDocument, PdfFontHandle, PdfPage, PdfSaveOptions, Point,
    Pt, TextItem,
};
use serde::{Deserialize, Serialize};

use crate::core::legal_intel::citations::extract_internal_citations;
use crate::core::practice::poa_parser::{check_draft_poa_requirements, PoaAuthorityFlag};
use crate::core::rag::hybrid::tr_lowercase;
use crate::core::udf::parse_udf;
use crate::core::udf_write::{build_rich_udf_bytes, draft_text_to_udf_blocks};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExhibitInput {
    pub index: usize,
    pub label: String,
    pub file_path: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub has_signature: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreflightContext {
    pub draft_text: String,
    pub active_client: String,
    pub active_esas: String,
    #[serde(default)]
    pub other_clients: Vec<String>,
    #[serde(default)]
    pub other_esas_list: Vec<String>,
    #[serde(default)]
    pub poa_flags: Vec<PoaAuthorityFlag>,
    #[serde(default)]
    pub verified_citation_keys: Vec<String>,
    #[serde(default)]
    pub exhibits: Vec<ExhibitInput>,
    #[serde(default = "default_max_mb")]
    pub max_file_mb: u64,
}

fn default_max_mb() -> u64 {
    5
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreflightIssue {
    pub severity: String,
    pub category: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreflightAuditResult {
    pub passed: bool,
    pub critical_count: usize,
    pub warning_count: usize,
    pub referenced_exhibit_numbers: Vec<usize>,
    pub issues: Vec<PreflightIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DispatchBundleResult {
    pub bundle_dir: String,
    pub udf_path: String,
    pub index_pdf_path: String,
    pub copied_exhibits: Vec<String>,
    pub oversized_warnings: Vec<String>,
    pub udf_roundtrip_ok: bool,
}

const PLACEHOLDERS: &[&str] = &["[...]", "xxxx", "00.00.202", ".../.... e.", "tarih giriniz"];

/// UYAP gönderim öncesi 4 katmanlı malpractice kapısını çalıştırır.
pub fn run_preflight_audit(ctx: &PreflightContext) -> PreflightAuditResult {
    let mut issues = Vec::new();
    let draft_low = tr_lowercase(&ctx.draft_text);

    check_placeholders_and_leaks(ctx, &draft_low, &mut issues);
    check_citations_verified(ctx, &mut issues);

    for warn in check_draft_poa_requirements(&ctx.draft_text, &ctx.poa_flags) {
        issues.push(PreflightIssue {
            severity: "kritik".to_string(),
            category: "hmk_74_yetki".to_string(),
            message: warn,
        });
    }

    let referenced_exhibit_numbers = extract_exhibit_refs(&ctx.draft_text);
    check_exhibits_consistency(ctx, &referenced_exhibit_numbers, &mut issues);

    let critical_count = issues.iter().filter(|i| i.severity == "kritik").count();
    let warning_count = issues.len().saturating_sub(critical_count);

    PreflightAuditResult {
        passed: critical_count == 0,
        critical_count,
        warning_count,
        referenced_exhibit_numbers,
        issues,
    }
}

fn check_placeholders_and_leaks(
    ctx: &PreflightContext,
    draft_low: &str,
    issues: &mut Vec<PreflightIssue>,
) {
    for ph in PLACEHOLDERS {
        if draft_low.contains(ph) {
            issues.push(PreflightIssue {
                severity: "kritik".to_string(),
                category: "yer_tutucu".to_string(),
                message: format!("Taslakta doldurulmamış şablon yer tutucusu tespit edildi: '{ph}'."),
            });
        }
    }
    let active_client_low = tr_lowercase(ctx.active_client.trim());
    for other in &ctx.other_clients {
        let o = tr_lowercase(other.trim());
        if o.chars().count() >= 5 && o != active_client_low && draft_low.contains(&o) {
            issues.push(PreflightIssue {
                severity: "kritik".to_string(),
                category: "capraz_dosya_sizinti".to_string(),
                message: format!("Başka bir dosyaya ait müvekkil adı taslakta geçiyor: '{other}'."),
            });
        }
    }
    let active_esas_low = tr_lowercase(ctx.active_esas.trim());
    for esas in &ctx.other_esas_list {
        let e = tr_lowercase(esas.trim());
        if e.chars().count() >= 6 && e != active_esas_low && draft_low.contains(&e) {
            issues.push(PreflightIssue {
                severity: "kritik".to_string(),
                category: "capraz_dosya_sizinti".to_string(),
                message: format!("Başka bir dosyaya ait Esas No taslakta geçiyor: '{esas}'."),
            });
        }
    }
}

fn check_citations_verified(ctx: &PreflightContext, issues: &mut Vec<PreflightIssue>) {
    let verified: HashSet<String> = ctx
        .verified_citation_keys
        .iter()
        .map(|k| normalize_ref_token(k))
        .filter(|s| !s.is_empty())
        .collect();
    for edge in extract_internal_citations("preflight", &ctx.draft_text) {
        let norm = normalize_ref_token(&edge.target_label);
        let matched = verified.iter().any(|v| norm.contains(v) || v.contains(&norm));
        if !matched {
            issues.push(PreflightIssue {
                severity: "kritik".to_string(),
                category: "dogrulanmamis_ictihat".to_string(),
                message: format!(
                    "Yerel önbellekte/dosyada doğrulanmamış içtihat atfı: '{}'.",
                    edge.target_label
                ),
            });
        }
    }
}

fn check_exhibits_consistency(
    ctx: &PreflightContext,
    refs: &[usize],
    issues: &mut Vec<PreflightIssue>,
) {
    let attached: HashSet<usize> = ctx.exhibits.iter().map(|e| e.index).collect();
    for num in refs {
        if !attached.contains(num) {
            issues.push(PreflightIssue {
                severity: "kritik".to_string(),
                category: "eksik_ek".to_string(),
                message: format!("Metinde EK-{num} anılıyor ancak ek listesinde bulunmuyor."),
            });
        }
    }
    let max_bytes = ctx.max_file_mb.max(1) * 1024 * 1024;
    for ex in &ctx.exhibits {
        if !refs.contains(&ex.index) {
            issues.push(PreflightIssue {
                severity: "uyari".to_string(),
                category: "atim_disi_ek".to_string(),
                message: format!("EK-{} ({}) ek listesinde var ancak metinde anılmamış.", ex.index, ex.label),
            });
        }
        if ex.size_bytes > max_bytes {
            issues.push(PreflightIssue {
                severity: "uyari".to_string(),
                category: "boyut_siniri".to_string(),
                message: format!(
                    "EK-{} ({:.1} MB), UYAP {} MB sınırını aşıyor; yüklemeden önce bölün.",
                    ex.index,
                    ex.size_bytes as f64 / (1024.0 * 1024.0),
                    ctx.max_file_mb.max(1)
                ),
            });
        }
    }
}

/// Metinde geçen `EK-1`, `Ek: 2`, `ek 3` benzeri ek numaralarını sırayla çıkarır.
pub fn extract_exhibit_refs(text: &str) -> Vec<usize> {
    let low = tr_lowercase(text);
    let bytes = low.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i + 2 < bytes.len() {
        let is_ek = &bytes[i..i + 2] == b"ek";
        let prev_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        if is_ek && prev_ok {
            let mut j = i + 2;
            while j < bytes.len() && matches!(bytes[j], b'-' | b':' | b' ' | b'.') {
                j += 1;
            }
            let start = j;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > start {
                if let Ok(n) = std::str::from_utf8(&bytes[start..j]).unwrap_or("").parse::<usize>() {
                    if n > 0 && n <= 200 && !found.contains(&n) {
                        found.push(n);
                    }
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    found.sort_unstable();
    found
}

/// Yerel `UYAP_Sevk_Paketi` klasörü (`01_Dilekce.udf`, `02_Ekler_Fihristi.pdf`, `03_EK-N_*`) üretir.
pub fn build_uyap_dispatch_bundle(
    output_dir: &Path,
    title: &str,
    draft_text: &str,
    exhibits: &[ExhibitInput],
    max_file_mb: u64,
) -> Result<DispatchBundleResult, String> {
    std::fs::create_dir_all(output_dir)
        .map_err(|e| format!("Sevk klasörü oluşturulamadı: {e}"))?;

    let exhibit_labels: Vec<String> = exhibits.iter().map(|e| e.label.clone()).collect();
    let blocks = draft_text_to_udf_blocks(title, draft_text, &exhibit_labels);
    let udf_bytes = build_rich_udf_bytes(&blocks)
        .map_err(|e| format!("Zengin UDF oluşturulamadı: {e}"))?;
    let udf_path = output_dir.join("01_Dilekce.udf");
    std::fs::write(&udf_path, udf_bytes).map_err(|e| format!("UDF yazılamadı: {e}"))?;
    let udf_roundtrip_ok = parse_udf(&udf_path)
        .map(|d| !d.text.trim().is_empty())
        .unwrap_or(false);

    let index_pdf_path = output_dir.join("02_Ekler_Fihristi.pdf");
    let pdf_bytes = build_exhibit_index_pdf(title, exhibits)
        .map_err(|e| format!("Ekler fihristi PDF oluşturulamadı: {e}"))?;
    std::fs::write(&index_pdf_path, pdf_bytes)
        .map_err(|e| format!("Fihrist PDF yazılamadı: {e}"))?;

    let mut copied_exhibits = Vec::new();
    let mut oversized_warnings = Vec::new();
    let max_bytes = max_file_mb.max(1) * 1024 * 1024;
    for ex in exhibits {
        let src = Path::new(&ex.file_path);
        if !src.is_file() {
            continue;
        }
        let ext = src.extension().and_then(|s| s.to_str()).unwrap_or("bin");
        let safe_label: String = ex
            .label
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .take(40)
            .collect();
        let dest = output_dir.join(format!("03_EK-{}_{}.{}", ex.index, safe_label, ext));
        std::fs::copy(src, &dest).map_err(|e| format!("Ek kopyalanamadı ({}): {e}", ex.label))?;
        copied_exhibits.push(dest.to_string_lossy().to_string());
        if ex.size_bytes > max_bytes {
            oversized_warnings.push(format!(
                "EK-{} ({:.1} MB) {} MB sınırını aşıyor.",
                ex.index,
                ex.size_bytes as f64 / (1024.0 * 1024.0),
                max_file_mb.max(1)
            ));
        }
    }

    Ok(DispatchBundleResult {
        bundle_dir: output_dir.to_string_lossy().to_string(),
        udf_path: udf_path.to_string_lossy().to_string(),
        index_pdf_path: index_pdf_path.to_string_lossy().to_string(),
        copied_exhibits,
        oversized_warnings,
        udf_roundtrip_ok,
    })
}

fn build_exhibit_index_pdf(title: &str, exhibits: &[ExhibitInput]) -> Result<Vec<u8>, String> {
    let mut doc = PdfDocument::new("UYAP Ekler Fihristi");
    let font_handle = load_pdf_font(&mut doc);
    let mut lines = vec![
        "UYAP EKLER FİHRİSTİ".to_string(),
        format!("Dosya / Başlık: {}", title.trim()),
        format!("Tarih: {}", chrono::Local::now().format("%d.%m.%Y")),
        String::new(),
    ];
    if exhibits.is_empty() {
        lines.push("Ekli belge bulunmamaktadır.".to_string());
    } else {
        for ex in exhibits {
            let sig = if ex.has_signature { " [e-İmzalı — korunmuştur]" } else { "" };
            let mb = ex.size_bytes as f64 / (1024.0 * 1024.0);
            lines.push(format!("EK-{}: {} ({:.2} MB){}", ex.index, ex.label, mb, sig));
        }
    }
    let mut ops = vec![
        Op::StartTextSection,
        Op::SetTextCursor { pos: Point { x: Mm(18.0).into(), y: Mm(278.0).into() } },
        Op::SetLineHeight { lh: Pt(16.0) },
        Op::SetFont { font: font_handle, size: Pt(10.0) },
    ];
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            ops.push(Op::AddLineBreak);
        }
        if !line.is_empty() {
            ops.push(Op::ShowText { items: vec![TextItem::Text(line.clone())] });
        }
    }
    ops.push(Op::EndTextSection);
    let mut warnings = Vec::new();
    Ok(doc
        .with_pages(vec![PdfPage::new(Mm(210.0), Mm(297.0), ops)])
        .save(&PdfSaveOptions { subset_fonts: true, ..Default::default() }, &mut warnings))
}

fn load_pdf_font(doc: &mut PdfDocument) -> PdfFontHandle {
    #[cfg(windows)]
    for path in [r"C:\Windows\Fonts\arial.ttf", r"C:\Windows\Fonts\segoeui.ttf"] {
        if let Ok(bytes) = std::fs::read(path) {
            let mut w = Vec::new();
            if let Some(font) = ParsedFont::from_bytes(&bytes, 0, &mut w) {
                return PdfFontHandle::External(doc.add_font(&font));
            }
        }
    }
    PdfFontHandle::Builtin(BuiltinFont::Helvetica)
}

fn normalize_ref_token(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_digit() || *c == '/')
        .collect()
}
