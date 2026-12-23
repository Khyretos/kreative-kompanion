use std::fs::{self, canonicalize};
use std::io::Write;
use std::path::Path;
use serde::{Deserialize, Serialize};
use crate::grants::{Grants, Right};
use crate::tasktree::{points, ship};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum Tool {
    /// `offset`/`length` (bytes) read one slice of a big file; without them the whole file is read.
    ReadFile { path: String, #[serde(default)] offset: Option<u64>, #[serde(default)] length: Option<u64> },
    /// IMAGE-01: a PNG, JPEG, GIF or WebP as a data URL (`data:image/png;base64,...`) for a model that can see.
    ReadImage { path: String },
    /// WRITE-CHUNKS: a big file is written in parts: `append` adds to the end (making the file if
    /// needed); `offset` cuts the file to that many bytes first, so a part sent again lands in the
    /// same place. Neither: create or replace.
    WriteFile { path: String, content: String, #[serde(default)] append: bool, #[serde(default)] offset: Option<u64> },
    ListDir { path: String },
    /// SOLO-01: the names of the folders in one folder ("" is the home folder), for the user's own Browse button. Needs no grant.
    Browse { path: String },
    /// `shield` (SHIELD-01): on Linux a command in a task's copy can write only there. Only the user turns it off.
    Shell { cwd: String, command: String, #[serde(default = "on")] shield: bool },
    EditFile { path: String, old: String, new: String },
    Service { action: String, #[serde(default)] unit: Option<String> },
    Package { manager: String, action: String, names: Vec<String> },
    Reload { what: String },
    /// GPU-01: start, stop or status of the studio apps, or Ollama unload.
    GpuApps { action: String, #[serde(default)] app: Option<String> },
    SystemInfo,
    /// TREE-01: a task's own copy (git worktree) and branch: action ensure, diff (since the commit `base`), review (that diff for the reviewer), changes,
    /// remove, or for its saved points: save (as `label`) and restore (`point`);
    /// ship commits the work (`label` is the title, `body` the text), and with `pr` pushes the branch and makes a pull request.
    /// `after`: the copies of the tasks this one builds on. `force` throws away work that is not committed; the server sends it only after the user said so.
    TaskTree { action: String, folder: String, name: String, #[serde(default)] force: bool, #[serde(default)] after: Vec<String>, #[serde(default)] base: String, #[serde(default)] label: String, #[serde(default)] point: String, #[serde(default)] body: String, #[serde(default)] pr: bool },
    /// MCP-ADD: a local MCP server: action allow (keeps the exact command `argv` the user confirmed), forget, or ask
    /// (`method` tools/list or tools/call of an allowed one). A question never holds a command, only the `id`.
    McpProgram { action: String, id: String, #[serde(default)] argv: Vec<String>, #[serde(default)] folder: Option<String>, #[serde(default)] env_file: Option<String>, #[serde(default)] method: String, #[serde(default)] params: serde_json::Value, #[serde(default)] secs: u64 },
}

fn on() -> bool {
    true
}

#[derive(Debug, Clone, Serialize)]
pub struct Outcome { pub ok: bool, pub output: String }

/// Runs one tool call if the grants allow it. Never panics.
pub fn run(grants: &Grants, tool: &Tool, now: &str) -> Outcome {
    match tool {
        Tool::McpProgram { action, id, argv, folder, env_file, method, params, secs } => {
            let file = grants.beside("programs.json");
            let done = match action.as_str() {
                "allow" => {
                    crate::mcpprog::stop(id);
                    let p = crate::programs::Program { id: id.clone(), argv: argv.clone(), folder: folder.clone(), env_file: env_file.clone() };
                    crate::programs::allow(&file, p).map(|()| "allowed".to_string())
                }
                "forget" => {
                    crate::mcpprog::stop(id);
                    crate::programs::forget(&file, id).map(|()| "forgotten".to_string())
                }
                "ask" if matches!(method.as_str(), "tools/list" | "tools/call") => {
                    crate::mcpprog::ask(&file, id, method, params.clone(), std::time::Duration::from_secs((*secs).clamp(1, 300))).map(|v| v.to_string())
                }
                _ => Err("the runner does not know this action".to_string()),
            };
            match done {
                Ok(output) => Outcome { ok: true, output },
                Err(output) => Outcome { ok: false, output },
            }
        }
        Tool::Browse { path } => match crate::browse::folders(path, Path::new(&crate::platform::home_dir())) {
            Ok(output) => Outcome { ok: true, output },
            Err(output) => Outcome { ok: false, output },
        },
        Tool::ReadFile { path, offset, length } => {
            let path = Path::new(path);
            let canonical_path = match canonicalize(path) {
                Ok(p) => p,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Outcome { ok: false, output: format!("no such file or folder: {}", path.display()) },
                Err(_) => return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Read, path.display()) },
            };

            if let Err(output) = crate::shield::stays(path, &canonical_path) {
                return Outcome { ok: false, output };
            }
            if !grants.allows(&canonical_path, &Right::Read, now) {
                return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Read, canonical_path.display()) };
            }

            if canonical_path.is_file() {
                let metadata = match fs::metadata(&canonical_path) {
                    Ok(m) => m,
                    Err(_) => return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Read, canonical_path.display()) },
                };

                const CAP: u64 = 256 * 1024;
                if offset.is_some() || length.is_some() {
                    use std::io::{Read, Seek, SeekFrom};
                    let start = offset.unwrap_or(0);
                    // The server keeps only the first 64 KiB of a result, so a slice stays under
                    // that with room for the trailing "continue with offset" note.
                    const SLICE_CAP: u64 = 60 * 1024;
                    let want = length.unwrap_or(SLICE_CAP).min(SLICE_CAP);
                    let size = metadata.len();
                    if start > size {
                        return Outcome { ok: false, output: format!("offset {start} is past the end of the file ({size} bytes): {}", canonical_path.display()) };
                    }
                    let mut f = match fs::File::open(&canonical_path) {
                        Ok(f) => f,
                        Err(_) => return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Read, canonical_path.display()) },
                    };
                    if f.seek(SeekFrom::Start(start)).is_err() {
                        return Outcome { ok: false, output: format!("cannot seek in: {}", canonical_path.display()) };
                    }
                    let mut buf = Vec::new();
                    if f.take(want).read_to_end(&mut buf).is_err() {
                        return Outcome { ok: false, output: format!("cannot read: {}", canonical_path.display()) };
                    }
                    let end = start + buf.len() as u64;
                    let text = String::from_utf8_lossy(&buf).into_owned();
                    let note = if end < size { format!("\n[bytes {start}-{end} of {size}; more follows, continue with offset {end}]") } else { format!("\n[bytes {start}-{end} of {size}; end of file]") };
                    return Outcome { ok: true, output: format!("{text}{note}") };
                }

                if metadata.len() > CAP {
                    return Outcome { ok: false, output: format!("file too big ({} bytes, limit {CAP}): read it in slices with offset and length: {}", metadata.len(), canonical_path.display()) };
                }

                let content = match fs::read_to_string(&canonical_path) {
                    Ok(c) => c,
                    Err(_) => return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Read, canonical_path.display()) },
                };

                Outcome { ok: true, output: content }
            } else {
                Outcome { ok: false, output: format!("not a file: {}", canonical_path.display()) }
            }
        },
        Tool::ReadImage { path } => {
            let path = Path::new(path);
            let canonical_path = match canonicalize(path) {
                Ok(p) => p,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Outcome { ok: false, output: format!("no such file or folder: {}", path.display()) },
                Err(_) => return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Read, path.display()) },
            };
            if let Err(output) = crate::shield::stays(path, &canonical_path) {
                return Outcome { ok: false, output };
            }
            if !grants.allows(&canonical_path, &Right::Read, now) {
                return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Read, canonical_path.display()) };
            }
            let size = match fs::metadata(&canonical_path) {
                Ok(m) if m.is_file() => m.len(),
                Ok(_) => return Outcome { ok: false, output: format!("not a file: {}", canonical_path.display()) },
                Err(_) => return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Read, canonical_path.display()) },
            };
            if size > IMAGE_CAP {
                return Outcome { ok: false, output: format!("picture too big ({size} bytes, limit {IMAGE_CAP}): make a smaller copy first, then read that: {}", canonical_path.display()) };
            }
            let bytes = match fs::read(&canonical_path) {
                Ok(b) => b,
                Err(_) => return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Read, canonical_path.display()) },
            };
            match image_mime(&bytes) {
                Some(mime) => Outcome { ok: true, output: format!("data:{mime};base64,{}", base64(&bytes)) },
                None => Outcome { ok: false, output: format!("not a PNG, JPEG, GIF or WebP picture: {}", canonical_path.display()) },
            }
        },
        Tool::WriteFile { path, content, append, offset } => {
            let path = Path::new(path);
            let parent_path = path.parent().unwrap_or(Path::new("."));
            let canonical_parent = match canonicalize(parent_path) {
                Ok(p) => p,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Outcome { ok: false, output: format!("no such folder: {}", parent_path.display()) },
                Err(_) => return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Write, path.display()) },
            };

            if !grants.allows(&canonical_parent, &Right::Write, now) {
                return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Write, canonical_parent.display()) };
            }

            if content.len() > 1024 * 1024 {
                return Outcome { ok: false, output: format!("content too big: {}", path.display()) };
            }

            let canonical_path = canonical_parent.join(path.file_name().unwrap_or_default());
            // In a task's copy a link must not take the text to a file outside it, also not one that is still to be made.
            let real = match canonicalize(&canonical_path) {
                Ok(p) => p,
                Err(_) if crate::shield::copy_of(&canonical_path).is_some() && fs::symlink_metadata(&canonical_path).is_ok() => return Outcome { ok: false, output: format!("a link that leads nowhere: {}", canonical_path.display()) },
                Err(_) => canonical_path.clone(),
            };
            if let Err(output) = crate::shield::stays(path, &real) {
                return Outcome { ok: false, output };
            }
            if *append && offset.is_some() {
                return Outcome { ok: false, output: "give append or offset, not both".into() };
            }
            // WRITE-CHUNKS: a file grown in parts stays within this.
            const TOTAL_CAP: u64 = 64 * 1024 * 1024;
            let size = fs::metadata(&canonical_path).map(|m| m.len()).ok();
            if let Some(at) = offset {
                match size {
                    None => return Outcome { ok: false, output: format!("no such file to write at offset {at} (write the first part without offset): {}", canonical_path.display()) },
                    Some(len) if *at > len => return Outcome { ok: false, output: format!("offset {at} is past the end of the file ({len} bytes): {}", canonical_path.display()) },
                    _ => {}
                }
            }
            let start = if *append { size.unwrap_or(0) } else { offset.unwrap_or(0) };
            if start + content.len() as u64 > TOTAL_CAP {
                return Outcome { ok: false, output: format!("file would pass {} MiB: {}", TOTAL_CAP / 1024 / 1024, canonical_path.display()) };
            }
            let opened = if *append {
                fs::OpenOptions::new().append(true).create(true).open(&canonical_path)
            } else if let Some(at) = offset {
                fs::OpenOptions::new().write(true).open(&canonical_path).and_then(|f| f.set_len(*at).map(|_| f)).and_then(|mut f| {
                    use std::io::{Seek, SeekFrom};
                    f.seek(SeekFrom::Start(*at)).map(|_| f)
                })
            } else {
                fs::File::create(&canonical_path)
            };
            let mut file = match opened {
                Ok(f) => f,
                Err(_) => return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Write, canonical_path.display()) },
            };

            if file.write_all(content.as_bytes()).is_err() {
                return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Write, canonical_path.display()) };
            }

            let now_size = start + content.len() as u64;
            if *append || offset.is_some() {
                Outcome { ok: true, output: format!("wrote {} bytes at byte {start} of {}; the file is {now_size} bytes now (next part: append, or offset {now_size})", content.len(), canonical_path.display()) }
            } else {
                Outcome { ok: true, output: format!("wrote {}", canonical_path.display()) }
            }
        },
        Tool::ListDir { path } => {
            let path = Path::new(path);
            let canonical_path = match canonicalize(path) {
                Ok(p) => p,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Outcome { ok: false, output: format!("no such file or folder: {}", path.display()) },
                Err(_) => return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Read, path.display()) },
            };

            if let Err(output) = crate::shield::stays(path, &canonical_path) {
                return Outcome { ok: false, output };
            }
            if !grants.allows(&canonical_path, &Right::Read, now) {
                return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Read, canonical_path.display()) };
            }

            if !canonical_path.is_dir() {
                return Outcome { ok: false, output: format!("not a directory: {}", canonical_path.display()) };
            }

            let mut entries = Vec::new();
            if let Ok(dir) = fs::read_dir(&canonical_path) {
                for entry in dir {
                    if let Ok(entry) = entry {
                        let entry_path = entry.path();
                        let entry_name = entry.file_name();
                        let entry_type = if entry_path.is_dir() { "dir" } else { "file" };
                        entries.push((entry_name.to_string_lossy().into_owned(), entry_type));
                    }
                }
            }

            entries.sort();

            let mut output = String::new();
            for (i, (name, entry_type)) in entries.iter().enumerate() {
                if i >= 500 {
                    break;
                }

                let name = if *entry_type == "dir" {
                    format!("{}{}", name, '/')
                } else {
                    name.to_string()
                };

                output.push_str(&name);
                output.push('\n');
            }

            Outcome { ok: true, output }
        },
        Tool::Shell { cwd, command, shield } => {
            let cwd = Path::new(cwd);
            let canonical_cwd = match canonicalize(cwd) {
                Ok(p) => p,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Outcome { ok: false, output: format!("no such folder: {}", cwd.display()) },
                Err(_) => return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Shell, cwd.display()) },
            };

            if !grants.allows(&canonical_cwd, &Right::Shell, now) {
                return Outcome { ok: false, output: format!("not granted: {:?} on {}", Right::Shell, canonical_cwd.display()) };
            }

            if let Err(output) = crate::shield::stays(cwd, &canonical_cwd) {
                return Outcome { ok: false, output };
            }

            let (shell, flag) = if cfg!(windows) { ("cmd", "/C") } else { ("sh", "-c") };
            // TESTS-01: a test run must not leave __pycache__ in the work: without a .gitignore it ends up in the pull request.
            let envs = [("PYTHONDONTWRITEBYTECODE".to_string(), "1".to_string())];
            if cfg!(target_os = "linux")
                && *shield
                && let Some(copy) = crate::shield::copy_of(&canonical_cwd)
            {
                return crate::shield::run(&copy, &canonical_cwd, command, &envs, 60);
            }
            crate::proc::run_cmd(shell, &[flag.to_string(), command.clone()], Some(&canonical_cwd), &envs, 60)
        },
        Tool::TaskTree { action, folder, name, force, after, base, label, point, body, pr } => task_tree(grants, folder, now, action, |dir, programs| match action.as_str() {
            "ensure" => tree_ensure(dir, name, after),
            "diff" => tree_diff(dir, name, base),
            "review" => (if programs { Ok(()) } else { points::no_programs(dir, name) }).and_then(|()| tree_review(dir, name, base)),
            "changes" => crate::tasktree::changes(dir, name).map(|c| c.map_or_else(|| "none".into(), |c| serde_json::json!({ "open": c.open, "commits": c.commits }).to_string())),
            "remove" => crate::tasktree::remove(dir, name, *force),
            "save" if !programs => points::no_programs(dir, name).and_then(|()| points::save_point(dir, name, label)).map(|p| p.map_or_else(|| "none".into(), |p| p.id)),
            "save" => points::save_point(dir, name, label).map(|p| p.map_or_else(|| "none".into(), |p| p.id)),
            "restore" => points::restore(dir, name, point),
            "ship" => tree_ship(dir, name, label, body, *pr),
            other => Err(format!("unknown action {other}")),
        }),
        Tool::EditFile { path, old, new } => crate::edit::edit_file(grants, path, old, new, now),
        Tool::Service { action, unit } => crate::systools::service(grants, action, unit.as_deref(), now),
        Tool::Package { manager, action, names } => crate::systools::package(grants, manager, action, names, now),
        Tool::Reload { what } => crate::systools::reload(grants, what, now),
        Tool::SystemInfo => crate::sysinfo::system_info(),
        Tool::GpuApps { action, app } => crate::gpuapps::gpu_apps(grants, crate::gpuapps::apps(), action, app.as_deref(), now),
    }
}

