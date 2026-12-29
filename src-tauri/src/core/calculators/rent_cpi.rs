use serde::{Deserialize, Serialize};

use super::rates::LegalRates;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RentCpiInput {
    pub current_amount_tl: f64,
    #[serde(default)]
    pub period: Option<String>,
    #[serde(default)]
    pub custom_rate_percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RentCpiResult {
    pub period_label: String,
    pub applied_rate_percent: f64,
    pub monthly_increase_tl: f64,
    pub new_monthly_tl: f64,
    pub yearly_difference_tl: f64,
    pub notes: Vec<String>,
}

/// TBK m. 344 kapsamında 12 aylık TÜFE ortalamasına göre kira/nafaka artış hesabı.
pub fn calculate_rent_cpi(
    input: &RentCpiInput,
    rates: &LegalRates,
) -> Result<RentCpiResult, String> {
    if !input.current_amount_tl.is_finite() || input.current_amount_tl <= 0.0 {
        return Err("Mevcut kira/nafaka tutarı pozitif olmalıdır.".to_string());
    }

    let (period_label, rate_percent) = if let Some(custom) = input.custom_rate_percent {
        if !custom.is_finite() || !(0.0..=500.0).contains(&custom) {
            return Err("Özel TÜFE oranı 0 ile 500 arasında olmalıdır.".to_string());
        }
        ("Özel Oran".to_string(), custom)
    } else if let Some(ref requested) = input.period {
        let found = rates
            .cpi_rates
            .iter()
            .find(|c| c.period == requested.trim())
            .ok_or_else(|| format!("Seçilen dönem bulunamadı: {}", requested))?;
        (found.period.clone(), found.rate_percent)
    } else {
        let latest = rates
            .cpi_rates
            .last()
            .ok_or_else(|| "Kayıtlı TÜFE dönemi bulunamadı.".to_string())?;
        (latest.period.clone(), latest.rate_percent)
    };

    let monthly_increase = round2(input.current_amount_tl * (rate_percent / 100.0));
    let new_monthly = round2(input.current_amount_tl + monthly_increase);
    let yearly_difference = round2(monthly_increase * 12.0);

    Ok(RentCpiResult {
        period_label,
        applied_rate_percent: round2(rate_percent),
        monthly_increase_tl: monthly_increase,
        new_monthly_tl: new_monthly,
        yearly_difference_tl: yearly_difference,
        notes: vec![
            "TBK m. 344 gereği yenilenen kira bedeli artışı TÜFE 12 aylık ortalamasını aşamaz.".to_string(),
            "Referans oranlardır; güncel TÜİK açıklamasıyla doğrulayın.".to_string(),
        ],
    })
}

fn round2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}
