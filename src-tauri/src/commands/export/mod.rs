pub mod render;
mod report;

pub use render::{char_count, wrap_text_line};
pub(crate) use render::{build_docx_bytes, build_pdf_bytes};

use tauri::State;

use crate::models::{ExportDecisionContext, ExportTarget};
use crate::AppState;

use report::generate_report_text;

#[tauri::command]
pub async fn export_report(
    state: State<'_, AppState>,
    decision_ids: Vec<i64>,
    format: String,
    contexts: Option<Vec<ExportDecisionContext>>,
) -> Result<String, String> {
    crate::commands::auth_guard::require_auth(&state)?;
    state.audit.log_export(&format);

    if decision_ids.is_empty() {
        return Err("Dışa aktarılacak karar seçilmedi.".to_string());
    }

    let target = parse_export_target(&format)?;

    let report_content = generate_report_text(&state, &decision_ids, contexts.as_deref())
        .await
        .map_err(|e| format!("Rapor oluşturulamadı: {}", e))?;

    write_text_to_desktop(
        "kukla_rapor",
        &report_content,
        target,
        Some("KUKLA İÇTİHAT RAPORU"),
    )
}

pub(crate) fn write_text_to_desktop(
    file_prefix: &str,
    content: &str,
    target: ExportTarget,
    docx_title: Option<&str>,
) -> Result<String, String> {
    let ext = match target {
        ExportTarget::Txt => "txt",
        ExportTarget::Docx => "docx",
        ExportTarget::Pdf => "pdf",
        ExportTarget::Udf => "udf",
    };

    let now = chrono::Utc::now();
    let file_name = format!(
        "{}_{}_{}.{}",
        file_prefix,
        now.format("%Y%m%d_%H%M%S"),
        now.timestamp_subsec_millis(),
        ext
    );

    let desktop = dirs_next::desktop_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    let output_path = desktop.join(&file_name);

    let file_bytes = match target {
        ExportTarget::Txt => content.to_string().into_bytes(),
        ExportTarget::Docx => build_docx_bytes(content, docx_title)
            .map_err(|e| format!("DOCX oluşturulamadı: {}", e))?,
        ExportTarget::Pdf => {
            build_pdf_bytes(content).map_err(|e| format!("PDF oluşturulamadı: {}", e))?
        }
        ExportTarget::Udf => crate::core::udf_write::build_udf_bytes(content, docx_title)
            .map_err(|e| format!("UDF oluşturulamadı: {}", e))?,
    };

    std::fs::write(&output_path, file_bytes).map_err(|e| format!("Dosya yazılamadı: {}", e))?;

    Ok(output_path.to_string_lossy().to_string())
}

/// Bir bölümün (içtihat metni, özet, ratio decidendi, ...) tek başına dosyaya
/// yazılması. `kind` dosya adındaki ön ek için kullanılır (örn. `ozet`).
#[tauri::command]
pub fn export_section(
    state: State<'_, AppState>,
    kind: String,
    title: String,
    body: String,
    format: String,
) -> Result<String, String> {
    crate::commands::auth_guard::require_auth(&state)?;

    let trimmed = body.trim();
    if trimmed.is_empty() {
        return Err("Dışa aktarılacak içerik boş.".to_string());
    }

    let target = parse_export_target(&format)?;
    let safe_kind: String = kind
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(32)
        .collect();
    let safe_kind = if safe_kind.is_empty() {
        "icerik".to_string()
    } else {
        safe_kind
    };

    let heading = title.trim();
    let content = if heading.is_empty() {
        trimmed.to_string()
    } else {
        format!(
            "{}\n{}\n\n{}",
            heading,
            "=".repeat(heading.chars().count()),
            trimmed
        )
    };

    state
        .audit
        .log(crate::models::AuditEventType::Export, Some(&safe_kind));

    write_text_to_desktop(&format!("kukla_{}", safe_kind), &content, target, None)
}

pub(crate) fn parse_export_target(format: &str) -> Result<ExportTarget, String> {
    match format.to_lowercase().as_str() {
        "txt" => Ok(ExportTarget::Txt),
        "docx" => Ok(ExportTarget::Docx),
        "pdf" => Ok(ExportTarget::Pdf),
        "udf" => Ok(ExportTarget::Udf),
        other => Err(format!(
            "Desteklenmeyen format: {}. txt, docx, pdf veya udf kullanın.",
            other
        )),
    }
}
