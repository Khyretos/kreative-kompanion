//! CHAT-01: MCP tool servers over streamable HTTP: list their tools (cached) and call one.

use std::{collections::HashMap, sync::Mutex, time::{Duration, Instant}};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use crate::config::McpServerConfig;

const TIMEOUT: Duration = Duration::from_secs(30);
const CACHE_FOR: Duration = Duration::from_secs(300);
static TOOLS: Mutex<Option<HashMap<String, (Instant, Vec<Value>)>>> = Mutex::new(None);
/// A server that did not answer is asked again only after this (the Capabilities page polls).
const RETRY_AFTER: Duration = Duration::from_secs(60);
static DOWN: Mutex<Option<HashMap<String, (Instant, String)>>> = Mutex::new(None);
/// MCP-ADD: programs that are being asked for their tools right now.
static ASKING: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);
/// A program's tools are remembered for a day: asking starts it. A change or "Check now" asks again.
const PROGRAM_CACHE_FOR: Duration = Duration::from_secs(24 * 3600);
/// The first start of a program may download it (npx, uvx).
const PROGRAM_LIST_SECS: u64 = 180;
const PROGRAM_CALL_SECS: u64 = 110;

/// What a server is remembered by: two users may both have added a "GitHub".
fn key(s: &McpServerConfig) -> &str {
    if s.key.is_empty() { &s.name } else { &s.key }
}

/// Nothing is remembered about this server any more.
pub fn forget(key: &str) {
    TOOLS.lock().unwrap().get_or_insert_with(HashMap::new).remove(key);
    DOWN.lock().unwrap().get_or_insert_with(HashMap::new).remove(key);
}

