//! VISION-01: whether a model can see pictures, from the best source there is. In this order: set by an admin (manual) >
//! found by asking the model (a test picture, once) > a guess from the model's name. A guess from the name alone was
//! wrong for a model behind an alias: OVMS "Coder" is a Qwen3.5 with a vision encoder, but its name says "coder", so the
//! model was sent "[Attached picture: ... You cannot see pictures]" and no picture, and said it could not see. A wrong
//! "no" is worse than a slow first answer, so a model on a local server is asked once (it costs a moment of the GPU,
//! nothing else). A cloud model is not asked (that costs credits): it goes by its name or by the admin's word.

use std::{sync::OnceLock, time::Duration};
use axum::{Extension, Json, extract::State};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Mutex;
use crate::{AppState, auth::User, chat_attach::sees_pictures, config::ProviderConfig, error::{ApiError, ApiResult}, llm};

/// A solid red and a solid green 64 x 64 PNG: big enough for a vision encoder, a few bytes each.
const RED_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAIAAAAlC+aJAAAAS0lEQVR42u3PQQkAAAgAsetfWiP4FgYrsKZeS0BAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEDgsqnc8OJg6Ln3AAAAAElFTkSuQmCC";
const GREEN_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAIAAAAlC+aJAAAATElEQVR42u3PQQkAAAgAseufwqhG8C0MVmA1/SYgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgcFlT0gCXrcLQywAAAABJRU5ErkJggg==";
/// How long one test picture may take (a model that has to be loaded onto the card first is slow).
const WAIT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Manual,
    Detected,
    Guess,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Manual => "manual",
            Source::Detected => "detected",
            Source::Guess => "guess",
        }
    }
}

/// What is stored about one model.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub manual: Option<bool>,
    pub detected: Option<bool>,
    /// What the model answered to the test picture (or why it was refused), to show in Settings.
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vision {
    pub sees: bool,
    pub source: Source,
}

/// The decision, from what is stored and the name (no network).
pub fn decide(row: &Row, model: &str) -> Vision {
    if let Some(sees) = row.manual {
        return Vision { sees, source: Source::Manual };
    }
    if let Some(sees) = row.detected {
        return Vision { sees, source: Source::Detected };
    }
    Vision { sees: sees_pictures(model), source: Source::Guess }
}

async fn row(db: &sqlx::SqlitePool, provider_id: &str, model: &str) -> Row {
    let r: Option<(Option<i64>, Option<i64>, Option<String>)> =
        sqlx::query_as("SELECT manual, detected, detail FROM model_vision WHERE provider_id = ? AND model_id = ?")
            .bind(provider_id)
            .bind(model)
            .fetch_optional(db)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, provider = %provider_id, model = %model, "model_vision could not be read");
                None
            });
    r.map(|(m, d, detail)| Row { manual: m.map(|v| v != 0), detected: d.map(|v| v != 0), detail }).unwrap_or_default()
}

/// Whether the model can see pictures, and how that is known.
pub async fn resolve(s: &AppState, provider_id: &str, model: &str) -> Vision {
    decide(&row(&s.db, provider_id, model).await, model)
}

/// A colour word in an answer, as a whole word ("colored" or "hundred" are not "red").
pub fn names(answer: &str, colour: &str) -> bool {
    answer.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|w| w == colour)
}

/// A server that says in words that it takes no pictures (a text-only model behind an OpenAI-compatible API). Only that
/// counts: a 400 about something else (a picture too small, a bad request) says nothing about the model, and a timeout, a
/// 500 or no connection say nothing either. A wrong "text only" is worse than "could not tell", which is not saved.
pub fn refuses_pictures(error: &str) -> bool {
    let e = error.to_lowercase();
    let about_pictures = ["image", "vision", "multimodal", "multi-modal", "picture"].iter().any(|k| e.contains(k));
    let says_no = ["not support", "unsupported", "doesn't support", "does not accept", "not accept", "text-only", "text only", "only text", "not multimodal", "no vision"]
        .iter()
        .any(|k| e.contains(k));
    about_pictures && says_no
}

async fn ask_colour(s: &AppState, p: &ProviderConfig, model: &str, png: &str) -> Result<String, String> {
    let msg = llm::ChatMessage {
        role: "user".into(),
        content: "What colour is this picture? Answer with one word.".into(),
        images: vec![format!("data:image/png;base64,{png}")],
    };
    match tokio::time::timeout(WAIT, llm::chat_with_tools(&s.http, p, model, &[msg.wire(false)], &json!([]))).await {
        Ok(Ok(m)) => Ok(m["content"].as_str().unwrap_or("").trim().to_string()),
        Ok(Err(e)) => Err(format!("{e:#}")),
        Err(_) => Err("no answer in time".into()),
    }
}

async fn save_detected(db: &sqlx::SqlitePool, provider_id: &str, model: &str, sees: bool, detail: &str) {
    let r = sqlx::query(
        "INSERT INTO model_vision (provider_id, model_id, detected, detected_at, detail) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(provider_id, model_id) DO UPDATE SET detected = ?3, detected_at = ?4, detail = ?5",
    )
    .bind(provider_id)
    .bind(model)
    .bind(i64::from(sees))
    .bind(crate::util::now())
    .bind(detail.chars().take(300).collect::<String>())
    .execute(db)
    .await;
    if let Err(e) = r {
        tracing::warn!(error = %e, "model_vision could not be saved");
    }
}

