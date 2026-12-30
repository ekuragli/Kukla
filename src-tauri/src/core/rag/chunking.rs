/// Metni arama için parçalara böler (~2000 karakter ≈ 500 token).
const DEFAULT_CHUNK_SIZE: usize = 2000;
const DEFAULT_OVERLAP: usize = 200;
/// Türkçe metinler için ihtiyatlı karakter/token oranı.
const TURKISH_CHARS_PER_TOKEN: f64 = 3.4;

pub fn chunk_text(text: &str) -> Vec<String> {
    chunk_text_with_size(text, DEFAULT_CHUNK_SIZE, DEFAULT_OVERLAP)
}

pub fn chunk_text_with_size(text: &str, chunk_size: usize, overlap: usize) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let char_count = trimmed.chars().count();
    if char_count <= chunk_size {
        return vec![trimmed.to_string()];
    }
    let mut chunks = Vec::new();
    let mut start = 0usize;
    while start < char_count {
        let end = (start + chunk_size).min(char_count);
        let chunk: String = trimmed.chars().skip(start).take(end - start).collect();
        if !chunk.trim().is_empty() {
            chunks.push(chunk);
        }
        if end >= char_count {
            break;
        }
        start = end.saturating_sub(overlap);
    }
    chunks
}

/// Parçalara daire ve künye bağlamı kazandırmak için ortak üst bilgi satırı üretir.
pub fn format_citation_prefix(
    daire: Option<&str>,
    esas_no: Option<&str>,
    karar_no: Option<&str>,
) -> String {
    let mut parts = Vec::new();
    if let Some(d) = daire.map(str::trim).filter(|s| !s.is_empty()) {
        parts.push(d.to_string());
    }
    if let Some(e) = esas_no.map(str::trim).filter(|s| !s.is_empty()) {
        parts.push(format!("E: {e}"));
    }
    if let Some(k) = karar_no.map(str::trim).filter(|s| !s.is_empty()) {
        parts.push(format!("K: {k}"));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("[{}]\n", parts.join(" · "))
    }
}

/// Paragraf/satır/cümle sınırlarını koruyarak token bütçeli parçalama yapar.
pub fn chunk_text_for_tokens(
    text: &str,
    target_tokens: usize,
    overlap_tokens: usize,
    citation_prefix: &str,
) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let prefix_chars = citation_prefix.chars().count();
    let body_budget = ((target_tokens.max(64) as f64) * TURKISH_CHARS_PER_TOKEN) as usize;
    let max_body_chars = body_budget.saturating_sub(prefix_chars).max(160);
    let overlap_chars = (((overlap_tokens as f64) * TURKISH_CHARS_PER_TOKEN) as usize)
        .min(max_body_chars / 3);

    let units = split_legal_units(trimmed);
    let mut chunks = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let mut current_len = 0usize;

    for unit in units {
        let ulen = unit.chars().count();
        if ulen > max_body_chars {
            flush_chunk(&mut chunks, &mut current, &mut current_len, citation_prefix, 0);
            for piece in chunk_text_with_size(&unit, max_body_chars, overlap_chars) {
                chunks.push(format!("{citation_prefix}{}", piece.trim()));
            }
            continue;
        }
        if !current.is_empty() && current_len + 1 + ulen > max_body_chars {
            flush_chunk(
                &mut chunks,
                &mut current,
                &mut current_len,
                citation_prefix,
                overlap_chars,
            );
        }
        current_len += if current.is_empty() { ulen } else { ulen + 1 };
        current.push(unit);
    }
    flush_chunk(&mut chunks, &mut current, &mut current_len, citation_prefix, 0);
    chunks
}

