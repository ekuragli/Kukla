use chrono::NaiveDate;

use kukla_lib::core::legal_intel::aym::{build_aym_search_url, extract_aym_references};
use kukla_lib::core::legal_intel::citations::{build_citation_health, extract_internal_citations};
use kukla_lib::core::legal_intel::reversal_atlas::{
    assess_jurisdiction_and_finality, extract_reversal_reasons,
};
use kukla_lib::core::legal_intel::time_travel::analyze_time_travel;
use kukla_lib::db::sqlite::{CachedDocumentInput, MetadataDb, PrecedentAlertInput};
use kukla_lib::models::DecisionSource;

#[test]
fn citation_extractor_detects_change_warnings_and_health() {
    let text = "Dairemizin önceki HGK 2019/410 E. sayılı kararından dönülmesine karar verilmiş olup, \
                9. HD 2022/100 sayılı ilamına da atıf yapılmıştır.";
    let edges = extract_internal_citations("bedesten:500", text);
    assert!(edges.iter().any(|e| e.target_label.contains("Hukuk Genel Kurulu 2019/410") && e.relation == "degisiklik_uyari"));
    assert!(edges.iter().any(|e| e.target_label.contains("9. Hukuk Dairesi 2022/100")));

    let incoming = edges
        .iter()
        .filter(|e| e.relation == "degisiklik_uyari")
        .cloned()
        .collect();
    let health = build_citation_health("daire", "818 sayılı BK hükümleri incelendi.", incoming, vec![], 1);
    assert_eq!(health.status, "supheli");
    assert!(health.warnings.len() >= 2);
}

#[test]
fn reversal_atlas_and_finality_detection() {
    let text = "Bilirkişi raporu çelişkili olup eksik inceleme ile karar verilmesi ve faiz başlangıcı hatası \
                nedeniyle HMK 362 kapsamında kesin olarak karar verildi.";
    let reasons = extract_reversal_reasons(text);
    let codes: Vec<&str> = reasons.iter().map(|r| r.code.as_str()).collect();
    assert!(codes.contains(&"eksik_inceleme"));
    assert!(codes.contains(&"bilirkisi_hatasi"));
    assert!(codes.contains(&"hesap_faiz"));
    assert!(reasons.iter().all(|r| !r.quote.is_empty()));

    let juris = assess_jurisdiction_and_finality(
        text,
        Some("İstanbul Bölge Adliye Mahkemesi 36. Hukuk Dairesi"),
        &DecisionSource::Bam,
    );
    assert_eq!(juris.court_track, "adli");
    assert_eq!(juris.finality_status, "kesin");
}

#[test]
fn time_travel_maps_old_statutes_and_rent_cap() {
    let d_old = NaiveDate::from_ymd_opt(2011, 5, 10).unwrap();
    let advice = analyze_time_travel("TBK 49 HMK kira tazminat", d_old);
    assert!(advice.extra_query_terms.contains(&"818 BK".to_string()));
    assert!(advice.extra_query_terms.contains(&"BK 41".to_string()));
    assert!(advice.extra_query_terms.contains(&"1086 HUMK".to_string()));
    assert!(advice.extra_query_terms.contains(&"6570".to_string()));

    let d_cap = NaiveDate::from_ymd_opt(2023, 3, 1).unwrap();
    let rent = analyze_time_travel("TBK 344 kira uyarlama", d_cap);
    assert!(rent.warnings.iter().any(|w| w.contains("%25")));

    let kidem = analyze_time_travel("kıdem tazminatı 4857", d_cap);
    assert!(kidem.warnings.iter().any(|w| w.contains("1475 s. İşK m. 14")));
}

#[test]
fn aym_refs_and_https_link() {
    let text = "AYM 2020/1234 bireysel başvuru kararı ve norm denetimi AYM 2021/55 incelenmiştir.";
    let refs = extract_aym_references(text);
    assert_eq!(refs.len(), 2);
    assert!(refs.iter().all(|r| r.search_url.starts_with("https://")));
    assert!(build_aym_search_url("adil yargılanma").starts_with("https://kararlarbilgibankasi.anayasa.gov.tr/"));
}

#[test]
fn sqlite_citation_graph_newer_high_court_and_alerts_crud() {
    let db = MetadataDb::connect_memory().expect("mem db");
    db.upsert_cached_document(&CachedDocumentInput {
        doc_key: "bedesten:999".to_string(),
        source: DecisionSource::Yargitay,
        external_id: Some("999".to_string()),
        canonical_key: Some("hukuk genel kurulu|2024/1|2024/2".to_string()),
        daire: Some("Hukuk Genel Kurulu".to_string()),
        esas_no: Some("2024/1".to_string()),
        karar_no: Some("2024/2".to_string()),
        karar_tarihi: NaiveDate::from_ymd_opt(2024, 5, 1),
        authority_tier: "genel_kurul".to_string(),
        outcome_tag: "bozma".to_string(),
        outcome_label: "Bozma".to_string(),
        outcome_quote: Some("BOZULMASINA".to_string()),
        has_dissent: false,
        statutes: vec!["TBK 138".to_string()],
        full_text: "TBK 138 kapsamında HGK kararı.".to_string(),
    })
    .expect("upsert");

    let newer = db
        .count_newer_high_court_on_statutes(
            &["TBK 138".to_string()],
            NaiveDate::from_ymd_opt(2022, 1, 1),
            "bedesten:100",
        )
        .expect("count newer");
    assert_eq!(newer, 1);

    let edges = extract_internal_citations("bedesten:100", "HGK 2024/1 kararına atıf.");
    db.upsert_decision_citations("bedesten:100", &edges).expect("upsert edges");
    assert_eq!(db.get_outgoing_citations("bedesten:100").unwrap().len(), 1);
    assert_eq!(db.get_incoming_citations("hukuk genel kurulu|2024/1|").unwrap().len(), 1);

    let alert_id = db
        .create_precedent_alert(&PrecedentAlertInput {
            case_folder_id: None,
            title: "Kira Uyarlama".to_string(),
            query_text: "TBK 138 kira uyarlama".to_string(),
            daire: None,
        })
        .expect("create alert");
    assert_eq!(db.list_precedent_alerts().unwrap().len(), 1);
    db.update_precedent_alert_check(alert_id, 42, &["10".to_string(), "11".to_string()], 2)
        .expect("update check");
    let updated = db.get_precedent_alert(alert_id).unwrap().unwrap();
    assert_eq!(updated.unread_count, 2);
    assert_eq!(updated.last_total, 42);
    assert!(db.delete_precedent_alert(alert_id).unwrap());
    assert!(db.list_precedent_alerts().unwrap().is_empty());
}
