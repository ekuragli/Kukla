use kukla_lib::core::encryption::vault;
use kukla_lib::core::session::open_data_stores;
use kukla_lib::db::sqlite::cipher::{ensure_encrypted, has_plain_sqlite_header, CipherState};
use kukla_lib::db::sqlite::{CachedDocumentInput, CaseFolderInput, MetadataDb};
use kukla_lib::models::DecisionSource;

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("kukla_sqlcipher_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn seed_plain_db(path: &std::path::Path) {
    let db = MetadataDb::connect(path).expect("plain db");
    db.create_case_folder(&CaseFolderInput {
        title: "Göç Testi Dosyası".to_string(),
        client_name: "Müvekkil Çağlar".to_string(),
        court_info: String::new(),
        esas_no: "2026/77".to_string(),
        tags: String::new(),
        notes: "gizli not".to_string(),
        status: "acik".to_string(),
    })
    .expect("folder");
    db.upsert_cached_document(&CachedDocumentInput {
        doc_key: "yargitay:1".to_string(),
        source: DecisionSource::Yargitay,
        external_id: Some("1".to_string()),
        canonical_key: Some("9hd|2020/1|2021/2".to_string()),
        daire: Some("9. Hukuk Dairesi".to_string()),
        esas_no: Some("2020/1".to_string()),
        karar_no: Some("2021/2".to_string()),
        karar_tarihi: None,
        authority_tier: "daire".to_string(),
        outcome_tag: "onama".to_string(),
        outcome_label: "Onama".to_string(),
        outcome_quote: None,
        has_dissent: false,
        statutes: vec![],
        full_text: "Kıdem tazminatı hesabında esas alınacak ücret giydirilmiş ücrettir.".to_string(),
    })
    .expect("cache doc");
}

#[test]
fn plain_db_migrates_to_sqlcipher_keeping_data_and_fts() {
    let dir = temp_dir("migrate");
    let path = dir.join("kukla.db");
    let key = [7u8; 32];
    seed_plain_db(&path);
    assert!(has_plain_sqlite_header(&path));

    assert_eq!(ensure_encrypted(&path, &key).expect("migrate"), CipherState::Migrated);
    assert!(!has_plain_sqlite_header(&path), "dosya hâlâ düz SQLite");
    let raw = std::fs::read(&path).expect("read");
    assert!(!raw.windows(8).any(|w| w == "Müvekkil".as_bytes() || w == b"Kidem ta"));
    assert!(dir.join("kukla.db.pre-sqlcipher.enc").exists(), "şifreli yedek yok");

    let db = MetadataDb::connect_encrypted(&path, &key).expect("open cipher");
    assert!(db.quick_check().expect("quick_check"));
    let folders = db.list_case_folders().expect("folders");
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0].client_name, "Müvekkil Çağlar");
    let hits = db.search_fts("giydirilmiş ücret", None, None, None, 5).expect("fts");
    assert_eq!(hits.len(), 1, "FTS5 verisi göçte kayboldu");
    drop(db);

    assert!(MetadataDb::connect_encrypted(&path, &[9u8; 32]).is_err(), "yanlış anahtar açmamalı");
    assert_eq!(ensure_encrypted(&path, &key).expect("again"), CipherState::AlreadyEncrypted);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn open_data_stores_migrates_legacy_sealed_db_end_to_end() {
    let dir = temp_dir("e2e");
    let key = [3u8; 32];
    seed_plain_db(&dir.join("kukla.db"));
    // Eski biçim: düz SQLite mühürlenip kukla.db.enc olarak saklanır.
    vault::seal_data_files(&dir, &key).expect("seal legacy");
    assert!(!dir.join("kukla.db").exists());

    let (db, _vec) = open_data_stores(&dir, &key).expect("open + migrate");
    assert_eq!(db.list_case_folders().expect("folders").len(), 1);
    assert!(!has_plain_sqlite_header(&dir.join("kukla.db")), "açıkken düz SQLite kaldı");
    drop(db);

    // Yeni biçim yeniden mühürlenip açılabilmeli.
    vault::seal_data_files(&dir, &key).expect("seal new");
    let (db2, _v2) = open_data_stores(&dir, &key).expect("reopen");
    assert_eq!(db2.list_case_folders().expect("folders2").len(), 1);
    drop(db2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn crash_leftover_encrypted_db_is_preserved_over_older_enc() {
    let dir = temp_dir("crash");
    let key = [5u8; 32];
    seed_plain_db(&dir.join("kukla.db"));
    let (db, _v) = open_data_stores(&dir, &key).expect("first open");
    drop(db);
    vault::seal_data_files(&dir, &key).expect("seal old");

    // Yeni oturum: veri eklenir, uygulama mühürlemeden çöker.
    let (db, _v) = open_data_stores(&dir, &key).expect("second open");
    db.create_case_folder(&CaseFolderInput {
        title: "Çökmeden Önceki Yeni Dosya".to_string(),
        client_name: String::new(),
        court_info: String::new(),
        esas_no: String::new(),
        tags: String::new(),
        notes: String::new(),
        status: "acik".to_string(),
    })
    .expect("new folder");
    db.checkpoint().expect("checkpoint");
    drop(db);
    assert!(vault::has_unsealed_plaintext(&dir));

    let (db, _v) = open_data_stores(&dir, &key).expect("recover");
    assert_eq!(db.list_case_folders().expect("folders").len(), 2, "çökme sonrası yeni veri kayboldu");
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}
