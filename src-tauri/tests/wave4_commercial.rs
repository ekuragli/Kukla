use std::io::Read;

use chrono::NaiveDate;
use kukla_lib::core::commercial::docx_redline::{build_track_changes_docx_bytes, RedlineComment};
use kukla_lib::core::commercial::enforcement_lifecycle::{
    calculate_tbk100_ledger, evaluate_enforcement_lifecycle, EnforcementFileInput,
    PartialPaymentInput,
};
use kukla_lib::core::commercial::playbook::{
    audit_contract_playbook, ContractAuditInput, CustomPlaybookRule,
};
use kukla_lib::core::docx_read::read_docx_text;
use kukla_lib::db::sqlite::{CaseFolderInput, MetadataDb};

#[test]
fn playbook_detects_turkish_mandatory_law_traps() {
    let text = "Şirket hiçbir şekilde sorumlu değildir. Kira bedeli gecikirse cezai şart ve muacceliyet uygulanır. \
                İstanbul mahkemeleri yetkilidir. İşçi tüm haklarından ibra eder. Rekabet yasağı 5 yıl sürer.";
    let report = audit_contract_playbook(&ContractAuditInput {
        contract_text: text.to_string(),
        party_role: "isci".to_string(),
        is_counterparty_merchant: false,
        custom_rules: vec![CustomPlaybookRule {
            keyword: "5 yıl".to_string(),
            title: "Uzun Süre".to_string(),
            fallback_clause: "En fazla 1 yıl".to_string(),
        }],
    });

    let codes: Vec<&str> = report.findings.iter().map(|f| f.code.as_str()).collect();
    assert!(codes.contains(&"tbk_115_sorumsuzluk"));
    assert!(codes.contains(&"tbk_344_346_kira"));
    assert!(codes.contains(&"hmk_17_yetki"));
    assert!(codes.contains(&"tbk_444_rekabet"));
    assert!(codes.contains(&"tbk_420_ibra"));
    assert!(codes.contains(&"custom_1"));
    assert!(report.critical_count >= 3);
    assert_eq!(report.risk_score, 100);
}

