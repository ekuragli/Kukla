use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AnonymizeCounts {
    pub tckn: usize,
    pub iban: usize,
    pub phone: usize,
    pub email: usize,
    pub plate: usize,
    pub custom: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaceholderInfo {
    pub placeholder: String,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnonymizeResult {
    pub masked_text: String,
    pub counts: AnonymizeCounts,
    pub placeholders: Vec<PlaceholderInfo>,
}

/// Resmî T.C. Kimlik Numarası 11 hane ve çift kontrol basamağı doğrulaması.
pub fn is_valid_tckn(digits: &str) -> bool {
    let bytes = digits.as_bytes();
    if bytes.len() != 11 || !bytes.iter().all(|b| b.is_ascii_digit()) || bytes[0] == b'0' {
        return false;
    }
    let d: Vec<i32> = bytes.iter().map(|b| i32::from(b - b'0')).collect();
    let odd_sum = d[0] + d[2] + d[4] + d[6] + d[8];
    let even_sum = d[1] + d[3] + d[5] + d[7];
    let check10 = ((odd_sum * 7 - even_sum).rem_euclid(10)) % 10;
    let check11 = (d[..10].iter().sum::<i32>()) % 10;
    d[9] == check10 && d[10] == check11
}

struct MaskState {
    map: HashMap<String, String>,
    counts: AnonymizeCounts,
    placeholders: Vec<PlaceholderInfo>,
}

impl MaskState {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            counts: AnonymizeCounts::default(),
            placeholders: Vec::new(),
        }
    }

    fn token_for(&mut self, category: &str, canonical_key: &str) -> String {
        let map_key = format!("{}:{}", category, canonical_key);
        if let Some(existing) = self.map.get(&map_key) {
            return existing.clone();
        }
        let next = match category {
            "tckn" => {
                self.counts.tckn += 1;
                format!("[TCKN-{}]", self.counts.tckn)
            }
            "iban" => {
                self.counts.iban += 1;
                format!("[IBAN-{}]", self.counts.iban)
            }
            "phone" => {
                self.counts.phone += 1;
                format!("[TEL-{}]", self.counts.phone)
            }
            "email" => {
                self.counts.email += 1;
                format!("[EPOSTA-{}]", self.counts.email)
            }
            "plate" => {
                self.counts.plate += 1;
                format!("[PLAKA-{}]", self.counts.plate)
            }
            _ => {
                self.counts.custom += 1;
                format!("[TARAF-{}]", self.counts.custom)
            }
        };
        self.counts.total += 1;
        self.map.insert(map_key, next.clone());
        self.placeholders.push(PlaceholderInfo {
            placeholder: next.clone(),
            category: category.to_string(),
        });
        next
    }
}

/// Metin içindeki KVKK hassas verilerini deterministik yer tutucularla yerel olarak maskeler.
pub fn anonymize_text(input: &str, custom_terms: &[String]) -> AnonymizeResult {
    let mut state = MaskState::new();
    let mut text = input.to_string();

    // 1. Özel taraf/şirket/kişi adları (en uzundan kısaya, büyük/küçük harf duyarsız)
    let mut terms: Vec<String> = custom_terms
        .iter()
        .map(|t| t.trim().to_string())
        .filter(|t| t.chars().count() >= 2)
        .collect();
    terms.sort_by_key(|t| std::cmp::Reverse(t.chars().count()));
    terms.dedup();
    for term in terms {
        text = replace_case_insensitive(&text, &term, "custom", &mut state);
    }

    // 2. Yapılandırılmış KVKK tanımlayıcıları
    text = mask_ibans(&text, &mut state);
    text = mask_emails(&text, &mut state);
    text = mask_tckn(&text, &mut state);
    text = mask_phones(&text, &mut state);
    text = mask_plates(&text, &mut state);

    AnonymizeResult {
        masked_text: text,
        counts: state.counts,
        placeholders: state.placeholders,
    }
}

