use crate::error::{Error, Result};
use crate::hardware::HardwareInfo;
use crate::paths::AppPaths;
use crate::store;

pub const MOCK_EMBED_MODEL_ID: &str = "mock-embed";
pub const EMBED_DIM: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EmbeddingRecommendation {
    pub id: String,
    pub repo: String,
    pub reason: String,
}

pub trait Embedder {
    fn model_id(&self) -> &str;
    fn embed(&self, text: &str) -> Result<Vec<f32>>;

    fn embed_query(&self, text: &str) -> Result<Vec<f32>> {
        self.embed(text)
    }

    fn embed_passage(&self, text: &str) -> Result<Vec<f32>> {
        self.embed(text)
    }

    fn embed_passages(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        texts.iter().map(|text| self.embed_passage(text)).collect()
    }
}

pub struct HashEmbedder {
    pub model_id: String,
}

impl Embedder for HashEmbedder {
    fn model_id(&self) -> &str {
        &self.model_id
    }

    fn embed(&self, text: &str) -> Result<Vec<f32>> {
        Ok(hash_embed(text, EMBED_DIM))
    }
}

pub fn hash_embed(text: &str, dim: usize) -> Vec<f32> {
    let mut vector = vec![0.0f32; dim.max(1)];
    for token in text.split(|ch: char| !ch.is_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        let mut hash = 2166136261u32;
        for byte in token.to_lowercase().as_bytes() {
            hash ^= u32::from(*byte);
            hash = hash.wrapping_mul(16777619);
        }
        let index = (hash as usize) % vector.len();
        vector[index] += 1.0;
    }
    let norm = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    if norm > 0.0 {
        for value in &mut vector {
            *value /= norm;
        }
    }
    vector
}

pub fn recommend_embedding_models(hardware: &HardwareInfo) -> Vec<EmbeddingRecommendation> {
    let mut models = vec![EmbeddingRecommendation {
        id: "multilingual-e5-small".into(),
        repo: "intfloat/multilingual-e5-small".into(),
        reason: "Small multilingual model that covers English and Portuguese.".into(),
    }];
    if hardware.ram_bytes >= 8 * 1024 * 1024 * 1024 {
        models.push(EmbeddingRecommendation {
            id: "bge-small-en".into(),
            repo: "BAAI/bge-small-en-v1.5".into(),
            reason: "Small English embedding model for machines with more memory.".into(),
        });
    }
    models
}

pub fn embedder_for(model_id: Option<&str>, mock: bool) -> Result<HashEmbedder> {
    let id = model_id
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(if mock { MOCK_EMBED_MODEL_ID } else { "" });
    if id.is_empty() {
        return Err(Error::msg("embedding model is missing"));
    }
    Ok(HashEmbedder {
        model_id: id.to_string(),
    })
}

pub fn ensure_embedding_model(paths: &AppPaths, model_id: &str) -> Result<Option<String>> {
    match store::embedding_model(paths)? {
        Some(current) if current != model_id => Ok(Some(format!(
            "Changing the embedding model from {current} to {model_id} invalidates the index. Rebuild the index to search with the new model."
        ))),
        Some(_) => Ok(None),
        None => {
            store::set_embedding_model(paths, model_id)?;
            Ok(None)
        }
    }
}

pub fn reindex(
    paths: &AppPaths,
    embedder: &dyn Embedder,
    texts: &[(String, String, String)],
) -> Result<usize> {
    store::clear_embeddings(paths)?;
    store::set_embedding_model(paths, embedder.model_id())?;
    let mut count = 0;
    for (kind, id, text) in texts {
        let vector = embedder.embed_passage(text)?;
        store::put_embedding(paths, kind, id, embedder.model_id(), &vector)?;
        count += 1;
    }
    Ok(count)
}

pub fn index_text(
    paths: &AppPaths,
    embedder: &dyn Embedder,
    kind: &str,
    id: &str,
    text: &str,
) -> Result<()> {
    let vector = embedder.embed_passage(text)?;
    store::put_embedding(paths, kind, id, embedder.model_id(), &vector)
}

pub fn vector_search(
    paths: &AppPaths,
    embedder: &dyn Embedder,
    kind: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<String>> {
    let vector = embedder.embed_query(query)?;
    Ok(
        store::nearest_embeddings(paths, kind, embedder.model_id(), &vector, limit)?
            .into_iter()
            .map(|(id, _)| id)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::{GpuInfo, HardwareInfo};
    use tempfile::tempdir;

    fn hardware(ram: u64) -> HardwareInfo {
        HardwareInfo {
            os: "linux".into(),
            arch: "x86_64".into(),
            cpu_brand: "cpu".into(),
            cpu_cores: 4,
            ram_bytes: ram,
            apple_silicon: false,
            gpu: Some(GpuInfo {
                name: "gpu".into(),
                metal: false,
                cores: None,
                id: "0".into(),
                memory_bytes: None,
            }),
            gpus: Vec::new(),
        }
    }

    #[test]
    fn hashes_recommends_and_reindexes() {
        let left = hash_embed("harbor lantern", 8);
        let right = hash_embed("harbor lantern", 8);
        assert_eq!(left, right);
        assert_eq!(hash_embed("", 4).len(), 4);
        let recs = recommend_embedding_models(&hardware(16 * 1024 * 1024 * 1024));
        assert!(recs.len() >= 2);
        assert_eq!(recommend_embedding_models(&hardware(1024)).len(), 1);
        let embedder = embedder_for(None, true).unwrap();
        assert_eq!(embedder.model_id(), MOCK_EMBED_MODEL_ID);
        assert!(embedder_for(None, false).is_err());
        let custom = embedder_for(Some("intfloat/multilingual-e5-small"), false).unwrap();
        assert_eq!(custom.embed("porto").unwrap().len(), EMBED_DIM);
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        assert!(ensure_embedding_model(&paths, MOCK_EMBED_MODEL_ID)
            .unwrap()
            .is_none());
        let warning = ensure_embedding_model(&paths, "other-embed").unwrap();
        assert!(warning.unwrap().contains("invalidates"));
        index_text(&paths, &embedder, "memory", "mem-1", "harbor lantern").unwrap();
        let hits = vector_search(&paths, &embedder, "memory", "harbor lantern", 3).unwrap();
        assert_eq!(hits, vec!["mem-1".to_string()]);
        let count = reindex(
            &paths,
            &embedder,
            &[("memory".into(), "mem-2".into(), "quiet boat".into())],
        )
        .unwrap();
        assert_eq!(count, 1);
        assert!(ensure_embedding_model(&paths, MOCK_EMBED_MODEL_ID)
            .unwrap()
            .is_none());
    }
}
