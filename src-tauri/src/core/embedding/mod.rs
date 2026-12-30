//! Yerel embedding — Candle üzerinde çok profilli model motoru.
//! Varsayılan: `intfloat/multilingual-e5-small` (384 boyut, `query:`/`passage:`).
//! Opsiyonel: `newmindai/Mursit-Base-TR-Retrieval` (ModernBERT, 768 boyut).

pub mod profiles;

use std::path::{Path, PathBuf};

use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::bert::{BertModel, Config as BertConfig};
use candle_transformers::models::modernbert::{Config as ModernBertConfig, ModernBert};
use tokenizers::{PaddingParams, PaddingStrategy, TruncationParams, TruncationStrategy};

pub use profiles::{EmbeddingArchitecture, EmbeddingProfile, EmbeddingProfileInfo};

/// Varsayılan model sabitleri (geriye uyumluluk).
pub const EMBEDDING_DIM: usize = 384;
pub const MODEL_NAME: &str = "multilingual-e5-small";
pub const MODEL_REPO: &str = "intfloat/multilingual-e5-small";

const BATCH_SIZE: usize = 16;
const NORM_EPSILON: f32 = 1e-12;
const MODEL_FILES: [&str; 3] = ["config.json", "tokenizer.json", "model.safetensors"];

enum Backbone {
    Bert(BertModel),
    ModernBert(ModernBert),
}

pub struct Embedder {
    profile: EmbeddingProfile,
    tokenizer: tokenizers::Tokenizer,
    model: Backbone,
    device: Device,
    dim: usize,
}

impl Embedder {
    pub fn model_dir() -> PathBuf {
        Self::model_dir_for(EmbeddingProfile::default())
    }

    pub fn model_dir_for(profile: EmbeddingProfile) -> PathBuf {
        dirs_next::cache_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("kukla")
            .join("models")
            .join(profile.id())
    }

    pub async fn download_missing() -> Result<PathBuf, String> {
        Self::download_missing_for(EmbeddingProfile::default()).await
    }

    pub async fn download_missing_for(profile: EmbeddingProfile) -> Result<PathBuf, String> {
        let dir = Self::model_dir_for(profile);
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Model dizini oluşturulamadı: {}", e))?;
        for file in MODEL_FILES {
            let dest = dir.join(file);
            if is_non_empty(&dest) {
                continue;
            }
            let url = format!("https://huggingface.co/{}/resolve/main/{}", profile.repo(), file);
            let response = reqwest::get(&url)
                .await
                .map_err(|e| format!("Model indirilemedi ({}): {}", file, e))?
                .error_for_status()
                .map_err(|e| format!("Model indirilemedi ({}): {}", file, e))?;
            let bytes = response
                .bytes()
                .await
                .map_err(|e| format!("Model indirilemedi ({}): {}", file, e))?;
            if bytes.is_empty() {
                return Err(format!("İndirilen dosya boş: {}", file));
            }
            let temp = dir.join(format!("{}.part", file));
            std::fs::write(&temp, &bytes)
                .map_err(|e| format!("Model dosyası yazılamadı ({}): {}", file, e))?;
            if dest.exists() {
                let _ = std::fs::remove_file(&dest);
            }
            std::fs::rename(&temp, &dest)
                .map_err(|e| format!("Model dosyası taşınamadı ({}): {}", file, e))?;
            tracing::info!("Embedding modeli indirildi: {}", dest.display());
        }
        Ok(dir)
    }

    pub fn files_ready() -> bool {
        Self::files_ready_for(EmbeddingProfile::default())
    }

    pub fn files_ready_for(profile: EmbeddingProfile) -> bool {
        let dir = Self::model_dir_for(profile);
        MODEL_FILES.iter().all(|f| is_non_empty(&dir.join(f)))
    }

    pub fn load(dir: &Path) -> Result<Self, String> {
        Self::load_for(dir, EmbeddingProfile::default())
    }

