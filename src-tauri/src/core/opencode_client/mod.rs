//! `opencode serve` HTTP API istemcisi.
//!
//! Sunucu terminalde manuel olarak başlatılır:
//! `opencode serve --port 4096`
//!
//! Kullanılan uçlar (opencode 1.18 `/doc` OpenAPI):
//! `GET  /api/health`                          -> `{ healthy: true }`
//! `POST /api/session`                         -> `{ data: { id: "ses_..." } }`
//! `POST /api/session/{id}/prompt`             -> `{ prompt: { text } }`
//! `GET  /api/session/{id}/message?order=asc`  -> `{ data: [ msg... ] }`

mod messages;
mod types;

pub use messages::SessionBaseline;
pub use types::{split_model, ChatReply, OpencodeModel, OpencodeStatus, PromptHooks};

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use messages::{first_line, http_error, latest_completed_assistant, partial_assistant_text, port_of};
use types::{
    Envelope, MessagesPage, ModelListPage, PermissionList, SessionInfo, SessionListPage,
};

pub const DEFAULT_BASE_URL: &str = "http://127.0.0.1:4096";

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const REPLY_TIMEOUT: Duration = Duration::from_secs(240);
const POLL_INTERVAL: Duration = Duration::from_millis(400);

pub struct OpencodeClient {
    base_url: String,
    http: reqwest::Client,
    password: Option<String>,
    api_v2: AtomicBool,
}

