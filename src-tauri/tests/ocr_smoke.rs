use std::path::Path;

use kukla_lib::core::ocr::{ocr_available_languages, ocr_image_file, ocr_pdf_file};

#[test]
fn ocr_reports_languages_and_handles_missing_files_gracefully() {
    let langs = ocr_available_languages();
    // Dil paketi sistemden sisteme değişir; çökmeden liste dönmesi yeterlidir.
    let _ = langs.len();

    let missing = Path::new("C:/nonexistent_kukla_ocr_test_file.png");
    assert!(ocr_image_file(missing).is_err());

    let missing_pdf = Path::new("C:/nonexistent_kukla_ocr_test_file.pdf");
    assert!(ocr_pdf_file(missing_pdf, 5).is_err());
}
