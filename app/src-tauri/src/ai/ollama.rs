//! Ollama native API: /api/version, /api/tags, /api/show, /api/chat (NDJSON stream), /api/pull, /api/delete.
use super::{client, Ai, Message, ModelInfo, ProviderStatus, TokenFn};
use crate::error::{AppError, AppResult};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::time::Duration;

pub async fn status(url: &str) -> ProviderStatus {
    let mut st = ProviderStatus { id: "ollama".into(), name: "Ollama".into(), url: url.into(), reachable: false,
        version: String::new(), models: vec![], error: String::new() };
    let c = client(Duration::from_secs(4));
    match c.get(format!("{url}/api/version")).send().await {
        Ok(r) if r.status().is_success() => {
            st.reachable = true;
            st.version = r.json::<Value>().await.ok().and_then(|v| v["version"].as_str().map(String::from)).unwrap_or_default();
            match list(url).await {
                Ok(m) => st.models = m,
                Err(e) => st.error = e.to_string(),
            }
        }
        Ok(r) => st.error = format!("HTTP {}", r.status()),
        Err(_) => st.error = "Not running. Start it with: systemctl start ollama   (or: ollama serve)".into(),
    }
    st
}

pub async fn list(url: &str) -> AppResult<Vec<ModelInfo>> {
    let c = client(Duration::from_secs(10));
    let v: Value = c.get(format!("{url}/api/tags")).send().await?.error_for_status()?.json().await?;
    let mut out = vec![];
    for m in v["models"].as_array().cloned().unwrap_or_default() {
        let d = &m["details"];
        out.push(ModelInfo {
            name: m["name"].as_str().unwrap_or_default().to_string(),
            size: m["size"].as_u64().unwrap_or(0),
            family: d["family"].as_str().unwrap_or_default().to_string(),
            parameters: d["parameter_size"].as_str().unwrap_or_default().to_string(),
            quantization: d["quantization_level"].as_str().unwrap_or_default().to_string(),
            context_length: 0,
            capabilities: vec![],
        });
    }
    Ok(out)
}

/// Details for one model: context length and capabilities (completion, tools, vision, …).
pub async fn show(url: &str, name: &str) -> AppResult<ModelInfo> {
    let c = client(Duration::from_secs(15));
    let v: Value = c.post(format!("{url}/api/show")).json(&json!({"model": name})).send().await?.error_for_status()?.json().await?;
    let ctx = v["model_info"].as_object()
        .and_then(|o| o.iter().find(|(k, _)| k.ends_with(".context_length")).and_then(|(_, v)| v.as_u64()))
        .unwrap_or(0);
    let d = &v["details"];
    Ok(ModelInfo {
        name: name.into(), size: 0,
        family: d["family"].as_str().unwrap_or_default().into(),
        parameters: d["parameter_size"].as_str().unwrap_or_default().into(),
        quantization: d["quantization_level"].as_str().unwrap_or_default().into(),
        context_length: ctx,
        capabilities: v["capabilities"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
    })
}

/// Whether a model is a "thinking" model (Qwen3, DeepSeek-R1, gpt-oss, …), cached per server and model.
async fn thinks(url: &str, model: &str) -> bool {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, bool>>> = std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let key = format!("{url}|{model}");
    if let Some(v) = cache.lock().unwrap().get(&key) { return *v; }
    let v = match show(url, model).await {
        Ok(info) => info.capabilities.iter().any(|c| c == "thinking"),
        Err(_) => return false, // unknown: do not cache, ask again next time
    };
    cache.lock().unwrap().insert(key, v);
    v
}

pub async fn chat(ai: &Ai, messages: &[Message], json_mode: bool, on_token: Option<TokenFn<'_>>) -> AppResult<String> {
    // Thinking models spend thousands of tokens on hidden reasoning before the answer; for writing code against a
    // fixed contract that makes them slow and can leave no room for the answer. Ask Ollama to skip it.
    let thinking_model = thinks(&ai.url, &ai.model).await;
    // Qwen3 builds whose Ollama template does not support the think switch still honour "/no_think" in the prompt.
    let mut messages: Vec<Message> = messages.to_vec();
    if !thinking_model && ai.model.to_lowercase().contains("qwen3") {
        if let Some(m) = messages.iter_mut().rev().find(|m| m.role == "user") { m.content.push_str("\n/no_think"); }
    }
    let mut body = json!({
        "model": ai.model,
        "messages": messages,
        "stream": true,
        "options": {"temperature": ai.temperature, "num_ctx": ai.ctx},
        "keep_alive": "30m",
    });
    if json_mode {
        body["format"] = json!("json");
    }
    if thinking_model {
        body["think"] = json!(false);
    }
    let c = client(ai.timeout);
    let resp = c.post(format!("{}/api/chat", ai.url)).json(&body).send().await
        .map_err(|e| AppError::msg(format!("Ollama is not reachable at {}: {e}", ai.url)))?;
    if !resp.status().is_success() {
        let code = resp.status();
        let t = resp.text().await.unwrap_or_default();
        // The most common case: the model has not been downloaded yet. Make that actionable.
        if code == reqwest::StatusCode::NOT_FOUND || t.contains("not found") || t.contains("try pulling") {
            return Err(AppError::msg(format!("The model \"{}\" is not installed in Ollama. Download it first with:  ollama pull {}", ai.model, ai.model)));
        }
        return Err(AppError::msg(format!("Ollama answered HTTP {code}: {t}")));
    }
    let mut stream = resp.bytes_stream();
    let mut buf = Vec::<u8>::new();
    let mut out = String::new();
    let mut thinking_chars = 0usize;
    while let Some(chunk) = stream.next().await {
        if ai.cancelled() {
            return Err(AppError::msg("Cancelled"));
        }
        buf.extend_from_slice(&chunk?);
        while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line);
            if line.trim().is_empty() { continue; }
            let v: Value = match serde_json::from_str(line.trim()) { Ok(v) => v, Err(_) => continue };
            if let Some(e) = v["error"].as_str() {
                return Err(AppError::msg(format!("Ollama: {e}")));
            }
            if let Some(t) = v["message"]["thinking"].as_str() { thinking_chars += t.len(); }
            if let Some(t) = v["message"]["content"].as_str() {
                if !t.is_empty() {
                    out.push_str(t);
                    if let Some(cb) = on_token { cb(t); }
                }
            }
            if v["done"].as_bool() == Some(true) {
                let ns = |k: &str| v[k].as_u64().unwrap_or(0) / 1_000_000;
                *ai.stats.lock().unwrap() = Some(super::GenStats {
                    output_tokens: v["eval_count"].as_u64().unwrap_or(0), prompt_tokens: v["prompt_eval_count"].as_u64().unwrap_or(0),
                    generation_ms: ns("eval_duration"), total_ms: ns("total_duration"), exact: v["eval_count"].is_u64(),
                });
                return finish(out, thinking_chars, v["done_reason"].as_str().unwrap_or(""), &ai.ctx);
            }
        }
    }
    finish(out, thinking_chars, "", &ai.ctx)
}

