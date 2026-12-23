use super::super::ensure;
use super::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn sh(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").current_dir(dir).args(["-c", "user.name=T", "-c", "user.email=t@example.com"]).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A bare "server.git", a clone of it in "app" with one commit on main, and a task copy "t1"; gives (server, app, copy).
fn start(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("kk-ship-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join("app")).unwrap();
    let base = crate::platform::plain_path(&fs::canonicalize(&base).unwrap());
    let (server, app) = (base.join("server.git"), base.join("app"));
    sh(&base, &["init", "-q", "--bare", "-b", "main", "server.git"]);
    sh(&app, &["init", "-q", "-b", "main"]);
    sh(&app, &["config", "core.autocrlf", "false"]); // whole files are compared, also on Windows
    sh(&app, &["config", "user.name", "Ada"]);
    sh(&app, &["config", "user.email", "ada@example.com"]);
    fs::write(app.join("a.txt"), "one\n").unwrap();
    sh(&app, &["add", "-A"]);
    sh(&app, &["commit", "-q", "-m", "first"]);
    sh(&app, &["remote", "add", "origin", server.to_str().unwrap()]);
    sh(&app, &["push", "-q", "-u", "origin", "main"]);
    let copy = ensure(&app, "t1", &[]).unwrap().unwrap().folder;
    (server, app, copy)
}

#[test]
fn an_address_becomes_a_site_and_a_repo_without_its_password() {
    let is = |url: &str, site: &str, repo: &str| assert_eq!(site_of(url), Some((site.to_string(), repo.to_string())), "{url}");
    is("https://github.com/ada/app.git", "https://github.com", "ada/app");
    is("https://ada:pw@git.example.com:3000/ada/app.git/", "https://git.example.com:3000", "ada/app");
    is("http://localhost:3000/ada/app", "http://localhost:3000", "ada/app");
    is("https://example.com/git/ada/app.git", "https://example.com/git", "ada/app");
    is("git@github.com:ada/app.git", "https://github.com", "ada/app");
    is("ssh://git@git.example.com:2222/ada/app.git", "https://git.example.com", "ada/app");
    is("ssh://git@ssh.github.com:443/ada/app.git", "https://github.com", "ada/app");
    for no in ["/home/ada/app.git", "../app.git", "file:///home/ada/app.git", "C:\\work\\app", "C:/work/app", "https://github.com/app", "", "https://github.com/a b/app"] {
        assert_eq!(site_of(no), None, "{no}");
    }
}

#[test]
fn passwords_in_an_error_are_hidden() {
    assert_eq!(clean("fatal: https://ada:pw@git.example.com/x: no\n"), "fatal: https://git.example.com/x: no");
    assert_eq!(clean("see https://git.example.com/x and mail a@b.c"), "see https://git.example.com/x and mail a@b.c");
}

#[test]
fn the_target_is_the_remote_and_the_branch_the_work_goes_into() {
    let (_, app, _) = start("target");
    let t = target(&app).unwrap().unwrap();
    assert_eq!((t.remote.as_str(), t.base.as_str(), t.site), ("origin", "main", None));
    sh(&app, &["remote", "set-url", "origin", "https://ada:pw@git.example.com/ada/app.git"]);
    sh(&app, &["checkout", "-q", "-b", "wip"]);
    let t = target(&app).unwrap().unwrap();
    assert_eq!(t.site, Some(("https://git.example.com".into(), "ada/app".into())));
    assert_eq!(t.base, "main", "a branch of the user's own that the server does not have is no target");
    sh(&app, &["remote", "remove", "origin"]);
    assert_eq!(target(&app).unwrap(), None);
}

#[test]
fn a_commit_takes_all_open_work_and_has_the_users_name() {
    let (_, app, copy) = start("commit");
    fs::write(copy.join("a.txt"), "two\n").unwrap();
    fs::write(copy.join("new.txt"), "x\n").unwrap();
    assert!(commit(&app, "t1", "Add x\n\nBecause.").unwrap());
    assert_eq!(sh(&copy, &["status", "--porcelain"]), "");
    assert_eq!(sh(&copy, &["log", "-1", "--format=%an <%ae>|%s|%b"]), "Ada <ada@example.com>|Add x|Because.");
    assert!(!commit(&app, "t1", "Again").unwrap(), "nothing left to commit");
    assert_eq!(sh(&copy, &["rev-list", "--count", "HEAD"]), "2");
    fs::write(copy.join("a.txt"), "three\n").unwrap();
    assert!(commit(&app, "t1", "  ").is_err(), "a commit needs a title");
    // Only what is missing is filled in. An empty value here also hides a name of the computer the test runs on.
    sh(&app, &["config", "user.email", ""]);
    assert!(commit(&app, "t1", "No address").unwrap());
    assert_eq!(sh(&copy, &["log", "-1", "--format=%an <%ae>|%cn <%ce>"]), "Ada <kompanion@localhost>|Ada <kompanion@localhost>");
    assert!(commit(&app, "t2", "x").is_err(), "no copy");
}

#[test]
fn a_push_sends_only_the_tasks_branch_and_never_by_force() {
    let (server, app, copy) = start("push");
    sh(&app, &["branch", "secret-plan"]);
    fs::write(copy.join("a.txt"), "two\n").unwrap();
    commit(&app, "t1", "Two").unwrap();
    super::super::points::save_point(&app, "t1", "p").unwrap();
    push(&app, "t1", "origin").unwrap();
    assert_eq!(sh(&server, &["for-each-ref", "--format=%(refname)"]), "refs/heads/kompanion/t1\nrefs/heads/main");
    assert_eq!(sh(&server, &["rev-parse", "kompanion/t1"]), sh(&copy, &["rev-parse", "HEAD"]));
    push(&app, "t1", "origin").unwrap();

    // Someone else worked on the branch: their work must stay.
    sh(&copy, &["commit", "-q", "--amend", "-m", "Other history"]);
    let theirs = sh(&server, &["rev-parse", "kompanion/t1"]);
    assert!(push(&app, "t1", "origin").is_err());
    assert_eq!(sh(&server, &["rev-parse", "kompanion/t1"]), theirs);
    for remote in ["--force", "nowhere", ""] {
        assert!(push(&app, "t1", remote).is_err(), "{remote}");
    }
}

#[test]
fn the_link_to_open_a_pull_request_by_hand() {
    assert_eq!(compare_link("https://git.example.com", "ada/app", "main", "kompanion/t1"), "https://git.example.com/ada/app/compare/main...kompanion/t1");
    assert_eq!(compare_link("https://github.com", "ada/app", "dev/a b", "kompanion/t1"), "https://github.com/ada/app/compare/dev/a%20b...kompanion/t1?expand=1");
}

#[test]
fn a_stored_login_is_read_the_way_git_gives_it() {
    assert_eq!(login_in("protocol=https\nhost=x\nusername=ada\npassword=p=w d\n"), Some(("ada".into(), "p=w d".into())));
    assert_eq!(login_in("username=ada\n"), None);
    assert_eq!(login_in("username=ada\npassword=\n"), None);
}
