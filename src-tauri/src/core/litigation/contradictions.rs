use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::core::rag::hybrid::tr_lowercase;
use crate::core::search::fts_norm::f6_stem_token;

const MAX_FINDINGS: usize = 25;
const STOP: &[&str] = &[
    "olarak", "tarafından", "hakkında", "ancak", "nedeniyle", "sebebiyle", "olduğu",
    "olmadığı", "gerek", "için", "daha", "sonra", "önce", "karşı", "ilgili", "olan",
    "tarihli", "sayılı", "belirtmiştir", "ifade", "etmiştir", "mahkeme", "dava",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeakerStatement {
    pub doc_id: i64,
    pub doc_name: String,
    pub speaker_role: String,
    pub speaker_name: String,
    pub excerpt: String,
    pub dates: Vec<String>,
    pub amounts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContradictionFinding {
    pub kind: String,
    pub topic: String,
    pub doc_a: String,
    pub quote_a: String,
    pub doc_b: String,
    pub quote_b: String,
    pub suggested_question: String,
}

pub fn extract_speaker_statements(doc_id: i64, doc_name: &str, text: &str) -> Vec<SpeakerStatement> {
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.chars().count() < 30 {
            continue;
        }
        let (role, name) = detect_speaker(trimmed);
        let dates = extract_dates(trimmed);
        let amounts = extract_amounts(trimmed);
        out.push(SpeakerStatement {
            doc_id,
            doc_name: doc_name.to_string(),
            speaker_role: role.to_string(),
            speaker_name: name,
            excerpt: trimmed.chars().take(240).collect(),
            dates,
            amounts,
        });
    }
    out
}

pub fn detect_statement_contradictions(statements: &[SpeakerStatement]) -> Vec<ContradictionFinding> {
    let mut findings = Vec::new();
    let mut seen = HashSet::new();

    for i in 0..statements.len() {
        let a = &statements[i];
        let a_toks = topic_tokens(&a.excerpt);
        if a_toks.len() < 2 {
            continue;
        }
        for b in statements.iter().skip(i + 1) {
            if a.doc_id == b.doc_id && a.speaker_name == b.speaker_name {
                continue;
            }
            let b_toks = topic_tokens(&b.excerpt);
            let shared: Vec<String> = a_toks.intersection(&b_toks).cloned().collect();
            if shared.len() < 2 {
                continue;
            }
            let topic = shared.iter().take(3).cloned().collect::<Vec<_>>().join(", ");

            if !a.dates.is_empty() && !b.dates.is_empty() && disjoint(&a.dates, &b.dates) {
                let key = format!("d|{}|{}|{}", a.doc_id, b.doc_id, topic);
                if seen.insert(key) {
                    findings.push(ContradictionFinding {
                        kind: "tarih_celiskisi".to_string(),
                        topic: topic.clone(),
                        doc_a: a.doc_name.clone(),
                        quote_a: a.excerpt.clone(),
                        doc_b: b.doc_name.clone(),
                        quote_b: b.excerpt.clone(),
                        suggested_question: format!(
                            "HMK m. 152 / CMK m. 201 sorusu: '{}' konusunda {} belgesinde {:?} tarihi, {} belgesinde {:?} tarihi belirtilmiştir; hangisi doğrudur?",
                            topic, a.doc_name, a.dates, b.doc_name, b.dates
                        ),
                    });
                }
            }

            if !a.amounts.is_empty() && !b.amounts.is_empty() && disjoint(&a.amounts, &b.amounts) {
                let key = format!("m|{}|{}|{}", a.doc_id, b.doc_id, topic);
                if seen.insert(key) {
                    findings.push(ContradictionFinding {
                        kind: "tutar_celiskisi".to_string(),
                        topic: topic.clone(),
                        doc_a: a.doc_name.clone(),
                        quote_a: a.excerpt.clone(),
                        doc_b: b.doc_name.clone(),
                        quote_b: b.excerpt.clone(),
                        suggested_question: format!(
                            "Çapraz sorgu sorusu: '{}' konusundaki tutar {} belgesinde {:?}, {} belgesinde {:?} olarak geçmektedir; farkı açıklayabilir misiniz?",
                            topic, a.doc_name, a.amounts, b.doc_name, b.amounts
                        ),
                    });
                }
            }

            if has_polarity_conflict(&a.excerpt, &b.excerpt) {
                let key = format!("p|{}|{}|{}", a.doc_id, b.doc_id, topic);
                if seen.insert(key) {
                    findings.push(ContradictionFinding {
                        kind: "beyan_celiskisi".to_string(),
                        topic: topic.clone(),
                        doc_a: a.doc_name.clone(),
                        quote_a: a.excerpt.clone(),
                        doc_b: b.doc_name.clone(),
                        quote_b: b.excerpt.clone(),
                        suggested_question: format!(
                            "CMK m. 212–213 / HMK m. 152: '{}' konusunda iki beyan arasındaki olumlu/olumsuz çelişkiyi nasıl açıklıyorsunuz?",
                            topic
                        ),
                    });
                }
            }

            if findings.len() >= MAX_FINDINGS {
                return findings;
            }
        }
    }
    findings
}

fn detect_speaker(line: &str) -> (&'static str, String) {
    let low = tr_lowercase(line);
    for (prefix, role) in [
        ("tanık", "tanik"),
        ("sanık", "sanik"),
        ("müşteki", "musteki"),
        ("mağdur", "magdur"),
        ("katılan", "katilan"),
        ("davacı", "davaci"),
        ("davalı", "davali"),
    ] {
        if low.starts_with(prefix) {
            let name = line
                .split(':')
                .next()
                .unwrap_or(prefix)
                .chars()
                .take(40)
                .collect();
            return (role, name);
        }
    }
    ("belge", "Genel".to_string())
}

fn topic_tokens(text: &str) -> HashSet<String> {
    let stop: HashSet<&str> = STOP.iter().copied().collect();
    tr_lowercase(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 4 && !t.chars().all(|c| c.is_ascii_digit()) && !stop.contains(t))
        .map(|t| {
            let s = f6_stem_token(t);
            s.strip_suffix("_neg").unwrap_or(&s).to_string()
        })
        .collect()
}

fn has_polarity_conflict(a: &str, b: &str) -> bool {
    let neg_a = neg_roots(a);
    let pos_a = pos_roots(a);
    let neg_b = neg_roots(b);
    let pos_b = pos_roots(b);
    roots_overlap(&neg_a, &pos_b) || roots_overlap(&neg_b, &pos_a)
}

fn roots_overlap(neg: &HashSet<String>, pos: &HashSet<String>) -> bool {
    for n in neg {
        if n.chars().count() < 4 {
            continue;
        }
        if pos.iter().any(|p| p == n || (p.chars().count() >= 4 && (p.starts_with(n) || n.starts_with(p)))) {
            return true;
        }
    }
    false
}

fn neg_roots(text: &str) -> HashSet<String> {
    tr_lowercase(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 5)
        .filter_map(|t| f6_stem_token(t).strip_suffix("_neg").map(str::to_string))
        .collect()
}

fn pos_roots(text: &str) -> HashSet<String> {
    tr_lowercase(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 4)
        .filter_map(|t| {
            let s = f6_stem_token(t);
            if s.ends_with("_neg") { None } else { Some(s) }
        })
        .collect()
}

fn extract_dates(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for tok in text.split_whitespace() {
        let clean = tok.trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
        let parts: Vec<&str> = clean.split('.').collect();
        if parts.len() == 3 && parts[2].len() == 4 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())) {
            out.push(clean.to_string());
        }
    }
    out
}

fn extract_amounts(text: &str) -> Vec<String> {
    let toks: Vec<&str> = text.split_whitespace().collect();
    let mut out = Vec::new();
    for i in 0..toks.len().saturating_sub(1) {
        let unit = tr_lowercase(toks[i + 1]).trim_matches(|c: char| !c.is_alphanumeric()).to_string();
        if matches!(unit.as_str(), "tl" | "try" | "lira" | "lirası") {
            let num = toks[i].trim_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != ',');
            if num.chars().any(|c| c.is_ascii_digit()) {
                out.push(format!("{num} TL"));
            }
        }
    }
    out
}

fn disjoint(a: &[String], b: &[String]) -> bool {
    !a.iter().any(|x| b.iter().any(|y| x == y))
}
