use kukla_lib::core::calculators::deadline::{calculate_deadline, DeadlineInput};
use kukla_lib::core::calculators::fees::{calculate_fees, FeesInput};
use kukla_lib::core::calculators::interest::{calculate_interest, InterestInput};
use kukla_lib::core::calculators::labor::{calculate_labor, LaborInput};
use kukla_lib::core::calculators::rates::{default_rates, load_rates, reset_rates, save_rates};
use std::fs;

#[test]
fn deadline_extends_over_judicial_recess_and_weekend() {
    let rates = default_rates();

    // 2026-07-10 + 2 hafta = 2026-07-24 (adli tatil) -> 2026-09-07 (Pazartesi)
    let res = calculate_deadline(
        &DeadlineInput {
            notification_date: "2026-07-10".to_string(),
            preset: "hmk_istinaf_2w".to_string(),
            custom_amount: None,
            custom_unit: None,
            subject_to_judicial_recess: true,
        },
        &rates,
    )
    .unwrap();
    assert_eq!(res.raw_end_date, "2026-07-24");
    assert_eq!(res.final_date, "2026-09-07");
    assert!(res.extended_days > 0);
    assert!(!res.reasons.is_empty());

    // 2026-10-28 + 1 gün = 2026-10-29 (Cumhuriyet Bayramı, Perşembe) -> 2026-10-30 (Cuma)
    let holiday = calculate_deadline(
        &DeadlineInput {
            notification_date: "2026-10-28".to_string(),
            preset: "custom".to_string(),
            custom_amount: Some(1),
            custom_unit: Some("days".to_string()),
            subject_to_judicial_recess: false,
        },
        &rates,
    )
    .unwrap();
    assert_eq!(holiday.final_date, "2026-10-30");
}

#[test]
fn labor_clips_severance_at_period_cap_and_calculates_notice() {
    let rates = default_rates();
    let res = calculate_labor(
        &LaborInput {
            start_date: "2023-01-01".to_string(),
            end_date: "2026-03-01".to_string(),
            gross_monthly_tl: 90_000.0,
            notice_income_tax_rate: Some(0.15),
            unused_leave_days: Some(14),
            severance_eligible: true,
            notice_eligible: true,
        },
        &rates,
    )
    .unwrap();

    // 2026 H1 tavanı uygulanmalı (90.000 değil 60.500).
    assert!((res.severance_base_tl - 60_500.0).abs() < 0.01);
    assert_eq!(res.notice_weeks, 8);
    assert!(res.severance_net_tl > 0.0);
    assert!(res.notice_net_tl > 0.0);
    assert!(res.leave_net_tl > 0.0);
    assert!(res.petition_text.contains("Kıdem Tazminatı"));
}

#[test]
fn fees_applies_progressive_aaut_and_article_13_2_cap() {
    let rates = default_rates();

    // Küçük dava değeri: AAÜT m. 13/2 uyarınca dava değerini geçemez.
    let small = calculate_fees(
        &FeesInput {
            claim_amount_tl: 5_000.0,
            court_kind: "asliye".to_string(),
            islah_delta_tl: None,
        },
        &rates,
    )
    .unwrap();
    assert!((small.aaut_fee_tl - 5_000.0).abs() < 0.01);

    // 600.000 TL: 400.000 * 0.16 + 200.000 * 0.15 = 94.000 TL
    let mid = calculate_fees(
        &FeesInput {
            claim_amount_tl: 600_000.0,
            court_kind: "asliye".to_string(),
            islah_delta_tl: Some(100_000.0),
        },
        &rates,
    )
    .unwrap();
    assert!((mid.aaut_fee_tl - 94_000.0).abs() < 0.01);
    assert!(mid.islah_fee_tl > 0.0);

    // Tüketici mahkemesi peşin harçtan muaf.
    let consumer = calculate_fees(
        &FeesInput {
            claim_amount_tl: 50_000.0,
            court_kind: "tuketici".to_string(),
            islah_delta_tl: None,
        },
        &rates,
    )
    .unwrap();
    assert_eq!(consumer.total_upfront_tl, 0.0);
}

#[test]
fn interest_splits_across_legal_rate_change_and_rates_persist() {
    let rates = default_rates();
    // 2024-06-01 tarihinde yasal faiz %9 -> %24 değişir.
    let res = calculate_interest(
        &InterestInput {
            principal_tl: 100_000.0,
            start_date: "2024-05-01".to_string(),
            end_date: "2024-07-01".to_string(),
            kind: "legal".to_string(),
        },
        &rates,
    )
    .unwrap();
    assert_eq!(res.segments.len(), 2);
    assert!((res.segments[0].annual_rate_percent - 9.0).abs() < 0.001);
    assert!((res.segments[1].annual_rate_percent - 24.0).abs() < 0.001);
    assert!(res.total_interest_tl > 0.0);

    // legal_rates.json kaydet / oku / sıfırla döngüsü.
    let dir = std::env::temp_dir().join(format!("kukla_rates_{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    let mut custom = rates.clone();
    custom.updated_at = "2027-01-01".to_string();
    save_rates(&dir, &custom).unwrap();
    assert_eq!(load_rates(&dir).updated_at, "2027-01-01");
    let reset = reset_rates(&dir).unwrap();
    assert_eq!(reset.updated_at, default_rates().updated_at);
    let _ = fs::remove_dir_all(&dir);
}
