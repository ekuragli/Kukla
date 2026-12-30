use chrono::NaiveDate;

use kukla_lib::core::calculators::rates::default_rates;
use kukla_lib::core::practice::conflict_check::{
    evaluate_conflict_hits, hash_tax_or_id, normalize_party_name, PartyRecord,
};
use kukla_lib::core::practice::deadline_rules::{
    calculate_procedural_deadline, DeliveryChannel, ProceduralDeadlineInput, ProcedureTrack,
};
use kukla_lib::core::practice::doc_vault::{skeletonize_document, store_encrypted_blob};
use kukla_lib::core::practice::order_parser::{
    classify_document_kind, classify_sensitivity, extract_document_header,
    extract_interim_directives,
};
use kukla_lib::core::practice::poa_parser::{check_draft_poa_requirements, parse_poa_text};
use kukla_lib::db::sqlite::{CaseFolderInput, MetadataDb};

#[test]
fn uets_fifth_day_weekend_and_holiday_rules() {
    let rates = default_rates();
    // Pazartesi 2026-06-08 ulaşma -> 5. gün Cumartesi 2026-06-13 TEBLİĞ SAYILIR (Pazartesi değil!)
    // 2 hafta sonrası 2026-06-27 (Cumartesi) -> Pazartesi 2026-06-29'a uzar.
    let res = calculate_procedural_deadline(
        &ProceduralDeadlineInput {
            trigger_date: "2026-06-08".to_string(),
            channel: DeliveryChannel::Uets,
            track: ProcedureTrack::AsliyeHukuk,
            amount: 2,
            unit: "weeks".to_string(),
        },
        &rates,
    )
    .expect("uets calc");
    assert_eq!(res.deemed_service_date, "2026-06-13");
    assert_eq!(res.raw_end_date, "2026-06-27");
    assert_eq!(res.final_date, "2026-06-29");
    assert!(res.reasons.iter().any(|r| r.contains("İdari izin")));
}

#[test]
fn judicial_recess_distinction_and_arife_warning() {
    let rates = default_rates();
    // İş Mahkemesi ve İcra: adli tatilde İŞLER (2026-08-05 -> uzamaz)
    let is_res = calculate_procedural_deadline(
        &ProceduralDeadlineInput {
            trigger_date: "2026-07-22".to_string(),
            channel: DeliveryChannel::Fiziki,
            track: ProcedureTrack::IsMahkemesi,
            amount: 2,
            unit: "weeks".to_string(),
        },
        &rates,
    )
    .unwrap();
    assert!(is_res.recess_exempt);
    assert_eq!(is_res.final_date, "2026-08-05");

    // Asliye Hukuk: 2026-08-05 -> 2026-09-07 (HMK m. 104)
    let hukuk_res = calculate_procedural_deadline(
        &ProceduralDeadlineInput {
            trigger_date: "2026-07-22".to_string(),
            channel: DeliveryChannel::Fiziki,
            track: ProcedureTrack::AsliyeHukuk,
            amount: 2,
            unit: "weeks".to_string(),
        },
        &rates,
    )
    .unwrap();
    assert_eq!(hukuk_res.final_date, "2026-09-07");

    // Ceza (tutuksuz): 2026-08-05 -> 2026-09-03 (CMK m. 331/4)
    let ceza_res = calculate_procedural_deadline(
        &ProceduralDeadlineInput {
            trigger_date: "2026-07-22".to_string(),
            channel: DeliveryChannel::Fiziki,
            track: ProcedureTrack::Ceza,
            amount: 2,
            unit: "weeks".to_string(),
        },
        &rates,
    )
    .unwrap();
    assert_eq!(ceza_res.final_date, "2026-09-03");

    // Arife (yarım gün): 2026-10-28 -> 12:00 uyarısı
    let arife_res = calculate_procedural_deadline(
        &ProceduralDeadlineInput {
            trigger_date: "2026-10-14".to_string(),
            channel: DeliveryChannel::Fiziki,
            track: ProcedureTrack::AsliyeHukuk,
            amount: 2,
            unit: "weeks".to_string(),
        },
        &rates,
    )
    .unwrap();
    assert_eq!(arife_res.final_date, "2026-10-28");
    assert!(arife_res.arife_warning.is_some());
    assert!(arife_res.arife_warning.unwrap().contains("12:00"));
}