/// TREE-01: needs the write and the shell right on the folder: it makes files, and git may start
/// programs from its settings (filters). Answers one line of JSON, or `none` without git.
/// Two actions work with less, and `act` then hears that no program may start: "save" with write alone, and "review"
/// with read alone, because it shows the changes and leaves the files, the branch and Git's own list as they are.
fn task_tree(grants: &Grants, folder: &str, now: &str, action: &str, act: impl FnOnce(&Path, bool) -> Result<String, String>) -> Outcome {
    let Ok(dir) = canonicalize(folder) else { return Outcome { ok: false, output: format!("no such file or folder: {folder}") } };
    let programs = grants.allows(&dir, &Right::Shell, now);
    let needed: &[Right] = match action {
        "review" => &[Right::Read],
        "save" => &[Right::Write],
        _ => &[Right::Write, Right::Shell],
    };
    for right in needed {
        if !grants.allows(&dir, right, now) {
            return Outcome { ok: false, output: format!("not granted: {right:?} on {}", dir.display()) };
        }
    }
    // Git works here, and the server gets paths of it back.
    match act(&crate::platform::plain_path(&dir), programs) {
        Ok(output) => Outcome { ok: true, output },
        Err(output) => Outcome { ok: false, output },
    }
}

fn tree_ensure(dir: &Path, name: &str, after: &[String]) -> Result<String, String> {
    let Some(t) = crate::tasktree::ensure(dir, name, after)? else { return Ok("none".into()) };
    Ok(serde_json::json!({ "folder": t.folder, "branch": t.branch, "base": t.base, "created": t.created, "userOpen": crate::tasktree::open_in(dir) }).to_string())
}

