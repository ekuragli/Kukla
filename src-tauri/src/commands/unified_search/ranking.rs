use crate::core::rag::hybrid::tr_lowercase;
use crate::core::search::query_analyzer::QueryPlan;
use crate::models::SearchResult;

pub(super) fn matches_exact_citation(r: &SearchResult, plan: &QueryPlan) -> bool {
    if plan.extracted_esas.is_none() && plan.extracted_karar.is_none() {
        return false;
    }
    let esas_ok = plan
        .extracted_esas
        .as_deref()
        .is_none_or(|e| r.decision.esas_no.as_deref() == Some(e));
    let karar_ok = plan
        .extracted_karar
        .as_deref()
        .is_none_or(|k| r.decision.karar_no.as_deref() == Some(k));
    esas_ok && karar_ok
}

pub(super) fn online_priority(result: &SearchResult) -> u8 {
    match result.online_source.as_deref() {
        Some("yargitay") => 2,
        Some("bedesten") => 1,
        _ => 0,
    }
}

fn tier_rank(r: &SearchResult, plan: &QueryPlan) -> u8 {
    if matches_exact_citation(r, plan) {
        return 0;
    }
    match r.authority_tier.as_deref() {
        Some("ibk") | Some("genel_kurul") => 1,
        _ if r.hydrated || r.similarity_percent > 0 => 2,
        _ => 3,
    }
}

pub(super) fn apply_sort(results: &mut [SearchResult], sort_by: Option<&str>, plan: &QueryPlan) {
    match sort_by {
        Some("date_desc") => results.sort_by_key(|b| std::cmp::Reverse(b.decision.karar_tarihi)),
        Some("date_asc") => {
            results.sort_by(|a, b| match (a.decision.karar_tarihi, b.decision.karar_tarihi) {
                (Some(da), Some(db)) => da.cmp(&db),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            })
        }
        _ => results.sort_by(|a, b| {
            tier_rank(a, plan)
                .cmp(&tier_rank(b, plan))
                .then_with(|| b.similarity_percent.cmp(&a.similarity_percent))
                .then_with(|| match (a.online_rank, b.online_rank) {
                    (Some(ra), Some(rb)) => ra.cmp(&rb),
                    _ => online_priority(b).cmp(&online_priority(a)),
                })
        }),
    }
}

pub fn apply_source_filter(results: &mut Vec<SearchResult>, source_filter: Option<&str>) {
    match source_filter {
        Some("online") => results.retain(|r| r.online_source.is_some()),
        Some("local") => results.retain(|r| r.online_source.is_none()),
        _ => {}
    }
}

pub(super) fn canonical_ref_key(result: &SearchResult) -> Option<String> {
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
                if !kept[idx].hydrated && item.hydrated {
                    kept[idx].hydrated = true;
                    kept[idx].outcome_tag = item.outcome_tag;
                    kept[idx].outcome_label = item.outcome_label;
                    kept[idx].outcome_quote = item.outcome_quote;
                    kept[idx].has_dissent = item.has_dissent;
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
