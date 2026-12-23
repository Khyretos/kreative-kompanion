//! Model providers. Two adapters cover everything: OpenAI-compatible
//! (OVMS, Ollama, llama.cpp, vLLM, DeepSeek, OpenRouter...) and Anthropic.

use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use futures::{Stream, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::{ProviderConfig, ProviderKind};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String, // "system" | "user" | "assistant"
    pub content: String,
    /// CHAT-08: pictures the user attached, as data URLs (only for a model that can see them).
    #[serde(skip)]
    pub images: Vec<String>,
}

impl ChatMessage {
    pub fn text(role: &str, content: String) -> Self {
        Self { role: role.into(), content, images: Vec::new() }
    }

    /// The message as a provider wants it: plain text, or text plus pictures as content parts.
    pub fn wire(&self, anthropic: bool) -> Value {
        if self.images.is_empty() {
            return json!({"role": self.role, "content": self.content});
        }
        let mut parts: Vec<Value> = self.images.iter().filter_map(|url| {
            if !anthropic {
                return Some(json!({"type": "image_url", "image_url": {"url": url}}));
            }
            let (head, data) = url.strip_prefix("data:")?.split_once(";base64,")?;
            Some(json!({"type": "image", "source": {"type": "base64", "media_type": head, "data": data}}))
        }).collect();
        parts.push(json!({"type": "text", "text": self.content}));
        json!({"role": self.role, "content": parts})
    }
}

