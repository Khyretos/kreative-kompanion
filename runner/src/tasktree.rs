//! TREE-01: each task works in its own copy (a git worktree) on its own branch, so tasks never touch
//! each other's files or the user's folder. A copy with work that is not committed is never removed
//! unless the user said so, and the branch always stays. (Claude wrote this after three failed model drafts.)

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::platform::plain_path;

#[derive(Debug, Clone, PartialEq)]
pub struct Tree {
    /// The copy itself.
    pub top: PathBuf,
    /// The project's folder inside the copy: `top`, or the same subfolder of the repo the user works in.
    pub folder: PathBuf,
    pub branch: String,
    /// The commit the task's own work starts after. For a copy that was there already: where it left the user's branch.
    pub base: String,
    /// False when the task goes on: its copy was there, or its branch from an earlier copy.
    pub created: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Changes {
    /// Files with work that is not committed.
    pub open: Vec<String>,
    /// Commits on the task's branch that the user's branch does not have.
    pub commits: u64,
}

/// Runs git in `dir` without the repo's own hooks: making a copy must not start a program of the repo. Nor does git look
/// for open work inside a repo in the copy: a task can make one, with programs in its settings.
pub(crate) fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    git_with(dir, args, None)
}

/// Newer versions of Git also run hooks that the settings name (`hook.<name>.command`), wherever `core.hooksPath` points.
/// Each one is switched off by its name. Commands that only read start none.
fn no_hooks(dir: &Path, args: &[&str]) -> Vec<(String, String)> {
    const READ: &[&str] = &["config", "rev-parse", "rev-list", "for-each-ref", "ls-files", "ls-tree", "show-ref", "merge-base", "remote", "check-attr", "symbolic-ref"];
    if args.first().is_none_or(|a| READ.contains(a)) {
        return vec![];
    }
    let named = settings(dir).into_iter().filter_map(|(k, _)| Some(format!("{}.enabled", k.strip_suffix(".command").filter(|k| k.starts_with("hook."))?)));
    let first: usize = std::env::var("GIT_CONFIG_COUNT").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    let mut envs = vec![];
    for (i, k) in named.enumerate() {
        envs.extend([(format!("GIT_CONFIG_KEY_{}", first + i), k), (format!("GIT_CONFIG_VALUE_{}", first + i), "false".into())]);
    }
    if !envs.is_empty() {
        envs.push(("GIT_CONFIG_COUNT".into(), (first + envs.len() / 2).to_string()));
    }
    envs
}

