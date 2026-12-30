use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::core::rag::hybrid::tr_ascii_fold;

const CORP_NOISE: &[&str] = &[
    "ltd", "sti", "as", "san", "tic", "ins", "insaat", "tur", "turizm", "hizm", "hizmet",
    "anonim", "limited", "sirketi", "ve", "dis", "ic", "pazarlama", "muhendislik", "grup",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyRecord {
    pub id: i64,
    pub folder_id: Option<i64>,
    pub full_name: String,
    pub normalized_name: String,
    pub role: String,
    pub id_hash: Option<String>,
    pub source_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConflictHit {
    pub party_id: i64,
    pub folder_id: Option<i64>,
    pub full_name: String,
    pub role: String,
    pub source_label: String,
    pub match_reason: String,
    pub score: f64,
    pub risk_level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConflictCheckReport {
    pub query_name: String,
    pub hits: Vec<ConflictHit>,
    pub has_high_risk: bool,
    pub disclaimer: String,
}

pub fn normalize_party_name(raw: &str) -> String {
    let folded = tr_ascii_fold(raw);
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 2 && !CORP_NOISE.contains(t))
        .collect::<Vec<_>>()
        .join(" ")
}

/// VKN (10 hane) veya TCKN (11 hane) için düz metin saklamadan SHA-256 özeti üretir.
pub fn hash_tax_or_id(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() != 10 && digits.len() != 11 {
        return None;
    }
    let mut hasher = Sha256::new();
    hasher.update(digits.as_bytes());
    Some(format!("{:x}", hasher.finalize()))
}

pub fn evaluate_conflict_hits(
    query_name: &str,
    query_id_hash: Option<&str>,
    candidates: &[PartyRecord],
) -> ConflictCheckReport {
    let q_norm = normalize_party_name(query_name);
    let q_tokens: HashSet<&str> = q_norm.split_whitespace().collect();
    let mut hits = Vec::new();

    for c in candidates {
        if let (Some(qh), Some(ch)) = (query_id_hash, c.id_hash.as_deref()) {
            if qh == ch {
                hits.push(ConflictHit {
                    party_id: c.id,
                    folder_id: c.folder_id,
                    full_name: c.full_name.clone(),
                    role: c.role.clone(),
                    source_label: c.source_label.clone(),
                    match_reason: "TCKN / VKN tam eşleşme".to_string(),
                    score: 1.0,
                    risk_level: "yuksek".to_string(),
                });
                continue;
            }
        }

        if q_norm.is_empty() || c.normalized_name.is_empty() {
            continue;
        }
        let (score, reason) = name_similarity(&q_norm, &q_tokens, &c.normalized_name);
        if score >= 0.78 {
            let risk_level = if score >= 0.90 { "yuksek" } else { "orta" };
            hits.push(ConflictHit {
                party_id: c.id,
                folder_id: c.folder_id,
                full_name: c.full_name.clone(),
                role: c.role.clone(),
                source_label: c.source_label.clone(),
                match_reason: reason.to_string(),
                score,
                risk_level: risk_level.to_string(),
            });
        }
    }

    hits.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    let has_high_risk = hits.iter().any(|h| h.risk_level == "yuksek");

    ConflictCheckReport {
        query_name: query_name.to_string(),
        hits,
        has_high_risk,
        disclaimer: "Yalnızca Kukla yerel kasasındaki kayıtlı dosyalar ve büro arşivi taranmıştır; nihai Av.K. m. 38 denetimi avukata aittir.".to_string(),
    }
}

fn name_similarity(
    q_norm: &str,
    q_tokens: &HashSet<&str>,
    c_norm: &str,
) -> (f64, &'static str) {
    if q_norm == c_norm {
        return (0.99, "Normalize unvan/ad tam eşleşme");
    }
    if (q_norm.len() >= 6 && c_norm.contains(q_norm))
        || (c_norm.len() >= 6 && q_norm.contains(c_norm))
    {
        return (0.88, "Kısmi unvan/ad kapsama");
    }
    let c_tokens: HashSet<&str> = c_norm.split_whitespace().collect();
    if !q_tokens.is_empty() && !c_tokens.is_empty() {
        let overlap = q_tokens.intersection(&c_tokens).count();
        let denom = q_tokens.len().min(c_tokens.len()).max(1);
        let tok_score = overlap as f64 / denom as f64;
        if tok_score >= 0.80 && overlap >= 2 {
            return (0.84, "Çekirdek ad/unvan token eşleşmesi");
        }
    }
    let lev = normalized_levenshtein(q_norm, c_norm);
    if lev >= 0.78 {
        return (lev, "Benzer yazım eşleşmesi");
    }
    (0.0, "")
}

fn normalized_levenshtein(a: &str, b: &str) -> f64 {
    let av: Vec<char> = a.chars().collect();
    let bv: Vec<char> = b.chars().collect();
    if av.is_empty() && bv.is_empty() {
        return 1.0;
    }
    let max_len = av.len().max(bv.len());
    let mut prev: Vec<usize> = (0..=bv.len()).collect();
    let mut curr = vec![0usize; bv.len() + 1];
    for (i, ca) in av.iter().enumerate() {
        curr[0] = i + 1;
        for (j, cb) in bv.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    1.0 - (prev[bv.len()] as f64 / max_len as f64)
}
