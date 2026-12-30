use chrono::{Datelike, NaiveDate};
use serde::Deserialize;

use kukla_lib::core::rag::hybrid::tr_lowercase;
use kukla_lib::core::search::query_analyzer::analyze_query;
use kukla_lib::core::search::verdict::{classify_authority, extract_verdict};
use kukla_lib::db::sqlite::{CachedDocumentInput, MetadataDb};
use kukla_lib::models::DecisionSource;

#[derive(Deserialize)]
struct CorpusDoc {
    doc_key: String,
    source: String,
    daire: String,
    esas_no: String,
    karar_no: String,
    karar_tarihi: String,
    statutes: Vec<String>,
    expected_outcome: String,
    expected_dissent: bool,
    full_text: String,
}

#[derive(Deserialize)]
struct GoldenQuery {
    id: String,
    query: String,
    expected: Vec<String>,
    #[serde(default)]
    must_exclude: Vec<String>,
    #[serde(default)]
    pii_forbidden: Vec<String>,
    #[serde(default)]
    critical: bool,
    #[serde(default)]
    daire: Option<String>,
    #[serde(default)]
    year_start: Option<i32>,
    #[serde(default)]
    year_end: Option<i32>,
}

#[derive(Deserialize)]
struct BenchmarkFile {
    corpus: Vec<CorpusDoc>,
    queries: Vec<GoldenQuery>,
}

fn dcg_at_k(relevances: &[f64], k: usize) -> f64 {
    relevances
        .iter()
        .take(k)
        .enumerate()
        .map(|(i, rel)| rel / (i as f64 + 2.0).log2())
        .sum()
}

fn rank_tier(authority: &str, exact_citation: bool) -> u8 {
    if exact_citation {
        0
    } else if matches!(authority, "ibk" | "genel_kurul") {
        1
    } else {
        2
    }
}

