pub mod hydration;
mod providers;
mod ranking;

use tauri::State;

use crate::core::rag::hybrid::{keyword_overlap_score, rerank_hits, score_to_percent};
use crate::core::rag::vector_search::Filters;
use crate::core::search::query_analyzer::{
    analyze_query, rebuild_variants_from_chips, QueryIntent, QueryPlan,
};
use crate::core::search::verdict::classify_authority;
use crate::models::{Decision, DecisionSource, SearchResult, UnifiedSearchOutput};
use crate::AppState;

use hydration::{build_query_biased_snippet, spawn_background_hydration, HydrationTarget};
use providers::fetch_bedesten_multi_variant;
use ranking::{apply_sort, canonical_ref_key, matches_exact_citation};
pub use ranking::{apply_source_filter, dedupe_results};

const LOCAL_CANDIDATES: u32 = 40;
const FINAL_LIMIT: usize = 30;
const MIN_QUERY_CHARS: usize = 3;

#[tauri::command]
pub fn analyze_search_query(
    state: State<'_, AppState>,
    query: String,
) -> Result<QueryPlan, String> {
    crate::commands::auth_guard::require_auth(&state)?;
    let sanitized = crate::utils::sanitize_query(&query);
    if sanitized.is_empty() {
        return Err("Sorgu boş olamaz.".to_string());
    }
    Ok(analyze_query(&sanitized))
}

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
    custom_chips: Option<Vec<String>>,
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

    let search_id = uuid::Uuid::new_v4().to_string();
    if page == 1 {
        state.hydration.set_active_search(&search_id);
    }

    let mut plan = analyze_query(&sanitized);
    if let Some(chips) = custom_chips {
        let non_empty: Vec<String> = chips
            .into_iter()
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
            .collect();
        if !non_empty.is_empty() {
            plan.bedesten_variants = rebuild_variants_from_chips(&plan, &non_empty);
            plan.chips = non_empty;
        }
    }

    let effective_daire = daire.as_deref().or_else(|| {
        if plan.intent == QueryIntent::Citation {
            plan.extracted_daire.as_deref()
        } else {
            None
        }
    });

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

    let use_local = if page == 1 && source_filter.as_deref() != Some("online") {
        let fts = local_fts_results(&state, &sanitized, effective_daire, year_start, year_end);
        let semantic = local_semantic_results(
            &state,
            &sanitized,
            LOCAL_CANDIDATES,
            effective_daire,
            year_start,
            year_end,
        )
        .await;
        let found = !fts.is_empty() || !semantic.is_empty();
        merged.extend(fts);
        merged.extend(semantic);
        found
    } else {
        false
    };

    if !courts.is_empty() && source_filter.as_deref() != Some("local") {
        match fetch_bedesten_multi_variant(
            &state,
            &plan.bedesten_variants,
            plan.intent,
            Some(courts),
            effective_daire,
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

    enrich_from_cache(&state, &mut merged, &sanitized, &plan);
    apply_source_filter(&mut merged, source_filter.as_deref());
    dedupe_results(&mut merged);
    apply_sort(&mut merged, sort_by.as_deref(), &plan);

    if merged.len() > FINAL_LIMIT {
        has_more = true;
        merged.truncate(FINAL_LIMIT);
    }

    if page == 1 {
        if let Ok(db) = state.db.read() {
            let _ = db.insert_search_history(None, &sanitized, merged.len() as i32);
        }
        let app_handle = state.app_handle.lock().ok().and_then(|h| h.clone());
        if let Some(handle) = app_handle {
            let targets: Vec<HydrationTarget> = merged
                .iter()
                .filter(|r| {
                    r.online_source.as_deref() == Some("bedesten")
                        && !r.hydrated
                        && r.decision.id > 0
                })
                .take(10)
                .map(|r| HydrationTarget {
                    decision_id: r.decision.id,
                    source: r.decision.source.clone(),
                    esas_no: r.decision.esas_no.clone(),
                    karar_no: r.decision.karar_no.clone(),
                    daire: r.decision.daire.clone(),
                    karar_tarihi: r.decision.karar_tarihi,
                })
                .collect();
            spawn_background_hydration(handle, search_id.clone(), sanitized.clone(), targets);
        }
    }

    let search_mode = if use_local {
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
        query_plan: Some(plan),
        search_id,
    })
}

