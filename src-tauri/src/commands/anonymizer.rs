use tauri::State;

use crate::commands::auth_guard::require_auth;
use crate::core::anonymizer::{anonymize_text, AnonymizeResult};
use crate::models::AuditEventType;
use crate::utils::path_validation::validate_input_path;
use crate::AppState;

const ANON_INPUT_EXTS: &[&str] = &["pdf", "docx", "txt", "md", "udf", "zip"];

#[tauri::command]
pub fn anonymize_text_cmd(
    state: State<'_, AppState>,
    text: String,
    custom_terms: Option<Vec<String>>,
) -> Result<AnonymizeResult, String> {
    require_auth(&state)?;
    let terms = custom_terms.unwrap_or_default();
    let result = anonymize_text(&text, &terms);
    let details = format!("total={}", result.counts.total);
    state.audit.log(AuditEventType::Convert, Some(&details));
    Ok(result)
}

#[tauri::command]
pub fn anonymize_file_cmd(
    state: State<'_, AppState>,
    file_path: String,
    custom_terms: Option<Vec<String>>,
) -> Result<AnonymizeResult, String> {
    require_auth(&state)?;
    let path = validate_input_path(&file_path, ANON_INPUT_EXTS)?;
    let source = crate::commands::convert::source_format(&path)?;
    let (raw_text, _warning) = crate::commands::convert::extract_text(&path, source)?;
    if raw_text.trim().is_empty() {
        return Err("Dosyadan metin çıkarılamadı.".to_string());
    }
    let terms = custom_terms.unwrap_or_default();
    let result = anonymize_text(&raw_text, &terms);
    let details = format!("anon_file_{}_total={}", source, result.counts.total);
    state.audit.log(AuditEventType::Convert, Some(&details));
    Ok(result)
}

#[tauri::command]
pub fn export_anonymized_text(
    state: State<'_, AppState>,
    text: String,
    format: String,
) -> Result<String, String> {
    require_auth(&state)?;
    if text.trim().is_empty() {
        return Err("Dışa aktarılacak metin boş.".to_string());
    }
    let target = crate::commands::export::parse_export_target(&format)?;
    state.audit.log_export(&format!("anon_{}", format));
    crate::commands::export::write_text_to_desktop(
        "kukla_kvkk_maskeli",
        &text,
        target,
        Some("KVKK Maskeli Belge"),
    )
}