#[derive(Debug, Clone)]
pub enum Chunk {
    Text(String),
    Usage {
        tokens_in: Option<i64>,
        tokens_out: Option<i64>,
        /// Anthropic prompt cache: tokens written to / read from the cache (not in tokens_in).
        cache_write: Option<i64>,
        cache_read: Option<i64>,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelInfo {
    pub id: String,
}

pub fn http_client() -> reqwest::Client {
    crate::http()
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(300))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("kreative-kompanion/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("http client")
}

pub(crate) fn join(base: &str, path: &str) -> String {
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

/// Lists the models a provider offers (used for setup and the settings screen).
pub async fn list_models(http: &reqwest::Client, p: &ProviderConfig) -> Result<Vec<ModelInfo>> {
    let mut req = http.get(join(
        &p.base_url,
        match p.kind {
            ProviderKind::OpenaiCompatible => "models",
            ProviderKind::Anthropic => "v1/models",
        },
    ));
    req = authorize(req, p);
    let resp = req.timeout(Duration::from_secs(10)).send().await?;
    if !resp.status().is_success() {
        bail!("{} answered {}", p.name, resp.status());
    }
    let body: Value = resp.json().await?;
    let list = body["data"].as_array().cloned().unwrap_or_default();
    Ok(list
        .into_iter()
        .filter_map(|m| m["id"].as_str().map(|id| ModelInfo { id: id.to_string() }))
        .collect())
}

/// Some servers (OVMS among them) list models without a key but refuse chats.
/// Sends an empty chat request, which a server rejects before running any
/// model, and reports when the rejection is about the key rather than the body.
pub async fn check_chat_auth(http: &reqwest::Client, p: &ProviderConfig) -> Result<()> {
    if !matches!(p.kind, ProviderKind::OpenaiCompatible) {
        return Ok(()); // Anthropic already needs the key to list models.
    }
    if p.api_key_env.is_none() {
        // Keyless servers (Ollama): nothing to check, and no request that could
        // make the server load a model. Probes only ever list models.
        return Ok(());
    }
    let resp = authorize(http.post(join(&p.base_url, "chat/completions")), p)
        .json(&json!({ "model": "", "messages": [], "max_tokens": 1 }))
        .timeout(Duration::from_secs(10))
        .send()
        .await?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if is_auth_error(status, &text) {
        bail!(
            "{} refuses chats without a valid API key ({status}). Set api_key_env for this provider.",
            p.name
        );
    }
    Ok(())
}

fn is_auth_error(status: reqwest::StatusCode, body: &str) -> bool {
    let body = body.to_ascii_lowercase();
    status == reqwest::StatusCode::UNAUTHORIZED
        || status == reqwest::StatusCode::FORBIDDEN
        || body.contains("api-key")
        || body.contains("api key")
        || body.contains("unauthorized")
}

pub(crate) fn authorize(req: reqwest::RequestBuilder, p: &ProviderConfig) -> reqwest::RequestBuilder {
    match (p.kind.clone(), p.api_key()) {
        // Anthropic's OpenAI-compatible endpoint (api.anthropic.com/v1) answers 400 without this header.
        (ProviderKind::OpenaiCompatible, Some(key)) if p.base_url.contains("api.anthropic.com") => {
            req.bearer_auth(key).header("anthropic-version", "2023-06-01")
        }
        (ProviderKind::OpenaiCompatible, Some(key)) => req.bearer_auth(key),
        (ProviderKind::Anthropic, Some(key)) => req
            .header("x-api-key", key)
            .header("anthropic-version", "2023-06-01"),
        (ProviderKind::Anthropic, None) => req.header("anthropic-version", "2023-06-01"),
        (ProviderKind::OpenaiCompatible, None) => req,
    }
}

/// The request URL and JSON body for one streamed chat call. Anthropic gets top-level automatic
/// prompt caching (KC-01); the provider's extra_body is merged last, so it can override it.
fn request_body(p: &ProviderConfig, model: &str, messages: &[ChatMessage]) -> Result<(String, Value)> {
    let (url, mut body) = match p.kind {
        ProviderKind::OpenaiCompatible => (
            join(&p.base_url, "chat/completions"),
            json!({
                "model": model,
                "messages": messages.iter().map(|m| m.wire(false)).collect::<Vec<_>>(),
                "stream": true,
                "stream_options": { "include_usage": true },
            }),
        ),
        ProviderKind::Anthropic => {
            let system: Vec<&str> = messages
                .iter()
                .filter(|m| m.role == "system")
                .map(|m| m.content.as_str())
                .collect();
            let rest: Vec<Value> = messages.iter().filter(|m| m.role != "system").map(|m| m.wire(true)).collect();
            (
                join(&p.base_url, "v1/messages"),
                json!({
                    "model": model,
                    "max_tokens": p.max_tokens.unwrap_or(crate::llm_anthropic::DEFAULT_MAX_TOKENS),
                    "system": system.join("\n\n"),
                    "messages": rest,
                    "stream": true,
                    "cache_control": match p.ttl.as_deref() {
                        Some(ttl) => json!({ "type": "ephemeral", "ttl": ttl }),
                        None => json!({ "type": "ephemeral" }),
                    },
                }),
            )
        }
    };

    if let (Some(extra), Some(obj)) = (&p.extra_body, body.as_object_mut()) {
        for (k, v) in serde_json::to_value(extra)?
            .as_object()
            .into_iter()
            .flatten()
        {
            obj.insert(k.clone(), v.clone());
        }
    }
    Ok((url, body))
}

/// Streams a chat completion as text chunks plus a final usage chunk.
pub async fn stream_chat(
    http: &reqwest::Client,
    p: &ProviderConfig,
    model: &str,
    messages: &[ChatMessage],
) -> Result<impl Stream<Item = Result<Chunk>> + Send + 'static> {
    // GPU-02: while the A770 is with the studio, a call to Coder waits instead of failing.
    crate::gpus::role::wait_for_coder(model).await;
    let (url, body) = request_body(p, model, messages)?;
    let resp = authorize(http.post(url), p)
        .json(&body)
        .send()
        .await
        .context("model request failed")?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        bail!("{}", failure(p, status, &text, 1));
    }

    let kind = p.kind.clone();
    let mut bytes = resp.bytes_stream();
    let stream = async_stream(move |tx| async move {
        let mut buf = String::new();
        while let Some(chunk) = bytes.next().await {
            let chunk = match chunk {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(Err(anyhow!(e))).await;
                    return;
                }
            };
            buf.push_str(&String::from_utf8_lossy(&chunk));
            // Server-sent events are separated by a blank line.
            while let Some(end) = buf.find("\n\n") {
                let event: String = buf.drain(..end + 2).collect();
                for line in event.lines() {
                    let Some(data) = line.strip_prefix("data:") else {
                        continue;
                    };
                    let data = data.trim();
                    if data == "[DONE]" || data.is_empty() {
                        continue;
                    }
                    let Ok(v) = serde_json::from_str::<Value>(data) else {
                        continue;
                    };
                    for c in parse_event(&kind, &v) {
                        if tx.send(Ok(c)).await.is_err() {
                            return;
                        }
                    }
                }
            }
        }
    });
    Ok(stream)
}

