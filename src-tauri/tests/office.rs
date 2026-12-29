use kukla_lib::core::office::{build_client_status_report, extract_timeline_and_evidence};
use kukla_lib::db::sqlite::{
    CaseDeadlineInput, CaseDecisionInput, CaseExpenseInput, CaseFolderInput, LegalSnippetInput,
    MetadataDb,
};

#[test]
fn office_ledger_snippets_timeline_and_client_report() {
    let db = MetadataDb::connect_memory().expect("in-memory db");

    let folder_id = db
        .create_case_folder(&CaseFolderInput {
            title: "Demir / XYZ A.Ş.".into(),
            client_name: "Mehmet Demir".into(),
            court_info: "Ankara 5. İş Mahkemesi".into(),
            esas_no: "2026/202".into(),
            tags: "işçi alacağı".into(),
            notes: "12.01.2026 tarihinde arabuluculuk son tutanağı imzalandı.\n2026-02-05 tarihinde dava açıldı.".into(),
            status: "acik".into(),
        })
        .expect("create folder");

    db.attach_case_decision(&CaseDecisionInput {
        folder_id,
        decision_key: "y9-2025-55".into(),
        source: "Yargitay".into(),
        daire: "9. HD".into(),
        esas_no: "2025/55".into(),
        karar_no: "2025/99".into(),
        karar_tarihi: "2025-11-10".into(),
        snippet: "Örnek emsal".into(),
        full_text: String::new(),
        stance: "lehe".into(),
        note: "Fazla mesai ispatı".into(),
    })
    .expect("attach decision");

    db.add_case_deadline(&CaseDeadlineInput {
        folder_id,
        title: "Ön inceleme duruşması".into(),
        due_date: "2026-06-15".into(),
        kind: "durusma".into(),
        note: String::new(),
    })
    .expect("add deadline");

    db.add_case_expense(&CaseExpenseInput {
        folder_id,
        entry_date: "2026-02-05".into(),
        category: "avans".into(),
        direction: "gelir".into(),
        amount_tl: 15_000.0,
        description: "Müvekkil masraf avansı".into(),
    })
    .expect("add income");
    let exp_id = db
        .add_case_expense(&CaseExpenseInput {
            folder_id,
            entry_date: "2026-02-06".into(),
            category: "harc".into(),
            direction: "gider".into(),
            amount_tl: 3_500.5,
            description: "Başvuru ve peşin harç".into(),
        })
        .expect("add expense");

    let summary = db.case_expense_summary(folder_id).expect("summary");
    assert_eq!(summary.total_income_tl, 15_000.0);
    assert_eq!(summary.total_expense_tl, 3_500.5);
    assert_eq!(summary.balance_tl, 11_499.5);

    db.delete_case_expense(exp_id).expect("delete expense");
    let summary_after = db.case_expense_summary(folder_id).expect("summary after");
    assert_eq!(summary_after.balance_tl, 15_000.0);

    let folder = db.list_case_folders().unwrap().into_iter().next().unwrap();
    let decisions = db.list_case_decisions(folder_id).unwrap();
    let deadlines = db.list_case_deadlines(folder_id).unwrap();

    let report = build_client_status_report(&folder, &decisions, &deadlines, &summary);
    assert!(report.contains("Mehmet Demir"));
    assert!(report.contains("11499.50 TL"));
    assert!(report.contains("Ön inceleme duruşması"));

    let tl = extract_timeline_and_evidence(&folder, &decisions);
    assert_eq!(tl.timeline.len(), 3);
    assert_eq!(tl.timeline[0].date, "2025-11-10");
    assert_eq!(tl.evidence.len(), 1);
    assert_eq!(tl.evidence[0].code, "Ek-1");

    let seeded = db.list_legal_snippets().expect("auto seed snippets");
    assert!(seeded.len() >= 5);
    let sid = db
        .save_legal_snippet(&LegalSnippetInput {
            id: None,
            title: "Özel Test Şablonu".into(),
            category: "Genel".into(),
            tags: "test".into(),
            content: "Örnek paragraf".into(),
        })
        .expect("save snippet");
    db.delete_legal_snippet(sid).expect("delete snippet");
}
