use serde::{Deserialize, Serialize};

use crate::core::rag::hybrid::tr_lowercase;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DocumentHeader {
    pub court_name: Option<String>,
    pub esas_no: Option<String>,
    pub karar_no: Option<String>,
    pub doc_date: Option<String>,
    pub parties: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedDirective {
    pub clause_no: String,
    pub actor: String,
    pub is_peremptory: bool,
    pub duration_amount: Option<u32>,
    pub duration_unit: Option<String>,
    pub required_amount_tl: Option<String>,
    pub tefhim_detected: bool,
    pub hearing_date: Option<String>,
    pub verbatim_quote: String,
}

pub fn classify_document_kind(text: &str, file_name: &str) -> &'static str {
    let head: String = text.chars().take(1500).collect();
    let low = format!("{} {}", tr_lowercase(&head), tr_lowercase(file_name));
    if low.contains("tensip") { return "tensip_zapti"; }
    if low.contains("duruşma tutanağı") || low.contains("durusma tutanagi") || low.contains("celse") {
        return "durusma_tutanagi";
    }
    if low.contains("bilirkişi raporu") || low.contains("bilirkisi raporu") || low.contains("ek rapor") {
        return "bilirkisi_raporu";
    }
    if low.contains("gerekçeli karar") || low.contains("gerekceli karar") {
        return "gerekceli_karar";
    }
    if low.contains("ödeme emri") || low.contains("icra emri") || low.contains("örnek no: 7") {
        return "odeme_emri";
    }
    if low.contains("tebliğ mazbatası") || low.contains("e-tebligat") || low.contains("uets") {
        return "tebligat_mazbatasi";
    }
    if low.contains("vekaletname") || low.contains("vekâletname") {
        return "vekaletname";
    }
    if low.contains("cevap dilekçesi") || low.contains("cevap dilekcesi") {
        return "cevap_dilekcesi";
    }
    if low.contains("dava dilekçesi") || low.contains("dava dilekcesi") {
        return "dava_dilekcesi";
    }
    "diger"
}

pub fn classify_sensitivity(text: &str) -> &'static str {
    let low = tr_lowercase(text);
    const SPECIAL: &[&str] = &[
        "adli tıp", "epikriz", "maluliyet", "sağlık kurulu", "sabıka",
        "adli sicil", "psikiyatri", "biyometrik", "dna", "tıbbi rapor",
    ];
    if SPECIAL.iter().any(|k| low.contains(k)) {
        return "ozel_nitelikli";
    }
    if low.contains("ticari sır") || low.contains("müvekkil sırrı") || low.contains("gizli bilgi") {
        return "muvekkil_sirri";
    }
    "genel"
}

pub fn extract_document_header(text: &str) -> DocumentHeader {
    let mut header = DocumentHeader::default();
    for line in text.lines().take(50) {
        let trimmed = line.trim();
        if trimmed.is_empty() { continue; }
        let low = tr_lowercase(trimmed);
        if header.court_name.is_none() && (low.contains("mahkemesi") || low.contains("icra dairesi")) {
            header.court_name = Some(trimmed.chars().take(120).collect());
        }
        if header.esas_no.is_none() && low.contains("esas") {
            header.esas_no = first_year_slash(trimmed);
        }
        if header.karar_no.is_none() && low.contains("karar") && !low.contains("ara karar") {
            header.karar_no = first_year_slash(trimmed);
        }
        if header.doc_date.is_none() {
            header.doc_date = first_tr_date_iso(trimmed);
        }
        for (prefix, role) in [
            ("davacı", "davaci"),
            ("davalı", "davali"),
            ("alacaklı", "alacakli"),
            ("borçlu", "borclu"),
        ] {
            if low.starts_with(prefix) && trimmed.contains(':') {
                if let Some((_, val)) = trimmed.split_once(':') {
                    let name = val.trim();
                    if name.chars().count() >= 3 && !name.starts_with('[') {
                        header.parties.push((role.to_string(), name.chars().take(100).collect()));
                    }
                }
            }
        }
    }
    header
}

