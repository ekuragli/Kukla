use kukla_lib::db::sqlite::MetadataDb;
use kukla_lib::models::{DecisionSource, NewCase, NewDecision};

#[test]
fn decision_insert_get_delete() {
    let db = MetadataDb::connect_memory().unwrap();
    let case_id = db
        .insert_case(&NewCase {
            query_text: "test sorgu".to_string(),
            pdf_path: None,
            pdf_hash: None,
        })
        .unwrap();
    let id = db
        .insert_decision(&NewDecision {
            case_id: Some(case_id),
            source: DecisionSource::UserUploaded,
            esas_no: Some("2024/1".to_string()),
            karar_no: None,
            karar_tarihi: None,
            daire: Some("4. HD".to_string()),
            summary: Some("Test özet".to_string()),
            ratio_decidendi: None,
            similarity_score: None,
        })
        .unwrap();

    let decision = db.get_decision(id).unwrap().expect("karar bulunmalı");
    assert_eq!(decision.esas_no.as_deref(), Some("2024/1"));

    let listed = db.list_decisions_by_source("user_uploaded").unwrap();
    assert_eq!(listed.len(), 1);

    assert!(db.delete_decision(id).unwrap());
    assert!(db.get_decision(id).unwrap().is_none());
}

#[test]
fn decision_insert_without_case_succeeds_with_fk_on() {
    let db = MetadataDb::connect_memory().unwrap();

    let upload_id = db
        .insert_decision(&NewDecision {
            case_id: None,
            source: DecisionSource::UserUploaded,
            esas_no: None,
            karar_no: None,
            karar_tarihi: None,
            daire: None,
            summary: Some("Yüklenen karar".to_string()),
            ratio_decidendi: None,
            similarity_score: None,
        })
        .expect("bağımsız user_uploaded kararı FK açıkken eklenebilmeli");

    let online_id = db
        .insert_decision(&NewDecision {
            case_id: None,
            source: DecisionSource::Yargitay,
            esas_no: Some("2024/10".to_string()),
            karar_no: Some("2024/20".to_string()),
            karar_tarihi: None,
            daire: Some("9. HD".to_string()),
            summary: Some("Çevrimiçi karar".to_string()),
            ratio_decidendi: None,
            similarity_score: None,
        })
        .expect("bağımsız çevrimiçi kararı FK açıkken eklenebilmeli");

    assert_eq!(db.get_decision(upload_id).unwrap().unwrap().case_id, None);
    assert_eq!(db.get_decision(online_id).unwrap().unwrap().case_id, None);

    let found = db
        .find_online_decision(&DecisionSource::Yargitay, Some("2024/10"), Some("2024/20"), Some("9. HD"))
        .unwrap();
    assert_eq!(found, Some(online_id));

    let deleted = db.delete_online_cached_decisions().unwrap();
    assert_eq!(deleted, 1);
    assert!(db.get_decision(online_id).unwrap().is_none());
    assert!(db.get_decision(upload_id).unwrap().is_some());
}