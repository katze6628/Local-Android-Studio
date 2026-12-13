//! OpenAI-compatible chat API, as served locally by LM Studio, llama.cpp (llama-server), vLLM, LocalAI, …
//! Only /v1/models and /v1/chat/completions (SSE stream) are used.
use super::{client, Ai, Message, ModelInfo, ProviderStatus, TokenFn};
use crate::error::{AppError, AppResult};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::time::Duration;

fn auth(rb: reqwest::RequestBuilder, key: &str) -> reqwest::RequestBuilder {
    if key.is_empty() { rb } else { rb.bearer_auth(key) }
}

pub async fn status(id: &str, name: &str, url: &str, key: &str) -> ProviderStatus {
    let mut st = ProviderStatus { id: id.into(), name: name.into(), url: url.into(), reachable: false,
        version: String::new(), models: vec![], error: String::new() };
    match list(url, key).await {
        Ok(m) => { st.reachable = true; st.models = m; }
        Err(_) => st.error = "Not running (start its local server)".into(),
    }
    st
}

pub async fn list(url: &str, key: &str) -> AppResult<Vec<ModelInfo>> {
    let c = client(Duration::from_secs(4));
    let v: Value = auth(c.get(format!("{}/models", url.trim_end_matches('/'))), key).send().await?.error_for_status()?.json().await?;
    Ok(v["data"].as_array().cloned().unwrap_or_default().iter()
        .filter_map(|m| m["id"].as_str().map(|n| ModelInfo { name: n.into(), ..Default::default() }))
        .collect())
}

pub async fn chat(ai: &Ai, messages: &[Message], json_mode: bool, on_token: Option<TokenFn<'_>>) -> AppResult<String> {
    let mut body = json!({
        "model": ai.model,
        "messages": messages,
        "stream": true,
        "temperature": ai.temperature,
    });
    if json_mode {
        body["response_format"] = json!({"type": "json_object"});
    }
    let c = client(ai.timeout);
    let url = format!("{}/chat/completions", ai.url.trim_end_matches('/'));
    let mut resp = auth(c.post(&url).json(&body), &ai.key).send().await
        .map_err(|e| AppError::msg(format!("The AI server is not reachable at {}: {e}", ai.url)))?;
    if resp.status().as_u16() == 400 && json_mode {
        // Some servers don't support response_format; retry without it.
        body.as_object_mut().unwrap().remove("response_format");
        resp = auth(c.post(&url).json(&body), &ai.key).send().await?;
    }
    if !resp.status().is_success() {
        let code = resp.status();
        let t = resp.text().await.unwrap_or_default();
        if code == reqwest::StatusCode::UNAUTHORIZED {
            return Err(AppError::msg("The AI server rejected the API key (HTTP 401). Check the key in Settings > AI."));
        }
        if code == reqwest::StatusCode::NOT_FOUND || t.contains("does not exist") || t.contains("not found") {
            return Err(AppError::msg(format!("The model \"{}\" is not available on this server. Check the model name in Settings > AI, or load it in your server (e.g. LM Studio).", ai.model)));
        }
        return Err(AppError::msg(format!("AI server answered HTTP {code}: {t}")));
    }
    let start = std::time::Instant::now();
    let mut stream = resp.bytes_stream();
    let mut buf = Vec::<u8>::new();
    let mut out = String::new();
    while let Some(chunk) = stream.next().await {
        if ai.cancelled() {
            return Err(AppError::msg("Cancelled"));
        }
        buf.extend_from_slice(&chunk?);
        while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line);
            let Some(data) = line.trim().strip_prefix("data:") else { continue };
            let data = data.trim();
            if data == "[DONE]" {
                record_estimate(ai, &out, start);
                return Ok(out);
            }
            let Ok(v) = serde_json::from_str::<Value>(data) else { continue };
            if let Some(t) = v["choices"][0]["delta"]["content"].as_str() {
                out.push_str(t);
                if let Some(cb) = on_token { cb(t); }
            }
        }
    }
    record_estimate(ai, &out, start);
    Ok(out)
}

/// OpenAI-compatible streams do not always report token counts: estimate ≈ 4 characters per token.
fn record_estimate(ai: &Ai, out: &str, start: std::time::Instant) {
    let ms = start.elapsed().as_millis() as u64;
    *ai.stats.lock().unwrap() = Some(super::GenStats { output_tokens: (out.chars().count() as u64 / 4).max(1), prompt_tokens: 0, generation_ms: ms, total_ms: ms, exact: false });
}
