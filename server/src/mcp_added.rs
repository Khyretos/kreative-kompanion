//! MCP-ADD: MCP servers a user adds in the app, next to the `[[mcp]]` entries of kompanion.toml (those stay as they
//! are). Two kinds: an address the server asks over HTTP (admins, because it is the server that connects), and a
//! program one of the user's own computers runs. A program is started only after the user confirmed the exact command:
//! the computer keeps its own list of allowed commands (runner/src/programs.rs) and a later call only names the entry.

use std::time::Duration;

use axum::{Extension, Json, extract::{Path, State}, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{AppState, access, auth::User, config::McpServerConfig, error::{ApiError, ApiResult}, events::Event, mcp, mcp_words, pcagent, util};

/// Where a program runs: the user's computer, and its entry in that computer's list.
#[derive(Clone, Debug)]
pub struct Program {
    pub db: SqlitePool,
    pub id: String,
    pub machine_id: String,
    pub user_id: String,
}

#[derive(sqlx::FromRow, Clone)]
struct Row {
    id: String,
    user_id: String,
    name: String,
    description: Option<String>,
    kind: String,
    url: String,
    token_env: Option<String>,
    token_file: Option<String>,
    machine_id: Option<String>,
    argv: String,
    folder: Option<String>,
    env_file: Option<String>,
    enabled: bool,
}

impl Row {
    fn words(&self) -> Vec<String> {
        serde_json::from_str(&self.argv).unwrap_or_default()
    }

    fn config(self, db: &SqlitePool) -> McpServerConfig {
        let program = self.machine_id.filter(|_| self.kind == "program").map(|machine_id| Program { db: db.clone(), id: self.id.clone(), machine_id, user_id: self.user_id });
        McpServerConfig { name: self.name, url: self.url, token_env: self.token_env, enabled: self.enabled, description: self.description, token_file: self.token_file, key: self.id, program }
    }
}

const COLUMNS: &str = "SELECT id, user_id, name, description, kind, url, token_env, token_file, machine_id, argv, folder, env_file, enabled FROM mcp_servers";

async fn rows(db: &SqlitePool, user_id: &str) -> sqlx::Result<Vec<Row>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{COLUMNS} WHERE user_id = ? ORDER BY name"))).bind(user_id).fetch_all(db).await
}

async fn row(db: &SqlitePool, user_id: &str, id: &str) -> ApiResult<Row> {
    rows(db, user_id).await?.into_iter().find(|r| r.id == id).ok_or(ApiError::NotFound)
}

/// Every MCP server this user has: the config file's first, then their own. A name of the config file wins.
pub async fn all(s: &AppState, user_id: &str) -> Vec<McpServerConfig> {
    let mut out = s.config.mcp.clone();
    for r in rows(&s.db, user_id).await.unwrap_or_default() {
        if !out.iter().any(|c| c.name == r.name) {
            out.push(r.config(&s.db));
        }
    }
    out
}

/// Whether the computer reported in the last two minutes.
async fn is_on(db: &SqlitePool, machine_id: &str) -> bool {
    let seen: Option<Option<String>> = sqlx::query_scalar("SELECT last_seen FROM machines WHERE id = ?").bind(machine_id).fetch_optional(db).await.unwrap_or(None);
    seen.flatten().is_some_and(|t| t > util::minutes_ago(2))
}

/// Gives the computer one job and waits for its answer. A job nobody picked up in time is taken back.
async fn job(db: &SqlitePool, machine_id: &str, user_id: &str, job: &Value, secs: u64) -> Result<String, String> {
    let id = access::queue_job(db, machine_id, user_id, job, None).await.map_err(|e| e.to_string())?;
    for _ in 0..secs * 2 {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let row: Option<(String, Option<String>)> = sqlx::query_as("SELECT state, result FROM machine_jobs WHERE id = ?").bind(&id).fetch_optional(db).await.unwrap_or(None);
        let Some((state, result)) = row else { break };
        if matches!(state.as_str(), "done" | "failed" | "refused") {
            // An answer can hold pictures: it is used, not kept.
            let _ = sqlx::query("UPDATE machine_jobs SET result = '' WHERE id = ?").bind(&id).execute(db).await;
            let result = result.unwrap_or_default();
            return if state == "done" { Ok(result) } else { Err(result) };
        }
    }
    let _ = sqlx::query("UPDATE machine_jobs SET state = 'failed', result = 'too late' WHERE id = ? AND state = 'queued'").bind(&id).execute(db).await;
    Err("the computer did not answer in time".into())
}

