//! MCP-ADD: runs an allowed local MCP server and talks to it over stdin and stdout, one JSON-RPC message per line.
//! It stays open between calls, because many servers keep something open (a browser page, a database).
//! (Claude wrote this after three failed model drafts.)
use crate::programs::{self, Program};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

struct Open {
    program: Program,
    child: Child,
    /// A thread writes: a program that hangs reads nothing, and a long question then fills the pipe.
    stdin: Sender<String>,
    lines: Receiver<Value>,
    /// The last of what it wrote to stderr, for the message when it stops.
    said: Arc<Mutex<String>>,
    next: u64,
    used: Instant,
}

impl Drop for Open {
    fn drop(&mut self) {
        // Its whole group: npx and uvx start the real server as a child.
        crate::proc::kill_group(self.child.id());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `Answer`: the server said no, and works. `Broken`: the program is of no use any more.
enum Failed {
    Answer(String),
    Broken(String),
}

type Shared = Arc<Mutex<Open>>;
static OPEN: Mutex<Option<HashMap<String, Shared>>> = Mutex::new(None);

/// One look-and-start at a time per program: two first questions at once must not start it twice.
static STARTING: Mutex<Option<HashMap<String, Arc<Mutex<()>>>>> = Mutex::new(None);

/// A thread that panicked must not make every later call fail.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn last(text: &str, n: usize) -> String {
    text.chars().skip(text.chars().count().saturating_sub(n)).collect()
}

/// Windows finds npx only as npx.cmd, so the name is looked up in PATH there; other systems do that themselves.
fn full_name(name: &str) -> std::path::PathBuf {
    let plain = Path::new(name);
    if cfg!(windows) && plain.extension().is_none() && plain.components().count() == 1 {
        let dirs = std::env::var_os("PATH").unwrap_or_default();
        for dir in std::env::split_paths(&dirs) {
            if let Some(found) = ["exe", "cmd", "bat"].iter().map(|x| dir.join(name).with_extension(x)).find(|f| f.is_file()) {
                return found;
            }
        }
    }
    plain.to_path_buf()
}

fn start(p: &Program) -> Result<Open, String> {
    let keys = match &p.env_file {
        Some(f) => programs::env_in(&std::fs::read_to_string(f).map_err(|e| format!("cannot read {f}: {e}"))?),
        None => vec![],
    };
    let mut cmd = Command::new(full_name(&p.argv[0]));
    cmd.args(&p.argv[1..]).envs(keys).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(folder) = &p.folder {
        cmd.current_dir(folder);
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let mut child = cmd.spawn().map_err(|e| format!("could not start {}: {e}", p.argv[0]))?;
    let (Some(mut pipe), Some(out), Some(mut err)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
        return Err("the program has no input or output".into());
    };
    let (stdin, to_write) = channel::<String>();
    std::thread::spawn(move || {
        for line in to_write {
            if pipe.write_all(line.as_bytes()).and_then(|()| pipe.flush()).is_err() {
                break;
            }
        }
    });
    let (send, lines) = channel();
    std::thread::spawn(move || {
        // As bytes: a stray line that is not UTF-8 (a Windows code page) is skipped like any other line that is no answer.
        for line in BufReader::new(out).split(b'\n').map_while(Result::ok) {
            if let Ok(v @ Value::Object(_)) = serde_json::from_slice(&line)
                && send.send(v).is_err()
            {
                break;
            }
        }
    });
    let said = Arc::new(Mutex::new(String::new()));
    let keep = said.clone();
    std::thread::spawn(move || {
        let mut block = [0u8; 4096];
        while let Ok(n @ 1..) = err.read(&mut block) {
            let mut s = lock(&keep);
            s.push_str(&String::from_utf8_lossy(&block[..n]));
            *s = last(&s, 2000);
        }
    });
    let mut open = Open { program: p.clone(), child, stdin, lines, said, next: 0, used: Instant::now() };
    let hello = json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "kompanion", "version": env!("CARGO_PKG_VERSION")}});
    // The first start of npx or uvx downloads the server.
    open.ask("initialize", hello, Duration::from_secs(150)).map_err(|e| match e {
        Failed::Answer(m) | Failed::Broken(m) => m,
    })?;
    open.write(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
    Ok(open)
}

impl Open {
    fn write(&mut self, v: &Value) -> Result<(), String> {
        self.stdin.send(format!("{v}\n")).map_err(|_| self.why())
    }

