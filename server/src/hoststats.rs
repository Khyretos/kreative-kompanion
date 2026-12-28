//! The Machines panel: this server's own stats (sampled on demand, never more
//! than once a second) and the stats that paired runners push for their PCs.
//!
//! Runners authenticate with a one-time token of which only the SHA-256 is
//! stored, push over HTTPS (no inbound ports on the PC), and are told how often
//! to report: every second while someone watches "Live", the owner's slider
//! setting while the tab is open, and once a minute otherwise.

use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
};
use machine_stats::{Sampler, Snapshot};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    AppState,
    auth::User,
    error::{ApiError, ApiResult},
    events::Event,
    util,
};

/// HOST-01: the paired computer whose name is the server's [machine_name] (case and spaces ignored).
pub fn host_of(names: &[&str], machine_name: Option<&str>) -> Option<usize> {
    let host = machine_name.map(str::trim).filter(|n| !n.is_empty())?;
    names.iter().position(|n| n.trim().eq_ignore_ascii_case(host))
}

const SAMPLES: usize = 60;
/// Never sample (or accept runner reports) faster than this.
const MIN_INTERVAL: Duration = Duration::from_secs(1);
/// How often a runner reports when nobody has the Machines tab open. A report also collects the
/// queued jobs, so this is how long a new grant waits before the computer applies it (60 s felt
/// like the grant never came; restarting the app was quicker).
const IDLE_INTERVAL: u32 = 5;
/// How often a computer's last_seen is written to the database. Everything that reads it looks
/// back 90 seconds or more, and every write waits for the database's only write lock.
const SEEN_EVERY: Duration = Duration::from_secs(15);
const SERVER_ID: &str = "server";

#[derive(Default)]
struct History {
    cpu: VecDeque<f64>,
    watts: VecDeque<f64>,
}

impl History {
    fn push(&mut self, s: &Snapshot) {
        if let Some(c) = s.cpu {
            self.cpu.push_back(c);
        }
        let w: f64 = s.gpus.iter().filter_map(|g| g.watts).sum();
        if s.gpus.iter().any(|g| g.watts.is_some()) {
            self.watts.push_back((w * 10.0).round() / 10.0);
        }
        for q in [&mut self.cpu, &mut self.watts] {
            while q.len() > SAMPLES {
                q.pop_front();
            }
        }
    }
}

struct Local {
    sampler: Sampler,
    snap: Option<Snapshot>,
    at: Option<Instant>,
    at_iso: Option<String>,
    history: History,
    helper: HelperCache,
}

struct Remote {
    #[allow(dead_code)] // kept for per-user cleanup
    user_id: String,
    snap: Snapshot,
    at: Instant,
    at_iso: String,
    /// The interval the runner was last told to use.
    interval: u32,
    /// The runner's version from its last report (None for runners before 0.4.5).
    version: Option<String>,
    /// When last_seen was last written to the database (None: not since this server started).
    seen_saved: Option<Instant>,
    history: History,
}

/// A GPU reading for the M6 ledger: (None for this server or the remote machine id, PCI
/// slot, used GB, total GB, watts).
pub type GpuReading = (Option<String>, String, Option<f64>, Option<f64>, Option<f64>);

pub struct HostStats {
    local: Mutex<Local>,
    remote: Mutex<HashMap<String, Remote>>,
    /// Users with the Machines tab open on "Live", until when.
    watchers: Mutex<HashMap<String, Instant>>,
    /// Users with the Machines tab open on a slower setting: (until, seconds).
    viewers: Mutex<HashMap<String, (Instant, u32)>>,
}

impl Default for HostStats {
    fn default() -> Self {
        // In the container, /host/os-release names the host's OS; /proc and
        // /sys already show the host.
        HostStats {
            local: Mutex::new(Local {
                sampler: Sampler::new("/", "/"),
                snap: None,
                at: None,
                at_iso: None,
                history: History::default(),
                helper: HelperCache::default(),
            }),
            remote: Mutex::default(),
            watchers: Mutex::default(),
            viewers: Mutex::default(),
        }
    }
}