/// One question (tools/list or tools/call) to a program on the user's computer.
pub async fn ask(p: &Program, method: &str, params: Value, secs: u64) -> anyhow::Result<Value> {
    if !is_on(&p.db, &p.machine_id).await {
        anyhow::bail!("its computer is off");
    }
    let ask = json!({ "tool": "mcp_program", "action": "ask", "id": p.id, "method": method, "params": params, "secs": secs });
    let text = job(&p.db, &p.machine_id, &p.user_id, &ask, secs + 15).await.map_err(|e| anyhow::anyhow!(e))?;
    Ok(serde_json::from_str(&text)?)
}

// ---- API ----

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Form {
    name: String,
    #[serde(default)]
    description: String,
    kind: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    token_env: String,
    #[serde(default)]
    token_file: String,
    #[serde(default)]
    machine_id: String,
    #[serde(default)]
    command: String,
    #[serde(default)]
    folder: String,
    #[serde(default)]
    env_file: String,
    #[serde(default = "on")]
    enabled: bool,
    /// The exact command the user read and allowed; without it the answer is that command to show.
    #[serde(default)]
    confirmed: Option<String>,
}

fn on() -> bool {
    true
}

fn some(text: &str) -> Option<String> {
    Some(text.trim()).filter(|t| !t.is_empty()).map(str::to_string)
}

/// A full path on Linux, a Mac or Windows, on one line.
fn full_path(p: &str) -> bool {
    let b = p.as_bytes();
    let windows = b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/');
    (p.starts_with('/') || windows) && p.len() <= 1000 && !p.chars().any(char::is_control)
}

/// The form as a row, or why it cannot be one. `taken`: names that are in use.
fn check(id: &str, user_id: &str, f: &Form, taken: &[String], secret_dirs: &[std::path::PathBuf]) -> Result<Row, String> {
    let name = f.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > 40 {
        return Err("Give the server a name of up to 40 characters.".into());
    }
    if taken.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
        return Err(format!("There is already a server called {name}."));
    }
    let mut r = Row {
        id: id.into(), user_id: user_id.into(), name, description: some(&f.description).map(|d| d.chars().take(200).collect()), kind: f.kind.clone(),
        url: String::new(), token_env: None, token_file: None, machine_id: None, argv: "[]".into(), folder: None, env_file: None, enabled: f.enabled,
    };
    match f.kind.as_str() {
        "http" => {
            let url = f.url.trim();
            if url.len() > 500 || !reqwest::Url::parse(url).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some() && u.username().is_empty() && u.password().is_none()) {
                return Err("The address starts with https:// (or http:// on your own network) and holds no login.".into());
            }
            r.url = url.to_string();
            (r.token_env, r.token_file) = (some(&f.token_env), some(&f.token_file));
            if r.token_env.is_some() && r.token_file.is_some() {
                return Err("Pick one place for the key: an environment variable or a secret file.".into());
            }
            if r.token_env.as_deref().is_some_and(|v| !crate::providers_admin::key_env_ok(v)) {
                return Err("The key's environment variable is in capitals and ends in _KEY or _TOKEN, like DOCS_TOKEN.".into());
            }
            if r.token_file.as_deref().is_some_and(|v| !crate::providers_admin::key_file_ok(v, secret_dirs)) {
                let dirs: Vec<String> = secret_dirs.iter().map(|d| d.display().to_string()).collect();
                return Err(format!("The key file must be in {}.", dirs.join(" or ")));
            }
        }
        "program" => {
            r.machine_id = Some(some(&f.machine_id).ok_or("Pick the computer that runs it.")?);
            r.argv = json!(mcp_words::split(&f.command)?).to_string();
            (r.folder, r.env_file) = (some(&f.folder), some(&f.env_file));
            if [&r.folder, &r.env_file].into_iter().flatten().any(|p| !full_path(p)) {
                return Err("Give the full path of the folder and of the file with keys.".into());
            }
        }
        _ => return Err("A server is an address or a program.".into()),
    }
    Ok(r)
}

