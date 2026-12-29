use serde::{Deserialize, Serialize};

use super::labor::round2;
use super::rates::LegalRates;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeesInput {
    pub claim_amount_tl: f64,
    /// `asliye | sulh | icra | tuketici | is`
    pub court_kind: String,
    #[serde(default)]
    pub islah_delta_tl: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeesResult {
    pub claim_amount_tl: f64,
    pub court_label: String,
    pub application_fee_tl: f64,
    pub relative_decision_fee_tl: f64,
    pub advance_fee_tl: f64,
    pub islah_fee_tl: f64,
    pub aaut_fee_tl: f64,
    pub total_upfront_tl: f64,
    pub petition_text: String,
    pub rates_updated_at: String,
}

pub fn calculate_fees(input: &FeesInput, rates: &LegalRates) -> Result<FeesResult, String> {
    if !input.claim_amount_tl.is_finite() || input.claim_amount_tl < 0.0 {
        return Err("Dava değeri negatif olamaz.".to_string());
    }
    let delta = input.islah_delta_tl.unwrap_or(0.0);
    if !delta.is_finite() || delta < 0.0 {
        return Err("Islah artırım tutarı negatif olamaz.".to_string());
    }

    let tbl = &rates.fees_and_aaut;
    let (court_label, min_floor, exempt_upfront) = match input.court_kind.as_str() {
        "asliye" => ("Asliye Hukuk / Ticaret", tbl.aaut_min_asliye_tl, false),
        "sulh" => ("Sulh Hukuk", tbl.aaut_min_sulh_tl, false),
        "icra" => ("İcra Mahkemesi / Takibi", tbl.aaut_min_icra_tl, false),
        "tuketici" => ("Tüketici Mahkemesi (harçtan muaf)", tbl.aaut_min_sulh_tl, true),
        "is" => ("İş Mahkemesi", tbl.aaut_min_asliye_tl, false),
        other => return Err(format!("Geçersiz mahkeme türü: {}", other)),
    };

    let nispi = round2(input.claim_amount_tl * tbl.relative_fee_rate);
    let (basvuru, pesin, islah_fee) = if exempt_upfront {
        (0.0, 0.0, 0.0)
    } else {
        let p = round2((nispi * tbl.advance_fee_fraction).max(tbl.fixed_decision_fee_tl));
        let i = if delta > 0.0 {
            round2(delta * tbl.relative_fee_rate * tbl.advance_fee_fraction)
        } else {
            0.0
        };
        (round2(tbl.application_fee_tl), p, i)
    };

    let mut remaining = input.claim_amount_tl;
    let mut progressive_fee = 0.0;
    for bracket in &tbl.aaut_brackets {
        if remaining <= 0.0 {
            break;
        }
        let slice = match bracket.amount_tl {
            Some(cap) => remaining.min(cap),
            None => remaining,
        };
        progressive_fee += slice * bracket.rate;
        remaining -= slice;
    }

    // AAÜT m. 13/2: Vekalet ücreti kabul/reddedilen tutarı geçemez.
    let aaut_fee = round2(
        if input.claim_amount_tl == 0.0 {
            min_floor
        } else {
            progressive_fee.max(min_floor).min(input.claim_amount_tl)
        },
    );

    let total_upfront = round2(basvuru + pesin + islah_fee);
    let petition_text = format!(
        "Harç ve AAÜT Vekalet Ücreti Özeti ({}, dava değeri: {:.2} TL):\n\
         - Başvuru Harcı: {:.2} TL\n\
         - Nispi Karar ve İlam Harcı: {:.2} TL (peşin harç: {:.2} TL)\n\
         - Islah Harcı: {:.2} TL\n\
         - Tahmini AAÜT Vekalet Ücreti: {:.2} TL\n\
         Toplam Peşin Yargılama Harcı: {:.2} TL (Tarife referansı: {})",
        court_label,
        input.claim_amount_tl,
        basvuru,
        nispi,
        pesin,
        islah_fee,
        aaut_fee,
        total_upfront,
        rates.updated_at
    );

    Ok(FeesResult {
        claim_amount_tl: round2(input.claim_amount_tl),
        court_label: court_label.to_string(),
        application_fee_tl: basvuru,
        relative_decision_fee_tl: nispi,
        advance_fee_tl: pesin,
        islah_fee_tl: islah_fee,
        aaut_fee_tl: aaut_fee,
        total_upfront_tl: total_upfront,
        petition_text,
        rates_updated_at: rates.updated_at.clone(),
    })
}