fn parse_event(kind: &ProviderKind, v: &Value) -> Vec<Chunk> {
    let mut out = Vec::new();
    match kind {
        ProviderKind::OpenaiCompatible => {
            if let Some(text) = v["choices"][0]["delta"]["content"].as_str()
                && !text.is_empty()
            {
                out.push(Chunk::Text(text.to_string()));
            }
            if v["usage"].is_object() {
                out.push(Chunk::Usage {
                    tokens_in: v["usage"]["prompt_tokens"].as_i64(),
                    tokens_out: v["usage"]["completion_tokens"].as_i64(),
                    cache_write: None,
                    cache_read: None,
                });
            }
        }
        ProviderKind::Anthropic => match v["type"].as_str() {
            Some("content_block_delta") => {
                if let Some(text) = v["delta"]["text"].as_str() {
                    out.push(Chunk::Text(text.to_string()));
                }
            }
            Some("message_start") => out.push(Chunk::Usage {
                tokens_in: v["message"]["usage"]["input_tokens"].as_i64(),
                tokens_out: None,
                cache_write: v["message"]["usage"]["cache_creation_input_tokens"].as_i64(),
                cache_read: v["message"]["usage"]["cache_read_input_tokens"].as_i64(),
            }),
            Some("message_delta") => out.push(Chunk::Usage {
                tokens_in: None,
                tokens_out: v["usage"]["output_tokens"].as_i64(),
                cache_write: None,
                cache_read: None,
            }),
            _ => {}
        },
    }
    out
}

/// Small helper: run a producer task and expose its output as a Stream.
fn async_stream<T, F, Fut>(f: F) -> impl Stream<Item = T> + Send + 'static
where
    T: Send + 'static,
    F: FnOnce(tokio::sync::mpsc::Sender<T>) -> Fut,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let (tx, rx) = tokio::sync::mpsc::channel(64);
    let listens = tx.clone();
    let work = f(tx);
    // STOP-01: when nobody listens any more, what `f` holds goes at once. A model that thinks sends no text, so `f` would not notice.
    tokio::spawn(async move {
        tokio::select! {
            () = work => {}
            () = listens.closed() => {}
        }
    });
    tokio_stream::wrappers::ReceiverStream::new(rx)
}

