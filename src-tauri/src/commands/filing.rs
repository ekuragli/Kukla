use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::auth_guard::require_auth;
use crate::core::calculators::rates::load_rates;
use crate::core::filing::appeal_autopsy::{
    run_judgment_autopsy, AppealAutopsyInput, AppealAutopsyReport,
};
use crate::core::filing::expert_audit::{
    audit_expert_report, ExpertAuditInput, ExpertAuditReport,
};
use crate::core::filing::mediation_sim::{
    audit_mediation_vs_petition, simulate_claim_strategy, ClaimStrategyInput, ClaimStrategyReport,
    MediationAuditResult,
};
use crate::core::filing::preflight::{
    build_uyap_dispatch_bundle, run_preflight_audit, DispatchBundleResult, ExhibitInput,
    PreflightAuditResult, PreflightContext,
};
use crate::core::practice::poa_parser::PoaAuthorityFlag;
use crate::core::udf::parse_udf;
use crate::utils::path_validation::validate_input_path;
use crate::AppState;

const MAX_EXHIBIT_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediationAndStrategyResponse {
    pub mediation: MediationAuditResult,
    pub strategy: Option<ClaimStrategyReport>,
}

#[tauri::command]
pub fn audit_expert_report_cmd(
    state: State<'_, AppState>,
    input: ExpertAuditInput,
) -> Result<ExpertAuditReport, String> {
    require_auth(&state)?;
    let rates = load_rates(&state.data_dir);
    audit_expert_report(&input, &rates)
}

#[tauri::command]
pub fn run_appeal_autopsy_cmd(
    state: State<'_, AppState>,
    input: AppealAutopsyInput,
) -> Result<AppealAutopsyReport, String> {
    require_auth(&state)?;
    let rates = load_rates(&state.data_dir);
    run_judgment_autopsy(&input, &rates)
}

#[tauri::command]
pub fn run_preflight_audit_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
    draft_text: String,
    max_file_mb: Option<u64>,
) -> Result<PreflightAuditResult, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let folders = db
        .list_case_folders()
        .map_err(|e| format!("Dosyalar okunamadı: {e}"))?;
    let active = folders.iter().find(|f| f.id == folder_id);
    let active_client = active.map(|f| f.client_name.clone()).unwrap_or_default();
    let active_esas = active.map(|f| f.esas_no.clone()).unwrap_or_default();
    let other_clients: Vec<String> = folders
        .iter()
        .filter(|f| f.id != folder_id && !f.client_name.trim().is_empty())
        .map(|f| f.client_name.clone())
        .collect();
    let other_esas_list: Vec<String> = folders
        .iter()
        .filter(|f| f.id != folder_id && !f.esas_no.trim().is_empty())
        .map(|f| f.esas_no.clone())
        .collect();

    let mut verified_citation_keys = Vec::new();
    if let Ok(decs) = db.list_case_decisions(folder_id) {
        for d in decs {
            if !d.esas_no.trim().is_empty() {
                verified_citation_keys.push(d.esas_no);
            }
            if !d.karar_no.trim().is_empty() {
                verified_citation_keys.push(d.karar_no);
            }
        }
    }

    let mut poa_flags: Vec<PoaAuthorityFlag> = Vec::new();
    if let Ok(poas) = db.list_poas(Some(folder_id)) {
        for poa in poas {
            if let Ok(mut parsed) = serde_json::from_str::<Vec<PoaAuthorityFlag>>(&poa.flags_json) {
                for flag in &mut parsed {
                    if poa.verified && flag.detected {
                        flag.verified = true;
                    }
                }
                poa_flags.extend(parsed);
            }
        }
    }

    let exhibits: Vec<ExhibitInput> = db
        .list_case_documents(folder_id)
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(i, doc)| ExhibitInput {
            index: i + 1,
            label: doc.file_name,
            file_path: String::new(),
            size_bytes: 0,
            has_signature: doc.has_signature,
        })
        .collect();

    let ctx = PreflightContext {
        draft_text,
        active_client,
        active_esas,
        other_clients,
        other_esas_list,
        poa_flags,
        verified_citation_keys,
        exhibits,
        max_file_mb: max_file_mb.unwrap_or(5).clamp(1, 50),
    };
    Ok(run_preflight_audit(&ctx))
}

#[tauri::command]
pub fn build_uyap_dispatch_bundle_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
    title: String,
    draft_text: String,
    exhibit_paths: Vec<String>,
    max_file_mb: Option<u64>,
) -> Result<DispatchBundleResult, String> {
    require_auth(&state)?;
    let _ = folder_id;
    let mut exhibits = Vec::new();
    for (idx, raw) in exhibit_paths.iter().enumerate() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let validated = validate_input_path(
            trimmed,
            &["pdf", "udf", "docx", "doc", "txt", "png", "jpg", "jpeg"],
        )?;
        let meta = std::fs::metadata(&validated)
            .map_err(|e| format!("Ek dosyası okunamadı ({trimmed}): {e}"))?;
        if !meta.is_file() {
            return Err(format!("Ek yolu bir dosya değil: {trimmed}"));
        }
        if meta.len() > MAX_EXHIBIT_BYTES {
            return Err(format!("Ek dosyası 50 MB güvenlik sınırını aşıyor: {trimmed}"));
        }
        let is_udf = validated
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("udf"))
            .unwrap_or(false);
        let has_signature = if is_udf {
            parse_udf(&validated).map(|d| d.has_signature).unwrap_or(false)
        } else {
            false
        };
        let label = validated
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("ek")
            .to_string();
        exhibits.push(ExhibitInput {
            index: idx + 1,
            label,
            file_path: validated.to_string_lossy().to_string(),
            size_bytes: meta.len(),
            has_signature,
        });
    }

    let desktop = dirs_next::desktop_dir().unwrap_or_else(|| PathBuf::from("."));
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let output_dir = desktop.join(format!("UYAP_Sevk_Paketi_{stamp}"));
    build_uyap_dispatch_bundle(
        &output_dir,
        &title,
        &draft_text,
        &exhibits,
        max_file_mb.unwrap_or(5).clamp(1, 50),
    )
}

#[tauri::command]
pub fn audit_mediation_and_simulate_cmd(
    state: State<'_, AppState>,
    mediation_text: String,
    petition_text: String,
    application_date: Option<String>,
    final_minutes_date: Option<String>,
    strategy: Option<ClaimStrategyInput>,
) -> Result<MediationAndStrategyResponse, String> {
    require_auth(&state)?;
    let mediation = audit_mediation_vs_petition(
        &mediation_text,
        &petition_text,
        application_date.as_deref(),
        final_minutes_date.as_deref(),
    );
    let strategy_report = match strategy {
        Some(input) => {
            let rates = load_rates(&state.data_dir);
            Some(simulate_claim_strategy(&input, &rates)?)
        }
        None => None,
    };
    Ok(MediationAndStrategyResponse {
        mediation,
        strategy: strategy_report,
    })
}
