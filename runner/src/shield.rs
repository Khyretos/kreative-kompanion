//! SHIELD-01: on Linux a task's commands run behind a shield (bubblewrap). They can write in the task's own copy and
//! nowhere else in the user's files, and see no login, key or socket of the user.
//!
//! The project's `.git` is not there either. A command gets a Git folder of its own, `.kompanion/git/<name>`, which reads
//! the project's objects but keeps what it makes to itself. After each command the runner takes the new commits over:
//! a pack is checked by the project's own Git, and then only the task's branch moves. The runner never starts Git in that
//! folder and never writes there after the first command, because the task can put anything in it.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::tasktree::{git, is_tree};
use crate::tools::Outcome;

/// A task's copy, found by its path alone.
#[derive(Debug, Clone, PartialEq)]
pub struct Copy {
    pub folder: PathBuf,
    pub name: String,
    pub top: PathBuf,
}

/// The copy `path` is in. The outermost one counts: a task can make folders with these names inside its own copy.
pub fn copy_of(path: &Path) -> Option<Copy> {
    let parts: Vec<Component> = path.components().collect();
    let i = parts.windows(3).position(|w| w[0].as_os_str() == ".kompanion" && w[1].as_os_str() == "worktrees")?;
    let folder: PathBuf = parts[..i].iter().collect();
    Some(Copy { name: parts[i + 2].as_os_str().to_str()?.to_string(), top: parts[..i + 3].iter().collect(), folder })
}

/// For the tools that work on files: a path in a copy must not lead out of it through a link, nor to its `.git`, nor
/// may any path lead to the shield's own files. `real` is where the path leads. Every folder on the way is looked up on
/// the disk, because `..` in the words of a path can hide that it goes through a copy.
pub fn stays(asked: &Path, real: &Path) -> Result<(), String> {
    let is = |c: Option<&Component>, name: &str| c.is_some_and(|c| c.as_os_str().eq_ignore_ascii_case(name));
    let parts: Vec<Component> = real.components().collect();
    if let Some(i) = parts.iter().position(|c| is(Some(c), ".kompanion"))
        && (is(parts.get(i + 1), "git") || is(parts.get(i + 1), "worktrees") && is(parts.get(i + 3), ".git"))
    {
        return Err("the .git of a task's copy is not a file to work on".into());
    }
    for on_the_way in asked.ancestors() {
        if let Some(copy) = fs::canonicalize(on_the_way).ok().and_then(|p| copy_of(&p))
            && !real.starts_with(&copy.top)
        {
            return Err(format!("{} leads out of the task's own copy", asked.display()));
        }
    }
    Ok(())
}

/// What the shield is made of, all of it in the project's `.kompanion`, which Git does not show.
struct Parts {
    /// The Git folder of the task's commands.
    git: PathBuf,
    /// Shown as the copy's `.git` file: it points at `git`.
    link: PathBuf,
    /// Their home folder, with the caches of their build tools. Each task has its own.
    home: PathBuf,
    /// Their /tmp.
    tmp: PathBuf,
    /// The project's objects, and those it borrows from other repositories: to read only.
    objects: Vec<PathBuf>,
}

const NOT_RUN: &str = "This command was not run: the shield that keeps a task inside its own copy could not start";

/// Runs `command` in `cwd`, which is inside `copy`. Never without the shield: when it can't start, nothing runs.
pub fn run(copy: &Copy, cwd: &Path, command: &str, envs: &[(String, String)], secs: u64) -> Outcome {
    run_by("bwrap", copy, cwd, command, envs, secs)
}

