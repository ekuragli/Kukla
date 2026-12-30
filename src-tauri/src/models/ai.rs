use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// YZ altyapısının durumu (opencode sunucusu + yerel embedding modeli).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiStatus {
    pub opencode: crate::core::opencode_client::OpencodeStatus,
    pub embedding: EmbeddingStatus,
    /// opencode sunucusunun sunduğu modeller (sunucu sağlıklıysa).
    #[serde(default)]
    pub models: Vec<crate::core::opencode_client::OpencodeModel>,
    /// Ayarlar'da seçilen model; `None` varsayılan.
    #[serde(default)]
    pub selected_model: Option<String>,
}

/// Yerel embedding modelinin durumu.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingStatus {
    /// `ready` | `loading` | `missing` | `error`
    pub state: String,
    pub dim: usize,
    pub model: String,
    pub path: String,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub profiles: Vec<crate::core::embedding::EmbeddingProfileInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatSession {
    pub id: i64,
    pub title: String,
    /// Oturumun açıldığı opencode oturumu (çok turlu süreklilik).
    #[serde(default)]
    pub opencode_session_id: Option<String>,
    /// Oturum açılırken kullanılan model (model değişirse oturum yenilenir).
    #[serde(default)]
    pub model: Option<String>,
    /// KVKK: oturumda dışarıya veri paylaşımına izin verilmiş mi.
    #[serde(default)]
    pub allow_external: bool,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub updated_at: Option<DateTime<Utc>>,
    /// Liste görünümü için mesaj sayısı.
    #[serde(default)]
    pub message_count: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: i64,
    pub session_id: i64,
    /// `user` | `assistant`
    pub role: String,
    pub content: String,
    /// Asistan yanıtının dayandığı kaynaklar (JSON array).
    #[serde(default)]
    pub sources_json: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Bir sohbet yanıtının dayandığı kaynak.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatSource {
    /// Görüntülenecek etiket (esas/karar/daire veya dosya adı).
    pub label: String,
    #[serde(default)]
    pub url: Option<String>,
    /// `local` | `web`
    pub kind: String,
    #[serde(default)]
    pub score: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatSendResponse {
    pub message_id: i64,
    pub reply: String,
    #[serde(default)]
    pub sources: Vec<ChatSource>,
    /// İnternet araması atlandığında/başarısız olduğunda kullanıcıya gösterilen not.
    #[serde(default)]
    pub notice: Option<String>,
}

/// YZ sağlayıcı API anahtarları (yalnızca sunucu tarafı; frontend'e asla
/// serileştirilmez — yerine `AiSecretsStatus` döner).
#[derive(Debug, Clone, Default)]
pub struct AiSecrets {
    pub web_search_api_key: Option<String>,
    pub cloud_api_key: Option<String>,
}

/// Frontend'e dönen anahtar durumu: anahtarın kendisi değil, yalnızca varlığı
/// ve son karakterler.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiSecretsStatus {
    pub has_web_search_key: bool,
    #[serde(default)]
    pub web_search_key_hint: Option<String>,
    pub has_cloud_key: bool,
    #[serde(default)]
    pub cloud_key_hint: Option<String>,
}

impl AiSecretsStatus {
    pub fn from_secrets(secrets: &AiSecrets) -> Self {
        Self {
            has_web_search_key: secrets.web_search_api_key.is_some(),
            web_search_key_hint: secrets.web_search_api_key.as_deref().map(mask_key),
            has_cloud_key: secrets.cloud_api_key.is_some(),
            cloud_key_hint: secrets.cloud_api_key.as_deref().map(mask_key),
        }
    }
}

/// Bulut sağlayıcı yapılandırmasının arayüze dönen durumu.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudStatus {
    /// Ayarlanmış sağlayıcı kimliği (yoksa `None`).
    pub provider: Option<String>,
    pub model: Option<String>,
    pub base_url: Option<String>,
    pub has_key: bool,
    pub key_hint: Option<String>,
    /// Sağlayıcının sunduğu modeller (listeleme destekleniyorsa).
    #[serde(default)]
    pub models: Vec<String>,
    /// Kalan kota açıklaması (OpenRouter).
    #[serde(default)]
    pub quota: Option<String>,
    /// Sohbetin şu anki YZ arka ucu: `cloud` | `opencode`.
    pub chat_backend: String,
    /// Mevcut preset'ler (arayüzde seçim listesi için).
    #[serde(default)]
    pub presets: Vec<CloudPresetInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudPresetInfo {
    pub id: String,
    pub label: String,
    pub base_url: String,
    pub hint: String,
    /// Özel adres girilmesi gerekiyor mu?
    pub needs_base_url: bool,
    /// Sağlayıcı model listesi sunuyor mu?
    pub supports_models: bool,
}

/// Anahtarın son 4 karakterini gösterir (`••••abc4`).
pub fn mask_key(key: &str) -> String {
    let trimmed = key.trim();
    if trimmed.chars().count() <= 4 {
        return "••••".to_string();
    }
    let suffix: String = trimmed.chars().skip(trimmed.chars().count() - 4).collect();
    format!("••••{}", suffix)
}
