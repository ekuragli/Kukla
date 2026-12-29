use kukla_lib::core::rag::vector_search::{InMemoryVectorSearch, VectorSearchTrait};
use kukla_lib::models::ChunkMetadata;

fn sample_metadata(id: &str, source: &str) -> ChunkMetadata {
    ChunkMetadata {
        id: id.to_string(),
        source: source.to_string(),
        esas_no: None,
        karar_no: None,
        karar_tarihi: None,
        daire: None,
        text_chunk: format!("metin {}", id),
        metadata_json: "{}".to_string(),
    }
}

#[test]
fn insert_search_and_delete_roundtrip() {
    let store = InMemoryVectorSearch::new();
    let embedding = vec![1.0, 0.0, 0.0];

    store
        .insert_chunk(
            "chunk-a",
            &embedding,
            &sample_metadata("chunk-a", "user_uploaded"),
        )
        .unwrap();

    let hits = store.search(&embedding, 5, None).unwrap();
    assert_eq!(hits.len(), 1);
    assert!((hits[0].score - 1.0).abs() < 0.001);

    let deleted = store.delete_chunk("chunk-a").unwrap();
    assert_eq!(deleted, 1);
    assert_eq!(store.count().unwrap(), 0);
}

#[test]
fn delete_by_decision_id_removes_matching_chunks() {
    let store = InMemoryVectorSearch::new();
    let embedding = vec![0.5, 0.5, 0.0];

    let mut meta = sample_metadata("c1", "user_uploaded");
    meta.metadata_json =
        kukla_lib::utils::chunk_meta::build_metadata_json(99, serde_json::json!({}));

    store.insert_chunk("c1", &embedding, &meta).unwrap();
    let removed = store.delete_chunk_by_decision_id(99).unwrap();
    assert_eq!(removed, 1);
    assert_eq!(store.count().unwrap(), 0);
}

#[test]
fn batch_insert_dedupe_lookup_and_prune_oldest_online_decisions() {
    let store = InMemoryVectorSearch::new();
    let embedding = vec![1.0, 0.0, 0.0];

    let mut batch = Vec::new();
    for decision_id in 1..=4 {
        let mut meta = sample_metadata(&format!("c_{}", decision_id), "bedesten_online");
        meta.metadata_json = kukla_lib::utils::chunk_meta::build_metadata_json(
            decision_id,
            serde_json::json!({ "document_id": format!("doc-{}", decision_id) }),
        );
        batch.push((meta.id.clone(), embedding.clone(), meta));
    }

    let mut personal = sample_metadata("personal_1", "user_uploaded");
    personal.metadata_json =
        kukla_lib::utils::chunk_meta::build_metadata_json(10, serde_json::json!({}));
    batch.push((personal.id.clone(), embedding.clone(), personal));

    let inserted = store.insert_chunks_batch(batch).unwrap();
    assert_eq!(inserted, 5);
    assert_eq!(
        store.find_decision_id_by_document_id("doc-2"),
        Some(2)
    );
    assert!(store.has_decision_id(2));

    // En fazla 2 çevrimiçi karar tutulsun: en eski 1 ve 2 silinmeli, 3, 4 ve kişisel (10) kalmalı.
    let evicted = store.prune_source_to_max_decisions("bedesten_online", 2);
    assert_eq!(evicted, vec![1, 2]);
    assert!(!store.has_decision_id(1));
    assert!(!store.has_decision_id(2));
    assert!(store.has_decision_id(3));
    assert!(store.has_decision_id(4));
    assert!(store.has_decision_id(10));
}
