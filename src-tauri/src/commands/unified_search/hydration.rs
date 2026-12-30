use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{Emitter, Manager};
use tokio::sync::Semaphore;

use crate::core::rag::hybrid::{keyword_overlap_score, score_to_percent, tokenize, tr_lowercase};
use crate::core::search::verdict::{classify_authority, extract_verdict};
use crate::models::DecisionSource;
use crate::AppState;

const MAX_CONCURRENT_HYDRATION: usize = 2;
const HYDRATION_JITTER_MS: u64 = 220;
const RATE_LIMIT_COOLDOWN_SECS: u64 = 60;
const MAX_HYDRATE_CARDS: usize = 10;

pub struct HydrationManager {
    semaphore: Arc<Semaphore>,
    cooldown_until: Arc<Mutex<Option<Instant>>>,
    active_search_id: Arc<Mutex<String>>,
}

impl Default for HydrationManager {
    fn default() -> Self {
        Self::new()
    }
}

impl HydrationManager {
    pub fn new() -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_HYDRATION)),
            cooldown_until: Arc::new(Mutex::new(None)),
            active_search_id: Arc::new(Mutex::new(String::new())),
        }
    }

    pub fn set_active_search(&self, id: &str) {
        if let Ok(mut active) = self.active_search_id.lock() {
            *active = id.to_string();
        }
    }

    pub fn is_active(&self, id: &str) -> bool {
        self.active_search_id
            .lock()
            .map(|a| a.as_str() == id)
            .unwrap_or(false)
    }

    pub fn is_in_cooldown(&self) -> bool {
        self.cooldown_until
            .lock()
            .ok()
            .and_then(|opt| *opt)
            .is_some_and(|until| Instant::now() < until)
    }

    pub fn trip_cooldown(&self) {
        if let Ok(mut opt) = self.cooldown_until.lock() {
            *opt = Some(Instant::now() + Duration::from_secs(RATE_LIMIT_COOLDOWN_SECS));
        }
        tracing::warn!(
            "Bedesten rate-limit algılandı; arka plan metin doğrulama {} sn duraklatıldı.",
            RATE_LIMIT_COOLDOWN_SECS
        );
    }
}

