//! kompanion-runner: reports this PC's stats to a Kreative Kompanion server.
//! Outbound HTTPS only; nothing listens on this machine.
//!
//! Config (default `~/.config/kompanion-runner/config.toml`, or the path given
//! as the first argument):
//!
//! ```toml
//! server = "https://kompanion.kreative-kompas.com"
//! machine_id = "…"                 # from pairing
//! token_file = "~/.config/kompanion-runner/token"   # file with the token, mode 600
//! grants_file = "~/.config/kompanion-runner/grants.json"
//! ```

mod grants;
mod browse;
mod shield;
mod tasktree;
mod pullreq;
mod programs;
mod mcpprog;
mod modelparts;
mod models;
mod tools;
mod proc;
mod edit;
mod systools;
mod sysinfo;
mod setup;
mod ask;
mod gpuapps;
mod selfupdate;
mod platform;
mod winsetup;

use machine_stats::Sampler;
use serde::Deserialize;
use std::{fs, path::PathBuf, thread, time::{Duration, SystemTime, UNIX_EPOCH}};

#[derive(Deserialize)]
struct Config {
    server: String,
    machine_id: String,
    token_file: String,
    #[serde(default = "default_grants")]
    grants_file: String,
    /// GPU-01: studio app name -> its container name (`[gpu_apps]` in config.toml).
    #[serde(default)]
    gpu_apps: std::collections::BTreeMap<String, String>,
    /// PC-MODELS: the address of Ollama when it is not the usual one on this computer.
    #[serde(default)]
    ollama: Option<String>,
}

fn default_grants() -> String {
    platform::config_dir().map(|d| d.join("grants.json").to_string_lossy().into_owned()).unwrap_or_default()
}

/// `config.toml` in the OS's config folder (`~/.config/kompanion-runner` or `%APPDATA%\kompanion-runner`).
fn default_config() -> PathBuf {
    platform::config_dir().map(|d| d.join("config.toml")).unwrap_or_else(|_| PathBuf::from("config.toml"))
}

fn expand(p: &str) -> PathBuf {
    platform::expand(p)
}

/// The current UTC time as RFC 3339 (`2026-10-03T22:20:40Z`), comparable as a string with the grant times.
fn now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
    let (y, m, d) = civil(secs.div_euclid(86_400));
    let t = secs.rem_euclid(86_400);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", t / 3600, t / 60 % 60, t % 60)
}

/// Days since 1970-01-01 to (year, month, day) (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// An HTTP agent with a time limit for the whole request; answers other than 2xx are errors.
pub(crate) fn agent(timeout: Option<Duration>) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(timeout).build().into()
}

fn post_result(
    agent: &ureq::Agent,
    base: &str,
    machine_id: &str,
    token: &str,
    body: serde_json::Value,
) {
    let url = format!("{}/api/machines/{}/results", base.trim_end_matches('/'), machine_id);
    if let Err(e) = agent.post(&url).header("Authorization", &format!("Bearer {token}")).send_json(body) {
        eprintln!("kompanion-runner: failed to post result: {e}");
    }
}

