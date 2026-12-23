//! SHIP-01: the work of a task becomes a commit, is pushed to its own branch and gets a pull request. Only the task's
//! branch is pushed, never by force; the logins are the ones git itself has on this computer.
//! (Claude wrote this after three failed model drafts; `login_in` and the pushed branch are the model's.)
use super::{add_all, check_name, git, guard, is_tree, no_hooks, top_of};
use std::path::Path;

/// Where the work goes: the remote, the branch it goes into, and the site (its address, "owner/repo") when the remote is one.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub remote: String,
    pub base: String,
    pub site: Option<(String, String)>,
}

/// The web address and "owner/repo" of a remote. None for a folder or anything else that is no site.
pub fn site_of(url: &str) -> Option<(String, String)> {
    let url = url.trim();
    if url.contains(char::is_whitespace) {
        return None;
    }
    let no_login = |host: &str| host.rsplit('@').next().unwrap_or_default().to_string();
    let (scheme, host, path) = match url.split_once("://") {
        Some((s @ ("https" | "http"), rest)) => {
            let (host, path) = rest.split_once('/')?;
            (s, no_login(host), path)
        }
        Some(("ssh", rest)) => {
            let (host, path) = rest.split_once('/')?;
            // The port is that of ssh, not of the site.
            ("https", no_login(host).split(':').next()?.to_string(), path)
        }
        Some(_) => return None,
        None => {
            let (host, path) = url.split_once(':').filter(|(h, _)| h.contains('@'))?;
            ("https", no_login(host), path)
        }
    };
    // The ssh name for networks that only let the web port through is not the site itself.
    let host = match host.as_str() {
        "ssh.github.com" => "github.com".to_string(),
        "altssh.gitlab.com" => "gitlab.com".to_string(),
        "altssh.bitbucket.org" => "bitbucket.org".to_string(),
        _ => host,
    };
    let path = path.trim_matches('/');
    let mut parts: Vec<&str> = path.strip_suffix(".git").unwrap_or(path).split('/').collect();
    if host.is_empty() || parts.len() < 2 || parts.iter().any(|p| p.is_empty()) {
        return None;
    }
    let repo = parts.split_off(parts.len() - 2).join("/");
    let site = parts.iter().fold(format!("{scheme}://{host}"), |s, p| s + "/" + p);
    Some((site, repo))
}

/// The text without the logins in its web addresses: git repeats the address of a remote in its errors.
pub fn clean(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let (before, after) = rest.split_at(at + 3);
        out.push_str(before);
        let end = after.find(|c: char| c == '/' || c.is_whitespace()).unwrap_or(after.len());
        rest = &after[after[..end].rfind('@').map_or(0, |i| i + 1)..];
    }
    (out + rest).trim_end().to_string()
}

/// None: this project has no remote.
pub fn target(folder: &Path) -> Result<Option<Target>, String> {
    let all = git(folder, &["remote"])?;
    let Some(remote) = all.lines().find(|r| *r == "origin").or_else(|| all.lines().next()) else { return Ok(None) };
    let there = |branch: &str| git(folder, &["rev-parse", "--verify", "-q", &format!("refs/remotes/{remote}/{branch}")]).is_ok();
    // The branch the user works on, when the remote has it; else the main one of the remote.
    let current = git(folder, &["branch", "--show-current"]).unwrap_or_default();
    let base = if !current.is_empty() && !current.starts_with("kompanion/") && there(&current) {
        current
    } else if let Ok(head) = git(folder, &["symbolic-ref", "--short", "-q", &format!("refs/remotes/{remote}/HEAD")]) {
        head.strip_prefix(&format!("{remote}/")).unwrap_or(&head).to_string()
    } else {
        ["main", "master"].into_iter().find(|b| there(b)).unwrap_or("main").to_string()
    };
    let url = git(folder, &["remote", "get-url", "--push", remote])?;
    Ok(Some(Target { remote: remote.to_string(), base, site: site_of(&url) }))
}

/// Only what git does not know about the user.
fn stand_in(top: &Path) -> Vec<(String, String)> {
    [("user.name", "NAME", "Kompanion"), ("user.email", "EMAIL", "kompanion@localhost")]
        .iter()
        .filter(|(k, _, _)| !git(top, &["config", k]).is_ok_and(|v| !v.is_empty()))
        .flat_map(|(_, end, v)| ["AUTHOR", "COMMITTER"].map(|w| env(&format!("GIT_{w}_{end}"), v)))
        .collect()
}