#[cfg(test)]
mod tests {
    /// STOP-01: a model that only thinks sends no text, so the reader must see by itself that nobody listens any more.
    #[tokio::test]
    async fn the_connection_closes_when_nobody_listens() {
        use futures::StreamExt;
        struct Open(std::sync::Arc<std::sync::atomic::AtomicBool>);
        impl Drop for Open {
            fn drop(&mut self) {
                self.0.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }
        let closed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let connection = Open(closed.clone());
        let mut answer = Box::pin(super::async_stream(move |tx| async move {
            let _connection = connection;
            tx.send("one").await.unwrap();
            std::future::pending::<()>().await; // it thinks, and says nothing
        }));
        assert_eq!(answer.next().await, Some("one"));
        assert!(!closed.load(std::sync::atomic::Ordering::SeqCst), "open while somebody listens");
        drop(answer);
        for _ in 0..100 {
            if closed.load(std::sync::atomic::Ordering::SeqCst) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert!(closed.load(std::sync::atomic::Ordering::SeqCst));
        // An answer that ends by itself comes through whole.
        let whole = super::async_stream(|tx| async move {
            for n in 0..200 {
                tx.send(n).await.unwrap();
            }
        });
        assert_eq!(whole.collect::<Vec<i32>>().await.len(), 200);
    }

    #[test]
    fn spots_key_errors() {
        use reqwest::StatusCode;
        let ovms = r#"{"error":"Unauthorized request due to invalid or missing api-key"}"#;
        assert!(super::is_auth_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            ovms
        ));
        assert!(super::is_auth_error(StatusCode::UNAUTHORIZED, ""));
        assert!(!super::is_auth_error(
            StatusCode::BAD_REQUEST,
            r#"{"error":"model not found"}"#
        ));
    }

    use super::*;

    #[test]
    fn parses_openai_delta_and_usage() {
        let v: Value = serde_json::from_str(r#"{"choices":[{"delta":{"content":"Hi"}}]}"#).unwrap();
        assert!(
            matches!(&parse_event(&ProviderKind::OpenaiCompatible, &v)[..], [Chunk::Text(t)] if t == "Hi")
        );
        let v: Value = serde_json::from_str(
            r#"{"choices":[],"usage":{"prompt_tokens":5,"completion_tokens":2}}"#,
        )
        .unwrap();
        assert!(matches!(
            &parse_event(&ProviderKind::OpenaiCompatible, &v)[..],
            [Chunk::Usage {
                tokens_in: Some(5),
                tokens_out: Some(2),
                ..
            }]
        ));
    }

    fn provider(kind: ProviderKind) -> ProviderConfig {
        ProviderConfig {
            machine_id: None,
            id: "p".into(),
            name: "P".into(),
            kind,
            base_url: "http://x/v1".into(),
            local: false,
            api_key_env: None,
            api_key_file: None,
            extra_body: None,
            effort: Default::default(),
            ttl: None,
            max_tokens: None,
            context_window: None,
        }
    }

    #[test]
    fn local_servers_name_the_queue_and_the_backend() {
        let mut local = provider(ProviderKind::OpenaiCompatible);
        local.local = true;
        let too_big = reqwest::StatusCode::PAYLOAD_TOO_LARGE;
        let down = reqwest::StatusCode::SERVICE_UNAVAILABLE;
        assert_eq!(failure(&local, too_big, "{\"error\":\"Request too large for the shared GPU: over 1 MB.\"}", 1),
                   "P answered 413 (request too large for the GPU queue): Request too large for the shared GPU: over 1 MB.");
        assert_eq!(failure(&local, down, "", 3), "P answered 503 (the model backend is down) (after 3 tries)");
        let cloud = provider(ProviderKind::OpenaiCompatible);
        assert_eq!(failure(&cloud, too_big, "", 1), "P answered 413 (the request was too big)");
    }

    fn msgs() -> Vec<ChatMessage> {
        let m = |role: &str, content: &str| ChatMessage {
            role: role.into(),
            content: content.into(),
            images: vec![],
        };
        vec![m("system", "Be brief."), m("user", "Hi")]
    }

    #[test]
    fn anthropic_body_asks_for_prompt_caching_and_openai_does_not() {
        let (_, body) = request_body(&provider(ProviderKind::Anthropic), "claude", &msgs()).unwrap();
        assert_eq!(body["cache_control"], json!({"type": "ephemeral"}));
        let (_, body) = request_body(&provider(ProviderKind::OpenaiCompatible), "m", &msgs()).unwrap();
        assert!(body.get("cache_control").is_none());
    }

    #[test]
    fn anthropic_ttl_from_the_provider_and_extra_body_override() {
        let mut p = provider(ProviderKind::Anthropic);
        p.ttl = Some("1h".into());
        let (_, body) = request_body(&p, "claude", &msgs()).unwrap();
        assert_eq!(body["cache_control"], json!({"type": "ephemeral", "ttl": "1h"}));
        p.extra_body = Some(toml::from_str("cache_control = { type = \"ephemeral\" }").unwrap());
        let (_, body) = request_body(&p, "claude", &msgs()).unwrap();
        assert_eq!(body["cache_control"], json!({"type": "ephemeral"}));
    }

    #[test]
    fn parses_anthropic_cache_usage() {
        let v: Value = serde_json::from_str(
            r#"{"type":"message_start","message":{"usage":{"input_tokens":12,"cache_creation_input_tokens":100,"cache_read_input_tokens":50}}}"#,
        )
        .unwrap();
        assert!(matches!(
            &parse_event(&ProviderKind::Anthropic, &v)[..],
            [Chunk::Usage {
                tokens_in: Some(12),
                tokens_out: None,
                cache_write: Some(100),
                cache_read: Some(50)
            }]
        ));
        let v: Value = serde_json::from_str(r#"{"type":"message_delta","usage":{"output_tokens":7}}"#).unwrap();
        assert!(matches!(
            &parse_event(&ProviderKind::Anthropic, &v)[..],
            [Chunk::Usage { tokens_out: Some(7), cache_write: None, cache_read: None, .. }]
        ));
    }

    #[test]
    fn parses_anthropic_delta() {
        let v: Value = serde_json::from_str(
            r#"{"type":"content_block_delta","delta":{"type":"text_delta","text":"Yo"}}"#,
        )
        .unwrap();
        assert!(
            matches!(&parse_event(&ProviderKind::Anthropic, &v)[..], [Chunk::Text(t)] if t == "Yo")
        );
    }
}

/// One chat completion with tools (OpenAI function calling), not streamed. Returns
/// the assistant message object: `content` and/or `tool_calls`. Used by the PC
/// agent (pcagent.rs).
pub async fn chat_with_tools(
    http: &reqwest::Client,
    p: &ProviderConfig,
    model: &str,
    messages: &[Value],
    tools: &Value,
) -> Result<Value> {
    Ok(chat_with_tools_full(http, p, model, messages, tools).await?.0)
}

/// Like chat_with_tools, plus the answer's "usage" ({prompt_tokens, completion_tokens}, or null).
pub async fn chat_with_tools_full(
    http: &reqwest::Client,
    p: &ProviderConfig,
    model: &str,
    messages: &[Value],
    tools: &Value,
) -> Result<(Value, Value)> {
    chat_full(http, p, model, messages, tools, None).await
}

/// KG-02: one answer constrained by a JSON schema (response_format), for the planner.
pub async fn chat_json(http: &reqwest::Client, p: &ProviderConfig, model: &str, messages: &[Value], schema: &Value) -> Result<(Value, Value)> {
    let format = json!({ "type": "json_schema", "json_schema": { "name": "plan", "schema": schema } });
    chat_full(http, p, model, messages, &json!([]), Some(&format)).await
}

async fn chat_full(
    http: &reqwest::Client,
    p: &ProviderConfig,
    model: &str,
    messages: &[Value],
    tools: &Value,
    response_format: Option<&Value>,
) -> Result<(Value, Value)> {
    if matches!(p.kind, ProviderKind::Anthropic) {
        return crate::llm_anthropic::chat_full(http, p, model, messages, tools, response_format).await;
    }
    // GPU-02: see stream_chat.
    crate::gpus::role::wait_for_coder(model).await;
    let mut body = json!({
        "model": model,
        "messages": crate::llm_anthropic::strip_blocks(messages),
        "max_tokens": tool_max_tokens(p, response_format.is_some()),
    });
    // No tools (plans, reviews): leave the key out; some servers reject an empty list.
    if tools.as_array().is_some_and(|t| !t.is_empty()) {
        body["tools"] = tools.clone();
    }
    if let Some(f) = response_format {
        body["response_format"] = f.clone();
    }
    if let (Some(extra), Some(obj)) = (&p.extra_body, body.as_object_mut()) {
        for (k, v) in serde_json::to_value(extra)?.as_object().into_iter().flatten() {
            obj.insert(k.clone(), v.clone());
        }
    }
    let url = join(&p.base_url, "chat/completions");
    let resp = send_retrying(p, || authorize(http.post(url.clone()), p).json(&body)).await?;
    let text = resp.text().await.unwrap_or_default();
    let v: Value = serde_json::from_str(&text).context("the model's answer is not JSON")?;
    // The usage also says why the answer ended ("length": cut off at max_tokens).
    let mut usage = v["usage"].clone();
    if let Some(u) = usage.as_object_mut() {
        u.insert("finish_reason".into(), v["choices"][0]["finish_reason"].clone());
    } else {
        usage = json!({ "finish_reason": v["choices"][0]["finish_reason"] });
    }
    Ok((v["choices"][0]["message"].clone(), usage))
}

/// Output tokens for one tool step on an OpenAI-compatible server: the provider's setting, else
/// 2048 on a local server (small models, small context) and 16000 in the cloud, where a model
/// that thinks first needs room to still write an edit (2048 cut off every edit Claude wrote).
fn tool_max_tokens(p: &ProviderConfig, json_answer: bool) -> u32 {
    match (p.max_tokens, p.local, json_answer) {
        (Some(n), _, _) => n,
        (None, true, true) => 8192,
        (None, true, false) => 2048,
        (None, false, _) => 16_000,
    }
}

/// RELIABILITY: the waits before the second and third try of a call that met a busy provider or a dropped line.
#[cfg(not(test))]
const RETRY_WAITS: [u64; 2] = [2, 6];
#[cfg(test)]
const RETRY_WAITS: [u64; 2] = [0, 0];

/// Answers worth asking again: a timeout, rate limits, overload and server errors.
pub(crate) fn retryable(status: reqwest::StatusCode) -> bool {
    matches!(status.as_u16(), 408 | 429 | 500 | 502 | 503 | 504 | 529)
}

/// The wait the provider asked for (Retry-After in seconds), at most 30 s.
fn retry_after(resp: &reqwest::Response) -> Option<u64> {
    resp.headers().get(reqwest::header::RETRY_AFTER)?.to_str().ok()?.trim().parse::<u64>().ok().map(|s| s.min(30))
}

/// What an error status means, in plain words.
pub(crate) fn status_meaning(status: reqwest::StatusCode) -> &'static str {
    match status.as_u16() {
        401 | 403 => KEY_REFUSED,
        404 => "the model or the address was not found",
        408 | 504 => "it took too long",
        413 => "the request was too big",
        429 => "too many requests, or the credit ran out",
        400..=499 => "the request was refused",
        _ => "the service had a problem or was overloaded",
    }
}

/// The same for a local model server (OVMS behind ovms-queue): 413 is the queue's size guard and
/// 503 means the queue has no backend, so those say what really happened there.
fn local_status_meaning(status: reqwest::StatusCode) -> &'static str {
    match status.as_u16() {
        413 => "request too large for the GPU queue",
        502 | 503 => "the model backend is down",
        _ => status_meaning(status),
    }
}

const NO_CREDIT: &str = "the credit ran out";
const KEY_REFUSED: &str = "the API key was refused";

/// Providers say it with 400 (Anthropic), 402 (OpenRouter) or 429 (OpenAI): the account has nothing left, so asking again won't help.
fn out_of_credit(status: reqwest::StatusCode, body: &str) -> bool {
    let body = body.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| body.contains(w));
    match status.as_u16() {
        402 => true,
        400 | 403 | 429 => says(&["credit balance", "insufficient_quota", "insufficient credit", "exceeded your current quota", "specified api usage limits"]),
        _ => false,
    }
}

