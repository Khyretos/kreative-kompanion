//! REVIEW-01: what a task changed in its own copy, the user's comments on lines of it, and what happens
//! next: the comments go to the worker, the user says it is fine, or the copy is removed.
//! The computer makes the patch when it is asked for; nothing of the code is kept here.

use axum::{Extension, Json, extract::{Path, Query, State}, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{AppState, auth::User, error::{ApiError, ApiResult}, events::Event, pcagent, taskrun, util};

/// A task's copy as the server knows it.
#[derive(sqlx::FromRow)]
struct Place {
    machine_id: Option<String>,
    folder: Option<String>,
    copy_name: Option<String>,
    branch: Option<String>,
    base: Option<String>,
    state: String,
}

struct Copy {
    machine_id: String,
    folder: String,
    name: String,
    branch: String,
    base: String,
    running: bool,
}

async fn copy_of(db: &SqlitePool, task_id: &str, user_id: &str) -> ApiResult<Copy> {
    let p: Option<Place> = sqlx::query_as("SELECT machine_id, folder, copy_name, branch, base, state FROM tasks WHERE id = ? AND user_id = ?")
        .bind(task_id)
        .bind(user_id)
        .fetch_optional(db)
        .await?;
    match p.ok_or(ApiError::NotFound)? {
        Place { machine_id: Some(machine_id), folder: Some(folder), copy_name: Some(name), branch: Some(branch), base: Some(base), state } => {
            Ok(Copy { machine_id, folder, name, branch, base, running: state == "running" })
        }
        _ => Err(ApiError::BadRequest("This task worked in your own folder, so it has no copy to look at.".into())),
    }
}

fn job(c: &Copy, action: &str, force: bool) -> Value {
    json!({ "tool": "task_tree", "action": action, "folder": c.folder, "name": c.name, "base": c.base, "force": force })
}

#[derive(Deserialize)]
pub struct Allow {
    /// The user pressed "Allow it once": the rights are given for this one step and taken back after it.
    #[serde(default)]
    allow: bool,
}

/// Runs a step the user asked for by pressing a button. None: the rights are missing and the user has to allow it.
async fn ask_pc(s: &AppState, u: &User, c: &Copy, job: Value, allow: bool) -> ApiResult<Option<String>> {
    if !pcagent::tools::runner_diffs(s.host.runner_version(&c.machine_id).as_deref()) {
        return Err(ApiError::BadRequest("The runner on that computer is off or too old for this. Start it, or update it in Devices.".into()));
    }
    if !allow && !pcagent::covered(s, &c.machine_id, &job).await {
        return Ok(None);
    }
    let (state, result) = pcagent::by_user(s, &u.id, &c.machine_id, &job).await;
    match state.as_str() {
        "done" => Ok(Some(result)),
        _ => Err(ApiError::BadRequest(if result.trim().is_empty() { "The computer could not do it.".into() } else { result.trim().chars().take(600).collect() })),
    }
}

/// The patch and the comments. `needsAllow`: Kompanion has no rights on the folder now.
pub async fn get(State(s): State<AppState>, Extension(u): Extension<User>, Path(id): Path<String>, Query(q): Query<Allow>) -> ApiResult<Json<Value>> {
    let c = copy_of(&s.db, &id, &u.id).await?;
    let comments = comments_of(&s.db, &id, &u.id).await?;
    let pr: Option<String> = sqlx::query_scalar("SELECT pr_url FROM tasks WHERE id = ?").bind(&id).fetch_one(&s.db).await?;
    let review = review_of(&s.db, &id, &u.id).await?;
    let mut out = json!({ "review": review, "prUrl": pr, "branch": c.branch, "folder": c.folder, "running": c.running, "comments": comments });
    match ask_pc(&s, &u, &c, job(&c, "diff", false), q.allow).await? {
        None => out["needsAllow"] = json!(true),
        Some(text) => {
            let v: Value = serde_json::from_str(&text).map_err(|_| ApiError::BadRequest("The computer's answer was not clear. Try again.".into()))?;
            for k in ["patch", "cut", "copy", "open", "commits", "points", "ship"] {
                // An older runner says nothing about "ship": left out means that it can't do it, null that there is no remote.
                if k != "ship" || v.get(k).is_some() {
                    out[k] = v[k].clone();
                }
            }
        }
    }
    Ok(Json(out))
}

/// What the reviewer said in the newest round of the newest run. Older rounds are about lines that have changed since.
async fn review_of(db: &SqlitePool, task_id: &str, user_id: &str) -> sqlx::Result<Value> {
    let rounds: Option<String> = sqlx::query_scalar(
        "SELECT r.rounds FROM runs r JOIN tasks t ON t.id = r.task_id WHERE t.id = ? AND t.user_id = ? ORDER BY r.started_at DESC, r.rowid DESC LIMIT 1",
    )
    .bind(task_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    let last = rounds.and_then(|r| serde_json::from_str::<Vec<Value>>(&r).ok()).and_then(|mut v| v.pop()).unwrap_or_default();
    // Runs from before the notes were kept have sentences only.
    let notes: Vec<Value> = match last["notes"].as_array() {
        Some(n) => n.clone(),
        None => last["findings"].as_array().into_iter().flatten().filter_map(taskrun::notes::read).map(|n| n.kept()).collect(),
    };
    Ok(if notes.is_empty() { Value::Null } else { json!({ "round": last["round"], "ok": last["ok"], "notes": notes }) })
}

type CommentRow = (String, String, String, i64, String, String, String, String);

async fn comments_of(db: &SqlitePool, task_id: &str, user_id: &str) -> sqlx::Result<Vec<Value>> {
    let rows: Vec<CommentRow> = sqlx::query_as(
        "SELECT id, file, side, line, quote, body, state, created_at FROM task_comments WHERE task_id = ? AND user_id = ? ORDER BY created_at, rowid",
    )
    .bind(task_id)
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(id, file, side, line, quote, body, state, at)| {
        json!({ "id": id, "file": file, "side": side, "line": line, "quote": quote, "body": body, "state": state, "createdAt": at })
    }).collect())
}

