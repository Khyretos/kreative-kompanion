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
    // Git for Windows gives files its own line ends unless the repo says otherwise; the tests compare whole files.
    sh(&r, &["config", "core.autocrlf", "false"]);
    fs::write(r.join("a.txt"), "one\n").unwrap();
    fs::write(r.join("app/b.txt"), "two\n").unwrap();
    sh(&r, &["add", "-A"]);
    sh(&r, &["commit", "-q", "-m", "first"]);
    r
}

#[test]
fn a_task_gets_its_own_copy_and_branch_and_the_users_folder_stays_as_it_was() {
    let r = repo("own");
    let t = ensure(&r, "fix-login-1a2b", &[]).unwrap().unwrap();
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
    let first = ensure(&r, "t1", &[]).unwrap().unwrap();
    fs::write(first.folder.join("new.txt"), "x").unwrap();
    sh(&r, &["commit", "-q", "--allow-empty", "-m", "main moved"]);
    let second = ensure(&r, "t1", &[]).unwrap().unwrap();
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
    let t = ensure(&r.join("app"), "t1", &[]).unwrap().unwrap();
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
    assert!(ensure(&base, "t1", &[]).unwrap().is_none());
    assert!(!base.join(".kompanion").exists());
    sh(&base, &["init", "-q", "-b", "main"]);
    assert!(ensure(&base, "t1", &[]).unwrap().is_none());
    assert!(!base.join(".kompanion").exists());
}

#[test]
fn a_strange_name_is_refused() {
    let r = repo("name");
    for bad in ["", "../x", "a/b", "-x", "A", "a b", "a..b", &"a".repeat(61)] {
        assert!(ensure(&r, bad, &[]).is_err(), "{bad:?}");
        assert!(remove(&r, bad, true).is_err(), "{bad:?}");
    }
    assert!(!r.join(".kompanion").exists());
}

#[test]
fn changes_lists_open_files_and_commits() {
    let r = repo("changes");
    let t = ensure(&r, "t1", &[]).unwrap().unwrap();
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
    let t = ensure(&r, "t1", &[]).unwrap().unwrap();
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
    let again = ensure(&r, "t1", &[]).unwrap().unwrap();
    assert!(!again.created && again.folder.join("new.txt").exists());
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
    assert!(ensure(&r, "t1", &[]).is_err());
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
    ensure(&r, "t1", &[]).unwrap().unwrap();
    assert!(!r.join(".git/ran").exists());

    let r = repo("link");
    let outside = r.parent().unwrap().join("outside");
    fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, r.join(".kompanion")).unwrap();
    assert!(ensure(&r, "t1", &[]).is_err());
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[test]
fn a_task_that_builds_on_others_starts_with_their_work_and_leaves_their_copies_alone() {
    let r = repo("after");
    let a = ensure(&r, "a", &[]).unwrap().unwrap();
    fs::write(a.folder.join("a.txt"), "from a\n").unwrap();
    fs::write(a.folder.join("new.txt"), "new from a\n").unwrap();
    let b = ensure(&r, "b", &[]).unwrap().unwrap();
    fs::write(b.folder.join("app/b.txt"), "from b\n").unwrap();
    sh(&b.folder, &["commit", "-q", "-am", "b"]);
    remove(&r, "b", false).unwrap(); // its branch still has the work

    let before = sh(&a.folder, &["status", "--porcelain"]);
    let c = ensure(&r, "c", &["a".into(), "b".into(), "gone".into()]).unwrap().unwrap();
    assert_eq!(fs::read_to_string(c.folder.join("a.txt")).unwrap(), "from a\n");
    assert_eq!(fs::read_to_string(c.folder.join("new.txt")).unwrap(), "new from a\n");
    assert_eq!(fs::read_to_string(c.folder.join("app/b.txt")).unwrap(), "from b\n");
    assert_eq!(c.base, sh(&c.folder, &["rev-parse", "HEAD"]), "what it builds on is not its own change");
    assert_eq!(sh(&c.folder, &["status", "--porcelain"]), "");
    assert_eq!(sh(&a.folder, &["status", "--porcelain"]), before);
    assert_eq!(sh(&a.folder, &["rev-parse", "HEAD"]), a.base, "no commit appeared on the other task's branch");
    assert_eq!(fs::read_to_string(r.join("a.txt")).unwrap(), "one\n");
}

