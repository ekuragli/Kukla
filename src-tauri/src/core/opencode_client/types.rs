use serde::{Deserialize, Serialize};

pub type ProgressCallback<'a> = dyn Fn(&str, &str) + Send + Sync + 'a;
pub type CancelCallback<'a> = dyn Fn() -> bool + Send + Sync + 'a;

/// Terminalde çalışan opencode sunucusunun durumu.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpencodeStatus {
    pub healthy: bool,
    pub base_url: String,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub agent: Option<String>,
    /// Sunucuyu Kukla mı başlattı (gizli alt süreç)?
    #[serde(default)]
    pub managed_by_app: bool,
}

/// Tek bir istemin (prompt) tamamlanmış sonucu.
#[derive(Debug, Clone, Default)]
pub struct ChatReply {
    pub text: String,
    pub model: Option<String>,
    pub agent: Option<String>,
}

/// opencode sunucusunun bildirdiği bir model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpencodeModel {
    pub id: String,
    pub provider_id: String,
    #[serde(default)]
    pub enabled: bool,
}

impl OpencodeModel {
    /// `providerID/modelID` biçiminde okunabilir etiket.
    pub fn label(&self) -> String {
        format!("{}/{}", self.provider_id, self.id)
    }
}

/// `"providerID/modelID"` (veya sadece `modelID`) biçimindeki model seçimini ayırır.
pub fn split_model(selection: &str) -> (String, String) {
    match selection.trim().rsplit_once('/') {
        Some((provider, id)) if !provider.is_empty() && !id.is_empty() => {
            (provider.to_string(), id.to_string())
        }
        _ => ("opencode".to_string(), selection.trim().to_string()),
    }
}

/// YOKLAMA sırasındaki ilerleme/iptal geri çağrıları.
///
/// `on_progress(session_id, partial_text)` model yanıtının (kısmi) metnini her
/// değiştiğinde çağrılır; `is_cancelled` gerçek olduğunda yoklama döngüsü hemen
/// `"İstek iptal edildi."` hatasıyla durur.
pub struct PromptHooks<'a> {
    pub on_progress: Option<&'a ProgressCallback<'a>>,
    pub is_cancelled: Option<&'a CancelCallback<'a>>,
}

impl PromptHooks<'_> {
    pub const NONE: Self = Self {
        on_progress: None,
        is_cancelled: None,
    };
}

#[derive(Deserialize)]
pub(super) struct Envelope<T> {
    pub(super) data: T,
}

#[derive(Deserialize)]
pub(super) struct SessionInfo {
    pub(super) id: String,
}

#[derive(Deserialize)]
pub(super) struct ModelListPage {
    #[serde(default)]
    pub(super) data: Vec<ModelEntry>,
}

#[derive(Deserialize)]
pub(super) struct ModelEntry {
    pub(super) id: String,
    #[serde(rename = "providerID", default)]
    pub(super) provider_id: String,
    #[serde(default)]
    pub(super) enabled: Option<bool>,
}

#[derive(Deserialize)]
pub(super) struct MessagesPage {
    #[serde(default)]
    pub(super) data: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
pub(super) struct SessionListPage {
    #[serde(default)]
    pub(super) data: Vec<SessionInfo>,
}

#[derive(Deserialize)]
pub(super) struct PermissionList {
    #[serde(default)]
    pub(super) data: Vec<serde_json::Value>,
}
