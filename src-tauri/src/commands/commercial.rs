use std::path::PathBuf;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::auth_guard::require_auth;
use crate::core::commercial::docx_redline::{
    build_track_changes_docx_bytes, RedlineComment, RedlineExportResult,
};
use crate::core::commercial::enforcement_lifecycle::{
    calculate_tbk100_ledger, evaluate_enforcement_lifecycle, EnforcementFileInput,
    EnforcementLifecycleReport, PartialPaymentInput, Tbk100LedgerReport,
};
use crate::core::commercial::playbook::{
    audit_contract_playbook, ContractAuditInput, ContractAuditReport,
};
use crate::db::sqlite::{EnforcementFileRow, EnforcementPaymentRow};
use crate::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnforcementCockpitResponse {
    pub file: EnforcementFileRow,
    pub lifecycle: EnforcementLifecycleReport,
    pub tbk100: Tbk100LedgerReport,
    pub payments: Vec<EnforcementPaymentRow>,
}

#[tauri::command]
pub fn audit_contract_playbook_cmd(
    state: State<'_, AppState>,
    input: ContractAuditInput,
) -> Result<ContractAuditReport, String> {
    require_auth(&state)?;
    Ok(audit_contract_playbook(&input))
}

#[tauri::command]
pub fn export_redline_docx_cmd(
    state: State<'_, AppState>,
    title: String,
    author: Option<String>,
    original_text: String,
    revised_text: String,
    comments: Vec<RedlineComment>,
) -> Result<RedlineExportResult, String> {
    require_auth(&state)?;
    let (bytes, insertions, deletions) = build_track_changes_docx_bytes(
        &title,
        author.as_deref().unwrap_or("Kukla Avukat"),
        &original_text,
        &revised_text,
        &comments,
    )
    .map_err(|e| format!("Track Changes DOCX oluşturulamadı: {e}"))?;

    let desktop = dirs_next::desktop_dir().unwrap_or_else(|| PathBuf::from("."));
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let output_path = desktop.join(format!("Kukla_Redline_{stamp}.docx"));
    std::fs::write(&output_path, bytes).map_err(|e| format!("DOCX yazılamadı: {e}"))?;

    Ok(RedlineExportResult {
        output_path: output_path.to_string_lossy().to_string(),
        insertions,
        deletions,
        comments_count: comments.len(),
    })
}

#[tauri::command]
pub fn upsert_enforcement_file_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
    file_id: Option<i64>,
    input: EnforcementFileInput,
) -> Result<i64, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .upsert_enforcement_file(folder_id, file_id, &input)
        .map_err(|e| format!("İcra dosyası kaydedilemedi: {e}"))
}

#[tauri::command]
pub fn list_enforcement_files_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
) -> Result<Vec<EnforcementFileRow>, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .list_enforcement_files(folder_id)
        .map_err(|e| format!("İcra dosyaları okunamadı: {e}"))
}

#[tauri::command]
pub fn add_enforcement_payment_cmd(
    state: State<'_, AppState>,
    file_id: i64,
    payment_date: String,
    amount_tl: f64,
    note: String,
) -> Result<i64, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .add_enforcement_payment(file_id, &payment_date, amount_tl, &note)
        .map_err(|e| format!("Ödeme eklenemedi: {e}"))
}

#[tauri::command]
pub fn compute_enforcement_cockpit_cmd(
    state: State<'_, AppState>,
    file_id: i64,
    as_of_date: Option<String>,
) -> Result<EnforcementCockpitResponse, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let file = db
        .get_enforcement_file(file_id)
        .map_err(|e| format!("İcra dosyası okunamadı: {e}"))?
        .ok_or_else(|| "İcra dosyası bulunamadı.".to_string())?;
    let payments = db
        .list_enforcement_payments(file_id)
        .map_err(|e| format!("Ödemeler okunamadı: {e}"))?;

    let today_str = chrono::Local::now().format("%Y-%m-%d").to_string();
    let as_of_str = as_of_date
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(today_str);
    let as_of = NaiveDate::parse_from_str(&as_of_str, "%Y-%m-%d")
        .map_err(|_| "Hesap tarihi YYYY-AA-GG olmalıdır.".to_string())?;

    let lifecycle = evaluate_enforcement_lifecycle(&file.input, as_of);
    let pay_inputs: Vec<PartialPaymentInput> = payments
        .iter()
        .map(|p| PartialPaymentInput {
            payment_date: p.payment_date.clone(),
            amount_tl: p.amount_tl,
            note: p.note.clone(),
        })
        .collect();
    let tbk100 = calculate_tbk100_ledger(
        &file.input.tracking_date,
        file.input.principal_tl,
        file.input.opening_interest_tl,
        file.input.expenses_and_fees_tl,
        file.input.annual_interest_percent,
        &pay_inputs,
        &as_of_str,
    )?;

    Ok(EnforcementCockpitResponse {
        file,
        lifecycle,
        tbk100,
        payments,
    })
}
