use tauri::State;

use crate::models::{AuditEventType, ChunkMetadata, DecisionSource, NewDecision};
use crate::AppState;

/// Çevrimiçi görüntülenen kararlardan vektör deposunda tutulacak azami karar sayısı.
/// Sınır aşıldığında en eski çevrimiçi kararlar otomatik olarak temizlenir.
const MAX_ONLINE_CACHED_DECISIONS: usize = 200;

/// Çevrimiçi dokümanların vektör indeksini temizler (`bedesten_online`).
///
/// Eski sürümlerde indekslenen parçalar esas/karar numarası taşımıyor; bu
/// kayıtlar silinmezse sohbet/RAG atıfları kimliksiz kalır. Dokümanlar
/// kullanıcı yeniden açtığında atıf kimliğiyle yeniden indekslenir.
#[tauri::command]
pub async fn clear_online_index_command(
    state: State<'_, AppState>,
) -> Result<u64, String> {
    crate::commands::auth_guard::require_auth(&state)?;
    clear_online_index(&state).await
}

/// İndekslenecek kararın atıf kimliği.
///
/// Çevrimiçi dokümanlarda (Bedesten/Yargıtay) bu bilgi arama sonucundan gelir;
/// frontend dokümanı çekerken iletir. PDF yüklemelerinde bilinmez.
#[derive(Debug, Clone, Default)]
pub struct DecisionCitation {
    pub esas_no: Option<String>,
    pub karar_no: Option<String>,
    pub daire: Option<String>,
    pub karar_tarihi: Option<chrono::NaiveDate>,
}

/// Atıf alanlarını parça metaverisine kopyalar (sohbet kaynak atıfları için).
pub fn apply_citation(meta: &mut ChunkMetadata, citation: &DecisionCitation) {
    meta.esas_no = citation.esas_no.clone();
    meta.karar_no = citation.karar_no.clone();
    meta.daire = citation.daire.clone();
    meta.karar_tarihi = citation.karar_tarihi;
}

/// Karar metnini parçalara böyüp embedding üretir ve vector store'a yazar.
///
/// Embedding modeli hazır değilse (indirilemedi/yüklenemedi) indeksleme
/// atlanır; karar kaydı yine de oluşturulur.
async fn insert_chunks_for_decision(
    state: &AppState,
    decision_id: i64,
    text: &str,
    vector_source: &str,
    citation: &DecisionCitation,
    extra_metadata: serde_json::Value,
) -> Result<u32, String> {
    let citation_prefix = crate::core::rag::chunking::format_citation_prefix(
        citation.daire.as_deref(),
        citation.esas_no.as_deref(),
        citation.karar_no.as_deref(),
    );

    let embedder = match crate::commands::embedding::ensure_embedding(state).await {
        Ok(embedder) => embedder,
        Err(error) => {
            tracing::warn!(
                "Decision {}: embedding atlandı, vektörel indeks yazılmadı: {}",
                decision_id,
                error
            );
            let fallback = crate::core::rag::chunking::chunk_text_for_tokens(
                text,
                400,
                50,
                &citation_prefix,
            );
            return Ok(fallback.len() as u32);
        }
    };

    let chunks = crate::core::rag::chunking::chunk_text_with_tokenizer(
        text,
        embedder.tokenizer(),
        embedder.profile().chunk_tokens(),
        50,
        &citation_prefix,
    );
    if chunks.is_empty() {
        return Err("İndekslenecek metin bulunamadı.".to_string());
    }

    let metadata_json = crate::utils::chunk_meta::build_metadata_json(decision_id, extra_metadata);

    let texts = chunks.clone();
    let profile_id = embedder.profile().id().to_string();
    let dim = embedder.dim();
    let vectors = tokio::task::spawn_blocking(move || embedder.embed_passages_batch(&texts))
        .await
        .map_err(|e| format!("Embedding görevi başarısız: {}", e))??;

    let vector_db = state
        .vector_db
        .read()
        .map_err(|_| "Vector store kilitli.".to_string())?;
    vector_db.ensure_model(&profile_id, dim);

    let mut batch = Vec::with_capacity(chunks.len());
    for (index, (chunk, embedding)) in chunks.iter().zip(vectors.iter()).enumerate() {
        let chunk_id = format!("decision_{}_chunk_{}", decision_id, index);
        let mut metadata = ChunkMetadata {
            id: chunk_id.clone(),
            source: vector_source.to_string(),
            esas_no: None,
            karar_no: None,
            karar_tarihi: None,
            daire: None,
            text_chunk: chunk.clone(),
            metadata_json: metadata_json.clone(),
        };
        apply_citation(&mut metadata, citation);
        batch.push((chunk_id, embedding.clone(), metadata));
    }

    let indexed = match vector_db.insert_chunks_batch(batch) {
        Ok(count) => count as u32,
        Err(error) => {
            tracing::warn!("Decision {} chunkları kaydedilemedi: {}", decision_id, error);
            0
        }
    };

    tracing::info!(
        "Decision {} indekslendi: {}/{} chunk",
        decision_id,
        indexed,
        chunks.len()
    );
    Ok(chunks.len() as u32)
}

