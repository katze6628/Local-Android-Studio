//! Local AI providers. No cloud API is required or contacted by default.
//!
//! * `ollama`   — Ollama's native API (http://127.0.0.1:11434). Models can be downloaded and removed here.
//! * `lmstudio` — LM Studio's OpenAI-compatible server (http://127.0.0.1:1234/v1). LM Studio itself is
//!                proprietary; we only talk to its HTTP API and ship none of its code.
//! * `openai`   — any OpenAI-compatible local server, e.g. llama.cpp's `llama-server` (MIT) or vLLM (Apache-2.0).
pub mod ollama;
pub mod openai;
pub mod catalog;

use crate::config::Settings;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

impl Message {
    pub fn system(c: impl Into<String>) -> Self { Message { role: "system".into(), content: c.into() } }
    pub fn user(c: impl Into<String>) -> Self { Message { role: "user".into(), content: c.into() } }
    pub fn assistant(c: impl Into<String>) -> Self { Message { role: "assistant".into(), content: c.into() } }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelInfo {
    pub name: String,
    pub size: u64,
    pub family: String,
    pub parameters: String,
    pub quantization: String,
    pub context_length: u64,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProviderStatus {
    pub id: String,
    pub name: String,
    pub url: String,
    pub reachable: bool,
    pub version: String,
    pub models: Vec<ModelInfo>,
    pub error: String,
}

#[derive(Clone)]
pub struct Ai {
    pub provider: String,
    pub url: String,
    pub key: String,
    pub model: String,
    pub temperature: f32,
    pub ctx: u32,
    pub timeout: std::time::Duration,
    pub cancel: Arc<AtomicBool>,
    /// Statistics of the last answer, when the provider reports them (Ollama: real token counts).
    pub stats: Arc<std::sync::Mutex<Option<GenStats>>>,
}

#[derive(Debug, Clone, Copy, Serialize, Default)]
pub struct GenStats {
    pub output_tokens: u64,
    pub prompt_tokens: u64,
    pub generation_ms: u64,
    pub total_ms: u64,
    /// true when the token count is reported by the server; false when estimated from characters
    pub exact: bool,
}

impl GenStats {
    pub fn tokens_per_second(&self) -> f64 {
        if self.generation_ms == 0 { 0.0 } else { self.output_tokens as f64 / (self.generation_ms as f64 / 1000.0) }
    }
}

pub type TokenFn<'a> = &'a (dyn Fn(&str) + Send + Sync);

impl Ai {
    pub fn from_settings(s: &Settings, cancel: Arc<AtomicBool>) -> AppResult<Ai> {
        if s.model.trim().is_empty() {
            return Err(AppError::msg("No AI model is selected. Open 'AI Models' and choose a locally installed model."));
        }
        Ok(Ai {
            provider: s.provider.clone(),
            url: provider_url(s, &s.provider),
            key: s.openai_key.clone(),
            model: s.model.clone(),
            temperature: s.temperature,
            ctx: s.context_size,
            timeout: std::time::Duration::from_secs(s.request_timeout_secs.max(30)),
            cancel,
            stats: Default::default(),
        })
    }

    /// The model for one stage: "analysis" (analysis + specification + planning), "code" (screens) or "fix" (repairs).
    pub fn for_role(s: &Settings, role: &str, cancel: Arc<AtomicBool>) -> AppResult<Ai> {
        let mut ai = Ai::from_settings(s, cancel)?;
        let m = match role { "analysis" => &s.model_analysis, "code" => &s.model_code, "fix" => &s.model_fix, _ => &s.model };
        if !m.trim().is_empty() { ai.model = m.trim().to_string(); }
        Ok(ai)
    }

    pub fn last_stats(&self) -> Option<GenStats> { *self.stats.lock().unwrap() }

    pub fn cancelled(&self) -> bool { self.cancel.load(Ordering::Relaxed) }

    /// One chat completion, streamed through `on_token`. `json` asks the model for a JSON object.
    pub async fn chat(&self, messages: &[Message], json: bool, on_token: Option<TokenFn<'_>>) -> AppResult<String> {
        if self.cancelled() {
            return Err(AppError::msg("Cancelled"));
        }
        match self.provider.as_str() {
            "ollama" => ollama::chat(self, messages, json, on_token).await,
            _ => openai::chat(self, messages, json, on_token).await,
        }
    }
}

pub fn provider_url(s: &Settings, provider: &str) -> String {
    match provider {
        "ollama" => s.ollama_url.clone(),
        "lmstudio" => s.lmstudio_url.clone(),
        _ => s.openai_url.clone(),
    }
}

pub fn client(timeout: std::time::Duration) -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(timeout)
        .connect_timeout(std::time::Duration::from_secs(5))
        .no_proxy() // local servers only: never route through a proxy
        .build()
        .expect("http client")
}

/// Probe all three providers.
pub async fn detect(s: &Settings) -> Vec<ProviderStatus> {
    let (a, b, c) = tokio::join!(
        ollama::status(&s.ollama_url),
        openai::status("lmstudio", "LM Studio", &s.lmstudio_url, &s.openai_key),
        openai::status("openai", "OpenAI-compatible (llama.cpp, vLLM, …)", &s.openai_url, &s.openai_key),
    );
    vec![a, b, c]
}

/// Extract the first JSON object from a model answer (models like to add prose or ``` fences).
pub fn extract_json(text: &str) -> Option<serde_json::Value> {
    let t = strip_think(text);
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(t.trim()) {
        return Some(v);
    }
    let start = t.find('{')?;
    let bytes = t.as_bytes();
    let (mut depth, mut in_str, mut esc) = (0i32, false, false);
    for i in start..bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if esc { esc = false } else if c == '\\' { esc = true } else if c == '"' { in_str = false }
            continue;
        }
        match c {
            '"' => in_str = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return serde_json::from_str(&t[start..=i]).ok();
                }
            }
            _ => {}
        }
    }
    None
}

