use serde::{Deserialize, Serialize};

use crate::core::legal_intel::citations::{extract_internal_citations, CitationEdge};
use crate::core::rag::hybrid::tr_lowercase;
use crate::core::search::query_analyzer::analyze_query;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedClaim {
    pub index: usize,
    pub section: String,
    pub claim_type: String,
    pub text: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpposingBriefAnalysis {
    pub claims: Vec<ParsedClaim>,
    pub citations: Vec<CitationEdge>,
    pub statutes: Vec<String>,
    pub global_warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimResponseRow {
    pub index: usize,
    pub claim_text: String,
    pub stance: String,
    pub response_note: String,
    pub linked_evidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CitationAuditStatus {
    pub citation: String,
    pub chamber: String,
    pub ref_no: String,
    pub status: String,
    pub status_label: String,
    pub outcome_label: Option<String>,
    pub note: String,
    pub evidence_quote: Option<String>,
}

/// Karşı taraf dilekçesini bölüm ve madde bazlı parçalayarak usuli riskleri işaretler.
pub fn parse_opposing_brief(text: &str, is_post_preliminary: bool) -> OpposingBriefAnalysis {
    let mut section = "genel".to_string();
    let mut claims = Vec::new();
    let mut global_warnings = Vec::new();
    let mut idx = 0usize;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let low = tr_lowercase(line);
        if let Some(new_sec) = detect_section(&low) {
            section = new_sec.to_string();
            continue;
        }
        let clean = strip_list_marker(line);
        if clean.chars().count() < 25 {
            continue;
        }
        idx += 1;
        let clow = tr_lowercase(clean);
        let claim_type = classify_claim(&clow, &section);
        let mut warnings = Vec::new();

        if claim_type == "ilk_itiraz" {
            warnings.push(
                "HMK m. 116 ilk itiraz: yalnız cevap süresinde ileri sürülebilir; sonradan ileri sürülmüşse hak düşümü itirazı yapın."
                    .to_string(),
            );
        }
        if claim_type == "delil_somutlastirma" {
            warnings.push(
                "HMK m. 194 somutlaştırma eksikliği: hangi vakıanın hangi somut delille ispatlanacağı belirtilmemiş."
                    .to_string(),
            );
        }
        if is_post_preliminary && claim_type == "vakia" {
            warnings.push(
                "HMK m. 141 uyarısı: muvafakat veya ıslah yoksa iddia/savunmanın genişletilmesi yasağı itirazı ileri sürülebilir."
                    .to_string(),
            );
        }
        claims.push(ParsedClaim {
            index: idx,
            section: section.clone(),
            claim_type: claim_type.to_string(),
            text: clean.chars().take(600).collect(),
            warnings,
        });
    }

    let citations = extract_internal_citations("karsi_dilekce", text);
    let statutes: Vec<String> = analyze_query(&crate::utils::truncate_text(text, 4000))
        .statutes
        .into_iter()
        .map(|s| match s.article {
            Some(a) => format!("{} {}", s.code, a),
            None => s.code,
        })
        .collect();

    if claims.iter().any(|c| c.claim_type == "ilk_itiraz") {
        global_warnings.push("Dilekçede HMK m. 116 ilk itiraz tespit edildi; süresinde olup olmadığını kontrol edin.".to_string());
    }
    if is_post_preliminary && claims.iter().any(|c| c.claim_type == "vakia") {
        global_warnings.push("Ön inceleme sonrası vakıa eklendiyse HMK m. 141 muvafakat vermeme beyanınızı tutanağa geçirtin.".to_string());
    }

    OpposingBriefAnalysis {
        claims,
        citations,
        statutes,
        global_warnings,
    }
}

/// Cevapsız iddia sayısı sıfır olmadan cevap dilekçesi iskeletinin dışa aktarımını engeller.
pub fn build_rebuttal_export_skeleton(rows: &[ClaimResponseRow]) -> Result<String, String> {
    let unanswered = rows
        .iter()
        .filter(|r| {
            let s = r.stance.trim();
            s.is_empty() || s == "yanitsiz"
        })
        .count();
    if unanswered > 0 {
        return Err(format!(
            "Dışa aktarım engellendi: {unanswered} adet cevapsız iddia var. Her iddiayı yanıtlayın veya 'Bilerek Geçildi' işaretleyin."
        ));
    }

    let mut out = String::from("CEVAP / BEYAN DİLEKÇESİ İSKELETİ\n\n");
    out.push_str("I. AÇIKLAMALAR VE KARŞI İDDİALARA YANITLAR\n\n");
    for r in rows {
        let stance_label = match r.stance.as_str() {
            "inkar" => "AÇIKÇA İNKÂR",
            "kabul" => "KABUL",
            "kismen" => "KISMEN KABUL / İNKÂR",
            "bilgimiz_yok" => "BİLGİ SAHİBİ DEĞİLİZ",
            "bilerek_gecildi" => "BİLEREK GEÇİLDİ (NOT)",
            _ => r.stance.as_str(),
        };
        let snippet: String = r.claim_text.chars().take(120).collect();
        out.push_str(&format!("{}. [{}] Karşı İddia: \"{}\"\n", r.index, stance_label, snippet));
        if !r.response_note.trim().is_empty() {
            out.push_str(&format!("   Yanıtımız: {}\n", r.response_note.trim()));
        }
        if !r.linked_evidence.trim().is_empty() {
            out.push_str(&format!("   Dayanak Delil: {}\n", r.linked_evidence.trim()));
        }
        out.push('\n');
    }
    out.push_str("II. HUKUKİ SEBEPLER VE DELİLLER\nHMK, TBK ve ilgili mevzuat.\n");
    Ok(out)
}

fn detect_section(low: &str) -> Option<&'static str> {
    if low.len() > 60 {
        return None;
    }
    if low.contains("açıklamalar") || low.contains("aciklamalar") {
        Some("aciklamalar")
    } else if low.contains("hukuki sebep") || low.contains("hukuki neden") {
        Some("hukuki_sebepler")
    } else if low.contains("deliller") {
        Some("deliller")
    } else if low.contains("sonuç ve istem") || low.contains("sonuc ve istem") {
        Some("sonuc")
    } else {
        None
    }
}

fn strip_list_marker(line: &str) -> &str {
    let digits: usize = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if (1..=2).contains(&digits) {
        let after = &line[digits..];
        if let Some(rest) = after
            .strip_prefix('.')
            .or_else(|| after.strip_prefix('-'))
            .or_else(|| after.strip_prefix(')'))
        {
            return rest.trim();
        }
    }
    line
}

fn classify_claim(low: &str, section: &str) -> &'static str {
    if low.contains("yetkisizlik") || low.contains("tahkim itiraz") || low.contains("iş bölümü") {
        return "ilk_itiraz";
    }
    if low.contains("görevsizlik")
        || low.contains("husumet")
        || low.contains("arabuluculuk")
        || low.contains("hukuki yarar")
        || low.contains("kesin hüküm")
    {
        return "dava_sarti";
    }
    if low.contains("zamanaşımı") || low.contains("takas") || low.contains("mahsup") {
        return "defi";
    }
    if low.contains("her türlü yasal delil") || low.contains("sair deliller") {
        return "delil_somutlastirma";
    }
    if section == "hukuki_sebepler" {
        return "hukuki";
    }
    "vakia"
}