/// Per-GPU numbers from kompanion-gpu-helper (a tiny service on the host, see
/// gpu-helper/), when its socket is mounted. Without it, the container only sees
/// its own processes.
fn read_helper() -> Option<Vec<Value>> {
    use std::io::Read;
    let s = std::os::unix::net::UnixStream::connect("/host-gpu/stats.sock").ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_millis(300)));
    let mut text = String::new();
    s.take(256 * 1024).read_to_string(&mut text).ok()?;
    serde_json::from_str(&text).ok()
}

/// The last good helper numbers per PCI slot, so a slow or missed read never
/// drops a bar: up to 5 s old they count as current, up to 60 s they are shown
/// as stale, older ones are dropped.
#[derive(Default)]
struct HelperCache {
    by_slot: HashMap<String, (Instant, Vec<machine_stats::gpu::Engine>, Option<f64>)>,
}

impl HelperCache {
    fn apply(&mut self, snap: &mut Snapshot, fresh: Option<&[Value]>, now: Instant) {
        for u in fresh.unwrap_or_default() {
            let Some(slot) = u["pciSlot"].as_str() else { continue };
            let engines = u["engines"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|e| {
                            Some(machine_stats::gpu::Engine { name: e["name"].as_str()?.chars().take(40).collect(), busy: e["busy"].as_f64()?.clamp(0.0, 1.0) })
                        })
                        .take(16)
                        .collect()
                })
                .unwrap_or_default();
            let vram = u["vramUsedBytes"].as_u64().map(|b| (b as f64 / 1024f64.powi(3) * 10.0).round() / 10.0);
            self.by_slot.insert(slot.to_string(), (now, engines, vram));
        }
        self.by_slot.retain(|_, (at, _, _)| now.duration_since(*at) <= Duration::from_secs(60));
        for g in &mut snap.gpus {
            let Some((at, engines, vram)) = self.by_slot.get(&g.pci_slot) else { continue };
            if !engines.is_empty() {
                g.engines = engines.clone();
            }
            if vram.is_some() {
                g.vram_used_gb = *vram;
            }
            g.stale = now.duration_since(*at) > Duration::from_secs(5);
        }
    }
}

fn uptime_text(secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, secs % 86_400 / 3_600, secs % 3_600 / 60);
    if d > 0 { format!("{d} d {h} h") } else { format!("{h} h {m} min") }
}

/// The newest runner version this server ships for a machine's system (from the files in `dir`): the Windows build for a machine whose os starts with "Windows", the Linux build otherwise, e.g. "0.4.5".
fn latest_runner_in(dir: &std::path::Path, os: &str) -> Option<String> {
    let suffix = if os.starts_with("Windows") { crate::pairing::RUNNER_WINDOWS } else { crate::pairing::RUNNER_LINUX };
    let p = crate::pairing::newest_runner_for(dir, suffix)?;
    let name = p.file_name()?.to_str()?;
    Some(name.strip_prefix("kompanion-runner-")?.strip_suffix(suffix)?.to_string())
}

/// The newest runner version shipped in /dist for this system.
fn latest_runner(os: &str) -> Option<String> {
    latest_runner_in(std::path::Path::new("/dist"), os)
}

/// A snapshot in the shape the web app's Machines panel shows.
fn view(id: &str, name: &str, s: &Snapshot, h: &History, online: bool, sampled_at: &str, labels: &HashMap<String, String>, runner: Option<&str>) -> Value {
    let os = if s.os == "Linux" || s.os.is_empty() { "Linux".to_string() } else { s.os.clone() };
    json!({
        "id": id, "name": name, "os": os, "online": online, "runnerVersion": runner, "runnerLatest": latest_runner(&os),
        "cpu": s.cpu.or(h.cpu.back().copied()).unwrap_or(0.0),
        "cpuCount": s.cpu_count,
        "ramUsedGb": s.ram_used_gb, "ramTotalGb": s.ram_total_gb,
        "diskUsedGb": s.disk_used_gb, "diskTotalGb": s.disk_total_gb, "ollama": s.ollama,
        "gpus": s.gpus.iter().map(|g| {
            let mut v = serde_json::to_value(g).unwrap_or(Value::Null);
            if let Some(o) = v.as_object_mut() {
                o.insert("use".into(), json!(labels.get(&g.pci_slot).cloned().unwrap_or_default()));
            }
            v
        }).collect::<Vec<_>>(),
        "kompanionShare": 0.0,
        "busy": format!("up {}, load {:.2}", uptime_text(s.uptime_secs), s.load1),
        "history": h.cpu, "historyKind": "cpu", "powerHistory": h.watts,
        "sampledAt": sampled_at,
    })
}

