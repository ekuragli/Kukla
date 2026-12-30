use serde::{Deserialize, Serialize};

use crate::core::legal_intel::citations::extract_char_window;
use crate::core::rag::hybrid::tr_lowercase;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoaAuthorityFlag {
    pub code: String,
    pub label: String,
    pub detected: bool,
    pub verified: bool,
    pub quote: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedPoa {
    pub notary_name: Option<String>,
    pub journal_no: Option<String>,
    pub issue_date: Option<String>,
    pub expiry_date: Option<String>,
    pub flags: Vec<PoaAuthorityFlag>,
}

const HMK74_RULES: &[(&str, &str, &[&str])] = &[
    ("sulh", "Sulh Olma", &["sulh"]),
    ("feragat", "Davadan Feragat", &["feragat"]),
    ("kabul", "Davayı Kabul", &["davayı kabul", "kabul etmeye"]),
    ("ibra", "İbra", &["ibra"]),
    ("ahzu_kabz", "Ahzu Kabz (Tahsil/Alma)", &["ahzu kabz", "ahz-u kabz", "parayı almaya"]),
    ("bosanma", "Boşanma (Kişiye Bağlı)", &["boşanma", "bosanma"]),
    ("tahkim", "Tahkim / Hakem Sözleşmesi", &["tahkim", "hakem"]),
    ("haciz_fekki", "Haciz Fekki", &["haciz fekki", "haczi kaldırmaya"]),
    ("tevkil", "Tevkil (Başkasını Vekil Tayin)", &["tevkil", "başkasını da tevkil"]),
    (
        "istinaf_temyiz_feragat",
        "İstinaf/Temyizden Feragat",
        &["istinaf ve temyizden feragat", "temyizden feragat", "kanun yollarından feragat"],
    ),
    ("yemin", "Yemin Teklifi / Kabulü", &["yemin teklif", "yemini kabul"]),
];

pub fn parse_poa_text(text: &str) -> ParsedPoa {
    let lower = tr_lowercase(text);
    let notary_name = text
        .lines()
        .map(str::trim)
        .find(|l| tr_lowercase(l).contains("noter"))
        .map(|l| l.chars().take(100).collect());
    let journal_no = extract_after_keyword(text, "yevmiye");
    let issue_date = first_iso_date(text);
    let expiry_date = text
        .lines()
        .find(|l| {
            let ll = tr_lowercase(l);
            ll.contains("tarihine kadar geçerli") || ll.contains("geçerlilik")
        })
        .and_then(first_iso_date);

    let flags = HMK74_RULES
        .iter()
        .map(|(code, label, needles)| {
            let pos = needles.iter().filter_map(|n| lower.find(n)).min();
            let quote = pos.map(|lp| {
                let orig = map_lower_offset(text, lp);
                extract_char_window(text, orig, 45, 70)
            });
            PoaAuthorityFlag {
                code: (*code).to_string(),
                label: (*label).to_string(),
                detected: pos.is_some(),
                verified: false,
                quote,
            }
        })
        .collect();

    ParsedPoa {
        notary_name,
        journal_no,
        issue_date,
        expiry_date,
        flags,
    }
}

/// Dilekçe taslağında HMK m. 74 özel yetki gerektiren işlem geçiyorsa,
/// vekaletnamede doğrulanmış yetki olup olmadığını denetler.
pub fn check_draft_poa_requirements(draft_text: &str, flags: &[PoaAuthorityFlag]) -> Vec<String> {
    let low = tr_lowercase(draft_text);
    let checks: &[(&str, &[&str], &str)] = &[
        ("feragat", &["feragat ediyoruz", "davadan feragat"], "Davadan Feragat"),
        ("sulh", &["sulh olduk", "sulh protokolü"], "Sulh Olma"),
        ("kabul", &["davayı kabul ediyoruz"], "Davayı Kabul"),
        ("ibra", &["ibra ediyoruz", "ibra edilmiştir"], "İbra"),
        ("haciz_fekki", &["haciz fekki", "haczin fekki"], "Haciz Fekki"),
        ("bosanma", &["boşanmalarına karar", "boşanma davası"], "Boşanma"),
        ("tahkim", &["tahkim yargılaması", "hakem tayini"], "Tahkim"),
    ];
    let mut warnings = Vec::new();
    for (code, needles, label) in checks {
        if needles.iter().any(|n| low.contains(n)) {
            let ok = flags.iter().any(|f| f.code == *code && f.verified);
            if !ok {
                warnings.push(format!(
                    "HMK m. 74 uyarısı: dilekçede '{label}' işlemi geçiyor; vekaletnamede avukat onaylı özel yetki bulunamadı."
                ));
            }
        }
    }
    warnings
}

fn extract_after_keyword(text: &str, kw: &str) -> Option<String> {
    let low = tr_lowercase(text);
    let lp = low.find(kw)?;
    let orig = map_lower_offset(text, lp);
    let slice = &text[orig..];
    slice
        .split_whitespace()
        .skip(1)
        .take(3)
        .find(|t| t.chars().any(|c| c.is_ascii_digit()))
        .map(|t| t.trim_matches(|c: char| !c.is_ascii_digit()).to_string())
        .filter(|s| !s.is_empty())
}

fn first_iso_date(text: &str) -> Option<String> {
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
