mod providers;

use tauri::State;

use crate::core::rag::hybrid::{rerank_hits, score_to_percent, tr_lowercase};
use crate::core::rag::vector_search::Filters;
use crate::models::{Decision, DecisionSource, SearchResult, UnifiedSearchOutput};
use crate::AppState;

use providers::fetch_bedesten_results;

const LOCAL_CANDIDATES: u32 = 40;
const FINAL_LIMIT: usize = 30;
const MIN_QUERY_CHARS: usize = 3;

// Tauri IPC komut imzası frontend çağrısıyla eşleşir.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn search_unified(
    state: State<'_, AppState>,
    query: String,
    court_types: Option<Vec<String>>,
    daire: Option<String>,
    year_start: Option<i32>,
    year_end: Option<i32>,
    source_filter: Option<String>,
    page: Option<u32>,
    sort_by: Option<String>,
) -> Result<UnifiedSearchOutput, String> {
    let page = page.unwrap_or(1).max(1);
    crate::commands::auth_guard::require_auth(&state)?;
    state.audit.log_search(&query);

    let sanitized = crate::utils::sanitize_query(&query);
    if sanitized.is_empty() {
        return Err(
            "Sorgu boş olamaz. Lütfen dava özetinizi, kanun maddesini veya künyeyi girin."
                .to_string(),
        );
    }

    if sanitized.chars().count() < MIN_QUERY_CHARS {
        return Err("Sorgu en az 3 karakter olmalıdır. Örn: 'TBK 138', 'nafaka'".to_string());
    }

    let courts = court_types.unwrap_or_else(|| {
        vec![
            "YARGITAYKARARI".to_string(),
            "DANISTAYKARAR".to_string(),
            "ISTINAFHUKUK".to_string(),
            "YERELHUKUK".to_string(),
            "KYB".to_string(),
        ]
    });

    let mut merged: Vec<SearchResult> = Vec::new();
    let mut has_more = false;
    let mut total_online: i64 = 0;

    // Yerel vektörel + anahtar kelime arama yalnız 1. sayfada çalışır (Sayfa 2+'da tekrarlanmaz).
    let use_local_semantic = if page == 1 && source_filter.as_deref() != Some("online") {
        let local = local_semantic_results(
            &state,
            &sanitized,
            LOCAL_CANDIDATES,
            daire.as_deref(),
            year_start,
            year_end,
        )
        .await;
        let found = !local.is_empty();
        merged.extend(local);
        found
    } else {
        false
    };

    if !courts.is_empty() && source_filter.as_deref() != Some("local") {
        match fetch_bedesten_results(
            &state,
            &sanitized,
            Some(courts),
            daire.as_deref(),
            year_start,
            year_end,
            page,
            sort_by.as_deref(),
        )
        .await
        {
            Ok((mut online, more, total)) => {
                merged.append(&mut online);
                has_more = has_more || more;
                total_online = total;
            }
            Err(e) => {
                tracing::error!("Bedesten araması başarısız: {}", e);
                if merged.is_empty() {
                    return Err(e);
                }
            }
        }
    }

    apply_source_filter(&mut merged, source_filter.as_deref());
    dedupe_results(&mut merged);
    apply_sort(&mut merged, sort_by.as_deref());

    if merged.len() > FINAL_LIMIT {
        has_more = true;
        merged.truncate(FINAL_LIMIT);
    }

    if page == 1 {
        if let Ok(db) = state.db.read() {
            let _ = db.insert_search_history(None, &sanitized, merged.len() as i32);
        }
    }

    let search_mode = if use_local_semantic {
        "hybrid_semantic"
    } else {
        "online_keyword"
    }
    .to_string();

    Ok(UnifiedSearchOutput {
        results: merged,
        page,
        has_more,
        search_mode,
        total_online,
    })
}

/// Sorguyu yerel model ile gömüp filtreli vector store üzerinde arar, `rerank_hits`
/// uygular ve tek bir uzun kararın aday havuzunu doldurmasını engeller.
async fn local_semantic_results(
    state: &AppState,
    query: &str,
    top_k: u32,
    daire: Option<&str>,
    year_start: Option<i32>,
    year_end: Option<i32>,
) -> Vec<SearchResult> {
    let embedder = match crate::commands::embedding::ensure_embedding_cached(state).await {
        Ok(embedder) => embedder,
        Err(error) => {
            tracing::debug!("Yerel semantic arama atlandı: {}", error);
            return Vec::new();
        }
    };

    let query_text = query.to_string();
    let vector = match tokio::task::spawn_blocking(move || embedder.embed(&query_text)).await {
        Ok(Ok(vector)) => vector,
        Ok(Err(error)) => {
            tracing::warn!("Sorgu embedding'i üretilemedi: {}", error);
            return Vec::new();
        }
        Err(error) => {
            tracing::warn!("Sorgu embedding görevi başarısız: {}", error);
            return Vec::new();
        }
    };

    let filters = Filters {
        source: None,
        daire: daire.map(|d| d.to_string()),
        year: year_start,
        year_end,
    };

    let hits = match state
        .vector_db
        .read()
        .map_err(|_| "Vector store kilitli.".to_string())
    {
        Ok(db) => db.search(&vector, top_k, Some(&filters)).unwrap_or_default(),
        Err(error) => {
            tracing::warn!("{}", error);
            return Vec::new();
        }
    };

    if hits.is_empty() {
        return Vec::new();
    }

    let reranked = rerank_hits(hits, query);
    let db = match state.db.read() {
        Ok(db) => db,
        Err(_) => return Vec::new(),
    };

    let mut seen_decisions = std::collections::HashSet::new();
    let mut out = Vec::new();
    for hit in reranked {
        let decision_id = crate::utils::chunk_meta::decision_id_from_chunk(&hit.metadata).unwrap_or(0);
        if decision_id > 0 && !seen_decisions.insert(decision_id) {
            continue;
        }
        if let Some(item) = hit_to_search_result(&db, hit) {
            out.push(item);
        }
    }
    out
}