/// All settings Git follows in `dir`: (name, value).
fn settings(dir: &Path) -> Vec<(String, String)> {
    let all = git(dir, &["config", "--list", "-z"]).unwrap_or_default();
    all.split('\0').filter_map(|e| e.split_once('\n')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// For a copy whose commands ran behind the shield. A filter or merge driver of the user may start a program from the
/// files next to it, and in the copy those are the task's. Err when Git would start one for the files there now, or those
/// of the commit `coming`. Git LFS is a program of its own and may.
pub(crate) fn no_programs_from(folder: &Path, name: &str, top: &Path, coming: Option<&str>) -> Result<(), String> {
    if !crate::shield::used(folder, name) {
        return Ok(());
    }
    let own: Vec<(String, String)> = settings(top)
        .into_iter()
        .filter(|(_, v)| !v.trim().is_empty() && !v.starts_with("git-lfs ") && !v.starts_with("git lfs "))
        .filter_map(|(k, _)| {
            let (kind, rest) = k.split_once('.')?;
            let (driver, what) = rest.rsplit_once('.')?;
            matches!((kind, what), ("filter", "clean" | "smudge" | "process") | ("merge", "driver")).then(|| (kind.to_string(), driver.to_string()))
        })
        .collect();
    if own.is_empty() {
        return Ok(());
    }
    let top = &PathBuf::from(git(top, &["rev-parse", "--show-toplevel"])?);
    let mut names = git(top, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"])?;
    if let Some(c) = coming {
        names += &git(top, &["ls-tree", "-r", "-z", "--name-only", "--full-tree", c])?;
    }
    let mut looks = vec![with_input(top, &["check-attr", "-z", "--stdin", "filter", "merge"], names.clone(), None)?];
    if let Some(c) = coming {
        // Through an index of its own: `check-attr --source` needs Git 2.40, and Debian 12 has 2.39.
        let index = spare_index(top)?;
        let said = git_with(top, &["read-tree", c], Some(&index)).and_then(|_| with_input(top, &["check-attr", "-z", "--stdin", "--cached", "filter", "merge"], names, Some(&index)));
        let _ = fs::remove_file(&index);
        looks.push(said?);
    }
    for said in looks {
        let words: Vec<&str> = said.split('\0').collect();
        if let Some(w) = words.chunks_exact(3).find(|w| own.iter().any(|(kind, driver)| kind == w[1] && driver == w[2])) {
            return Err(format!(
                "this project's Git settings start a program for {} ({} \"{}\"), and the task could have changed what that program does, so Kompanion does not go on. The work is still in the task's own copy. If you trust it, start the task again with \"Keep commands inside the task's own copy\" off.",
                w[0], w[1], w[2]
            ));
        }
    }
    Ok(())
}

/// A git that reads names from its input.
fn with_input(dir: &Path, args: &[&str], input: String, index: Option<&Path>) -> Result<String, String> {
    let mut cmd = Command::new("git");
    if let Some(i) = index {
        cmd.env("GIT_INDEX_FILE", plain_path(i));
    }
    let mut child = cmd.current_dir(plain_path(dir)).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let mut to = child.stdin.take().ok_or("no input")?;
    let writer = std::thread::spawn(move || std::io::Write::write_all(&mut to, input.as_bytes()));
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let _ = writer.join();
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

/// The task a copy belongs to, by its path: the last three parts are `.kompanion/worktrees/<name>`.
fn guard(top: &Path, coming: Option<&str>) -> Result<(), String> {
    let (Some(folder), Some(name)) = (top.ancestors().nth(3), top.file_name().and_then(|n| n.to_str())) else { return Ok(()) };
    no_programs_from(folder, name, top, coming)
}

/// Like git(), with an index of its own when asked: saving the files then leaves the copy's index alone.
fn git_with(dir: &Path, args: &[&str], index: Option<&Path>) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.current_dir(plain_path(dir)).args(["-c", if cfg!(windows) { "core.hooksPath=NUL" } else { "core.hooksPath=/dev/null" }, "-c", "core.fsmonitor=false", "-c", "diff.ignoreSubmodules=dirty"]).args(args);
    for k in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR"] {
        cmd.env_remove(k);
    }
    if let Some(i) = index {
        cmd.env("GIT_INDEX_FILE", plain_path(i));
    }
    cmd.envs(no_hooks(dir, args));
    for who in ["AUTHOR", "COMMITTER"] {
        cmd.env(format!("GIT_{who}_NAME"), "Kompanion").env(format!("GIT_{who}_EMAIL"), "kompanion@localhost");
    }
    let out = cmd.env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null()).output().map_err(|e| format!("git could not start: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim_end_matches(['\n', '\r']).to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn check_name(name: &str) -> Result<(), String> {
    let ok = (1..=60).contains(&name.len()) && !name.starts_with('-') && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if ok { Ok(()) } else { Err("not a valid task name".into()) }
}

fn top_of(folder: &Path, name: &str) -> PathBuf {
    folder.join(".kompanion").join("worktrees").join(name)
}

fn text(p: &Path) -> Result<String, String> {
    plain_path(p).to_str().map(str::to_string).ok_or_else(|| "the folder name is not plain text".into())
}

/// True when `top` is a copy git knows, not just a folder with that name.
pub(crate) fn is_tree(folder: &Path, top: &Path) -> bool {
    let Ok(want) = fs::canonicalize(top) else { return false };
    copies(|args| git(folder, args)).iter().any(|p| fs::canonicalize(p).is_ok_and(|p| p == want))
}

/// The copies that git knows. `-z` needs Git 2.36; an older one gives a line for each, which only goes wrong for a folder
/// with a line end in its name, and that one is then not found.
fn copies(git: impl Fn(&[&str]) -> Result<String, String>) -> Vec<PathBuf> {
    let (out, end) = match git(&["worktree", "list", "--porcelain", "-z"]) {
        Ok(out) => (out, '\0'),
        Err(_) => (git(&["worktree", "list", "--porcelain"]).unwrap_or_default(), '\n'),
    };
    out.split(end).filter_map(|l| l.strip_prefix("worktree ")).map(PathBuf::from).collect()
}

/// A place for an index of its own, next to the one of `top`. Whoever uses it removes it.
fn spare_index(top: &Path) -> Result<PathBuf, String> {
    static NEXT: AtomicU32 = AtomicU32::new(0); // two looks at once must not share it
    let own = top.join(git(top, &["rev-parse", "--git-path", "index"])?);
    Ok(own.with_file_name(format!("kompanion-index-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))))
}

/// Gives `f` the copy's files as they are now, open work and new files included: an index of its own that
/// matches them, and their tree. The copy's own index, files and branch stay as they are.
fn with_files<T>(top: &Path, f: impl FnOnce(&Path, &str) -> Result<T, String>) -> Result<T, String> {
    guard(top, None)?;
    let own = top.join(git(top, &["rev-parse", "--git-path", "index"])?);
    let index = spare_index(top)?;
    // A copy of the index, so git does not have to read every file again.
    if own.exists() {
        fs::copy(&own, &index).map_err(|e| format!("{}: {e}", index.display()))?;
    }
    let done = add_all(top, Some(&index), |args| git_with(top, args, Some(&index)).map(|_| ())).and_then(|_| git_with(top, &["write-tree"], Some(&index))).and_then(|tree| f(&index, &tree));
    let _ = fs::remove_file(&index);
    done
}

/// Puts all files of the copy in the index. A repository inside the copy goes in as its commit, without a look inside.
fn add_all(top: &Path, index: Option<&Path>, run: impl Fn(&[&str]) -> Result<(), String>) -> Result<(), String> {
    let listed = git_with(top, &["ls-files", "--stage", "-z", "--", ":/"], index)?;
    let inside: Vec<&str> = listed.split('\0').filter(|e| e.starts_with("160000 ")).filter_map(|e| e.split_once('\t')).map(|(_, path)| path).collect();
    let not: Vec<String> = inside.iter().map(|p| format!(":(top,exclude,literal){p}")).collect();
    let add = ["add", "--all", "--", ":/"];
    run(&add.into_iter().chain(not.iter().map(String::as_str)).collect::<Vec<_>>())?;
    if inside.is_empty() {
        return Ok(());
    }
    run(&["update-index", "--add", "--remove", "--replace", "--"].into_iter().chain(inside).collect::<Vec<_>>())
}

/// Saves the copy as it is now as a commit that no branch shows. Without open work it is the last commit itself.
fn save(top: &Path, why: &str) -> Result<String, String> {
    with_files(top, |_, tree| {
        let head = git(top, &["rev-parse", "HEAD"])?;
        if tree == git(top, &["rev-parse", "HEAD^{tree}"])? {
            return Ok(head);
        }
        git(top, &["commit-tree", tree, "-p", &head, "-m", why])
    })
}

/// Brings the work of the tasks this one builds on into a new copy. Err: two of them change the same lines.
fn start_from(folder: &Path, top: &Path, after: &[String]) -> Result<(), String> {
    for dep in after {
        check_name(dep)?;
        let other = top_of(folder, dep);
        let from = if is_tree(folder, &other) {
            save(&other, &format!("The work of {dep}"))?
        } else if let Ok(tip) = git(folder, &["rev-parse", "--verify", "-q", &format!("refs/heads/kompanion/{dep}")]) {
            tip
        } else {
            continue; // done on another computer, or its branch is gone: it was merged or thrown away
        };
        if crate::shield::used(folder, dep) {
            crate::shield::remember(folder, top)?;
        }
        guard(top, Some(&from))?;
        if let Err(e) = git(top, &["merge", "--quiet", "--no-edit", "-m", &format!("Start from {dep}"), &from]) {
            let _ = git(top, &["merge", "--abort"]);
            return Err(format!("the work of {dep} does not fit with the files this task starts from: {e}"));
        }
    }
    Ok(())
}

/// The task's copy, made when it is not there yet; a new one starts with the work of the tasks in `after`.
/// None: no git here, or no commit yet, so the task works in the folder itself.
pub fn ensure(folder: &Path, name: &str, after: &[String]) -> Result<Option<Tree>, String> {
    check_name(name)?;
    let Ok(prefix) = git(folder, &["rev-parse", "--show-prefix"]) else { return Ok(None) };
    let Ok(head) = git(folder, &["rev-parse", "--verify", "-q", "HEAD^{commit}"]) else { return Ok(None) };
    let branch = format!("kompanion/{name}");
    let top = top_of(folder, name);
    let mut fresh = false;
    if !is_tree(folder, &top) {
        if fs::symlink_metadata(&top).is_ok() {
            return Err(format!("{} is in the way", top.display()));
        }
        hide(folder)?;
        // Step by step: a link here could lead out of the folder the user granted.
        let outer = folder.join(".kompanion");
        for p in [outer.clone(), outer.join("worktrees")] {
            match fs::symlink_metadata(&p) {
                Ok(m) if !m.file_type().is_dir() => return Err(format!("{} is not a folder", p.display())),
                Ok(_) => {}
                Err(_) => fs::create_dir(&p).map_err(|e| format!("{}: {e}", p.display()))?,
            }
        }
        git(folder, &["worktree", "prune"])?;
        if git(folder, &["show-ref", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok() {
            // Its files come from the branch, so the check looks at the user's own folder and at that branch.
            no_programs_from(folder, name, folder, Some(&branch))?;
            git(folder, &["worktree", "add", "--quiet", &text(&top)?, &branch])?;
        } else {
            git(folder, &["worktree", "add", "--quiet", "-b", &branch, &text(&top)?, &head])?;
            if let Err(e) = start_from(folder, &top, after) {
                // Made a moment ago and nothing worked in it yet, so there is nothing to lose.
                let _ = git(folder, &["worktree", "remove", "--force", &text(&top)?]);
                let _ = git(folder, &["branch", "--quiet", "-D", &branch]);
                return Err(e);
            }
            fresh = true;
        }
    }
    // What a new task builds on is not its own change, so its base comes after that.
    let base = if fresh { git(&top, &["rev-parse", "HEAD"])? } else { git(folder, &["merge-base", "HEAD", &branch]).unwrap_or(head) };
    let sub = prefix.trim_end_matches('/');
    let inside = if sub.is_empty() { top.clone() } else { top.join(sub) };
    Ok(Some(Tree { top, folder: inside, branch, base, created: fresh }))
}

/// Keeps the copies out of the user's `git status` through .git/info/exclude, which is never committed.
fn hide(folder: &Path) -> Result<(), String> {
    let file = folder.join(git(folder, &["rev-parse", "--git-path", "info/exclude"])?);
    let mut old = match fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    if old.lines().any(|l| l.trim() == ".kompanion/") {
        return Ok(());
    }
    if !old.is_empty() && !old.ends_with('\n') {
        old.push('\n');
    }
    old.push_str(".kompanion/\n");
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(&file, old).map_err(|e| format!("{}: {e}", file.display()))
}

/// How many files in the user's own folder are not committed: a task's copy does not have that work.
pub fn open_in(folder: &Path) -> usize {
    git(folder, &["status", "--porcelain", "--", "."]).map_or(0, |out| out.lines().count())
}

/// What is in the task's copy; None when it has none. A git error is an error, never "no changes".
pub fn changes(folder: &Path, name: &str) -> Result<Option<Changes>, String> {
    check_name(name)?;
    let top = top_of(folder, name);
    if !is_tree(folder, &top) {
        return Ok(None);
    }
    guard(&top, None)?;
    let status = git(&top, &["status", "--porcelain", "-z", "--untracked-files=all"])?;
    let mut open = Vec::new();
    let mut entries = status.split('\0').filter(|e| !e.is_empty());
    while let Some(e) = entries.next() {
        if let (Some(kind), Some(path)) = (e.get(..2), e.get(3..)) {
            open.push(path.to_string());
            if kind.contains(['R', 'C']) {
                entries.next(); // the old name of a moved file
            }
        }
    }
    let branch = format!("kompanion/{name}");
    let commits = git(folder, &["rev-list", "--count", &format!("HEAD..{branch}")])?.parse().map_err(|_| "git gave no count".to_string())?;
    Ok(Some(Changes { open, commits }))
}

/// The biggest patch sent over; what does not fit is left out in whole files.
const MAX_PATCH: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct Diff {
    pub patch: String,
    /// Files left out because the patch got too big.
    pub cut: usize,
    /// False: the copy was removed and the patch is that of its branch.
    pub copy: bool,
}

/// Everything the task changed since `base`: committed or not, new files too. None: no copy and no branch.
pub fn diff(folder: &Path, name: &str, base: &str) -> Result<Option<Diff>, String> {
    check_name(name)?;
    if !(7..=64).contains(&base.len()) || !base.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("not a commit".into());
    }
    let top = top_of(folder, name);
    let copy = is_tree(folder, &top);
    let now = if copy {
        save(&top, "The files as they are")?
    } else if let Ok(tip) = git(folder, &["rev-parse", "--verify", "-q", &format!("refs/heads/kompanion/{name}")]) {
        tip
    } else {
        return Ok(None);
    };
    // Every setting of the user that changes how a patch looks is set here, and no program of theirs shows it.
    let patch = git(
        folder,
        &["-c", "core.quotePath=false", "diff", "--no-ext-diff", "--no-textconv", "--no-color", "--src-prefix=a/", "--dst-prefix=b/", "--find-renames", "--unified=3", "--submodule=short", base, &now],
    )?;
    let (patch, cut) = shorten(patch, MAX_PATCH);
    Ok(Some(Diff { patch, cut, copy }))
}

/// Leaves out whole files from the first one that does not fit.
fn shorten(patch: String, max: usize) -> (String, usize) {
    if patch.len() <= max {
        return (patch, 0);
    }
    const START: &str = "diff --git ";
    let mut starts: Vec<usize> = patch.match_indices(&format!("\n{START}")).map(|(i, _)| i + 1).collect();
    if patch.starts_with(START) {
        starts.insert(0, 0);
    }
    let fits = |i: usize| starts.get(i + 1).copied().unwrap_or(patch.len()) <= max;
    let keep = (0..starts.len()).take_while(|i| fits(*i)).count();
    (patch[..starts.get(keep).copied().unwrap_or(0)].to_string(), starts.len() - keep)
}

/// Removes the task's copy. The branch stays, so committed work is never lost; work that is not
/// committed needs `force`, which the server sends only after the user said so.
pub fn remove(folder: &Path, name: &str, force: bool) -> Result<String, String> {
    check_name(name)?; // before anything else: a name with `..` leads to another copy, and `force` does not ask
    let n = match changes(folder, name) {
        Ok(Some(c)) => c.open.len(),
        Ok(None) => return Err("this task has no copy here".into()),
        Err(_) if force => 0, // nothing has to be counted to throw it away
        Err(e) => return Err(e),
    };
    if n > 0 && !force {
        return Err(format!("{n} file{} with work that is not committed, so the copy stays", if n == 1 { "" } else { "s" }));
    }
    let top = top_of(folder, name);
    let mut args = vec!["worktree", "remove"];
    if force {
        args.push("--force");
    }
    let top = text(&top)?;
    args.push(&top);
    git(folder, &args)?;
    points::forget(folder, name)?;
    crate::shield::forget(folder, name);
    Ok(format!("removed; the branch kompanion/{name} stays"))
}

pub mod points;
pub mod ship;

#[cfg(test)]
#[path = "tasktree_tests.rs"]
mod tests;
