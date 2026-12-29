use crate::core::rag::hybrid::{self, bedesten_rank_score, score_to_percent};
use crate::models::{Decision, DecisionSource, SearchResult};
use crate::AppState;

pub(super) async fn fetch_bedesten_results(
    state: &AppState,
    query: &str,
    court_types: Option<Vec<String>>,
    daire: Option<&str>,
    year_start: Option<i32>,
    year_end: Option<i32>,
    page: u32,
) -> Result<(Vec<SearchResult>, bool), String> {
    let bedesten = state
        .bedesten_client
        .search_documents(query, court_types, daire, year_start, year_end, page)
        .await
        .map_err(|e| format!("Bedesten arama hatası: {}", e))?;

    let has_more = bedesten.totalRecords > page as i64 * 10;

    let mut results = Vec::new();
    for (index, d) in bedesten.decisions.iter().enumerate() {
        let source = match d.itemType.as_ref().map(|t| t.name.as_str()) {
            Some("DANISTAYKARAR") => DecisionSource::Danistay,
            Some("YERELHUKUK") | Some("ISTINAFHUKUK") => DecisionSource::Bam,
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

        let rank_score = bedesten_rank_score(index);
        let metadata_boost = hybrid::keyword_score_for_fields(
            query,
            d.esasNo.as_deref(),
            d.kararNo.as_deref(),
            d.birimAdi.as_deref(),
            "",
        );
        let score = hybrid::hybrid_score(rank_score, metadata_boost);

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
            similarity_score: Some(score),
            created_at: chrono::Utc::now(),
        };

        results.push(SearchResult {
            similarity_percent: score_to_percent(score),
            snippet: String::new(),
            decision,
            online_source: Some("bedesten".to_string()),
        });
    }

    Ok((results, has_more))
}
