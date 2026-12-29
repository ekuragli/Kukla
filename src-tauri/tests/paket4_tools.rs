use kukla_lib::core::calculators::{
    enforcement::{calculate_enforcement, EnforcementInput},
    mediation::{calculate_mediation, MediationInput},
    rates::{default_rates, LegalRates},
    rent_cpi::{calculate_rent_cpi, RentCpiInput},
};
use kukla_lib::core::calendar::build_ics_calendar;
use kukla_lib::db::sqlite::CaseDeadline;

#[test]
fn enforcement_calculates_cover_total_and_stages() {
    let rates = default_rates();
    let res = calculate_enforcement(
        &EnforcementInput {
            principal_tl: 100_000.0,
            accrued_interest_tl: 20_000.0,
            stage: "haciz_sonrasi".into(),
            other_expenses_tl: 500.0,
            include_attorney_fee: true,
        },
        &rates,
    )
    .expect("enforcement calc");

    assert_eq!(res.base_claim_tl, 120_000.0);
    assert_eq!(res.collection_rate_percent, 9.1);
    assert!(res.attorney_fee_tl >= rates.enforcement.min_attorney_fee_tl);
    assert!(res.total_cover_tl > res.base_claim_tl);
}

#[test]
fn mediation_handles_agreement_and_hourly_disagreement() {
    let rates = default_rates();
    let agreed = calculate_mediation(
        &MediationInput {
            dispute_amount_tl: 500_000.0,
            agreed: true,
            party_count: 2,
            hours: 2.0,
            vat_percent: 20.0,
        },
        &rates,
    )
    .expect("mediation agreed");
    // 300k * 6% (18k) + 200k * 5% (10k) = 28,000 + 20% KDV = 33,600
    assert_eq!(agreed.base_fee_tl, 28_000.0);
    assert_eq!(agreed.total_tl, 33_600.0);
    assert_eq!(agreed.per_party_tl, 16_800.0);

    let disagreed = calculate_mediation(
        &MediationInput {
            dispute_amount_tl: 500_000.0,
            agreed: false,
            party_count: 3,
            hours: 3.0,
            vat_percent: 20.0,
        },
        &rates,
    )
    .expect("mediation disagreed");
    assert_eq!(disagreed.base_fee_tl, 5_400.0);
}

#[test]
fn rent_cpi_and_legacy_rates_deserialization() {
    let rates = default_rates();
    let res = calculate_rent_cpi(
        &RentCpiInput {
            current_amount_tl: 20_000.0,
            period: Some("2026-01".into()),
            custom_rate_percent: None,
        },
        &rates,
    )
    .expect("rent cpi");
    assert_eq!(res.applied_rate_percent, 35.4);
    assert_eq!(res.new_monthly_tl, 27_080.0);
    assert_eq!(res.yearly_difference_tl, 84_960.0);

    // Older JSON without enforcement/mediation/cpi_rates must still deserialize cleanly.
    let mut val = serde_json::to_value(&rates).unwrap();
    let obj = val.as_object_mut().unwrap();
    obj.remove("enforcement");
    obj.remove("mediation");
    obj.remove("cpi_rates");
    let legacy: LegalRates = serde_json::from_value(val).expect("legacy rates ok");
    assert!(legacy.enforcement.application_fee_tl > 0.0);
    assert!(!legacy.mediation.brackets.is_empty());
    assert!(!legacy.cpi_rates.is_empty());
}

#[test]
fn builds_valid_rfc5545_ics_calendar() {
    let deadlines = vec![CaseDeadline {
        id: 42,
        folder_id: 7,
        folder_title: "Yılmaz / ABC".into(),
        title: "Cevap süresi; kesin".into(),
        due_date: "2026-12-31".into(),
        kind: "kesin_sure".into(),
        note: "Saat 17:00, UYAP".into(),
        done: false,
        created_at: "2026-12-01 00:00:00".into(),
    }];

    let ics = build_ics_calendar(&deadlines);
    assert!(ics.contains("BEGIN:VCALENDAR\r\n"));
    assert!(ics.contains("DTSTART;VALUE=DATE:20261231\r\n"));
    assert!(ics.contains("TRIGGER:-P3D\r\n"));
    assert!(ics.contains("TRIGGER:-P1D\r\n"));
    assert!(ics.contains("Cevap süresi\\; kesin"));
    assert!(ics.contains("END:VCALENDAR\r\n"));
}
