use super::*;
use std::path::PathBuf;

fn sh(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").current_dir(dir).args(["-c", "user.name=T", "-c", "user.email=t@example.com"]).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A new temp folder with a repo in "repo/" that has one commit (a.txt, app/b.txt).
fn repo(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("kk-tree-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join("repo/app")).unwrap();
    let r = fs::canonicalize(base.join("repo")).unwrap();
    sh(&r, &["init", "-q", "-b", "main"]);
    fs::write(r.join("a.txt"), "one\n").unwrap();
    fs::write(r.join("app/b.txt"), "two\n").unwrap();
    sh(&r, &["add", "-A"]);
    sh(&r, &["commit", "-q", "-m", "first"]);
    r
}

#[test]
fn a_task_gets_its_own_copy_and_branch_and_the_users_folder_stays_as_it_was() {
    let r = repo("own");
    let t = ensure(&r, "fix-login-1a2b").unwrap().unwrap();
    assert_eq!(t.branch, "kompanion/fix-login-1a2b");
    assert_eq!(t.top, r.join(".kompanion/worktrees/fix-login-1a2b"));
    assert_eq!(t.folder, t.top);
    assert_eq!(t.base, sh(&r, &["rev-parse", "HEAD"]));
    assert!(t.created);
    fs::write(t.folder.join("a.txt"), "changed\n").unwrap();
    assert_eq!(fs::read_to_string(r.join("a.txt")).unwrap(), "one\n");
    assert_eq!(sh(&r, &["status", "--porcelain"]), "", "the copy does not show up in the user's folder");
    assert_eq!(sh(&r, &["branch", "--show-current"]), "main");
    assert_eq!(sh(&t.folder, &["branch", "--show-current"]), "kompanion/fix-login-1a2b");
}

#[test]
fn a_second_run_finds_the_same_copy_with_its_changes() {
    let r = repo("again");
    let first = ensure(&r, "t1").unwrap().unwrap();
    fs::write(first.folder.join("new.txt"), "x").unwrap();
    sh(&r, &["commit", "-q", "--allow-empty", "-m", "main moved"]);
    let second = ensure(&r, "t1").unwrap().unwrap();
    assert!(!second.created);
    assert_eq!((second.folder.clone(), second.branch.clone()), (first.folder, first.branch));
    assert_eq!(second.base, first.base, "the base stays the commit the branch started from");
    assert!(second.folder.join("new.txt").exists());
    let exclude = fs::read_to_string(r.join(".git/info/exclude")).unwrap();
    assert_eq!(exclude.lines().filter(|l| *l == "/.kompanion/" || *l == ".kompanion/").count(), 1);
}

#[test]
fn a_project_in_a_subfolder_keeps_its_copy_inside_that_subfolder() {
    let r = repo("sub");
    let t = ensure(&r.join("app"), "t1").unwrap().unwrap();
    assert_eq!(t.top, r.join("app/.kompanion/worktrees/t1"));
    assert_eq!(t.folder, t.top.join("app"));
    assert!(t.folder.join("b.txt").exists());
    assert_eq!(sh(&r, &["status", "--porcelain"]), "");
}

#[test]
fn without_git_or_without_a_commit_there_is_no_copy() {
    let base = std::env::temp_dir().join(format!("kk-tree-{}-none", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    assert!(ensure(&base, "t1").unwrap().is_none());
    assert!(!base.join(".kompanion").exists());
    sh(&base, &["init", "-q", "-b", "main"]);
    assert!(ensure(&base, "t1").unwrap().is_none());
    assert!(!base.join(".kompanion").exists());
}

#[test]
fn a_strange_name_is_refused() {
    let r = repo("name");
    for bad in ["", "../x", "a/b", "-x", "A", "a b", "a..b", &"a".repeat(61)] {
        assert!(ensure(&r, bad).is_err(), "{bad:?}");
        assert!(remove(&r, bad, true).is_err(), "{bad:?}");
    }
    assert!(!r.join(".kompanion").exists());
}

#[test]
fn changes_lists_open_files_and_commits() {
    let r = repo("changes");
    let t = ensure(&r, "t1").unwrap().unwrap();
    let c = changes(&r, "t1").unwrap().unwrap();
    assert_eq!((c.open.len(), c.commits), (0, 0));
    fs::write(t.folder.join("a.txt"), "changed\n").unwrap();
    fs::write(t.folder.join("with space.txt"), "x").unwrap();
    sh(&t.folder, &["add", "a.txt"]);
    sh(&t.folder, &["commit", "-q", "-m", "work"]);
    let c = changes(&r, "t1").unwrap().unwrap();
    assert_eq!((c.open, c.commits), (vec!["with space.txt".to_string()], 1));
    assert!(changes(&r, "other").unwrap().is_none());
}

#[test]
fn a_copy_with_open_work_is_kept_unless_the_user_said_so_and_the_branch_always_stays() {
    let r = repo("remove");
    let t = ensure(&r, "t1").unwrap().unwrap();
    fs::write(t.folder.join("new.txt"), "x").unwrap();
    let e = remove(&r, "t1", false).unwrap_err();
    assert!(e.contains("1 file") && e.contains("not committed"), "{e}");
    assert!(t.folder.join("new.txt").exists());
    sh(&t.folder, &["add", "-A"]);
    sh(&t.folder, &["commit", "-q", "-m", "work"]);
    remove(&r, "t1", false).unwrap();
    assert!(!t.top.exists());
    assert_eq!(sh(&r, &["log", "-1", "--format=%s", "kompanion/t1"]), "work");
    // The task runs again: its branch comes back with the work on it.
    let again = ensure(&r, "t1").unwrap().unwrap();
    assert!(again.created && again.folder.join("new.txt").exists());
    fs::write(again.folder.join("open.txt"), "x").unwrap();
    remove(&r, "t1", true).unwrap();
    assert!(!again.top.exists());
    assert!(remove(&r, "t1", false).is_err(), "nothing to remove");
}

#[test]
fn a_folder_in_the_way_is_never_touched() {
    let r = repo("way");
    let p = r.join(".kompanion/worktrees/t1");
    fs::create_dir_all(&p).unwrap();
    fs::write(p.join("mine.txt"), "x").unwrap();
    assert!(ensure(&r, "t1").is_err());
    assert!(remove(&r, "t1", true).is_err());
    assert!(p.join("mine.txt").exists());
}

#[cfg(unix)]
#[test]
fn the_repos_own_hooks_do_not_run_and_a_link_out_of_the_folder_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let r = repo("hooks");
    let hook = r.join(".git/hooks/post-checkout");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, "#!/bin/sh\ntouch \"$(git rev-parse --git-common-dir)/ran\"\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    ensure(&r, "t1").unwrap().unwrap();
    assert!(!r.join(".git/ran").exists());

    let r = repo("link");
    let outside = r.parent().unwrap().join("outside");
    fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, r.join(".kompanion")).unwrap();
    assert!(ensure(&r, "t1").is_err());
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}
