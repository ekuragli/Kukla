use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::auth_guard::require_auth;
use crate::core::statutes::{
    find_statute_references, load_statutes, reset_statutes, save_statutes, StatuteDb, StatuteHit,
};
use crate::models::AuditEventType;
use crate::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareDecisionInput {
    pub label: String,
    pub daire: String,
    pub esas_no: String,
    pub karar_no: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionComparisonRow {
    pub label: String,
    pub stance: String,
    pub core_principle: String,
    pub distinction: String,
    #[serde(default)]
    pub outcome_tag: String,
    #[serde(default)]
    pub outcome_label: String,
    #[serde(default)]
    pub reversal_reasons: Vec<String>,
    #[serde(default)]
    pub key_fact_difference: String,
    #[serde(default)]
    pub evidence_quote: String,
    #[serde(default)]
    pub quote_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionComparisonMatrix {
    pub common_principle: String,
    pub rows: Vec<DecisionComparisonRow>,
    pub disclaimer: String,
}

#[tauri::command]
pub fn extract_statutes_cmd(
    state: State<'_, AppState>,
    text: String,
) -> Result<Vec<StatuteHit>, String> {
    require_auth(&state)?;
    let db = load_statutes(&state.data_dir);
    Ok(find_statute_references(&text, &db))
}

#[tauri::command]
pub fn get_statutes_db_cmd(state: State<'_, AppState>) -> Result<StatuteDb, String> {
    require_auth(&state)?;
    Ok(load_statutes(&state.data_dir))
}

#[tauri::command]
pub fn save_statutes_db_cmd(
    state: State<'_, AppState>,
    db: StatuteDb,
) -> Result<StatuteDb, String> {
    require_auth(&state)?;
    save_statutes(&state.data_dir, &db)?;
    state.audit.log(
        AuditEventType::SettingsChange,
        Some(&format!("statutes_saved:count={}", db.articles.len())),
    );
    Ok(db)
}

#[tauri::command]
pub fn reset_statutes_db_cmd(state: State<'_, AppState>) -> Result<StatuteDb, String> {
    require_auth(&state)?;
    let db = reset_statutes(&state.data_dir)?;
    state.audit.log(AuditEventType::SettingsChange, Some("statutes_reset"));
    Ok(db)
}

#[tauri::command]
pub async fn compare_decisions_cmd(
    state: State<'_, AppState>,
    decisions: Vec<CompareDecisionInput>,
    query: String,
    request_id: Option<String>,
) -> Result<DecisionComparisonMatrix, String> {
    require_auth(&state)?;
    if decisions.len() < 2 || decisions.len() > 5 {
        return Err("Karşılaştırma için 2 ile 5 arasında karar seçmelisiniz.".to_string());
    }

    let mut blocks = Vec::new();
    for (idx, d) in decisions.iter().enumerate() {
        let snippet = crate::utils::truncate_prompt_text(d.text.trim(), 1_400);
        blocks.push(format!(
            "[Karar {} — {} | {} E. {} K. {}]\n{}",
            idx + 1,
            d.label.trim(),
            d.daire.trim(),
            d.esas_no.trim(),
            d.karar_no.trim(),
            snippet
        ));
    }

    let prompt = format!(
        "Sen Türk hukuku uzmanısın. Aşağıdaki kararları '{}' uyuşmazlığı açısından karşılaştır.\n\
         ZORUNLU KURALLAR:\n\
         - Yanıt dili TÜRKÇE olacak.\n\
         - SADECE tek bir JSON nesnesi döndür.\n\
         - Şema: {{\"common_principle\":\"ortak hukuki ilke\",\"rows\":[{{\"label\":\"karar etiketi\",\"stance\":\"Lehe|Aleyhe|Kısmen\",\"core_principle\":\"temel gerekçe\",\"distinction\":\"ayrışan yön\",\"key_fact_difference\":\"sonucu belirleyen ayırt edici olgu farkı\",\"evidence_quote\":\"karar metninden birebir kısa alıntı\"}}]}}\n\n{}",
        query.trim(),
        blocks.join("\n\n")
    );

    state.audit.log(
        AuditEventType::Summarize,
        Some(&format!("compare_decisions:count={}", decisions.len())),
    );

    let reply = crate::commands::opencode::run_prompt_streaming(
        &state,
        &prompt,
        request_id.as_deref(),
        crate::commands::opencode::PromptBudget::PETITION,
    )
    .await?;

    let mut payload = extract_matrix_json(&reply.text);
    for (idx, row) in payload.rows.iter_mut().enumerate() {
        let matched = decisions
            .iter()
            .find(|d| d.label.trim() == row.label.trim())
            .or_else(|| decisions.get(idx));
        if let Some(src) = matched {
            let source_enum = if src.daire.to_lowercase().contains("bölge adliye") {
                crate::models::DecisionSource::Bam
            } else {
                crate::models::DecisionSource::Yargitay
            };
            let auth = crate::core::search::verdict::classify_authority(Some(&src.daire), &source_enum);
            let verdict = crate::core::search::verdict::extract_verdict(&src.text, auth);
            row.outcome_tag = verdict.outcome_tag;
            row.outcome_label = verdict.outcome_label;
            row.reversal_reasons = crate::core::legal_intel::reversal_atlas::extract_reversal_reasons(&src.text)
                .into_iter()
                .map(|r| r.label)
                .collect();
            row.quote_verified = verify_quote_in_text(&row.evidence_quote, &src.text);
        }
    }

    Ok(DecisionComparisonMatrix {
        common_principle: if payload.common_principle.trim().is_empty() {
            reply.text.trim().to_string()
        } else {
            payload.common_principle
        },
        rows: payload.rows,
        disclaimer: "Bu karşılaştırma matrisi YZ destekli taslaktır; doğrulanmamış alıntıları karar tam metninden kontrol edin.".to_string(),
    })
}

fn verify_quote_in_text(quote: &str, source_text: &str) -> bool {
    let q_tokens = crate::core::rag::hybrid::tokenize(quote);
    if q_tokens.len() < 3 {
        return false;
    }
    let overlap = crate::core::rag::hybrid::keyword_overlap_score(quote, source_text);
    overlap >= 0.70
}

#[derive(Debug, Default, Deserialize)]
struct MatrixPayload {
    #[serde(default)]
    common_principle: String,
    #[serde(default)]
    rows: Vec<DecisionComparisonRow>,
}

fn extract_matrix_json(raw: &str) -> MatrixPayload {
    let start = raw.find('{');
    let end = raw.rfind('}');
    match (start, end) {
        (Some(s), Some(e)) if e >= s => serde_json::from_str(&raw[s..=e]).unwrap_or_default(),
        _ => MatrixPayload::default(),
    }
}