impl HostStats {
    /// This server, sampled now unless the last sample is under a second old.
    fn local_view(&self, state: &AppState) -> Value {
        let mut l = self.local.lock().unwrap();
        if l.at.is_none_or(|t| t.elapsed() >= MIN_INTERVAL) {
            let mut snap = l.sampler.sample();
            let fresh = read_helper();
            l.helper.apply(&mut snap, fresh.as_deref(), Instant::now());
            l.history.push(&snap);
            l.snap = Some(snap);
            l.at = Some(Instant::now());
            l.at_iso = Some(util::now());
        }
        let name = state.config.machine_name.as_deref().unwrap_or("This server");
        match &l.snap {
            Some(s) => view(SERVER_ID, name, s, &l.history, true, l.at_iso.as_deref().unwrap_or(""), &state.config.gpu_labels, None),
            None => json!({ "id": SERVER_ID, "name": name, "online": true }),
        }
    }

    /// GPU-01: whether a game runs on a paired computer (None without a report in the last 2 min).
    pub fn gaming(&self, machine_id: &str) -> Option<bool> {
        self.remote.lock().unwrap().get(machine_id).filter(|r| r.at.elapsed() < Duration::from_secs(120)).and_then(|r| r.snap.gaming)
    }

    /// A paired computer's runner version from its last report.
    pub fn runner_version(&self, machine_id: &str) -> Option<String> {
        self.remote.lock().unwrap().get(machine_id).and_then(|r| r.version.clone())
    }

    /// PROJ-OVERVIEW: the operating system a computer last reported; None when unknown.
    pub fn os(&self, machine_id: &str) -> Option<String> {
        self.remote.lock().unwrap().get(machine_id).filter(|r| !r.snap.os.is_empty()).map(|r| r.snap.os.clone())
    }

    /// Measured VRAM per GPU for the M6 ledger: (None for this server or the remote machine
    /// id, PCI slot, used GB, total GB). This server is sampled now if its sample is old.
    pub fn gpu_vram(&self, state: &AppState) -> Vec<GpuReading> {
        let _ = self.local_view(state);
        let mut out: Vec<_> = self.local.lock().unwrap().snap.iter()
            .flat_map(|s| s.gpus.iter().map(|g| (None, g.pci_slot.clone(), g.vram_used_gb, g.vram_total_gb, g.watts)))
            .collect();
        for (id, r) in self.remote.lock().unwrap().iter() {
            out.extend(r.snap.gpus.iter().map(|g| (Some(id.clone()), g.pci_slot.clone(), g.vram_used_gb, g.vram_total_gb, g.watts)));
        }
        out
    }

    /// Every GPU as its computer last reported it: (None for this server or the remote machine id, the GPU).
    pub fn gpu_cards(&self, state: &AppState) -> Vec<(Option<String>, machine_stats::GpuStats)> {
        let _ = self.local_view(state);
        let mut out: Vec<_> = self.local.lock().unwrap().snap.iter().flat_map(|s| s.gpus.iter().map(|g| (None, g.clone()))).collect();
        for (id, r) in self.remote.lock().unwrap().iter() {
            out.extend(r.snap.gpus.iter().map(|g| (Some(id.clone()), g.clone())));
        }
        out
    }

