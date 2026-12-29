use chrono::{Datelike, Duration, Months, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

use super::rates::LegalRates;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeadlineInput {
    /// YYYY-MM-DD
    pub notification_date: String,
    pub preset: String,
    #[serde(default)]
    pub custom_amount: Option<u32>,
    #[serde(default)]
    pub custom_unit: Option<String>,
    #[serde(default = "default_true")]
    pub subject_to_judicial_recess: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeadlineResult {
    pub label: String,
    pub notification_date: String,
    pub raw_end_date: String,
    pub final_date: String,
    pub extended_days: i64,
    pub reasons: Vec<String>,
    pub petition_text: String,
    pub rates_updated_at: String,
}

pub fn calculate_deadline(
    input: &DeadlineInput,
    rates: &LegalRates,
) -> Result<DeadlineResult, String> {
    let start = NaiveDate::parse_from_str(input.notification_date.trim(), "%Y-%m-%d")
        .map_err(|_| "Tebliğ tarihi YYYY-AA-GG biçiminde olmalıdır.".to_string())?;

    let (label, amount, unit) = resolve_preset(input)?;
    if amount == 0 {
        return Err("Süre miktarı 0'dan büyük olmalıdır.".to_string());
    }

    let raw_end = add_duration(start, amount, unit)?;
    let mut final_date = raw_end;
    let mut reasons = Vec::new();

    if input.subject_to_judicial_recess && in_judicial_recess(final_date) {
        let recess_ext = NaiveDate::from_ymd_opt(final_date.year(), 9, 7)
            .ok_or_else(|| "Adli tatil uzama tarihi hesaplanamadı.".to_string())?;
        if recess_ext > final_date {
            final_date = recess_ext;
            reasons.push(
                "Son gün adli tatile (20 Temmuz – 31 Ağustos) rastladığından HMK m. 104 / İYUK m. 61 uyarınca 7 Eylül'e uzatıldı."
                    .to_string(),
            );
        }
    }

    loop {
        if let Some(holiday_name) = full_day_holiday(final_date, rates) {
            reasons.push(format!(
                "{} resmî tatil ({}) olduğu için sonraki iş gününe uzatıldı.",
                format_tr(final_date),
                holiday_name
            ));
            final_date += Duration::days(1);
            continue;
        }
        match final_date.weekday() {
            Weekday::Sat => {
                reasons.push(format!(
                    "{} Cumartesi gününe rastladığı için Pazartesi gününe uzatıldı.",
                    format_tr(final_date)
                ));
                final_date += Duration::days(2);
            }
            Weekday::Sun => {
                reasons.push(format!(
                    "{} Pazar gününe rastladığı için Pazartesi gününe uzatıldı.",
                    format_tr(final_date)
                ));
                final_date += Duration::days(1);
            }
            _ => break,
        }
    }

    let extended_days = (final_date - raw_end).num_days();
    let petition_text = format!(
        "{} ({} tebliğ tarihli işlem): {} tarihinde sona ermektedir{}. (Tarife referansı: {})",
        label,
        format_tr(start),
        format_tr(final_date),
        if extended_days > 0 {
            format!(" (ham son gün: {}, +{} gün uzama)", format_tr(raw_end), extended_days)
        } else {
            String::new()
        },
        rates.updated_at
    );

    Ok(DeadlineResult {
        label,
        notification_date: start.format("%Y-%m-%d").to_string(),
        raw_end_date: raw_end.format("%Y-%m-%d").to_string(),
        final_date: final_date.format("%Y-%m-%d").to_string(),
        extended_days,
        reasons,
        petition_text,
        rates_updated_at: rates.updated_at.clone(),
    })
}

fn resolve_preset(input: &DeadlineInput) -> Result<(String, u32, &'static str), String> {
    match input.preset.as_str() {
        "hmk_istinaf_2w" => Ok(("HMK İstinaf Başvuru Süresi (2 hafta)".to_string(), 2, "weeks")),
        "hmk_temyiz_2w" => Ok(("HMK Temyiz Başvuru Süresi (2 hafta)".to_string(), 2, "weeks")),
        "hmk_cevap_2w" => Ok(("HMK Cevap Dilekçesi Süresi (2 hafta)".to_string(), 2, "weeks")),
        "iik_itiraz_7d" => Ok(("İİK Ödeme Emrine İtiraz Süresi (7 gün)".to_string(), 7, "days")),
        "iyuk_dava_60d" => Ok(("İYUK İptal/Tam Yargı Dava Süresi (60 gün)".to_string(), 60, "days")),
        "iyuk_istinaf_30d" => Ok(("İYUK İstinaf/Temyiz Süresi (30 gün)".to_string(), 30, "days")),
        "cmk_istinaf_2w" => Ok(("CMK İstinaf/Temyiz Süresi (2 hafta)".to_string(), 2, "weeks")),
        "custom" => {
            let amount = input
                .custom_amount
                .ok_or_else(|| "Özel süre miktarı girilmelidir.".to_string())?;
            let unit = match input.custom_unit.as_deref().unwrap_or("days") {
                "days" => "days",
                "weeks" => "weeks",
                "months" => "months",
                other => return Err(format!("Geçersiz süre birimi: {}", other)),
            };
            let unit_tr = match unit {
                "days" => "gün",
                "weeks" => "hafta",
                _ => "ay",
            };
            Ok((format!("Özel Süre ({} {})", amount, unit_tr), amount, unit))
        }
        other => Err(format!("Geçersiz süre türü: {}", other)),
    }
}

fn add_duration(start: NaiveDate, amount: u32, unit: &str) -> Result<NaiveDate, String> {
    match unit {
        "days" => Ok(start + Duration::days(i64::from(amount))),
        "weeks" => Ok(start + Duration::weeks(i64::from(amount))),
        "months" => start
            .checked_add_months(Months::new(amount))
            .ok_or_else(|| "Ay eklenirken tarih sınırı aşıldı.".to_string()),
        _ => Err("Desteklenmeyen süre birimi.".to_string()),
    }
}

fn in_judicial_recess(date: NaiveDate) -> bool {
    let m = date.month();
    let d = date.day();
    (m == 7 && d >= 20) || m == 8
}

fn full_day_holiday(date: NaiveDate, rates: &LegalRates) -> Option<&str> {
    let key = date.format("%Y-%m-%d").to_string();
    rates
        .official_holidays
        .iter()
        .find(|h| !h.half_day && h.date == key)
        .map(|h| h.name.as_str())
}

pub(super) fn format_tr(date: NaiveDate) -> String {
    date.format("%d.%m.%Y").to_string()
}
