use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::core::anonymizer::anonymize_text;
use crate::core::bedesten::client::sanitize_bedesten_phrase;
use crate::core::rag::hybrid::tr_lowercase;

pub use super::legal_tables::legacy_statute_equivalent;
use super::legal_tables::{
    canonical_statute_code, statute_law_no, CHIP_STOPWORDS, LEGAL_SYNONYMS, LEGAL_WHITELIST,
    PARTY_HEADERS,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueryIntent {
    Citation,
    Statute,
    Narrative,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatuteRef {
    pub code: String,
    pub law_no: String,
    pub article: Option<String>,
    pub legacy_equivalent: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryPlan {
    pub intent: QueryIntent,
    pub original_query: String,
    pub sanitized_outbound: String,
    pub pii_stripped: bool,
    pub pii_warnings: Vec<String>,
    pub extracted_daire: Option<String>,
    pub extracted_esas: Option<String>,
    pub extracted_karar: Option<String>,
    pub statutes: Vec<StatuteRef>,
    pub chips: Vec<String>,
    pub bedesten_variants: Vec<String>,
}

fn scrub_outbound_pii(raw: &str) -> (String, bool, Vec<String>) {
    let mut warnings = Vec::new();
    let anon = anonymize_text(raw, &[]);
    if anon.counts.tckn > 0 { warnings.push("TCKN maskelendi".to_string()); }
    if anon.counts.iban > 0 { warnings.push("IBAN maskelendi".to_string()); }
    if anon.counts.phone > 0 { warnings.push("Telefon maskelendi".to_string()); }
    if anon.counts.email > 0 { warnings.push("E-posta maskelendi".to_string()); }
    if anon.counts.plate > 0 { warnings.push("Plaka maskelendi".to_string()); }

    let mut header_removed = false;
    let mut kept_lines = Vec::new();
    for line in anon.masked_text.lines() {
        let lower = tr_lowercase(line.trim());
        let is_header = PARTY_HEADERS
            .iter()
            .any(|h| lower.starts_with(h) && lower.contains(':'));
        if is_header {
            header_removed = true;
            continue;
        }
        kept_lines.push(strip_placeholders(line));
    }
    if header_removed {
        warnings.push("Taraf başlık satırı çıkarıldı".to_string());
    }

    let joined = kept_lines.join(" ");
    let (cleaned, name_removed) = strip_narrative_proper_names(&joined);
    if name_removed {
        warnings.push("Olası kişi/şirket adı çıkarıldı".to_string());
    }
    let pii_stripped = !warnings.is_empty();
    let normalized = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    (normalized, pii_stripped, warnings)
}

fn strip_placeholders(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut skip = false;
    for ch in line.chars() {
        if ch == '[' { skip = true; continue; }
        if ch == ']' && skip { skip = false; continue; }
        if !skip { out.push(ch); }
    }
    out
}

fn is_whitelisted_word(word: &str) -> bool {
    let clean = tr_lowercase(word.trim_matches(|c: char| !c.is_alphanumeric()));
    LEGAL_WHITELIST.contains(&clean.as_str())
        || statute_law_no(&clean).is_some()
        || clean.chars().all(|c| c.is_ascii_digit())
}

fn is_capitalized_name_candidate(word: &str) -> bool {
    let clean = word.trim_matches(|c: char| !c.is_alphanumeric());
    let mut chars = clean.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_uppercase()
        && clean.chars().count() >= 2
        && !is_whitelisted_word(clean)
        && !clean.chars().all(|c| c.is_uppercase())
}

fn strip_narrative_proper_names(text: &str) -> (String, bool) {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() < 8 {
        return (text.to_string(), false);
    }
    let mut remove = vec![false; words.len()];
    let mut stripped = false;
    let mut i = 0;
    while i < words.len() {
        let low = tr_lowercase(words[i].trim_matches(|c: char| !c.is_alphanumeric()));
        if matches!(low.as_str(), "ltd" | "şti" | "sti" | "a.ş" | "aş" | "tic") {
            remove[i] = true;
            if i > 0 && is_capitalized_name_candidate(words[i - 1]) {
                remove[i - 1] = true;
            }
            if i > 1 && is_capitalized_name_candidate(words[i - 2]) {
                remove[i - 2] = true;
            }
            stripped = true;
            i += 1;
            continue;
        }
        if is_capitalized_name_candidate(words[i]) {
            let mut end = i + 1;
            while end < words.len() && is_capitalized_name_candidate(words[end]) {
                end += 1;
            }
            if end - i >= 2 {
                for flag in &mut remove[i..end] {
                    *flag = true;
                }
                stripped = true;
                i = end;
                continue;
            }
        }
        i += 1;
    }
    let kept: Vec<&str> = words
        .into_iter()
        .enumerate()
        .filter(|(idx, _)| !remove[*idx])
        .map(|(_, w)| w)
        .collect();
    (kept.join(" "), stripped)
}

fn extract_citation(text: &str) -> (Option<String>, Option<String>, Option<String>) {
    let lower = tr_lowercase(text);
    let daire = if lower.contains("yibk") || lower.contains("içtihadı birleştirme") {
        Some("Büyük Genel Kurulu".to_string())
    } else if lower.contains("hgk") || lower.contains("hukuk genel kurul") {
        Some("Hukuk Genel Kurulu".to_string())
    } else if lower.contains("cgk") || lower.contains("ceza genel kurul") {
        Some("Ceza Genel Kurulu".to_string())
    } else {
        extract_numbered_chamber(&lower)
    };

    let mut esas = None;
    let mut karar = None;
    let tokens: Vec<&str> = text.split_whitespace().collect();
    for (idx, tok) in tokens.iter().enumerate() {
        let clean = tok.trim_matches(|c: char| !c.is_ascii_digit() && c != '/');
        if let Some((y, n)) = clean.split_once('/') {
            if y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()) && !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) {
                let next_low = tokens.get(idx + 1).map(|s| tr_lowercase(s)).unwrap_or_default();
                let prev_low = idx.checked_sub(1).and_then(|p| tokens.get(p)).map(|s| tr_lowercase(s)).unwrap_or_default();
                let ref_val = format!("{y}/{n}");
                if next_low.starts_with('k') || prev_low.starts_with("karar") {
                    karar = Some(ref_val);
                } else if esas.is_none() {
                    esas = Some(ref_val);
                } else if karar.is_none() {
                    karar = Some(ref_val);
                }
            }
        }
    }
    (daire, esas, karar)
}

fn extract_numbered_chamber(lower: &str) -> Option<String> {
    let toks: Vec<&str> = lower.split_whitespace().collect();
    for i in 0..toks.len().saturating_sub(1) {
        let num_str = toks[i].trim_end_matches('.');
        let Ok(num) = num_str.parse::<u32>() else { continue };
        if !(1..=23).contains(&num) { continue; }
        let next = toks[i + 1].trim_matches(|c: char| !c.is_alphanumeric());
        if matches!(next, "hd" | "hukuk") {
            return Some(format!("{num}. Hukuk Dairesi"));
        }
        if matches!(next, "cd" | "ceza") {
            return Some(format!("{num}. Ceza Dairesi"));
        }
    }
    None
}

fn extract_statutes(text: &str) -> Vec<StatuteRef> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for i in 0..tokens.len() {
        let raw_code = tokens[i].trim_matches(|c: char| !c.is_alphanumeric());
        let Some(law_no) = statute_law_no(&tr_lowercase(raw_code)) else { continue };
        let code = canonical_statute_code(raw_code);
        let article = extract_following_article(&tokens, i);
        let key = format!("{code}:{}", article.as_deref().unwrap_or(""));
        if !seen.insert(key) { continue; }
        let legacy_equivalent = legacy_statute_equivalent(&code, article.as_deref());
        out.push(StatuteRef { code, law_no: law_no.to_string(), article, legacy_equivalent });
    }
    out
}

