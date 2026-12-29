use serde::{Deserialize, Serialize};

use super::rates::{AautBracket, LegalRates};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnforcementInput {
    pub principal_tl: f64,
    #[serde(default)]
    pub accrued_interest_tl: f64,
    #[serde(default = "default_stage")]
    pub stage: String,
    #[serde(default)]
    pub other_expenses_tl: f64,
    #[serde(default = "default_true")]
    pub include_attorney_fee: bool,
}

fn default_stage() -> String {
    "haciz_oncesi".to_string()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnforcementResult {
    pub base_claim_tl: f64,
    pub application_fee_tl: f64,
    pub advance_fee_tl: f64,
    pub collection_fee_tl: f64,
    pub power_of_attorney_copy_fee_tl: f64,
    pub attorney_fee_tl: f64,
    pub other_expenses_tl: f64,
    pub total_cover_tl: f64,
    pub collection_rate_percent: f64,
    pub notes: Vec<String>,
}

/// İcra dosya kapak hesabı (harç, tahsil harcı, icra vekalet ücreti ve masraflar).
pub fn calculate_enforcement(
    input: &EnforcementInput,
    rates: &LegalRates,
) -> Result<EnforcementResult, String> {
    if !input.principal_tl.is_finite() || input.principal_tl <= 0.0 {
        return Err("Asıl alacak tutarı pozitif olmalıdır.".to_string());
    }
    let accrued = input.accrued_interest_tl.max(0.0);
    let expenses = input.other_expenses_tl.max(0.0);
    let base_claim = round2(input.principal_tl + accrued);

    let cfg = &rates.enforcement;
    let (collection_rate, stage_note) = match input.stage.as_str() {
        "haciz_sonrasi" => (
            cfg.collection_fee_after_seizure_rate,
            "Hacizden sonra satıştan önce ödeme tahsil harcı uygulandı.",
        ),
        "satis_sonrasi" => (
            cfg.collection_fee_after_sale_rate,
            "Satış/hacizli mal paraya çevrildikten sonra tahsil harcı uygulandı.",
        ),
        _ => (
            cfg.collection_fee_before_seizure_rate,
            "Ödeme emri tebliğinden sonra haciz öncesi tahsil harcı uygulandı.",
        ),
    };

    let application_fee = round2(cfg.application_fee_tl);
    let advance_fee = round2(base_claim * cfg.advance_fee_rate);
    let collection_fee = round2(base_claim * collection_rate);
    let poa_copy = round2(cfg.power_of_attorney_copy_fee_tl);

    let attorney_fee = if input.include_attorney_fee {
        let progressive = progressive_fee(base_claim, &rates.fees_and_aaut.aaut_brackets);
        round2(progressive.max(cfg.min_attorney_fee_tl).min(base_claim))
    } else {
        0.0
    };

    let total_cover = round2(
        base_claim + application_fee + advance_fee + collection_fee + poa_copy + attorney_fee + expenses,
    );

    let mut notes = vec![stage_note.to_string()];
    if input.include_attorney_fee && attorney_fee >= base_claim {
        notes.push("AAÜT icra vekalet ücreti takip çıkış tutarı ile sınırlandırıldı.".to_string());
    }
    notes.push("Tahsil harcından peşin harcın mahsubu icra dairesi hesabında dikkate alınır.".to_string());

    Ok(EnforcementResult {
        base_claim_tl: base_claim,
        application_fee_tl: application_fee,
        advance_fee_tl: advance_fee,
        collection_fee_tl: collection_fee,
        power_of_attorney_copy_fee_tl: poa_copy,
        attorney_fee_tl: attorney_fee,
        other_expenses_tl: round2(expenses),
        total_cover_tl: total_cover,
        collection_rate_percent: round2(collection_rate * 100.0),
        notes,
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
