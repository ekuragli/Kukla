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

        // Metni henüz çekilmemiş Bedesten sonuçlarına sahte "%" atanmaz;
        // küresel sıra numarası şeffaf biçimde `online_rank` ile taşınır.
        let global_rank = (page.saturating_sub(1)) * page_size + index as u32 + 1;
        results.push(SearchResult {
            similarity_percent: 0,
            snippet: String::new(),
            decision,
            online_source: Some("bedesten".to_string()),
            online_rank: Some(global_rank),
        });
    }

    Ok((results, has_more, total_records))
}