/// Remove <think>…</think> reasoning blocks some local models emit.
/// Remove the reasoning of thinking models: `<think>…</think>` blocks, reasoning before a lone `</think>` (the
/// chat template opened the block), and an unclosed `<think>` at the end (the answer was cut off while thinking).
pub fn strip_think(text: &str) -> String {
    let re = regex::Regex::new(r"(?s)<think>.*?</think>").unwrap();
    let mut t = re.replace_all(text, "").to_string();
    if let Some(i) = t.rfind("</think>") { t = t[i + "</think>".len()..].to_string(); }
    if let Some(i) = t.find("<think>") { t.truncate(i); }
    t
}

/// Extract a code block. Prefers ```kotlin fences; falls back to the whole answer.
pub fn extract_code(text: &str, lang: &str) -> String {
    let t = strip_think(text);
    let re = regex::Regex::new(r"(?s)```([a-zA-Z0-9_+-]*)\s*\n(.*?)```").unwrap();
    let blocks: Vec<(String, String)> = re.captures_iter(&t).map(|c| (c[1].to_lowercase(), c[2].to_string())).collect();
    if let Some((_, b)) = blocks.iter().find(|(l, _)| l == lang || (lang == "kotlin" && l == "kt")) {
        return b.trim().to_string() + "\n";
    }
    if let Some((_, b)) = blocks.iter().max_by_key(|(_, b)| b.len()) {
        return b.trim().to_string() + "\n";
    }
    // Unclosed fence at the end (answer was cut off) or no fence at all.
    let t = t.trim();
    let t = t.strip_prefix("```kotlin").or_else(|| t.strip_prefix("```")).unwrap_or(t);
    t.trim_end_matches("```").trim().to_string() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_extraction() {
        let v = extract_json("Sure! ```json\n{\"a\": {\"b\": \"}\"}}\n``` done").unwrap();
        assert_eq!(v["a"]["b"], "}");
        assert!(extract_json("<think>{x}</think>{\"ok\":1}").unwrap()["ok"] == 1);
    }
    #[test]
    fn code_extraction() {
        assert_eq!(extract_code("text\n```kotlin\nfun a() {}\n```\nmore", "kotlin"), "fun a() {}\n");
        assert_eq!(extract_code("```kotlin\nfun a() {}", "kotlin"), "fun a() {}\n");
        // thinking models: reasoning (with code-like snippets) must never be taken as the answer
        assert_eq!(extract_code("<think>maybe ```kotlin\nfun wrong() {}\n```</think>\n```kotlin\nfun right() {}\n```", "kotlin"), "fun right() {}\n");
        assert_eq!(extract_code("I should write ```kotlin\nfun wrong() {}\n``` hmm</think>\n```kotlin\nfun right() {}\n```", "kotlin"), "fun right() {}\n");
        assert_eq!(strip_think("answer <think>cut off reasoning"), "answer ");
    }
}