impl OpencodeClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        let base = base_url.into();
        let base = if base.is_empty() {
            DEFAULT_BASE_URL.to_string()
        } else {
            base.trim_end_matches('/').to_string()
        };
        let http = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .unwrap_or_default();
        Self { base_url: base, http, password: None, api_v2: AtomicBool::new(false) }
    }

    pub fn with_password(mut self, password: Option<String>) -> Self {
        self.password = password.filter(|pw| !pw.trim().is_empty());
        self
    }

    fn apply_auth(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match self.password.as_deref() {
            Some(pw) => req.basic_auth("opencode", Some(pw)),
            None => req,
        }
    }

    pub fn from_setting(url: &str) -> Self {
        Self::new(url)
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    async fn get_json(&self, url: &str) -> Result<serde_json::Value, String> {
        let resp = self.apply_auth(self.http.get(url)).send().await
            .map_err(|e| http_error(&self.base_url, &e))?;
        let status = resp.status();
        let body = resp.text().await.map_err(|e| format!("opencode yanıtı okunamadı: {}", e))?;
        if !status.is_success() {
            return Err(format!("opencode HTTP {}: {}", status.as_u16(), first_line(&body)));
        }
        serde_json::from_str(&body).map_err(|e| format!("opencode yanıtı çözümlenemedi: {}", e))
    }

    async fn post_json(
        &self,
        url: &str,
        payload: &serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let resp = self.apply_auth(self.http.post(url).json(payload)).send().await
            .map_err(|e| http_error(&self.base_url, &e))?;
        let status = resp.status();
        let body = resp.text().await.map_err(|e| format!("opencode yanıtı okunamadı: {}", e))?;
        if !status.is_success() {
            return Err(format!("opencode HTTP {}: {}", status.as_u16(), first_line(&body)));
        }
        if body.trim().is_empty() {
            return Ok(serde_json::Value::Null);
        }
        serde_json::from_str(&body).map_err(|e| format!("opencode yanıtı çözümlenemedi: {}", e))
    }

    /// Sunucu ayakta mı? (v1 `/api/health` veya v2 `/api/info`)
    pub async fn health(&self) -> Result<bool, String> {
        let v1_url = format!("{}/api/health", self.base_url);
        let first_err = match self.get_json(&v1_url).await {
            Ok(v) if v.get("healthy").and_then(|h| h.as_bool()) == Some(true) => {
                self.api_v2.store(false, Ordering::Relaxed);
                return Ok(true);
            }
            Ok(_) => None,
            Err(e) => Some(e),
        };
        let v2_url = format!("{}/api/info", self.base_url);
        match self.get_json(&v2_url).await {
            Ok(v) if v.get("version").is_some() || v.get("pid").is_some() => {
                self.api_v2.store(true, Ordering::Relaxed);
                Ok(true)
            }
            Ok(_) => Ok(false),
            Err(e) => Err(first_err.unwrap_or(e)),
        }
    }

    /// Yeni oturum açar. `model`: `providerID/modelID`; `None` opencode varsayılanı.
    pub async fn create_session(&self, model: Option<&str>) -> Result<String, String> {
        let url = format!("{}/api/session", self.base_url);
        let payload = match model.filter(|value| !value.trim().is_empty()) {
            Some(selection) => {
                let (provider, id) = split_model(selection);
                serde_json::json!({ "model": { "providerID": provider, "id": id } })
            }
            None => serde_json::json!({}),
        };
        let value = self.post_json(&url, &payload).await?;
        let id = serde_json::from_value::<Envelope<SessionInfo>>(value)
            .map_err(|e| format!("opencode oturum yanıtı çözümlenemedi: {}", e))?
            .data
            .id;
        Ok(id)
    }

    /// Oturumun opencode tarafından kabul edilen modeli (`providerID/modelID`).
    pub async fn session_model(&self, session_id: &str) -> Option<String> {
        let url = format!("{}/api/session/{}", self.base_url, session_id);
        let value = self.get_json(&url).await.ok()?;
        let model = value
            .pointer("/data/model")
            .or_else(|| value.pointer("/model"))?;
        let id = model.get("id")?.as_str()?.to_string();
        let provider = model
            .get("providerID")
            .and_then(|value| value.as_str())
            .filter(|value| !value.is_empty())
            .unwrap_or("opencode");
        Some(format!("{}/{}", provider, id))
    }

    async fn send_prompt(&self, session_id: &str, text: &str) -> Result<(), String> {
        let url = format!("{}/api/session/{}/prompt", self.base_url, session_id);
        if self.api_v2.load(Ordering::Relaxed) {
            self.post_json(&url, &serde_json::json!({ "text": text })).await?;
            return Ok(());
        }
        match self.post_json(&url, &serde_json::json!({ "prompt": { "text": text } })).await {
            Ok(_) => Ok(()),
            Err(e) if e.contains("HTTP 400") || e.contains("HTTP 422") => {
                self.api_v2.store(true, Ordering::Relaxed);
                self.post_json(&url, &serde_json::json!({ "text": text })).await?;
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    async fn messages(&self, session_id: &str) -> Result<Vec<serde_json::Value>, String> {
        let url = format!(
            "{}/api/session/{}/message?order=asc&limit=50",
            self.base_url, session_id
        );
        let value = self.get_json(&url).await?;
        let page: MessagesPage = serde_json::from_value(value)
            .map_err(|e| format!("opencode mesaj yanıtı çözümlenemedi: {}", e))?;
        Ok(page.data)
    }

    /// Yetkilendirme bekleyen araç isteklerini reddeder (metin üretimi dışında
    /// hiçbir araca izin verilmez).
    async fn reject_pending_permissions(&self, session_id: &str) {
        let url = format!("{}/api/session/{}/permission", self.base_url, session_id);
        let Ok(value) = self.get_json(&url).await else {
            return;
        };
        let Ok(page) = serde_json::from_value::<PermissionList>(value) else {
            return;
        };
        for request in page.data {
            let Some(id) = request.get("id").and_then(|v| v.as_str()) else {
                continue;
            };
            let reply_url = format!(
                "{}/api/session/{}/permission/{}/reply",
                self.base_url, session_id, id
            );
            let payload = serde_json::json!({ "reply": "reject" });
            let _ = self.post_json(&reply_url, &payload).await;
        }
    }

    /// opencode sunucusunun sunduğu modeller (etkin olanlar; boşsa v2 varsayılanı).
    pub async fn list_models(&self) -> Vec<OpencodeModel> {
        let url = format!("{}/api/model", self.base_url);
        if let Ok(value) = self.get_json(&url).await {
            if let Ok(page) = serde_json::from_value::<ModelListPage>(value) {
                let models: Vec<OpencodeModel> = page.data.into_iter()
                    .filter(|e| e.enabled.unwrap_or(true))
                    .map(|e| OpencodeModel {
                        id: e.id,
                        provider_id: if e.provider_id.is_empty() { "opencode".into() } else { e.provider_id },
                        enabled: true,
                    })
                    .collect();
                if !models.is_empty() {
                    return models;
                }
            }
        }
        let default_url = format!("{}/api/model/default", self.base_url);
        let Ok(value) = self.get_json(&default_url).await else { return Vec::new(); };
        let Ok(env) = serde_json::from_value::<Envelope<types::ModelEntry>>(value) else { return Vec::new(); };
        if !env.data.enabled.unwrap_or(true) { return Vec::new(); }
        vec![OpencodeModel {
            id: env.data.id,
            provider_id: if env.data.provider_id.is_empty() { "opencode".into() } else { env.data.provider_id },
            enabled: true,
        }]
    }

    /// Yeni oturumda tek seferlik istek çalıştırır ve modelin metin yanıtını döndürür.
    ///
    /// `model`: `"providerID/modelID"`; `None` opencode'un kendi varsayılanı kullanılır.
    pub async fn chat(&self, prompt: &str, model: Option<&str>) -> Result<ChatReply, String> {
        self.chat_with_hooks(prompt, model, &PromptHooks::NONE).await
    }

    /// İlerleme/iptal geri çağrılarıyla çalışan `chat`.
    pub async fn chat_with_hooks(
        &self,
        prompt: &str,
        model: Option<&str>,
        hooks: &PromptHooks<'_>,
    ) -> Result<ChatReply, String> {
        let session_id = self.create_session(model).await?;
        self.prompt_on_session(&session_id, prompt, hooks).await
    }

    /// Var olan bir oturumda istek çalıştırır. Üretim sürerken her yoklamada
    /// `on_progress` ile kısmi metin, iptal durumunda `is_cancelled` dinlenir.
    ///
    /// Sohbet sürekliliğinde kritik: prompt gönderilmeden **önce** oturumdaki
    /// asistan mesajlarının kimlikleri toplanır. Yoklama döngüsü yalnızca bu
    /// kadar mesajdan SONRA gelen yanıtı kabul eder; aksi halde önceki turun
    /// tamamlanmış yanıtı anında "yeni yanıt" olarak döner ve sohbet her
    /// seferinde aynı cevabı verir.
    pub async fn prompt_on_session(
        &self,
        session_id: &str,
        prompt: &str,
        hooks: &PromptHooks<'_>,
    ) -> Result<ChatReply, String> {
        let baseline = self.session_baseline(session_id).await;
        self.send_prompt(session_id, prompt).await?;
        self.wait_for_reply_with(session_id, hooks, &baseline).await
    }

    /// Oturumdaki mevcut asistan mesajlarının kimliklerini ve en yeni zaman
    /// damgasını toplar (prompt göndermeden önce çağrılır).
    async fn session_baseline(&self, session_id: &str) -> SessionBaseline {
        let Ok(messages) = self.messages(session_id).await else {
            return SessionBaseline::default();
        };
        SessionBaseline::from_messages(&messages)
    }

    /// Kullanıcı iptalinde opencode tarafında üretimi durdurur.
    pub async fn abort(&self, session_id: &str) {
        if self.api_v2.load(Ordering::Relaxed) {
            let url = format!("{}/api/session/{}/interrupt", self.base_url, session_id);
            let _ = self.post_json(&url, &serde_json::json!({})).await;
            return;
        }
        let url = format!("{}/api/session/{}/abort", self.base_url, session_id);
        if self.post_json(&url, &serde_json::json!({})).await.is_err() {
            let v2_url = format!("{}/api/session/{}/interrupt", self.base_url, session_id);
            let _ = self.post_json(&v2_url, &serde_json::json!({})).await;
        }
    }

    async fn wait_for_reply_with(
        &self,
        session_id: &str,
        hooks: &PromptHooks<'_>,
        baseline: &SessionBaseline,
    ) -> Result<ChatReply, String> {
        let deadline = Instant::now() + REPLY_TIMEOUT;
        let mut last_emitted = String::new();
        loop {
            if let Some(is_cancelled) = hooks.is_cancelled {
                if is_cancelled() {
                    return Err("İstek iptal edildi.".to_string());
                }
            }

            tokio::time::sleep(POLL_INTERVAL).await;

            self.reject_pending_permissions(session_id).await;

            let messages = self.messages(session_id).await?;
            if let Some(on_progress) = hooks.on_progress {
                if let Some(partial) = partial_assistant_text(&messages, baseline) {
                    if !partial.is_empty() && partial != last_emitted {
                        last_emitted.clone_from(&partial);
                        on_progress(session_id, &partial);
                    }
                }
            }
            if let Some(reply) = latest_completed_assistant(&messages, baseline) {
                return reply;
            }

            if Instant::now() >= deadline {
                return Err(format!(
                    "opencode{} yanıt vermedi ({} saniye). Sunucunun açık olduğunu ve \
                     modelin çalıştığını kontrol edin: opencode serve --port {}",
                    self.base_url,
                    REPLY_TIMEOUT.as_secs(),
                    port_of(&self.base_url)
                ));
            }
        }
    }

    /// Sunucu durumu + son kullanılan model (TUI'de seçilen model).
    pub async fn status(&self) -> OpencodeStatus {
        match self.health().await {
            Ok(false) => OpencodeStatus {
                healthy: false,
                base_url: self.base_url.clone(),
                detail: Some("opencode sunucusu yanıt vermedi.".to_string()),
                model: None,
                agent: None,
                managed_by_app: false,
            },
            Err(e) => OpencodeStatus {
                healthy: false,
                base_url: self.base_url.clone(),
                detail: Some(e),
                model: None,
                agent: None,
                managed_by_app: false,
            },
            Ok(true) => {
                let (model, agent) = self.last_model().await;
                OpencodeStatus {
                    healthy: true,
                    base_url: self.base_url.clone(),
                    detail: None,
                    model,
                    agent,
                    managed_by_app: false,
                }
            }
        }
    }

    /// Son oturumdaki son tamamlanmış model yanıtından model bilgisini okur.
    async fn last_model(&self) -> (Option<String>, Option<String>) {
        let url = format!("{}/api/session?limit=1", self.base_url);
        let Ok(value) = self.get_json(&url).await else {
            return (None, None);
        };
        let Ok(page) = serde_json::from_value::<SessionListPage>(value) else {
            return (None, None);
        };
        let Some(session) = page.data.into_iter().next() else {
            return (None, None);
        };
        let Ok(messages) = self.messages(&session.id).await else {
            return (None, None);
        };
        let mut best: Option<(i64, Option<String>, Option<String>)> = None;
        for message in &messages {
            if message.get("type").and_then(|v| v.as_str()) != Some("assistant") {
                continue;
            }
            let created = message
                .pointer("/time/created")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            if best.as_ref().is_some_and(|(last, _, _)| created <= *last) {
                continue;
            }
            let model = message
                .pointer("/model/providerID")
                .and_then(|v| v.as_str())
                .zip(message.pointer("/model/id").and_then(|v| v.as_str()))
                .map(|(provider, id)| format!("{}/{}", provider, id))
                .or_else(|| {
                    message
                        .pointer("/model/id")
                        .and_then(|v| v.as_str())
                        .map(|id| id.to_string())
                });
            let agent = message
                .get("agent")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            best = Some((created, model, agent));
        }
        match best {
            Some((_, model, agent)) => (model, agent),
            None => (None, None),
        }
    }
}