/// The names this user cannot take: the config file's, the built-in ones, and their own others.
async fn taken(s: &AppState, user_id: &str, but: &str) -> ApiResult<Vec<String>> {
    use crate::chat_tools::{HISTORY, KNOWLEDGE, MEMORY, WEB};
    let own = rows(&s.db, user_id).await?.into_iter().filter(|r| r.id != but).map(|r| r.name);
    Ok(s.config.mcp.iter().map(|c| c.name.clone()).chain([WEB, KNOWLEDGE, HISTORY, MEMORY].map(String::from)).chain(own).collect())
}

fn shown(r: &Row, machine: Option<&str>) -> Value {
    json!({
        "id": r.id, "name": r.name, "description": r.description, "kind": r.kind, "enabled": r.enabled,
        "url": r.url, "tokenEnv": r.token_env, "tokenFile": r.token_file,
        "machineId": r.machine_id, "machineName": machine, "command": mcp_words::show(&r.words()), "folder": r.folder, "envFile": r.env_file,
    })
}

async fn machine_name(db: &SqlitePool, user_id: &str, machine_id: &str) -> ApiResult<String> {
    let name: Option<String> = sqlx::query_scalar("SELECT name FROM machines WHERE id = ? AND user_id = ?").bind(machine_id).bind(user_id).fetch_optional(db).await?;
    name.ok_or(ApiError::NotFound)
}

/// GET /api/mcp-servers: the user's own servers (never a key).
pub async fn list(State(s): State<AppState>, Extension(u): Extension<User>) -> ApiResult<Json<Value>> {
    let machines: std::collections::HashMap<String, String> =
        sqlx::query_as::<_, (String, String)>("SELECT id, name FROM machines WHERE user_id = ?").bind(&u.id).fetch_all(&s.db).await?.into_iter().collect();
    let list: Vec<Value> = rows(&s.db, &u.id).await?.iter().map(|r| shown(r, r.machine_id.as_ref().and_then(|m| machines.get(m)).map(String::as_str))).collect();
    let admin = crate::admin::is_admin(&s.db, &u.id).await?;
    let dirs: Vec<String> = if admin { crate::providers_admin::secret_dirs(&s).iter().map(|d| d.display().to_string()).collect() } else { vec![] };
    Ok(Json(json!({ "servers": list, "http": admin, "secretDirs": dirs })))
}

/// The same command, place and keys: nothing new to allow.
fn same_program(a: &Row, b: &Row) -> bool {
    a.kind == b.kind && a.machine_id == b.machine_id && a.argv == b.argv && a.folder == b.folder && a.env_file == b.env_file
}

/// Checks the form and, for a program that is new or changed, lets the computer allow it. Err(Ok): the command to confirm first.
async fn accept(s: &AppState, u: &User, id: &str, before: Option<&Row>, f: &Form) -> ApiResult<Result<Row, Value>> {
    if f.kind == "http" {
        crate::admin::require_admin(s, u).await?;
    }
    let r = check(id, &u.id, f, &taken(s, &u.id, id).await?, &crate::providers_admin::secret_dirs(s)).map_err(ApiError::BadRequest)?;
    let Some(machine_id) = r.machine_id.clone() else { return Ok(Ok(r)) };
    let machine = machine_name(&s.db, &u.id, &machine_id).await?;
    if before.is_some_and(|b| same_program(b, &r)) {
        return Ok(Ok(r));
    }
    let command = mcp_words::show(&r.words());
    if f.confirmed.as_deref() != Some(command.as_str()) {
        return Ok(Err(json!({ "confirm": { "command": command, "machine": machine, "folder": r.folder, "envFile": r.env_file } })));
    }
    if !is_on(&s.db, &machine_id).await || !pcagent::tools::runner_programs(s.host.runner_version(&machine_id).as_deref()) {
        return Err(ApiError::BadRequest(format!("The runner on {machine} is off or too old for this. Start it, or update it in Devices.")));
    }
    let allow = json!({ "tool": "mcp_program", "action": "allow", "id": r.id, "argv": r.words(), "folder": r.folder, "env_file": r.env_file });
    job(&s.db, &machine_id, &u.id, &allow, 60).await.map_err(|e| ApiError::BadRequest(format!("{machine} did not accept it: {}", util::cut_marked(&e, 300))))?;
    pcagent::log_access(s, &machine_id, &u.id, "granted", "system", &util::cut_marked(&format!("MCP server {}: {command}", r.name), 300)).await;
    Ok(Ok(r))
}