fn extract_following_article(tokens: &[&str], idx: usize) -> Option<String> {
    let next = tokens.get(idx + 1)?;
    let nlow = tr_lowercase(next);
    let candidate = if let Some(rest) = nlow.strip_prefix("maddesi").or_else(|| nlow.strip_prefix("madde")).or_else(|| nlow.strip_prefix("md")).or_else(|| nlow.strip_prefix('m')) {
        let after = rest.trim_start_matches('.');
        if !after.is_empty() && after.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            after
        } else {
            tokens.get(idx + 2).copied().unwrap_or("")
        }
    } else if next.trim_matches(|c: char| !c.is_alphanumeric()).chars().all(|c| c.is_ascii_digit()) {
        next
    } else {
        ""
    };
    let digits: String = candidate.trim_start_matches(|c: char| !c.is_ascii_digit()).chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() { None } else { Some(digits) }
}

fn build_chips(sanitized: &str, statutes: &[StatuteRef]) -> Vec<String> {
    let stop: HashSet<&str> = CHIP_STOPWORDS.iter().copied().collect();
    let mut chips = Vec::new();
    let mut seen = HashSet::new();
    for st in statutes {
        let chip = match &st.article {
            Some(art) => format!("{} {}", st.code, art),
            None => st.code.clone(),
        };
        if seen.insert(tr_lowercase(&chip)) {
            chips.push(chip);
        }
    }
    for tok in sanitized.split_whitespace() {
        let clean = tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '"');
        let low = tr_lowercase(clean);
        if clean.chars().count() < 3 || stop.contains(low.as_str()) { continue; }
        if clean.contains('/') { continue; }
        if seen.insert(low) {
            chips.push(clean.to_string());
        }
        if chips.len() >= 8 { break; }
    }
    chips
}

