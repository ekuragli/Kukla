use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseFolder {
    pub id: i64,
    pub title: String,
    pub client_name: String,
    pub court_info: String,
    pub esas_no: String,
    pub tags: String,
    pub notes: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    pub decision_count: i64,
    pub deadline_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseFolderInput {
    pub title: String,
    #[serde(default)]
    pub client_name: String,
    #[serde(default)]
    pub court_info: String,
    #[serde(default)]
    pub esas_no: String,
    #[serde(default)]
    pub tags: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default = "default_status")]
    pub status: String,
}

fn default_status() -> String {
    "acik".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseDecisionLink {
    pub id: i64,
    pub folder_id: i64,
    pub decision_key: String,
    pub source: String,
    pub daire: String,
    pub esas_no: String,
    pub karar_no: String,
    pub karar_tarihi: String,
    pub snippet: String,
    pub full_text: String,
    pub stance: String,
    pub note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseDecisionInput {
    pub folder_id: i64,
    pub decision_key: String,
    pub source: String,
    #[serde(default)]
    pub daire: String,
    #[serde(default)]
    pub esas_no: String,
    #[serde(default)]
    pub karar_no: String,
    #[serde(default)]
    pub karar_tarihi: String,
    #[serde(default)]
    pub snippet: String,
    #[serde(default)]
    pub full_text: String,
    #[serde(default = "default_stance")]
    pub stance: String,
    #[serde(default)]
    pub note: String,
}

fn default_stance() -> String {
    "notr".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseDeadline {
    pub id: i64,
    pub folder_id: i64,
    pub folder_title: String,
    pub title: String,
    pub due_date: String,
    pub kind: String,
    pub note: String,
    pub done: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseDeadlineInput {
    pub folder_id: i64,
    pub title: String,
    pub due_date: String,
    #[serde(default = "default_deadline_kind")]
    pub kind: String,
    #[serde(default)]
    pub note: String,
}

fn default_deadline_kind() -> String {
    "diger".to_string()
}
