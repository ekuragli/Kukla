use serde::{Deserialize, Serialize};

use super::rates::{AautBracket, LegalRates};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediationInput {
    pub dispute_amount_tl: f64,
    pub agreed: bool,
    #[serde(default = "default_parties")]
    pub party_count: u32,
    #[serde(default = "default_hours")]
    pub hours: f64,
    #[serde(default = "default_vat")]
    pub vat_percent: f64,
}

fn default_parties() -> u32 {
    2
}

fn default_hours() -> f64 {
    2.0
}

fn default_vat() -> f64 {
    20.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediationResult {
    pub base_fee_tl: f64,
    pub vat_tl: f64,
    pub total_tl: f64,
    pub per_party_tl: f64,
    pub method_label: String,
    pub notes: Vec<String>,
}

/// Arabuluculuk asgari ücret tarifesine göre ücret ve KDV hesabı.
pub fn calculate_mediation(
    input: &MediationInput,
    rates: &LegalRates,
) -> Result<MediationResult, String> {
    if !input.dispute_amount_tl.is_finite() || input.dispute_amount_tl < 0.0 {
        return Err("Uyuşmazlık tutarı negatif olamaz.".to_string());
    }
    let parties = input.party_count.max(2);
    let hours = input.hours.max(1.0);
    let vat_rate = input.vat_percent.clamp(0.0, 40.0) / 100.0;
    let cfg = &rates.mediation;

    let (base_fee, method_label, note) = if input.agreed {
        let computed = progressive_fee(input.dispute_amount_tl, &cfg.brackets);
        let floored = computed.max(cfg.min_agreement_fee_tl);
        (
            round2(floored),
            "Anlaşma (Kademeli Tarife)".to_string(),
            "Anlaşma halinde kademeli yüzde tarifesi uygulanır ve maktu asgari tutarın altında kalamaz.",
        )
    } else {
        let hourly = if parties > 2 {
            cfg.hourly_multi_party_tl
        } else {
            cfg.hourly_two_party_tl
        };
        (
            round2(hourly * hours),
            format!("Anlaşmama (Saatlik · {} saat)", round2(hours)),
            "Anlaşmama halinde taraf sayısına göre saatlik ücret üzerinden hesaplama yapılır.",
        )
    };

    let vat_tl = round2(base_fee * vat_rate);
    let total_tl = round2(base_fee + vat_tl);
    let per_party_tl = round2(total_tl / f64::from(parties));

    Ok(MediationResult {
        base_fee_tl: base_fee,
        vat_tl,
        total_tl,
        per_party_tl,
        method_label,
        notes: vec![
            note.to_string(),
            "Referans tarife değerleridir; Resmî Gazete Arabuluculuk Tarifesi ile doğrulayın.".to_string(),
        ],
    })
}

fn progressive_fee(amount: f64, brackets: &[AautBracket]) -> f64 {
    let mut remaining = amount.max(0.0);
    let mut total = 0.0;
    for b in brackets {
        if remaining <= 0.0 {
            break;
        }
        let slice = match b.amount_tl {
            Some(limit) => remaining.min(limit),
            None => remaining,
        };
        total += slice * b.rate;
        remaining -= slice;
    }
    total
}

fn round2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}