#[derive(Debug, Clone)]
pub struct HydrationTarget {
    pub decision_id: i64,
    pub source: DecisionSource,
    pub esas_no: Option<String>,
    pub karar_no: Option<String>,
    pub daire: Option<String>,
    pub karar_tarihi: Option<chrono::NaiveDate>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CardHydratedEvent {
    pub search_id: String,
    pub decision_id: i64,
    pub snippet: String,
    pub similarity_percent: u8,
    pub authority_tier: String,
    pub outcome_tag: String,
    pub outcome_label: String,
    pub outcome_quote: Option<String>,
    pub has_dissent: bool,
    pub match_reasons: Vec<String>,
}

/// Sorgu terimlerinin geçtiği ilk bölgeden `[[...]]` vurgulu özet üretir.
pub fn build_query_biased_snippet(text: &str, query: &str, max_chars: usize) -> String {
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() {
        return String::new();
    }
    let tokens: Vec<String> = tokenize(query)
        .into_iter()
        .filter(|t| t.chars().count() >= 3)
        .collect();
    let lower = tr_lowercase(&clean);
    let mut best_pos: Option<usize> = None;
    for tok in &tokens {
        if let Some(p) = lower.find(tok.as_str()) {
            best_pos = Some(best_pos.map_or(p, |cur| cur.min(p)));
        }
    }
    let chars: Vec<(usize, char)> = clean.char_indices().collect();
    let start_char = match best_pos {
        Some(pos_lower) => {
            let approx = (pos_lower * chars.len()) / lower.len().max(1);
            approx.saturating_sub(60)
        }
        None => 0,
    };
    let end_char = (start_char + max_chars).min(chars.len());
    let start_byte = chars.get(start_char).map(|(b, _)| *b).unwrap_or(0);
    let end_byte = chars.get(end_char).map(|(b, _)| *b).unwrap_or(clean.len());
    let window = &clean[start_byte..end_byte];
    let highlighted = highlight_tokens(window, &tokens);
    let prefix = if start_char > 0 { "… " } else { "" };
    let suffix = if end_char < chars.len() { " …" } else { "" };
    format!("{prefix}{highlighted}{suffix}")
}

fn highlight_tokens(window: &str, tokens: &[String]) -> String {
    if tokens.is_empty() {
        return window.to_string();
    }
    window
        .split_whitespace()
        .map(|word| {
            let norm = tr_lowercase(word.trim_matches(|c: char| !c.is_alphanumeric()));
            let matched = tokens.iter().any(|t| norm == *t || (t.chars().count() >= 5 && norm.starts_with(t)));
            if matched {
                format!("[[{word}]]")
            } else {
                word.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn spawn_background_hydration(
    app_handle: tauri::AppHandle,
    search_id: String,
    query: String,
    targets: Vec<HydrationTarget>,
) {
    let selected: Vec<HydrationTarget> = targets.into_iter().take(MAX_HYDRATE_CARDS).collect();
    if selected.is_empty() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let state = app_handle.state::<AppState>();
        if state.hydration.is_in_cooldown() {
            return;
        }
        let semaphore = state.hydration.semaphore.clone();
        for target in selected {
            if !state.hydration.is_active(&search_id) || state.hydration.is_in_cooldown() {
                break;
            }
            let Ok(_permit) = semaphore.acquire().await else {
                break;
            };
            tokio::time::sleep(Duration::from_millis(HYDRATION_JITTER_MS)).await;
            if !state.hydration.is_active(&search_id) || state.hydration.is_in_cooldown() {
                break;
            }
            let doc_id_str = target.decision_id.to_string();
            match state.bedesten_client.get_document_markdown(&doc_id_str).await {
                Ok(doc) => {
                    let text = doc.markdownContent;
                    let cache_key = format!("bedesten:{doc_id_str}");
                    crate::commands::bedesten_search::cache_decision_for_fts(
                        &state,
                        &cache_key,
                        &target.source,
                        Some(doc_id_str),
                        target.daire.clone(),
                        target.esas_no.clone(),
                        target.karar_no.clone(),
                        target.karar_tarihi,
                        &text,
                    );
                    let authority = classify_authority(target.daire.as_deref(), &target.source);
                    let verdict = extract_verdict(&text, authority);
                    let kw = keyword_overlap_score(&query, &text);
                    let similarity_percent = score_to_percent(kw);
                    let snippet = build_query_biased_snippet(&text, &query, 280);
                    let mut reasons = vec!["Metin doğrulandı".to_string()];
                    if matches!(authority, crate::core::search::verdict::AuthorityTier::Ibk | crate::core::search::verdict::AuthorityTier::GenelKurul) {
                        reasons.push(authority.label().to_string());
                    }
                    let event = CardHydratedEvent {
                        search_id: search_id.clone(),
                        decision_id: target.decision_id,
                        snippet,
                        similarity_percent,
                        authority_tier: authority.as_str().to_string(),
                        outcome_tag: verdict.outcome_tag,
                        outcome_label: verdict.outcome_label,
                        outcome_quote: verdict.evidence_quote,
                        has_dissent: verdict.has_dissent,
                        match_reasons: reasons,
                    };
                    let _ = app_handle.emit("search://card-hydrated", event);
                }
                Err(e) => {
                    let msg = e.to_string();
                    if msg.contains("rate limit") || msg.contains("429") {
                        state.hydration.trip_cooldown();
                        break;
                    }
                    tracing::debug!("Karar {} arka plan doğrulaması atlandı: {}", target.decision_id, msg);
                }
            }
        }
    });
}
