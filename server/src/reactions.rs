//! MSG-REACT: emoji reactions on a chat's messages. Each person reacts with an emoji once per message; the same call
//! again takes it back. Everyone who can read the chat sees them, and gets a "reactions" change when one moves.

use std::collections::BTreeMap;

use axum::{Extension, Json, extract::{Path, State}};
use serde::{Deserialize, Serialize};

use crate::{AppState, auth::User, error::{ApiError, ApiResult}, events::Event, util};

/// Different emoji one message can carry.
const MAX_KINDS: i64 = 20;
/// Bytes of one emoji (a flag or a family is a few code points joined).
const MAX_BYTES: usize = 32;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Reaction {
    pub emoji: String,
    pub count: i64,
    /// The signed-in user reacted with it.
    pub mine: bool,
}

/// Message id -> its reactions, in the order they were first given.
pub type ByMessage = BTreeMap<String, Vec<Reaction>>;

/// What counts as an emoji here: short, no spaces or control characters, and more than letters and digits.
pub fn valid(emoji: &str) -> bool {
    !emoji.is_empty() && emoji.len() <= MAX_BYTES && !emoji.chars().any(|c| c.is_whitespace() || c.is_control()) && !emoji.chars().all(|c| c.is_ascii_alphanumeric())
}

async fn of_chat(s: &AppState, chat_id: &str, user_id: &str) -> ApiResult<ByMessage> {
    let rows: Vec<(String, String, i64, i64)> = sqlx::query_as(
        "SELECT r.message_id, r.emoji, COUNT(*), COALESCE(SUM(r.user_id = ?1), 0)
         FROM message_reactions r JOIN messages m ON m.id = r.message_id
         WHERE m.chat_id = ?2 GROUP BY r.message_id, r.emoji ORDER BY MIN(r.at), r.emoji",
    )
    .bind(user_id)
    .bind(chat_id)
    .fetch_all(&s.db)
    .await?;
    let mut out = ByMessage::new();
    for (message_id, emoji, count, mine) in rows {
        out.entry(message_id).or_default().push(Reaction { emoji, count, mine: mine > 0 });
    }
    Ok(out)
}

/// GET /chats/{id}/reactions: every reaction of the chat's messages.
pub async fn list(State(s): State<AppState>, Extension(u): Extension<User>, Path(chat_id): Path<String>) -> ApiResult<Json<ByMessage>> {
    if !crate::api::can_read_chat(&s, &chat_id, &u).await? {
        return Err(ApiError::NotFound);
    }
    Ok(Json(of_chat(&s, &chat_id, &u.id).await?))
}

#[derive(Deserialize)]
pub struct Body {
    emoji: String,
}

/// POST /chats/{id}/messages/{mid}/reactions: gives the reaction, or takes it back when it was already given.
/// Answers with the chat's reactions as they are now.
pub async fn toggle(State(s): State<AppState>, Extension(u): Extension<User>, Path((chat_id, message_id)): Path<(String, String)>, Json(b): Json<Body>) -> ApiResult<Json<ByMessage>> {
    if !crate::api::can_read_chat(&s, &chat_id, &u).await? {
        return Err(ApiError::NotFound);
    }
    let emoji = b.emoji.trim().to_string();
    if !valid(&emoji) {
        return Err(ApiError::BadRequest("Pick an emoji to react with.".into()));
    }
    let found: Option<i64> = sqlx::query_scalar("SELECT 1 FROM messages WHERE id = ? AND chat_id = ?").bind(&message_id).bind(&chat_id).fetch_optional(&s.db).await?;
    if found.is_none() {
        return Err(ApiError::NotFound);
    }
    let gone = sqlx::query("DELETE FROM message_reactions WHERE message_id = ? AND user_id = ? AND emoji = ?")
        .bind(&message_id).bind(&u.id).bind(&emoji).execute(&s.db).await?.rows_affected();
    if gone == 0 {
        let (kinds,): (i64,) = sqlx::query_as("SELECT COUNT(DISTINCT emoji) FROM message_reactions WHERE message_id = ?").bind(&message_id).fetch_one(&s.db).await?;
        if kinds >= MAX_KINDS {
            return Err(ApiError::BadRequest(format!("A message can carry {MAX_KINDS} different reactions.")));
        }
        sqlx::query("INSERT INTO message_reactions (message_id, user_id, emoji, at) VALUES (?, ?, ?, ?)")
            .bind(&message_id).bind(&u.id).bind(&emoji).bind(util::now()).execute(&s.db).await?;
    }
    let to = crate::sharing::chat_audience(&s.db, &chat_id).await?;
    s.bus.send_many(&to, Event::Changed { what: "reactions", machine_id: None });
    Ok(Json(of_chat(&s, &chat_id, &u.id).await?))
}

#[cfg(test)]
#[path = "reactions_tests.rs"]
mod tests;