/// Shows the model a red and then a green picture and asks the colour. Both right: it sees. A wrong answer, or a server
/// that refuses pictures: it does not. Anything else (timeout, server error): None, nothing is saved, the name decides
/// for now and the next picture asks again.
pub async fn probe(s: &AppState, p: &ProviderConfig, model: &str) -> Option<bool> {
    let mut said = Vec::new();
    for (png, colour) in [(RED_PNG, "red"), (GREEN_PNG, "green")] {
        match ask_colour(s, p, model, png).await {
            Ok(answer) => {
                let right = names(&answer, colour);
                said.push(format!("{colour}: \"{}\"", answer.chars().take(80).collect::<String>()));
                if !right {
                    save_detected(&s.db, &p.id, model, false, &said.join("; ")).await;
                    return Some(false);
                }
            }
            Err(e) if refuses_pictures(&e) => {
                save_detected(&s.db, &p.id, model, false, &format!("the server refused a picture: {}", e.chars().take(200).collect::<String>())).await;
                return Some(false);
            }
            Err(e) => {
                tracing::warn!(provider = %p.id, model = %model, error = %e, "could not tell whether the model sees pictures");
                return None;
            }
        }
    }
    save_detected(&s.db, &p.id, model, true, &said.join("; ")).await;
    Some(true)
}

static GATE: OnceLock<Mutex<()>> = OnceLock::new();

/// Called before a picture goes to a model: a model on a local server nobody has asked is asked now, once (the admin's
/// word and an earlier answer both end the question). A model on a cloud provider is never asked.
pub async fn ensure(s: &AppState, provider_id: &str, model: &str) {
    let Some(p) = s.provider(provider_id) else { return };
    if !p.local || known(&row(&s.db, provider_id, model).await) {
        return;
    }
    // One at a time: a second answer that needs it waits for the first and then finds it saved.
    let _turn = GATE.get_or_init(|| Mutex::new(())).lock().await;
    if known(&row(&s.db, provider_id, model).await) {
        return;
    }
    probe(s, &p, model).await;
}

fn known(r: &Row) -> bool {
    r.manual.is_some() || r.detected.is_some()
}

/// The fields of one model in the providers list.
pub fn fields(row: &Row, model: &str) -> Value {
    let v = decide(row, model);
    json!({ "id": model, "picturesSees": v.sees, "picturesSource": v.source.as_str(), "picturesManual": row.manual, "picturesNote": row.detail })
}

/// The rows of every model of one provider.
pub async fn rows_of(db: &sqlx::SqlitePool, provider_id: &str) -> std::collections::HashMap<String, Row> {
    let all: Vec<(String, Option<i64>, Option<i64>, Option<String>)> =
        sqlx::query_as("SELECT model_id, manual, detected, detail FROM model_vision WHERE provider_id = ?").bind(provider_id).fetch_all(db).await.unwrap_or_default();
    all.into_iter().map(|(id, m, d, detail)| (id, Row { manual: m.map(|v| v != 0), detected: d.map(|v| v != 0), detail })).collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Form {
    provider_id: String,
    model_id: String,
    /// true: sees pictures, false: text only, null: automatic.
    sees: Option<bool>,
}

fn check(s: &AppState, provider_id: &str, model: &str) -> ApiResult<ProviderConfig> {
    let p = s.provider(provider_id).ok_or(ApiError::NotFound)?;
    if model.is_empty() || model.chars().count() > 200 {
        return Err(ApiError::BadRequest("Pick a model.".into()));
    }
    Ok(p)
}

/// PUT /api/admin/pictures: the admin's word for a model (sees / text only), or null to go back to automatic.
pub async fn put(State(s): State<AppState>, Extension(u): Extension<User>, Json(f): Json<Form>) -> ApiResult<Json<Value>> {
    crate::admin::require_admin(&s, &u).await?;
    check(&s, &f.provider_id, &f.model_id)?;
    sqlx::query(
        "INSERT INTO model_vision (provider_id, model_id, manual) VALUES (?1, ?2, ?3)
         ON CONFLICT(provider_id, model_id) DO UPDATE SET manual = ?3",
    )
    .bind(&f.provider_id)
    .bind(&f.model_id)
    .bind(f.sees.map(i64::from))
    .execute(&s.db)
    .await?;
    Ok(Json(fields(&row(&s.db, &f.provider_id, &f.model_id).await, &f.model_id)))
}

/// POST /api/admin/pictures/test: shows the model the test pictures now (a cloud model too: the admin asked, and it is two
/// tiny pictures) and keeps the answer.
pub async fn test(State(s): State<AppState>, Extension(u): Extension<User>, Json(f): Json<Form>) -> ApiResult<Json<Value>> {
    crate::admin::require_admin(&s, &u).await?;
    let p = check(&s, &f.provider_id, &f.model_id)?;
    let _turn = GATE.get_or_init(|| Mutex::new(())).lock().await;
    let found = probe(&s, &p, &f.model_id).await;
    let mut out = fields(&row(&s.db, &f.provider_id, &f.model_id).await, &f.model_id);
    out["found"] = json!(found.is_some());
    Ok(Json(out))
}

#[cfg(test)]
#[path = "model_vision_tests.rs"]
mod tests;