/// For the reviewer: the changes and nothing more.
fn tree_review(dir: &Path, name: &str, base: &str) -> Result<String, String> {
    let Some(d) = crate::tasktree::diff(dir, name, base)? else { return Err("the copy and the branch of this task are gone".into()) };
    Ok(serde_json::json!({ "patch": d.patch, "cut": d.cut }).to_string())
}

fn tree_diff(dir: &Path, name: &str, base: &str) -> Result<String, String> {
    let Some(d) = crate::tasktree::diff(dir, name, base)? else { return Err("the copy and the branch of this task are gone".into()) };
    let c = crate::tasktree::changes(dir, name)?;
    let saved: Vec<_> = points::points(dir, name)?.into_iter().map(|p| serde_json::json!({ "id": p.id, "label": p.label, "at": p.at })).collect();
    let ship = ship::target(dir)?.map(|t| serde_json::json!({ "remote": t.remote, "base": t.base, "site": t.site.as_ref().map(|s| &s.0), "repo": t.site.as_ref().map(|s| &s.1) }));
    Ok(serde_json::json!({ "patch": d.patch, "cut": d.cut, "copy": d.copy, "open": c.as_ref().map_or(0, |c| c.open.len()), "commits": c.map_or(0, |c| c.commits), "points": saved, "ship": ship }).to_string())
}