#[test]
fn golden_40_query_benchmark() {
    let raw = include_str!("../../eval/golden_queries.json");
    let bench: BenchmarkFile = serde_json::from_str(raw).expect("valid golden_queries.json");
    assert_eq!(bench.queries.len(), 40, "benchmark must contain 40 queries");

    let db = MetadataDb::connect_memory().expect("memory db");
    let mut verdict_false_positives = 0usize;

    for doc in &bench.corpus {
        let source: DecisionSource = match doc.source.as_str() {
            "Danistay" => DecisionSource::Danistay,
            "Bam" => DecisionSource::Bam,
            _ => DecisionSource::Yargitay,
        };
        let authority = classify_authority(Some(&doc.daire), &source);
        let verdict = extract_verdict(&doc.full_text, authority);
        if verdict.outcome_tag != doc.expected_outcome || verdict.has_dissent != doc.expected_dissent {
            eprintln!(
                "VERDICT MISMATCH {}: got ({}, dissent={}) expected ({}, dissent={})",
                doc.doc_key, verdict.outcome_tag, verdict.has_dissent, doc.expected_outcome, doc.expected_dissent
            );
            verdict_false_positives += 1;
        }
        let input = CachedDocumentInput {
            doc_key: doc.doc_key.clone(),
            source,
            external_id: Some(doc.doc_key.replace("bedesten:", "")),
            canonical_key: Some(format!(
                "{}|{}|{}",
                tr_lowercase(&doc.daire),
                tr_lowercase(&doc.esas_no),
                tr_lowercase(&doc.karar_no)
            )),
            daire: Some(doc.daire.clone()),
            esas_no: Some(doc.esas_no.clone()),
            karar_no: Some(doc.karar_no.clone()),
            karar_tarihi: NaiveDate::parse_from_str(&doc.karar_tarihi, "%Y-%m-%d").ok(),
            authority_tier: authority.as_str().to_string(),
            outcome_tag: verdict.outcome_tag,
            outcome_label: verdict.outcome_label,
            outcome_quote: verdict.evidence_quote,
            has_dissent: verdict.has_dissent,
            statutes: doc.statutes.clone(),
            full_text: doc.full_text.clone(),
        };
        db.upsert_cached_document(&input).expect("upsert corpus doc");
    }

    let mut recall_sum = 0.0;
    let mut ndcg_sum = 0.0;
    let mut mrr_sum = 0.0;
    let mut critical_misses = 0usize;
    let mut pii_leaks = 0usize;
    let mut filter_leaks = 0usize;
    let mut negation_leaks = 0usize;

    for q in &bench.queries {
        let plan = analyze_query(&q.query);
        let outbound_all = format!("{} {}", plan.sanitized_outbound, plan.bedesten_variants.join(" "));
        for secret in &q.pii_forbidden {
            if outbound_all.contains(secret) {
                eprintln!("PII LEAK in {}: '{}' found in '{}'", q.id, secret, outbound_all);
                pii_leaks += 1;
            }
        }

        let citation_fallback;
        let effective_query = if plan.intent
            == kukla_lib::core::search::query_analyzer::QueryIntent::Citation
        {
            let mut parts = Vec::new();
            if let Some(d) = &plan.extracted_daire {
                parts.push(d.clone());
            }
            if let Some(e) = &plan.extracted_esas {
                parts.push(e.replace('/', " "));
            }
            if let Some(k) = &plan.extracted_karar {
                parts.push(k.replace('/', " "));
            }
            citation_fallback = parts.join(" ");
            citation_fallback.as_str()
        } else if plan.sanitized_outbound.is_empty() {
            q.query.as_str()
        } else {
            plan.sanitized_outbound.as_str()
        };
        let mut hits = db
            .search_fts(effective_query, q.daire.as_deref(), q.year_start, q.year_end, 20)
            .expect("fts search");

        hits.sort_by(|a, b| {
            let a_cit = plan.extracted_esas.as_deref().is_some_and(|e| a.meta.esas_no.as_deref() == Some(e));
            let b_cit = plan.extracted_esas.as_deref().is_some_and(|e| b.meta.esas_no.as_deref() == Some(e));
            rank_tier(&a.meta.authority_tier, a_cit)
                .cmp(&rank_tier(&b.meta.authority_tier, b_cit))
                .then_with(|| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal))
        });

        for h in &hits {
            if let Some(ys) = q.year_start {
                if h.meta.karar_tarihi.map(|d| d.year()).unwrap_or(0) < ys {
                    filter_leaks += 1;
                }
            }
            if let Some(ye) = q.year_end {
                if h.meta.karar_tarihi.map(|d| d.year()).unwrap_or(9999) > ye {
                    filter_leaks += 1;
                }
            }
            if q.must_exclude.contains(&h.meta.doc_key) {
                eprintln!("NEGATION LEAK in {}: unexpected {}", q.id, h.meta.doc_key);
                negation_leaks += 1;
            }
        }

        let keys: Vec<String> = hits.iter().map(|h| h.meta.doc_key.clone()).collect();
        let found = q.expected.iter().filter(|e| keys.contains(*e)).count();
        let recall = found as f64 / q.expected.len().max(1) as f64;
        if recall < 1.0 {
            eprintln!("LOW RECALL in {}: {:.2} query='{}' expected={:?} got={:?}", q.id, recall, q.query, q.expected, keys);
        }
        recall_sum += recall;
        if q.critical && found == 0 {
            eprintln!("CRITICAL MISS in {}: query='{}' got={:?}", q.id, q.query, keys);
            critical_misses += 1;
        }

        let rels: Vec<f64> = keys.iter().map(|k| if q.expected.contains(k) { 1.0 } else { 0.0 }).collect();
        let ideal: Vec<f64> = vec![1.0; q.expected.len()];
        let idcg = dcg_at_k(&ideal, 10);
        ndcg_sum += if idcg > 0.0 { dcg_at_k(&rels, 10) / idcg } else { 1.0 };

        if let Some(pos) = rels.iter().position(|&r| r > 0.0) {
            mrr_sum += 1.0 / (pos as f64 + 1.0);
        }
    }

    let n = bench.queries.len() as f64;
    let avg_recall = recall_sum / n;
    let avg_ndcg = ndcg_sum / n;
    let avg_mrr = mrr_sum / n;

    println!(
        "BENCHMARK (40 queries): Recall@20={:.3} nDCG@10={:.3} MRR={:.3} critical_misses={} pii_leaks={} filter_leaks={} verdict_fp={} negation_leaks={}",
        avg_recall, avg_ndcg, avg_mrr, critical_misses, pii_leaks, filter_leaks, verdict_false_positives, negation_leaks
    );

    assert_eq!(verdict_false_positives, 0, "verdict extraction false positives");
    assert_eq!(pii_leaks, 0, "outbound PII leaks detected");
    assert_eq!(filter_leaks, 0, "filter leaks detected");
    assert_eq!(negation_leaks, 0, "negation collision leaks detected");
    assert_eq!(critical_misses, 0, "critical misses detected");
    assert!(avg_recall >= 0.90, "Recall@20 too low: {avg_recall:.3}");
    assert!(avg_ndcg >= 0.80, "nDCG@10 too low: {avg_ndcg:.3}");
    assert!(avg_mrr >= 0.75, "MRR too low: {avg_mrr:.3}");
}
