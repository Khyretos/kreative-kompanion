//! SHIP-01: makes the pull request for a task's branch on GitHub or Forgejo (Gitea), with the login git has stored for
//! that host on this computer. The login goes to that host only and is never shown or sent to Kompanion.

use serde_json::{Value, json};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::tasktree::ship;

/// The login git would use for the site; None when it has none, without asking anybody.
fn login(folder: &Path, site: &str) -> Option<(String, String)> {
    let (scheme, host) = site.split_once("://")?;
    let host = host.split('/').next()?;
    let mut child = Command::new("git")
        .current_dir(folder)
        .args(["credential", "fill"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", if cfg!(windows) { "" } else { "true" })
        .env("SSH_ASKPASS_REQUIRE", "never")
        .env("GCM_INTERACTIVE", "never")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    child.stdin.take()?.write_all(format!("protocol={scheme}\nhost={host}\n\n").as_bytes()).ok()?;
    let end = Instant::now() + Duration::from_secs(20);
    while child.try_wait().ok()?.is_none() {
        if Instant::now() > end {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    ship::login_in(&String::from_utf8_lossy(&child.wait_with_output().ok()?.stdout))
}

pub struct Ask<'a> {
    pub site: &'a str,
    pub repo: &'a str,
    pub base: &'a str,
    pub branch: &'a str,
    pub title: &'a str,
    pub body: &'a str,
}

fn api(a: &Ask) -> String {
    if a.site == "https://github.com" { format!("https://api.github.com/repos/{}/pulls", a.repo) } else { format!("{}/api/v1/repos/{}/pulls", a.site, a.repo) }
}

/// The address of the new pull request, or of the one that is open for this branch already. Err: why there is none.
pub fn create(folder: &Path, a: &Ask) -> Result<String, String> {
    let (user, password) = login(folder, a.site).ok_or("git has no login for that site stored on this computer")?;
    let auth = format!("Basic {}", crate::tools::base64(format!("{user}:{password}").as_bytes()));
    send(a, &api(a), &auth)
}

fn send(a: &Ask, url: &str, auth: &str) -> Result<String, String> {
    // No redirects: the login must not follow one to another host.
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).max_redirects(0).http_status_as_error(false).build().into();
    let read = |r: Result<ureq::http::Response<ureq::Body>, ureq::Error>| -> Result<(u16, Value), String> {
        let mut r = r.map_err(|e| format!("the site did not answer: {e}"))?;
        Ok((r.status().as_u16(), r.body_mut().read_json().unwrap_or(Value::Null)))
    };
    let body = json!({ "title": a.title, "body": a.body, "head": a.branch, "base": a.base });
    let (code, v) = read(agent.post(url).header("Authorization", auth).header("Accept", "application/json").header("User-Agent", "kompanion-runner").send_json(&body))?;
    if code == 201 {
        return address(&v, a).ok_or("the site gave no address for the pull request".into());
    }
    if matches!(code, 409 | 422) {
        // Most often: this branch has an open pull request already, and the push just added to it.
        // GitHub calls the length of a page per_page, Forgejo limit.
        for page in 1..=20 {
            let (_, open) = read(agent.get(&format!("{url}?state=open&per_page=50&limit=50&page={page}")).header("Authorization", auth).header("Accept", "application/json").header("User-Agent", "kompanion-runner").call())?;
            let Some(open) = open.as_array().filter(|l| !l.is_empty()) else { break };
            if let Some(link) = open.iter().find(|p| p["head"]["ref"] == a.branch).and_then(|p| address(p, a)) {
                return Ok(link);
            }
        }
    }
    let why: String = v["message"].as_str().unwrap_or("").chars().take(200).collect();
    Err(match code {
        401 | 403 => "the login that git has here may not make pull requests".into(),
        _ if why.is_empty() => format!("the site answered {code}"),
        _ => format!("the site answered {code}: {why}"),
    })
}

/// The page of a pull request, only when it is on the same site.
fn address(v: &Value, a: &Ask) -> Option<String> {
    v["html_url"].as_str().filter(|u| u.starts_with(&format!("{}/", a.site))).map(str::to_string)
}

#[cfg(test)]
#[path = "pullreq_tests.rs"]
mod tests;
