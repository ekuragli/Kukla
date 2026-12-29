use kukla_lib::core::rag::citation_format::{evaluate_hmk_checklist, format_standard_citation};

#[test]
fn formats_standard_turkish_court_citation() {
    let cite = format_standard_citation(
        "Yargitay",
        "9. Hukuk Dairesi",
        "2024/123",
        "2024/456",
        "12.05.2024",
    );
    assert_eq!(
        cite,
        "Yargıtay 9. Hukuk Dairesi, E. 2024/123, K. 2024/456, T. 12.05.2024"
    );
}

#[test]
fn evaluates_hmk_119_and_129_checklists_and_placeholders() {
    let draft = "İSTANBUL 12. İŞ MAHKEMESİNE\n\
                 DAVACI: [DOLDURULACAK]\n\
                 DAVALI: ABC Ltd.\n\
                 KONU: İşe iade talebi.\n\
                 AÇIKLAMALAR: Olay özeti.\n\
                 DELİLLER: Belge, tanık.\n\
                 HUKUKİ NEDENLER: 4857 sayılı İşK.\n\
                 SONUÇ VE İSTEM: Davanın kabulüne.\n\
                 Davacı Vekili Av. [DOLDURULACAK]";

    let hmk119 = evaluate_hmk_checklist(draft, "dava");
    assert_eq!(hmk119.statute, "HMK m. 119");
    assert_eq!(hmk119.placeholder_count, 2);
    assert!(hmk119.items.iter().all(|i| i.present));

    let hmk129 = evaluate_hmk_checklist(draft, "cevap");
    assert_eq!(hmk129.statute, "HMK m. 129");
    assert!(hmk129.items.iter().any(|i| i.key == "ilk_itirazlar"));
}