    pub fn load_for(dir: &Path, profile: EmbeddingProfile) -> Result<Self, String> {
        let device = Device::Cpu;
        let config_raw = std::fs::read_to_string(dir.join("config.json"))
            .map_err(|e| format!("Model yapılandırması okunamadı: {}", e))?;
        let mut tokenizer = tokenizers::Tokenizer::from_file(dir.join("tokenizer.json"))
            .map_err(|e| format!("Tokenizer açılamadı: {}", e))?;
        configure_tokenizer(&mut tokenizer, profile.max_tokens())?;

        let weights = std::fs::read(dir.join("model.safetensors"))
            .map_err(|e| format!("Model ağırlıkları okunamadı: {}", e))?;

        let (model, hidden_size) = match profile.architecture() {
            EmbeddingArchitecture::Bert => {
                let config: BertConfig = serde_json::from_str(&config_raw)
                    .map_err(|e| format!("BERT yapılandırması geçersiz: {}", e))?;
                let vb = VarBuilder::from_buffered_safetensors(weights, DType::F32, &device)
                    .map_err(|e| format!("Model ağırlıkları çözümlenemedi: {}", e))?;
                let bert = BertModel::load(vb, &config)
                    .map_err(|e| format!("BERT modeli yüklenemedi: {}", e))?;
                (Backbone::Bert(bert), config.hidden_size)
            }
            EmbeddingArchitecture::ModernBert => {
                let config: ModernBertConfig = serde_json::from_str(&config_raw)
                    .map_err(|e| format!("ModernBERT yapılandırması geçersiz: {}", e))?;
                let has_model_prefix = safetensors::SafeTensors::deserialize(&weights)
                    .map(|st| st.names().iter().any(|n| n.starts_with("model.")))
                    .unwrap_or(true);
                let mut vb = VarBuilder::from_buffered_safetensors(weights, DType::F32, &device)
                    .map_err(|e| format!("Model ağırlıkları çözümlenemedi: {}", e))?;
                if !has_model_prefix {
                    vb = vb.rename_f(|name| name.strip_prefix("model.").unwrap_or(name).to_string());
                }
                let mb = ModernBert::load(vb, &config)
                    .map_err(|e| format!("ModernBERT modeli yüklenemedi: {}", e))?;
                (Backbone::ModernBert(mb), config.hidden_size)
            }
        };

        tracing::info!(
            "Embedding modeli yüklendi: {} ({} boyut, CPU)",
            profile.id(),
            hidden_size
        );
        Ok(Self { profile, tokenizer, model, device, dim: hidden_size })
    }

    pub fn profile(&self) -> EmbeddingProfile {
        self.profile
    }

    pub fn tokenizer(&self) -> &tokenizers::Tokenizer {
        &self.tokenizer
    }

    pub fn dim(&self) -> usize {
        self.dim
    }

    pub fn embed_query(&self, query: &str) -> Result<Vec<f32>, String> {
        let prefixed = format!("{}{}", self.profile.query_prefix(), query.trim());
        self.embed_raw_batch(&[prefixed])?
            .pop()
            .ok_or_else(|| "Sorgu embedding'i üretilemedi.".to_string())
    }

    pub fn embed_passage(&self, passage: &str) -> Result<Vec<f32>, String> {
        let prefixed = format!("{}{}", self.profile.passage_prefix(), passage.trim());
        self.embed_raw_batch(&[prefixed])?
            .pop()
            .ok_or_else(|| "Parça embedding'i üretilemedi.".to_string())
    }

    pub fn embed_passages_batch(&self, passages: &[String]) -> Result<Vec<Vec<f32>>, String> {
        let prefix = self.profile.passage_prefix();
        if prefix.is_empty() {
            return self.embed_raw_batch(passages);
        }
        let prefixed: Vec<String> = passages
            .iter()
            .map(|p| format!("{prefix}{}", p.trim()))
            .collect();
        self.embed_raw_batch(&prefixed)
    }

