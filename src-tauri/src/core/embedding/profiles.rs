use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddingArchitecture {
    Bert,
    ModernBert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmbeddingProfile {
    #[default]
    MultilingualE5Small,
    MursitBaseTr,
    MiniLmLegacy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingProfileInfo {
    pub id: String,
    pub label: String,
    pub dim: usize,
    pub max_tokens: usize,
    pub approx_mb: usize,
}

impl EmbeddingProfile {
    pub fn id(self) -> &'static str {
        match self {
            EmbeddingProfile::MultilingualE5Small => "multilingual-e5-small",
            EmbeddingProfile::MursitBaseTr => "mursit-base-tr",
            EmbeddingProfile::MiniLmLegacy => "all-minilm-l6-v2",
        }
    }

    pub fn repo(self) -> &'static str {
        match self {
            EmbeddingProfile::MultilingualE5Small => "intfloat/multilingual-e5-small",
            EmbeddingProfile::MursitBaseTr => "newmindai/Mursit-Base-TR-Retrieval",
            EmbeddingProfile::MiniLmLegacy => "sentence-transformers/all-MiniLM-L6-v2",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            EmbeddingProfile::MultilingualE5Small => {
                "Çok Dilli E5 Küçük (Önerilen · 384 boyut · ~470 MB)"
            }
            EmbeddingProfile::MursitBaseTr => {
                "Türkçe Pro · Mursit ModernBERT (768 boyut · ~600 MB)"
            }
            EmbeddingProfile::MiniLmLegacy => "Hafif · MiniLM (384 boyut · ~90 MB)",
        }
    }

    pub fn dim(self) -> usize {
        match self {
            EmbeddingProfile::MultilingualE5Small => 384,
            EmbeddingProfile::MursitBaseTr => 768,
            EmbeddingProfile::MiniLmLegacy => 384,
        }
    }

    pub fn max_tokens(self) -> usize {
        match self {
            EmbeddingProfile::MultilingualE5Small => 512,
            EmbeddingProfile::MursitBaseTr => 512,
            EmbeddingProfile::MiniLmLegacy => 256,
        }
    }

    pub fn chunk_tokens(self) -> usize {
        match self {
            EmbeddingProfile::MultilingualE5Small => 400,
            EmbeddingProfile::MursitBaseTr => 420,
            EmbeddingProfile::MiniLmLegacy => 220,
        }
    }

    pub fn approx_mb(self) -> usize {
        match self {
            EmbeddingProfile::MultilingualE5Small => 470,
            EmbeddingProfile::MursitBaseTr => 600,
            EmbeddingProfile::MiniLmLegacy => 90,
        }
    }

    pub fn query_prefix(self) -> &'static str {
        match self {
            EmbeddingProfile::MultilingualE5Small => "query: ",
            _ => "",
        }
    }

    pub fn passage_prefix(self) -> &'static str {
        match self {
            EmbeddingProfile::MultilingualE5Small => "passage: ",
            _ => "",
        }
    }

    pub fn architecture(self) -> EmbeddingArchitecture {
        match self {
            EmbeddingProfile::MursitBaseTr => EmbeddingArchitecture::ModernBert,
            _ => EmbeddingArchitecture::Bert,
        }
    }

    pub fn from_id(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            Some("mursit-base-tr") => EmbeddingProfile::MursitBaseTr,
            Some("all-minilm-l6-v2") => EmbeddingProfile::MiniLmLegacy,
            _ => EmbeddingProfile::MultilingualE5Small,
        }
    }

    pub fn parse_strict(raw: &str) -> Option<Self> {
        match raw.trim() {
            "multilingual-e5-small" => Some(EmbeddingProfile::MultilingualE5Small),
            "mursit-base-tr" => Some(EmbeddingProfile::MursitBaseTr),
            "all-minilm-l6-v2" => Some(EmbeddingProfile::MiniLmLegacy),
            _ => None,
        }
    }

    pub fn all_profiles() -> Vec<EmbeddingProfileInfo> {
        [
            EmbeddingProfile::MultilingualE5Small,
            EmbeddingProfile::MursitBaseTr,
            EmbeddingProfile::MiniLmLegacy,
        ]
        .into_iter()
        .map(|p| EmbeddingProfileInfo {
            id: p.id().to_string(),
            label: p.label().to_string(),
            dim: p.dim(),
            max_tokens: p.max_tokens(),
            approx_mb: p.approx_mb(),
        })
        .collect()
    }
}
