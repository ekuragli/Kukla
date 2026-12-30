use std::collections::HashSet;

use super::vector_search::SearchHit;

/// Vektör benzerliği + anahtar kelime eşleşmesi ağırlıkları
pub const VECTOR_WEIGHT: f64 = 0.65;
pub const KEYWORD_WEIGHT: f64 = 0.35;

/// Türkçe duyarlı küçük harfe çevirme ve şapkalı harf katlaması.
///
/// Rust'ın standart `.to_lowercase()` çağrısı `'İ'` harfini `'i\u{0307}'`
/// (iki kod noktası) ve `'I'` harfini `'i'` yaptığı için tokenizasyonda
/// `İİK` → `[]`, `İstinaf` → `["stinaf"]` hataları oluşuyordu.
pub fn tr_lowercase(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            'İ' => out.push('i'),
            'I' => out.push('ı'),
            'â' | 'Â' => out.push('a'),
            'î' | 'Î' => out.push('i'),
            'û' | 'Û' => out.push('u'),
            '\u{0307}' => {}
            other => {
                for lc in other.to_lowercase() {
                    if lc != '\u{0307}' {
                        out.push(lc);
                    }
                }
            }
        }
    }
    out
}

/// Türkçe karakterleri ASCII karşılıklarına katlar (ikincil eşleştirme alanı).
pub fn tr_ascii_fold(text: &str) -> String {
    tr_lowercase(text)
        .chars()
        .map(|c| match c {
            'ç' => 'c',
            'ğ' => 'g',
            'ı' => 'i',
            'ö' => 'o',
            'ş' => 's',
            'ü' => 'u',
            other => other,
        })
        .collect()
}

/// Sorguyu anlamlı token'lara böler (Türkçe karakterler doğru katlanır).
pub fn tokenize(text: &str) -> Vec<String> {
    let lower = tr_lowercase(text);
    lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 2)
        .map(|t| t.to_string())
        .collect()
}

/// Sorgu token'larının metin içindeki kapsama oranı (0.0–1.0).
/// Önce tam Türkçe katlama, eşleşmeyen terimlerde ASCII katlama denenir.
pub fn keyword_overlap_score(query: &str, document: &str) -> f64 {
    let all_q = tokenize(query);
    let long_q: HashSet<String> = all_q
        .iter()
        .filter(|t| t.chars().count() >= 3)
        .cloned()
        .collect();
    let query_tokens: HashSet<String> = if long_q.is_empty() {
        all_q.into_iter().collect()
    } else {
        long_q
    };

    if query_tokens.is_empty() {
        return 0.0;
    }

    let doc_tokens: HashSet<String> = tokenize(document).into_iter().collect();
    let doc_ascii: HashSet<String> = doc_tokens.iter().map(|t| tr_ascii_fold(t)).collect();
    let matches = query_tokens
        .iter()
        .filter(|q| doc_tokens.contains(*q) || doc_ascii.contains(&tr_ascii_fold(q)))
        .count();
    matches as f64 / query_tokens.len() as f64
}

pub fn keyword_score_for_fields(
    query: &str,
    esas_no: Option<&str>,
    karar_no: Option<&str>,
    daire: Option<&str>,
    body: &str,
) -> f64 {
    let mut corpus = String::new();
    if let Some(v) = esas_no {
        corpus.push_str(v);
        corpus.push(' ');
    }
    if let Some(v) = karar_no {
        corpus.push_str(v);
        corpus.push(' ');
    }
    if let Some(v) = daire {
        corpus.push_str(v);
        corpus.push(' ');
    }
    corpus.push_str(body);
    keyword_overlap_score(query, &corpus)
}

pub fn hybrid_score(vector_score: f64, keyword_score: f64) -> f64 {
    (VECTOR_WEIGHT * vector_score + KEYWORD_WEIGHT * keyword_score).clamp(0.0, 1.0)
}

/// Vektör sonuçlarını anahtar kelime skoruyla yeniden sıralar.
pub fn rerank_hits(mut hits: Vec<SearchHit>, query: &str) -> Vec<SearchHit> {
    for hit in &mut hits {
        let keyword = keyword_overlap_score(query, &hit.metadata.text_chunk);
        hit.score = hybrid_score(hit.score, keyword);
    }
    hits.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    hits
}

pub fn score_to_percent(score: f64) -> u8 {
    (score.clamp(0.0, 1.0) * 100.0).round() as u8
}

/// Bedesten API sonuçları zaten alaka sırasına göre gelir; sırayı skora çevirir.
pub fn bedesten_rank_score(index: usize) -> f64 {
    (1.0 - index as f64 * 0.03).clamp(0.55, 1.0)
}