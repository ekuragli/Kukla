use tauri::State;

use crate::commands::auth_guard::require_auth;
use crate::core::calculators::{deadline, enforcement, fees, interest, labor, mediation, rates, rent_cpi};
use crate::models::AuditEventType;
use crate::utils::path_validation::{validate_input_path, validate_output_path};
use crate::AppState;

#[tauri::command]
pub fn get_legal_rates(state: State<'_, AppState>) -> Result<rates::LegalRates, String> {
    require_auth(&state)?;
    Ok(rates::load_rates(&state.data_dir))
}

#[tauri::command]
pub fn save_legal_rates(
    state: State<'_, AppState>,
    new_rates: rates::LegalRates,
) -> Result<rates::LegalRates, String> {
    require_auth(&state)?;
    rates::save_rates(&state.data_dir, &new_rates)?;
    state
        .audit
        .log(AuditEventType::SettingsChange, Some("legal_rates_updated"));
    Ok(new_rates)
}

#[tauri::command]
pub fn reset_legal_rates(state: State<'_, AppState>) -> Result<rates::LegalRates, String> {
    require_auth(&state)?;
    let restored = rates::reset_rates(&state.data_dir)?;
    state
        .audit
        .log(AuditEventType::SettingsChange, Some("legal_rates_reset"));
    Ok(restored)
}

#[tauri::command]
pub fn calc_deadline(
    state: State<'_, AppState>,
    input: deadline::DeadlineInput,
) -> Result<deadline::DeadlineResult, String> {
    require_auth(&state)?;
    let tbl = rates::load_rates(&state.data_dir);
    deadline::calculate_deadline(&input, &tbl)
}

#[tauri::command]
pub fn calc_labor(
    state: State<'_, AppState>,
    input: labor::LaborInput,
) -> Result<labor::LaborResult, String> {
    require_auth(&state)?;
    let tbl = rates::load_rates(&state.data_dir);
    labor::calculate_labor(&input, &tbl)
}

#[tauri::command]
pub fn calc_fees(
    state: State<'_, AppState>,
    input: fees::FeesInput,
) -> Result<fees::FeesResult, String> {
    require_auth(&state)?;
    let tbl = rates::load_rates(&state.data_dir);
    fees::calculate_fees(&input, &tbl)
}

#[tauri::command]
pub fn calc_interest(
    state: State<'_, AppState>,
    input: interest::InterestInput,
) -> Result<interest::InterestResult, String> {
    require_auth(&state)?;
    let tbl = rates::load_rates(&state.data_dir);
    interest::calculate_interest(&input, &tbl)
}

#[tauri::command]
pub fn calc_enforcement(
    state: State<'_, AppState>,
    input: enforcement::EnforcementInput,
) -> Result<enforcement::EnforcementResult, String> {
    require_auth(&state)?;
    let tbl = rates::load_rates(&state.data_dir);
    enforcement::calculate_enforcement(&input, &tbl)
}

#[tauri::command]
pub fn calc_mediation(
    state: State<'_, AppState>,
    input: mediation::MediationInput,
) -> Result<mediation::MediationResult, String> {
    require_auth(&state)?;
    let tbl = rates::load_rates(&state.data_dir);
    mediation::calculate_mediation(&input, &tbl)
}

#[tauri::command]
pub fn calc_rent_cpi(
    state: State<'_, AppState>,
    input: rent_cpi::RentCpiInput,
) -> Result<rent_cpi::RentCpiResult, String> {
    require_auth(&state)?;
    let tbl = rates::load_rates(&state.data_dir);
    rent_cpi::calculate_rent_cpi(&input, &tbl)
}

#[tauri::command]
pub fn export_legal_rates_file(
    state: State<'_, AppState>,
    output_path: String,
) -> Result<String, String> {
    require_auth(&state)?;
    let dest = validate_output_path(output_path.trim(), "json")?;
    let tbl = rates::load_rates(&state.data_dir);
    let json = serde_json::to_string_pretty(&tbl)
        .map_err(|e| format!("Tarife JSON olarak serileştirilemedi: {}", e))?;
    std::fs::write(&dest, json).map_err(|e| format!("Dosya yazılamadı: {}", e))?;
    state
        .audit
        .log(AuditEventType::Export, Some("legal_rates_exported"));
    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
pub fn import_legal_rates_file(
    state: State<'_, AppState>,
    input_path: String,
) -> Result<rates::LegalRates, String> {
    require_auth(&state)?;
    let src = validate_input_path(input_path.trim(), &["json"])?;
    let raw = std::fs::read_to_string(&src).map_err(|e| format!("Dosya okunamadı: {}", e))?;
    let parsed: rates::LegalRates =
        serde_json::from_str(&raw).map_err(|e| format!("Geçersiz tarife JSON biçimi: {}", e))?;
    rates::save_rates(&state.data_dir, &parsed)?;
    state
        .audit
        .log(AuditEventType::SettingsChange, Some("legal_rates_imported"));
    Ok(parsed)
}
