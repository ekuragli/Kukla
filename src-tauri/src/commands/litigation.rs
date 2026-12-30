use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::auth_guard::require_auth;
use crate::core::calculators::rates::load_rates;
use crate::core::legal_intel::citations::extract_internal_citations;
use crate::core::litigation::contradictions::{
    detect_statement_contradictions, extract_speaker_statements, ContradictionFinding,
};
use crate::core::litigation::hearing_brief::{compile_hearing_brief, HearingBrief};
use crate::core::litigation::rebuttal::{
    build_rebuttal_export_skeleton, parse_opposing_brief, CitationAuditStatus, ClaimResponseRow,
    OpposingBriefAnalysis,
};
use crate::core::practice::deadline_rules::{
    calculate_procedural_deadline, DeliveryChannel, ProceduralDeadlineInput, ProcedureTrack,
};
use crate::core::practice::order_parser::extract_interim_directives;
use crate::core::rag::hybrid::tr_lowercase;
use crate::db::sqlite::{CaseClaimRow, CaseDeadlineInput};
use crate::AppState;

const MAX_LIVE_CITATION_AUDITS: usize = 6;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostHearingResult {
    pub outcome_id: i64,
    pub next_hearing_deadline_id: Option<i64>,
    pub directives_created: usize,
}

#[tauri::command]
pub fn parse_opposing_brief_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
    source_name: Option<String>,
    text: String,
    is_post_preliminary: bool,
) -> Result<OpposingBriefAnalysis, String> {
    require_auth(&state)?;
    let analysis = parse_opposing_brief(&text, is_post_preliminary);
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    db.replace_case_claims(
        folder_id,
        source_name.as_deref().unwrap_or("Karşı Dilekçe"),
        &analysis.claims,
    )
    .map_err(|e| format!("İddialar kaydedilemedi: {e}"))?;
    Ok(analysis)
}

#[tauri::command]
pub fn list_case_claims_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
) -> Result<Vec<CaseClaimRow>, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .list_case_claims(folder_id)
        .map_err(|e| format!("İddialar okunamadı: {e}"))
}

#[tauri::command]
pub fn update_case_claim_cmd(
    state: State<'_, AppState>,
    claim_id: i64,
    stance: String,
    response_note: String,
    linked_evidence: String,
) -> Result<bool, String> {
    require_auth(&state)?;
    state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .update_case_claim(claim_id, &stance, &response_note, &linked_evidence)
        .map_err(|e| format!("İddia güncellenemedi: {e}"))
}

#[tauri::command]
pub fn export_rebuttal_skeleton_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
) -> Result<String, String> {
    require_auth(&state)?;
    let claims = state
        .db
        .read()
        .map_err(|_| "Veritabanı kilitli.".to_string())?
        .list_case_claims(folder_id)
        .map_err(|e| format!("İddialar okunamadı: {e}"))?;
    let rows: Vec<ClaimResponseRow> = claims
        .into_iter()
        .map(|c| ClaimResponseRow {
            index: c.claim_index,
            claim_text: c.claim_text,
            stance: c.stance,
            response_note: c.response_note,
            linked_evidence: c.linked_evidence,
        })
        .collect();
    build_rebuttal_export_skeleton(&rows)
}

