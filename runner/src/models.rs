//! PC-MODELS: lets Kompanion use the models of Ollama on this computer. Ollama keeps listening on this computer only: the
//! runner fetches a question from the server, asks Ollama, and sends the answer on while it is being written.
//! It does so only while the server says the user turned it on, and only for the calls in `modelparts::allowed`.
use serde::Deserialize;
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use crate::modelparts::{allowed, pump};

/// The address of Ollama (`ollama = "http://…"` in config.toml when it is another one).
pub static OLLAMA: OnceLock<String> = OnceLock::new();
static ON: AtomicBool = AtomicBool::new(false);
static WORKING: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicUsize = AtomicUsize::new(0);
/// Questions answered at the same time; Ollama puts more in its own queue anyway.
const AT_ONCE: usize = 4;

fn ollama() -> &'static str {
    OLLAMA.get().map_or("http://127.0.0.1:11434", |s| s.trim_end_matches('/'))
}

/// The version of the Ollama that runs here, asked at most once a minute.
pub fn version() -> Option<String> {
    static LAST: Mutex<Option<(Instant, Option<String>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, v)) = &*last
        && at.elapsed() < Duration::from_secs(60)
    {
        return v.clone();
    }
    let v = crate::agent(Some(Duration::from_secs(2))).get(format!("{}/api/version", ollama())).call().ok()
        .and_then(|mut r| r.body_mut().read_json::<serde_json::Value>().ok())
        .and_then(|v| v["version"].as_str().map(|s| s.chars().take(20).collect()));
    *last = Some((Instant::now(), v.clone()));
    v
}

#[derive(Deserialize)]
struct Ask {
    id: String,
    method: String,
    path: String,
    #[serde(default)]
    body: String,
}

#[derive(Clone)]
struct Server {
    /// `https://server/api/machines/<id>/models`
    url: String,
    auth: String,
}

/// Follows what the server says in its answer to a report.
pub fn switch(on: bool, server: &str, machine_id: &str, token: &str) {
    ON.store(on, Ordering::Relaxed);
    if on && !WORKING.swap(true, Ordering::AcqRel) {
        let s = Server { url: format!("{server}/api/machines/{machine_id}/models"), auth: format!("Bearer {token}") };
        thread::spawn(move || {
            fetch(&s);
            WORKING.store(false, Ordering::Release);
        });
    }
}

/// Another one at every start: the server then knows that the answers of the last start are not coming any more.
fn run_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        format!("{:x}-{now:x}", std::process::id())
    })
}

/// Asks the server for the next question, over and over. The server holds the line until there is one, or for 25 seconds.
fn fetch(s: &Server) {
    let agent = crate::agent(Some(Duration::from_secs(45)));
    let mut wait = 1;
    let mut told = Instant::now();
    while ON.load(Ordering::Relaxed) {
        if BUSY.load(Ordering::Acquire) >= AT_ONCE {
            // No room for another question, but the computer is there: without this the server drops it after 45 seconds.
            if told.elapsed() > Duration::from_secs(10) {
                told = Instant::now();
                let _ = agent.get(format!("{}/next?full=1&run={}", s.url, run_id())).header("Authorization", &s.auth).call();
            }
            thread::sleep(Duration::from_millis(200));
            continue;
        }
        match agent.get(format!("{}/next?run={}", s.url, run_id())).header("Authorization", &s.auth).call() {
            Ok(mut r) => {
                wait = 1;
                if r.status().as_u16() != 200 {
                    continue;
                }
                // A question can hold pictures.
                let Ok(ask) = r.body_mut().with_config().limit(64 * 1024 * 1024).read_json::<Ask>() else { continue };
                let s = s.clone();
                BUSY.fetch_add(1, Ordering::AcqRel);
                thread::spawn(move || {
                    answer(&s, &ask);
                    BUSY.fetch_sub(1, Ordering::AcqRel);
                });
            }
            Err(_) => {
                thread::sleep(Duration::from_secs(wait));
                wait = (wait * 2).min(60);
            }
        }
    }
}

fn answer(s: &Server, ask: &Ask) {
    let to_server = crate::agent(Some(Duration::from_secs(60)));
    let part = |status: u16, kind: &str, seq: u64, data: &[u8], end: bool| send(&to_server, s, &ask.id, status, kind, seq, data, end);
    let fail = |seq: u64, status: u16, text: String| {
        let _ = part(status, "application/json", seq, serde_json::json!({"error": {"message": text}}).to_string().as_bytes(), true);
    };
    if !allowed(&ask.method, &ask.path) {
        return fail(0, 403, "This computer does not allow that.".into());
    }
    // No limit for the whole answer: a long one on a slow computer takes many minutes.
    let config = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(5))).http_status_as_error(false).build();
    let agent: ureq::Agent = config.into();
    let url = format!("{}/{}", ollama(), ask.path);
    let got = if ask.method == "GET" { agent.get(&url).call() } else { agent.post(&url).header("Content-Type", "application/json").send(ask.body.as_str()) };
    let resp = match got {
        Ok(r) => r,
        Err(e) => return fail(0, 502, format!("Ollama does not answer on this computer: {e}")),
    };
    let status = resp.status().as_u16();
    let kind = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("application/json").to_string();
    let reader: Box<dyn Read> = Box::new(resp.into_body().into_reader());
    let mut next = 0;
    let done = pump(reader, |seq, data, end| {
        next = seq + 1;
        part(status, &kind, seq, data, end)
    });
    if let Err(e) = done {
        eprintln!("kompanion-runner: an answer of Ollama was cut off: {e}");
        let _ = send_broken(&to_server, s, &ask.id, next);
    }
}

/// One piece of the answer. Ok(false): nobody listens any more (the user stopped it). The number lets the server drop a
/// piece it has already, so a piece can be sent again when the connection failed.
#[allow(clippy::too_many_arguments)]
fn send(agent: &ureq::Agent, s: &Server, id: &str, status: u16, kind: &str, seq: u64, data: &[u8], end: bool) -> Result<bool, String> {
    let mut last = String::new();
    for wait in [0, 1, 3, 8] {
        thread::sleep(Duration::from_secs(wait));
        let post = agent.post(format!("{}/{id}", s.url)).header("Authorization", &s.auth)
            .header("X-Status", status.to_string()).header("X-Type", kind).header("X-Seq", seq.to_string()).header("X-End", if end { "1" } else { "0" });
        match post.send(data) {
            Ok(_) => return Ok(true),
            Err(ureq::Error::StatusCode(404 | 410)) => return Ok(false),
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}

fn send_broken(agent: &ureq::Agent, s: &Server, id: &str, seq: u64) -> Result<(), String> {
    agent.post(format!("{}/{id}", s.url)).header("Authorization", &s.auth).header("X-Seq", seq.to_string()).header("X-Broken", "1")
        .send_empty().map(|_| ()).map_err(|e| e.to_string())
}