/// SHIP-01: a commit on the task's branch; with `pr` the branch is pushed and gets a pull request. What was done before
/// a step failed stays done, and `why` says what went wrong.
fn tree_ship(dir: &Path, name: &str, title: &str, body: &str, pr: bool) -> Result<String, String> {
    let committed = ship::commit(dir, name, &format!("{}\n\n{}", title.trim(), body.trim()))?;
    if crate::tasktree::changes(dir, name)?.is_none_or(|c| c.commits == 0) {
        return Err("there are no changes to commit or send".into());
    }
    let done = |pushed: bool, link: Option<String>, made: bool, why: Option<String>| Ok(serde_json::json!({ "committed": committed, "pushed": pushed, "link": link, "made": made, "why": why }).to_string());
    if !pr {
        return done(false, None, false, None);
    }
    let Some(t) = ship::target(dir)? else { return done(false, None, false, Some("this project has no remote to send it to".into())) };
    if let Err(e) = ship::push(dir, name, &t.remote) {
        return done(false, None, false, Some(e));
    }
    let Some((site, repo)) = &t.site else { return done(true, None, false, Some("the remote is not a site with pull requests".into())) };
    let branch = format!("kompanion/{name}");
    match crate::pullreq::create(dir, &crate::pullreq::Ask { site, repo, base: &t.base, branch: &branch, title: title.trim(), body: body.trim() }) {
        Ok(link) => done(true, Some(link), true, None),
        Err(why) => done(true, Some(ship::compare_link(site, repo, &t.base, &branch)), false, Some(why)),
    }
}

/// IMAGE-01: the biggest picture `read_image` sends (about 4 MiB as base64; the server takes 6 MiB).
const IMAGE_CAP: u64 = 3 * 1024 * 1024;

/// The picture type by its first bytes (never by the file name), None for anything else.
pub fn image_mime(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        Some("image/png")
    } else if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Standard base64 (RFC 4648, section 4) with `=` padding. The table holds the 64 alphabet symbols only;
/// `=` is padding, written by the last two lines of the loop, and is not part of the alphabet.
pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let (b1, b2) = (c.get(1).copied().unwrap_or(0), c.get(2).copied().unwrap_or(0));
        let n = (c[0] as u32) << 16 | (b1 as u32) << 8 | b2 as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