fn local_fts_results(
    state: &AppState,
    query: &str,
    daire: Option<&str>,
    year_start: Option<i32>,
    year_end: Option<i32>,
) -> Vec<SearchResult> {
    let Ok(db) = state.db.read() else {
        return Vec::new();
    };
    let Ok(hits) = db.search_fts(query, daire, year_start, year_end, 25) else {
        return Vec::new();
    };
    hits.into_iter()
        .map(|h| {
            let id = h
                .meta
                .external_id
                .as_deref()
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);
            let decision = Decision {
                id,
                case_id: None,
                source: h.meta.source,
                esas_no: h.meta.esas_no,
                karar_no: h.meta.karar_no,
                karar_tarihi: h.meta.karar_tarihi,
                daire: h.meta.daire,
                summary: None,
                ratio_decidendi: None,
                similarity_score: Some(h.score),
                created_at: chrono::Utc::now(),
            };
            let online_source = h
                .meta
                .doc_key
                .starts_with("bedesten:")
                .then(|| "bedesten".to_string());
            SearchResult {
                similarity_percent: score_to_percent(h.score),
                snippet: h.snippet,
                decision,
                online_source,
                online_rank: None,
                authority_tier: Some(h.meta.authority_tier),
                outcome_tag: Some(h.meta.outcome_tag),
                outcome_label: Some(h.meta.outcome_label),
                outcome_quote: h.meta.outcome_quote,
                has_dissent: h.meta.has_dissent,
                match_reasons: vec!["Tam metin (FTS5)".to_string()],
                hydrated: true,
            }
        })
        .collect()
}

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
        Err(_) => return Vec::new(),
    };
    let expected_model = embedder.profile().id().to_string();
    let query_text = query.to_string();
    let vector = match tokio::task::spawn_blocking(move || embedder.embed_query(&query_text)).await {
        Ok(Ok(v)) => v,
        _ => return Vec::new(),
    };
    let filters = Filters {
        source: None,
        daire: daire.map(|d| d.to_string()),
        year: year_start,
        year_end,
    };
    let hits = state
        .vector_db
        .read()
        .ok()
        .filter(|db| db.model_id() == expected_model)
        .and_then(|db| db.search(&vector, top_k, Some(&filters)).ok())
        .unwrap_or_default();
    if hits.is_empty() {
        return Vec::new();
    }
    let reranked = rerank_hits(hits, query);
    let Ok(db) = state.db.read() else {
        return Vec::new();
    };
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for hit in reranked {
        let decision_id =
            crate::utils::chunk_meta::decision_id_from_chunk(&hit.metadata).unwrap_or(0);
        if decision_id > 0 && !seen.insert(decision_id) {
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
        Some(mut d) => {
            d.similarity_score = Some(hit.score);
            d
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
    let authority = classify_authority(decision.daire.as_deref(), &decision.source);
    Some(SearchResult {
        similarity_percent: score_to_percent(hit.score),
        snippet: meta.text_chunk,
        decision,
        online_source: None,
        online_rank: None,
        authority_tier: Some(authority.as_str().to_string()),
        outcome_tag: None,
        outcome_label: None,
        outcome_quote: None,
        has_dissent: false,
        match_reasons: vec!["Anlamsal benzerlik".to_string()],
        hydrated: true,
    })
}

fn enrich_from_cache(
    state: &AppState,
    results: &mut [SearchResult],
    query: &str,
    plan: &QueryPlan,
) {
    let Ok(db) = state.db.read() else {
        return;
    };
    for r in results.iter_mut() {
        let authority = classify_authority(r.decision.daire.as_deref(), &r.decision.source);
        if r.authority_tier.is_none() {
            r.authority_tier = Some(authority.as_str().to_string());
        }
        if matches_exact_citation(r, plan) && !r.match_reasons.iter().any(|x| x == "Tam künye") {
            r.match_reasons.push("Tam künye".to_string());
        }
        if !r.hydrated {
            let doc_key = (r.online_source.as_deref() == Some("bedesten") && r.decision.id > 0)
                .then(|| format!("bedesten:{}", r.decision.id));
            let ckey = canonical_ref_key(r);
            if let Ok(Some(meta)) = db.get_cached_meta(doc_key.as_deref(), ckey.as_deref()) {
                r.hydrated = true;
                r.authority_tier = Some(meta.authority_tier);
                r.outcome_tag = Some(meta.outcome_tag);
                r.outcome_label = Some(meta.outcome_label);
                r.outcome_quote = meta.outcome_quote;
                r.has_dissent = meta.has_dissent;
                if r.snippet.is_empty() {
                    if let Ok(Some((_m, text))) = db.get_cached_document(&meta.doc_key) {
                        r.snippet = build_query_biased_snippet(&text, query, 280);
                        if r.similarity_percent == 0 {
                            r.similarity_percent =
                                score_to_percent(keyword_overlap_score(query, &text));
                        }
                    }
                }
                if !r.match_reasons.iter().any(|x| x == "Önbellek doğrulandı") {
                    r.match_reasons.push("Önbellek doğrulandı".to_string());
                }
            }
        }
    }
}
