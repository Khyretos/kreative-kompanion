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

// ---- What the model sees ----

/// Where a message's reactions start in the text that goes to the model.
pub const NOTE_START: &str = "\n\n[Reactions: ";

/// Added to the system prompt of a chat that has reactions, so the model reads the notes as feedback and not as text.
pub const EXPLAIN: &str = "\n\nPeople in this chat can react to a message with an emoji. A message then ends with a note like \
[Reactions: 👍 from kees; 🎉 from kees, ana], who gave which. Read it as quick feedback on that message: 👍 ❤️ 🎉 🚀 💯 mean approval \
(🚀 also \"go ahead\"), 👎 ❌ mean it missed, 👀 means seen or looking into it, 🤔 means doubt; read any other emoji by its usual \
meaning. Let it guide what you do next (keep doing what landed, change what did not), but do not repeat the note, never write one \
yourself and do not comment on a reaction unless it is useful to.";

/// The reactions of each message of a chat as the note the model gets, by the message's rowid (the key `context` uses).
/// Only messages with a reaction have an entry.
pub async fn notes(db: &sqlx::SqlitePool, chat_id: &str) -> sqlx::Result<std::collections::HashMap<i64, String>> {
    let rows: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT m.rowid, r.emoji, u.name FROM message_reactions r
         JOIN messages m ON m.id = r.message_id JOIN users u ON u.id = r.user_id
         WHERE m.chat_id = ? ORDER BY m.rowid, r.at, r.emoji, u.name",
    )
    .bind(chat_id)
    .fetch_all(db)
    .await?;
    let mut by_message: std::collections::BTreeMap<i64, Vec<(String, Vec<String>)>> = Default::default();
    for (rowid, emoji, name) in rows {
        let list = by_message.entry(rowid).or_default();
        // A name is shown as it is, but never in a way that could end or fake the note.
        let name: String = name.chars().filter(|c| !c.is_control() && !matches!(c, '[' | ']' | ';')).collect();
        match list.iter_mut().find(|(e, _)| *e == emoji) {
            Some((_, names)) => names.push(name),
            None => list.push((emoji, vec![name])),
        }
    }
    Ok(by_message.into_iter().map(|(rowid, list)| (rowid, note(&list))).collect())
}

/// `[Reactions: 👍 from kees; 🎉 from kees, ana]`, after a blank line.
pub fn note(by_emoji: &[(String, Vec<String>)]) -> String {
    let parts: Vec<String> = by_emoji.iter().map(|(e, names)| format!("{e} from {}", names.join(", "))).collect();
    format!("{NOTE_START}{}]", parts.join("; "))
}

/// The message text with the note in it: after the words, before the markers the app keeps at the end (`:::sources`,
/// `:::files`), which are cut off again before the text reaches the model.
pub fn with_note(text: &str, note: &str) -> String {
    let at = [text.find("\n\n:::sources\n"), text.rfind("\n\n:::files\n")].into_iter().flatten().min().unwrap_or(text.len());
    format!("{}{note}{}", &text[..at], &text[at..])
}

#[cfg(test)]
#[path = "reactions_tests.rs"]
mod tests;