#[tauri::command]
pub async fn audit_brief_citations_cmd(
    state: State<'_, AppState>,
    text: String,
) -> Result<Vec<CitationAuditStatus>, String> {
    require_auth(&state)?;
    let edges = extract_internal_citations("karsi_dilekce", &text);
    let mut results = Vec::new();
    let mut live_calls = 0usize;

    for edge in edges.into_iter().take(12) {
        let parts: Vec<&str> = edge.target_canonical_key.split('|').collect();
        let chamber = parts.first().copied().unwrap_or("").to_string();
        let ref_no = parts.get(1).copied().unwrap_or("").to_string();

        // 1. Önce yerel önbellek ve gelen atıf uyarısı kontrolü
        let local_check = state.db.read().ok().and_then(|db| {
            let incoming = db.get_incoming_citations(&edge.target_canonical_key).ok()?;
            let has_change = incoming.iter().any(|i| i.relation == "degisiklik_uyari");
            let cached = db.search_fts(&edge.target_label, None, None, None, 1).ok()?;
            Some((has_change, cached.into_iter().next()))
        });

        if let Some((has_change, Some(hit))) = local_check {
            let (status, label, note) = if has_change {
                (
                    "degisiklik_uyari",
                    "İçtihat Değişikliği Uyarısı",
                    "Yerel grafta bu karardan dönüldüğüne/ayrılındığına dair atıf mevcut.",
                )
            } else {
                (
                    "dogrulandi",
                    "Yerel Önbellekte Doğrulandı",
                    "Karar metni yerel önbellekte mevcut; hüküm sonucunu karşılaştırın.",
                )
            };
            results.push(CitationAuditStatus {
                citation: edge.target_label,
                chamber,
                ref_no,
                status: status.to_string(),
                status_label: label.to_string(),
                outcome_label: Some(hit.meta.outcome_label),
                note: note.to_string(),
                evidence_quote: hit.meta.outcome_quote,
            });
            continue;
        }

        // 2. Önbellekte yoksa rate-limit korumasıyla Bedesten sorgusu
        if live_calls >= MAX_LIVE_CITATION_AUDITS || state.hydration.is_in_cooldown() {
            results.push(CitationAuditStatus {
                citation: edge.target_label,
                chamber,
                ref_no,
                status: "kayitta_bulunamadi".to_string(),
                status_label: "Doğrulanamadı (Kuyruk Sınırı)".to_string(),
                outcome_label: None,
                note: "Rate-limit koruması nedeniyle çevrimiçi doğrulama atlandı; elle kontrol edin.".to_string(),
                evidence_quote: None,
            });
            continue;
        }

        if live_calls > 0 {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        live_calls += 1;
        let query = edge.target_label.replace('/', " ");
        match state
            .bedesten_client
            .search_documents(&query, None, None, None, None, 1, None)
            .await
        {
            Ok(out) => {
                let ref_low = tr_lowercase(&ref_no);
                let matched = out.decisions.iter().find(|d| {
                    d.esasNo.as_deref().is_some_and(|e| tr_lowercase(e) == ref_low)
                        || d.kararNo.as_deref().is_some_and(|k| tr_lowercase(k) == ref_low)
                });
                if matched.is_some() {
                    results.push(CitationAuditStatus {
                        citation: edge.target_label,
                        chamber,
                        ref_no,
                        status: "dogrulandi".to_string(),
                        status_label: "Bedesten'de Doğrulandı".to_string(),
                        outcome_label: None,
                        note: "Esas/Karar numarası resmi kayıtlarda bulundu; tam metni açarak hüküm yönünü doğrulayın.".to_string(),
                        evidence_quote: None,
                    });
                } else {
                    results.push(CitationAuditStatus {
                        citation: edge.target_label,
                        chamber,
                        ref_no,
                        status: "kayitta_bulunamadi".to_string(),
                        status_label: "Bedesten Kayıtlarında Bulunamadı".to_string(),
                        outcome_label: None,
                        note: "Bedesten Resmi Kayıtlarında Bulunamadı — Karşı Taraftan Tam Metin / UYAP Doğrulaması İsteyin.".to_string(),
                        evidence_quote: None,
                    });
                }
            }
            Err(e) => {
                let msg = e.to_string();
                if msg.contains("rate limit") || msg.contains("429") {
                    state.hydration.trip_cooldown();
                }
                results.push(CitationAuditStatus {
                    citation: edge.target_label,
                    chamber,
                    ref_no,
                    status: "kayitta_bulunamadi".to_string(),
                    status_label: "Çevrimiçi Doğrulama Yapılamadı".to_string(),
                    outcome_label: None,
                    note: format!("Bağlantı/hız sınırı uyarısı: {msg}"),
                    evidence_quote: None,
                });
            }
        }
    }
    Ok(results)
}

#[tauri::command]
pub fn detect_case_contradictions_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
) -> Result<Vec<ContradictionFinding>, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let docs = db
        .list_case_documents(folder_id)
        .map_err(|e| format!("Evraklar okunamadı: {e}"))?;
    let mut statements = Vec::new();
    for doc in docs {
        if let Ok(Some(text)) = db.get_case_document_text(doc.id) {
            statements.extend(extract_speaker_statements(doc.id, &doc.file_name, &text));
        }
    }
    Ok(detect_statement_contradictions(&statements))
}