pub fn extract_interim_directives(text: &str) -> Vec<ExtractedDirective> {
    let low = tr_lowercase(text);
    let tefhim_global = low.contains("yüzlerine karşı") || low.contains("tefhim");
    let block_start = ["ara karar", "gereği düşünüldü", "tensip kararı"]
        .iter()
        .filter_map(|m| low.find(m))
        .min();
    let Some(lower_pos) = block_start else {
        return Vec::new();
    };
    let byte_start = map_lower_offset(text, lower_pos);
    let block = &text[byte_start..];
    let mut clauses: Vec<(String, String)> = Vec::new();
    let mut cur_no = String::new();
    let mut cur_buf = String::new();

    for line in block.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() { continue; }
        if let Some((num, rest)) = split_numbered_clause(trimmed) {
            if !cur_buf.is_empty() {
                clauses.push((cur_no.clone(), cur_buf.trim().to_string()));
            }
            cur_no = num;
            cur_buf = rest.to_string();
        } else if !cur_no.is_empty() {
            cur_buf.push(' ');
            cur_buf.push_str(trimmed);
        }
    }
    if !cur_buf.is_empty() {
        clauses.push((cur_no, cur_buf.trim().to_string()));
    }

    let mut out = Vec::new();
    for (clause_no, body) in clauses {
        let clow = tr_lowercase(&body);
        let is_peremptory = clow.contains("kesin süre")
            || clow.contains("kesin mehil")
            || clow.contains("vazgeçmiş sayılacağ")
            || clow.contains("yokmuş gibi");
        let duration = extract_duration(&clow);
        let required_amount_tl = extract_tl_amount(&body);
        let hearing_date = if clow.contains("duruşma") || clow.contains("celse") {
            first_tr_date_iso(&body)
        } else {
            None
        };
        if !is_peremptory && duration.is_none() && required_amount_tl.is_none() && hearing_date.is_none() {
            continue;
        }
        let actor = if clow.contains("davacı vekil") || clow.contains("davacı taraf") {
            "davaci_vekili"
        } else if clow.contains("davalı vekil") || clow.contains("davalı taraf") {
            "davali_vekili"
        } else if clow.contains("bilirkişi") {
            "bilirkisi"
        } else if clow.contains("müzekkere") {
            "muzekkere"
        } else {
            "genel"
        };
        let quote: String = body.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(220).collect();
        out.push(ExtractedDirective {
            clause_no,
            actor: actor.to_string(),
            is_peremptory,
            duration_amount: duration.map(|(a, _)| a),
            duration_unit: duration.map(|(_, u)| u.to_string()),
            required_amount_tl,
            tefhim_detected: tefhim_global,
            hearing_date,
            verbatim_quote: quote,
        });
    }
    out
}

fn split_numbered_clause(line: &str) -> Option<(String, &str)> {
    let digits: String = line.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || digits.len() > 2 {
        return None;
    }
    let after = &line[digits.len()..];
    let rest = after
        .strip_prefix('-')
        .or_else(|| after.strip_prefix('.'))
        .or_else(|| after.strip_prefix(')'))?;
    Some((digits, rest.trim()))
}

fn extract_duration(low: &str) -> Option<(u32, &'static str)> {
    const PATTERNS: &[(&str, u32, &str)] = &[
        ("2 haftalık", 2, "weeks"), ("iki haftalık", 2, "weeks"),
        ("2 hafta", 2, "weeks"), ("iki hafta", 2, "weeks"),
        ("1 haftalık", 1, "weeks"), ("bir haftalık", 1, "weeks"),
        ("1 hafta", 1, "weeks"), ("bir hafta", 1, "weeks"),
        ("30 günlük", 30, "days"), ("otuz günlük", 30, "days"),
        ("30 gün", 30, "days"), ("15 günlük", 15, "days"), ("15 gün", 15, "days"),
        ("10 günlük", 10, "days"), ("10 gün", 10, "days"),
        ("7 günlük", 7, "days"), ("yedi günlük", 7, "days"), ("7 gün", 7, "days"),
        ("1 aylık", 1, "months"), ("bir aylık", 1, "months"), ("1 ay", 1, "months"),
    ];
    for (needle, amount, unit) in PATTERNS {
        if low.contains(needle) {
            return Some((*amount, *unit));
        }
    }
    None
}

fn extract_tl_amount(text: &str) -> Option<String> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    for i in 0..tokens.len().saturating_sub(1) {
        let unit = tr_lowercase(tokens[i + 1]).trim_matches(|c: char| !c.is_alphanumeric()).to_string();
        if matches!(unit.as_str(), "tl" | "try" | "lira" | "lirası") {
            let num = tokens[i].trim_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != ',');
            if num.chars().any(|c| c.is_ascii_digit()) {
                return Some(format!("{num} TL"));
            }
        }
    }
    None
}

fn first_year_slash(text: &str) -> Option<String> {
    for tok in text.split_whitespace() {
        let clean = tok.trim_matches(|c: char| !c.is_ascii_digit() && c != '/');
        if let Some((y, n)) = clean.split_once('/') {
            if y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()) && !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) {
                return Some(format!("{y}/{n}"));
            }
        }
    }
    None
}

fn first_tr_date_iso(text: &str) -> Option<String> {
    for tok in text.split_whitespace() {
        let clean = tok.trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
        let parts: Vec<&str> = clean.split('.').collect();
        if parts.len() == 3 && parts[2].len() == 4 {
            if let (Ok(d), Ok(m), Ok(y)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>(), parts[2].parse::<i32>()) {
                if let Some(date) = chrono::NaiveDate::from_ymd_opt(y, m, d) {
                    return Some(date.format("%Y-%m-%d").to_string());
                }
            }
        }
    }
    None
}

fn map_lower_offset(original: &str, lower_byte_pos: usize) -> usize {
    let mut acc = 0usize;
    for (orig_byte, ch) in original.char_indices() {
        if acc >= lower_byte_pos { return orig_byte; }
        acc += tr_lowercase(&ch.to_string()).len();
    }
    original.len()
}