/// Why a model will keep refusing until the user does something, in words that follow "it can't answer:"; None for any other failure.
pub(crate) fn refused(error: &str) -> Option<&'static str> {
    if error.contains(&format!("({NO_CREDIT})")) {
        Some("its credit ran out")
    } else if error.contains(&format!("({KEY_REFUSED})")) {
        Some("its API key was refused")
    } else {
        None
    }
}

/// The link the app opens as Settings, Roles.
pub(crate) const CHOOSE_MODEL: &str = "[Choose another model](#settings=roles)";

/// An error for the person who reads it: when the model refuses, first what is wrong and what to do, then the provider's own words.
/// `role`: the one that has this model ("worker"); `then`: what to do after that ("ask again").
pub(crate) fn for_people(name: &str, role: &str, error: &str, then: &str) -> String {
    match refused(error) {
        Some(why) => format!("**{name} can't answer: {why}.** {} for the {role} role, then {then}.\n\n{error}", CHOOSE_MODEL),
        None => error.to_string(),
    }
}

/// A failed answer as one readable line: who, the status and what it means, the provider's own reason.
pub(crate) fn failure(p: &ProviderConfig, status: reqwest::StatusCode, body: &str, tries: usize) -> String {
    let after = if tries > 1 { format!(" (after {tries} tries)") } else { String::new() };
    let reason = readable_error(body);
    let reason = if reason.is_empty() { String::new() } else { format!(": {reason}") };
    let meaning = if p.local {
        local_status_meaning(status)
    } else if out_of_credit(status, body) {
        NO_CREDIT
    } else {
        status_meaning(status)
    };
    format!("{} answered {} ({meaning}){after}{reason}", p.name, status.as_u16())
}

