use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::core::calculators::fees::{calculate_fees, FeesInput};
use crate::core::calculators::labor::round2;
use crate::core::calculators::rates::LegalRates;
use crate::core::rag::hybrid::tr_lowercase;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediationAuditResult {
    pub covered_claims: Vec<String>,
    pub missing_from_mediation: Vec<String>,
    pub mediation_only_claims: Vec<String>,
    pub pause_days: Option<i64>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimStrategyInput {
    pub estimated_total_tl: f64,
    pub initial_partial_tl: f64,
    pub expected_months: u32,
    pub annual_interest_percent: f64,
    pub court_kind: String,
    #[serde(default)]
    pub has_prior_default_notice: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimStrategyOption {
    pub strategy: String,
    pub label: String,
    pub upfront_fee_tl: f64,
    pub later_amendment_fee_tl: f64,
    pub projected_interest_tl: f64,
    pub partial_rejection_aaut_risk_tl: f64,
    pub statute_risk_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimStrategyReport {
    pub options: Vec<ClaimStrategyOption>,
    pub summary_recommendation: String,
}

const CLAIM_CATALOG: &[(&str, &[&str])] = &[
    ("Kıdem Tazminatı", &["kıdem tazminat", "kidem tazminat", "kıdem"]),
    ("İhbar Tazminatı", &["ihbar tazminat", "ihbar"]),
    ("Fazla Mesai / Çalışma", &["fazla mesai", "fazla çalışma", "fazla calisma"]),
    ("UBGT Alacağı", &["ubgt", "ulusal bayram", "genel tatil"]),
    ("Yıllık İzin Ücreti", &["yıllık izin", "yillik izin"]),
    ("Hafta Tatili Alacağı", &["hafta tatili"]),
    ("Ücret Alacağı", &["ücret alacağı", "ucret alacagi", "maaş alacağı"]),
    ("AGİ Alacağı", &["asgari geçim indirimi", "agi alacağ"]),
    ("Maddi Tazminat", &["maddi tazminat"]),
    ("Manevi Tazminat", &["manevi tazminat"]),
    ("Kira Alacağı", &["kira alacağı", "kira bedeli"]),
    ("Tahliye", &["tahliye"]),
    ("Ecrimisil", &["ecrimisil"]),
    ("Cezai Şart", &["cezai şart", "cezai sart"]),
];

/// Arabuluculuk son tutanağı ile dava dilekçesini HUAK m. 18/A dava şartı açısından karşılaştırır.
pub fn audit_mediation_vs_petition(
    mediation_text: &str,
    petition_text: &str,
    application_date: Option<&str>,
    final_minutes_date: Option<&str>,
) -> MediationAuditResult {
    let med_low = tr_lowercase(mediation_text);
    let pet_low = tr_lowercase(petition_text);

    let mut covered_claims = Vec::new();
    let mut missing_from_mediation = Vec::new();
    let mut mediation_only_claims = Vec::new();
    let mut warnings = Vec::new();

    for (label, synonyms) in CLAIM_CATALOG {
        let in_med = synonyms.iter().any(|s| med_low.contains(s));
        let in_pet = synonyms.iter().any(|s| pet_low.contains(s));
        match (in_med, in_pet) {
            (true, true) => covered_claims.push((*label).to_string()),
            (false, true) => missing_from_mediation.push((*label).to_string()),
            (true, false) => mediation_only_claims.push((*label).to_string()),
            (false, false) => {}
        }
    }

    if !missing_from_mediation.is_empty() {
        warnings.push(format!(
            "HUAK m. 18/A dava şartı ret riski: '{}' kalemleri dilekçede var ancak arabuluculuk son tutanağında tespit edilemedi. Usulden ret ve karşı AAÜT riski doğabilir.",
            missing_from_mediation.join(", ")
        ));
    }

    let pause_days = match (application_date, final_minutes_date) {
        (Some(a), Some(b)) => {
            let da = NaiveDate::parse_from_str(a.trim(), "%Y-%m-%d").ok();
            let db = NaiveDate::parse_from_str(b.trim(), "%Y-%m-%d").ok();
            match (da, db) {
                (Some(s), Some(e)) if e >= s => Some((e - s).num_days() + 1),
                _ => None,
            }
        }
        _ => None,
    };

    MediationAuditResult {
        covered_claims,
        missing_from_mediation,
        mediation_only_claims,
        pause_days,
        warnings,
    }
}

/// Tam Eda, HMK m. 107 Belirsiz Alacak ve HMK m. 109 Kısmi Dava senaryolarını TL bazında karşılaştırır.
pub fn simulate_claim_strategy(
    input: &ClaimStrategyInput,
    rates: &LegalRates,
) -> Result<ClaimStrategyReport, String> {
    if !input.estimated_total_tl.is_finite() || input.estimated_total_tl <= 0.0 {
        return Err("Tahmini toplam alacak pozitif olmalıdır.".to_string());
    }
    let partial = input.initial_partial_tl.clamp(1.0, input.estimated_total_tl);
    let delta = (input.estimated_total_tl - partial).max(0.0);
    let years = f64::from(input.expected_months.max(1)) / 12.0;
    let rate = input.annual_interest_percent.clamp(0.0, 200.0) / 100.0;

    let full_fees = calculate_fees(
        &FeesInput {
            claim_amount_tl: input.estimated_total_tl,
            court_kind: input.court_kind.clone(),
            islah_delta_tl: None,
        },
        rates,
    )?;
    let partial_fees = calculate_fees(
        &FeesInput {
            claim_amount_tl: partial,
            court_kind: input.court_kind.clone(),
            islah_delta_tl: Some(delta),
        },
        rates,
    )?;
    let rejection_fees = calculate_fees(
        &FeesInput {
            claim_amount_tl: input.estimated_total_tl * 0.30,
            court_kind: input.court_kind.clone(),
            islah_delta_tl: None,
        },
        rates,
    )?;

    let full_interest = round2(input.estimated_total_tl * rate * years);
    // Temerrüt ihtarı yoksa HMK 109 ıslah kısmında faiz yalnız ıslah sonrası (son %25 süre) işler.
    let partial_interest = if input.has_prior_default_notice {
        full_interest
    } else {
        round2(partial * rate * years + delta * rate * (years * 0.25))
    };

    let options = vec![
        ClaimStrategyOption {
            strategy: "tam_eda".to_string(),
            label: "Tam Eda Davası".to_string(),
            upfront_fee_tl: full_fees.total_upfront_tl,
            later_amendment_fee_tl: 0.0,
            projected_interest_tl: full_interest,
            partial_rejection_aaut_risk_tl: rejection_fees.aaut_fee_tl,
            statute_risk_note: "Dava açılışında tamamı için zamanaşımı kesilir.".to_string(),
        },
        ClaimStrategyOption {
            strategy: "hmk_107".to_string(),
            label: "HMK m. 107 Belirsiz Alacak".to_string(),
            upfront_fee_tl: round2(partial_fees.application_fee_tl + partial_fees.advance_fee_tl),
            later_amendment_fee_tl: partial_fees.islah_fee_tl,
            projected_interest_tl: full_interest,
            partial_rejection_aaut_risk_tl: round2(rejection_fees.aaut_fee_tl * 0.5),
            statute_risk_note: "Şartları varsa dava tarihinde tamamı için zamanaşımı kesilir ve faiz işler.".to_string(),
        },
        ClaimStrategyOption {
            strategy: "hmk_109".to_string(),
            label: "HMK m. 109 Kısmi Dava".to_string(),
            upfront_fee_tl: round2(partial_fees.application_fee_tl + partial_fees.advance_fee_tl),
            later_amendment_fee_tl: partial_fees.islah_fee_tl,
            projected_interest_tl: partial_interest,
            partial_rejection_aaut_risk_tl: round2(rejection_fees.aaut_fee_tl * 0.7),
            statute_risk_note: if input.has_prior_default_notice {
                "Önceki temerrüt ihtarı nedeniyle faiz korunur; ancak artırım kısmında zamanaşımı def'i riski vardır.".to_string()
            } else {
                "YÜKSEK RİSK: Artırım kısmında zamanaşımı def'i ve ıslah tarihine kadar faiz kaybı riski vardır.".to_string()
            },
        },
    ];

    let interest_gap = round2(full_interest - partial_interest);
    let summary_recommendation = if !input.has_prior_default_notice && interest_gap > 0.0 {
        format!(
            "Önceki temerrüt ihtarı yoksa HMK m. 109 kısmi davada tahmini {interest_gap:.2} TL faiz kaybı riski oluşur; belirsiz alacak şartları varsa HMK m. 107 tercih edilebilir."
        )
    } else {
        "Üç senaryo arasında peşin harç, faiz ve zamanaşımı riskini dosya delil durumuna göre değerlendirin.".to_string()
    };

    Ok(ClaimStrategyReport {
        options,
        summary_recommendation,
    })
}