    /// Free host RAM in GB per machine for the M6 scheduler: (None for this server or the
    /// remote machine id, free GB).
    pub fn ram_free(&self, state: &AppState) -> Vec<(Option<String>, f64)> {
        let _ = self.local_view(state);
        let mut out: Vec<_> = self.local.lock().unwrap().snap.iter().map(|s| (None, s.ram_total_gb - s.ram_used_gb)).collect();
        for (id, r) in self.remote.lock().unwrap().iter() {
            out.push((Some(id.clone()), r.snap.ram_total_gb - r.snap.ram_used_gb));
        }
        out
    }

    /// Total host RAM in GB per machine (STU-C3), keyed like `ram_free`.
    pub fn ram_total(&self, state: &AppState) -> Vec<(Option<String>, f64)> {
        let _ = self.local_view(state);
        let mut out: Vec<_> = self.local.lock().unwrap().snap.iter().map(|s| (None, s.ram_total_gb)).collect();
        for (id, r) in self.remote.lock().unwrap().iter() {
            out.push((Some(id.clone()), r.snap.ram_total_gb));
        }
        out
    }

    /// Everything `user_id` may see: this server plus their own paired PCs.
    async fn views(&self, state: &AppState, user_id: &str) -> ApiResult<Vec<Value>> {
        let local = self.local_view(state);
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT id, name FROM machines WHERE user_id = ? ORDER BY created_at")
            .bind(user_id)
            .fetch_all(&state.db)
            .await?;
        let host = host_of(&rows.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>(), state.config.machine_name.as_deref());
        let mut out = Vec::new();
        if host.is_none() {
            out.push(local.clone());
        }
        let remote = self.remote.lock().unwrap();
        for (i, (id, name)) in rows.into_iter().enumerate() {
            let r = remote.get(&id);
            let online = r.is_some_and(|r| r.at.elapsed() < Duration::from_secs(3 * r.interval.max(1) as u64 + 5));
            if host == Some(i) {
                let mut v = local.clone();
                v["id"] = json!(id);
                v["name"] = json!(name);
                v["isServer"] = json!(true);
                v["online"] = json!(online);
                v["runnerVersion"] = json!(r.and_then(|r| r.version.clone()));
                v["ollama"] = json!(r.and_then(|r| r.snap.ollama.clone()));
                out.insert(0, v);
                continue;
            }
            match r {
                Some(r) => {
                    let labels = HashMap::new();
                    out.push(view(&id, &name, &r.snap, &r.history, online, &r.at_iso, &labels, r.version.as_deref()));
                }
                None => out.push(json!({ "id": id, "name": name, "os": "", "online": false, "cpu": 0.0,
                    "ramUsedGb": 0.0, "ramTotalGb": 0.0, "gpus": [], "kompanionShare": 0.0, "history": [] })),
            }
        }
        Ok(out)
    }

    /// Keeps `user_id` on the live feed for the next 15 seconds.
    pub fn watch(&self, user_id: &str) {
        self.watchers.lock().unwrap().insert(user_id.into(), Instant::now() + Duration::from_secs(15));
    }

    /// How often `user_id`'s runners should report right now.
    fn interval_for(&self, user_id: &str) -> u32 {
        if self.watchers.lock().unwrap().get(user_id).is_some_and(|t| *t > Instant::now()) {
            return 1;
        }
        match self.viewers.lock().unwrap().get(user_id) {
            Some((until, secs)) if *until > Instant::now() => (*secs).clamp(1, 300),
            _ => IDLE_INTERVAL,
        }
    }

    /// Every second, while anyone watches live: sample and push to them.
    pub fn spawn_live(state: AppState) {
        crate::util::supervise("machine-stats", move || { let state = state.clone(); async move {
            let mut tick = tokio::time::interval(MIN_INTERVAL);
            loop {
                tick.tick().await;
                let users: Vec<String> = {
                    let mut w = state.host.watchers.lock().unwrap();
                    w.retain(|_, until| *until > Instant::now());
                    w.keys().cloned().collect()
                };
                for u in users {
                    if let Ok(machines) = state.host.views(&state, &u).await {
                        state.bus.send(&u, Event::Machines { machines });
                    }
                }
            }
        } });
    }
}

// ---- Web app endpoints ----

