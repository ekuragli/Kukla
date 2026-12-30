use serde::{Deserialize, Serialize};

use crate::core::anonymizer::anonymize_text;

use super::contradictions::ContradictionFinding;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HearingBrief {
    pub folder_title: String,
    pub court_info: String,
    pub esas_no: String,
    pub client_display: String,
    pub low_pii_mode: bool,
    pub open_deadlines: Vec<String>,
    pub open_directives: Vec<String>,
    pub key_precedents: Vec<String>,
    pub unanswered_claims: usize,
    pub contradictions: Vec<ContradictionFinding>,
    pub courtroom_requests: Vec<String>,
    pub printable_text: String,
}

pub fn mask_to_initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().next().map(|c| format!("{}.", c.to_uppercase())))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn default_courtroom_requests() -> Vec<String> {
    vec![
        "İddia ve savunmanın genişletilmesine açıkça muvafakat etmiyoruz.".to_string(),
        "Aleyhe hususları kabul etmiyoruz, yazılı beyanlarımızı tekrar ederiz.".to_string(),
        "Bilirkişi raporuna itirazlarımızın değerlendirilerek ek/yeni rapor alınmasını talep ederiz.".to_string(),
        "Cevabı gelmeyen müzekkerelerin tekidini talep ederiz.".to_string(),
        "Tanık listemizdeki dinlenmeyen tanıkların celbini talep ederiz.".to_string(),
        "Islah / bedel artırım için süre talep ederiz.".to_string(),
    ]
}

#[allow(clippy::too_many_arguments)]
pub fn compile_hearing_brief(
    folder_title: &str,
    court_info: &str,
    esas_no: &str,
    client_name: &str,
    low_pii_mode: bool,
    open_deadlines: Vec<String>,
    open_directives: Vec<String>,
    key_precedents: Vec<String>,
    unanswered_claims: usize,
    contradictions: Vec<ContradictionFinding>,
) -> HearingBrief {
    let client_display = if low_pii_mode {
        mask_to_initials(client_name)
    } else {
        client_name.to_string()
    };
    let courtroom_requests = default_courtroom_requests();

    let mut text = String::new();
    text.push_str(&format!("DURUŞMA HAZIRLIK FÖYÜ (ÇEVRİMDIŞI)\n{}\n", "=".repeat(42)));
    text.push_str(&format!("Dosya: {folder_title}\n"));
    if !court_info.is_empty() {
        text.push_str(&format!("Mahkeme: {court_info}\n"));
    }
    if !esas_no.is_empty() {
        text.push_str(&format!("Esas No: {esas_no}\n"));
    }
    if !client_display.is_empty() {
        text.push_str(&format!("Müvekkil: {client_display}\n"));
    }
    text.push_str(&format!("Cevapsız Karşı İddia: {unanswered_claims}\n\n"));

    append_section(&mut text, "1. AÇIK SÜRELER", &open_deadlines);
    append_section(&mut text, "2. AÇIK ARA KARARLAR", &open_directives);
    append_section(&mut text, "3. KİLİT EMSAL KARARLAR", &key_precedents);
    if !contradictions.is_empty() {
        text.push_str("4. TESPİT EDİLEN ÇELİŞKİLER / SORULAR\n");
        for (i, c) in contradictions.iter().take(5).enumerate() {
            text.push_str(&format!("  {}. [{}] {}\n", i + 1, c.topic, c.suggested_question));
        }
        text.push('\n');
    }
    append_section(&mut text, "5. TUTANAĞA GEÇİRTİLECEK TALEPLER", &courtroom_requests);

    let printable_text = if low_pii_mode {
        anonymize_text(&text, &[]).masked_text
    } else {
        text
    };

    HearingBrief {
        folder_title: folder_title.to_string(),
        court_info: court_info.to_string(),
        esas_no: esas_no.to_string(),
        client_display,
        low_pii_mode,
        open_deadlines,
        open_directives,
        key_precedents,
        unanswered_claims,
        contradictions,
        courtroom_requests,
        printable_text,
    }
}

fn append_section(out: &mut String, title: &str, items: &[String]) {
    out.push_str(&format!("{title}\n"));
    if items.is_empty() {
        out.push_str("  - Kayıt yok.\n");
    } else {
        for item in items.iter().take(8) {
            out.push_str(&format!("  - {item}\n"));
        }
    }
    out.push('\n');
}
