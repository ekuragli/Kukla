use kukla_lib::core::anonymizer::{anonymize_text, deanonymize_text, is_valid_tckn};

#[test]
fn validates_tckn_checksum() {
    assert!(is_valid_tckn("10000000146"));
    assert!(!is_valid_tckn("10000000147"));
    assert!(!is_valid_tckn("00000000146"));
    assert!(!is_valid_tckn("12345"));
}

#[test]
fn masks_kvkk_entities_deterministically_and_supports_deanonymize() {
    let input = "Davacı Ahmet Yılmaz (TCKN: 10000000146), tel +90 532 123 45 67, \
                 e-posta ahmet@ornek.com.tr, IBAN TR33 0006 1005 1978 6457 8413 26, \
                 araç 34 ABC 1234. Tekrar Ahmet Yılmaz ve 10000000146.";
    let res = anonymize_text(input, &["Ahmet Yılmaz".to_string()]);

    assert_eq!(res.counts.custom, 1);
    assert_eq!(res.counts.tckn, 1);
    assert_eq!(res.counts.phone, 1);
    assert_eq!(res.counts.email, 1);
    assert_eq!(res.counts.iban, 1);
    assert_eq!(res.counts.plate, 1);
    assert_eq!(res.counts.total, 6);

    assert!(res.masked_text.contains("[TARAF-1]"));
    assert!(res.masked_text.contains("[TCKN-1]"));
    assert!(res.masked_text.contains("[TEL-1]"));
    assert!(res.masked_text.contains("[EPOSTA-1]"));
    assert!(res.masked_text.contains("[IBAN-1]"));
    assert!(res.masked_text.contains("[PLAKA-1]"));
    assert!(!res.masked_text.contains("Ahmet Yılmaz"));
    assert!(!res.masked_text.contains("10000000146"));

    // Aynı kişi tekrar geçtiğinde aynı yer tutucu kullanılmalı.
    assert_eq!(res.masked_text.matches("[TARAF-1]").count(), 2);
    assert_eq!(res.masked_text.matches("[TCKN-1]").count(), 2);

    let restored = deanonymize_text(
        "[TARAF-1] ve [TCKN-1]",
        &[
            ("[TARAF-1]".to_string(), "Ahmet Yılmaz".to_string()),
            ("[TCKN-1]".to_string(), "10000000146".to_string()),
        ],
    );
    assert_eq!(restored, "Ahmet Yılmaz ve 10000000146");
}

#[test]
fn masks_emails_and_plates_across_newlines_tabs_and_brackets() {
    let input = "E-posta:\t<ali@ornek.com>\r\nİkinci:\nmehmet@test.com.tr\nAraç: (34 ABC 1234)\tve\n06 XYZ 99";
    let res = anonymize_text(input, &[]);

    assert_eq!(res.counts.email, 2);
    assert_eq!(res.counts.plate, 2);
    assert!(res.masked_text.contains("\t<[EPOSTA-1]>\r\n"));
    assert!(res.masked_text.contains("\n[EPOSTA-2]\n"));
    assert!(res.masked_text.contains("([PLAKA-1])\tve\n[PLAKA-2]"));
    assert!(!res.masked_text.contains("ali@ornek.com"));
    assert!(!res.masked_text.contains("mehmet@test.com.tr"));
    assert!(!res.masked_text.contains("34 ABC 1234"));
    assert!(!res.masked_text.contains("06 XYZ 99"));
}
