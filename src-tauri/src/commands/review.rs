use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::auth_guard::require_auth;
use crate::commands::convert;
use crate::core::diff::{compare_texts, DiffSummary};
use crate::models::AuditEventType;
use crate::utils::path_validation::validate_input_path;
use crate::AppState;

const REVIEW_INPUT_EXTS: &[&str] = &["pdf", "docx", "txt", "md", "udf", "zip", "png", "jpg", "jpeg"];
const MAX_REVIEW_CHARS: usize = 12_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskFinding {
    pub risk_level: String,
    pub clause: String,
    pub explanation: String,
    pub suggestion: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskReviewResponse {
    pub mode: String,
    pub summary: String,
    pub findings: Vec<RiskFinding>,
    pub disclaimer: String,
}

fn resolve_review_text(text: Option<String>, path: Option<String>) -> Result<String, String> {
    if let Some(p) = path.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        let validated = validate_input_path(&p, REVIEW_INPUT_EXTS)?;
        let src = convert::source_format(&validated)?;
        let (extracted, _) = convert::extract_text(Path::new(&validated), src)?;
        return Ok(extracted);
    }
    Ok(text.unwrap_or_default())
}

#[tauri::command]
pub fn compare_documents(
    state: State<'_, AppState>,
    left_text: Option<String>,
    left_path: Option<String>,
    right_text: Option<String>,
    right_path: Option<String>,
) -> Result<DiffSummary, String> {
    require_auth(&state)?;
    let left = resolve_review_text(left_text, left_path)?;
    let right = resolve_review_text(right_text, right_path)?;
    if left.trim().is_empty() && right.trim().is_empty() {
        return Err("Karşılaştırmak için iki metin veya dosya girin.".to_string());
    }
    let summary = compare_texts(&left, &right);
    state.audit.log(
        AuditEventType::Convert,
        Some(&format!("diff:added={}:removed={}", summary.added, summary.removed)),
    );
    Ok(summary)
}

#[tauri::command]
pub async fn analyze_document_risks(
    state: State<'_, AppState>,
    text: String,
    mode: String,
    request_id: Option<String>,
) -> Result<RiskReviewResponse, String> {
    require_auth(&state)?;
    let trimmed = text.trim();
    if trimmed.chars().count() < 40 {
        return Err("Analiz için belge metni en az 40 karakter olmalıdır.".to_string());
    }

    let mode_norm = match mode.trim().to_ascii_lowercase().as_str() {
        "bilirkisi" => "bilirkisi",
        _ => "sozlesme",
    };

    let focus = if mode_norm == "bilirkisi" {
        "bilirkişi raporundaki çelişkileri, eksik incelemeleri, hesaplama hatalarını ve itiraz edilebilecek noktaları"
    } else {
        "sözleşmedeki tek taraflı/ağır riskli maddeleri, cezai şartları, yetki/tahkim klozlarını ve eksik korumaları"
    };

    let clipped = crate::utils::truncate_prompt_text(trimmed, MAX_REVIEW_CHARS);
    let prompt = format!(
        "Sen Türk hukuku alanında deneyimli bir avukatsın. Aşağıdaki metindeki {focus} incele.\n\
         ZORUNLU KURALLAR:\n\
         - Yanıt dili TÜRKÇE olacak.\n\
         - SADECE tek bir JSON nesnesi döndür; başka açıklama veya kod bloğu yazma.\n\
         - Şema: {{\"summary\":\"kısa özet\",\"findings\":[{{\"risk_level\":\"yuksek|orta|dusuk\",\"clause\":\"ilgili bölüm\",\"explanation\":\"gerekçe\",\"suggestion\":\"öneri\"}}]}}\n\n\
         BELGE METNİ:\n{clipped}"
    );

    state.audit.log(
        AuditEventType::Summarize,
        Some(&format!("risk_review:{}:chars={}", mode_norm, clipped.chars().count())),
    );

    let reply = crate::commands::opencode::run_prompt_streaming(
        &state,
        &prompt,
        request_id.as_deref(),
        crate::commands::opencode::PromptBudget::PETITION,
    )
    .await?;

    let parsed = extract_risk_json(&reply.text);
    Ok(RiskReviewResponse {
        mode: mode_norm.to_string(),
        summary: if parsed.summary.trim().is_empty() {
            reply.text.trim().to_string()
        } else {
            parsed.summary
        },
        findings: parsed.findings,
        disclaimer: "Bu inceleme YZ destekli ön değerlendirmedir; avukat tarafından doğrulanmalıdır.".to_string(),
    })
}

#[derive(Debug, Default, Deserialize)]
struct RiskPayload {
    #[serde(default)]
    summary: String,
    #[serde(default)]
    findings: Vec<RiskFinding>,
}

fn extract_risk_json(raw: &str) -> RiskPayload {
    let start = raw.find('{');
    let end = raw.rfind('}');
    match (start, end) {
        (Some(s), Some(e)) if e >= s => serde_json::from_str(&raw[s..=e]).unwrap_or_default(),
        _ => RiskPayload::default(),
    }
}