/// Sends a request built by `req`, and again after a short wait (up to three tries in all) when the
/// line drops or the provider is busy. A success, or the last failure as a readable error.
pub(crate) async fn send_retrying(p: &ProviderConfig, req: impl Fn() -> reqwest::RequestBuilder) -> Result<reqwest::Response> {
    let mut tries = 0;
    loop {
        tries += 1;
        let last = tries > RETRY_WAITS.len();
        let wait = match req().send().await {
            Ok(r) if r.status().is_success() => return Ok(r),
            Ok(r) if !last && retryable(r.status()) => retry_after(&r).unwrap_or(RETRY_WAITS[tries - 1]),
            Ok(r) => {
                let status = r.status();
                let text = r.text().await.unwrap_or_default();
                bail!("{}", failure(p, status, &text, tries));
            }
            Err(e) if !last && (e.is_connect() || e.is_timeout()) => RETRY_WAITS[tries - 1],
            Err(e) => {
                let after = if tries > 1 { format!(" after {tries} tries") } else { String::new() };
                bail!("{} could not be reached{after}: {}", p.name, if e.is_timeout() { "no answer in time".to_string() } else { e.without_url().to_string() });
            }
        };
        tracing::info!(provider = %p.name, wait, "the provider is busy or the line dropped; trying again");
        tokio::time::sleep(Duration::from_secs(wait)).await;
    }
}

