use chrono::{Duration, Months, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnforcementFileInput {
    pub file_no: String,
    pub debtor_name: String,
    /// `ilamsiz | kambiyo | ilamli | kira_tahliye`
    pub tracking_kind: String,
    /// `takip_acildi | odeme_emri_teblig | itiraz_edildi | kesinlesti | haciz_uygulandi | satis_asamasinda | tahsil_kapandi`
    pub stage: String,
    pub principal_tl: f64,
    #[serde(default)]
    pub opening_interest_tl: f64,
    #[serde(default)]
    pub expenses_and_fees_tl: f64,
    pub annual_interest_percent: f64,
    pub tracking_date: String,
    #[serde(default)]
    pub service_date: Option<String>,
    #[serde(default)]
    pub objection_date: Option<String>,
    #[serde(default)]
    pub seizure_date: Option<String>,
    #[serde(default)]
    pub third_party_notice_date: Option<String>,
    #[serde(default)]
    pub has_salary_garnishment: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnforcementDeadlineAlert {
    pub code: String,
    pub statute: String,
    pub title: String,
    pub due_date: String,
    pub days_left: i64,
    pub severity: String,
    pub action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnforcementLifecycleReport {
    pub stage_label: String,
    pub next_actions: Vec<String>,
    pub alerts: Vec<EnforcementDeadlineAlert>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartialPaymentInput {
    pub payment_date: String,
    pub amount_tl: f64,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tbk100LedgerRow {
    pub date: String,
    pub event: String,
    pub days_elapsed: i64,
    pub accrued_interest_tl: f64,
    pub payment_tl: f64,
    pub applied_to_expenses_tl: f64,
    pub applied_to_interest_tl: f64,
    pub applied_to_principal_tl: f64,
    pub remaining_expenses_tl: f64,
    pub remaining_interest_tl: f64,
    pub remaining_principal_tl: f64,
    pub remaining_total_tl: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tbk100LedgerReport {
    pub as_of_date: String,
    pub rows: Vec<Tbk100LedgerRow>,
    pub total_paid_tl: f64,
    pub total_interest_accrued_tl: f64,
    pub remaining_expenses_tl: f64,
    pub remaining_interest_tl: f64,
    pub remaining_principal_tl: f64,
    pub remaining_total_tl: f64,
    pub tbk100_summary: String,
}

fn parse_iso(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

fn push_alert(
    alerts: &mut Vec<EnforcementDeadlineAlert>,
    as_of: NaiveDate,
    code: &str,
    statute: &str,
    title: &str,
    due: NaiveDate,
    action: &str,
) {
    let days_left = (due - as_of).num_days();
    let severity = if days_left <= 15 {
        "kritik"
    } else if days_left <= 60 {
        "yuksek"
    } else {
        "bilgi"
    };
    alerts.push(EnforcementDeadlineAlert {
        code: code.to_string(),
        statute: statute.to_string(),
        title: title.to_string(),
        due_date: due.format("%Y-%m-%d").to_string(),
        days_left,
        severity: severity.to_string(),
        action: action.to_string(),
    });
}

/// İcra takip dosyasının İİK 67/68/78/89/106/356 aşama durumunu ve süre uyarılarını üretir.
pub fn evaluate_enforcement_lifecycle(
    file: &EnforcementFileInput,
    as_of: NaiveDate,
) -> EnforcementLifecycleReport {
    let mut alerts = Vec::new();
    let (stage_label, next_actions) = match file.stage.as_str() {
        "takip_acildi" => ("Takip Açıldı", vec!["Ödeme emri tebligat akıbetini takip edin.".to_string()]),
        "odeme_emri_teblig" => ("Ödeme Emri Tebliğ Edildi", vec!["İtiraz/ödeme süresinin dolmasını bekleyip kesinleşme alın.".to_string()]),
        "itiraz_edildi" => ("İtiraz Edildi (Takip Durdu)", vec!["İİK m. 68 kaldırma (6 ay) veya İİK m. 67 iptal (1 yıl) davasını açın.".to_string()]),
        "kesinlesti" => ("Takip Kesinleşti", vec!["İİK m. 78 kapsamında 1 yıl içinde haciz talep edin.".to_string()]),
        "haciz_uygulandi" => ("Haciz Uygulandı", vec!["İİK m. 106 kapsamında 1 yıl içinde satış talep edin.".to_string()]),
        "satis_asamasinda" => ("Satış Aşamasında", vec!["Kıymet takdiri ve ihale ilan tebligatlarını izleyin.".to_string()]),
        "tahsil_kapandi" => ("Tahsil / Kapalı", vec!["Haciz fekki ve dosya kapatma işlemlerini doğrulayın.".to_string()]),
        _ => ("Takipte", vec!["Dosya aşamasını güncelleyin.".to_string()]),
    };

    if let Some(svc) = file.service_date.as_deref().and_then(parse_iso) {
        if file.stage == "odeme_emri_teblig" {
            let days = if file.tracking_kind == "kambiyo" { 5 } else { 7 };
            push_alert(&mut alerts, as_of, "kesinlesme", "İİK m. 62 / 168", "İtiraz Süresi Sonu", svc + Duration::days(days), "İtiraz gelmezse kesinleşme şerhi alın.");
        }
        if matches!(file.stage.as_str(), "odeme_emri_teblig" | "kesinlesti") {
            push_alert(&mut alerts, as_of, "iik_78_haciz", "İİK m. 78/2", "Haciz İsteme Hakkı Düşme Tarihi", svc.checked_add_months(Months::new(12)).unwrap_or(svc + Duration::days(365)), "Süresinde haciz istenmezse takip düşer.");
        }
    }

    if let Some(obj) = file.objection_date.as_deref().and_then(parse_iso) {
        let m6 = obj.checked_add_months(Months::new(6)).unwrap_or(obj + Duration::days(180));
        let y1 = obj.checked_add_months(Months::new(12)).unwrap_or(obj + Duration::days(365));
        push_alert(&mut alerts, as_of, "iik_68", "İİK m. 68", "İtirazın Kaldırılması Son Günü", m6, "İİK m. 68/1 belge varsa İcra Hukuk Mahkemesine başvurun.");
        push_alert(&mut alerts, as_of, "iik_67", "İİK m. 67", "İtirazın İptali Son Günü", y1, "Genel mahkemede itirazın iptali ve icra inkar tazminatı davası açın.");
    }

    if let Some(sz) = file.seizure_date.as_deref().and_then(parse_iso) {
        let y1 = sz.checked_add_months(Months::new(12)).unwrap_or(sz + Duration::days(365));
        push_alert(&mut alerts, as_of, "iik_106", "İİK m. 106", "Satış İsteme Süresi Sonu", y1, "7343 s. Kanun uyarınca taşınır/taşınmaz için 1 yıl içinde satış isteyip avansı yatırın.");
    }

    if let Some(n1) = file.third_party_notice_date.as_deref().and_then(parse_iso) {
        push_alert(&mut alerts, as_of, "iik_89_1", "İİK m. 89/1", "1. Haciz İhbarnamesi İtiraz Sonu", n1 + Duration::days(7), "İtiraz yoksa 89/2 gönderin.");
        push_alert(&mut alerts, as_of, "iik_89_2", "İİK m. 89/2", "2. Haciz İhbarnamesi (Tahmini)", n1 + Duration::days(14), "Cevap yoksa 89/3 aşamasına geçin.");
        push_alert(&mut alerts, as_of, "iik_89_3", "İİK m. 89/3", "3. İhbarname Menfi Tespit Sonu (Tahmini)", n1 + Duration::days(29), "Bildirim tarihinden itibaren 15 gün içinde takip edin.");
    }

    if file.has_salary_garnishment {
        alerts.push(EnforcementDeadlineAlert {
            code: "iik_356".to_string(),
            statute: "İİK m. 356".to_string(),
            title: "Maaş Haczi İşveren Sorumluluğu".to_string(),
            due_date: as_of.format("%Y-%m-%d").to_string(),
            days_left: 0,
            severity: "bilgi".to_string(),
            action: "İşveren kesinti yapıp yatırmazsa İİK m. 356 gereği doğrudan işverene takip/haciz talep edilebilir.".to_string(),
        });
    }

    EnforcementLifecycleReport {
        stage_label: stage_label.to_string(),
        next_actions,
        alerts,
    }
}

/// Kuruş-hassas (i64/i128 tamsayı) TBK m. 100 hareketli icra kapak hesabı.
/// Her ödemede mahsup sırası: Masraf/Harç -> İşlemiş Faiz -> Asıl Alacak.
pub fn calculate_tbk100_ledger(
    tracking_date: &str,
    principal_tl: f64,
    opening_interest_tl: f64,
    expenses_tl: f64,
    annual_interest_percent: f64,
    payments: &[PartialPaymentInput],
    as_of_date: &str,
) -> Result<Tbk100LedgerReport, String> {
    let start = parse_iso(tracking_date).ok_or("Takip tarihi YYYY-AA-GG olmalıdır.")?;
    let as_of = parse_iso(as_of_date).ok_or("Hesap tarihi YYYY-AA-GG olmalıdır.")?;
    if !principal_tl.is_finite() || principal_tl < 0.0 {
        return Err("Asıl alacak negatif olamaz.".to_string());
    }

    let mut rem_exp = to_kurus(expenses_tl.max(0.0));
    let mut rem_int = to_kurus(opening_interest_tl.max(0.0));
    let mut rem_pri = to_kurus(principal_tl);
    let rate_bps = (annual_interest_percent.clamp(0.0, 300.0) * 100.0).round() as i128;

    let mut rows = vec![make_row(start, "acilis", 0, 0, 0, 0, 0, 0, rem_exp, rem_int, rem_pri)];
    let mut cursor = start;
    let mut total_paid = 0i64;
    let mut total_accrued = rem_int;

    let mut sorted: Vec<(NaiveDate, i64)> = payments
        .iter()
        .filter_map(|p| parse_iso(&p.payment_date).map(|d| (d, to_kurus(p.amount_tl.max(0.0)))))
        .filter(|(d, amt)| *amt > 0 && *d >= start && *d <= as_of)
        .collect();
    sorted.sort_by_key(|(d, _)| *d);

    for (pdate, amount) in sorted {
        let days = (pdate - cursor).num_days().max(0);
        let accrued = simple_interest_kurus(rem_pri, rate_bps, days);
        rem_int += accrued;
        total_accrued += accrued;

        let pay_exp = amount.min(rem_exp);
        rem_exp -= pay_exp;
        let rem_pay = amount - pay_exp;

        let pay_int = rem_pay.min(rem_int);
        rem_int -= pay_int;
        let rem_pay = rem_pay - pay_int;

        let pay_pri = rem_pay.min(rem_pri);
        rem_pri -= pay_pri;

        total_paid += amount;
        cursor = pdate;
        rows.push(make_row(pdate, "odeme", days, accrued, amount, pay_exp, pay_int, pay_pri, rem_exp, rem_int, rem_pri));
    }

    let final_days = (as_of - cursor).num_days().max(0);
    if final_days > 0 || rows.len() == 1 {
        let accrued = simple_interest_kurus(rem_pri, rate_bps, final_days);
        rem_int += accrued;
        total_accrued += accrued;
        rows.push(make_row(as_of, "kapanis", final_days, accrued, 0, 0, 0, 0, rem_exp, rem_int, rem_pri));
    }

    let rem_total = rem_exp + rem_int + rem_pri;
    Ok(Tbk100LedgerReport {
        as_of_date: as_of.format("%Y-%m-%d").to_string(),
        rows,
        total_paid_tl: from_kurus(total_paid),
        total_interest_accrued_tl: from_kurus(total_accrued),
        remaining_expenses_tl: from_kurus(rem_exp),
        remaining_interest_tl: from_kurus(rem_int),
        remaining_principal_tl: from_kurus(rem_pri),
        remaining_total_tl: from_kurus(rem_total),
        tbk100_summary: format!(
            "TBK m. 100 Kalan Bakiye ({}): Masraf {:.2} TL + Faiz {:.2} TL + Asıl Alacak {:.2} TL = {:.2} TL",
            as_of.format("%Y-%m-%d"),
            from_kurus(rem_exp),
            from_kurus(rem_int),
            from_kurus(rem_pri),
            from_kurus(rem_total)
        ),
    })
}

fn to_kurus(tl: f64) -> i64 {
    (tl * 100.0).round() as i64
}

fn from_kurus(k: i64) -> f64 {
    (k as f64) / 100.0
}

fn simple_interest_kurus(principal_k: i64, rate_bps: i128, days: i64) -> i64 {
    if principal_k <= 0 || rate_bps <= 0 || days <= 0 {
        return 0;
    }
    ((principal_k as i128 * rate_bps * days as i128 + 1_825_000) / 3_650_000) as i64
}

#[allow(clippy::too_many_arguments)]
fn make_row(
    date: NaiveDate,
    event: &str,
    days: i64,
    accrued: i64,
    payment: i64,
    app_exp: i64,
    app_int: i64,
    app_pri: i64,
    rem_exp: i64,
    rem_int: i64,
    rem_pri: i64,
) -> Tbk100LedgerRow {
    Tbk100LedgerRow {
        date: date.format("%Y-%m-%d").to_string(),
        event: event.to_string(),
        days_elapsed: days,
        accrued_interest_tl: from_kurus(accrued),
        payment_tl: from_kurus(payment),
        applied_to_expenses_tl: from_kurus(app_exp),
        applied_to_interest_tl: from_kurus(app_int),
        applied_to_principal_tl: from_kurus(app_pri),
        remaining_expenses_tl: from_kurus(rem_exp),
        remaining_interest_tl: from_kurus(rem_int),
        remaining_principal_tl: from_kurus(rem_pri),
        remaining_total_tl: from_kurus(rem_exp + rem_int + rem_pri),
    }
}
