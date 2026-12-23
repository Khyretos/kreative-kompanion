//! PC-MODELS: the models of Ollama on a user's own paired computer. The rest of the server talks to them as to any other
//! provider, over HTTP: this module listens on an address only this server itself can reach, behind a key that is new at
//! every start, and hands each question to the runner of that computer. The runner fetches it over the connection it made
//! itself, so nothing listens on the user's computer, and sends the answer back in pieces while the model writes it.

use std::collections::{HashMap, VecDeque};
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::any,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::{Notify, mpsc};

use crate::{AppState, access::runner_user, error::ApiResult, util};

/// How long the runner's question for work stays open; proxies in front often close a silent line after 60 s.
const HOLD: Duration = Duration::from_secs(25);
/// A runner that did not ask for this long is gone.
const GONE: Duration = Duration::from_secs(45);
/// How long a new question waits for a runner that is not there (it may just be starting).
const GRACE: Duration = Duration::from_secs(6);
/// Loading a big model and reading a long prompt give no answer for minutes.
const SILENCE: Duration = Duration::from_secs(600);

static KEY: LazyLock<String> = LazyLock::new(util::random_token);
static PORT: OnceLock<u16> = OnceLock::new();
static DESK: LazyLock<Mutex<Desk>> = LazyLock::new(Default::default);
/// Something changed: a question came in, or a runner asked for one.
static NEWS: Notify = Notify::const_new();

#[derive(Default)]
struct Desk {
    waiting: HashMap<String, VecDeque<Ask>>,
    open: HashMap<String, Open>,
    /// When the runner of a computer last asked for work.
    asked: HashMap<String, Instant>,
}

#[derive(Serialize, Debug)]
pub struct Ask {
    id: String,
    method: String,
    path: String,
    body: String,
}

struct Open {
    machine_id: String,
    parts: mpsc::Sender<Part>,
    next: u64,
    /// The start of the runner that took it: after a new start nobody is answering it any more.
    by: Option<String>,
}

#[derive(Debug)]
struct Part {
    status: u16,
    kind: String,
    data: Bytes,
    end: bool,
    broken: bool,
}

fn desk() -> MutexGuard<'static, Desk> {
    DESK.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn key() -> String {
    KEY.clone()
}

/// The provider address of a computer's models.
pub fn base_url(machine_id: &str) -> String {
    format!("http://127.0.0.1:{}/{machine_id}/v1", PORT.get().copied().unwrap_or(0))
}

/// Whether the runner of this computer fetches questions now.
pub fn there(machine_id: &str) -> bool {
    desk().asked.get(machine_id).is_some_and(|t| t.elapsed() < GONE)
}

/// Waits until it does.
pub async fn wait_there(machine_id: &str, wait: Duration) -> bool {
    let end = Instant::now() + wait;
    while !there(machine_id) {
        if Instant::now() >= end {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    true
}

/// The same list as in the runner (runner/src/modelparts.rs), which checks it again.
fn allowed(method: &Method, path: &str) -> bool {
    matches!(
        (method.as_str(), path),
        ("GET", "v1/models" | "api/tags" | "api/ps" | "api/version") | ("POST", "v1/chat/completions" | "v1/embeddings" | "api/show")
    )
}

/// Listens on this computer only. Once, before the first provider is used.
pub async fn listen() -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
    let _ = PORT.set(listener.local_addr()?.port());
    let app = Router::new().route("/{machine}/{*path}", any(ask)).layer(DefaultBodyLimit::max(48 * 1024 * 1024));
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!("the models on other computers cannot be used: {e}");
        }
    });
    Ok(())
}

fn refuse(status: StatusCode, text: &str) -> Response {
    (status, Json(json!({ "error": { "message": text } }))).into_response()
}

/// Takes the question off the desk when nobody waits for the answer any more: the user pressed Stop, or it is complete.
struct Guard {
    id: String,
    machine_id: String,
}

impl Drop for Guard {
    fn drop(&mut self) {
        let mut d = desk();
        d.open.remove(&self.id);
        if let Some(q) = d.waiting.get_mut(&self.machine_id) {
            q.retain(|a| a.id != self.id);
        }
    }
}

async fn ask(Path((machine_id, path)): Path<(String, String)>, method: Method, headers: HeaderMap, body: Bytes) -> Response {
    let token = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).unwrap_or("");
    if !util::ct_eq(token, &KEY) {
        return refuse(StatusCode::UNAUTHORIZED, "This address is only for Kompanion itself.");
    }
    if !allowed(&method, &path) {
        return refuse(StatusCode::NOT_FOUND, "Not available on a paired computer.");
    }
    if !wait_there(&machine_id, GRACE).await {
        return refuse(StatusCode::BAD_GATEWAY, "The computer with these models is off, or its runner is not connected.");
    }
    let Ok(body) = String::from_utf8(body.to_vec()) else { return refuse(StatusCode::BAD_REQUEST, "The question is not text.") };
    let id = util::new_id();
    let (parts, mut answer) = mpsc::channel(32);
    let guard = Guard { id: id.clone(), machine_id: machine_id.clone() };
    {
        let mut d = desk();
        d.open.insert(id.clone(), Open { machine_id: machine_id.clone(), parts, next: 0, by: None });
        d.waiting.entry(machine_id.clone()).or_default().push_back(Ask { id, method: method.to_string(), path, body });
    }
    NEWS.notify_waiters();
    let Some(first) = next_part(&mut answer, &machine_id).await.filter(|p| !p.broken) else {
        return refuse(StatusCode::BAD_GATEWAY, "The computer with these models stopped answering.");
    };
    let status = StatusCode::from_u16(first.status).unwrap_or(StatusCode::BAD_GATEWAY);
    let kind = first.kind.clone();
    // The guard lives in the stream: a dropped answer takes the question off the desk, and the runner hears that at its next piece.
    let stream = futures::stream::unfold((Some(first), answer, guard, false), move |(first, mut answer, guard, over)| async move {
        if over {
            return None;
        }
        let part = match first {
            Some(p) => Some(p),
            None => next_part(&mut answer, &guard.machine_id).await,
        };
        let (data, over) = match part {
            Some(p) if !p.broken => (Ok(p.data), p.end),
            _ => (Err(std::io::Error::other("the computer with this model stopped answering")), true),
        };
        Some((data, (None, answer, guard, over)))
    });
    let mut r = Response::new(Body::from_stream(stream));
    *r.status_mut() = status;
    if let Ok(v) = kind.parse() {
        r.headers_mut().insert(header::CONTENT_TYPE, v);
    }
    r
}