/// A short, readable reason from an error body: never raw HTML, never more than 200 characters.
/// "Out of GPU memory" only when OVMS says so (CL_OUT_OF_RESOURCES); any other OVMS failure keeps
/// OVMS's own words, without the Mediapipe/Calculator wrapping. Before, every LLMExecutor error
/// read as "busy or out of GPU memory", which sent people looking for memory problems that were
/// really a size-guard refusal or a bad request.
pub fn readable_error(body: &str) -> String {
    let lower = body.to_lowercase();
    if lower.contains("<html") || lower.contains("<!doctype") {
        return "an error page instead of an answer".into();
    }
    if lower.contains("cl_out_of_resources") {
        return "the GPU ran out of memory (OVMS: CL_OUT_OF_RESOURCES)".into();
    }
    let text = json_error_text(body).unwrap_or_else(|| body.to_string());
    let text = ovms_reason(&text).unwrap_or(text);
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    flat.chars().take(200).collect()
}

/// The message of a JSON error body: {"error": "..."} or {"error": {"message": "..."}}. Numbers next to
/// the message stay, as "(n_ctx: 4096)": context detection learns the window from them (llama.cpp).
fn json_error_text(body: &str) -> Option<String> {
    let v: Value = serde_json::from_str(body.trim()).ok()?;
    let e = &v["error"];
    let message = e.as_str().or_else(|| e["message"].as_str()).or_else(|| v["message"].as_str())?;
    let numbers: Vec<String> = e.as_object().into_iter().flatten()
        .filter(|(k, n)| n.is_number() && k.as_str() != "code")
        .map(|(k, n)| format!("{k}: {n}"))
        .collect();
    Some(if numbers.is_empty() { message.to_string() } else { format!("{message} ({})", numbers.join(", ")) })
}

/// OVMS wraps its reason as "Mediapipe execution failed. MP status - X: CalculatorGraph::Run() failed:
/// Calculator::Process() for node "LLMExecutor" failed: <reason>": keep "OVMS: <reason>".
fn ovms_reason(text: &str) -> Option<String> {
    if !text.contains("Mediapipe") && !text.contains("LLMExecutor") {
        return None;
    }
    let reason = text.rsplit("failed:").next()?.trim();
    Some(if reason.is_empty() { "OVMS failed without a reason".into() } else { format!("OVMS: {reason}") })
}

#[cfg(test)]
mod readable_tests {
    use super::readable_error;

    #[test]
    fn hides_html_and_gpu_noise() {
        assert_eq!(readable_error("<html><body><h1>504 Gateway Time-out</h1></body></html>"), "an error page instead of an answer");
        assert_eq!(readable_error("bad\n  key"), "bad key");
    }

    #[test]
    fn out_of_gpu_memory_only_when_ovms_says_so() {
        let oom = "{\"error\":\"Mediapipe execution failed. MP status - INVALID_ARGUMENT: CalculatorGraph::Run() failed: \\nCalculator::Process() for node \\\"LLMExecutor\\\" failed: Exception from src/inference/src/cpp/infer_request.cpp:224:\\n[GPU] CL_OUT_OF_RESOURCES exception.\"}";
        assert_eq!(readable_error(oom), "the GPU ran out of memory (OVMS: CL_OUT_OF_RESOURCES)");
        let other = "{\"error\":\"Mediapipe execution failed. MP status - INVALID_ARGUMENT: CalculatorGraph::Run() failed: Calculator::Process() for node \\\"LLMExecutor\\\" failed: Prompt is longer than the cache size\"}";
        assert_eq!(readable_error(other), "OVMS: Prompt is longer than the cache size");
        assert!(!readable_error(other).contains("memory"));
    }

    #[test]
    fn keeps_the_servers_own_words() {
        assert_eq!(readable_error("{\"error\":\"Request too large for the shared GPU: over 1 MB. Split it into smaller requests.\"}"),
                   "Request too large for the shared GPU: over 1 MB. Split it into smaller requests.");
        assert_eq!(readable_error("{\"error\":{\"message\":\"model not found\",\"type\":\"x\"}}"), "model not found");
        assert_eq!(readable_error(&"x".repeat(500)).len(), 200);
    }
}

#[cfg(test)]
mod retry_tests {
    use super::*;
    use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