    pub fn embed(&self, text: &str) -> Result<Vec<f32>, String> {
        self.embed_query(text)
    }

    pub fn embed_batch(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
        self.embed_passages_batch(texts)
    }

    fn embed_raw_batch(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
        let mut out = Vec::with_capacity(texts.len());
        for chunk in texts.chunks(BATCH_SIZE) {
            out.extend(self.encode_chunk(chunk)?);
        }
        Ok(out)
    }

    fn encode_chunk(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let inputs: Vec<&str> = texts.iter().map(|s| s.as_str()).collect();
        let encodings = self
            .tokenizer
            .encode_batch(inputs, true)
            .map_err(|e| format!("Metin token'lara ayrılamadı: {}", e))?;
        let batch = encodings.len();
        let seq = encodings.iter().map(|e| e.get_ids().len()).max().unwrap_or(0);
        if seq == 0 {
            return Err("Tokenize edilecek metin bulunamadı.".to_string());
        }
        let mut ids = Vec::with_capacity(batch * seq);
        let mut mask = Vec::with_capacity(batch * seq);
        let mut type_ids = Vec::with_capacity(batch * seq);
        for enc in &encodings {
            ids.extend_from_slice(enc.get_ids());
            mask.extend_from_slice(enc.get_attention_mask());
            type_ids.extend_from_slice(enc.get_type_ids());
        }
        let input_ids = Tensor::from_vec(ids, (batch, seq), &self.device)
            .map_err(|e| format!("Girdi tensörü oluşturulamadı: {}", e))?;
        let attention_mask = Tensor::from_vec(mask, (batch, seq), &self.device)
            .map_err(|e| format!("Dikkat maskesi oluşturulamadı: {}", e))?;
        let hidden = match &self.model {
            Backbone::Bert(bert) => {
                let token_type_ids = Tensor::from_vec(type_ids, (batch, seq), &self.device)
                    .map_err(|e| format!("Token tipi tensörü oluşturulamadı: {}", e))?;
                bert.forward(&input_ids, &token_type_ids, Some(&attention_mask))
                    .map_err(|e| format!("BERT çalıştırılamadı: {}", e))?
            }
            Backbone::ModernBert(mb) => mb
                .forward(&input_ids, &attention_mask)
                .map_err(|e| format!("ModernBERT çalıştırılamadı: {}", e))?,
        };
        mean_pool_l2(&hidden, &attention_mask, batch, seq, self.dim)
    }
}

fn configure_tokenizer(
    tokenizer: &mut tokenizers::Tokenizer,
    max_tokens: usize,
) -> Result<(), String> {
    tokenizer
        .with_truncation(Some(TruncationParams {
            max_length: max_tokens,
            strategy: TruncationStrategy::LongestFirst,
            stride: 0,
            direction: tokenizers::tokenizer::TruncationDirection::Right,
        }))
        .map_err(|e| format!("Tokenizer kırpma ayarlanamadı: {}", e))?;
    let (pad_id, pad_token) = match tokenizer.get_padding() {
        Some(p) => (p.pad_id, p.pad_token.clone()),
        None => {
            if let Some(id) = tokenizer.token_to_id("[PAD]") {
                (id, "[PAD]".to_string())
            } else if let Some(id) = tokenizer.token_to_id("<pad>") {
                (id, "<pad>".to_string())
            } else {
                (0, "[UNK]".to_string())
            }
        }
    };
    tokenizer.with_padding(Some(PaddingParams {
        strategy: PaddingStrategy::BatchLongest,
        direction: tokenizers::tokenizer::PaddingDirection::Right,
        pad_to_multiple_of: None,
        pad_id,
        pad_type_id: 0,
        pad_token,
    }));
    Ok(())
}

