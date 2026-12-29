use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use super::deadline::format_tr;
use super::rates::{LegalRates, SeveranceCap};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaborInput {
    pub start_date: String,
    pub end_date: String,
    pub gross_monthly_tl: f64,
    #[serde(default)]
    pub notice_income_tax_rate: Option<f64>,
    #[serde(default)]
    pub unused_leave_days: Option<u32>,
    #[serde(default = "default_true")]
    pub severance_eligible: bool,
    #[serde(default = "default_true")]
    pub notice_eligible: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaborResult {
    pub total_days: i64,
    pub years_display: String,
    pub severance_cap_tl: f64,
    pub severance_base_tl: f64,
    pub severance_gross_tl: f64,
    pub severance_stamp_tl: f64,
    pub severance_net_tl: f64,
    pub notice_weeks: u32,
    pub notice_gross_tl: f64,
    pub notice_income_tax_tl: f64,
    pub notice_stamp_tl: f64,
    pub notice_net_tl: f64,
    pub leave_gross_tl: f64,
    pub leave_net_tl: f64,
    pub total_gross_tl: f64,
    pub total_net_tl: f64,
    pub petition_text: String,
    pub rates_updated_at: String,
}

pub fn calculate_labor(input: &LaborInput, rates: &LegalRates) -> Result<LaborResult, String> {
    let start = NaiveDate::parse_from_str(input.start_date.trim(), "%Y-%m-%d")
        .map_err(|_| "İşe giriş tarihi YYYY-AA-GG biçiminde olmalıdır.".to_string())?;
    let end = NaiveDate::parse_from_str(input.end_date.trim(), "%Y-%m-%d")
        .map_err(|_| "İşten çıkış tarihi YYYY-AA-GG biçiminde olmalıdır.".to_string())?;
    if end < start {
        return Err("İşten çıkış tarihi işe giriş tarihinden önce olamaz.".to_string());
    }
    if !input.gross_monthly_tl.is_finite() || input.gross_monthly_tl <= 0.0 {
        return Err("Brüt aylık ücret pozitif bir sayı olmalıdır.".to_string());
    }

    let tax_rate = input.notice_income_tax_rate.unwrap_or(0.15).clamp(0.0, 0.50);
    let total_days = (end - start).num_days() + 1;
    let years = total_days / 365;
    let rem_days = total_days % 365;
    let months = rem_days / 30;
    let days = rem_days % 30;

    let cap = find_severance_cap(end, rates)?;
    let severance_base = input.gross_monthly_tl.min(cap.cap_tl);
    let (sev_gross, sev_stamp, sev_net) = if input.severance_eligible && total_days >= 365 {
        let gross = severance_base * (total_days as f64 / 365.0);
        let stamp = gross * cap.stamp_tax_rate;
        (round2(gross), round2(stamp), round2(gross - stamp))
    } else {
        (0.0, 0.0, 0.0)
    };

    let notice_weeks = notice_weeks_for_days(total_days);
    let daily_gross = input.gross_monthly_tl / 30.0;
    let (not_gross, not_tax, not_stamp, not_net) = if input.notice_eligible {
        let gross = daily_gross * f64::from(notice_weeks * 7);
        let inc = gross * tax_rate;
        let stamp = gross * cap.stamp_tax_rate;
        (
            round2(gross),
            round2(inc),
            round2(stamp),
            round2(gross - inc - stamp),
        )
    } else {
        (0.0, 0.0, 0.0, 0.0)
    };

    let leave_days = input.unused_leave_days.unwrap_or(0);
    let leave_gross = round2(daily_gross * f64::from(leave_days));
    let leave_net = round2(leave_gross * (1.0 - tax_rate - cap.stamp_tax_rate));

    let total_gross = round2(sev_gross + not_gross + leave_gross);
    let total_net = round2(sev_net + not_net + leave_net);
    let years_display = format!("{} yıl, {} ay, {} gün", years, months, days);

    let petition_text = format!(
        "İşçilik Alacakları Özeti ({} – {}, {}):\n\
         - Kıdem Tazminatı: brüt {:.2} TL / net {:.2} TL (esas alınan aylık ücret: {:.2} TL, dönem tavanı: {:.2} TL)\n\
         - İhbar Tazminatı ({} hafta): brüt {:.2} TL / net {:.2} TL\n\
         - Yıllık İzin Ücreti ({} gün): brüt {:.2} TL / net {:.2} TL\n\
         Toplam: brüt {:.2} TL / tahmini net {:.2} TL (Tarife referansı: {})",
        format_tr(start),
        format_tr(end),
        years_display,
        sev_gross,
        sev_net,
        severance_base,
        cap.cap_tl,
        notice_weeks,
        not_gross,
        not_net,
        leave_days,
        leave_gross,
        leave_net,
        total_gross,
        total_net,
        rates.updated_at
    );

    Ok(LaborResult {
        total_days,
        years_display,
        severance_cap_tl: cap.cap_tl,
        severance_base_tl: round2(severance_base),
        severance_gross_tl: sev_gross,
        severance_stamp_tl: sev_stamp,
        severance_net_tl: sev_net,
        notice_weeks,
        notice_gross_tl: not_gross,
        notice_income_tax_tl: not_tax,
        notice_stamp_tl: not_stamp,
        notice_net_tl: not_net,
        leave_gross_tl: leave_gross,
        leave_net_tl: leave_net,
        total_gross_tl: total_gross,
        total_net_tl: total_net,
        petition_text,
        rates_updated_at: rates.updated_at.clone(),
    })
}

fn find_severance_cap(end: NaiveDate, rates: &LegalRates) -> Result<&SeveranceCap, String> {
    let key = end.format("%Y-%m-%d").to_string();
    rates
        .severance_caps
        .iter()
        .find(|c| key >= c.from && key <= c.to)
        .or_else(|| rates.severance_caps.last())
        .ok_or_else(|| "Kıdem tavan tablosu boş.".to_string())
}

fn notice_weeks_for_days(days: i64) -> u32 {
    if days < 180 {
        2
    } else if days < 547 {
        4
    } else if days < 1095 {
        6
    } else {
        8
    }
}

pub(super) fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}
