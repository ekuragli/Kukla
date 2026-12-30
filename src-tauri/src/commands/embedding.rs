use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::State;

use crate::core::embedding::{Embedder, EmbeddingProfile, Snapshot};
use crate::models::EmbeddingStatus;
use crate::AppState;

const WAIT_LIMIT: Duration = Duration::from_secs(300);
const POLL_INTERVAL: Duration = Duration::from_millis(100);

fn resolve_active_profile(state: &AppState) -> EmbeddingProfile {
    let raw = state
        .db
        .read()
        .ok()
        .and_then(|db| db.get_settings().ok())
        .and_then(|s| s.embedding_profile);
    let profile = EmbeddingProfile::from_id(raw.as_deref());
    state.embedding.set_profile(profile);
    profile
}

#[tauri::command]
pub async fn prepare_embedding(state: State<'_, AppState>) -> Result<EmbeddingStatus, String> {
    crate::commands::auth_guard::require_auth(&state)?;
    resolve_active_profile(&state);
    state.embedding.reset();
    ensure_embedding(&state).await?;
    Ok(embedding_status(&state))
}

#[tauri::command]
pub async fn get_embedding_status(state: State<'_, AppState>) -> Result<EmbeddingStatus, String> {
    crate::commands::auth_guard::require_auth(&state)?;
    Ok(embedding_status(&state))
}

#[tauri::command]
pub async fn set_embedding_profile(
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<EmbeddingStatus, String> {
    crate::commands::auth_guard::require_auth(&state)?;
    let profile = EmbeddingProfile::parse_strict(&profile_id)
        .ok_or_else(|| format!("Geçersiz embedding profili: {profile_id}"))?;

    if let Ok(db) = state.db.read() {
        let mut settings = db.get_settings().unwrap_or_default();
        settings.embedding_profile = Some(profile.id().to_string());
        db.update_settings(&settings)
            .map_err(|e| format!("Embedding profili kaydedilemedi: {e}"))?;
    }

    state.embedding.set_profile(profile);
    if let Ok(vector_db) = state.vector_db.read() {
        vector_db.ensure_model(profile.id(), profile.dim());
    }
    Ok(embedding_status(&state))
}

pub fn embedding_status(state: &AppState) -> EmbeddingStatus {
    let profile = resolve_active_profile(state);
    let (name, detail) = match state.embedding.snapshot() {
        Snapshot::Ready(emb) if emb.profile() == profile => ("ready".to_string(), None),
        Snapshot::Loading => ("loading".to_string(), None),
        Snapshot::Failed(message) => ("error".to_string(), Some(message)),
        _ => {
            if Embedder::files_ready_for(profile) {
                ("not_loaded".to_string(), None)
            } else {
                ("missing".to_string(), None)
            }
        }
    };

    EmbeddingStatus {
        state: name,
        dim: profile.dim(),
        model: profile.id().to_string(),
        path: Embedder::model_dir_for(profile).display().to_string(),
        detail,
        profiles: EmbeddingProfile::all_profiles(),
    }
}

pub async fn ensure_embedding(state: &AppState) -> Result<Arc<Embedder>, String> {
    let profile = resolve_active_profile(state);
    let deadline = Instant::now() + WAIT_LIMIT;

    loop {
        match state.embedding.snapshot() {
            Snapshot::Ready(embedder) if embedder.profile() == profile => return Ok(embedder),
            Snapshot::Failed(message) => return Err(message),
            Snapshot::Idle | Snapshot::Ready(_) => {
                if state.embedding.claim_loading() {
                    break;
                }
            }
            Snapshot::Loading => {
                if Instant::now() >= deadline {
                    return Err(
                        "Embedding modeli yükleniyor ancak işlem zaman aşımına uğradı.".to_string(),
                    );
                }
                tokio::time::sleep(POLL_INTERVAL).await;
            }
        }
    }

    let result = load_embedding(profile).await;
    let outcome = match &result {
        Ok(embedder) => Ok(embedder.clone()),
        Err(message) => Err(message.clone()),
    };
    state.embedding.finish(result);
    outcome
}

pub async fn ensure_embedding_cached(state: &AppState) -> Result<Arc<Embedder>, String> {
    let profile = resolve_active_profile(state);
    if !Embedder::files_ready_for(profile) {
        return Err(
            "Embedding modeli henüz indirilmedi. Ayarlar > YZ bölümünden indirebilirsiniz."
                .to_string(),
        );
    }
    ensure_embedding(state).await
}

async fn load_embedding(profile: EmbeddingProfile) -> Result<Arc<Embedder>, String> {
    if !Embedder::files_ready_for(profile) {
        tracing::info!("Embedding modeli indiriliyor: {}", profile.id());
        Embedder::download_missing_for(profile).await?;
    }

    let dir = Embedder::model_dir_for(profile);
    let loaded = tokio::task::spawn_blocking(move || Embedder::load_for(&dir, profile))
        .await
        .map_err(|e| format!("Embedding yükleme görevi başarısız: {}", e))?;
    loaded.map(Arc::new)
}