fn main() {
    // `kompanion-runner pair <server> <code>` and `kompanion-runner install-service`
    // (used by the one-line installer), `--version`.
    let args: Vec<String> = std::env::args().collect();
    let done = |r: Result<(), String>| -> ! {
        match r {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!("kompanion-runner: {e}");
                std::process::exit(1);
            }
        }
    };
    match args.get(1).map(String::as_str) {
        Some("pair") if args.len() == 4 => done(setup::pair(&args[2], &args[3])),
        Some("pair") => done(Err("usage: kompanion-runner pair <server> <code>".into())),
        Some("install-service") => done(setup::install_service()),
        Some("ask") if args.len() > 2 => {
            let cfg_path = default_config();
            let cfg: Config = match fs::read_to_string(&cfg_path).map_err(|e| e.to_string()).and_then(|t| toml::from_str(&t).map_err(|e| e.to_string())) {
                Ok(c) => c,
                Err(e) => done(Err(format!("can't read {}: {e} (pair this computer first)", cfg_path.display()))),
            };
            let token = fs::read_to_string(expand(&cfg.token_file)).map(|t| t.trim().to_string()).map_err(|e| format!("can't read the token: {e}"));
            done(token.and_then(|t| ask::ask(&cfg.server, &cfg.machine_id, &t, &args[2..].join(" "))))
        }
        Some("ask") => done(Err("usage: kompanion-runner ask <question>".into())),
        Some("--version") => {
            println!("kompanion-runner {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        _ => {}
    }

    let path = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(default_config);

    let cfg: Config = match fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| toml::from_str(&t).map_err(|e| e.to_string())) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("kompanion-runner: can't read {}: {e}", path.display());
            std::process::exit(2);
        }
    };

    let mut grants = match grants::Grants::load(&expand(&cfg.grants_file)) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("kompanion-runner: can't load grants: {e}");
            std::process::exit(2);
        }
    };

    let token = match fs::read_to_string(expand(&cfg.token_file)) {
        Ok(t) => t.trim().to_string(),
        Err(e) => {
            eprintln!("kompanion-runner: can't read the token file {}: {e}", cfg.token_file);
            std::process::exit(2);
        }
    };

    if !cfg.server.starts_with("https://") && !cfg.server.starts_with("http://localhost") && !cfg.server.starts_with("http://127.0.0.1") {
        eprintln!("kompanion-runner: the server must use https://");
        std::process::exit(2);
    }

    let _ = gpuapps::APPS.set(cfg.gpu_apps.clone());
    if let Some(o) = &cfg.ollama {
        let _ = models::OLLAMA.set(o.clone());
    }
    let base_url = cfg.server.trim_end_matches('/');
    let url = format!("{}/api/machines/{}/stats", base_url, cfg.machine_id);
    let agent = agent(Some(Duration::from_secs(15)));

    // Initial grant sync
    let _ = post_result(
        &agent,
        base_url,
        &cfg.machine_id,
        &token,
        serde_json::json!({
            "job_id": "grants",
            "ok": true,
            "output": "",
            "grants": grants.list
        }),
    );

    let mut sampler = Sampler::new("/", &platform::disk_root());
    sampler.sample(); // first CPU/GPU counters
    let mut interval = 5u64;
    let mut backoff = 0u64;

    // Running jobs by id: their stop flag (set by a cancel_job job).
    let running: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, std::sync::Arc<std::sync::atomic::AtomicBool>>>> = Default::default();

    // A self-update on Windows leaves the old program next to the new one.
    if let Ok(exe) = std::env::current_exe() {
        selfupdate::cleanup_old(&exe);
    }

    eprintln!("kompanion-runner: reporting to {}", cfg.server);
    loop {
        thread::sleep(Duration::from_secs(interval.max(1)));
        let mut snap = sampler.sample();
        // MCP-ADD: a program nobody asked anything for ten minutes is closed.
        mcpprog::stop_unused(Duration::from_secs(600));
        // GPU-01: the server switches this PC's studio apps off while a game runs.
        snap.ollama = models::version();
        snap.gaming = Some(gpuapps::game_running(std::path::Path::new("/proc")));
        match agent.post(&url).header("Authorization", &format!("Bearer {token}")).header("X-Kompanion-Runner", env!("CARGO_PKG_VERSION")).send_json(&snap) {
            Ok(mut resp) => {
                backoff = 0;
                if let Ok(v) = resp.body_mut().read_json::<serde_json::Value>() {
                    interval = v["interval"].as_u64().unwrap_or(60).clamp(1, 300);
                    models::switch(v["models"] == true, base_url, &cfg.machine_id, &token);

                    if let Some(jobs) = v["jobs"].as_array() {
                        for job_val in jobs {
                            let id = job_val["id"].as_str().unwrap_or("unknown");
                            let tool_val = &job_val["tool"];
                            let tool_name = tool_val["tool"].as_str().unwrap_or("");

                            let mut ok = false;
                            let mut output = String::new();
                            let mut refused = false;

                            match tool_name {
                                "add_grant" => {
                                    if let Ok(g) = serde_json::from_value::<grants::Grant>(tool_val["grant"].clone()) {
                                        match grants.add(g) {
                                            Ok(_) => { ok = true; output = "success".into(); }
                                            Err(e) => { output = format!("error: {e}"); }
                                        }
                                    } else {
                                        output = "invalid grant format".into();
                                    }
                                }
                                "revoke_grant" => {
                                    if let Some(target) = tool_val["target"].as_str() {
                                        grants.revoke(target);
                                        ok = true;
                                        output = "success".into();
                                    }
                                }
                                "self_update" => {
                                    // RUNNER-SYNC: download, verify and swap in the newest runner, report, then exit so systemd restarts it (Linux); on Windows it first schedules its logon task again (WIN-RESTART).
                                    let dl = crate::agent(Some(Duration::from_secs(300)));
                                    match std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| selfupdate::update_from_server(&dl, base_url, &exe)) {
                                        Ok(msg) => {
                                            post_result(&agent, base_url, &cfg.machine_id, &token, serde_json::json!({
                                                "job_id": id, "ok": true, "output": msg, "refused": false, "grants": grants.list
                                            }));
                                            #[cfg(windows)]
                                            setup::restart_task_later();
                                            std::process::exit(4);
                                        }
                                        Err(e) => output = format!("error: {e}"),
                                    }
                                }
                                "cancel_job" => {
                                    let target = tool_val["job"].as_str().unwrap_or("");
                                    match running.lock().unwrap().get(target) {
                                        Some(flag) => {
                                            flag.store(true, std::sync::atomic::Ordering::Relaxed);
                                            ok = true;
                                            output = format!("stopping {target}");
                                        }
                                        None => output = format!("no running job {target}"),
                                    }
                                }
                                _ => {
                                    if let Ok(tool) = serde_json::from_value::<tools::Tool>(tool_val.clone()) {
                                        let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                                        running.lock().unwrap().insert(id.to_string(), flag.clone());
                                        let (agent, base_url, machine_id, token) = (agent.clone(), base_url.to_string(), cfg.machine_id.clone(), token.clone());
                                        let (grants_now, running, job_id) = (grants.clone(), running.clone(), id.to_string());
                                        thread::spawn(move || {
                                            crate::proc::STOP.with(|s| *s.borrow_mut() = Some(flag));
                                            let res = tools::run(&grants_now, &tool, &now());
                                            let refused = res.output.starts_with("not granted");
                                            running.lock().unwrap().remove(&job_id);
                                            let _ = post_result(&agent, &base_url, &machine_id, &token, serde_json::json!({
                                                "job_id": job_id, "ok": res.ok && !refused, "output": res.output, "refused": refused,
                                                "grants": grants_now.list
                                            }));
                                        });
                                        continue;
                                    } else {
                                        output = "invalid tool format".into();
                                    }
                                }
                            }

                            let _ = post_result(
                                &agent,
                                base_url,
                                &cfg.machine_id,
                                &token,
                                serde_json::json!({
                                    "job_id": id,
                                    "ok": ok,
                                    "output": output,
                                    "refused": refused,
                                    "grants": grants.list
                                }),
                            );
                        }
                    }
                }
            }
            Err(ureq::Error::StatusCode(401)) => {
                eprintln!("kompanion-runner: the server refused the token; pair this PC again");
                std::process::exit(3);
            }
            Err(e) => {
                backoff = (backoff * 2).clamp(5, 300);
                eprintln!("kompanion-runner: {e}; retrying in {backoff} s");
                interval = backoff;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_civil_epoch() {
        assert_eq!(civil(0), (1970, 1, 1));
    }

    #[test]
    fn test_civil_future() {
        assert_eq!(civil(20_729), (2026, 10, 3));
    }

    #[test]
    fn test_civil_leap_year() {
        assert_eq!(civil(11_016), (2000, 2, 29));
    }

    #[test]
    fn test_now_format() {
        let s = now();
        assert_eq!(s.len(), 20);
        assert!(s.starts_with("20"));
        assert!(s.ends_with("Z"));
    }
}