pub async fn list(State(s): State<AppState>, Extension(u): Extension<User>) -> ApiResult<Json<Vec<Value>>> {
    let refresh: Option<(i64,)> = sqlx::query_as("SELECT machines_refresh FROM users WHERE id = ?")
        .bind(&u.id)
        .fetch_optional(&s.db)
        .await?;
    let secs = refresh.map_or(5, |r| r.0.clamp(1, 300) as u32);
    s.host
        .viewers
        .lock()
        .unwrap()
        .insert(u.id.clone(), (Instant::now() + Duration::from_secs(2 * secs as u64 + 10), secs));
    Ok(Json(s.host.views(&s, &u.id).await?))
}

/// Heartbeat from a Machines tab set to "Live".
pub async fn live(State(s): State<AppState>, Extension(u): Extension<User>) -> StatusCode {
    s.host.watch(&u.id);
    StatusCode::NO_CONTENT
}

#[derive(Deserialize)]
pub struct NewMachine {
    name: String,
}

/// Pairs a new PC: returns its id and a token that is shown only this once.
pub async fn create(
    State(s): State<AppState>,
    Extension(u): Extension<User>,
    Json(b): Json<NewMachine>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let name: String = b.name.trim().chars().take(60).collect();
    if name.is_empty() {
        return Err(ApiError::BadRequest("Give the computer a name.".into()));
    }
    let id = util::new_id();
    let token = format!("kkr_{}", util::random_token());
    sqlx::query("INSERT INTO machines (id, user_id, name, token_hash, created_at) VALUES (?, ?, ?, ?, ?)")
        .bind(&id)
        .bind(&u.id)
        .bind(&name)
        .bind(util::sha256_hex(&token))
        .bind(util::now())
        .execute(&s.db)
        .await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "name": name, "token": token }))))
}