/// Çevrimiçi dokümanların vektör indeksini temizler (`bedesten_online`).
///
/// Eski sürümlerde indekslenen parçalar esas/karar numarası taşımıyor; bu
/// kayıtlar silinmezse sohbet/RAG atıfları kimliksiz kalır. Dokümanlar
/// kullanıcı yeniden açtığında atıf kimliğiyle yeniden indekslenir.
pub async fn clear_online_index(state: &AppState) -> Result<u64, String> {
    let removed = state
        .vector_db
        .read()
        .map_err(|_| "Vector store kilitli.".to_string())?
        .delete_by_source("bedesten_online")
        .map_err(|e| format!("Çevrimiçi indeks temizlenemedi: {}", e))?;

    if let Ok(db) = state.db.read() {
        let _ = db.delete_online_cached_decisions();
        let _ = db.clear_online_cached_documents();
    }

    if removed > 0 {
        tracing::info!("Çevrimiçi arşiv indeksinden {} parça temizlendi", removed);
    }
    state.audit.log(
        AuditEventType::PersonalArchiveDelete,
        Some(&format!("online_index_purged_{}", removed)),
    );
    Ok(removed)
}

pub async fn index_user_upload(
    state: &AppState,
    text: &str,
    file_name: &str,
    index_kind: &str,
    audit_event: Option<(AuditEventType, String)>,
) -> Result<i64, String> {
    let decision_id = state.db.read().map_err(|_| "Veritabanı kilitli.")?.
        insert_decision(&NewDecision {
            case_id: None,
            source: DecisionSource::UserUploaded,
            esas_no: None,
            karar_no: None,
            karar_tarihi: None,
            daire: None,
            summary: Some(crate::utils::truncate_text(text, 300)),
            ratio_decidendi: None,
            similarity_score: None,
        }).map_err(|e| format!("Karar kaydedilemedi: {}", e))?;

    crate::commands::bedesten_search::cache_decision_for_fts(
        state,
        &format!("local:{}", decision_id),
        &DecisionSource::UserUploaded,
        Some(decision_id.to_string()),
        None,
        None,
        None,
        None,
        text,
    );

    let chunk_count = insert_chunks_for_decision(
        state,
        decision_id,
        text,
        "user_uploaded",
        &DecisionCitation::default(),
        serde_json::json!({
            "source": index_kind,
            "file_name": file_name,
        }),
    )
    .await?;

    tracing::info!(
        "User upload decision {} with {} chunks",
        decision_id,
        chunk_count
    );

    if let Some((event, details)) = audit_event {
        let _unused = state.db.read().map_err(|_| "Veritabanı kilitli.")?;
        state.audit.log(event, Some(&details));
    }

    Ok(decision_id)
}

pub async fn index_bedesten_document(
    state: &AppState,
    document_id: &str,
    text: &str,
    source_url: &str,
    source: DecisionSource,
    citation: &DecisionCitation,
) -> Result<i64, String> {
    // 1. Aynı document_id daha önce indekslendiyse tekrar indeksleme (şişmeyi önle).
    if let Ok(vector_db) = state.vector_db.read() {
        if let Some(existing_id) = vector_db.find_decision_id_by_document_id(document_id) {
            tracing::debug!(
                "Çevrimiçi karar zaten indekslenmiş (document_id={}, decision_id={}), atlanıyor",
                document_id,
                existing_id
            );
            return Ok(existing_id);
        }
    }

    // 2. Aynı esas/karar numarasıyla çevrimiçi önbellekte kayıt varsa ve vektörü mevcutsa atla.
    if let Ok(db) = state.db.read() {
        if let Ok(Some(existing_id)) = db.find_online_decision(
            &source,
            citation.esas_no.as_deref(),
            citation.karar_no.as_deref(),
            citation.daire.as_deref(),
        ) {
            let has_vectors = state
                .vector_db
                .read()
                .map(|v| v.has_decision_id(existing_id))
                .unwrap_or(false);
            if has_vectors {
                tracing::debug!(
                    "Çevrimiçi karar esas/karar ile zaten indekslenmiş (decision_id={}), atlanıyor",
                    existing_id
                );
                return Ok(existing_id);
            }
        }
    }

    let citation = citation.clone();
    let decision_id = state.db.read().map_err(|_| "Veritabanı kilitli.")?.
        insert_decision(&NewDecision {
            case_id: None,
            source,
            esas_no: citation.esas_no.clone(),
            karar_no: citation.karar_no.clone(),
            karar_tarihi: citation.karar_tarihi,
            daire: citation.daire.clone(),
            summary: Some(crate::utils::truncate_text(text, 300)),
            ratio_decidendi: None,
            similarity_score: None,
        }).map_err(|e| format!("Karar kaydedilemedi: {}", e))?;

    insert_chunks_for_decision(
        state,
        decision_id,
        text,
        "bedesten_online",
        &citation,
        serde_json::json!({
            "document_id": document_id,
            "source_url": source_url,
            "source": "bedesten_online",
        }),
    )
    .await?;

    // 3. Çevrimiçi önbellek sınırını (MAX_ONLINE_CACHED_DECISIONS) aşan en eski kararları temizle.
    if let Ok(vector_db) = state.vector_db.read() {
        let evicted_ids = vector_db
            .prune_source_to_max_decisions("bedesten_online", MAX_ONLINE_CACHED_DECISIONS);
        if !evicted_ids.is_empty() {
            if let Ok(db) = state.db.read() {
                for old_id in &evicted_ids {
                    let _ = db.delete_decision(*old_id);
                }
            }
            tracing::info!(
                "Çevrimiçi indeks kotası ({}): {} eski karar temizlendi",
                MAX_ONLINE_CACHED_DECISIONS,
                evicted_ids.len()
            );
        }
    }

    Ok(decision_id)
}