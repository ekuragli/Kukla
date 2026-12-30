use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::core::rag::hybrid::tr_lowercase;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AymReference {
    pub citation: String,
    pub kind: String,
    pub search_url: String,
}

/// Metinde geçen Anayasa Mahkemesi (bireysel başvuru / norm denetimi) atıflarını çıkarır.
pub fn extract_aym_references(text: &str) -> Vec<AymReference> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let mut seen = HashSet::new();
    let mut refs = Vec::new();

    for (idx, tok) in tokens.iter().enumerate() {
        let clean = tok.trim_matches(|c: char| !c.is_ascii_digit() && c != '/');
        let Some((year, num)) = clean.split_once('/') else {
            continue;
        };
        if year.len() != 4
            || !year.chars().all(|c| c.is_ascii_digit())
            || num.is_empty()
            || !num.chars().all(|c| c.is_ascii_digit())
        {
            continue;
        }
        let start = idx.saturating_sub(5);
        let ctx = tr_lowercase(&tokens[start..idx].join(" "));
        let is_aym = ctx.contains("aym") || ctx.contains("anayasa mahkemesi") || ctx.contains("b. no");
        if !is_aym {
            continue;
        }
        let is_norm = ctx.contains("norm") || ctx.contains("iptal davası") || ctx.contains("itiraz yolu");
        let kind = if is_norm { "norm_denetimi" } else { "bireysel_basvuru" };
        let citation = format!("AYM {year}/{num}");
        if !seen.insert(citation.clone()) {
            continue;
        }
        let url = if is_norm {
            build_aym_norm_url(clean)
        } else {
            build_aym_search_url(clean)
        };
        refs.push(AymReference {
            citation,
            kind: kind.to_string(),
            search_url: url,
        });
    }
    refs
}

pub fn build_aym_search_url(query: &str) -> String {
    let encoded = percent_encode(query.trim());
    format!("https://kararlarbilgibankasi.anayasa.gov.tr/Ara?KelimeAra={encoded}")
}

pub fn build_aym_norm_url(query: &str) -> String {
    let encoded = percent_encode(query.trim());
    format!("https://normkararlarbilgibankasi.anayasa.gov.tr/Ara?KelimeAra={encoded}")
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(*byte as char);
        } else if *byte == b' ' {
            out.push_str("%20");
        } else {
            out.push_str(&format!("%{:02X}", byte));
        }
    }
    out
}