/// The next piece of an answer. None: the computer is gone, or silent for too long.
async fn next_part(answer: &mut mpsc::Receiver<Part>, machine_id: &str) -> Option<Part> {
    let end = Instant::now() + SILENCE;
    while Instant::now() < end {
        match tokio::time::timeout(Duration::from_secs(5), answer.recv()).await {
            Ok(part) => return part,
            Err(_) if !there(machine_id) => return None,
            Err(_) => {}
        }
    }
    None
}

// ---- for the runner (its own token, no cookie) ----

/// `run`: which start of the runner this is; older runners do not say. Only for a request that comes in now:
/// one of the last start can still be waiting here, and must not end the answers of this start.
fn seen(machine_id: &str, run: Option<&str>) {
    let mut d = desk();
    d.asked.insert(machine_id.to_string(), Instant::now());
    if run.is_some() {
        // Without its sender an answer ends as broken, at once instead of after minutes.
        d.open.retain(|_, o| o.machine_id != machine_id || o.by.is_none() || o.by.as_deref() == run);
    }
}

/// Takes the oldest question for this computer.
fn take(machine_id: &str, run: Option<&str>) -> Option<Ask> {
    let mut d = desk();
    d.asked.insert(machine_id.to_string(), Instant::now());
    let ask = d.waiting.get_mut(machine_id)?.pop_front()?;
    if let Some(o) = d.open.get_mut(&ask.id) {
        o.by = run.map(str::to_string);
    }
    Some(ask)
}

#[derive(Deserialize)]
pub struct Room {
    /// The runner is there, but answers as many questions as it can.
    full: Option<String>,
    run: Option<String>,
}

/// GET /api/machines/{id}/models/next: the next question, or 204 after a while without one. `?full=1`: 204 at once, no question.
pub async fn next(State(s): State<AppState>, Path(machine_id): Path<String>, Query(room): Query<Room>, headers: HeaderMap) -> ApiResult<Response> {
    runner_user(&s, &machine_id, &headers).await?;
    seen(&machine_id, room.run.as_deref());
    if room.full.is_some() {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    Ok(match wait_for_run(&machine_id, HOLD, room.run.as_deref()).await {
        Some(ask) => Json(ask).into_response(),
        None => StatusCode::NO_CONTENT.into_response(),
    })
}

async fn wait_for_run(machine_id: &str, hold: Duration, run: Option<&str>) -> Option<Ask> {
    let end = Instant::now() + hold;
    loop {
        // Listening starts before the look at the desk, so a question that comes in between is not missed.
        let mut news = std::pin::pin!(NEWS.notified());
        news.as_mut().enable();
        if let Some(ask) = take(machine_id, run) {
            return Some(ask);
        }
        let left = end.checked_duration_since(Instant::now())?;
        let _ = tokio::time::timeout(left, news).await;
    }
}

/// POST /api/machines/{id}/models/{ask}: one piece of an answer. 410: nobody waits for it any more.
pub async fn part(State(s): State<AppState>, Path((machine_id, id)): Path<(String, String)>, headers: HeaderMap, data: Bytes) -> ApiResult<StatusCode> {
    runner_user(&s, &machine_id, &headers).await?;
    let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or("");
    let p = Part { status: text("x-status").parse().unwrap_or(502), kind: text("x-type").to_string(), data, end: text("x-end") == "1", broken: text("x-broken") == "1" };
    Ok(deliver(&machine_id, &id, text("x-seq").parse().unwrap_or(0), p).await)
}

async fn deliver(machine_id: &str, id: &str, seq: u64, p: Part) -> StatusCode {
    let Some(parts) = desk().open.get(id).filter(|o| o.machine_id == machine_id).map(|o| o.parts.clone()) else { return StatusCode::GONE };
    // Room first: when the runner gives up while this waits, the piece does not count as received and it sends it again.
    let Ok(room) = parts.reserve().await else { return StatusCode::GONE };
    let mut d = desk();
    let Some(o) = d.open.get_mut(id) else { return StatusCode::GONE };
    if seq >= o.next {
        o.next = seq + 1;
        room.send(p);
    }
    StatusCode::NO_CONTENT // also when it came through the first time
}

#[cfg(test)]
#[path = "relay_tests.rs"]
mod tests;
