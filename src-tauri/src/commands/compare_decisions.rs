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
         - Şema: {{\"common_principle\":\"ortak hukuki ilke\",\"rows\":[{{\"label\":\"karar etiketi\",\"stance\":\"Lehe|Aleyhe|Kısmen\",\"core_principle\":\"temel gerekçe\",\"distinction\":\"ayrışan yön\"}}]}}\n\n{}",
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

    let payload = extract_matrix_json(&reply.text);
    Ok(DecisionComparisonMatrix {
        common_principle: if payload.common_principle.trim().is_empty() {
            reply.text.trim().to_string()
        } else {
            payload.common_principle
        },
        rows: payload.rows,
        disclaimer: "Bu karşılaştırma matrisi YZ destekli taslaktır; karar tam metinleriyle doğrulanmalıdır.".to_string(),
    })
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