/// Tells the computer to forget a command. It waits there when the computer is off, and is done when it is on again.
async fn forget(s: &AppState, r: &Row) -> ApiResult<()> {
    if let Some(m) = &r.machine_id {
        access::queue_job(&s.db, m, &r.user_id, &json!({ "tool": "mcp_program", "action": "forget", "id": r.id }), None).await?;
        pcagent::log_access(s, m, &r.user_id, "revoked", "system", &format!("MCP server {}", r.name)).await;
    }
    Ok(())
}

async fn save(s: &AppState, r: &Row) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO mcp_servers (id, user_id, name, description, kind, url, token_env, token_file, machine_id, argv, folder, env_file, enabled, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
         ON CONFLICT (id) DO UPDATE SET name = ?3, description = ?4, kind = ?5, url = ?6, token_env = ?7, token_file = ?8, machine_id = ?9, argv = ?10, folder = ?11, env_file = ?12, enabled = ?13",
    )
    .bind(&r.id)
    .bind(&r.user_id)
    .bind(&r.name)
    .bind(&r.description)
    .bind(&r.kind)
    .bind(&r.url)
    .bind(&r.token_env)
    .bind(&r.token_file)
    .bind(&r.machine_id)
    .bind(&r.argv)
    .bind(&r.folder)
    .bind(&r.env_file)
    .bind(r.enabled)
    .bind(util::now())
    .execute(&s.db)
    .await?;
    changed(s, r);
    Ok(())
}

fn changed(s: &AppState, r: &Row) {
    mcp::forget(&r.id);
    s.bus.send(&r.user_id, Event::Changed { what: "mcp", machine_id: None });
}

/// POST /api/mcp-servers: adds one. `{"confirm": …}` instead of the server: the user has to read that command first.
pub async fn create(State(s): State<AppState>, Extension(u): Extension<User>, Json(f): Json<Form>) -> ApiResult<Json<Value>> {
    match accept(&s, &u, &util::new_id(), None, &f).await? {
        Err(confirm) => Ok(Json(confirm)),
        Ok(r) => {
            save(&s, &r).await?;
            Ok(Json(shown(&r, None)))
        }
    }
}

/// PUT /api/mcp-servers/{id}: the whole form again.
pub async fn update(State(s): State<AppState>, Extension(u): Extension<User>, Path(id): Path<String>, Json(f): Json<Form>) -> ApiResult<Json<Value>> {
    let before = row(&s.db, &u.id, &id).await?;
    match accept(&s, &u, &id, Some(&before), &f).await? {
        Err(confirm) => Ok(Json(confirm)),
        Ok(r) => {
            if before.machine_id != r.machine_id {
                forget(&s, &before).await?;
            }
            save(&s, &r).await?;
            if before.name != r.name {
                // A grant is for a name: under a new name the user gives it again.
                sqlx::query("DELETE FROM mcp_grants WHERE user_id = ? AND server = ?").bind(&u.id).bind(&before.name).execute(&s.db).await?;
            }
            Ok(Json(shown(&r, None)))
        }
    }
}

pub async fn delete(State(s): State<AppState>, Extension(u): Extension<User>, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let r = row(&s.db, &u.id, &id).await?;
    forget(&s, &r).await?;
    sqlx::query("DELETE FROM mcp_grants WHERE user_id = ? AND server = ?").bind(&u.id).bind(&r.name).execute(&s.db).await?;
    sqlx::query("DELETE FROM mcp_servers WHERE id = ? AND user_id = ?").bind(&id).bind(&u.id).execute(&s.db).await?;
    changed(&s, &r);
    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/mcp-servers/{id}/check: asks it for its tools now, instead of the remembered answer.
pub async fn try_now(State(s): State<AppState>, Extension(u): Extension<User>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let c = row(&s.db, &u.id, &id).await?.config(&s.db);
    mcp::forget(&c.key);
    match mcp::tools_cached(&s.http, &c).await {
        Ok(tools) => Ok(Json(json!({ "tools": tools.len() }))),
        Err(e) => Err(ApiError::BadRequest(format!("{} did not answer: {}", c.name, util::cut_marked(&format!("{e:#}"), 400)))),
    }
}

#[cfg(test)]
#[path = "mcp_added_tests.rs"]
mod tests;
