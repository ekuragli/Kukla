use serde::{Deserialize, Serialize};

use crate::core::calculators::fees::{calculate_fees, FeesInput};
use crate::core::calculators::labor::{calculate_labor, round2, LaborInput, LaborResult};
use crate::core::calculators::rates::LegalRates;
use crate::core::legal_intel::citations::extract_char_window;
use crate::core::legal_intel::reversal_atlas::{extract_reversal_reasons, ReversalReasonHit};
use crate::core::rag::hybrid::tr_lowercase;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LegalOverreachFlag {
    pub pattern: String,
    pub quote: String,
    pub advice: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpertFigureDelta {
    pub label: String,
    pub reported_tl: f64,
    pub recalculated_tl: f64,
    pub delta_tl: f64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpertAuditInput {
    pub report_text: String,
    #[serde(default)]
    pub start_date: Option<String>,
    #[serde(default)]
    pub end_date: Option<String>,
    #[serde(default)]
    pub gross_monthly_tl: Option<f64>,
    #[serde(default)]
    pub unused_leave_days: Option<u32>,
    #[serde(default)]
    pub reported_severance_tl: Option<f64>,
    #[serde(default)]
    pub reported_notice_tl: Option<f64>,
    pub reported_total_tl: f64,
    pub claimed_amount_tl: f64,
    pub court_kind: String,
    #[serde(default)]
    pub is_belirsiz_alacak: bool,
    #[serde(default)]
    pub previous_root_total_tl: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpertAuditReport {
    pub overreach_flags: Vec<LegalOverreachFlag>,
    pub extracted_tl_mentions: Vec<f64>,
    pub recalculated_labor: Option<LaborResult>,
    pub deltas: Vec<ExpertFigureDelta>,
    pub root_vs_supplement_delta_tl: Option<f64>,
    pub amendment_delta_tl: f64,
    pub amendment_mode: String,
    pub amendment_fee_tl: f64,
    pub warnings: Vec<String>,
    pub reversal_hooks: Vec<ReversalReasonHit>,
    pub draft_skeleton: String,
}

const OVERREACH_PATTERNS: &[&str] = &[
    "fesih haklıdır",
    "haklı fesih",
    "davalı kusurludur",
    "davalı sorumludur",
    "davanın reddi gerekir",
    "davanın kabulü gerekir",
    "zamanaşımı dolmuştur",
];

/// Bilirkişi raporunu HMK m. 266, deterministik işçilik hesabı ve ıslah/HMK 107 açısından denetler.
pub fn audit_expert_report(
    input: &ExpertAuditInput,
    rates: &LegalRates,
) -> Result<ExpertAuditReport, String> {
    if !input.reported_total_tl.is_finite() || input.reported_total_tl < 0.0 {
        return Err("Rapor toplam tutarı negatif olamaz.".to_string());
    }
    if !input.claimed_amount_tl.is_finite() || input.claimed_amount_tl < 0.0 {
        return Err("Dava/talep tutarı negatif olamaz.".to_string());
    }

    let overreach_flags = detect_hmk266_overreach(&input.report_text);
    let extracted_tl_mentions = extract_tl_mentions(&input.report_text);
    let reversal_hooks = extract_reversal_reasons(&input.report_text);
    let mut warnings = Vec::new();
    let mut deltas = Vec::new();

    if !overreach_flags.is_empty() {
        warnings.push(format!(
            "HMK m. 266 uyarısı: Raporda {} adet olası hukuki nitelendirme ifadesi bulundu.",
            overreach_flags.len()
        ));
    }

    let recalculated_labor = try_recalculate_labor(input, rates, &mut warnings);
    if let Some(ref labor) = recalculated_labor {
        if let Some(rep_sev) = input.reported_severance_tl {
            deltas.push(build_delta("Kıdem Tazminatı (Brüt)", rep_sev, labor.severance_gross_tl));
        }
        if let Some(rep_not) = input.reported_notice_tl {
            deltas.push(build_delta("İhbar Tazminatı (Brüt)", rep_not, labor.notice_gross_tl));
        }
        if deltas.iter().any(|d| d.status != "uyumlu") {
            warnings.push("Bilirkişi rakamı ile deterministik yeniden hesap arasında fark var; HMK m. 281 itirazını değerlendirin.".to_string());
        }
    }

    let root_vs_supplement_delta_tl = input
        .previous_root_total_tl
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|root| round2(input.reported_total_tl - root));

    let amendment_delta_tl = round2((input.reported_total_tl - input.claimed_amount_tl).max(0.0));
    let (amendment_mode, amendment_fee_tl) =
        compute_amendment(input, amendment_delta_tl, rates, &mut warnings)?;

    let draft_skeleton = build_draft_skeleton(
        &overreach_flags,
        &deltas,
        amendment_delta_tl,
        &amendment_mode,
        amendment_fee_tl,
    );

    Ok(ExpertAuditReport {
        overreach_flags,
        extracted_tl_mentions,
        recalculated_labor,
        deltas,
        root_vs_supplement_delta_tl,
        amendment_delta_tl,
        amendment_mode,
        amendment_fee_tl,
        warnings,
        reversal_hooks,
        draft_skeleton,
    })
}

fn detect_hmk266_overreach(text: &str) -> Vec<LegalOverreachFlag> {
    let lower = tr_lowercase(text);
    let mut flags = Vec::new();
    for pattern in OVERREACH_PATTERNS {
        if let Some(lp) = lower.find(pattern) {
            let orig = map_lower_offset(text, lp);
            let quote = extract_char_window(text, orig, 50, 70);
            flags.push(LegalOverreachFlag {
                pattern: (*pattern).to_string(),
                quote,
                advice: "İnceleyin (HMK m. 266): Bilirkişi hukuki nitelendirme yapıyor olabilir; takdiri hâkime aittir.".to_string(),
            });
        }
    }
    flags
}

fn try_recalculate_labor(
    input: &ExpertAuditInput,
    rates: &LegalRates,
    warnings: &mut Vec<String>,
) -> Option<LaborResult> {
    let (Some(start), Some(end), Some(gross)) = (
        input.start_date.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        input.end_date.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        input.gross_monthly_tl.filter(|v| v.is_finite() && *v > 0.0),
    ) else {
        return None;
    };
    let labor_input = LaborInput {
        start_date: start.to_string(),
        end_date: end.to_string(),
        gross_monthly_tl: gross,
        notice_income_tax_rate: None,
        unused_leave_days: input.unused_leave_days,
        severance_eligible: true,
        notice_eligible: true,
    };
    match calculate_labor(&labor_input, rates) {
        Ok(res) => Some(res),
        Err(e) => {
            warnings.push(format!("İşçilik yeniden hesabı yapılamadı: {e}"));
            None
        }
    }
}

fn build_delta(label: &str, reported: f64, recalculated: f64) -> ExpertFigureDelta {
    let delta = round2(recalculated - reported);
    let status = if delta.abs() <= 50.0 {
        "uyumlu"
    } else if delta > 0.0 {
        "eksik_hesap"
    } else {
        "fazla_hesap"
    };
    ExpertFigureDelta {
        label: label.to_string(),
        reported_tl: round2(reported),
        recalculated_tl: round2(recalculated),
        delta_tl: delta,
        status: status.to_string(),
    }
}

fn compute_amendment(
    input: &ExpertAuditInput,
    delta: f64,
    rates: &LegalRates,
    warnings: &mut Vec<String>,
) -> Result<(String, f64), String> {
    if delta <= 0.0 {
        return Ok(("artirim_gerekmiyor".to_string(), 0.0));
    }
    let fees = calculate_fees(
        &FeesInput {
            claim_amount_tl: input.reported_total_tl.max(input.claimed_amount_tl),
            court_kind: input.court_kind.clone(),
            islah_delta_tl: Some(delta),
        },
        rates,
    )?;
    if input.is_belirsiz_alacak {
        warnings.push("HMK m. 107 bedel artırımı seçildi: dava tarihinden itibaren faiz ve zamanaşımı kesilmesi korunur; tek seferlik ıslah hakkınız tükenmez.".to_string());
        Ok(("hmk_107_bedel_artirim".to_string(), fees.islah_fee_tl))
    } else {
        warnings.push("HMK m. 176 ıslah riski: karşı taraf artırılan kısım için zamanaşımı def'i ileri sürebilir ve temerrüt ihtarı yoksa faiz ıslah tarihinden işler.".to_string());
        Ok(("hmk_176_islah".to_string(), fees.islah_fee_tl))
    }
}

fn build_draft_skeleton(
    overreach: &[LegalOverreachFlag],
    deltas: &[ExpertFigureDelta],
    amendment_delta: f64,
    mode: &str,
    fee: f64,
) -> String {
    let mut lines = vec!["BİLİRKİŞİ RAPORUNA KARŞI BEYAN / İTİRAZ VE BEDEL ARTIRIM TASLAĞI".to_string()];
    if !overreach.is_empty() {
        lines.push("\n1. HMK m. 266 Hukuki Nitelendirme İtirazı:".to_string());
        for flag in overreach {
            lines.push(format!("   - '{}' ifadesi teknik tespit sınırını aşmaktadır.", flag.pattern));
        }
    }
    if !deltas.is_empty() {
        lines.push("\n2. Deterministik Hesap Farkları (HMK m. 281):".to_string());
        for d in deltas {
            lines.push(format!(
                "   - {}: Rapor {:.2} TL / Hesap {:.2} TL (Fark: {:.2} TL — {})",
                d.label, d.reported_tl, d.recalculated_tl, d.delta_tl, d.status
            ));
        }
    }
    if amendment_delta > 0.0 {
        let heading = if mode == "hmk_107_bedel_artirim" {
            "HMK m. 107 Bedel Artırım Dilekçesi"
        } else {
            "HMK m. 176 Islah Dilekçesi"
        };
        lines.push(format!(
            "\n3. {heading}:\n   - Artırılan Tutar: {amendment_delta:.2} TL\n   - Yatırılacak Tamamlama/Islah Harcı: {fee:.2} TL"
        ));
    }
    lines.join("\n")
}

/// Rapor metninden TL para tutarlarını çıkarır (en fazla 12 adet, düzenlenebilir ön izleme için).
pub fn extract_tl_mentions(text: &str) -> Vec<f64> {
    let mut found = Vec::new();
    let tokens: Vec<&str> = text.split_whitespace().collect();
    for (i, tok) in tokens.iter().enumerate() {
        let next_is_tl = tokens
            .get(i + 1)
            .map(|n| tr_lowercase(n).starts_with("tl") || n.contains('₺'))
            .unwrap_or(false);
        if !next_is_tl && !tok.contains('₺') {
            continue;
        }
        let cleaned = tok.replace(['₺', '.'], "").replace(',', ".");
        let digits: String = cleaned
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        if let Ok(val) = digits.parse::<f64>() {
            if val >= 100.0 && !found.contains(&val) {
                found.push(round2(val));
                if found.len() >= 12 {
                    break;
                }
            }
        }
    }
    found
}

fn map_lower_offset(original: &str, lower_byte_pos: usize) -> usize {
    let mut acc = 0usize;
    for (orig_byte, ch) in original.char_indices() {
        if acc >= lower_byte_pos {
            return orig_byte;
        }
        acc += tr_lowercase(&ch.to_string()).len();
    }
    original.len()
}
