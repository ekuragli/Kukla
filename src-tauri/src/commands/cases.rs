use tauri::State;

use crate::commands::auth_guard::require_auth;
use crate::db::sqlite::{
    CaseDeadline, CaseDeadlineInput, CaseDecisionInput, CaseDecisionLink, CaseFolder,
    CaseFolderInput,
};
use crate::models::AuditEventType;
use crate::AppState;

#[tauri::command]
pub fn list_case_folders(state: State<'_, AppState>) -> Result<Vec<CaseFolder>, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.list_case_folders().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_case_folder(
    state: State<'_, AppState>,
    input: CaseFolderInput,
) -> Result<i64, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let id = db.create_case_folder(&input).map_err(|e| e.to_string())?;
    state.audit.log(AuditEventType::SettingsChange, Some(&format!("case_folder_created:{}", id)));
    Ok(id)
}

#[tauri::command]
pub fn update_case_folder(
    state: State<'_, AppState>,
    id: i64,
    input: CaseFolderInput,
) -> Result<(), String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.update_case_folder(id, &input).map_err(|e| e.to_string())?;
    state.audit.log(AuditEventType::SettingsChange, Some(&format!("case_folder_updated:{}", id)));
    Ok(())
}

#[tauri::command]
pub fn delete_case_folder(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.delete_case_folder(id).map_err(|e| e.to_string())?;
    state.audit.log(AuditEventType::SettingsChange, Some(&format!("case_folder_deleted:{}", id)));
    Ok(())
}

#[tauri::command]
pub fn attach_case_decision(
    state: State<'_, AppState>,
    input: CaseDecisionInput,
) -> Result<i64, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let id = db.attach_case_decision(&input).map_err(|e| e.to_string())?;
    state.audit.log(
        AuditEventType::SettingsChange,
        Some(&format!("case_decision_attached:{}:{}", input.folder_id, input.stance)),
    );
    Ok(id)
}

#[tauri::command]
pub fn list_case_decisions(
    state: State<'_, AppState>,
    folder_id: i64,
) -> Result<Vec<CaseDecisionLink>, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.list_case_decisions(folder_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_case_decision_meta(
    state: State<'_, AppState>,
    id: i64,
    stance: String,
    note: String,
) -> Result<(), String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.update_case_decision_meta(id, &stance, &note)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_case_decision(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.delete_case_decision(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_case_deadline(
    state: State<'_, AppState>,
    input: CaseDeadlineInput,
) -> Result<i64, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let id = db.add_case_deadline(&input).map_err(|e| e.to_string())?;
    state.audit.log(
        AuditEventType::SettingsChange,
        Some(&format!("case_deadline_added:{}:{}", input.folder_id, input.kind)),
    );
    Ok(id)
}

#[tauri::command]
pub fn list_case_deadlines(
    state: State<'_, AppState>,
    folder_id: i64,
) -> Result<Vec<CaseDeadline>, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.list_case_deadlines(folder_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_upcoming_deadlines(
    state: State<'_, AppState>,
    within_days: Option<i64>,
) -> Result<Vec<CaseDeadline>, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.list_upcoming_deadlines(within_days.unwrap_or(14))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_case_deadline_done(
    state: State<'_, AppState>,
    id: i64,
    done: bool,
) -> Result<(), String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.set_case_deadline_done(id, done).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_case_deadline(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.delete_case_deadline(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn export_deadlines_ics_cmd(
    state: State<'_, AppState>,
    folder_id: Option<i64>,
    output_path: Option<String>,
) -> Result<String, String> {
    require_auth(&state)?;
    let deadlines = {
        let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
        if let Some(fid) = folder_id {
            db.list_case_deadlines(fid)
                .map_err(|e| e.to_string())?
                .into_iter()
                .filter(|d| !d.done)
                .collect()
        } else {
            db.list_open_deadlines().map_err(|e| e.to_string())?
        }
    };
    if deadlines.is_empty() {
        return Err("Dışa aktarılacak açık süre veya duruşma bulunamadı.".to_string());
    }
    let ics = crate::core::calendar::build_ics_calendar(&deadlines);
    let dest = if let Some(req) = output_path.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        crate::utils::path_validation::validate_output_path(&req, "ics")?
    } else {
        let desktop = dirs_next::desktop_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
        let stamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
        desktop.join(format!("kukla_sureler_{}.ics", stamp))
    };
    std::fs::write(&dest, ics).map_err(|e| format!("Takvim dosyası yazılamadı: {}", e))?;
    state.audit.log(
        crate::models::AuditEventType::Export,
        Some(&format!("deadlines_ics:count={}", deadlines.len())),
    );
    Ok(dest.to_string_lossy().to_string())
}