#[tauri::command]
pub fn build_hearing_brief_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
    low_pii_mode: bool,
) -> Result<HearingBrief, String> {
    require_auth(&state)?;
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;
    let folder = db
        .list_case_folders()
        .map_err(|e| format!("Dosya okunamadı: {e}"))?
        .into_iter()
        .find(|f| f.id == folder_id)
        .ok_or_else(|| "Dosya bulunamadı.".to_string())?;

    let open_deadlines: Vec<String> = db
        .list_case_deadlines(folder_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|d| !d.done)
        .map(|d| format!("{} · {} ({})", d.due_date, d.title, d.kind))
        .collect();
    let open_directives: Vec<String> = db
        .list_pending_directives(Some(folder_id), true)
        .unwrap_or_default()
        .into_iter()
        .map(|d| format!("#{} [{}] {}", d.clause_no, d.actor, d.verbatim_quote))
        .collect();
    let key_precedents: Vec<String> = db
        .list_case_decisions(folder_id)
        .unwrap_or_default()
        .into_iter()
        .take(3)
        .map(|c| format!("{} E.{} K.{} ({})", c.daire, c.esas_no, c.karar_no, c.stance))
        .collect();
    let unanswered_claims = db
        .list_case_claims(folder_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c.stance == "yanitsiz")
        .count();

    let mut statements = Vec::new();
    for doc in db.list_case_documents(folder_id).unwrap_or_default() {
        if let Ok(Some(text)) = db.get_case_document_text(doc.id) {
            statements.extend(extract_speaker_statements(doc.id, &doc.file_name, &text));
        }
    }
    let contradictions = detect_statement_contradictions(&statements);

    Ok(compile_hearing_brief(
        &folder.title,
        &folder.court_info,
        &folder.esas_no,
        &folder.client_name,
        low_pii_mode,
        open_deadlines,
        open_directives,
        key_precedents,
        unanswered_claims,
        contradictions,
    ))
}

#[tauri::command]
pub fn submit_post_hearing_form_cmd(
    state: State<'_, AppState>,
    folder_id: i64,
    hearing_date: String,
    tefhim_flag: bool,
    next_hearing_date: Option<String>,
    interim_notes: String,
    procedure_track: Option<String>,
) -> Result<PostHearingResult, String> {
    require_auth(&state)?;
    let rates = load_rates(&state.data_dir);
    let track = ProcedureTrack::parse(procedure_track.as_deref());
    let channel = if tefhim_flag { DeliveryChannel::Tefhim } else { DeliveryChannel::Fiziki };
    let db = state.db.read().map_err(|_| "Veritabanı kilitli.".to_string())?;

    let outcome_id = db
        .insert_hearing_outcome(
            folder_id,
            hearing_date.trim(),
            tefhim_flag,
            next_hearing_date.as_deref().filter(|s| !s.trim().is_empty()),
            interim_notes.trim(),
        )
        .map_err(|e| format!("Duruşma sonucu kaydedilemedi: {e}"))?;

    let mut next_hearing_deadline_id = None;
    if let Some(next_d) = next_hearing_date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(id) = db.add_case_deadline(&CaseDeadlineInput {
            folder_id,
            title: "Sonraki Duruşma".to_string(),
            due_date: next_d.to_string(),
            kind: "durusma".to_string(),
            note: "Duruşma sonrası formdan eklendi.".to_string(),
        }) {
            next_hearing_deadline_id = Some(id);
        }
    }

    let wrapped = format!("ARA KARARLAR:\n{interim_notes}");
    let extracted = extract_interim_directives(&wrapped);
    let mut directives_created = 0usize;
    for d in extracted {
        let computed = match (d.duration_amount, d.duration_unit.as_deref()) {
            (Some(amount), Some(unit)) => calculate_procedural_deadline(
                &ProceduralDeadlineInput {
                    trigger_date: hearing_date.trim().to_string(),
                    channel,
                    track,
                    amount,
                    unit: unit.to_string(),
                },
                &rates,
            )
            .ok()
            .map(|r| r.final_date),
            _ => d.hearing_date.clone(),
        };
        if db
            .insert_pending_directive(
                Some(folder_id),
                None,
                &d.clause_no,
                &d.actor,
                d.is_peremptory,
                d.required_amount_tl.as_deref(),
                computed.as_deref(),
                &d.verbatim_quote,
                "Duruşma sonrası 2 dk form",
            )
            .is_ok()
        {
            directives_created += 1;
        }
    }

    Ok(PostHearingResult {
        outcome_id,
        next_hearing_deadline_id,
        directives_created,
    })
}