fn run_by(program: &str, copy: &Copy, cwd: &Path, command: &str, envs: &[(String, String)], secs: u64) -> Outcome {
    let refuse = |why: String| Outcome { ok: false, output: format!("{NOT_RUN}. {why}") };
    // Before anything is read: the command before this one may still bring its commits over.
    let _turn = match Turn::take(&copy.top, TURN) {
        Ok(t) => t,
        Err(e) => return refuse(e),
    };
    if !is_tree(&copy.folder, &copy.top) {
        return refuse(format!("{} is not the copy of a task any more.", copy.top.display()));
    }
    let branch = format!("refs/heads/kompanion/{}", copy.name);
    let ready = prepare(copy, &branch).and_then(|p| Ok((p, git(&copy.folder, &["rev-parse", "--verify", "-q", &format!("{branch}^{{commit}}")])?)));
    let (parts, tip) = match ready {
        Ok(r) => r,
        Err(e) => return refuse(e),
    };
    let home = crate::platform::home_dir();
    let path = std::env::var("PATH").unwrap_or_default();
    let shield = shield_args(&parts, copy, cwd, envs, &path, &home);
    // The runner's own steps start at the top of the copy: another repository inside it is not theirs.
    let at_top = shield_args(&parts, copy, &copy.top, &[], &path, &home);
    if let Err(e) = clear_ways(&parts.tmp, &parts.home, Path::new(&home), &shield) {
        return refuse(e);
    }
    let args = |shield: &[String], inside: &[&str]| -> Vec<String> { shield.iter().cloned().chain(inside.iter().map(|s| s.to_string())).collect() };
    let (own_git, objects) = (parts.git.display().to_string(), parts.objects[0].display().to_string());
    let sync = crate::proc::run_cmd(program, &args(&at_top, &["sh", "-c", SYNC, "sh", &tip, &branch, &own_git]), None, &[], 60);
    if !sync.ok {
        let why = sync.output.trim_end_matches("exit: 1").trim();
        return refuse(if sync.output.starts_with("could not start") {
            "It needs the program bubblewrap (bwrap): install it on this computer, or start the task again with \"Keep commands inside the task's own copy\" off.".into()
        } else if !sync.output.contains("bwrap: ") {
            format!("Git could not get the task's copy ready for it. What it said: {why}")
        } else {
            format!("This computer may not allow it; start the task again with \"Keep commands inside the task's own copy\" off if you want to go on without. What it said: {why}")
        });
    }
    let mut done = crate::proc::run_cmd(program, &args(&shield, &["sh", "-c", "exec sh -c \"$1\"", "sh", command]), None, &[], secs);
    if let Err(e) = take_over(program, copy, &branch, &tip, &args(&at_top, &["timeout", "-k", "5", EXPORT_SECS, "sh", "-c", EXPORT, "sh", &tip, &branch, &objects])) {
        done.ok = false;
        done.output = format!("The new commits could not be taken over into the task's branch, the next command tries it again: {e}\n{}", done.output);
    }
    done
}

/// The copies where a command runs right now. One at a time in each: they share one Git folder, and a second one would put
/// back what the first has not brought over yet. A lock file of Git that is there at the start is left over.
static BUSY: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Longer than one command and the steps around it take.
const TURN: Duration = Duration::from_secs(300);

struct Turn(PathBuf);

