use chrono::{Datelike, Duration, Months, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

use crate::core::calculators::rates::LegalRates;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryChannel {
    Uets,
    Fiziki,
    Tefhim,
    Ilanen,
}

impl DeliveryChannel {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
            Some("uets") => DeliveryChannel::Uets,
            Some("tefhim") => DeliveryChannel::Tefhim,
            Some("ilanen") => DeliveryChannel::Ilanen,
            _ => DeliveryChannel::Fiziki,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            DeliveryChannel::Uets => "uets",
            DeliveryChannel::Fiziki => "fiziki",
            DeliveryChannel::Tefhim => "tefhim",
            DeliveryChannel::Ilanen => "ilanen",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcedureTrack {
    AsliyeHukuk,
    AsliyeTicaret,
    IsMahkemesi,
    Icra,
    AileNafaka,
    IhtiyatiTedbir,
    Idare,
    Ceza,
    CezaTutuklu,
}

impl ProcedureTrack {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
            Some("asliye_ticaret") => ProcedureTrack::AsliyeTicaret,
            Some("is_mahkemesi") | Some("is") => ProcedureTrack::IsMahkemesi,
            Some("icra") => ProcedureTrack::Icra,
            Some("aile_nafaka") | Some("nafaka") => ProcedureTrack::AileNafaka,
            Some("ihtiyati_tedbir") => ProcedureTrack::IhtiyatiTedbir,
            Some("idare") => ProcedureTrack::Idare,
            Some("ceza") => ProcedureTrack::Ceza,
            Some("ceza_tutuklu") => ProcedureTrack::CezaTutuklu,
            _ => ProcedureTrack::AsliyeHukuk,
        }
    }

    pub fn is_recess_exempt(self) -> bool {
        matches!(
            self,
            ProcedureTrack::IsMahkemesi
                | ProcedureTrack::Icra
                | ProcedureTrack::AileNafaka
                | ProcedureTrack::IhtiyatiTedbir
                | ProcedureTrack::CezaTutuklu
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProceduralDeadlineInput {
    pub trigger_date: String,
    pub channel: DeliveryChannel,
    pub track: ProcedureTrack,
    pub amount: u32,
    /// `days` | `weeks` | `months`
    pub unit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProceduralDeadlineResult {
    pub trigger_date: String,
    pub deemed_service_date: String,
    pub raw_end_date: String,
    pub final_date: String,
    pub recess_exempt: bool,
    pub extended_days: i64,
    pub arife_warning: Option<String>,
    pub holiday_table_warning: Option<String>,
    pub reasons: Vec<String>,
    pub disclaimer: String,
}

/// Tebligat K. m. 7/a: UETS tebligatı, ulaşma tarihini izleyen 5. günün sonunda
/// (hafta sonu / tatile denk gelse bile) tebliğ edilmiş sayılır.
pub fn compute_deemed_service_date(
    channel: DeliveryChannel,
    trigger_date: NaiveDate,
) -> (NaiveDate, Option<String>) {
    if channel == DeliveryChannel::Uets {
        let deemed = trigger_date + Duration::days(5);
        let note = format!(
            "UETS 5. gün kuralı (Tebligat K. m. 7/a): {} ulaşma tarihinden 5 gün sonra {} tarihinde tebliğ edilmiş sayılır (hafta sonu/tatil 5. günü uzatmaz).",
            fmt_tr(trigger_date),
            fmt_tr(deemed)
        );
        (deemed, Some(note))
    } else {
        (trigger_date, None)
    }
}

pub fn calculate_procedural_deadline(
    input: &ProceduralDeadlineInput,
    rates: &LegalRates,
) -> Result<ProceduralDeadlineResult, String> {
    let trigger = NaiveDate::parse_from_str(input.trigger_date.trim(), "%Y-%m-%d")
        .map_err(|_| "Başlangıç tarihi YYYY-AA-GG biçiminde olmalıdır.".to_string())?;
    if input.amount == 0 {
        return Err("Süre miktarı 0'dan büyük olmalıdır.".to_string());
    }

    let (deemed, service_note) = compute_deemed_service_date(input.channel, trigger);
    let mut reasons = Vec::new();
    if let Some(note) = service_note {
        reasons.push(note);
    }

    let raw_end = add_unit(deemed, input.amount, &input.unit)?;
    let mut final_date = raw_end;
    let recess_exempt = input.track.is_recess_exempt();

    if recess_exempt {
        reasons.push(
            "Adli tatil istisnası (HMK m. 103 / İİK / CMK m. 331): süre adli tatilde işlemeye devam eder."
                .to_string(),
        );
    } else if in_judicial_recess(final_date) {
        let (target_day, basis) = if input.track == ProcedureTrack::Ceza {
            (3, "CMK m. 331/4 (+3 gün) uyarınca 3 Eylül'e")
        } else {
            (7, "HMK m. 104 / İYUK m. 61 (+1 hafta) uyarınca 7 Eylül'e")
        };
        if let Some(ext) = NaiveDate::from_ymd_opt(final_date.year(), 9, target_day) {
            if ext > final_date {
                final_date = ext;
                reasons.push(format!("Son gün adli tatile rastladığından {basis} uzatıldı."));
            }
        }
    }

    final_date = shift_past_holidays(final_date, rates, &mut reasons);
    let arife_warning = half_day_holiday(final_date, rates).map(|name| {
        format!(
            "Arife (yarım gün — {name}): işlemlerin saat 12:00 öncesinde tamamlanması önerilir."
        )
    });
    let max_holiday_year = rates
        .official_holidays
        .iter()
        .filter_map(|h| h.date.get(0..4).and_then(|y| y.parse::<i32>().ok()))
        .max()
        .unwrap_or(0);
    let holiday_table_warning = (max_holiday_year > 0 && final_date.year() > max_holiday_year).then(|| {
        format!(
            "{} yılı resmî tatil tablosu yüklü değil (son yıl: {max_holiday_year}). Ayarlar'dan güncelleyin.",
            final_date.year()
        )
    });
    reasons.push("İdari izin günleri kanuni süreleri uzatmaz.".to_string());

    Ok(ProceduralDeadlineResult {
        trigger_date: trigger.format("%Y-%m-%d").to_string(),
        deemed_service_date: deemed.format("%Y-%m-%d").to_string(),
        raw_end_date: raw_end.format("%Y-%m-%d").to_string(),
        final_date: final_date.format("%Y-%m-%d").to_string(),
        recess_exempt,
        extended_days: (final_date - raw_end).num_days(),
        arife_warning,
        holiday_table_warning,
        reasons,
        disclaimer: "Kukla bir hatırlatıcıdır; süre sorumluluğu avukattadır.".to_string(),
    })
}

fn add_unit(start: NaiveDate, amount: u32, unit: &str) -> Result<NaiveDate, String> {
    match unit.trim().to_ascii_lowercase().as_str() {
        "days" | "gun" | "gün" => Ok(start + Duration::days(i64::from(amount))),
        "weeks" | "hafta" => Ok(start + Duration::weeks(i64::from(amount))),
        "months" | "ay" => start
            .checked_add_months(Months::new(amount))
            .ok_or_else(|| "Ay eklenirken tarih sınırı aşıldı.".to_string()),
        other => Err(format!("Desteklenmeyen süre birimi: {other}")),
    }
}

fn shift_past_holidays(mut date: NaiveDate, rates: &LegalRates, reasons: &mut Vec<String>) -> NaiveDate {
    loop {
        if let Some(name) = full_day_holiday(date, rates) {
            reasons.push(format!("{} resmî tatil ({name}) nedeniyle sonraki iş gününe uzatıldı.", fmt_tr(date)));
            date += Duration::days(1);
            continue;
        }
        match date.weekday() {
            Weekday::Sat => {
                reasons.push(format!("{} Cumartesi olduğu için Pazartesi'ye uzatıldı.", fmt_tr(date)));
                date += Duration::days(2);
            }
            Weekday::Sun => {
                reasons.push(format!("{} Pazar olduğu için Pazartesi'ye uzatıldı.", fmt_tr(date)));
                date += Duration::days(1);
            }
            _ => break,
        }
    }
    date
}

fn in_judicial_recess(date: NaiveDate) -> bool {
    (date.month() == 7 && date.day() >= 20) || date.month() == 8
}

fn full_day_holiday(date: NaiveDate, rates: &LegalRates) -> Option<&str> {
    let key = date.format("%Y-%m-%d").to_string();
    rates
        .official_holidays
        .iter()
        .find(|h| !h.half_day && h.date == key)
        .map(|h| h.name.as_str())
}

fn half_day_holiday(date: NaiveDate, rates: &LegalRates) -> Option<&str> {
    let key = date.format("%Y-%m-%d").to_string();
    rates
        .official_holidays
        .iter()
        .find(|h| h.half_day && h.date == key)
        .map(|h| h.name.as_str())
}

fn fmt_tr(date: NaiveDate) -> String {
    date.format("%d.%m.%Y").to_string()
}
