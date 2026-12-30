use std::io::Read;

use kukla_lib::core::calculators::rates::default_rates;
use kukla_lib::core::filing::appeal_autopsy::{run_judgment_autopsy, AppealAutopsyInput};
use kukla_lib::core::filing::expert_audit::{audit_expert_report, ExpertAuditInput};
use kukla_lib::core::filing::mediation_sim::{
    audit_mediation_vs_petition, simulate_claim_strategy, ClaimStrategyInput,
};
use kukla_lib::core::filing::preflight::{
    build_uyap_dispatch_bundle, run_preflight_audit, ExhibitInput, PreflightContext,
};
use kukla_lib::core::udf::parse_udf;
use kukla_lib::core::udf_write::{build_rich_udf_bytes, UdfBlock};

#[test]
fn rich_udf_roundtrip_preserves_utf16_and_blocks() {
    let blocks = vec![
        UdfBlock::CourtHeader("İSTANBUL NÖBETÇİ İŞ MAHKEMESİNE".to_string()),
        UdfBlock::SectionTitle("AÇIKLAMALAR".to_string()),
        UdfBlock::BodyParagraph("Müvekkil ğüşiöçİ karakterleriyle iş akdini feshetmiştir.".to_string()),
        UdfBlock::PrecedentQuote("Yargıtay 9. HD, 2024/112 E., 2024/990 K.".to_string()),
        UdfBlock::ExhibitItem("EK-1: SGK hizmet dökümü".to_string()),
        UdfBlock::SignatureBlock("Davacı Vekili".to_string()),
    ];
    let bytes = build_rich_udf_bytes(&blocks).expect("rich udf bytes");
    let dir = std::env::temp_dir().join(format!("kukla_wave3_udf_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create tempdir");
    let path = dir.join("rich.udf");
    std::fs::write(&path, &bytes).expect("write udf");

    let doc = parse_udf(&path).expect("parse udf");
    assert!(doc.text.contains("ğüşiöçİ"));
    assert!(doc.text.contains("EK-1: SGK hizmet dökümü"));

    let file = std::fs::File::open(&path).expect("open zip");
    let mut zip = zip::ZipArchive::new(file).expect("zip");
    let mut xml = String::new();
    zip.by_name("content.xml")
        .expect("content.xml")
        .read_to_string(&mut xml)
        .expect("read xml");
    assert!(xml.contains(r#"Alignment="1""#));
    assert!(xml.contains(r#"LeftIndent="36.0""#));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn expert_audit_detects_hmk266_and_labor_delta_and_islah_fee() {
    let rates = default_rates();
    let base_input = ExpertAuditInput {
        report_text: "Dosya incelendiğinde fesih haklıdır ve davanın reddi gerekir. Toplam 180.000,00 TL hesaplanmıştır.".to_string(),
        start_date: Some("2020-01-01".to_string()),
        end_date: Some("2024-01-01".to_string()),
        gross_monthly_tl: Some(25_000.0),
        unused_leave_days: Some(0),
        reported_severance_tl: Some(50_000.0),
        reported_notice_tl: Some(20_000.0),
        reported_total_tl: 180_000.0,
        claimed_amount_tl: 10_000.0,
        court_kind: "is".to_string(),
        is_belirsiz_alacak: true,
        previous_root_total_tl: Some(150_000.0),
    };

    let rep_107 = audit_expert_report(&base_input, &rates).expect("audit 107");
    assert!(!rep_107.overreach_flags.is_empty());
    assert!(rep_107.deltas.iter().any(|d| d.status == "eksik_hesap"));
    assert_eq!(rep_107.root_vs_supplement_delta_tl, Some(30_000.0));
    assert_eq!(rep_107.amendment_mode, "hmk_107_bedel_artirim");
    assert!(rep_107.amendment_fee_tl > 0.0);

    let mut islah_input = base_input;
    islah_input.is_belirsiz_alacak = false;
    let rep_176 = audit_expert_report(&islah_input, &rates).expect("audit 176");
    assert_eq!(rep_176.amendment_mode, "hmk_176_islah");
    assert!(rep_176.warnings.iter().any(|w| w.contains("zamanaşımı")));
}

#[test]
fn appeal_autopsy_checks_thresholds_hmk355_tehir_and_aym() {
    let rates = default_rates();
    let final_case = run_judgment_autopsy(
        &AppealAutopsyInput {
            judgment_text: "HÜKÜM: Davanın kabulüne, 20.000 TL alacağın faiziyle tahsiline, vekalet ücreti ve yargılama giderine karar verildi.".to_string(),
            stage: "istinaf".to_string(),
            court_kind: "asliye".to_string(),
            decision_year: 2026,
            disputed_amount_tl: 20_000.0,
            awarded_aaut_tl: Some(5_000.0),
            claimed_items: vec!["Kıdem tazminatı".to_string(), "Fazla mesai".to_string()],
            appeal_draft_text: "Yalnızca kıdem tazminatı hesabına itiraz ediyoruz.".to_string(),
        },
        &rates,
    )
    .expect("final autopsy");
    assert_eq!(final_case.threshold_status, "kesin");
    assert!(final_case.aym_30_day_reminder.is_some());
    assert_eq!(final_case.enforceability_status, "derhal_icra_edilebilir");
    assert_eq!(final_case.missing_hmk_355_count, 1);

    let tapu_case = run_judgment_autopsy(
        &AppealAutopsyInput {
            judgment_text: "HÜKÜM: Tapu iptal ve tescil talebinin kabulüne.".to_string(),
            stage: "istinaf".to_string(),
            court_kind: "asliye".to_string(),
            decision_year: 2026,
            disputed_amount_tl: 500_000.0,
            awarded_aaut_tl: None,
            claimed_items: vec![],
            appeal_draft_text: String::new(),
        },
        &rates,
    )
    .expect("tapu autopsy");
    assert_eq!(tapu_case.threshold_status, "acik");
    assert_eq!(tapu_case.enforceability_status, "kesinlesmeden_icra_edilemez");
}

#[test]
fn preflight_catches_leaks_hallucinations_hmk74_exhibits_and_builds_bundle() {
    let dir = std::env::temp_dir().join(format!("kukla_wave3_pf_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create tempdir");
    let exhibit_path = dir.join("sozlesme.txt");
    std::fs::write(&exhibit_path, "ornek ek").expect("write ek");

    let dirty = PreflightContext {
        draft_text: "Ahmet Yılmaz dosyasında Yargıtay 9. HD 2022/111 E. 2023/222 K. uyarınca davadan feragat ediyoruz. Bkz. EK-1 ve EK-2.".to_string(),
        active_client: "Mehmet Demir".to_string(),
        active_esas: "2026/10".to_string(),
        other_clients: vec!["Ahmet Yılmaz".to_string()],
        other_esas_list: vec!["2025/99".to_string()],
        poa_flags: vec![],
        verified_citation_keys: vec![],
        exhibits: vec![ExhibitInput {
            index: 1,
            label: "Sözleşme".to_string(),
            file_path: exhibit_path.to_string_lossy().to_string(),
            size_bytes: 8,
            has_signature: false,
        }],
        max_file_mb: 5,
    };
    let audit = run_preflight_audit(&dirty);
    assert!(!audit.passed);
    let cats: Vec<&str> = audit.issues.iter().map(|i| i.category.as_str()).collect();
    assert!(cats.contains(&"capraz_dosya_sizinti"));
    assert!(cats.contains(&"dogrulanmamis_ictihat"));
    assert!(cats.contains(&"hmk_74_yetki"));
    assert!(cats.contains(&"eksik_ek"));

    let out_dir = dir.join("bundle");
    let bundle = build_uyap_dispatch_bundle(
        &out_dir,
        "İSTANBUL İŞ MAHKEMESİNE",
        "AÇIKLAMALAR\nDilekçe metni EK-1 ile sunulmuştur.",
        &dirty.exhibits,
        5,
    )
    .expect("bundle");
    assert!(bundle.udf_roundtrip_ok);
    assert_eq!(bundle.copied_exhibits.len(), 1);
    let pdf = std::fs::read(&bundle.index_pdf_path).expect("read pdf");
    assert!(pdf.starts_with(b"%PDF"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mediation_audit_flags_missing_huak18a_claim_and_simulates_107_vs_109() {
    let med = audit_mediation_vs_petition(
        "Son tutanak: kıdem tazminatı ve ihbar tazminatı görüşüldü.",
        "Dava dilekçesi: kıdem tazminatı, ihbar tazminatı ve fazla mesai alacağı talep edilir.",
        Some("2026-01-01"),
        Some("2026-01-21"),
    );
    assert_eq!(med.pause_days, Some(21));
    assert_eq!(med.missing_from_mediation, vec!["Fazla Mesai / Çalışma".to_string()]);
    assert!(!med.warnings.is_empty());

    let rates = default_rates();
    let sim = simulate_claim_strategy(
        &ClaimStrategyInput {
            estimated_total_tl: 300_000.0,
            initial_partial_tl: 10_000.0,
            expected_months: 24,
            annual_interest_percent: 24.0,
            court_kind: "is".to_string(),
            has_prior_default_notice: false,
        },
        &rates,
    )
    .expect("simulate");
    assert_eq!(sim.options.len(), 3);
    assert!(sim.options[1].projected_interest_tl > sim.options[2].projected_interest_tl);
    assert!(sim.options[0].upfront_fee_tl > sim.options[1].upfront_fee_tl);
}