/// An answer that is only reasoning (or was cut off inside it) is reported as a clear error instead of an empty
/// answer, so the user learns why and what to do.
fn finish(out: String, thinking_chars: usize, done_reason: &str, ctx: &u32) -> AppResult<String> {
    let visible = super::strip_think(&out);
    if visible.trim().is_empty() && (thinking_chars > 0 || out.contains("<think>")) {
        return Err(AppError::msg(format!(
            "The model only produced its reasoning (\"thinking\") and no answer{}. Thinking models are slow and unreliable for writing code here; use a coding model such as qwen2.5-coder, or raise the context size (now {ctx} tokens) in Settings.",
            if done_reason == "length" { ", because it ran out of room" } else { "" })));
    }
    Ok(out)
}

/// Download a model; `progress(status, completed, total)`.
pub async fn pull(url: &str, name: &str, progress: &(dyn Fn(&str, u64, u64) + Send + Sync)) -> AppResult<()> {
    let c = client(Duration::from_secs(24 * 3600));
    let resp = c.post(format!("{url}/api/pull")).json(&json!({"model": name, "stream": true})).send().await?;
    if !resp.status().is_success() {
        return Err(AppError::msg(format!("Ollama answered HTTP {}", resp.status())));
    }
    let mut stream = resp.bytes_stream();
    let mut buf = Vec::<u8>::new();
    while let Some(chunk) = stream.next().await {
        buf.extend_from_slice(&chunk?);
        while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=pos).collect();
            let Ok(v) = serde_json::from_slice::<Value>(&line) else { continue };
            if let Some(e) = v["error"].as_str() {
                return Err(AppError::msg(format!("Download failed: {e}")));
            }
            progress(v["status"].as_str().unwrap_or(""), v["completed"].as_u64().unwrap_or(0), v["total"].as_u64().unwrap_or(0));
            if v["status"].as_str() == Some("success") {
                return Ok(());
            }
        }
    }
    Ok(())
}

/// Memory used by loaded models (GET /api/ps): (name, total bytes, bytes in GPU memory).
pub async fn loaded(url: &str) -> AppResult<Vec<(String, u64, u64)>> {
    let c = client(Duration::from_secs(5));
    let v: Value = c.get(format!("{url}/api/ps")).send().await?.error_for_status()?.json().await?;
    Ok(v["models"].as_array().cloned().unwrap_or_default().iter().map(|m| (
        m["name"].as_str().unwrap_or_default().to_string(), m["size"].as_u64().unwrap_or(0), m["size_vram"].as_u64().unwrap_or(0),
    )).collect())
}

pub async fn delete(url: &str, name: &str) -> AppResult<()> {
    let c = client(Duration::from_secs(60));
    let r = c.delete(format!("{url}/api/delete")).json(&json!({"model": name})).send().await?;
    if !r.status().is_success() {
        return Err(AppError::msg(format!("Could not remove {name}: HTTP {}", r.status())));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn reasoning_only_answers_are_reported() {
        assert!(super::finish("<think>long reasoning".into(), 0, "length", &8192).unwrap_err().to_string().contains("ran out of room"));
        assert!(super::finish(String::new(), 500, "stop", &8192).is_err());
        assert_eq!(super::finish("```kotlin\nfun a() {}\n```".into(), 500, "stop", &8192).unwrap(), "```kotlin\nfun a() {}\n```");
        assert_eq!(super::finish(String::new(), 0, "stop", &8192).unwrap(), "");
    }
}