fn mean_pool_l2(
    hidden: &Tensor,
    attention_mask: &Tensor,
    batch: usize,
    seq: usize,
    hidden_size: usize,
) -> Result<Vec<Vec<f32>>, String> {
    let flat: Vec<f32> = hidden
        .flatten_all()
        .map_err(|e| format!("Model çıktısı düzleştirilemedi: {}", e))?
        .to_vec1::<f32>()
        .map_err(|e| format!("Model çıktısı okunamadı: {}", e))?;
    let mask_flat: Vec<f32> = attention_mask
        .flatten_all()
        .map_err(|e| format!("Maske düzleştirilemedi: {}", e))?
        .to_vec1::<u32>()
        .map_err(|e| format!("Maske okunamadı: {}", e))?
        .into_iter()
        .map(|v| v as f32)
        .collect();
    let mut out = Vec::with_capacity(batch);
    for row in 0..batch {
        let mut pooled = vec![0.0f32; hidden_size];
        let mut count = 0.0f32;
        for pos in 0..seq {
            let weight = mask_flat[row * seq + pos];
            if weight == 0.0 { continue; }
            count += weight;
            let offset = (row * seq + pos) * hidden_size;
            for (slot, value) in pooled.iter_mut().enumerate() {
                *value += flat[offset + slot] * weight;
            }
        }
        if count > 0.0 {
            let inv = 1.0 / count;
            for value in pooled.iter_mut() { *value *= inv; }
        }
        let norm = pooled.iter().map(|v| v * v).sum::<f32>().sqrt() + NORM_EPSILON;
        for value in pooled.iter_mut() { *value /= norm; }
        out.push(pooled);
    }
    Ok(out)
}

fn is_non_empty(path: &Path) -> bool {
    std::fs::metadata(path).map(|m| m.is_file() && m.len() > 0).unwrap_or(false)
}

#[derive(Clone)]
pub enum Snapshot {
    Idle,
    Loading,
    Ready(std::sync::Arc<Embedder>),
    Failed(String),
}

pub struct EmbeddingHandle {
    runtime: std::sync::Mutex<Snapshot>,
    active_profile: std::sync::Mutex<EmbeddingProfile>,
}

impl Default for EmbeddingHandle {
    fn default() -> Self {
        Self::new()
    }
}

impl EmbeddingHandle {
    pub fn new() -> Self {
        Self {
            runtime: std::sync::Mutex::new(Snapshot::Idle),
            active_profile: std::sync::Mutex::new(EmbeddingProfile::default()),
        }
    }

    pub fn profile(&self) -> EmbeddingProfile {
        *self.active_profile.lock().unwrap()
    }

    pub fn set_profile(&self, profile: EmbeddingProfile) {
        let mut active = self.active_profile.lock().unwrap();
        if *active != profile {
            *active = profile;
            *self.runtime.lock().unwrap() = Snapshot::Idle;
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        self.runtime.lock().unwrap().clone()
    }

    pub fn claim_loading(&self) -> bool {
        let mut guard = self.runtime.lock().unwrap();
        match *guard {
            Snapshot::Idle | Snapshot::Failed(_) => {
                *guard = Snapshot::Loading;
                true
            }
            _ => false,
        }
    }

    pub fn finish(&self, result: Result<std::sync::Arc<Embedder>, String>) {
        let mut guard = self.runtime.lock().unwrap();
        *guard = match result {
            Ok(embedder) => Snapshot::Ready(embedder),
            Err(message) => Snapshot::Failed(message),
        };
    }

    pub fn reset(&self) {
        let mut guard = self.runtime.lock().unwrap();
        if matches!(*guard, Snapshot::Failed(_)) {
            *guard = Snapshot::Idle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_dir_is_inside_cache() {
        let dir = Embedder::model_dir();
        let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        assert_eq!(name, MODEL_NAME);
        assert!(dir.ends_with(Path::new("kukla").join("models").join(MODEL_NAME)));
    }

    #[test]
    fn embedding_dim_is_384() {
        assert_eq!(EMBEDDING_DIM, 384);
    }
}
