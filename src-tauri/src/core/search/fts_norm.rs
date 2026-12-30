use std::collections::HashSet;

use crate::core::rag::hybrid::{tr_ascii_fold, tr_lowercase};

const NEGATION_SUFFIXES: &[&str] = &[
    "maksızın",
    "meksizin",
    "maksizin",
    "mamasina",
    "memesine",
    "mamasına",
    "memesine",
    "maması",
    "memesi",
    "mamasi",
    "mayan",
    "meyen",
    "madan",
    "meden",
    "masız",
    "mesiz",
    "masiz",
    "mama",
    "meme",
    "sız",
    "siz",
    "suz",
    "süz",
    "maz",
    "mez",
];

const STOPWORDS: &[&str] = &[
    "ve",
    "veya",
    "ile",
    "bir",
    "için",
    "icin",
    "gibi",
    "daha",
    "olan",
    "olarak",
    "kadar",
    "ilgili",
    "hakkında",
    "hakkinda",
    "göre",
    "gore",
    "üzerine",
    "uzerine",
    "tarafından",
    "tarafindan",
    "ancak",
    "fakat",
    "lakin",
    "ama",
    "bu",
    "şu",
    "su",
    "o",
    "da",
    "de",
    "ki",
    "mi",
    "mı",
    "mu",
    "mü",
    "ise",
    "olanlar",
    "üzere",
    "uzere",
    "karşı",
    "karsi",
    "nedeniyle",
    "sebebiyle",
    "dolayı",
    "dolayi",
];

/// Türkçe F6 önek kökleyici + olumsuzluk eki koruması.
///
/// `kusursuz` ve `kusurlu` veya `haksız` ve `haklı` gibi hukuken zıt kavramların
/// aynı 6 karakterlik öneke çökmesini `_neg` etiketiyle engeller.
pub fn f6_stem_token(raw: &str) -> String {
    let lower = tr_lowercase(raw);
    let chars: Vec<char> = lower.chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    let has_digit = chars.iter().any(|c| c.is_ascii_digit());
    if has_digit {
        return lower;
    }

    if chars.len() >= 5 {
        for suffix in NEGATION_SUFFIXES {
            if let Some(root) = lower.strip_suffix(suffix) {
                let root_chars: Vec<char> = root.chars().collect();
                if root_chars.len() >= 3 {
                    let prefix: String = root_chars.into_iter().take(6).collect();
                    return format!("{prefix}_neg");
                }
            }
        }
    }

    if chars.len() > 6 {
        chars.into_iter().take(6).collect()
    } else {
        lower
    }
}

pub fn build_fts_folded_text(text: &str) -> String {
    tr_lowercase(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 2)
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn build_fts_f6_text(text: &str) -> String {
    tr_lowercase(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 2)
        .map(f6_stem_token)
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn build_fts_ascii_text(text: &str) -> String {
    tr_ascii_fold(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 2)
        .collect::<Vec<_>>()
        .join(" ")
}

fn sanitize_fts_atom(token: &str) -> String {
    token
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '_')
        .collect()
}

fn select_query_tokens(raw_query: &str) -> Vec<String> {
    let stop: HashSet<&str> = STOPWORDS.iter().copied().collect();
    let mut seen = HashSet::new();
    let mut tokens: Vec<String> = Vec::new();
    for tok in tr_lowercase(raw_query).split(|c: char| !c.is_alphanumeric()) {
        let clean = sanitize_fts_atom(tok);
        if clean.chars().count() < 2 || stop.contains(clean.as_str()) {
            continue;
        }
        if seen.insert(clean.clone()) {
            tokens.push(clean);
        }
    }
    tokens
}

/// FTS5 `MATCH` için sözdizimi-güvenli, çift katmanlı ifade üretir.
///
/// Her terim çift tırnak içinde `(citation_statutes OR text_folded OR text_f6 OR text_ascii)`
/// grubuna sarılır; böylece `/`, `:`, `-`, `AND`/`OR`/`NOT` gibi özel karakterler asla
/// SQLite sözdizimi hatası üretmez.
pub fn build_fts_match_expr(raw_query: &str) -> Option<String> {
    let mut tokens = select_query_tokens(raw_query);
    if tokens.is_empty() {
        return None;
    }

    let use_or = tokens.len() > 4;
    if use_or {
        tokens.sort_by_key(|t| {
            let is_num = t.chars().any(|c| c.is_ascii_digit());
            std::cmp::Reverse((is_num, t.chars().count()))
        });
        tokens.truncate(6);
    } else {
        tokens.truncate(10);
    }

    let mut groups = Vec::with_capacity(tokens.len());
    for token in tokens {
        let folded = sanitize_fts_atom(&token);
        let f6 = sanitize_fts_atom(&f6_stem_token(&token));
        let ascii = sanitize_fts_atom(&tr_ascii_fold(&token));
        if folded.is_empty() {
            continue;
        }
        let mut parts = vec![
            format!("citation_statutes:\"{folded}\""),
            format!("text_folded:\"{folded}\""),
        ];
        if !f6.is_empty() && f6 != folded {
            parts.push(format!("text_f6:\"{f6}\""));
        }
        if !ascii.is_empty() {
            parts.push(format!("text_ascii:\"{ascii}\""));
        }
        groups.push(format!("({})", parts.join(" OR ")));
    }

    if groups.is_empty() {
        return None;
    }

    let joiner = if use_or { " OR " } else { " AND " };
    Some(groups.join(joiner))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f6_protects_negation_suffixes_from_collision() {
        assert_eq!(f6_stem_token("kusursuz"), "kusur_neg");
        assert_ne!(f6_stem_token("kusursuz"), f6_stem_token("kusurlu"));
        assert_eq!(f6_stem_token("haksız"), "hak_neg");
        assert_ne!(f6_stem_token("haksız"), f6_stem_token("haklı"));
        assert_eq!(f6_stem_token("ödenmemesi"), "öden_neg");
        assert_ne!(f6_stem_token("ödenmemesi"), f6_stem_token("ödenmesi"));
    }

    #[test]
    fn f6_does_not_corrupt_short_roots_or_digits() {
        assert_eq!(f6_stem_token("hız"), "hız");
        assert_eq!(f6_stem_token("söz"), "söz");
        assert_eq!(f6_stem_token("2023"), "2023");
        assert_eq!(f6_stem_token("138"), "138");
    }

    #[test]
    fn match_expr_handles_turkish_ascii_and_punctuation() {
        let expr = build_fts_match_expr("İİK 62: (2023/1245)!").expect("expr");
        assert!(expr.contains("text_folded:\"iik\""));
        assert!(expr.contains("text_folded:\"62\""));
        assert!(expr.contains(" AND "));
        assert!(!expr.contains('/'));
        assert!(!expr.contains('!'));

        let ascii = build_fts_match_expr("asiri ifa guclugu").expect("ascii");
        assert!(ascii.contains("text_folded:\"asiri\""));
        assert!(ascii.contains("text_f6:\"guclug\""));
    }

    #[test]
    fn match_expr_uses_or_for_long_narratives() {
        let expr = build_fts_match_expr(
            "işçi fazla mesai ücretinin ödenmemesi nedeniyle haklı fesih yaparak kıdem tazminatı talep etmiştir",
        )
        .expect("long expr");
        assert!(expr.contains(" OR "));
        assert!(!expr.contains(" AND "));
    }
}