#[test]
fn redline_docx_generates_real_ooxml_track_changes_and_comments() {
    let comments = vec![RedlineComment {
        id: 1,
        anchor_snippet: "sorumlu değildir".to_string(),
        author: "Av. Test".to_string(),
        text: "TBK m. 115 riski".to_string(),
    }];
    let (bytes, ins, del) = build_track_changes_docx_bytes(
        "Müzakere Taslağı",
        "Av. Test",
        "Satıcı hiçbir şekilde sorumlu değildir.\nSabit madde.",
        "Satıcı ağır kusurundan sorumludur.\nSabit madde.",
        &comments,
    )
    .expect("redline docx");
    assert!(ins > 0 && del > 0);

    let dir = std::env::temp_dir().join(format!("kukla_wave4_docx_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let path = dir.join("redline.docx");
    std::fs::write(&path, &bytes).expect("write");

    let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).expect("open")).expect("zip");
    let mut doc_xml = String::new();
    zip.by_name("word/document.xml").expect("doc").read_to_string(&mut doc_xml).expect("read");
    assert!(doc_xml.contains("<w:del "));
    assert!(doc_xml.contains("<w:ins "));
    assert!(doc_xml.contains(r#"<w:commentRangeStart w:id="1"/>"#));
    assert!(doc_xml.contains(r#"<w:commentReference w:id="1"/>"#));

    let mut comments_xml = String::new();
    zip.by_name("word/comments.xml").expect("comments").read_to_string(&mut comments_xml).expect("read");
    assert!(comments_xml.contains("TBK m. 115 riski"));

    let plain = read_docx_text(&path).expect("read_docx_text");
    assert!(plain.contains("Sabit madde."));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn enforcement_lifecycle_computes_iik_67_68_78_89_106_356_alerts() {
    let as_of = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
    let rep = evaluate_enforcement_lifecycle(
        &EnforcementFileInput {
            file_no: "2026/100".to_string(),
            debtor_name: "Borçlu A.Ş.".to_string(),
            tracking_kind: "ilamsiz".to_string(),
            stage: "itiraz_edildi".to_string(),
            principal_tl: 100_000.0,
            opening_interest_tl: 0.0,
            expenses_and_fees_tl: 5_000.0,
            annual_interest_percent: 24.0,
            tracking_date: "2026-01-01".to_string(),
            service_date: Some("2026-01-10".to_string()),
            objection_date: Some("2026-01-15".to_string()),
            seizure_date: Some("2026-03-01".to_string()),
            third_party_notice_date: Some("2026-05-20".to_string()),
            has_salary_garnishment: true,
        },
        as_of,
    );
    let codes: Vec<&str> = rep.alerts.iter().map(|a| a.code.as_str()).collect();
    assert!(codes.contains(&"iik_68"));
    assert!(codes.contains(&"iik_67"));
    assert!(codes.contains(&"iik_106"));
    assert!(codes.contains(&"iik_89_1"));
    assert!(codes.contains(&"iik_89_2"));
    assert!(codes.contains(&"iik_89_3"));
    assert!(codes.contains(&"iik_356"));
}

#[test]
fn tbk100_ledger_is_kurus_exact_and_follows_waterfall_order() {
    // 100.000 TL anapara, 5.000 TL masraf, %24 faiz, 365 gün = tam 24.000,00 TL faiz
    // Ödeme 40.000 TL -> 5.000 masraf + 24.000 faiz + 11.000 anapara = kalan 89.000,00 TL anapara!
    let ledger = calculate_tbk100_ledger(
        "2025-01-01",
        100_000.0,
        0.0,
        5_000.0,
        24.0,
        &[PartialPaymentInput {
            payment_date: "2026-01-01".to_string(),
            amount_tl: 40_000.0,
            note: "Kısmi tahsilat".to_string(),
        }],
        "2026-01-01",
    )
    .expect("ledger");

    assert_eq!(ledger.total_interest_accrued_tl, 24_000.0);
    assert_eq!(ledger.remaining_expenses_tl, 0.0);
    assert_eq!(ledger.remaining_interest_tl, 0.0);
    assert_eq!(ledger.remaining_principal_tl, 89_000.0);
    assert_eq!(ledger.remaining_total_tl, 89_000.0);
    let pay_row = &ledger.rows[1];
    assert_eq!(pay_row.applied_to_expenses_tl, 5_000.0);
    assert_eq!(pay_row.applied_to_interest_tl, 24_000.0);
    assert_eq!(pay_row.applied_to_principal_tl, 11_000.0);
}

#[test]
fn sqlite_persists_enforcement_files_and_payments() {
    let db = MetadataDb::connect_memory().expect("db");
    let folder_id = db
        .create_case_folder(&CaseFolderInput {
            title: "İcra Portföy Testi".to_string(),
            client_name: "Alacaklı Ltd.".to_string(),
            court_info: "İstanbul İcra".to_string(),
            esas_no: "2026/10".to_string(),
            tags: String::new(),
            notes: String::new(),
            status: "acik".to_string(),
        })
        .expect("folder");
    let file_id = db
        .upsert_enforcement_file(
            folder_id,
            None,
            &EnforcementFileInput {
                file_no: "2026/55".to_string(),
                debtor_name: "Borçlu".to_string(),
                tracking_kind: "kambiyo".to_string(),
                stage: "kesinlesti".to_string(),
                principal_tl: 50_000.0,
                opening_interest_tl: 0.0,
                expenses_and_fees_tl: 2_000.0,
                annual_interest_percent: 24.0,
                tracking_date: "2026-01-01".to_string(),
                service_date: None,
                objection_date: None,
                seizure_date: None,
                third_party_notice_date: None,
                has_salary_garnishment: false,
            },
        )
        .expect("file");
    db.add_enforcement_payment(file_id, "2026-02-01", 10_000.0, "Banka").expect("pay");
    assert_eq!(db.list_enforcement_files(folder_id).expect("list").len(), 1);
    assert_eq!(db.list_enforcement_payments(file_id).expect("pays").len(), 1);
    db.delete_enforcement_file(file_id).expect("del");
    assert!(db.list_enforcement_files(folder_id).expect("list2").is_empty());
}
