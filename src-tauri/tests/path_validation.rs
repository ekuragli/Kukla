use kukla_lib::utils::path_validation::{validate_output_path, validate_pdf_path};

#[test]
fn rejects_parent_dir_traversal() {
    let err = validate_pdf_path("..\\secret.pdf").unwrap_err();
    assert!(err.contains("üst dizin"));
}

#[test]
fn rejects_empty_path() {
    let err = validate_pdf_path("").unwrap_err();
    assert!(err.contains("boş"));
}

#[test]
fn allows_folder_name_containing_windows_substring() {
    let dir = std::env::temp_dir().join(format!("kukla_windows_davasi_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let pdf_path = dir.join("karar.pdf");
    std::fs::write(&pdf_path, b"%PDF-1.4\n").unwrap();

    let res = validate_pdf_path(pdf_path.to_str().unwrap());
    let _ = std::fs::remove_dir_all(&dir);

    assert!(res.is_ok(), "klasör adında 'windows' geçen yol reddedilmemeli: {:?}", res);
}

#[test]
fn validate_output_path_rejects_traversal_and_wrong_ext() {
    assert!(validate_output_path("..\\out.pdf", "pdf").is_err());
    assert!(validate_output_path("out\0.pdf", "pdf").is_err());
    assert!(validate_output_path("out.exe", "pdf").is_err());

    let dir = std::env::temp_dir().join(format!("kukla_out_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();

    let without_ext = dir.join("rapor");
    let resolved_no_ext = validate_output_path(without_ext.to_str().unwrap(), "pdf").unwrap();
    assert_eq!(resolved_no_ext.extension().and_then(|e| e.to_str()), Some("pdf"));

    let with_ext = dir.join("rapor.pdf");
    let resolved_with_ext = validate_output_path(with_ext.to_str().unwrap(), "pdf").unwrap();
    assert_eq!(resolved_with_ext, with_ext);

    let _ = std::fs::remove_dir_all(&dir);
}