#[test]
fn zapt_parser_extracts_peremptory_orders_and_sensitivity() {
    let text = "T.C. İSTANBUL 12. İŞ MAHKEMESİ\n\
                ESAS NO: 2026/104\n\
                DAVACI: Ahmet Yılmaz\n\
                DAVALI: Örnek Yapı A.Ş.\n\
                Duruşma Tutanağı — taraf vekillerinin yüzlerine karşı tefhim edildi.\n\
                ARA KARARLAR:\n\
                1- Davacı vekiline 1.800 TL bilirkişi ücretini yatırması için 2 haftalık kesin süre verilmesine, aksi halde bu delilden vazgeçmiş sayılacağının ihtarına.\n\
                2- Duruşmanın 15.09.2026 gününe bırakılmasına karar verildi.";
    assert_eq!(classify_document_kind(text, "zapt.udf"), "durusma_tutanagi");
    assert_eq!(classify_sensitivity("Hastane epikriz ve adli tıp raporu"), "ozel_nitelikli");

    let header = extract_document_header(text);
    assert_eq!(header.esas_no.as_deref(), Some("2026/104"));
    assert_eq!(header.parties.len(), 2);

    let dirs = extract_interim_directives(text);
    assert_eq!(dirs.len(), 2);
    assert!(dirs[0].is_peremptory);
    assert_eq!(dirs[0].actor, "davaci_vekili");
    assert_eq!(dirs[0].duration_amount, Some(2));
    assert_eq!(dirs[0].duration_unit.as_deref(), Some("weeks"));
    assert_eq!(dirs[0].required_amount_tl.as_deref(), Some("1.800 TL"));
    assert!(dirs[0].tefhim_detected);
    assert_eq!(dirs[1].hearing_date.as_deref(), Some("2026-09-15"));
}

#[test]
fn case_documents_fts_is_strictly_isolated_and_skeletonizer_scrubs_pii() {
    let db = MetadataDb::connect_memory().expect("mem db");
    let f1 = db
        .create_case_folder(&CaseFolderInput {
            title: "Dosya 1".into(),
            client_name: "A".into(),
            court_info: "".into(),
            esas_no: "".into(),
            tags: "".into(),
            notes: "".into(),
            status: "acik".into(),
        })
        .unwrap();
    let f2 = db
        .create_case_folder(&CaseFolderInput {
            title: "Dosya 2".into(),
            client_name: "B".into(),
            court_info: "".into(),
            esas_no: "".into(),
            tags: "".into(),
            notes: "".into(),
            status: "acik".into(),
        })
        .unwrap();

    db.insert_case_document(f1, "dava1.udf", "udf", "h1", "dava_dilekcesi", "genel", None, None, None, false, false, None, "Fazla mesai alacağı talebimizdir.")
        .unwrap();
    db.insert_case_document(f2, "dava2.udf", "udf", "h2", "dava_dilekcesi", "ozel_nitelikli", None, None, None, false, false, None, "Fazla mesai ve adli tıp raporu gizlidir.")
        .unwrap();

    let hits1 = db.search_case_documents_fts(f1, "fazla mesai", 10).unwrap();
    assert_eq!(hits1.len(), 1);
    assert_eq!(hits1[0].folder_id, f1);

    let dir = std::env::temp_dir().join(format!("kukla_blob_{}", uuid::Uuid::new_v4()));
    let blob_rel = store_encrypted_blob(&dir, &[9u8; 32], b"orijinal pdf", "abc123").unwrap();
    assert!(dir.join(&blob_rel).exists());
    let _ = std::fs::remove_dir_all(&dir);

    let skel = skeletonize_document("DAVACI: Ahmet Yılmaz\nTCKN: 10000000146\nToplam 125.000,00 TL alacak talep olunur.");
    assert!(!skel.skeleton_text.contains("Ahmet Yılmaz"));
    assert!(!skel.skeleton_text.contains("10000000146"));
    assert!(!skel.skeleton_text.contains("125.000,00"));
    assert!(skel.skeleton_text.contains("[TUTAR]"));
}

#[test]
fn conflict_check_and_poa_hmk74_gate() {
    let vkn_hash = hash_tax_or_id("1234567890").unwrap();
    let candidates = vec![PartyRecord {
        id: 1,
        folder_id: Some(10),
        full_name: "Yılmaz Yapı İnşaat A.Ş.".to_string(),
        normalized_name: normalize_party_name("Yılmaz Yapı İnşaat A.Ş."),
        role: "muvekkil".to_string(),
        id_hash: Some(vkn_hash.clone()),
        source_label: "2023/12 E.".to_string(),
    }];

    let report = evaluate_conflict_hits("Yilmaz Yapi Ins. San. Tic. Ltd. Sti.", None, &candidates);
    assert!(report.has_high_risk);
    assert_eq!(report.hits.len(), 1);

    let id_hit = evaluate_conflict_hits("Bambaşka Şirket", Some(&vkn_hash), &candidates);
    assert!(id_hit.has_high_risk);
    assert_eq!(id_hit.hits[0].match_reason, "TCKN / VKN tam eşleşme");

    let poa = parse_poa_text(
        "Kadıköy 1. Noterliği\nYevmiye No: 12345\n10.05.2026\nDavadan feragat, sulh olma ve ahzu kabz yetkisi verilmiştir.",
    );
    assert!(poa.flags.iter().any(|f| f.code == "feragat" && f.detected));
    assert!(poa.flags.iter().any(|f| f.code == "sulh" && f.detected));
    assert!(poa.flags.iter().any(|f| f.code == "ahzu_kabz" && f.detected));
    assert!(poa.flags.iter().any(|f| f.code == "bosanma" && !f.detected));

    let warnings = check_draft_poa_requirements("Tarafların boşanmalarına karar verilmesini talep ederiz.", &poa.flags);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("Boşanma"));
    let _ = NaiveDate::from_ymd_opt(2026, 1, 1);
}
