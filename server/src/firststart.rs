//! SOLO-01: the first start. Looks for model servers on this computer (Ollama, LM Studio and others at their usual ports)
//! and lets the first user pick one model, which then fills every role. Only fixed addresses are asked, never one from the page.

use std::time::Duration;

use axum::{Extension, Json, extract::State, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    AppState,
    auth::User,
    config::{ProviderConfig, ProviderKind},
    error::{ApiError, ApiResult},
};

/// Id, name and usual port. All speak the OpenAI way under /v1.
const KNOWN: &[(&str, &str, u16)] =
    &[("ollama", "Ollama", 11434), ("lm-studio", "LM Studio", 1234), ("llama-cpp", "llama.cpp", 8080), ("vllm", "vLLM", 8000), ("jan", "Jan", 1337)];
/// This computer, seen from inside a container and from outside one.
const HOSTS: &[&str] = &["host.docker.internal", "127.0.0.1"];
const WAIT: Duration = Duration::from_secs(4);

fn candidate(id: &str, name: &str, host: &str, port: u16) -> ProviderConfig {
    ProviderConfig {
        id: id.to_string(),
        name: format!("{name} on this PC"),
        kind: ProviderKind::OpenaiCompatible,
        base_url: format!("http://{host}:{port}/v1"),
        local: true,
        api_key_env: None,
        api_key_file: None,
        extra_body: None,
        effort: Default::default(),
        ttl: None,
        max_tokens: None,
        context_window: None,
        machine_id: None,
    }
}

/// What to ask: the local providers there are, then the usual places not among them.
fn places(have: &[ProviderConfig]) -> Vec<(ProviderConfig, bool)> {
    let mut list: Vec<(ProviderConfig, bool)> = have.iter().filter(|p| p.local).map(|p| (p.clone(), true)).collect();
    for (id, name, port) in KNOWN {
        let all: Vec<ProviderConfig> = HOSTS.iter().map(|h| candidate(id, name, h, *port)).collect();
        if !all.iter().any(|c| have.iter().any(|p| p.base_url.trim_end_matches('/') == c.base_url)) {
            list.extend(all.into_iter().map(|c| (c, false)));
        }
    }
    list
}

/// Models that only make vectors or speech can't fill a role.
fn talks(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    !["embed", "rerank", "whisper", "bge-", "all-minilm", "tts"].iter().any(|w| m.contains(w))
}

struct Found {
    provider: ProviderConfig,
    /// It is a provider of this server already.
    known: bool,
    models: Vec<String>,
}

async fn look(s: &AppState) -> Vec<Found> {
    let asked = places(&s.providers()).into_iter().map(|(provider, known)| async move {
        let models = tokio::time::timeout(WAIT, crate::llm::list_models(&s.http, &provider)).await.ok()?.ok()?;
        let models: Vec<String> = models.into_iter().map(|m| m.id).filter(|m| talks(m)).collect();
        Some(Found { provider, known, models })
    });
    let found = futures::future::join_all(asked).await.into_iter().flatten().collect();
    let taken = s.providers().into_iter().map(|p| p.id).collect();
    each_once(found, taken)
}

/// One entry per server, each with an id of its own. The providers of this server come first and stay as they are.
fn each_once(all: Vec<Found>, mut taken: Vec<String>) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    for mut f in all {
        if !f.known {
            // Both names of this computer can answer, or a provider here has it under yet another name for this computer.
            if found.iter().any(|x| if x.known { here(&x.provider).is_some_and(|p| here(&f.provider) == Some(p)) } else { x.provider.name == f.provider.name }) {
                continue;
            }
            f.provider.id = free_id(&f.provider.id, &taken);
            taken.push(f.provider.id.clone());
        }
        found.push(f);
    }
    found
}

/// GET /api/first-start: the model servers that answer now.
pub async fn get(State(s): State<AppState>, Extension(u): Extension<User>) -> ApiResult<Json<Value>> {
    crate::admin::require_admin(&s, &u).await?;
    let servers: Vec<Value> = look(&s).await.iter().map(|f| json!({ "id": f.provider.id, "name": f.provider.name, "models": f.models })).collect();
    Ok(Json(json!({ "servers": servers })))
}

#[derive(Deserialize)]
pub struct Pick {
    /// Neither: "Skip for now".
    server: Option<String>,
    model: Option<String>,
}

/// POST /api/first-start: uses this model for every role, or skips.
pub async fn pick(State(s): State<AppState>, Extension(u): Extension<User>, Json(b): Json<Pick>) -> ApiResult<StatusCode> {
    crate::admin::require_admin(&s, &u).await?;
    if let (Some(server), Some(model)) = (&b.server, &b.model) {
        let found = look(&s).await.into_iter().find(|f| &f.provider.id == server && f.models.contains(model));
        let Some(f) = found else { return Err(ApiError::BadRequest("That model does not answer any more. Look again.".into())) };
        use_it(&s, &u.id, &f, model).await?;
    }
    sqlx::query("UPDATE users SET first_start = 0 WHERE id = ?").bind(&u.id).execute(&s.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The port, when the address is this computer.
fn here(p: &ProviderConfig) -> Option<u16> {
    let u = reqwest::Url::parse(&p.base_url).ok()?;
    ["localhost", "127.0.0.1", "[::1]", "host.docker.internal"].contains(&u.host_str()?).then(|| u.port_or_known_default()).flatten()
}

fn free_id(id: &str, taken: &[String]) -> String {
    if !taken.iter().any(|t| t == id) {
        return id.to_string();
    }
    (2..).map(|n| format!("{id}-{n}")).find(|x| !taken.contains(x)).unwrap_or_else(|| id.to_string())
}

async fn use_it(s: &AppState, user_id: &str, f: &Found, model: &str) -> ApiResult<()> {
    if !f.known {
        crate::providers_admin::save(s, &f.provider, true).await?;
    }
    let mut tx = s.db.begin().await?;
    for role in ["orchestrator", "worker", "reviewer", "overseer"] {
        sqlx::query(
            "INSERT INTO user_roles (user_id, role, provider_id, model_id, effort) VALUES (?, ?, ?, ?, 'auto')
             ON CONFLICT(user_id, role) DO UPDATE SET provider_id = excluded.provider_id, model_id = excluded.model_id",
        )
        .bind(user_id)
        .bind(role)
        .bind(&f.provider.id)
        .bind(model)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
#[path = "firststart_tests.rs"]
mod tests;
