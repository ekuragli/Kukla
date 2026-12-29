use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};

use super::deadline::format_tr;
use super::labor::round2;
use super::rates::{InterestRatePeriod, LegalRates};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterestInput {
    pub principal_tl: f64,
    pub start_date: String,
    pub end_date: String,
    /// `legal | commercial_advance | max_deposit`
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterestSegment {
    pub from: String,
    pub to: String,
    pub days: i64,
    pub annual_rate_percent: f64,
    pub interest_tl: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterestResult {
    pub kind_label: String,
    pub principal_tl: f64,
    pub total_days: i64,
    pub total_interest_tl: f64,
    pub grand_total_tl: f64,
    pub segments: Vec<InterestSegment>,
    pub petition_text: String,
    pub rates_updated_at: String,
}

pub fn calculate_interest(
    input: &InterestInput,
    rates: &LegalRates,
) -> Result<InterestResult, String> {
    if !input.principal_tl.is_finite() || input.principal_tl <= 0.0 {
        return Err("Anapara tutarı pozitif bir sayı olmalıdır.".to_string());
    }
    let start = NaiveDate::parse_from_str(input.start_date.trim(), "%Y-%m-%d")
        .map_err(|_| "Başlangıç tarihi YYYY-AA-GG biçiminde olmalıdır.".to_string())?;
    let end = NaiveDate::parse_from_str(input.end_date.trim(), "%Y-%m-%d")
        .map_err(|_| "Bitiş tarihi YYYY-AA-GG biçiminde olmalıdır.".to_string())?;
    if end < start {
        return Err("Bitiş tarihi başlangıç tarihinden önce olamaz.".to_string());
    }

    let (kind_label, table) = match input.kind.as_str() {
        "legal" => ("Yasal Faiz", &rates.interest_rates.legal),
        "commercial_advance" => ("Ticari Avans Faizi", &rates.interest_rates.commercial_advance),
        "max_deposit" => (
            "En Yüksek Mevduat Faizi (Referans)",
            &rates.interest_rates.max_deposit,
        ),
        other => return Err(format!("Geçersiz faiz türü: {}", other)),
    };

    let mut parsed: Vec<(NaiveDate, f64)> = table
        .iter()
        .filter_map(parse_period)
        .collect();
    parsed.sort_by_key(|(d, _)| *d);
    if parsed.is_empty() {
        return Err("Seçilen faiz tablosunda geçerli dönem yok.".to_string());
    }

    let mut segments = Vec::new();
    let mut total_days = 0i64;
    let mut total_interest = 0.0;
    let mut cursor = start;

    while cursor < end {
        let active_rate = parsed
            .iter()
            .rev()
            .find(|(d, _)| *d <= cursor)
            .map(|(_, r)| *r)
            .unwrap_or(parsed[0].1);

        let next_change = parsed
            .iter()
            .find(|(d, _)| *d > cursor)
            .map(|(d, _)| *d)
            .unwrap_or(end);

        let seg_end = next_change.min(end);
        let days = (seg_end - cursor).num_days();
        if days > 0 {
            let seg_interest = round2(input.principal_tl * (active_rate / 100.0) * (days as f64 / 365.0));
            total_days += days;
            total_interest += seg_interest;
            segments.push(InterestSegment {
                from: cursor.format("%Y-%m-%d").to_string(),
                to: seg_end.format("%Y-%m-%d").to_string(),
                days,
                annual_rate_percent: active_rate,
                interest_tl: seg_interest,
            });
        }
        cursor = seg_end.max(cursor + Duration::days(1));
    }

    let total_interest = round2(total_interest);
    let grand_total = round2(input.principal_tl + total_interest);
    let petition_text = format!(
        "{} Dökümü ({} – {}, anapara: {:.2} TL, {} gün):\n\
         - Toplam İşlemiş Faiz: {:.2} TL\n\
         - Genel Toplam: {:.2} TL\n\
         (Dönem sayısı: {}, tarife referansı: {})",
        kind_label,
        format_tr(start),
        format_tr(end),
        input.principal_tl,
        total_days,
        total_interest,
        grand_total,
        segments.len(),
        rates.updated_at
    );

    Ok(InterestResult {
        kind_label: kind_label.to_string(),
        principal_tl: round2(input.principal_tl),
        total_days,
        total_interest_tl: total_interest,
        grand_total_tl: grand_total,
        segments,
        petition_text,
        rates_updated_at: rates.updated_at.clone(),
    })
}

fn parse_period(period: &InterestRatePeriod) -> Option<(NaiveDate, f64)> {
    let date = NaiveDate::parse_from_str(period.from.trim(), "%Y-%m-%d").ok()?;
    Some((date, period.annual_rate_percent))
}
