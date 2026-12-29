use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::auth_guard::require_auth;
use crate::core::office::{
    build_client_status_report, extract_timeline_and_evidence, format_ledger_text,
    TimelineEvidenceOutput,
};
use crate::db::sqlite::{
    CaseExpense, CaseExpenseInput, CaseExpenseSummary, LegalSnippet, LegalSnippetInput,
};
use crate::models::AuditEventType;
use crate::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseLedgerOutput {
    pub entries: Vec<CaseExpense>,
    pub summary: CaseExpenseSummary,
}

#[tauri::command]
pub fn list_case_expenses_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
) -> Result<CaseLedgerOutput, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let entries = db.list_case_expenses(folder_id).map_err(|e| e.to_string())?;
    let summary = db.case_expense_summary(folder_id).map_err(|e| e.to_string())?;
    Ok(CaseLedgerOutput { entries, summary })
}

#[tauri::command]
pub fn add_case_expense_cmd(
    state: State<'_, AppState>,
    input: CaseExpenseInput,
) -> Result<i64, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let id = db.add_case_expense(&input).map_err(|e| e.to_string())?;
    state.audit.log(
        AuditEventType::SettingsChange,
        Some(&format!("case_expense_added:{}:{}", input.folder_id, input.category)),
    );
    Ok(id)
}

#[tauri::command]
pub fn delete_case_expense_cmd(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.delete_case_expense(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn export_case_ledger_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
    format: String,
) -> Result<String, String> {
    require_auth(&state)?;
    let target = crate::commands::export::parse_export_target(&format)?;
    let (title, entries, summary) = {
        let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
        let folder = db
            .list_case_folders()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|f| f.id == folder_id)
            .ok_or_else(|| "Dosya bulunamadı.".to_string())?;
        let entries = db.list_case_expenses(folder_id).map_err(|e| e.to_string())?;
        let summary = db.case_expense_summary(folder_id).map_err(|e| e.to_string())?;
        (folder.title, entries, summary)
    };
    let text = format_ledger_text(&title, &entries, &summary);
    state.audit.log_export(&format);
    crate::commands::export::write_text_to_desktop("kukla_masraf_defteri", &text, target, None)
}

#[tauri::command]
pub fn generate_client_status_report_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
) -> Result<String, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let folder = db
        .list_case_folders()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|f| f.id == folder_id)
        .ok_or_else(|| "Dosya bulunamadı.".to_string())?;
    let decisions = db.list_case_decisions(folder_id).map_err(|e| e.to_string())?;
    let deadlines = db.list_case_deadlines(folder_id).map_err(|e| e.to_string())?;
    let summary = db.case_expense_summary(folder_id).map_err(|e| e.to_string())?;
    Ok(build_client_status_report(&folder, &decisions, &deadlines, &summary))
}

#[tauri::command]
pub fn generate_case_timeline_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
) -> Result<TimelineEvidenceOutput, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let folder = db
        .list_case_folders()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|f| f.id == folder_id)
        .ok_or_else(|| "Dosya bulunamadı.".to_string())?;
    let decisions = db.list_case_decisions(folder_id).map_err(|e| e.to_string())?;
    Ok(extract_timeline_and_evidence(&folder, &decisions))
}

#[tauri::command]
pub fn list_legal_snippets_cmd(state: State<'_, AppState>) -> Result<Vec<LegalSnippet>, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.list_legal_snippets().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_legal_snippet_cmd(
    state: State<'_, AppState>,
    input: LegalSnippetInput,
) -> Result<i64, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.save_legal_snippet(&input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_legal_snippet_cmd(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.delete_legal_snippet(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn export_legal_snippet_cmd(
    state: State<'_, AppState>,
    title: String,
    content: String,
    format: String,
) -> Result<String, String> {
    require_auth(&state)?;
    let target = crate::commands::export::parse_export_target(&format)?;
    let body = format!("{}\n{}\n{}", title.trim(), "=".repeat(32), content.trim());
    state.audit.log_export(&format);
    crate::commands::export::write_text_to_desktop("kukla_sablon", &body, target, None)
}