pub async fn delete(
    State(s): State<AppState>,
    Extension(u): Extension<User>,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let done = sqlx::query("DELETE FROM machines WHERE id = ? AND user_id = ?")
        .bind(&id)
        .bind(&u.id)
        .execute(&s.db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    s.host.remote.lock().unwrap().remove(&id);
    crate::providers_admin::load(&s).await; // PC-MODELS: its models went with it
    Ok(StatusCode::NO_CONTENT)
}

// ---- Runner endpoint (bearer token, no cookie) ----

fn finite(v: Option<f64>) -> bool {
    v.is_none_or(|x| x.is_finite() && (0.0..1e7).contains(&x))
}

fn valid(s: &Snapshot) -> bool {
    s.gpus.len() <= 16
        && s.os.len() <= 120
        && s.ollama.as_ref().is_none_or(|v| v.len() <= 40)
        && finite(s.cpu)
        && s.cpu.is_none_or(|c| c <= 1.0)
        && [s.ram_used_gb, s.ram_total_gb, s.disk_used_gb, s.disk_total_gb, s.load1].iter().all(|x| finite(Some(*x)))
        && s.gpus.iter().all(|g| {
            g.name.len() <= 120
                && g.pci_slot.len() <= 40
                && g.driver.len() <= 40
                && [g.load, g.vram_used_gb, g.vram_total_gb, g.watts, g.temp_c, g.core_mhz, g.mem_mhz, g.fan_rpm,
                    g.core_max_mhz, g.power_cap_w]
                    .into_iter()
                    .all(finite)
                && g.engines.len() <= 16
                && g.engines.iter().all(|e| e.name.len() <= 40 && (0.0..=1.0).contains(&e.busy))
        })
}

/// Whether this report writes last_seen: the first one, a new runner version, or SEEN_EVERY passed.
fn seen_due(saved: Option<Instant>, old_version: Option<&str>, version: Option<&str>, now: Instant) -> bool {
    match saved {
        None => true,
        Some(t) => version.is_some_and(|v| old_version != Some(v)) || now.duration_since(t) >= SEEN_EVERY,
    }
}

/// Writes last_seen and the runner version; false (and a line in the log) when the database is busy.
async fn save_seen(db: &sqlx::SqlitePool, id: &str, version: Option<&str>) -> bool {
    let res = sqlx::query("UPDATE machines SET last_seen = ?, runner_version = COALESCE(?, runner_version) WHERE id = ?")
        .bind(util::now())
        .bind(version)
        .bind(id)
        .execute(db)
        .await;
    match res {
        Ok(_) => true,
        Err(e) => {
            tracing::warn!(machine = %id, error = %e, "last_seen not saved, trying again at the next report");
            false
        }
    }
}

/// A runner reports its PC's stats; the answer tells it when to report next.
pub async fn report(
    State(s): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(snap): Json<Snapshot>,
) -> ApiResult<Json<Value>> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(ApiError::Unauthorized)?;
    let row: Option<(String,)> = sqlx::query_as("SELECT user_id FROM machines WHERE id = ? AND token_hash = ?")
        .bind(&id)
        .bind(util::sha256_hex(token.trim()))
        .fetch_optional(&s.db)
        .await?;
    s.throttle.check(&format!("runner:{id}"))?;
    let Some((user_id,)) = row else {
        s.throttle.fail(&format!("runner:{id}"));
        return Err(ApiError::Unauthorized);
    };
    if !valid(&snap) {
        return Err(ApiError::BadRequest("Those stats don't look right.".into()));
    }
    let interval = s.host.interval_for(&user_id);
    let version: Option<String> = headers.get("x-kompanion-runner").and_then(|v| v.to_str().ok()).map(|v| v.chars().take(20).collect());
    let due = {
        let mut remote = s.host.remote.lock().unwrap();
        if let Some(r) = remote.get(&id)
            && r.at.elapsed() < MIN_INTERVAL - Duration::from_millis(100)
        {
            return Err(ApiError::TooMany);
        }
        if !remote.contains_key(&id) {
            // First report since start: say which GPU fields arrive (no values).
            for g in &snap.gpus {
                tracing::info!(machine = %id, gpu = %g.name, driver = %g.driver,
                    load = g.load.is_some(), vram = g.vram_total_gb.is_some(), watts = g.watts.is_some(),
                    temp = g.temp_c.is_some(), "runner GPU fields");
            }
        }
        let old = remote.remove(&id);
        let seen_saved = old.as_ref().and_then(|r| r.seen_saved);
        let due = seen_due(seen_saved, old.as_ref().and_then(|r| r.version.as_deref()), version.as_deref(), Instant::now());
        let mut history = old.map(|r| r.history).unwrap_or_default();
        history.push(&snap);
        remote.insert(id.clone(), Remote { user_id, snap, at: Instant::now(), at_iso: util::now(), interval, history, version: version.clone(), seen_saved });
        due
    };
    // The reading is already kept in memory, so a busy database must not fail the report.
    if due
        && save_seen(&s.db, &id, version.as_deref()).await
        && let Some(r) = s.host.remote.lock().unwrap().get_mut(&id)
    {
        r.seen_saved = Some(Instant::now());
    }
    let jobs = crate::access::take_jobs(&s.db, &id).await.unwrap_or_default();
    // While an agent works on this computer, report every second so each step runs quickly:
    // a step in flight, a task running here, or a step in the last 2 minutes (the model
    // thinks between steps; without this the next job waited for a 60 s report).
    let recent = util::minutes_ago(2);
    let busy: Option<(i64,)> = sqlx::query_as(
        "SELECT 1 FROM pc_actions WHERE machine_id = ?1
           AND (state IN ('pending', 'approved', 'always', 'granting', 'running') OR created_at > ?2)
         UNION ALL SELECT 1 FROM tasks WHERE machine_id = ?1 AND state = 'running'
         LIMIT 1",
    )
    .bind(&id)
    .bind(&recent)
    .fetch_optional(&s.db)
    .await
    .unwrap_or(None);
    // GPU-04: computers with a managed studio report more often (Studio off within 30 s).
    let interval = if busy.is_some() || !jobs.is_empty() { 1 } else { crate::gpus::gaming::report_interval(&id, interval) };
    // PC-MODELS: whether this computer should fetch questions for its models.
    let models = s.providers().iter().any(|p| p.machine_id.as_deref() == Some(id.as_str()));
    Ok(Json(json!({ "interval": interval, "jobs": jobs, "models": models })))
}