impl Turn {
    fn take(top: &Path, wait: Duration) -> Result<Turn, String> {
        let begun = Instant::now();
        let stop = crate::proc::STOP.with(|s| s.borrow().clone());
        loop {
            {
                let mut busy = BUSY.lock().unwrap_or_else(|e| e.into_inner());
                if !busy.iter().any(|b| b == top) {
                    busy.push(top.to_path_buf());
                    return Ok(Turn(top.to_path_buf()));
                }
            }
            if stop.as_ref().is_some_and(|f| f.load(Ordering::Relaxed)) {
                return Err("It was stopped by you before it began.".into());
            }
            if begun.elapsed() > wait {
                return Err("Another command of this task still runs. Try again when it is done.".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        BUSY.lock().unwrap_or_else(|e| e.into_inner()).retain(|b| *b != self.0);
    }
}

/// $1 the last commit of the task's branch in the project, $2 that branch, $3 the commands' own Git folder.
/// First what a stopped or strange command left: locks, and things that are no file where Git would wait for them forever.
/// Then the runner may have moved the branch (a commit from the app, work of another task): the commands' own Git follows it.
/// When it did not move, files, staged work and where HEAD is stay as they are, also when the commands' own branch is ahead:
/// then the last commits could not be brought over, and that is tried again after this command. When both went on, the
/// commands' commits stay under refs/left.
/// The first time there is no list of files yet (the index): without one, Git would take every file for deleted.
const SYNC: &str = r#"find "$3" -path "$3/objects" -prune -o -name '*.lock' -type f -exec rm -f {} +
find "$3/refs" ! -type f ! -type d -exec rm -f {} +
[ -f "$3/HEAD" ] && git rev-parse --git-dir >/dev/null 2>&1 || { rm -rf "$3/HEAD"; echo "ref: $2" >"$3/HEAD"; }
b=$(git rev-parse -q --verify "$2^{commit}")
if [ -n "$b" ]; then
    [ -f "$3/index" ] && git merge-base --is-ancestor "$1" "$b" && exit 0
    git merge-base --is-ancestor "$b" "$1" || git update-ref "refs/left/$b" "$b"
fi
git symbolic-ref HEAD "$2" && git reset -q "$1" >/dev/null"#;

/// The new commits: their last one on a line, then a pack with everything the project does not have yet.
/// $1 and $2 as above, $3 the project's objects. A command may look at another commit or branch (`git checkout main`, `git bisect`): that is no reason
/// to move the task's branch there. Only new commits on top of the branch, as the command left it, come along from elsewhere:
/// a commit that the project has already was only looked at.
const EXPORT: &str = r#"h=$(git rev-parse -q --verify 'HEAD^{commit}') || exit 0
if [ "$(git symbolic-ref -q HEAD)" != "$2" ]; then
    b=$(git rev-parse -q --verify "$2^{commit}") || b=$1
    if ! GIT_OBJECT_DIRECTORY="$3" git cat-file -e "$h" 2>/dev/null && git merge-base --is-ancestor "$b" "$h"; then git update-ref "$2" "$h"; else h=$b; fi
fi
[ "$h" != "$1" ] || exit 0
echo "$h"; printf '%s\n^%s\n' "$h" "$1" | git pack-objects -q --revs --stdout"#;

/// The task can make its Git folder so that Git waits forever.
const EXPORT_SECS: &str = if cfg!(test) { "5" } else { "120" };

/// Makes what the first command of a copy needs. `<name>.ready` stands where no task can write: after it, the runner
/// leaves the task's Git folder alone.
fn prepare(copy: &Copy, branch: &str) -> Result<Parts, String> {
    let at = copy.folder.join(".kompanion");
    let say = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let parts = Parts {
        git: at.join("git").join(&copy.name),
        link: at.join("git").join(format!("{}.link", copy.name)),
        home: at.join("home").join(&copy.name),
        tmp: at.join("tmp").join(&copy.name),
        objects: objects(&copy.folder)?,
    };
    for p in [&parts.home, &parts.tmp, &at.join("git")] {
        fs::create_dir_all(p).map_err(|e| say(p, e))?;
    }
    let ready = at.join("git").join(format!("{}.ready", copy.name));
    if ready.exists() {
        return Ok(parts);
    }
    if parts.git.exists() {
        remove(&parts.git).map_err(|e| say(&parts.git, e))?;
    }
    let text = |p: &Path| p.to_str().map(str::to_string).ok_or_else(|| "the folder name is not plain text".to_string());
    // Its commits have names of the same kind as the project's, or it could not read them.
    let kind = format!("--object-format={}", git(&copy.folder, &["rev-parse", "--show-object-format"])?);
    git(&copy.folder, &["init", "-q", "--bare", "--template=", &kind, &text(&parts.git)?])?;
    let own = |rel: &str, body: String| {
        let p = parts.git.join(rel);
        p.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(&p, body)).map_err(|e| say(&p, e))
    };
    let mut borrowed = String::new();
    for o in &parts.objects {
        borrowed += &format!("{}\n", text(o)?);
    }
    own("objects/info/alternates", borrowed)?;
    own("HEAD", format!("ref: {branch}\n"))?;
    // The other branches and tags to compare with; the points of the tasks and the stash are the user's.
    own("packed-refs", git(&copy.folder, &["for-each-ref", "--format=%(objectname) %(refname)", "refs/heads/", "refs/remotes/", "refs/tags/"])? + "\n")?;
    if let Ok(cut) = fs::read_to_string(copy.folder.join(git(&copy.folder, &["rev-parse", "--git-path", "shallow"])?)) {
        own("shallow", cut)?;
    }
    let mut hidden = String::new();
    let named = git(&copy.folder, &["config", "--type=path", "--get", "core.excludesFile"]).unwrap_or_default();
    let users = users_ignores(&named, std::env::var("XDG_CONFIG_HOME").ok().as_deref(), &crate::platform::home_dir());
    for p in [copy.folder.join(git(&copy.folder, &["rev-parse", "--git-path", "info/exclude"])?), users] {
        hidden += &fs::read_to_string(p).map(|t| t + "\n").unwrap_or_default();
    }
    own("info/exclude", hidden)?;
    let config = parts.git.join("config");
    let set = |k: &str, v: &str| git(&copy.folder, &["config", "--file", &text(&config)?, "--add", k, v]).map(|_| ());
    git(&copy.folder, &["config", "--file", &text(&config)?, "core.bare", "false"])?;
    // Only what makes Git read the files the same way: an address or a header of the project can hold a password.
    let all = git(&copy.folder, &["config", "--list", "-z"])?;
    for (k, v) in all.split('\0').filter_map(|e| e.split_once('\n')).filter(|(k, _)| harmless(k)) {
        set(k, v)?;
    }
    fs::write(&parts.link, format!("gitdir: {}\n", text(&parts.git)?)).map_err(|e| say(&parts.link, e))?;
    fs::write(&ready, "").map_err(|e| say(&ready, e))?;
    Ok(parts)
}

/// The user's own list of files to ignore: the one the settings name, or else where Git looks by itself.
fn users_ignores(named: &str, xdg: Option<&str>, home: &str) -> PathBuf {
    match (named, xdg.filter(|x| !x.is_empty())) {
        ("", Some(x)) => Path::new(x).join("git/ignore"),
        ("", None) => Path::new(home).join(".config/git/ignore"),
        (named, _) => PathBuf::from(named),
    }
}

fn harmless(key: &str) -> bool {
    ["user.name", "user.email", "core.autocrlf", "core.eol", "core.safecrlf", "core.filemode", "core.ignorecase", "core.symlinks", "core.quotepath", "init.defaultbranch"].contains(&key)
        || (key.starts_with("filter.") && [".clean", ".smudge", ".process", ".required"].iter().any(|e| key.ends_with(e)))
}

/// The project's objects folder and the ones it borrows from.
fn objects(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let real = |p: &Path| fs::canonicalize(p).map_err(|e| format!("{}: {e}", p.display()));
    let mut all = vec![real(&folder.join(git(folder, &["rev-parse", "--git-path", "objects"])?))?];
    let mut i = 0;
    while i < all.len() && all.len() < 20 {
        let more = fs::read_to_string(all[i].join("info/alternates")).unwrap_or_default();
        for l in more.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            if let Ok(p) = real(&all[i].join(l))
                && !all.contains(&p)
            {
                all.push(p);
            }
        }
        i += 1;
    }
    Ok(all)
}

/// Folders in the user's home with build tools and nothing secret.
const TOOLS: &[&str] = &[
    ".rustup", ".cargo/bin", ".nvm", ".pyenv", ".asdf", ".volta", ".sdkman", ".bun/bin", ".deno/bin", "go/bin", ".local/bin", ".local/lib",
    ".local/share/mise", ".local/share/uv", ".local/share/fnm", ".local/share/pnpm",
];

/// The computer's own programs and settings. The rest of the disk is simply not there.
const SYSTEM: &[&str] = &["/usr", "/bin", "/sbin", "/lib", "/lib32", "/lib64", "/etc", "/opt", "/nix", "/run/current-system", "/home/linuxbrew"];

fn shield_args(parts: &Parts, copy: &Copy, cwd: &Path, envs: &[(String, String)], path: &str, home: &str) -> Vec<String> {
    let mut a: Vec<String> = [
        "--unshare-user", "--unshare-pid", "--unshare-ipc", "--unshare-uts", "--unshare-cgroup-try", "--new-session", "--die-with-parent", "--clearenv",
        "--proc", "/proc", "--dev", "/dev",
    ]
    .map(String::from)
    .to_vec();
    let mut mount = |how: &str, from: &Path, to: &Path| a.extend([how.to_string(), from.display().to_string(), to.display().to_string()]);
    for p in SYSTEM {
        mount("--ro-bind-try", Path::new(p), Path::new(p));
    }
    // The names of other computers: on many Linux systems this file is a link into /run, which is not there.
    if let Ok(p) = fs::canonicalize("/etc/resolv.conf")
        && !p.starts_with("/etc")
    {
        mount("--ro-bind", &p, &p);
    }
    let home = Path::new(home);
    mount("--bind", &parts.tmp, Path::new("/tmp"));
    mount("--bind", &parts.home, home);
    let in_path = std::env::split_paths(path).filter(|p| p.starts_with(home) && p != home);
    for p in TOOLS.iter().map(|t| home.join(t)).chain(in_path) {
        mount("--ro-bind-try", &p, &p);
    }
    for o in &parts.objects {
        mount("--ro-bind", o, o);
    }
    mount("--bind", &parts.git, &parts.git);
    mount("--bind", &copy.top, &copy.top);
    mount("--ro-bind", &parts.link, &copy.top.join(".git"));
    let keep = ["USER", "LOGNAME", "LANG", "LC_ALL", "LC_CTYPE", "TZ", "TERM"].iter().filter_map(|k| Some((k.to_string(), std::env::var(k).ok()?)));
    let own = [("PATH", path), ("HOME", &*home.display().to_string()), ("GIT_TERMINAL_PROMPT", "0")].map(|(k, v)| (k.to_string(), v.to_string()));
    for (k, v) in keep.chain(own).chain(envs.iter().cloned()) {
        a.extend(["--setenv".to_string(), k, v]);
    }
    a.extend(["--chdir".to_string(), cwd.display().to_string()]);
    a
}

/// The two folders that a task may change and that stay for its next command, wherever folders are shown inside them.
fn clear_ways(tmp: &Path, own_home: &Path, home: &Path, args: &[String]) -> Result<(), String> {
    clear_way(tmp, Path::new("/tmp"), args)?;
    clear_way(own_home, home, args)
}

/// Folders are shown inside the task's home folder and its /tmp, and bubblewrap makes the places for them before the wall is closed.
/// A link that a task left on the way there could lead it to the user's files, so links on those ways go first.
fn clear_way(own: &Path, home: &Path, args: &[String]) -> Result<(), String> {
    for w in args.windows(3).filter(|w| w[0].starts_with("--bind") || w[0].starts_with("--ro-bind")) {
        let Ok(rest) = Path::new(&w[2]).strip_prefix(home) else { continue };
        let mut at = own.to_path_buf();
        let say = |at: &Path, e: std::io::Error| format!("{}: {e}", at.display());
        for part in rest.components() {
            // A folder that the task closed for everyone would hide its links from the runner, and not from bubblewrap.
            open_up(&at).map_err(|e| say(&at, e))?;
            at.push(part);
            match fs::symlink_metadata(&at) {
                Ok(m) if m.is_dir() => {}
                Ok(m) if m.file_type().is_symlink() => {
                    fs::remove_file(&at).map_err(|e| say(&at, e))?;
                    break;
                }
                Ok(_) => break, // a file: nothing is behind it
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                Err(e) => return Err(say(&at, e)),
            }
        }
    }
    Ok(())
}

/// Gives the owner of a folder its rights back. Only for what is known to be a folder: a link would be followed.
#[cfg(unix)]
fn open_up(folder: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::symlink_metadata(folder)?.permissions().mode();
    if mode & 0o700 == 0o700 { Ok(()) } else { fs::set_permissions(folder, fs::Permissions::from_mode((mode & 0o7777) | 0o700)) }
}

#[cfg(not(unix))]
fn open_up(_: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Removes a folder that a task could write in, also when folders in it are read-only (the packages of Go are).
fn remove(folder: &Path) -> std::io::Result<()> {
    let mut to_do = vec![folder.to_path_buf()];
    while let Some(f) = to_do.pop() {
        if !fs::symlink_metadata(&f).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        open_up(&f)?;
        for e in fs::read_dir(&f)?.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
            to_do.push(e.path());
        }
    }
    fs::remove_dir_all(folder)
}

/// Whether commands of this task ran behind the shield, also when its copy is gone since. Then its files and its branch
/// are not to be trusted with programs outside.
pub fn used(folder: &Path, name: &str) -> bool {
    let at = folder.join(".kompanion/git");
    at.join(format!("{name}.ready")).exists() || at.join(format!("{name}.was")).exists()
}

/// The copy `top` starts with work of such a task.
pub fn remember(folder: &Path, top: &Path) -> Result<(), String> {
    let name = top.file_name().and_then(|n| n.to_str()).ok_or("no name")?;
    let at = folder.join(".kompanion/git");
    fs::create_dir_all(&at).and_then(|()| fs::write(at.join(format!("{name}.was")), "")).map_err(|e| format!("{}: {e}", at.display()))
}

/// Brings the commits of the commands into the project. What comes out of the shield is only data here: a commit name
/// and a pack, and the project's Git checks both. The branch moves only from where it was.
fn take_over(program: &str, copy: &Copy, branch: &str, tip: &str, export: &[String]) -> Result<(), String> {
    let mut child = Command::new(program).args(export).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let mut out = BufReader::new(child.stdout.take().ok_or("no answer")?);
    let mut first = Vec::new();
    let read = (&mut out).take(80).read_until(b'\n', &mut first).map_err(|e| e.to_string());
    let new = String::from_utf8_lossy(&first).trim().to_string();
    if read? == 0 {
        return match child.wait() {
            Ok(s) if s.success() => Ok(()),
            _ => Err("Git in the task's copy failed or took too long".into()),
        };
    }
    let stored = if [40, 64].contains(&new.len()) && new.bytes().all(|b| b.is_ascii_hexdigit()) { store(&copy.folder, &mut out) } else { Err("the answer is no commit".into()) };
    drop(out);
    let _ = child.kill();
    let _ = child.wait();
    stored?;
    // Everything the commit needs is there now.
    git(&copy.folder, &["rev-list", "--objects", "--quiet", &new, &format!("^{tip}")])?;
    git(&copy.folder, &["update-ref", branch, &new, tip])?;
    // Only the list of files follows; `git reset` would also read the files, with the filters of the user.
    git(&copy.top, &["read-tree", "--reset", "HEAD"]).map(|_| ())
}

fn store(folder: &Path, pack: &mut impl Read) -> Result<(), String> {
    let mut cmd = Command::new("git");
    cmd.current_dir(folder).args(["index-pack", "--stdin"]).env_remove("GIT_DIR").env_remove("GIT_OBJECT_DIRECTORY");
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    if let Some(mut to) = child.stdin.take() {
        let _ = std::io::copy(pack, &mut to).and_then(|_| to.flush()); // when it stops early, its own words follow
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

/// The copy is gone: so is what its commands had.
pub fn forget(folder: &Path, name: &str) {
    let at = folder.join(".kompanion");
    let ready = at.join("git").join(format!("{name}.ready"));
    let _ = fs::rename(ready, at.join("git").join(format!("{name}.was")));
    let _ = fs::remove_file(at.join("git").join(format!("{name}.link")));
    let _ = remove(&at.join("git").join(name));
    let _ = remove(&at.join("tmp").join(name));
    let _ = remove(&at.join("home").join(name));
}

#[cfg(test)]
#[path = "shield_tests.rs"]
mod tests;
