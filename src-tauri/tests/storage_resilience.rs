use std::fs;
use std::time::Duration;

use kukla_lib::core::encryption::vault;
use kukla_lib::core::rag::vector_search::{InMemoryVectorSearch, VectorSearchTrait};
use kukla_lib::db::sqlite::MetadataDb;
use kukla_lib::models::ChunkMetadata;

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("kukla_test_{}_{}", name, uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn sample_meta(id: &str) -> ChunkMetadata {
    ChunkMetadata {
        id: id.to_string(),
        source: "bedesten_online".to_string(),
        esas_no: Some("2023/10".to_string()),
        karar_no: Some("2024/20".to_string()),
        karar_tarihi: None,
        daire: Some("9. Hukuk Dairesi".to_string()),
        text_chunk: "Kıdem tazminatı ve fazla mesai alacağı".to_string(),
        metadata_json: "{\"decision_id\":1}".to_string(),
    }
}

#[test]
fn kklv2_roundtrip_and_same_dim_model_mismatch_reset() {
    let dir = temp_dir("kklv2");
    let path = dir.join("vectors.bin");

    let store = InMemoryVectorSearch::new_for_model("multilingual-e5-small", 384);
    store
        .insert_chunk("c1", &vec![0.1f32; 384], &sample_meta("c1"))
        .expect("insert");
    store.save(&path).expect("save v2");

    // Aynı model + aynı boyut -> yüklenir
    let reloaded = InMemoryVectorSearch::load_for_model(&path, "multilingual-e5-small", 384);
    assert_eq!(reloaded.count().unwrap(), 1);
    assert_eq!(reloaded.model_id(), "multilingual-e5-small");

    // Aynı boyut (384) ama FARKLI model -> sessizce karışmaz, sıfırlanır!
    let mismatched = InMemoryVectorSearch::load_for_model(&path, "all-minilm-l6-v2", 384);
    assert_eq!(mismatched.count().unwrap(), 0);
    assert_eq!(mismatched.model_id(), "all-minilm-l6-v2");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn legacy_v1_vectors_file_resets_cleanly() {
    let dir = temp_dir("v1reset");
    let path = dir.join("vectors.bin");

    let legacy: Vec<(String, Vec<f32>, ChunkMetadata)> =
        vec![("old".to_string(), vec![0.2f32; 384], sample_meta("old"))];
    let raw = bincode::serialize(&legacy).expect("serialize legacy");
    fs::write(&path, raw).expect("write legacy");

    let loaded = InMemoryVectorSearch::load_for_model(&path, "multilingual-e5-small", 384);
    assert_eq!(loaded.count().unwrap(), 0);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn crash_recovery_preserves_newer_valid_sqlite_over_older_enc() {
    let dir = temp_dir("crash");
    let key = [7u8; 32];
    let db_path = dir.join("kukla.db");

    // 1. İlk veritabanı + şifreli mühür
    let db = MetadataDb::connect(&db_path).expect("open db");
    db.insert_search_history(None, "eski sorgu", 1).expect("insert old");
    db.checkpoint().expect("checkpoint");
    assert!(db.quick_check().expect("quick_check"));
    drop(db);
    vault::seal_data_files(&dir, &key).expect("seal old");

    // 2. Mühürden sonra oluşturulmuş daha yeni ve geçerli düz DB (çökme senaryosu)
    std::thread::sleep(Duration::from_millis(50));
    let newer_db = MetadataDb::connect(&db_path).expect("open newer db");
    newer_db.insert_search_history(None, "yeni kurtarilan sorgu", 3).expect("insert new");
    newer_db.checkpoint().expect("checkpoint new");
    drop(newer_db);

    // 3. unlock_data_files yeni geçerli düz DB'yi eski .enc ile ezmemeli!
    vault::unlock_data_files(&dir, &key).expect("unlock");
    let reopened = MetadataDb::connect(&db_path).expect("reopen");
    let hist = reopened.get_search_history(10).expect("history");
    assert!(hist.iter().any(|h| h.query_text == "yeni kurtarilan sorgu"));
    assert!(dir.join("kukla.db.pre-recovery.enc").exists());

    let _ = fs::remove_dir_all(&dir);
}
