use kukla_lib::core::litigation::contradictions::{
    detect_statement_contradictions, extract_speaker_statements,
};
use kukla_lib::core::litigation::hearing_brief::{compile_hearing_brief, mask_to_initials};
use kukla_lib::core::litigation::rebuttal::{
    build_rebuttal_export_skeleton, parse_opposing_brief, ClaimResponseRow,
};
use kukla_lib::db::sqlite::{CaseFolderInput, MetadataDb};

#[test]
fn opposing_brief_parser_flags_hmk_risks_and_blocks_unanswered_export() {
    let brief = "AÇIKLAMALAR\n\
                 1- Mahkemeniz yetkisiz olup yetkisizlik itirazında bulunuyoruz.\n\
                 2- Davacı 15.05.2024 tarihinde işten ayrılmış olup fazla mesai alacağı bulunmamaktadır.\n\
                 DELİLLER\n\
                 3- Her türlü yasal delil ve sair deliller ile ispatlanacaktır.\n\
                 Yargıtay HGK 2022/410 kararına dayanılmaktadır.";
    let res = parse_opposing_brief(brief, true);
    assert!(res.claims.iter().any(|c| c.claim_type == "ilk_itiraz"));
    assert!(res.claims.iter().any(|c| c.claim_type == "delil_somutlastirma"));
    assert!(res.claims.iter().any(|c| c.warnings.iter().any(|w| w.contains("HMK m. 141"))));
    assert!(!res.citations.is_empty());

    let blocked = build_rebuttal_export_skeleton(&[ClaimResponseRow {
        index: 1,
        claim_text: "İddia".to_string(),
        stance: "yanitsiz".to_string(),
        response_note: "".to_string(),
        linked_evidence: "".to_string(),
    }]);
    assert!(blocked.is_err());

    let allowed = build_rebuttal_export_skeleton(&[ClaimResponseRow {
        index: 1,
        claim_text: "İddia".to_string(),
        stance: "inkar".to_string(),
        response_note: "Bordro ile sabittir.".to_string(),
        linked_evidence: "Ek-1".to_string(),
    }]);
    assert!(allowed.unwrap().contains("AÇIKÇA İNKÂR"));
}

#[test]
fn contradiction_detector_finds_date_amount_and_polarity_conflicts() {
    let s1 = extract_speaker_statements(
        1,
        "1_celse.udf",
        "TANIK ALI: Davacı işçinin fazla mesai ücreti 15.03.2024 tarihinde ödenmemesi üzerine ayrılmıştır ve alacak 45.000 TL tutarındadır.",
    );
    let s2 = extract_speaker_statements(
        2,
        "2_celse.udf",
        "TANIK VELI: Davacı işçinin fazla mesai ücreti 10.05.2024 tarihinde ödenmiştir ve alacak 28.000 TL tutarındadır.",
    );
    let mut all = s1;
    all.extend(s2);
    let findings = detect_statement_contradictions(&all);
    let kinds: Vec<&str> = findings.iter().map(|f| f.kind.as_str()).collect();
    assert!(kinds.contains(&"tarih_celiskisi"));
    assert!(kinds.contains(&"tutar_celiskisi"));
    assert!(kinds.contains(&"beyan_celiskisi"));
}

#[test]
fn hearing_brief_low_pii_and_sqlite_claims_roundtrip() {
    assert_eq!(mask_to_initials("Ahmet Yılmaz"), "A. Y.");
    let brief = compile_hearing_brief(
        "İşe İade Davası",
        "İstanbul 12. İş Mahkemesi",
        "2026/104",
        "Ahmet Yılmaz",
        true,
        vec!["2026-09-10 · Duruşma".into()],
        vec![],
        vec!["9. HD E.2023/1".into()],
        1,
        vec![],
    );
    assert_eq!(brief.client_display, "A. Y.");
    assert!(!brief.printable_text.contains("Ahmet Yılmaz"));
    assert_eq!(brief.courtroom_requests.len(), 6);

    let db = MetadataDb::connect_memory().unwrap();
    let fid = db
        .create_case_folder(&CaseFolderInput {
            title: "Test".into(),
            client_name: "M".into(),
            court_info: "".into(),
            esas_no: "".into(),
            tags: "".into(),
            notes: "".into(),
            status: "acik".into(),
        })
        .unwrap();
    let parsed = parse_opposing_brief("1- Davacı tarafın tüm iddialarını kabul etmiyoruz ve reddi gerekir.", false);
    db.replace_case_claims(fid, "cevap.udf", &parsed.claims).unwrap();
    let rows = db.list_case_claims(fid).unwrap();
    assert_eq!(rows.len(), 1);
    db.update_case_claim(rows[0].id, "inkar", "Yanıt", "Ek-1").unwrap();
    assert_eq!(db.list_case_claims(fid).unwrap()[0].stance, "inkar");

    db.insert_hearing_outcome(fid, "2026-09-10", true, Some("2026-11-12"), "1- Kesin süre").unwrap();
    assert_eq!(db.list_hearing_outcomes(fid).unwrap().len(), 1);
}
