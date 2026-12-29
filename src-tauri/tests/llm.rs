use kukla_lib::core::rag::llm::{parse_petition_llm_response, parse_structured_llm_response};

#[test]
fn parses_structured_sections() {
    let raw = "---KISA_OZET---\nÖzet metni.\n\n---RATIO_DECIDENDI---\nGerekçe.\n\n---KAYNAK---\nEsas 2020/1";
    let parsed = parse_structured_llm_response(raw);
    assert!(parsed.summary.contains("Özet"));
    assert!(parsed.ratio_decidendi.contains("Gerekçe"));
    assert!(parsed.source_citation.contains("Esas"));
}

#[test]
fn parses_petition_sections() {
    let raw = "---DILEKCE---\nSayın Mahkemeye...\n\n---ICTIHAT_REFERANSLARI---\nYargıtay 9. HD Esas 2020/1\n\n---UYARI---\nTaslak metindir.";
    let parsed = parse_petition_llm_response(raw);
    assert!(parsed.draft.contains("Mahkemeye"));
    assert!(parsed.cited_decisions.contains("Yargıtay"));
    assert!(parsed.disclaimer.contains("Taslak"));
}

#[test]
fn parses_sections_with_turkish_dotted_uppercase_i_without_panic() {
    let structured_raw = "İSTANBUL İŞ MAHKEMESİ İTİRAZ İNCELEMESİ\n---KISA_OZET---\nİçerik özeti burada.\n\n---RATIO_DECIDENDI---\nİlgili gerekçe.\n\n---KAYNAK---\nİzmir 2024/1";
    let parsed = parse_structured_llm_response(structured_raw);
    assert_eq!(parsed.summary, "İçerik özeti burada.");
    assert_eq!(parsed.ratio_decidendi, "İlgili gerekçe.");
    assert_eq!(parsed.source_citation, "İzmir 2024/1");

    let petition_raw = "İSTANBUL İŞ MAHKEMESİ İTİRAZ İSTEMİ\n---DILEKCE---\nDilekçe metni.\n\n---ICTIHAT_REFERANSLARI---\nReferans.\n\n---UYARI---\nUyarı metni.";
    let petition = parse_petition_llm_response(petition_raw);
    assert_eq!(petition.draft, "Dilekçe metni.");
    assert_eq!(petition.cited_decisions, "Referans.");
    assert_eq!(petition.disclaimer, "Uyarı metni.");
}

#[test]
fn parses_turkish_fallback_headers_with_dotted_i() {
    let raw = "İSTANBUL İŞ MAHKEMESİ\nDİLEKÇE:\nTalep metni.\nİÇTİHAT REFERANSLARI:\nYargıtay 9. HD\nUYARI:\nTaslak uyarı.";
    let parsed = parse_petition_llm_response(raw);
    assert_eq!(parsed.draft, "Talep metni.");
    assert_eq!(parsed.cited_decisions, "Yargıtay 9. HD");
    assert_eq!(parsed.disclaimer, "Taslak uyarı.");
}