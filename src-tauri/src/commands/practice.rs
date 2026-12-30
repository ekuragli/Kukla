use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::auth_guard::require_auth;
use crate::core::calculators::rates::load_rates;
use crate::core::practice::conflict_check::{
    evaluate_conflict_hits, hash_tax_or_id, normalize_party_name, ConflictCheckReport,
};
use crate::core::practice::deadline_rules::{
    calculate_procedural_deadline, ProceduralDeadlineInput, ProceduralDeadlineResult,
};
use crate::core::practice::doc_vault::read_document_text;
use crate::core::practice::poa_parser::parse_poa_text;
use crate::db::sqlite::{CaseDeadline, CaseDeadlineInput, PendingDirective, PoaRecord};
use crate::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MorningBriefing {
    pub upcoming_deadlines: Vec<CaseDeadline>,
    pub pending_directives: Vec<PendingDirective>,
    pub expiring_poas: Vec<PoaRecord>,
    pub unread_alert_count: usize,
    pub firm_archive_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApproveDirectiveResult {
    pub directive_id: i64,
    pub deadline_id: Option<i64>,
    pub date_conflict: bool,
}

#[tauri::command]
pub fn calc_procedural_deadline_cmd(
    state: State<'_, AppState>,
    input: ProceduralDeadlineInput,
) -> Result<ProceduralDeadlineResult, String> {
    require_auth(&state)?;
    let rates = load_rates(&state.data_dir);
    calculate_procedural_deadline(&input, &rates)
}

#[tauri::command]
pub fn get_morning_briefing_cmd(state: State<'_, AppState>) -> Result<MorningBriefing, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let upcoming_deadlines = db.list_upcoming_deadlines(7).unwrap_or_default();
    let pending_directives = db.list_pending_directives(None, true).unwrap_or_default();
    let cutoff = (Utc::now().date_naive() + Duration::days(30))
        .format("%Y-%m-%d")
        .to_string();
    let expiring_poas = db
        .list_poas(None)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.expiry_date.as_deref().is_some_and(|d| d <= cutoff.as_str()))
        .collect();
    let unread_alert_count = db
        .list_precedent_alerts()
        .unwrap_or_default()
        .iter()
        .map(|a| a.unread_count)
        .sum();
    let firm_archive_count = db.count_firm_archive_docs().unwrap_or(0);

    Ok(MorningBriefing {
        upcoming_deadlines,
        pending_directives,
        expiring_poas,
        unread_alert_count,
        firm_archive_count,
    })
}

#[tauri::command]
pub fn approve_directive_cmd(
    state: State<'_, AppState>,
    directive_id: i64,
    final_due_date: Option<String>,
    title_override: Option<String>,
) -> Result<ApproveDirectiveResult, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let dir = db
        .list_pending_directives(None, false)
        .map_err(|e| format!("Ara karar okunamadı: {e}"))?
        .into_iter()
        .find(|d| d.id == directive_id)
        .ok_or_else(|| "Ara karar kaydı bulunamadı.".to_string())?;

    let due = final_due_date
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| dir.computed_due_date.clone());
    let date_conflict = match (due.as_deref(), dir.computed_due_date.as_deref()) {
        (Some(user_d), Some(comp_d)) => user_d != comp_d,
        _ => false,
    };

    let mut deadline_id = None;
    if let (Some(folder_id), Some(due_date)) = (dir.folder_id, due.as_deref()) {
        let title = title_override
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if dir.is_peremptory {
                    format!("Kesin Süre (Ara Karar #{})", dir.clause_no)
                } else {
                    format!("Ara Karar #{}", dir.clause_no)
                }
            });
        let kind = if dir.is_peremptory { "kesin_sure" } else { "diger" };
        let id = db
            .add_case_deadline(&CaseDeadlineInput {
                folder_id,
                title,
                due_date: due_date.to_string(),
                kind: kind.to_string(),
                note: dir.verbatim_quote.clone(),
            })
            .map_err(|e| format!("Süre takvime eklenemedi: {e}"))?;
        deadline_id = Some(id);
    }

    db.resolve_pending_directive(directive_id, "onaylandi", deadline_id)
        .map_err(|e| format!("Ara karar güncellenemedi: {e}"))?;

    Ok(ApproveDirectiveResult {
        directive_id,
        deadline_id,
        date_conflict,
    })
}