#[derive(Deserialize)]
pub struct NewComment {
    file: String,
    side: String,
    line: i64,
    #[serde(default)]
    quote: String,
    body: String,
}

pub async fn comment(State(s): State<AppState>, Extension(u): Extension<User>, Path(id): Path<String>, Json(b): Json<NewComment>) -> ApiResult<Json<Value>> {
    copy_of(&s.db, &id, &u.id).await?;
    let body: String = b.body.trim().chars().take(4000).collect();
    if body.is_empty() {
        return Err(ApiError::BadRequest("Write the comment first.".into()));
    }
    if !matches!(b.side.as_str(), "old" | "new") || b.line < 1 || b.file.trim().is_empty() || b.file.len() > 4096 {
        return Err(ApiError::BadRequest("That is not a line of the changes.".into()));
    }
    sqlx::query("INSERT INTO task_comments (id, task_id, user_id, file, side, line, quote, body, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(util::new_id())
        .bind(&id)
        .bind(&u.id)
        .bind(&b.file)
        .bind(&b.side)
        .bind(b.line)
        .bind(b.quote.chars().take(400).collect::<String>())
        .bind(&body)
        .bind(util::now())
        .execute(&s.db)
        .await?;
    changed(&s, &u.id);
    Ok(Json(json!({ "comments": comments_of(&s.db, &id, &u.id).await? })))
}

/// Only a comment the worker does not have yet can be taken back.
pub async fn delete_comment(State(s): State<AppState>, Extension(u): Extension<User>, Path((id, comment)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    let gone = sqlx::query("DELETE FROM task_comments WHERE id = ? AND task_id = ? AND user_id = ? AND state = 'open'")
        .bind(&comment)
        .bind(&id)
        .bind(&u.id)
        .execute(&s.db)
        .await?;
    if gone.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    changed(&s, &u.id);
    Ok(Json(json!({ "comments": comments_of(&s.db, &id, &u.id).await? })))
}

fn changed(s: &AppState, user_id: &str) {
    s.bus.send(user_id, Event::Changed { what: "tasks", machine_id: None });
}

type SentRow = (String, String, i64, String, String);

fn as_text(rows: &[SentRow]) -> String {
    rows.iter()
        .map(|(file, side, line, quote, body)| {
            let at = if side == "old" { format!("{file}, line {line} before the change") } else { format!("{file}, line {line}") };
            let quote = if quote.trim().is_empty() { String::new() } else { format!(" (`{}`)", quote.trim()) };
            format!("- {at}{quote}: {body}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

async fn rows_in(db: &SqlitePool, task_id: &str, state: &str) -> sqlx::Result<Vec<SentRow>> {
    sqlx::query_as("SELECT file, side, line, quote, body FROM task_comments WHERE task_id = ? AND state = ? ORDER BY file, line, created_at")
        .bind(task_id)
        .bind(state)
        .fetch_all(db)
        .await
}

async fn turn(db: &SqlitePool, task_id: &str, from: &str, to: &str) -> sqlx::Result<u64> {
    Ok(sqlx::query("UPDATE task_comments SET state = ? WHERE task_id = ? AND state = ?").bind(to).bind(task_id).bind(from).execute(db).await?.rows_affected())
}

/// The task's text for a run: with comments sent, the run is about those and the work is already there.
pub async fn with_comments(db: &SqlitePool, task_id: &str, description: String) -> String {
    let rows = rows_in(db, task_id, "sent").await.unwrap_or_default();
    if rows.is_empty() {
        return description;
    }
    format!(
        "{description}\n\n## Comments from the user on the work so far\nThe work above is already done in this folder, so its changes are there too and belong there: never take them back. Plan and do only what these comments ask, and leave the rest as it is:\n{}",
        as_text(&rows)
    )
}

/// A run ended well: what it had is done. A comment it never read goes back to the user as not sent.
pub async fn run_ended(db: &SqlitePool, task_id: &str, all_read: bool) {
    let _ = turn(db, task_id, "sent", if all_read { "done" } else { "open" }).await;
}

/// Comments the worker had when it was stopped, or gave up: they can be sent again, and the next run gets them.
async fn unfinished(db: &SqlitePool, task_id: &str, running: bool) -> sqlx::Result<bool> {
    Ok(!running && !rows_in(db, task_id, "sent").await?.is_empty())
}

/// Sends the comments to the worker: into the run that is going on, or as a new run with the settings of the last one.
pub async fn send(State(s): State<AppState>, Extension(u): Extension<User>, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let c = copy_of(&s.db, &id, &u.id).await?;
    let rows = rows_in(&s.db, &id, "open").await?;
    if rows.is_empty() && !unfinished(&s.db, &id, c.running).await? {
        return Err(ApiError::BadRequest("There is no comment to send.".into()));
    }
    turn(&s.db, &id, "open", "sent").await?;
    if c.running {
        taskrun::interject(&id, &format!("Comments from the user on your changes:\n{}", as_text(&rows)));
        changed(&s, &u.id);
        return Ok(StatusCode::ACCEPTED);
    }
    let last: Option<(Option<String>, String, bool, bool, bool)> =
        sqlx::query_as("SELECT check_cmd, protected, tests_may_change, shield, review_unasked FROM runs WHERE task_id = ? ORDER BY started_at DESC, rowid DESC LIMIT 1").bind(&id).fetch_optional(&s.db).await?;
    let (check, protected, tests_may_change, shield, review_unasked) = last.unwrap_or((None, "[]".into(), false, true, false));
    let body = taskrun::StartBody {
        machine_id: c.machine_id,
        folder: c.folder,
        check: check.unwrap_or_default(),
        protected: serde_json::from_str(&protected).unwrap_or_default(),
        tests_may_change,
        shield,
        review_unasked,
        effort: None,
    };
    if let Err(e) = taskrun::start_task(&s, &u.id, &id, body, false).await {
        turn(&s.db, &id, "sent", "open").await?;
        return Err(e);
    }
    Ok(StatusCode::ACCEPTED)
}

/// The user says the changes are fine: the task leaves "Ready to review".
pub async fn reviewed(State(s): State<AppState>, Extension(u): Extension<User>, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let n = sqlx::query("UPDATE tasks SET reviewed_at = ? WHERE id = ? AND user_id = ? AND state <> 'running'").bind(util::now()).bind(&id).bind(&u.id).execute(&s.db).await?;
    if n.rows_affected() == 0 {
        return Err(ApiError::BadRequest("The task is still working.".into()));
    }
    changed(&s, &u.id);
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Remove {
    /// The user read that work which is not committed goes away, and said yes.
    #[serde(default)]
    force: bool,
    #[serde(default)]
    allow: bool,
}

pub async fn remove_copy(State(s): State<AppState>, Extension(u): Extension<User>, Path(id): Path<String>, Json(b): Json<Remove>) -> ApiResult<Json<Value>> {
    let c = copy_of(&s.db, &id, &u.id).await?;
    if c.running {
        return Err(ApiError::BadRequest("The task is still working in its copy. Stop it first.".into()));
    }
    Ok(Json(match ask_pc(&s, &u, &c, job(&c, "remove", b.force), b.allow).await? {
        None => json!({ "needsAllow": true }),
        Some(text) => json!({ "text": text }),
    }))
}

#[derive(Deserialize)]
pub struct Restore {
    point: String,
    #[serde(default)]
    allow: bool,
}

/// UNDO-01: the copy's files go back to a saved point. The runner saves what is there now first, and the branch does not move.
pub async fn restore(State(s): State<AppState>, Extension(u): Extension<User>, Path(id): Path<String>, Json(b): Json<Restore>) -> ApiResult<Json<Value>> {
    let c = copy_of(&s.db, &id, &u.id).await?;
    if c.running {
        return Err(ApiError::BadRequest("The task is still working in its copy. Stop it first.".into()));
    }
    if !pcagent::tools::runner_points(s.host.runner_version(&c.machine_id).as_deref()) {
        return Err(ApiError::BadRequest("The runner on that computer is off or too old for this. Start it, or update it in Devices.".into()));
    }
    let mut step = job(&c, "restore", false);
    step["point"] = json!(b.point);
    let Some(text) = ask_pc(&s, &u, &c, step, b.allow).await? else { return Ok(Json(json!({ "needsAllow": true }))) };
    // Other files than the ones the user called good, so the task waits for a look again.
    sqlx::query("UPDATE tasks SET reviewed_at = NULL WHERE id = ? AND user_id = ?").bind(&id).bind(&u.id).execute(&s.db).await?;
    changed(&s, &u.id);
    Ok(Json(json!({ "text": text })))
}

#[derive(Deserialize)]
pub struct Ship {
    title: String,
    #[serde(default)]
    body: String,
    /// Push the branch and make a pull request too; without it the work is only committed.
    #[serde(default)]
    pr: bool,
    #[serde(default)]
    allow: bool,
}

/// SHIP-01: the user commits the task's work, or sends it as a pull request. The computer does it with the logins git
/// has there; the server never sees them.
pub async fn ship(State(s): State<AppState>, Extension(u): Extension<User>, Path(id): Path<String>, Json(b): Json<Ship>) -> ApiResult<Json<Value>> {
    let c = copy_of(&s.db, &id, &u.id).await?;
    if c.running {
        return Err(ApiError::BadRequest("The task is still working in its copy. Stop it first.".into()));
    }
    let title: String = b.title.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
    if title.is_empty() {
        return Err(ApiError::BadRequest("Write a title first.".into()));
    }
    if !pcagent::tools::runner_ships(s.host.runner_version(&c.machine_id).as_deref()) {
        return Err(ApiError::BadRequest("The runner on that computer is off or too old for this. Start it, or update it in Devices.".into()));
    }
    let mut step = job(&c, "ship", false);
    step["label"] = json!(title);
    step["body"] = json!(b.body.trim().chars().take(10_000).collect::<String>());
    step["pr"] = json!(b.pr);
    let Some(text) = ask_pc(&s, &u, &c, step, b.allow).await? else { return Ok(Json(json!({ "needsAllow": true }))) };
    let said: Value = serde_json::from_str(&text).map_err(|_| ApiError::BadRequest("The computer's answer was not clear. Try again.".into()))?;
    shipped(&s.db, &id, &said).await?;
    changed(&s, &u.id);
    Ok(Json(said))
}

/// Keeps the pull request's page. Work that was sent was looked at, so the task leaves "Ready to review".
async fn shipped(db: &SqlitePool, task_id: &str, said: &Value) -> sqlx::Result<()> {
    let link = said["link"].as_str().filter(|l| said["made"] == true && (l.starts_with("https://") || l.starts_with("http://")));
    if link.is_some() {
        sqlx::query("UPDATE tasks SET pr_url = ?, reviewed_at = ? WHERE id = ?").bind(link).bind(util::now()).bind(task_id).execute(db).await?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "changes_tests.rs"]
mod tests;
