use std::collections::HashSet;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::auth_guard::require_auth;
use crate::core::legal_intel::aym::{build_aym_search_url, extract_aym_references, AymReference};
use crate::core::legal_intel::citations::{
    build_citation_health, extract_internal_citations, CitationHealthReport,
};
use crate::core::legal_intel::reversal_atlas::{
    assess_jurisdiction_and_finality, extract_reversal_reasons, JurisdictionNotice,
    ReversalReasonHit,
};
use crate::core::legal_intel::time_travel::{analyze_time_travel, TimeTravelAdvice};
use crate::core::rag::hybrid::tr_lowercase;
use crate::core::search::query_analyzer::analyze_query;
use crate::core::search::verdict::classify_authority;
use crate::db::sqlite::{PrecedentAlert, PrecedentAlertInput};
use crate::models::DecisionSource;
use crate::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionIntelReport {
    pub citation_health: CitationHealthReport,
    pub reversal_reasons: Vec<ReversalReasonHit>,
    pub jurisdiction: JurisdictionNotice,
    pub aym_refs: Vec<AymReference>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertNewDecision {
    pub document_id: String,
    pub daire: Option<String>,
    pub esas_no: Option<String>,
    pub karar_no: Option<String>,
    pub karar_tarihi: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertCheckResult {
    pub alert_id: i64,
    pub total_online: i64,
    pub new_count: usize,
    pub new_decisions: Vec<AlertNewDecision>,
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn analyze_decision_intel_cmd(
    state: State<'_, AppState>,
    doc_key: Option<String>,
    source: Option<String>,
    daire: Option<String>,
    esas_no: Option<String>,
    karar_tarihi: Option<String>,
    full_text: String,
) -> Result<DecisionIntelReport, String> {
    require_auth(&state)?;
    let resolved_source = source
        .as_deref()
        .and_then(|s| s.parse::<DecisionSource>().ok())
        .unwrap_or(DecisionSource::Yargitay);
    let authority = classify_authority(daire.as_deref(), &resolved_source);
    let key = doc_key.unwrap_or_else(|| "temp".to_string());

    let outgoing = extract_internal_citations(&key, &full_text);
    let parsed_date = karar_tarihi
        .as_deref()
        .and_then(crate::commands::bedesten_search::parse_any_date);
    let statutes: Vec<String> = analyze_query(&crate::utils::truncate_text(&full_text, 4000))
        .statutes
        .into_iter()
        .map(|s| match s.article {
            Some(a) => format!("{} {}", s.code, a),
            None => s.code,
        })
        .collect();

    let (incoming, newer_high_court_count) = if let Ok(db) = state.db.read() {
        if key != "temp" {
            let _ = db.upsert_decision_citations(&key, &outgoing);
        }
        let target_key = match (daire.as_deref(), esas_no.as_deref()) {
            (Some(d), Some(e)) => Some(format!("{}|{}|", tr_lowercase(d), tr_lowercase(e))),
            _ => None,
        };
        let inc = target_key
            .as_deref()
            .and_then(|tk| db.get_incoming_citations(tk).ok())
            .unwrap_or_default();
        let newer = db
            .count_newer_high_court_on_statutes(&statutes, parsed_date, &key)
            .unwrap_or(0);
        (inc, newer)
    } else {
        (Vec::new(), 0)
    };

    let citation_health = build_citation_health(
        authority.as_str(),
        &full_text,
        incoming,
        outgoing,
        newer_high_court_count,
    );
    let reversal_reasons = extract_reversal_reasons(&full_text);
    let jurisdiction =
        assess_jurisdiction_and_finality(&full_text, daire.as_deref(), &resolved_source);
    let aym_refs = extract_aym_references(&full_text);

    Ok(DecisionIntelReport {
        citation_health,
        reversal_reasons,
        jurisdiction,
        aym_refs,
    })
}

#[tauri::command]
pub fn time_travel_advice_cmd(
    state: State<'_, AppState>,
    query: String,
    incident_date: String,
) -> Result<TimeTravelAdvice, String> {
    require_auth(&state)?;
    let date = NaiveDate::parse_from_str(incident_date.trim(), "%Y-%m-%d")
        .map_err(|_| "Geçersiz tarih biçimi (YYYY-AA-GG bekleniyor).".to_string())?;
    Ok(analyze_time_travel(&query, date))
}

#[tauri::command]
pub fn get_aym_search_link_cmd(state: State<'_, AppState>, query: String) -> Result<String, String> {
    require_auth(&state)?;
    let sanitized = crate::utils::sanitize_query(&query);
    if sanitized.is_empty() {
        return Err("Sorgu boş olamaz.".to_string());
    }
    Ok(build_aym_search_url(&sanitized))
}

#[tauri::command]
pub fn create_precedent_alert_cmd(
    state: State<'_, AppState>,
    input: PrecedentAlertInput,
) -> Result<PrecedentAlert, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let id = db
        .create_precedent_alert(&input)
        .map_err(|e| format!("Alarm oluşturulamadı: {e}"))?;
    db.get_precedent_alert(id)
        .map_err(|e| format!("Alarm okunamadı: {e}"))?
        .ok_or_else(|| "Oluşturulan alarm bulunamadı.".to_string())
}

#[tauri::command]
pub fn list_precedent_alerts_cmd(state: State<'_, AppState>) -> Result<Vec<PrecedentAlert>, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .list_precedent_alerts()
        .map_err(|e| format!("Alarmlar okunamadı: {e}"))
}

#[tauri::command]
pub fn delete_precedent_alert_cmd(state: State<'_, AppState>, id: i64) -> Result<bool, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .delete_precedent_alert(id)
        .map_err(|e| format!("Alarm silinemedi: {e}"))
}

#[tauri::command]
pub async fn check_precedent_alert_cmd(
    state: State<'_, AppState>,
    id: i64,
) -> Result<AlertCheckResult, String> {
    require_auth(&state)?;
    let alert = state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .get_precedent_alert(id)
        .map_err(|e| format!("Alarm okunamadı: {e}"))?
        .ok_or_else(|| "Alarm bulunamadı.".to_string())?;

    let plan = analyze_query(&alert.query_text);
    let phrase = plan
        .bedesten_variants
        .first()
        .map(String::as_str)
        .unwrap_or(&plan.sanitized_outbound);

    let res = state
        .bedesten_client
        .search_documents(
            phrase,
            None,
            alert.daire.as_deref(),
            None,
            None,
            1,
            Some("date_desc"),
        )
        .await
        .map_err(|e| format!("Alarm kontrolü başarısız: {e}"))?;

    let prev_seen: HashSet<String> = alert.last_seen_ids.into_iter().collect();
    let mut new_decisions = Vec::new();
    let mut seen_now: Vec<String> = Vec::with_capacity(res.decisions.len());

    for d in res.decisions {
        let doc_id = d.documentId.clone();
        if !prev_seen.is_empty() && !prev_seen.contains(&doc_id) {
            new_decisions.push(AlertNewDecision {
                document_id: doc_id.clone(),
                daire: d.birimAdi,
                esas_no: d.esasNo,
                karar_no: d.kararNo,
                karar_tarihi: d.kararTarihiStr,
            });
        }
        seen_now.push(doc_id);
    }

    let new_count = new_decisions.len();
    if let Ok(db) = state.db.read() {
        let _ = db.update_precedent_alert_check(id, res.totalRecords, &seen_now, new_count);
    }

    Ok(AlertCheckResult {
        alert_id: id,
        total_online: res.totalRecords,
        new_count,
        new_decisions,
    })
}