fn build_variants(
    intent: QueryIntent,
    sanitized: &str,
    daire: Option<&str>,
    esas: Option<&str>,
    karar: Option<&str>,
    statutes: &[StatuteRef],
    chips: &[String],
) -> Vec<String> {
    let mut variants = Vec::new();
    let primary = match intent {
        QueryIntent::Citation => {
            let mut parts = Vec::new();
            if let Some(d) = daire { parts.push(d.to_string()); }
            if let Some(e) = esas { parts.push(e.replace('/', " ")); }
            if let Some(k) = karar { parts.push(k.replace('/', " ")); }
            if parts.is_empty() { sanitized.to_string() } else { parts.join(" ") }
        }
        QueryIntent::Statute => sanitized.to_string(),
        QueryIntent::Narrative => {
            if chips.is_empty() { sanitized.to_string() } else { chips.iter().take(6).cloned().collect::<Vec<_>>().join(" ") }
        }
    };
    push_unique_variant(&mut variants, &primary);

    if intent == QueryIntent::Statute {
        if let Some(st) = statutes.first() {
            let num_var = match &st.article {
                Some(a) => format!("{} {}", st.law_no, a),
                None => st.law_no.clone(),
            };
            push_unique_variant(&mut variants, &num_var);
            if let Some(leg) = &st.legacy_equivalent {
                push_unique_variant(&mut variants, leg);
            }
        }
    }

    let low = tr_lowercase(sanitized);
    for (needle, expansion) in LEGAL_SYNONYMS {
        if low.contains(needle) && variants.len() < 3 {
            push_unique_variant(&mut variants, expansion);
        }
    }
    variants.truncate(3);
    variants
}

fn push_unique_variant(variants: &mut Vec<String>, raw: &str) {
    let clean = sanitize_bedesten_phrase(raw);
    if !clean.is_empty() && !variants.iter().any(|v| tr_lowercase(v) == tr_lowercase(&clean)) {
        variants.push(clean);
    }
}