/// The bearer token of a server, from where its settings say it is.
fn token(s: &McpServerConfig) -> Option<String> {
    let text = match (&s.token_env, &s.token_file) {
        (Some(name), _) => std::env::var(name).ok(),
        (None, Some(path)) => std::fs::read_to_string(path).ok(),
        _ => None,
    };
    text.map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// The JSON-RPC answer's "result" from a JSON body or the last `data:` event with an id.
pub fn parse_response(content_type: &str, body: &str) -> Result<Value> {
    let v: Value = if content_type.contains("text/event-stream") {
        body.lines()
            .rev()
            .filter_map(|l| l.strip_prefix("data:"))
            .filter_map(|d| serde_json::from_str::<Value>(d.trim()).ok())
            .find(|v| v.get("id").is_some())
            .context("no JSON-RPC answer")?
    } else {
        serde_json::from_str(body).context("no JSON-RPC answer")?
    };
    if let Some(err) = v.get("error") {
        bail!("{}", err["message"].as_str().map(String::from).unwrap_or_else(|| err.to_string()));
    }
    Ok(v.get("result").cloned().unwrap_or(Value::Null))
}

/// The text of a tools/call result (text items only).
pub fn tool_text(result: &Value) -> String {
    result["content"]
        .as_array()
        .map(|items| {
            items.iter()
                .filter(|i| i["type"] == "text")
                .filter_map(|i| i["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

/// BLD-01: the images of a tools/call result as (mime type, base64 data); items without either are skipped.
pub fn tool_images(result: &Value) -> Vec<(String, String)>
{
    result["content"]
        .as_array()
        .map(|items| {
            items.iter()
                .filter(|i| i.get("type").and_then(|v| v.as_str()) == Some("image"))
                .filter_map(|i| {
                    let mime = i.get("mimeType").and_then(|v| v.as_str());
                    let data = i.get("data").and_then(|v| v.as_str());
                    mime.and_then(|m| data.map(|d| (m.to_string(), d.to_string())))
                })
                .collect()
        })
        .unwrap_or_default()
}

async fn rpc(http: &reqwest::Client, s: &McpServerConfig, session: Option<&str>, method: &str, params: Value, id: Option<u64>) -> Result<(Value, Option<String>)> {
    let mut body = json!({"jsonrpc": "2.0", "method": method, "params": params});
    if let Some(id) = id {
        body["id"] = json!(id);
    }
    let mut req = http.post(&s.url)
        .header("Accept", "application/json, text/event-stream")
        .timeout(TIMEOUT)
        .json(&body);
    if let Some(token) = token(s) {
        req = req.bearer_auth(token);
    }
    if let Some(sid) = session {
        req = req.header("mcp-session-id", sid);
    }
    let resp = req.send().await.with_context(|| format!("{} did not answer", s.name))?;
    let status = resp.status();
    if !status.is_success() {
        bail!("{} answered {}", s.name, status);
    }
    let sid = resp.headers().get("mcp-session-id").and_then(|v| v.to_str().ok()).map(String::from);
    if id.is_none() {
        return Ok((Value::Null, sid));
    }
    let ctype = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let text = resp.text().await?;
    Ok((parse_response(&ctype, &text)?, sid))
}

/// initialize + notifications/initialized; the server's session id, if it uses one.
async fn session(http: &reqwest::Client, s: &McpServerConfig) -> Result<Option<String>> {
    let params = json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "kompanion", "version": env!("CARGO_PKG_VERSION")}});
    let (_, sid) = rpc(http, s, None, "initialize", params, Some(1)).await?;
    let _ = rpc(http, s, sid.as_deref(), "notifications/initialized", json!({}), None).await;
    Ok(sid)
}

pub async fn list_tools(http: &reqwest::Client, s: &McpServerConfig) -> Result<Vec<Value>> {
    let res = if let Some(p) = &s.program {
        crate::mcp_added::ask(p, "tools/list", json!({}), PROGRAM_LIST_SECS).await?
    } else {
        let sid = session(http, s).await?;
        rpc(http, s, sid.as_deref(), "tools/list", json!({}), Some(2)).await?.0
    };
    
    let tools = res.get("tools")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    
    Ok(tools)
}

/// tools/call with its text and its images.
pub async fn call_tool_full(http: &reqwest::Client, s: &McpServerConfig, name: &str, args: &Value) -> Result<(String, Vec<(String, String)>, Vec<(String, String, String)>)>
{
    let params = json!({ "name": name, "arguments": args });
    let res = if let Some(p) = &s.program {
        crate::mcp_added::ask(p, "tools/call", params, PROGRAM_CALL_SECS).await?
    } else {
        let sid = session(http, s).await?;
        rpc(http, s, sid.as_deref(), "tools/call", params, Some(3)).await?.0
    };

    if res.get("isError").and_then(|v| v.as_bool()) == Some(true) {
        bail!("{}", tool_text(&res));
    }

    Ok((tool_text(&res), tool_images(&res), crate::chat_media::tool_files(&res)))
}

/// list_tools, remembered per server for CACHE_FOR.
pub async fn tools_cached(http: &reqwest::Client, s: &McpServerConfig) -> Result<Vec<Value>> {
    if let Some((at, tools)) = TOOLS.lock().unwrap().get_or_insert_with(HashMap::new).get(key(s))
        && at.elapsed() < if s.program.is_some() { PROGRAM_CACHE_FOR } else { CACHE_FOR }
    {
        return Ok(tools.clone());
    }
    let tools = list_tools(http, s).await?;
    TOOLS.lock().unwrap().get_or_insert_with(HashMap::new).insert(key(s).to_string(), (Instant::now(), tools.clone()));
    Ok(tools)
}

/// MCP-ADD: a program's tools when they are known. Else it is asked in the background, because starting one takes a while
/// and the page must not wait for it.
fn known_or_ask(http: &reqwest::Client, s: &McpServerConfig) -> Option<Vec<Value>> {
    let known = TOOLS.lock().unwrap().get_or_insert_with(HashMap::new).get(key(s)).filter(|(at, _)| at.elapsed() < PROGRAM_CACHE_FOR).map(|(_, t)| t.clone());
    if known.is_none() && ASKING.lock().unwrap().get_or_insert_default().insert(key(s).to_string()) {
        let (http, s) = (http.clone(), s.clone());
        tokio::spawn(async move {
            if let Err(e) = tools_cached(&http, &s).await {
                DOWN.lock().unwrap().get_or_insert_with(HashMap::new).insert(key(&s).to_string(), (Instant::now(), format!("{e:#}")));
            }
            ASKING.lock().unwrap().get_or_insert_default().remove(key(&s));
        });
    }
    known
}

/// Each server for the Capabilities page: off, ok with its tools, down with the error, or (a program) still starting.
pub async fn status(http: &reqwest::Client, servers: &[McpServerConfig]) -> Vec<Value> {
    let mut out = Vec::new();
    for s in servers {
        out.push(if !s.enabled {
            json!({"id": s.key, "name": s.name, "status": "off", "description": s.description, "tools": []})
        } else {
            let down = DOWN.lock().unwrap().get_or_insert_with(HashMap::new).get(key(s)).filter(|(at, _)| at.elapsed() < RETRY_AFTER).map(|(_, e)| e.clone());
            let down_was = down.clone();
            let tools = match down {
                Some(e) => Err(anyhow::anyhow!(e)),
                None if s.program.is_some() => match known_or_ask(http, s) {
                    Some(t) => Ok(t),
                    None => {
                        out.push(json!({"id": s.key, "name": s.name, "status": "starting", "description": s.description, "tools": []}));
                        continue;
                    }
                },
                None => tools_cached(http, s).await,
            };
            if let (Err(e), None) = (&tools, &down_was) {
                DOWN.lock().unwrap().get_or_insert_with(HashMap::new).insert(key(s).to_string(), (Instant::now(), e.to_string()));
            } else if tools.is_ok() {
                DOWN.lock().unwrap().get_or_insert_with(HashMap::new).remove(key(s));
            }
            match tools {
                Ok(t) => json!({"id": s.key, "name": s.name, "status": "ok", "description": s.description,
                    "tools": t.iter().map(|x| json!({"name": x["name"], "description": x["description"]})).collect::<Vec<Value>>()}),
                Err(e) => json!({"id": s.key, "name": s.name, "status": "down", "description": s.description, "error": e.to_string(), "tools": []}),
            }
        });
    }
    out
}

#[cfg(test)]
#[path = "mcp_tests.rs"]
pub(crate) mod tests;