/// Bellek içi `(placeholder, original)` çiftleriyle maskelenmiş metni geri açar.
pub fn deanonymize_text(masked: &str, pairs: &[(String, String)]) -> String {
    let mut out = masked.to_string();
    for (placeholder, original) in pairs {
        out = out.replace(placeholder, original);
    }
    out
}

fn replace_case_insensitive(
    text: &str,
    term: &str,
    category: &str,
    state: &mut MaskState,
) -> String {
    let needle_lower = term.to_lowercase();
    let mut out = String::with_capacity(text.len());
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let term_len = term.chars().count();
    let mut i = 0;

    while i < chars.len() {
        if i + term_len <= chars.len() {
            let start_byte = chars[i].0;
            let end_byte = if i + term_len < chars.len() {
                chars[i + term_len].0
            } else {
                text.len()
            };
            let slice = &text[start_byte..end_byte];
            if slice.to_lowercase() == needle_lower {
                out.push_str(&state.token_for(category, &needle_lower));
                i += term_len;
                continue;
            }
        }
        out.push(chars[i].1);
        i += 1;
    }
    out
}

fn mask_ibans(text: &str, state: &mut MaskState) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;

    while i < bytes.len() {
        if i + 26 <= bytes.len()
            && (bytes[i] == b'T' || bytes[i] == b't')
            && (bytes[i + 1] == b'R' || bytes[i + 1] == b'r')
            && bytes[i + 2].is_ascii_digit()
        {
            let mut j = i + 2;
            let mut digits = 0usize;
            let mut compact = String::from("TR");
            while j < bytes.len() && digits < 24 {
                if bytes[j].is_ascii_digit() {
                    compact.push(bytes[j] as char);
                    digits += 1;
                    j += 1;
                } else if bytes[j] == b' ' {
                    j += 1;
                } else {
                    break;
                }
            }
            if digits == 24 && (j == bytes.len() || !bytes[j].is_ascii_alphanumeric()) {
                out.push_str(&state.token_for("iban", &compact));
                i = j;
                continue;
            }
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn mask_emails(text: &str, state: &mut MaskState) -> String {
    let mut out = String::with_capacity(text.len());
    let mut iter = text.char_indices().peekable();
    while let Some((start, ch)) = iter.next() {
        let is_ws = ch.is_whitespace();
        let mut end = start + ch.len_utf8();
        while let Some(&(next_idx, next_ch)) = iter.peek() {
            if next_ch.is_whitespace() != is_ws {
                break;
            }
            iter.next();
            end = next_idx + next_ch.len_utf8();
        }
        let chunk = &text[start..end];
        if is_ws {
            out.push_str(chunk);
            continue;
        }
        let trimmed = chunk.trim_matches(|c: char| {
            matches!(c, ',' | ';' | ':' | '(' | ')' | '[' | ']' | '<' | '>' | '"' | '\'')
        });
        let prefix_len = chunk.find(trimmed).unwrap_or(0);
        let suffix = &chunk[prefix_len + trimmed.len()..];
        let trimmed = trimmed.trim_end_matches('.');
        let trail_dots = chunk.len() - prefix_len - suffix.len() - trimmed.len();
        if is_email(trimmed) {
            out.push_str(&chunk[..prefix_len]);
            out.push_str(&state.token_for("email", &trimmed.to_ascii_lowercase()));
            for _ in 0..trail_dots {
                out.push('.');
            }
            out.push_str(suffix);
        } else {
            out.push_str(chunk);
        }
    }
    out
}

fn is_email(candidate: &str) -> bool {
    let Some((local, domain)) = candidate.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && !domain.contains('@')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && candidate.chars().all(|c| c.is_ascii_graphic())
}

fn mask_tckn(text: &str, state: &mut MaskState) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let run = &text[start..i];
            let prev_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
            let next_ok = i == bytes.len() || !bytes[i].is_ascii_alphanumeric();
            if prev_ok && next_ok && is_valid_tckn(run) {
                out.push_str(&state.token_for("tckn", run));
            } else {
                out.push_str(run);
            }
        } else {
            let ch = text[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn mask_phones(text: &str, state: &mut MaskState) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;

    while i < bytes.len() {
        let starts_plus90 = i + 3 < bytes.len() && &bytes[i..i + 3] == b"+90";
        let starts_zero = bytes[i] == b'0' && i + 1 < bytes.len();
        if (starts_plus90 || starts_zero)
            && (i == 0 || !bytes[i - 1].is_ascii_digit())
        {
            let mut j = if starts_plus90 { i + 3 } else { i + 1 };
            let mut digits = String::new();
            while j < bytes.len() && digits.len() < 10 {
                if bytes[j].is_ascii_digit() {
                    digits.push(bytes[j] as char);
                    j += 1;
                } else if matches!(bytes[j], b' ' | b'-' | b'(' | b')') {
                    j += 1;
                } else {
                    break;
                }
            }
            if digits.len() == 10
                && digits.starts_with(['5', '2', '3', '4'])
                && (j == bytes.len() || !bytes[j].is_ascii_digit())
            {
                out.push_str(&state.token_for("phone", &format!("0{}", digits)));
                i = j;
                continue;
            }
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn split_line_tokens(line: &str) -> (&str, Vec<(&str, &str)>) {
    let mut iter = line.char_indices().peekable();
    let mut leading_end = 0;
    while let Some(&(idx, ch)) = iter.peek() {
        if ch != ' ' && ch != '\t' {
            break;
        }
        iter.next();
        leading_end = idx + ch.len_utf8();
    }
    let leading = &line[..leading_end];
    let mut tokens = Vec::new();
    while let Some((start, _)) = iter.next() {
        let mut word_end = start + line[start..].chars().next().unwrap().len_utf8();
        while let Some(&(idx, ch)) = iter.peek() {
            if ch == ' ' || ch == '\t' {
                break;
            }
            iter.next();
            word_end = idx + ch.len_utf8();
        }
        let mut ws_end = word_end;
        while let Some(&(idx, ch)) = iter.peek() {
            if ch != ' ' && ch != '\t' {
                break;
            }
            iter.next();
            ws_end = idx + ch.len_utf8();
        }
        tokens.push((&line[start..word_end], &line[word_end..ws_end]));
    }
    (leading, tokens)
}

fn mask_plates(text: &str, state: &mut MaskState) -> String {
    let mut out = String::with_capacity(text.len());
    for segment in text.split_inclusive('\n') {
        let (body, ending) = if let Some(stripped) = segment.strip_suffix("\r\n") {
            (stripped, "\r\n")
        } else if let Some(stripped) = segment.strip_suffix('\n') {
            (stripped, "\n")
        } else {
            (segment, "")
        };
        let (leading, tokens) = split_line_tokens(body);
        out.push_str(leading);
        let mut i = 0;
        while i < tokens.len() {
            if i + 2 < tokens.len() {
                let raw1 = tokens[i].0;
                let p1 = raw1.trim_start_matches(['(', '[', '"', '\'']);
                let lead_punct = &raw1[..raw1.len() - p1.len()];
                let p2 = tokens[i + 1].0;
                let raw3 = tokens[i + 2].0;
                let p3 = raw3.trim_end_matches([',', '.', ';', ':', ')', ']', '"', '\'']);
                let trail_punct = &raw3[p3.len()..];
                if is_plate_parts(p1, p2, p3) {
                    let norm = format!("{} {} {}", p1, p2, p3);
                    out.push_str(lead_punct);
                    out.push_str(&state.token_for("plate", &norm));
                    out.push_str(trail_punct);
                    out.push_str(tokens[i + 2].1);
                    i += 3;
                    continue;
                }
            }
            out.push_str(tokens[i].0);
            out.push_str(tokens[i].1);
            i += 1;
        }
        out.push_str(ending);
    }
    out
}

fn is_plate_parts(city: &str, letters: &str, digits: &str) -> bool {
    let Ok(code) = city.parse::<u8>() else {
        return false;
    };
    city.len() == 2
        && (1..=81).contains(&code)
        && (1..=3).contains(&letters.len())
        && letters.bytes().all(|b| b.is_ascii_uppercase())
        && (2..=4).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit())
}
