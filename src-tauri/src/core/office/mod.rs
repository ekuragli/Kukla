use serde::{Deserialize, Serialize};

use crate::db::sqlite::{
    CaseDeadline, CaseDecisionLink, CaseExpense, CaseExpenseSummary, CaseFolder,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub date: String,
    pub event: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceItem {
    pub code: String,
    pub label: String,
    pub basis: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineEvidenceOutput {
    pub timeline: Vec<TimelineEvent>,
    pub evidence: Vec<EvidenceItem>,
}

/// Müvekkile gönderilebilecek sade dilli durum özeti metni üretir.
pub fn build_client_status_report(
    folder: &CaseFolder,
    decisions: &[CaseDecisionLink],
    deadlines: &[CaseDeadline],
    summary: &CaseExpenseSummary,
) -> String {
    let mut lines = Vec::new();
    lines.push("MÜVEKKİL DOSYA DURUM ÖZETİ".to_string());
    lines.push("=".repeat(36));
    lines.push(format!("Dosya: {}", folder.title));
    if !folder.client_name.trim().is_empty() {
        lines.push(format!("Müvekkil: {}", folder.client_name));
    }
    if !folder.court_info.trim().is_empty() || !folder.esas_no.trim().is_empty() {
        lines.push(format!(
            "Mahkeme / Esas: {} {}",
            folder.court_info.trim(),
            if folder.esas_no.trim().is_empty() {
                String::new()
            } else {
                format!("(E. {})", folder.esas_no.trim())
            }
        ));
    }
    lines.push(String::new());

    lines.push("GÜNCEL NOTLAR".to_string());
    if folder.notes.trim().is_empty() {
        lines.push("Dosyaya ilişkin ek not henüz girilmemiştir.".to_string());
    } else {
        lines.push(folder.notes.trim().to_string());
    }
    lines.push(String::new());

    let open_deadlines: Vec<_> = deadlines.iter().filter(|d| !d.done).collect();
    lines.push(format!("YAKLAŞAN TARİHLER ({})", open_deadlines.len()));
    if open_deadlines.is_empty() {
        lines.push("- Bekleyen duruşma veya kesin süre kaydı bulunmamaktadır.".to_string());
    } else {
        for dl in open_deadlines {
            lines.push(format!("- {} · {}", dl.due_date, dl.title));
        }
    }
    lines.push(String::new());

    let lehe = decisions.iter().filter(|d| d.stance == "lehe").count();
    let aleyhe = decisions.iter().filter(|d| d.stance == "aleyhe").count();
    lines.push(format!(
        "EMSAL KARAR DEĞERLENDİRMESİ: Toplam {} karar (Lehe: {}, Aleyhe: {})",
        decisions.len(),
        lehe,
        aleyhe
    ));
    lines.push(String::new());

    lines.push("MASRAF VE AVANS ÖZETİ".to_string());
    lines.push(format!("- Toplam Alınan (Avans/Tahsilat): {:.2} TL", summary.total_income_tl));
    lines.push(format!("- Toplam Yapılan Masraf/Harç: {:.2} TL", summary.total_expense_tl));
    lines.push(format!("- Kalan Bakiye: {:.2} TL", summary.balance_tl));
    lines.push(String::new());
    lines.push("Bu bilgilendirme notu avukat kontrolü sonrası paylaşım için hazırlanmıştır.".to_string());

    lines.join("\n")
}

/// Dosya notları ve karar tarihlerinden kronoloji ile HMK m. 119/1-f delil listesi üretir.
pub fn extract_timeline_and_evidence(
    folder: &CaseFolder,
    decisions: &[CaseDecisionLink],
) -> TimelineEvidenceOutput {
    let mut timeline = Vec::new();
    for line in folder.notes.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(date) = extract_first_date(trimmed) {
            timeline.push(TimelineEvent {
                date,
                event: trimmed.to_string(),
                source: "Dosya Notu".to_string(),
            });
        }
    }

    let mut evidence = Vec::new();
    for (idx, dec) in decisions.iter().enumerate() {
        if !dec.karar_tarihi.trim().is_empty() {
            timeline.push(TimelineEvent {
                date: dec.karar_tarihi.trim().to_string(),
                event: format!(
                    "{} E. {} / K. {} ({})",
                    dec.daire, dec.esas_no, dec.karar_no, dec.stance
                ),
                source: "Emsal Karar".to_string(),
            });
        }
        evidence.push(EvidenceItem {
            code: format!("Ek-{}", idx + 1),
            label: format!(
                "{} E. {} / K. {}",
                if dec.daire.is_empty() { &dec.source } else { &dec.daire },
                dec.esas_no,
                dec.karar_no
            ),
            basis: if dec.note.trim().is_empty() {
                "İçtihat dayanağı".to_string()
            } else {
                dec.note.trim().to_string()
            },
        });
    }

    timeline.sort_by(|a, b| a.date.cmp(&b.date));
    TimelineEvidenceOutput { timeline, evidence }
}

/// Masraf/avans defterini dışa aktarım için düzenli metne çevirir.
pub fn format_ledger_text(
    folder_title: &str,
    entries: &[CaseExpense],
    summary: &CaseExpenseSummary,
) -> String {
    let mut lines = Vec::new();
    lines.push(format!("MASRAF VE AVANS DEFTERİ — {}", folder_title));
    lines.push("=".repeat(44));
    for e in entries {
        let sign = if e.direction == "gelir" { "+" } else { "-" };
        lines.push(format!(
            "{} | {:<10} | {}{:>10.2} TL | {}",
            e.entry_date, e.category, sign, e.amount_tl, e.description
        ));
    }
    lines.push("-".repeat(44));
    lines.push(format!("Toplam Gelir/Avans: {:.2} TL", summary.total_income_tl));
    lines.push(format!("Toplam Gider/Masraf: {:.2} TL", summary.total_expense_tl));
    lines.push(format!("Bakiye: {:.2} TL", summary.balance_tl));
    lines.join("\n")
}

fn extract_first_date(text: &str) -> Option<String> {
    for raw in text.split_whitespace() {
        let tok = raw.trim_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != '-');
        let dot_parts: Vec<&str> = tok.split('.').collect();
        if dot_parts.len() == 3
            && dot_parts[0].len() == 2
            && dot_parts[1].len() == 2
            && dot_parts[2].len() == 4
            && dot_parts.iter().all(|p| p.chars().all(|c| c.is_ascii_digit()))
        {
            return Some(format!("{}-{}-{}", dot_parts[2], dot_parts[1], dot_parts[0]));
        }
        let dash_parts: Vec<&str> = tok.split('-').collect();
        if dash_parts.len() == 3
            && dash_parts[0].len() == 4
            && dash_parts[1].len() == 2
            && dash_parts[2].len() == 2
            && dash_parts.iter().all(|p| p.chars().all(|c| c.is_ascii_digit()))
        {
            return Some(tok.to_string());
        }
    }
    None
}
