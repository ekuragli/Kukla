use std::fs;
use std::path::{Path, PathBuf};

use kukla_lib::core::encryption::backup::{
    create_encrypted_backup, extract_encrypted_backup, restore_encrypted_backup,
    write_extracted_backup,
};
use kukla_lib::utils::path_validation::{validate_input_path, validate_output_path};

struct TestDir(PathBuf);

impl TestDir {
    fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("{}_{}", prefix, uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn encrypted_backup_roundtrip_and_wrong_password_rejected() {
    let src = TestDir::new("kukla_bk_src");
    let restore = TestDir::new("kukla_bk_dst");
    let backup_path = src.path().join("test.kukla-backup");

    fs::write(src.path().join("kukla.db.enc"), b"encrypted-db-bytes").unwrap();
    fs::write(src.path().join("kukla.db"), b"must-not-be-backed-up").unwrap();
    fs::write(src.path().join("legal_rates.json"), br#"{"version":"2026"}"#).unwrap();

    let count = create_encrypted_backup(src.path(), &backup_path, "GucluParola!2026")
        .expect("create backup");
    assert_eq!(count, 2);

    let err = restore_encrypted_backup(&backup_path, restore.path(), "YanlisParola123")
        .expect_err("wrong password must fail");
    assert!(err.to_string().contains("hatalı") || err.to_string().contains("bozuk"));

    let restored = restore_encrypted_backup(&backup_path, restore.path(), "GucluParola!2026")
        .expect("restore backup");
    assert_eq!(restored, 2);
    assert!(!restore.path().join("kukla.db").exists());
    assert_eq!(
        fs::read(restore.path().join("kukla.db.enc")).unwrap(),
        b"encrypted-db-bytes"
    );
    assert_eq!(
        fs::read_to_string(restore.path().join("legal_rates.json")).unwrap(),
        r#"{"version":"2026"}"#
    );
}

#[test]
fn two_phase_extract_leaves_target_untouched_on_wrong_password() {
    let src = TestDir::new("kukla_bk_2p_src");
    let target = TestDir::new("kukla_bk_2p_dst");
    let backup_path = src.path().join("safe.kukla-backup");

    fs::write(src.path().join("kukla.db.enc"), b"new-encrypted-db").unwrap();
    fs::write(target.path().join("kukla.db"), b"active-session-db").unwrap();

    create_encrypted_backup(src.path(), &backup_path, "DogruParola!2026").unwrap();

    assert!(extract_encrypted_backup(&backup_path, "YanlisParola123").is_err());
    assert_eq!(
        fs::read(target.path().join("kukla.db")).unwrap(),
        b"active-session-db"
    );
    assert!(!target.path().join("kukla.db.enc").exists());

    let entries = extract_encrypted_backup(&backup_path, "DogruParola!2026").unwrap();
    let written = write_extracted_backup(&entries, target.path()).unwrap();
    assert_eq!(written, 1);
    assert_eq!(
        fs::read(target.path().join("kukla.db.enc")).unwrap(),
        b"new-encrypted-db"
    );
}

#[test]
fn backup_path_validation_rejects_traversal_and_wrong_extension() {
    let dir = TestDir::new("kukla_bk_val");
    let wrong_file = dir.path().join("notes.txt");
    fs::write(&wrong_file, b"hello").unwrap();

    assert!(validate_output_path("../evil.kukla-backup", "kukla-backup").is_err());
    assert!(validate_output_path(wrong_file.to_str().unwrap(), "kukla-backup").is_err());
    assert!(validate_input_path("../evil.kukla-backup", &["kukla-backup"]).is_err());
    assert!(validate_input_path(wrong_file.to_str().unwrap(), &["kukla-backup"]).is_err());
}