pub fn analyze_query(raw: &str) -> QueryPlan {
    let (sanitized_outbound, pii_stripped, pii_warnings) = scrub_outbound_pii(raw);
    let (extracted_daire, extracted_esas, extracted_karar) = extract_citation(&sanitized_outbound);
    let statutes = extract_statutes(&sanitized_outbound);
    let intent = if extracted_esas.is_some() || extracted_karar.is_some() {
        QueryIntent::Citation
    } else if !statutes.is_empty() && sanitized_outbound.split_whitespace().count() <= 8 {
        QueryIntent::Statute
    } else {
        QueryIntent::Narrative
    };
    let chips = build_chips(&sanitized_outbound, &statutes);
    let bedesten_variants = build_variants(
        intent,
        &sanitized_outbound,
        extracted_daire.as_deref(),
        extracted_esas.as_deref(),
        extracted_karar.as_deref(),
        &statutes,
        &chips,
    );
    QueryPlan {
        intent,
        original_query: raw.to_string(),
        sanitized_outbound,
        pii_stripped,
        pii_warnings,
        extracted_daire,
        extracted_esas,
        extracted_karar,
        statutes,
        chips,
        bedesten_variants,
    }
}

/// Kullanıcı chip düzenlediğinde yeni varyantları KVKK süzgecinden geçirerek yeniden kurar.
pub fn rebuild_variants_from_chips(plan: &QueryPlan, chips: &[String]) -> Vec<String> {
    let joined = chips.join(" ");
    let (clean, _, _) = scrub_outbound_pii(&joined);
    let mut variants = Vec::new();
    push_unique_variant(&mut variants, &clean);
    if plan.intent == QueryIntent::Statute {
        if let Some(st) = plan.statutes.first() {
            if let Some(leg) = &st.legacy_equivalent {
                push_unique_variant(&mut variants, leg);
            }
        }
    }
    variants.truncate(3);
    variants
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_citation_statute_and_narrative() {
        let cit = analyze_query("9. HD 2023/1245 E. 2024/89 K.");
        assert_eq!(cit.intent, QueryIntent::Citation);
        assert_eq!(cit.extracted_daire.as_deref(), Some("9. Hukuk Dairesi"));
        assert_eq!(cit.extracted_esas.as_deref(), Some("2023/1245"));
        assert_eq!(cit.extracted_karar.as_deref(), Some("2024/89"));
        assert!(cit.bedesten_variants.iter().all(|v| !v.contains('/')));

        let st = analyze_query("TBK 49 haksız fiil");
        assert_eq!(st.intent, QueryIntent::Statute);
        assert_eq!(st.statutes[0].law_no, "6098");
        assert_eq!(st.statutes[0].legacy_equivalent.as_deref(), Some("BK 41"));
        assert!(st.bedesten_variants.iter().any(|v| v.contains("6098")));
        assert!(st.bedesten_variants.iter().any(|v| v.contains("BK 41")));
    }

    #[test]
    fn scrubs_pii_and_proper_names_from_narrative() {
        let raw = "DAVACI: Ahmet Yılmaz\nTCKN: 10000000146\nMüvekkil Ahmet Yılmaz TR330006100519786457841326 hesabından 0532 000 00 00 ile muvekkil@example.invalid adresine kira uyarlama ihtarı göndermiştir.";
        let plan = analyze_query(raw);
        assert!(plan.pii_stripped);
        let all_out = format!("{} {}", plan.sanitized_outbound, plan.bedesten_variants.join(" "));
        assert!(!all_out.contains("10000000146"));
        assert!(!all_out.contains("TR330006100519786457841326"));
        assert!(!all_out.contains("Ahmet"));
        assert!(!all_out.contains("Yılmaz"));
        assert!(!all_out.contains("example.invalid"));
        assert!(!all_out.contains("0532"));
    }
}
