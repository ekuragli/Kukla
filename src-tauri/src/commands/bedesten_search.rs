use chrono::Datelike;
use tauri::State;
use crate::AppState;
use crate::models::SearchResult;
use crate::models::Decision;
use crate::models::DecisionSource;


#[tauri::command]
pub async fn search_bedesten(
    state: State<'_, AppState>,
    query: String,
    court_types: Option<Vec<String>>,
    daire: Option<String>,
    year_start: Option<i32>,
    year_end: Option<i32>,
) -> Result<Vec<SearchResult>, String> {
    crate::commands::auth_guard::require_auth(&state)?;
    state.audit.log_search(&format!("bedesten:{}", query));

    let sanitized = crate::utils::sanitize_query(&query);
    if sanitized.is_empty() {
        return Err("Sorgu boş olamaz.".to_string());
    }

    let results = state
        .bedesten_client
        .search_documents(
            &sanitized,
            court_types,
            daire.as_deref(),
            year_start,
            year_end,
            1,
            None,
        )
        .await
        .map_err(|e| format!("Bedesten arama hatası: {}", e))?;

    if results.decisions.is_empty() {
        return Err("Bedesten'de sonuç bulunamadı.".to_string());
    }

    let mut search_results = Vec::new();
    for (index, d) in results.decisions.iter().enumerate() {
        let source = match d.itemType.as_ref().map(|t| t.name.as_str()) {
            Some("DANISTAYKARAR") => DecisionSource::Danistay,
            Some("YERELHUKUK") | Some("ISTINAFHUKUK") | Some("ISTINAFCEZA") => DecisionSource::Bam,
            _ => DecisionSource::Yargitay,
        };

        let karar_tarihi = d
            .kararTarihiStr
            .as_deref()
            .and_then(parse_turkish_date);

        let doc_id: i64 = d.documentId.parse().unwrap_or(0);

        let decision = Decision {
            id: doc_id,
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

        search_results.push(SearchResult {
            similarity_percent: 0,
            snippet: String::new(),
            decision,
            online_source: Some("bedesten".to_string()),
            online_rank: Some(index as u32 + 1),
            authority_tier: None,
            outcome_tag: None,
            outcome_label: None,
            outcome_quote: None,
            has_dissent: false,
            match_reasons: Vec::new(),
            hydrated: false,
        });
    }

    Ok(search_results)
}

#[tauri::command]
pub async fn get_bedesten_document(
    state: State<'_, AppState>,
    document_id: String,
    source: Option<String>,
    esas_no: Option<String>,
    karar_no: Option<String>,
    daire: Option<String>,
    karar_tarihi: Option<String>,
) -> Result<crate::models::LlmResponse, String> {
    crate::commands::auth_guard::require_auth(&state)?;
    let cache_key = format!("bedesten:{}", document_id);
    if let Ok(db) = state.db.read() {
        if let Ok(Some((_meta, cached_text))) = db.get_cached_document(&cache_key) {
            return Ok(crate::models::LlmResponse {
                summary: cached_text,
                ratio_decidendi: String::new(),
                source_citation: format!("https://mevzuat.adalet.gov.tr/ictihat/{}", document_id),
                hallucination_score: 0.0,
            });
        }
    }

    let doc = state
        .bedesten_client
        .get_document_markdown(&document_id)
        .await
        .map_err(|e| format!("Döküman alınamadı: {}", e))?;

    let text = doc.markdownContent;

    let resolved_source = source
        .as_deref()
        .and_then(|s| s.parse::<DecisionSource>().ok())
        .unwrap_or(DecisionSource::Yargitay);

    // Atıf kimliği arama sonucundan (frontend) gelir; indekslenen parçalara
    // yazılır ki sohbet/RAG kaynakları doğru esas/karar numarasıyla gösterilsin.
    let parsed_date = karar_tarihi.as_deref().and_then(parse_any_date);
    let citation = crate::commands::decision_index::DecisionCitation {
        esas_no: esas_no.clone(),
        karar_no: karar_no.clone(),
        daire: daire.clone(),
        karar_tarihi: parsed_date,
    };

    cache_decision_for_fts(
        &state,
        &cache_key,
        &resolved_source,
        Some(document_id.clone()),
        daire,
        esas_no,
        karar_no,
        parsed_date,
        &text,
    );

    let _ = crate::commands::decision_index::index_bedesten_document(
        &state,
        &document_id,
        &text,
        &doc.sourceUrl,
        resolved_source,
        &citation,
    )
    .await;

    Ok(crate::models::LlmResponse {
        summary: text,
        ratio_decidendi: String::new(),
        source_citation: doc.sourceUrl,
        hallucination_score: 0.0,
    })
}

pub fn parse_turkish_date(s: &str) -> Option<chrono::NaiveDate> {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() == 3 {
        let day: u32 = parts[0].parse().ok()?;
        let month: u32 = parts[1].parse().ok()?;
        let year: i32 = parts.get(2).and_then(|y| y.parse().ok())?;
        chrono::NaiveDate::from_ymd_opt(year, month, day)
    } else {
        None
    }
}

/// Frontend'den gelen tarihi hem `GG.AA.YYYY` hem `YYYY-MM-DD` olarak kabul eder.
pub fn parse_any_date(s: &str) -> Option<chrono::NaiveDate> {
    let trimmed = s.trim();
    if let Some(date) = parse_turkish_date(trimmed) {
        return Some(date);
    }
    chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").ok()
}

pub fn decision_matches_year_range(
    date: Option<chrono::NaiveDate>,
    year_start: Option<i32>,
    year_end: Option<i32>,
) -> bool {
    if year_start.is_none() && year_end.is_none() {
        return true;
    }
    let Some(date) = date else {
        return false;
    };
    let year = date.year();
    if let Some(start) = year_start {
        if year < start {
            return false;
        }
    }
    if let Some(end) = year_end {
        if year > end {
            return false;
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
pub fn cache_decision_for_fts(
    state: &AppState,
    doc_key: &str,
    source: &DecisionSource,
    external_id: Option<String>,
    daire: Option<String>,
    esas_no: Option<String>,
    karar_no: Option<String>,
    karar_tarihi: Option<chrono::NaiveDate>,
    full_text: &str,
) {
    let authority = crate::core::search::verdict::classify_authority(daire.as_deref(), source);
    let verdict = crate::core::search::verdict::extract_verdict(full_text, authority);
    let statutes: Vec<String> = crate::core::search::query_analyzer::analyze_query(
        &crate::utils::truncate_text(full_text, 4000),
    )
    .statutes
    .into_iter()
    .map(|s| match s.article {
        Some(a) => format!("{} {}", s.code, a),
        None => s.code,
    })
    .collect();
    let canonical_key = match (daire.as_deref(), esas_no.as_deref(), karar_no.as_deref()) {
        (d, e, k) if e.is_some() || k.is_some() => Some(format!(
            "{}|{}|{}",
            crate::core::rag::hybrid::tr_lowercase(d.unwrap_or("")),
            crate::core::rag::hybrid::tr_lowercase(e.unwrap_or("")),
            crate::core::rag::hybrid::tr_lowercase(k.unwrap_or("")),
        )),
        _ => None,
    };
    let input = crate::db::sqlite::CachedDocumentInput {
        doc_key: doc_key.to_string(),
        source: source.clone(),
        external_id,
        canonical_key,
        daire,
        esas_no,
        karar_no,
        karar_tarihi,
        authority_tier: authority.as_str().to_string(),
        outcome_tag: verdict.outcome_tag,
        outcome_label: verdict.outcome_label,
        outcome_quote: verdict.evidence_quote,
        has_dissent: verdict.has_dissent,
        statutes,
        full_text: full_text.to_string(),
    };
    let edges = crate::core::legal_intel::citations::extract_internal_citations(doc_key, full_text);
    if let Ok(db) = state.db.read() {
        let _ = db.upsert_cached_document(&input);
        let _ = db.upsert_decision_citations(doc_key, &edges);
    }
}