#[cfg(test)]
mod tests {
    #[test]
    fn latest_runner_follows_the_machines_system() {
        let dir = std::env::temp_dir().join(format!("kk-latest-runner-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for n in [
            "kompanion-runner-0.6.1-x86_64-linux-musl",
            "kompanion-runner-0.6.2-x86_64-windows-gnu.exe",
            "kompanion-runner-0.6.2-x86_64-windows-gnu.exe.sha256",
        ] {
            std::fs::write(dir.join(n), "x").unwrap();
        }
        assert_eq!(latest_runner_in(&dir, "Windows").as_deref(), Some("0.6.2"));
        assert_eq!(latest_runner_in(&dir, "Windows 10.0.19045").as_deref(), Some("0.6.2"));
        assert_eq!(latest_runner_in(&dir, "Linux").as_deref(), Some("0.6.1"));
        assert_eq!(latest_runner_in(&dir, "CachyOS").as_deref(), Some("0.6.1"));
        assert_eq!(latest_runner_in(&dir, "").as_deref(), Some("0.6.1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    use super::*;

    #[test]
    fn rejects_nonsense() {
        let mut s = Sampler::new("/", "/").sample();
        assert!(valid(&s));
        s.cpu = Some(f64::NAN);
        assert!(!valid(&s));
        s.cpu = Some(0.5);
        s.os = "x".repeat(500);
        assert!(!valid(&s));
    }

    #[test]
    fn helper_cache_keeps_bars_between_samples() {
        let mut gpu = machine_stats::gpu::GpuStats::default();
        gpu.pci_slot = "0000:10:00.0".to_string();
        let snap = Snapshot { gpus: vec![gpu], ..Default::default() };

        let t0 = Instant::now();
        let full_sample: Vec<Value> = serde_json::from_value(serde_json::json!([{
            "pciSlot": "0000:10:00.0",
            "engines": [{"name": "render", "busy": 0.5}],
            "vramUsedBytes": 2147483648u64
        }])).unwrap();

        let mut cache = HelperCache::default();

        // t0: full sample -> Some(2.0), !stale
        let mut s = snap.clone();
        cache.apply(&mut s, Some(full_sample.as_slice()), t0);
        assert_eq!(s.gpus[0].vram_used_gb, Some(2.0));
        assert!(!s.gpus[0].stale);

        // t0+1s: None -> keep
        let mut s = snap.clone();
        cache.apply(&mut s, None, t0 + Duration::from_secs(1));
        assert_eq!(s.gpus[0].vram_used_gb, Some(2.0));
        assert!(!s.gpus[0].stale);

        // t0+2s: full -> update
        let mut s = snap.clone();
        cache.apply(&mut s, Some(full_sample.as_slice()), t0 + Duration::from_secs(2));
        assert_eq!(s.gpus[0].vram_used_gb, Some(2.0));
        assert!(!s.gpus[0].stale);

        // t0+3s: None -> keep
        let mut s = snap.clone();
        cache.apply(&mut s, None, t0 + Duration::from_secs(3));
        assert_eq!(s.gpus[0].vram_used_gb, Some(2.0));
        assert!(!s.gpus[0].stale);

        // t0+9s: None -> stale but still Some(2.0)
        let mut s = snap.clone();
        cache.apply(&mut s, None, t0 + Duration::from_secs(9));
        assert_eq!(s.gpus[0].vram_used_gb, Some(2.0));
        assert!(s.gpus[0].stale);

        // t0+70s: None -> dropped (vram_used_gb == None)
        let mut s = snap.clone();
        cache.apply(&mut s, None, t0 + Duration::from_secs(70));
        assert_eq!(s.gpus[0].vram_used_gb, None);
    }
}

#[cfg(test)]
#[path = "hoststats_host_tests.rs"]
mod host_tests;

#[cfg(test)]
#[path = "hoststats_seen_tests.rs"]
mod seen_tests;
