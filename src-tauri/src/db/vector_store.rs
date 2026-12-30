use anyhow::Result;
use std::path::Path;

use crate::models::ChunkMetadata;
use crate::core::rag::vector_search::{Filters, SearchHit, VectorSearchTrait, InMemoryVectorSearch};

pub enum VectorDb {
    Persistent {
        store: InMemoryVectorSearch,
        data_dir: std::path::PathBuf,
    },
    InMemory(InMemoryVectorSearch),
}

impl VectorDb {
    pub fn new_in_memory() -> Self {
        VectorDb::InMemory(InMemoryVectorSearch::new())
    }

    pub fn connect(data_dir: &Path) -> Result<Self> {
        Self::connect_for_model(
            data_dir,
            crate::core::embedding::MODEL_NAME,
            crate::core::embedding::EMBEDDING_DIM,
        )
    }

    pub fn connect_for_model(data_dir: &Path, model_id: &str, dim: usize) -> Result<Self> {
        let store_path = data_dir.join("vectors.bin");
        let store = InMemoryVectorSearch::load_for_model(&store_path, model_id, dim);
        tracing::info!(
            "Vector store loaded: {} chunks ({}, {}d) from {}",
            store.count().unwrap_or(0),
            model_id,
            dim,
            store_path.display()
        );
        Ok(VectorDb::Persistent {
            store,
            data_dir: data_dir.to_path_buf(),
        })
    }

    pub fn model_id(&self) -> String {
        match self {
            VectorDb::Persistent { store, .. } => store.model_id(),
            VectorDb::InMemory(store) => store.model_id(),
        }
    }

    pub fn ensure_model(&self, model_id: &str, dim: usize) -> bool {
        let changed = match self {
            VectorDb::Persistent { store, .. } => store.ensure_model(model_id, dim),
            VectorDb::InMemory(store) => store.ensure_model(model_id, dim),
        };
        if changed {
            if let Err(e) = self.save() {
                tracing::warn!("Vector store save failed after model switch: {}", e);
            }
        }
        changed
    }

    fn persist_if_needed(&self, result: Result<u64>) -> Result<u64> {
        if result.is_ok() {
            if let Err(e) = self.save() {
                tracing::warn!("Vector store save failed: {}", e);
            }
        }
        result
    }

    pub fn save(&self) -> Result<()> {
        match self {
            VectorDb::Persistent { store, data_dir } => {
                std::fs::create_dir_all(data_dir)?;
                let store_path = data_dir.join("vectors.bin");
                store.save(&store_path)?;
                Ok(())
            }
            VectorDb::InMemory(_) => Ok(()),
        }
    }

    pub fn search(
        &self,
        embedding: &[f32],
        top_k: u32,
        filters: Option<&Filters>,
    ) -> Result<Vec<SearchHit>> {
        match self {
            VectorDb::Persistent { store, .. } => store.search(embedding, top_k, filters),
            VectorDb::InMemory(store) => store.search(embedding, top_k, filters),
        }
    }

    pub fn insert_chunk(&self, id: &str, embedding: &[f32], metadata: &ChunkMetadata) -> Result<()> {
        let result = match self {
            VectorDb::Persistent { store, .. } => store.insert_chunk(id, embedding, metadata),
            VectorDb::InMemory(store) => store.insert_chunk(id, embedding, metadata),
        };
        if result.is_ok() {
            if let Err(e) = self.save() {
                tracing::warn!("Vector store save failed: {}", e);
            }
        }
        result
    }

    /// Birden fazla parçayı tek seferde ekler ve diske (`vectors.bin`) yalnızca 1 kez yazar.
    pub fn insert_chunks_batch(
        &self,
        items: Vec<(String, Vec<f32>, ChunkMetadata)>,
    ) -> Result<u64> {
        let result = match self {
            VectorDb::Persistent { store, .. } => store.insert_chunks_batch(items),
            VectorDb::InMemory(store) => store.insert_chunks_batch(items),
        };
        self.persist_if_needed(result)
    }

    pub fn find_decision_id_by_document_id(&self, document_id: &str) -> Option<i64> {
        match self {
            VectorDb::Persistent { store, .. } => store.find_decision_id_by_document_id(document_id),
            VectorDb::InMemory(store) => store.find_decision_id_by_document_id(document_id),
        }
    }

    pub fn has_decision_id(&self, decision_id: i64) -> bool {
        match self {
            VectorDb::Persistent { store, .. } => store.has_decision_id(decision_id),
            VectorDb::InMemory(store) => store.has_decision_id(decision_id),
        }
    }

    pub fn prune_source_to_max_decisions(
        &self,
        source_filter: &str,
        max_decisions: usize,
    ) -> Vec<i64> {
        let evicted = match self {
            VectorDb::Persistent { store, .. } => {
                store.prune_source_to_max_decisions(source_filter, max_decisions)
            }
            VectorDb::InMemory(store) => {
                store.prune_source_to_max_decisions(source_filter, max_decisions)
            }
        };
        if !evicted.is_empty() {
            if let Err(e) = self.save() {
                tracing::warn!("Vector store save failed after prune: {}", e);
            }
        }
        evicted
    }

    pub fn delete_by_source(&self, source: &str) -> Result<u64> {
        let result = match self {
            VectorDb::Persistent { store, .. } => store.delete_chunks(source),
            VectorDb::InMemory(store) => store.delete_chunks(source),
        };
        self.persist_if_needed(result)
    }

    pub fn count(&self) -> Result<u64> {
        match self {
            VectorDb::Persistent { store, .. } => store.count(),
            VectorDb::InMemory(store) => store.count(),
        }
    }

    pub fn list_chunks(&self, source_filter: &str) -> Result<Vec<crate::models::ChunkMetadata>> {
        match self {
            VectorDb::Persistent { store, .. } => store.list_chunks(source_filter),
            VectorDb::InMemory(store) => store.list_chunks(source_filter),
        }
    }

    pub fn delete_chunk(&self, chunk_id: &str) -> Result<u64> {
        let result = match self {
            VectorDb::Persistent { store, .. } => store.delete_chunk(chunk_id),
            VectorDb::InMemory(store) => store.delete_chunk(chunk_id),
        };
        self.persist_if_needed(result)
    }

    pub fn delete_chunk_by_decision_id(&self, decision_id: i64) -> Result<u64> {
        let result = match self {
            VectorDb::Persistent { store, .. } => store.delete_chunk_by_decision_id(decision_id),
            VectorDb::InMemory(store) => store.delete_chunk_by_decision_id(decision_id),
        };
        self.persist_if_needed(result)
    }
}