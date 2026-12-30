use std::collections::HashSet;
use std::time::Duration;

use crate::core::search::query_analyzer::QueryIntent;
use crate::core::search::verdict::classify_authority;
use crate::models::{Decision, DecisionSource, SearchResult};
use crate::AppState;

// Bedesten sağlayıcı imzası unified_search parametrelerini doğrudan iletir.
#[allow(clippy::too_many_arguments)]
pub(super) async fn fetch_bedesten_results(
    state: &AppState,
    query: &str,
    court_types: Option<Vec<String>>,
    daire: Option<&str>,
    year_start: Option<i32>,
    year_end: Option<i32>,
    page: u32,
    sort_by: Option<&str>,
) -> Result<(Vec<SearchResult>, bool, i64), String> {
    let bedesten = state
        .bedesten_client
        .search_documents(query, court_types, daire, year_start, year_end, page, sort_by)
        .await
        .map_err(|e| format!("Bedesten arama hatası: {}", e))?;

    let page_size = bedesten.pageSize.max(1);
    let has_more = bedesten.totalRecords > (page as i64) * (page_size as i64);
    let total_records = bedesten.totalRecords;

    let mut results = Vec::new();
    for (index, d) in bedesten.decisions.iter().enumerate() {
        let source = match d.itemType.as_ref().map(|t| t.name.as_str()) {
            Some("DANISTAYKARAR") => DecisionSource::Danistay,
            Some("YERELHUKUK") | Some("ISTINAFHUKUK") | Some("ISTINAFCEZA") => DecisionSource::Bam,
            _ => DecisionSource::Yargitay,
        };

        let karar_tarihi = d
            .kararTarihiStr
            .as_deref()
            .and_then(crate::commands::bedesten_search::parse_turkish_date);

        if !crate::commands::bedesten_search::decision_matches_year_range(
            karar_tarihi,
            year_start,
            year_end,
        ) {
            continue;
        }

        let authority = classify_authority(d.birimAdi.as_deref(), &source);
        let decision = Decision {
            id: d.documentId.parse().unwrap_or(0),
            case_id: None,
            source,
            esas_no: d.esasNo.clone(),
            karar_no: d.kararNo.clone(),
            karar_tarihi,
            daire: d.birimAdi.clone(),
            summary: None,
            ratio_decidendi: None,
            similarity_score: None,
            created_at: chrono::Utc::now(),
        };

        let global_rank = (page.saturating_sub(1)) * page_size + index as u32 + 1;
        results.push(SearchResult {
            similarity_percent: 0,
            snippet: String::new(),
            decision,
            online_source: Some("bedesten".to_string()),
            online_rank: Some(global_rank),
            authority_tier: Some(authority.as_str().to_string()),
            outcome_tag: None,
            outcome_label: None,
            outcome_quote: None,
            has_dissent: false,
            match_reasons: Vec::new(),
            hydrated: false,
        });
    }

    Ok((results, has_more, total_records))
}

/// Ana sorguyu çalıştırır; rate-limit bütçesi içinde kalmak şartıyla
/// 1. sayfada en fazla 2 ek sorgu varyantıyla aday havuzunu genişletir.
#[allow(clippy::too_many_arguments)]
pub(super) async fn fetch_bedesten_multi_variant(
    state: &AppState,
    variants: &[String],
    intent: QueryIntent,
    court_types: Option<Vec<String>>,
    daire: Option<&str>,
    year_start: Option<i32>,
    year_end: Option<i32>,
    page: u32,
    sort_by: Option<&str>,
) -> Result<(Vec<SearchResult>, bool, i64), String> {
    let primary = variants.first().map(String::as_str).unwrap_or("");
    let (mut results, has_more, total) = fetch_bedesten_results(
        state,
        primary,
        court_types.clone(),
        daire,
        year_start,
        year_end,
        page,
        sort_by,
    )
    .await?;

    if page != 1 || variants.len() <= 1 || state.hydration.is_in_cooldown() {
        return Ok((results, has_more, total));
    }
    if intent == QueryIntent::Citation && total > 0 {
        return Ok((results, has_more, total));
    }

    let mut seen: HashSet<i64> = results.iter().map(|r| r.decision.id).collect();
    for extra in variants.iter().skip(1).take(2) {
        if state.hydration.is_in_cooldown() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
        match fetch_bedesten_results(
            state,
            extra,
            court_types.clone(),
            daire,
            year_start,
            year_end,
            1,
            sort_by,
        )
        .await
        {
            Ok((extra_rows, _, _)) => {
                for mut row in extra_rows {
                    if row.decision.id > 0 && seen.insert(row.decision.id) {
                        row.match_reasons.push("Sorgu varyantı eşleşmesi".to_string());
                        results.push(row);
                    }
                }
            }
            Err(e) => {
                if e.contains("rate limit") || e.contains("429") {
                    state.hydration.trip_cooldown();
                    break;
                }
                tracing::debug!("Ek sorgu varyantı atlandı ({}): {}", extra, e);
            }
        }
    }

    Ok((results, has_more, total))
}