fn env(k: &str, v: &str) -> (String, String) {
    (k.to_string(), v.to_string())
}

/// Runs git as the user (their name, their logins) with a time limit, without the repo's hooks and without asking anything.
fn run(dir: &Path, args: &[&str], mut envs: Vec<(String, String)>, seconds: u64) -> Result<(), String> {
    let mut all = vec!["-c".to_string(), format!("core.hooksPath={}", if cfg!(windows) { "NUL" } else { "/dev/null" }), "-c".into(), "diff.ignoreSubmodules=dirty".into(), "-c".into(), "core.fsmonitor=false".into()];
    envs.extend(no_hooks(dir, args));
    all.extend(args.iter().map(|a| a.to_string()));
    envs.extend([env("GIT_TERMINAL_PROMPT", "0"), env("SSH_ASKPASS_REQUIRE", "never"), env("GCM_INTERACTIVE", "never")]);
    if !cfg!(windows) {
        envs.push(env("GIT_ASKPASS", "true")); // a program that answers nothing: no window asks for a password
    }
    let out = crate::proc::run_cmd("git", &all, Some(dir), &envs, seconds);
    if out.ok {
        return Ok(());
    }
    let said = clean(out.output.rsplit_once("exit:").map_or(out.output.as_str(), |(said, _)| said));
    Err(if said.is_empty() { "git did not answer in time".into() } else { said })
}

/// Commits everything that is open in the task's copy, in the user's name. False: there was nothing to commit.
pub fn commit(folder: &Path, name: &str, message: &str) -> Result<bool, String> {
    check_name(name)?;
    let message = message.trim();
    if message.is_empty() {
        return Err("write a title first".into());
    }
    let top = top_of(folder, name);
    if !is_tree(folder, &top) {
        return Err("this task has no copy here".into());
    }
    guard(&top, None)?;
    add_all(&top, None, |args| run(&top, args, vec![], 120))?;
    if git(&top, &["diff", "--cached", "--quiet", "--no-ext-diff", "--no-textconv"]).is_ok() {
        return Ok(false);
    }
    // Signing would open a window for the key's password, and nobody may be there to type it.
    run(&top, &["-c", "commit.gpgSign=false", "commit", "--quiet", "--no-verify", "-m", message], stand_in(&top), 120)?;
    Ok(true)
}

/// Sends the task's branch, and nothing else, to a branch of the same name. Never by force: git refuses when the
/// branch there has other work.
pub fn push(folder: &Path, name: &str, remote: &str) -> Result<(), String> {
    check_name(name)?;
    if !git(folder, &["remote"])?.lines().any(|r| r == remote) {
        return Err("that remote is not known here".into());
    }
    let own_ssh = ["GIT_SSH_COMMAND", "GIT_SSH"].iter().any(|k| std::env::var_os(k).is_some()) || git(folder, &["config", "core.sshCommand"]).is_ok_and(|c| !c.is_empty());
    let envs = if own_ssh { vec![] } else { vec![env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes")] };
    let spec = format!("refs/heads/kompanion/{name}:refs/heads/kompanion/{name}");
    run(folder, &["push", "--quiet", "--no-verify", "--no-follow-tags", remote, &spec], envs, 150)
}

/// The page where the user can make the pull request by hand.
pub fn compare_link(site: &str, repo: &str, base: &str, branch: &str) -> String {
    let safe = |s: &str| -> String {
        s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
    };
    format!("{site}/{repo}/compare/{}...{}{}", safe(base), safe(branch), if site == "https://github.com" { "?expand=1" } else { "" })
}

/// The name and password in the answer of `git credential fill`.
pub fn login_in(answer: &str) -> Option<(String, String)> {
    let find = |key: &str| answer.lines().filter_map(|l| l.split_once('=')).find(|(k, v)| *k == key && !v.is_empty()).map(|(_, v)| v.to_string());
    Some((find("username")?, find("password")?))
}

#[cfg(test)]
#[path = "ship_tests.rs"]
mod tests;