/// Gerçek model tokenizer'ı ile 380–420 token bütçeli, cümle sınırı korumalı parçalama yapar.
pub fn chunk_text_with_tokenizer(
    text: &str,
    tokenizer: &tokenizers::Tokenizer,
    target_tokens: usize,
    overlap_tokens: usize,
    citation_prefix: &str,
) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let prefix_tokens = count_tokens(tokenizer, citation_prefix).unwrap_or(0);
    let body_budget = target_tokens.saturating_sub(prefix_tokens).max(64);
    let units = split_legal_units(trimmed);
    let mut chunks = Vec::new();
    let mut current: Vec<(String, usize)> = Vec::new();
    let mut current_tokens = 0usize;

    for unit in units {
        let Some(utoks) = count_tokens(tokenizer, &unit) else {
            return chunk_text_for_tokens(text, target_tokens, overlap_tokens, citation_prefix);
        };
        if utoks > body_budget {
            flush_token_chunk(&mut chunks, &mut current, &mut current_tokens, citation_prefix, 0);
            let sub = chunk_text_for_tokens(&unit, body_budget, overlap_tokens, citation_prefix);
            chunks.extend(sub);
            continue;
        }
        if !current.is_empty() && current_tokens + utoks > body_budget {
            flush_token_chunk(
                &mut chunks,
                &mut current,
                &mut current_tokens,
                citation_prefix,
                overlap_tokens,
            );
        }
        current_tokens += utoks;
        current.push((unit, utoks));
    }
    flush_token_chunk(&mut chunks, &mut current, &mut current_tokens, citation_prefix, 0);
    chunks
}

fn count_tokens(tokenizer: &tokenizers::Tokenizer, text: &str) -> Option<usize> {
    if text.is_empty() {
        return Some(0);
    }
    tokenizer.encode(text, false).ok().map(|e| e.get_ids().len())
}

fn split_legal_units(text: &str) -> Vec<String> {
    let mut units = Vec::new();
    for para in text.split('\n') {
        let line = para.trim();
        if line.is_empty() {
            continue;
        }
        let mut buf = String::new();
        let chars: Vec<char> = line.chars().collect();
        for i in 0..chars.len() {
            buf.push(chars[i]);
            let is_end = matches!(chars[i], '.' | '?' | '!')
                && chars.get(i + 1).is_some_and(|c| c.is_whitespace());
            if is_end && buf.chars().count() >= 40 {
                let s = buf.trim().to_string();
                if !s.is_empty() {
                    units.push(s);
                }
                buf.clear();
            }
        }
        let rest = buf.trim();
        if !rest.is_empty() {
            units.push(rest.to_string());
        }
    }
    units
}

fn flush_chunk(
    chunks: &mut Vec<String>,
    current: &mut Vec<String>,
    current_len: &mut usize,
    prefix: &str,
    overlap_chars: usize,
) {
    if current.is_empty() {
        return;
    }
    chunks.push(format!("{prefix}{}", current.join("\n")));
    if overlap_chars == 0 {
        current.clear();
        *current_len = 0;
        return;
    }
    let mut kept = Vec::new();
    let mut kept_len = 0usize;
    for unit in current.iter().rev() {
        let ulen = unit.chars().count();
        if kept_len > 0 && kept_len + ulen > overlap_chars {
            break;
        }
        kept_len += ulen + 1;
        kept.push(unit.clone());
    }
    kept.reverse();
    *current = kept;
    *current_len = kept_len;
}

fn flush_token_chunk(
    chunks: &mut Vec<String>,
    current: &mut Vec<(String, usize)>,
    current_tokens: &mut usize,
    prefix: &str,
    overlap_tokens: usize,
) {
    if current.is_empty() {
        return;
    }
    let body: Vec<&str> = current.iter().map(|(s, _)| s.as_str()).collect();
    chunks.push(format!("{prefix}{}", body.join("\n")));
    if overlap_tokens == 0 {
        current.clear();
        *current_tokens = 0;
        return;
    }
    let mut kept = Vec::new();
    let mut kept_toks = 0usize;
    for (unit, toks) in current.iter().rev() {
        if kept_toks > 0 && kept_toks + toks > overlap_tokens {
            break;
        }
        kept_toks += toks;
        kept.push((unit.clone(), *toks));
    }
    kept.reverse();
    *current = kept;
    *current_tokens = kept_toks;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_citation_prefix_and_turkish_boundaries() {
        let prefix = format_citation_prefix(Some("9. Hukuk Dairesi"), Some("2023/1"), Some("2024/2"));
        assert_eq!(prefix, "[9. Hukuk Dairesi · E: 2023/1 · K: 2024/2]\n");
        let text = "İşçi fazla mesai ücretinin ödenmemesi nedeniyle sözleşmeyi haklı nedenle feshetmiştir. "
            .repeat(40);
        let chunks = chunk_text_for_tokens(&text, 160, 25, &prefix);
        assert!(chunks.len() >= 2);
        for chunk in &chunks {
            assert!(chunk.starts_with(&prefix));
            assert!(chunk.contains("İşçi") || chunk.contains("feshetmiştir"));
        }
    }
}