    /// A model server that answers `fail` with `status` first, then a plain answer; counts its calls.
    async fn flaky(status: u16, fail: usize, calls: Arc<AtomicUsize>) -> ProviderConfig {
        use axum::{Router, routing::post};
        let app = Router::new().route("/v1/chat/completions", post(move || async move {
            let n = calls.fetch_add(1, Ordering::SeqCst);
            if n < fail {
                return (axum::http::StatusCode::from_u16(status).unwrap(), [("retry-after", "0")], r#"{"error":{"message":"busy, try later"}}"#.to_string());
            }
            (axum::http::StatusCode::OK, [("retry-after", "0")], json!({ "choices": [{ "message": { "role": "assistant", "content": "done" }, "finish_reason": "stop" }] }).to_string())
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        toml::from_str(&format!("id = \"f\"\nname = \"Fake\"\nkind = \"openai-compatible\"\nbase_url = \"http://{addr}/v1\"\nlocal = true\n")).unwrap()
    }

    async fn ask(p: &ProviderConfig) -> Result<(Value, Value)> {
        chat_with_tools_full(&http_client(), p, "m", &[json!({ "role": "user", "content": "hi" })], &json!([])).await
    }

    #[tokio::test]
    async fn a_busy_provider_is_asked_again_and_the_step_goes_on() {
        let calls = Arc::new(AtomicUsize::new(0));
        let p = flaky(503, 2, calls.clone()).await;
        let (msg, _) = ask(&p).await.unwrap();
        assert_eq!(msg["content"], "done");
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn three_tries_at_most_then_a_readable_error() {
        let calls = Arc::new(AtomicUsize::new(0));
        let p = flaky(429, 9, calls.clone()).await;
        let e = ask(&p).await.unwrap_err().to_string();
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        assert_eq!(e, "Fake answered 429 (too many requests, or the credit ran out) (after 3 tries): busy, try later");
    }

    #[tokio::test]
    async fn a_refused_key_is_not_asked_again() {
        let calls = Arc::new(AtomicUsize::new(0));
        let p = flaky(401, 9, calls.clone()).await;
        let e = ask(&p).await.unwrap_err().to_string();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(e.starts_with("Fake answered 401 (the API key was refused): "), "{e}");
    }

    #[test]
    fn a_model_that_refuses_says_what_is_wrong_and_what_to_do() {
        let p: ProviderConfig = toml::from_str("id = \"c\"\nname = \"Claude\"\nkind = \"anthropic\"\nbase_url = \"https://api.example.com\"\n").unwrap();
        let said = |code: u16, body: &str| failure(&p, reqwest::StatusCode::from_u16(code).unwrap(), body, 1);
        let empty = r#"{"type":"error","error":{"type":"invalid_request_error","message":"Your credit balance is too low to access the Anthropic API."}}"#;
        let e = said(400, empty);
        assert_eq!(e, "Claude answered 400 (the credit ran out): Your credit balance is too low to access the Anthropic API.");
        assert_eq!(for_people("Claude", "worker", &e, "ask again"), format!("**Claude can't answer: its credit ran out.** [Choose another model](#settings=roles) for the worker role, then ask again.\n\n{e}"));
        assert_eq!(refused(&said(402, "")), Some("its credit ran out"));
        assert_eq!(refused(&said(429, r#"{"error":{"message":"You exceeded your current quota","code":"insufficient_quota"}}"#)), Some("its credit ran out"));
        assert_eq!(refused(&said(401, r#"{"error":{"message":"invalid x-api-key"}}"#)), Some("its API key was refused"));
        // Busy, or a mistake in the question: another model is not the answer.
        for e in [said(429, "slow down"), said(400, "max_tokens is too big"), said(529, "overloaded")] {
            assert_eq!(refused(&e), None, "{e}");
            assert_eq!(for_people("Claude", "worker", &e, "ask again"), e);
        }
    }

    #[tokio::test]
    async fn a_provider_that_is_down_says_so() {
        // A port nothing listens on: refused at once, three times.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let p: ProviderConfig = toml::from_str(&format!("id = \"f\"\nname = \"Fake\"\nkind = \"openai-compatible\"\nbase_url = \"http://{addr}/v1\"\nlocal = true\n")).unwrap();
        let e = ask(&p).await.unwrap_err().to_string();
        assert!(e.starts_with("Fake could not be reached after 3 tries: "), "{e}");
    }
}
