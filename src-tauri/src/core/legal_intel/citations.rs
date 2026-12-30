use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::core::rag::hybrid::tr_lowercase;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CitationEdge {
    pub source_doc_key: String,
    pub target_canonical_key: String,
    pub target_label: String,
    pub relation: String,
    pub quote: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CitationHealthReport {
    pub status: String,
    pub status_label: String,
    pub warnings: Vec<String>,
    pub incoming: Vec<CitationEdge>,
    pub outgoing: Vec<CitationEdge>,
    pub newer_high_court_count: usize,
}

const CHANGE_MARKERS: &[&str] = &[
    "dönülmesine",
    "ayrılınmasına",
    "geçersiz",
    "bozulmuş",
    "isabetli görülmemiş",
    "uygulanamayacağ",
    "terk edil",
];

const DIVERGE_MARKERS: &[&str] = &[
    "aykırı",
    "katılınmamış",
    "katılmıyorum",
    "farklı görüş",
    "aksi yönde",
];

const REPEALED_PAIRS: &[(&[&str], &[&str], &str)] = &[
    (
        &["818 sayılı", "818 s.", "bk m."],
        &["6098", "tbk"],
        "Mülga 818 s. Borçlar Kanunu atfı içeriyor; 6098 s. TBK karşılığıyla doğrulayın.",
    ),
    (
        &["1086 sayılı", "humk"],
        &["6100", "hmk"],
        "Mülga 1086 s. HUMK atfı içeriyor; 6100 s. HMK karşılığıyla doğrulayın.",
    ),
    (
        &["6762 sayılı", "ettk"],
        &["6102", "ttk"],
        "Mülga 6762 s. TTK atfı içeriyor; 6102 s. TTK karşılığıyla doğrulayın.",
    ),
    (
        &["6570 sayılı"],
        &["6098", "tbk"],
        "Mülga 6570 s. Gayrimenkul Kiraları Hakkında Kanun atfı içeriyor; TBK kira hükümleriyle doğrulayın.",
    ),
    (
        &["765 sayılı", "etck"],
        &["5237", "tck"],
        "Mülga 765 s. TCK atfı içeriyor; 5237 s. TCK karşılığıyla doğrulayın.",
    ),
];

/// Karar metninde geçen içtihat atıflarını ve bağlam ilişkisini çıkarır.
pub fn extract_internal_citations(source_doc_key: &str, full_text: &str) -> Vec<CitationEdge> {
    let tokens: Vec<&str> = full_text.split_whitespace().collect();
    let mut seen = HashSet::new();
    let mut edges = Vec::new();
    let mut search_from = 0usize;

    for (idx, tok) in tokens.iter().enumerate() {
        let Some(ref_no) = parse_year_slash_num(tok) else {
            continue;
        };
        let Some(court_label) = detect_preceding_court(&tokens, idx) else {
            continue;
        };
        let canonical = format!("{}|{}|", tr_lowercase(&court_label), tr_lowercase(&ref_no));
        if !seen.insert(canonical.clone()) {
            continue;
        }
        let pos = full_text[search_from..]
            .find(tok)
            .map(|rel| search_from + rel)
            .unwrap_or(0);
        search_from = pos.saturating_add(tok.len()).min(full_text.len());
        let quote = extract_char_window(full_text, pos, 90, 90);
        let qlow = tr_lowercase(&quote);
        let relation = if CHANGE_MARKERS.iter().any(|m| qlow.contains(m)) {
            "degisiklik_uyari"
        } else if DIVERGE_MARKERS.iter().any(|m| qlow.contains(m)) {
            "ayrisan"
        } else {
            "atif"
        };
        edges.push(CitationEdge {
            source_doc_key: source_doc_key.to_string(),
            target_canonical_key: canonical,
            target_label: format!("{court_label} {ref_no}"),
            relation: relation.to_string(),
            quote,
        });
    }
    edges
}

/// Yerel atıf grafı ve mülga kanun taramasına göre karar güvenilirlik raporu üretir.
pub fn build_citation_health(
    authority_tier: &str,
    full_text: &str,
    incoming: Vec<CitationEdge>,
    outgoing: Vec<CitationEdge>,
    newer_high_court_count: usize,
) -> CitationHealthReport {
    let lower = tr_lowercase(full_text);
    let mut warnings = Vec::new();

    for (old_markers, new_markers, msg) in REPEALED_PAIRS {
        if old_markers.iter().any(|m| lower.contains(m))
            && !new_markers.iter().any(|m| lower.contains(m))
        {
            warnings.push((*msg).to_string());
        }
    }
    if newer_high_court_count > 0 {
        warnings.push(format!(
            "Aynı kanun maddesinde daha yeni tarihli {newer_high_court_count} İBK/HGK/Kurul kararı önbellekte mevcut."
        ));
    }

    let has_change_alert = incoming.iter().any(|e| e.relation == "degisiklik_uyari");
    let has_diverge = incoming.iter().any(|e| e.relation == "ayrisan");

    let (status, status_label) = if has_change_alert {
        ("supheli", "Şüpheli — İçtihat Değişikliği Uyarısı")
    } else if !warnings.is_empty() || has_diverge {
        ("dikkat", "Dikkatle İncelenmeli")
    } else if matches!(authority_tier, "ibk" | "genel_kurul") || !incoming.is_empty() {
        ("guclu", "Güçlü Emsal")
    } else {
        ("bilinmiyor", "Yerel Grafta Atıf Yok")
    };

    CitationHealthReport {
        status: status.to_string(),
        status_label: status_label.to_string(),
        warnings,
        incoming,
        outgoing,
        newer_high_court_count,
    }
}

fn parse_year_slash_num(raw: &str) -> Option<String> {
    let clean = raw.trim_matches(|c: char| !c.is_ascii_digit() && c != '/');
    let (y, n) = clean.split_once('/')?;
    if y.len() == 4
        && y.chars().all(|c| c.is_ascii_digit())
        && !n.is_empty()
        && n.chars().all(|c| c.is_ascii_digit())
    {
        Some(format!("{y}/{n}"))
    } else {
        None
    }
}

fn detect_preceding_court(tokens: &[&str], idx: usize) -> Option<String> {
    let start = idx.saturating_sub(5);
    let window = tokens[start..idx].join(" ");
    let low = tr_lowercase(&window);
    if low.contains("yibk") || low.contains("ibk") || low.contains("içtihadı birleştirme") {
        return Some("Büyük Genel Kurulu".to_string());
    }
    if low.contains("hgk") || low.contains("hukuk genel kurul") {
        return Some("Hukuk Genel Kurulu".to_string());
    }
    if low.contains("cgk") || low.contains("ceza genel kurul") {
        return Some("Ceza Genel Kurulu".to_string());
    }
    if low.contains("iddk") || low.contains("idari dava daireleri") {
        return Some("İDDK".to_string());
    }
    if low.contains("vddk") || low.contains("vergi dava daireleri") {
        return Some("VDDK".to_string());
    }
    if low.contains("aym") || low.contains("anayasa mahkemesi") {
        return Some("AYM".to_string());
    }
    let slice: Vec<&str> = low.split_whitespace().collect();
    for i in 0..slice.len().saturating_sub(1) {
        let num_str = slice[i].trim_end_matches('.');
        let Ok(num) = num_str.parse::<u32>() else {
            continue;
        };
        if !(1..=23).contains(&num) {
            continue;
        }
        let next = slice[i + 1].trim_matches(|c: char| !c.is_alphanumeric());
        if matches!(next, "hd" | "hukuk") {
            return Some(format!("{num}. Hukuk Dairesi"));
        }
        if matches!(next, "cd" | "ceza") {
            return Some(format!("{num}. Ceza Dairesi"));
        }
    }
    None
}

pub(crate) fn extract_char_window(
    text: &str,
    byte_pos: usize,
    before_chars: usize,
    after_chars: usize,
) -> String {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    if chars.is_empty() {
        return String::new();
    }
    let center = chars
        .iter()
        .position(|(b, _)| *b >= byte_pos)
        .unwrap_or(chars.len() - 1);
    let start_idx = center.saturating_sub(before_chars);
    let end_idx = (center + after_chars).min(chars.len());
    let start_byte = chars[start_idx].0;
    let end_byte = chars.get(end_idx).map(|(b, _)| *b).unwrap_or(text.len());
    let compact = text[start_byte..end_byte]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut iter = compact.chars();
    let trimmed: String = iter.by_ref().take(180).collect();
    if iter.next().is_some() {
        format!("{trimmed}…")
    } else {
        trimmed
    }
}