fn hit_to_search_result(
    db: &crate::db::sqlite::MetadataDb,
    hit: crate::core::rag::vector_search::SearchHit,
) -> Option<SearchResult> {
    let meta = hit.metadata;
    let decision_id = crate::utils::chunk_meta::decision_id_from_chunk(&meta).unwrap_or(0);

    let decision = match db.get_decision(decision_id).ok().flatten() {
        Some(mut decision) => {
            decision.similarity_score = Some(hit.score);
            decision
        }
        None => Decision {
            id: decision_id,
            case_id: None,
            source: if meta.source == "user_uploaded" {
                DecisionSource::UserUploaded
            } else {
                DecisionSource::Yargitay
            },
            esas_no: meta.esas_no.clone(),
            karar_no: meta.karar_no.clone(),
            karar_tarihi: meta.karar_tarihi,
            daire: meta.daire.clone(),
            summary: Some(crate::utils::truncate_text(&meta.text_chunk, 300)),
            ratio_decidendi: None,
            similarity_score: Some(hit.score),
            created_at: chrono::Utc::now(),
        },
    };

    Some(SearchResult {
        similarity_percent: score_to_percent(hit.score),
        snippet: meta.text_chunk.clone(),
        decision,
        online_source: None,
        online_rank: None,
    })
}

fn online_priority(result: &SearchResult) -> u8 {
    match result.online_source.as_deref() {
        Some("yargitay") => 2,
        Some("bedesten") => 1,
        _ => 0,
    }
}

fn apply_sort(results: &mut [SearchResult], sort_by: Option<&str>) {
    match sort_by {
        Some("date_desc") => results.sort_by_key(|b| std::cmp::Reverse(b.decision.karar_tarihi)),
        Some("date_asc") => results.sort_by(|a, b| match (a.decision.karar_tarihi, b.decision.karar_tarihi) {
            (Some(da), Some(db)) => da.cmp(&db),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        }),
        _ => results.sort_by(|a, b| {
            online_priority(b)
                .cmp(&online_priority(a))
                .then_with(|| match (a.online_rank, b.online_rank) {
                    (Some(ra), Some(rb)) => ra.cmp(&rb),
                    _ => b.similarity_percent.cmp(&a.similarity_percent),
                })
        }),
    }
}

/// Yalnızca çevrimiçi veya yalnızca yerel sonuçları filtreler.
pub fn apply_source_filter(results: &mut Vec<SearchResult>, source_filter: Option<&str>) {
    match source_filter {
        Some("online") => results.retain(|r| r.online_source.is_some()),
        Some("local") => results.retain(|r| r.online_source.is_none()),
        _ => {}
    }
}

fn canonical_ref_key(result: &SearchResult) -> Option<String> {
    let esas = result.decision.esas_no.as_deref().unwrap_or("").trim();
    let karar = result.decision.karar_no.as_deref().unwrap_or("").trim();
    let daire = result.decision.daire.as_deref().unwrap_or("").trim();
    if esas.is_empty() && karar.is_empty() {
        return None;
    }
    Some(format!(
        "{}|{}|{}",
        tr_lowercase(daire),
        tr_lowercase(esas),
        tr_lowercase(karar)
    ))
}

/// Tekrarlayan kararları hem kaynak-içi kimlikle hem kanonik künye anahtarıyla
/// (`daire|esas|karar`) ayıklar; yerel önbellekteki `snippet` çevrimiçi karta taşınır.
pub fn dedupe_results(results: &mut Vec<SearchResult>) {
    results.sort_by(|a, b| {
        online_priority(b)
            .cmp(&online_priority(a))
            .then_with(|| match (a.online_rank, b.online_rank) {
                (Some(ra), Some(rb)) => ra.cmp(&rb),
                _ => b.similarity_percent.cmp(&a.similarity_percent),
            })
    });

    let mut seen_ids: std::collections::HashSet<(u8, i64)> = std::collections::HashSet::new();
    let mut ref_to_idx: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut kept: Vec<SearchResult> = Vec::with_capacity(results.len());

    for item in results.drain(..) {
        let prio = online_priority(&item);
        if item.decision.id > 0 && seen_ids.contains(&(prio, item.decision.id)) {
            continue;
        }
        if let Some(key) = canonical_ref_key(&item) {
            if let Some(&idx) = ref_to_idx.get(&key) {
                if kept[idx].snippet.is_empty() && !item.snippet.is_empty() {
                    kept[idx].snippet = item.snippet;
                }
                if kept[idx].similarity_percent == 0 && item.similarity_percent > 0 {
                    kept[idx].similarity_percent = item.similarity_percent;
                }
                continue;
            }
            ref_to_idx.insert(key, kept.len());
        }
        if item.decision.id > 0 {
            seen_ids.insert((prio, item.decision.id));
        }
        kept.push(item);
    }

    *results = kept;
}