#[tauri::command]
pub fn reject_directive_cmd(state: State<'_, AppState>, directive_id: i64) -> Result<bool, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .resolve_pending_directive(directive_id, "reddedildi", None)
        .map_err(|e| format!("Ara karar reddedilemedi: {e}"))
}

#[tauri::command]
pub fn run_conflict_check_cmd(
    state: State<'_, AppState>,
    query_name: String,
    tax_or_tckn: Option<String>,
) -> Result<ConflictCheckReport, String> {
    require_auth(&state)?;
    let id_hash = tax_or_tckn.as_deref().and_then(hash_tax_or_id);
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let mut candidates = db.list_conflict_parties().unwrap_or_default();

    for f in db.list_case_folders().unwrap_or_default() {
        if !f.client_name.trim().is_empty() {
            candidates.push(crate::core::practice::conflict_check::PartyRecord {
                id: -f.id,
                folder_id: Some(f.id),
                full_name: f.client_name.clone(),
                normalized_name: normalize_party_name(&f.client_name),
                role: "muvekkil".to_string(),
                id_hash: None,
                source_label: format!("Dosya: {}", f.title),
            });
        }
    }

    let report = evaluate_conflict_hits(&query_name, id_hash.as_deref(), &candidates);
    let _ = db.insert_conflict_audit(&query_name, report.hits.len());
    Ok(report)
}

#[tauri::command]
pub fn add_conflict_party_cmd(
    state: State<'_, AppState>,
    folder_id: Option<i64>,
    full_name: String,
    role: String,
    tax_or_tckn: Option<String>,
) -> Result<(), String> {
    require_auth(&state)?;
    let norm = normalize_party_name(&full_name);
    let id_hash = tax_or_tckn.as_deref().and_then(hash_tax_or_id);
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .upsert_conflict_party(
            folder_id,
            full_name.trim(),
            &norm,
            role.trim(),
            id_hash.as_deref(),
            "manuel",
        )
        .map_err(|e| format!("Taraf kaydedilemedi: {e}"))
}

#[tauri::command]
pub fn parse_and_save_poa_cmd(
    state: State<'_, AppState>,
    folder_id: Option<i64>,
    client_name: String,
    file_path: String,
) -> Result<PoaRecord, String> {
    require_auth(&state)?;
    let doc = read_document_text(&file_path)?;
    let parsed = parse_poa_text(&doc.text);
    let flags_json = serde_json::to_string(&parsed.flags).unwrap_or_else(|_| "[]".to_string());
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let id = db
        .insert_poa(
            folder_id,
            client_name.trim(),
            parsed.notary_name.as_deref(),
            parsed.journal_no.as_deref(),
            parsed.issue_date.as_deref(),
            parsed.expiry_date.as_deref(),
            &flags_json,
        )
        .map_err(|e| format!("Vekaletname kaydedilemedi: {e}"))?;
    db.list_poas(None)
        .map_err(|e| format!("Vekaletname okunamadı: {e}"))?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "Kaydedilen vekaletname bulunamadı.".to_string())
}

#[tauri::command]
pub fn list_poas_cmd(
    state: State<'_, AppState>,
    folder_id: Option<i64>,
) -> Result<Vec<PoaRecord>, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .list_poas(folder_id)
        .map_err(|e| format!("Vekaletnameler okunamadı: {e}"))
}

#[tauri::command]
pub fn verify_poa_cmd(
    state: State<'_, AppState>,
    poa_id: i64,
    flags_json: String,
) -> Result<bool, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .update_poa_verification(poa_id, &flags_json, true)
        .map_err(|e| format!("Vekaletname onayı kaydedilemedi: {e}"))
}

#[tauri::command]
pub fn delete_poa_cmd(state: State<'_, AppState>, poa_id: i64) -> Result<bool, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .delete_poa(poa_id)
        .map_err(|e| format!("Vekaletname silinemedi: {e}"))
}
