use kukla_lib::db::sqlite::{
    CaseDeadlineInput, CaseDecisionInput, CaseFolderInput, MetadataDb,
};

#[test]
fn case_workspace_crud_decisions_and_deadlines() {
    let db = MetadataDb::connect_memory().expect("in-memory db");

    let folder_id = db
        .create_case_folder(&CaseFolderInput {
            title: "Yılmaz / ABC Ltd. — İşe İade".into(),
            client_name: "Ahmet Yılmaz".into(),
            court_info: "İstanbul 12. İş Mahkemesi".into(),
            esas_no: "2026/104".into(),
            tags: "işe iade, kıdem".into(),
            notes: "Fesih bildirimi 10.03.2026 tarihinde tebliğ edildi.".into(),
            status: "acik".into(),
        })
        .expect("create folder");

    let folders = db.list_case_folders().expect("list folders");
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0].id, folder_id);

    let dec_id = db
        .attach_case_decision(&CaseDecisionInput {
            folder_id,
            decision_key: "yargitay-9hd-2025-100".into(),
            source: "Yargitay".into(),
            daire: "9. Hukuk Dairesi".into(),
            esas_no: "2025/100".into(),
            karar_no: "2025/200".into(),
            karar_tarihi: "2025-05-12".into(),
            snippet: "İşe iade davasında geçerli fesih ispat yükü işverendedir.".into(),
            full_text: String::new(),
            stance: "lehe".into(),
            note: "İspat yükü için güçlü emsal".into(),
        })
        .expect("attach decision");

    db.update_case_decision_meta(dec_id, "aleyhe", "Güncellenmiş not")
        .expect("update meta");
    let decisions = db.list_case_decisions(folder_id).expect("list decisions");
    assert_eq!(decisions.len(), 1);
    assert_eq!(decisions[0].stance, "aleyhe");

    let dl_id = db
        .add_case_deadline(&CaseDeadlineInput {
            folder_id,
            title: "Cevap dilekçesi kesin süre".into(),
            due_date: "2026-01-01".into(),
            kind: "kesin_sure".into(),
            note: String::new(),
        })
        .expect("add deadline");

    let upcoming = db.list_upcoming_deadlines(3650).expect("upcoming");
    assert_eq!(upcoming.len(), 1);
    assert_eq!(upcoming[0].id, dl_id);

    db.set_case_deadline_done(dl_id, true).expect("mark done");
    let upcoming_after = db.list_upcoming_deadlines(3650).expect("upcoming after");
    assert!(upcoming_after.is_empty());

    db.delete_case_folder(folder_id).expect("delete folder");
    assert!(db.list_case_folders().unwrap().is_empty());
    assert!(db.list_case_decisions(folder_id).unwrap().is_empty());
}

#[test]
fn list_open_deadlines_returns_all_open_beyond_twenty_limit() {
    let db = MetadataDb::connect_memory().expect("in-memory db");
    let folder_id = db
        .create_case_folder(&CaseFolderInput {
            title: "Toplu Süre Dosyası".into(),
            client_name: String::new(),
            court_info: String::new(),
            esas_no: String::new(),
            tags: String::new(),
            notes: String::new(),
            status: "acik".into(),
        })
        .expect("create folder");

    for i in 1..=25 {
        db.add_case_deadline(&CaseDeadlineInput {
            folder_id,
            title: format!("Süre {}", i),
            due_date: format!("2026-12-{:02}", (i % 28) + 1),
            kind: "diger".into(),
            note: String::new(),
        })
        .expect("add open deadline");
    }
    let done_id = db
        .add_case_deadline(&CaseDeadlineInput {
            folder_id,
            title: "Tamamlanan süre".into(),
            due_date: "2026-12-01".into(),
            kind: "diger".into(),
            note: String::new(),
        })
        .expect("add done deadline");
    db.set_case_deadline_done(done_id, true).expect("mark done");

    assert_eq!(db.list_upcoming_deadlines(3650).unwrap().len(), 20);
    assert_eq!(db.list_open_deadlines().unwrap().len(), 25);
}