#[test]
fn work_that_does_not_fit_together_makes_no_copy() {
    let r = repo("clash");
    for (name, text) in [("a", "from a\n"), ("b", "from b\n")] {
        let t = ensure(&r, name, &[]).unwrap().unwrap();
        fs::write(t.folder.join("a.txt"), text).unwrap();
    }
    let e = ensure(&r, "c", &["a".into(), "b".into()]).unwrap_err();
    assert!(e.contains("the work of b does not fit"), "{e}");
    assert!(!r.join(".kompanion/worktrees/c").exists());
    assert_eq!(sh(&r, &["branch", "--list", "kompanion/c"]), "");
    assert!(ensure(&r, "d", &["a".into()]).unwrap().unwrap().created, "it works again without the clash");
}

#[test]
fn the_diff_has_committed_open_and_new_work_and_touches_nothing() {
    let r = repo("diff");
    sh(&r, &["config", "diff.noprefix", "true"]);
    sh(&r, &["config", "color.ui", "always"]);
    let t = ensure(&r, "t1", &[]).unwrap().unwrap();
    assert_eq!(diff(&r, "t1", &t.base).unwrap().unwrap(), Diff { patch: String::new(), cut: 0, copy: true });
    fs::write(t.folder.join("a.txt"), "committed\n").unwrap();
    sh(&t.folder, &["commit", "-q", "-am", "work"]);
    fs::write(t.folder.join("app/b.txt"), "open\n").unwrap();
    fs::write(t.folder.join("n\u{e9}w.txt"), "new\n").unwrap();
    let before = sh(&t.folder, &["status", "--porcelain"]);
    let d = diff(&r, "t1", &t.base).unwrap().unwrap();
    for part in ["diff --git a/a.txt b/a.txt", "-one\n+committed", "+++ b/app/b.txt", "+++ b/n\u{e9}w.txt", "new file mode"] {
        assert!(d.patch.contains(part), "{part} in {}", d.patch);
    }
    assert_eq!(sh(&t.folder, &["status", "--porcelain"]), before);
    let left = fs::read_dir(r.join(".git/worktrees/t1")).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().starts_with("kompanion-index")).count();
    assert_eq!(left, 0);
    // The copy is gone, the branch still shows its own work.
    remove(&r, "t1", true).unwrap();
    let d = diff(&r, "t1", &t.base).unwrap().unwrap();
    assert!(!d.copy && d.patch.contains("+committed") && !d.patch.contains("+open"));
    assert_eq!(diff(&r, "other", &t.base).unwrap(), None);
    assert!(diff(&r, "t1", "--output=/tmp/x").is_err());
}

#[test]
fn a_patch_that_is_too_big_loses_whole_files() {
    let file = |n: usize| format!("diff --git a/{n} b/{n}\n+{}\n", "x".repeat(50));
    let all: String = (0..4).map(file).collect();
    assert_eq!(shorten(all.clone(), 10_000), (all.clone(), 0));
    assert_eq!(shorten(all.clone(), file(0).len() * 2 + 5), (file(0) + &file(1), 2));
    assert_eq!(shorten(all, 5), (String::new(), 4));
}

/// Ubuntu 22.04 has Git 2.34, which does not know `worktree list -z`: without the second try no copy was found there.
#[test]
fn an_older_git_finds_the_copies_too() {
    let r = repo("older");
    let t = ensure(&r, "t1", &[]).unwrap().unwrap();
    let older = |args: &[&str]| if args.contains(&"-z") { Err("error: unknown switch `z'".to_string()) } else { git(&r, args) };
    assert_eq!(copies(older), copies(|args| git(&r, args)));
    assert!(copies(older).iter().any(|p| fs::canonicalize(p).unwrap() == fs::canonicalize(&t.top).unwrap()));
    assert!(copies(|_| Err("no git".into())).is_empty());
}

/// A forced remove asks nothing, so its name must be right before Git gets it.
#[test]
fn a_forced_remove_with_a_strange_name_removes_nothing() {
    let r = repo("strange");
    let copy = ensure(&r, "t1", &[]).unwrap().unwrap();
    sh(&r, &["worktree", "add", "-q", "-b", "mine", "other"]);
    fs::write(r.join("other/open.txt"), "not committed").unwrap();
    fs::write(copy.top.join("open.txt"), "not committed").unwrap();
    for name in ["../../other", "t2/../../../other", "x/../t1", "../worktrees/t1", "T1", ""] {
        assert_eq!(remove(&r, name, true), Err("not a valid task name".into()), "{name:?}");
    }
    assert!(r.join("other/open.txt").exists() && copy.top.join("open.txt").exists());
}