    fn why(&self) -> String {
        std::thread::sleep(Duration::from_millis(100)); // its last words may still be on their way
        let said = last(lock(&self.said).trim(), 600);
        if said.is_empty() { "the program stopped".into() } else { format!("the program stopped: {said}") }
    }

    fn ask(&mut self, method: &str, params: Value, wait: Duration) -> Result<Value, Failed> {
        self.next += 1;
        let id = self.next;
        let end = Instant::now() + wait;
        self.write(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).map_err(Failed::Broken)?;
        loop {
            let v = match self.lines.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(v) => v,
                Err(RecvTimeoutError::Timeout) => return Err(Failed::Broken(format!("the program did not answer in {} s", wait.as_secs()))),
                Err(RecvTimeoutError::Disconnected) => return Err(Failed::Broken(self.why())),
            };
            if v.get("method").is_some() {
                // A question of the server (its roots, a model): Kompanion has none of these. Without an id it is news.
                if let Some(theirs) = v.get("id") {
                    let no = if v["method"] == "ping" {
                        json!({"jsonrpc": "2.0", "id": theirs, "result": {}})
                    } else {
                        json!({"jsonrpc": "2.0", "id": theirs, "error": {"code": -32601, "message": "not supported"}})
                    };
                    let _ = self.write(&no);
                }
            } else if v["id"] == id {
                return match v.get("error") {
                    Some(e) => Err(Failed::Answer(e["message"].as_str().map_or_else(|| e.to_string(), String::from))),
                    None => Ok(v["result"].clone()),
                };
            }
        }
    }
}

/// Asks an allowed program one thing; it is started when it is not open. The list is read on every call, so a program
/// that was taken back, or got another command, never runs again as it was.
pub fn ask(file: &Path, id: &str, method: &str, params: Value, wait: Duration) -> Result<Value, String> {
    loop {
        // Again after a wait: the user may have taken it back, or allowed another command.
        let program = programs::find(file, id).inspect_err(|_| stop(id))?;
        let open = the_open_one(id, &program)?;
        let mut o = lock(&open);
        // It broke while this question waited for its turn: a new one answers.
        if !lock(&OPEN).get_or_insert_default().get(id).is_some_and(|x| Arc::ptr_eq(x, &open)) {
            continue;
        }
        // The first start can take minutes: what was taken back or changed meanwhile gets no question any more.
        if programs::find(file, id).ok().as_ref() != Some(&program) {
            drop(o);
            stop(id);
            continue;
        }
        o.used = Instant::now();
        let answer = o.ask(method, params, wait);
        o.used = Instant::now();
        return answer.map_err(|e| match e {
            Failed::Answer(m) => m,
            Failed::Broken(m) => {
                // Off the list before the next question gets its turn, and only this one.
                let mut all = lock(&OPEN);
                let all = all.get_or_insert_default();
                if all.get(id).is_some_and(|x| Arc::ptr_eq(x, &open)) {
                    all.remove(id);
                }
                m
            }
        });
    }
}

fn the_open_one(id: &str, program: &Program) -> Result<Shared, String> {
    let gate = lock(&STARTING).get_or_insert_default().entry(id.to_string()).or_default().clone();
    let _turn = lock(&gate);
    let open = lock(&OPEN).get_or_insert_default().get(id).cloned();
    if let Some(o) = open.filter(|o| lock(o).program == *program) {
        return Ok(o);
    }
    stop(id);
    let new = Arc::new(Mutex::new(start(program)?));
    lock(&OPEN).get_or_insert_default().insert(id.to_string(), new.clone());
    Ok(new)
}

/// Closes a program; the next question starts it again.
pub fn stop(id: &str) {
    let gone = lock(&OPEN).get_or_insert_default().remove(id);
    drop(gone); // outside the lock: ending a program can take a moment
}

/// Closes the programs nobody used for this long. One that is answering stays.
pub fn stop_unused(after: Duration) {
    let mut gone = Vec::new();
    lock(&OPEN).get_or_insert_default().retain(|_, o| {
        let old = o.try_lock().is_ok_and(|o| o.used.elapsed() >= after);
        if old {
            gone.push(o.clone());
        }
        !old
    });
}

#[cfg(test)]
#[path = "mcpprog_tests.rs"]
mod tests;
