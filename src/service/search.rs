use crate::config::OllamaConfig;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone)]
pub struct OllamaEmbedder {
    cfg: OllamaConfig,
    http: reqwest::Client,
}

#[derive(Serialize)]
struct EmbedRequest<'a> {
    model: &'a str,
    input: &'a str,
}

#[derive(Deserialize)]
struct EmbedResponse {
    embeddings: Option<Vec<Vec<f32>>>,
    embedding: Option<Vec<f32>>,
}

impl OllamaEmbedder {
    pub fn new(cfg: OllamaConfig) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(cfg.timeout_secs.min(30)))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { cfg, http }
    }

    pub fn model_name(&self) -> &str {
        &self.cfg.embedding_model
    }

    /// Best-effort local multilingual embedding via Ollama `/api/embed`.
    /// Returns None cleanly if Ollama is offline or the embedding model is not pulled yet.
    pub async fn embed(&self, text: &str) -> Option<Vec<f32>> {
        if !self.cfg.enabled || text.trim().is_empty() {
            return None;
        }
        let url = format!("{}/api/embed", self.cfg.base_url.trim_end_matches('/'));
        let resp = self
            .http
            .post(&url)
            .json(&EmbedRequest {
                model: &self.cfg.embedding_model,
                input: text,
            })
            .send()
            .await
            .ok()?;

        if !resp.status().is_success() {
            return None;
        }
        let parsed: EmbedResponse = resp.json().await.ok()?;
        if let Some(mut list) = parsed.embeddings {
            if !list.is_empty() && !list[0].is_empty() {
                return Some(list.remove(0));
            }
        }
        if let Some(vec) = parsed.embedding {
            if !vec.is_empty() {
                return Some(vec);
            }
        }
        None
    }
}

pub fn encode_vector(vec: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(vec.len() * 4);
    for &f in vec {
        bytes.extend_from_slice(&f.to_le_bytes());
    }
    bytes
}

pub fn decode_vector(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f32;
    let mut na = 0.0f32;
    let mut nb = 0.0f32;
    for (x, y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom == 0.0 {
        0.0
    } else {
        dot / denom
    }
}
