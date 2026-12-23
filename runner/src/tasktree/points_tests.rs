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

/// A repo with one commit (a.txt, sub/b.txt) and a task copy "t1"; gives (the repo, the copy).
fn start(tag: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("kk-points-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join("sub")).unwrap();
    let r = crate::platform::plain_path(&fs::canonicalize(&base).unwrap());
    sh(&r, &["init", "-q", "-b", "main"]);
    sh(&r, &["config", "core.autocrlf", "false"]); // whole files are compared, also on Windows
    fs::write(r.join("a.txt"), "one\n").unwrap();
    fs::write(r.join("sub/b.txt"), "two\n").unwrap();
    fs::write(r.join(".gitignore"), "build/\n").unwrap();
    sh(&r, &["add", "-A"]);
    sh(&r, &["commit", "-q", "-m", "first"]);
    let copy = ensure(&r, "t1", &[]).unwrap().unwrap().folder;
    (r, copy)
}
fn read(p: PathBuf) -> Option<String> {
    fs::read_to_string(p).ok()
}
fn labels(r: &Path) -> Vec<String> {
    points(r, "t1").unwrap().into_iter().map(|p| p.label).collect()
}

#[test]
fn a_point_is_kept_outside_the_branch_and_touches_nothing() {
    let (r, c) = start("keep");
    let head = sh(&c, &["rev-parse", "HEAD"]);
    fs::write(c.join("a.txt"), "changed\n").unwrap();
    fs::write(c.join("new.txt"), "new\n").unwrap();
    let before = sh(&c, &["status", "--porcelain"]);
    let p = save_point(&r, "t1", "Step 1: change a").unwrap().unwrap();
    assert_eq!((p.id.as_str(), p.label.as_str()), ("1", "Step 1: change a"));
    assert!(p.at > 1_700_000_000);
    assert_eq!(sh(&c, &["status", "--porcelain"]), before);
    assert_eq!(sh(&c, &["rev-parse", "HEAD"]), head);
    assert_eq!(sh(&r, &["branch", "--format=%(refname:short)"]), "kompanion/t1\nmain", "no branch of its own");
    assert_eq!(sh(&c, &["log", "--oneline"]).lines().count(), 1);
    assert_eq!(points(&r, "t1").unwrap(), vec![p]);
}

#[test]
fn the_same_files_make_no_second_point_and_the_newest_comes_first() {
    let (r, c) = start("same");
    assert_eq!(save_point(&r, "t1", "Before the start").unwrap().unwrap().id, "1", "also without any change yet");
    assert_eq!(save_point(&r, "t1", "Step 1").unwrap(), None);
    for i in 2..=11 {
        fs::write(c.join("a.txt"), format!("{i}\n")).unwrap();
        assert_eq!(save_point(&r, "t1", &format!("Step {i}")).unwrap().unwrap().id, i.to_string());
    }
    let l = labels(&r);
    assert_eq!((l.len(), l[0].as_str(), l[1].as_str(), l[10].as_str()), (11, "Step 11", "Step 10", "Before the start"));
}

#[test]
fn going_back_puts_every_file_back_and_can_be_undone() {
    let (r, c) = start("back");
    fs::write(c.join("a.txt"), "good\n").unwrap();
    fs::write(c.join("keep.txt"), "keep\n").unwrap();
    save_point(&r, "t1", "Good").unwrap().unwrap();
    fs::write(c.join("a.txt"), "bad\n").unwrap();
    fs::remove_file(c.join("keep.txt")).unwrap();
    fs::remove_file(c.join("sub/b.txt")).unwrap();
    fs::create_dir_all(c.join("extra")).unwrap();
    fs::write(c.join("extra/x.txt"), "x\n").unwrap();
    fs::create_dir_all(c.join("build")).unwrap();
    fs::write(c.join("build/out.o"), "built\n").unwrap();
    let head = sh(&c, &["rev-parse", "HEAD"]);

    restore(&r, "t1", "1").unwrap();
    assert_eq!(read(c.join("a.txt")).as_deref(), Some("good\n"));
    assert_eq!(read(c.join("keep.txt")).as_deref(), Some("keep\n"));
    assert_eq!(read(c.join("sub/b.txt")).as_deref(), Some("two\n"));
    assert_eq!(read(c.join("extra/x.txt")), None);
    assert_eq!(read(c.join("build/out.o")).as_deref(), Some("built\n"), "a file git ignores is not ours to remove");
    assert_eq!(sh(&c, &["rev-parse", "HEAD"]), head, "the branch does not move");
    assert_eq!(read(r.join("a.txt")).as_deref(), Some("one\n"), "the user's own files stay");

    assert_eq!(labels(&r), ["Before going back to: Good", "Good"]);
    restore(&r, "t1", "2").unwrap();
    assert_eq!(read(c.join("a.txt")).as_deref(), Some("bad\n"));
    assert_eq!(read(c.join("keep.txt")), None);
    assert_eq!(read(c.join("extra/x.txt")).as_deref(), Some("x\n"));
}

#[test]
fn what_was_staged_after_the_point_does_not_come_back_in_a_commit() {
    let (r, c) = start("staged");
    fs::write(c.join("a.txt"), "good\n").unwrap();
    save_point(&r, "t1", "Good").unwrap().unwrap();
    fs::write(c.join("new.txt"), "discarded\n").unwrap();
    fs::write(c.join("a.txt"), "bad\n").unwrap();
    sh(&c, &["add", "-A"]);
    restore(&r, "t1", "1").unwrap();
    assert_eq!(read(c.join("a.txt")).as_deref(), Some("good\n"));
    assert_eq!(sh(&c, &["diff", "--cached", "--name-only"]), "");
    assert_eq!(sh(&c, &["status", "--porcelain"]), "M a.txt", "only what the point has over the last commit");
}

#[test]
fn a_commit_of_the_worker_after_the_point_stays_in_the_branch() {
    let (r, c) = start("commit");
    save_point(&r, "t1", "Before the start").unwrap().unwrap();
    fs::write(c.join("a.txt"), "committed\n").unwrap();
    sh(&c, &["commit", "-q", "-am", "work"]);
    let head = sh(&c, &["rev-parse", "HEAD"]);
    restore(&r, "t1", "1").unwrap();
    assert_eq!(read(c.join("a.txt")).as_deref(), Some("one\n"));
    assert_eq!(sh(&c, &["rev-parse", "HEAD"]), head);
}

#[test]
fn unknown_points_and_strange_words_are_refused() {
    let (r, c) = start("odd");
    save_point(&r, "t1", "One\nTwo  \u{7}").unwrap().unwrap();
    assert_eq!(labels(&r), ["One Two"], "a label is one plain line");
    fs::write(c.join("a.txt"), "x\n").unwrap();
    for id in ["2", "", "../1", "main", "-1", "1 "] {
        assert!(restore(&r, "t1", id).is_err(), "{id}");
    }
    assert_eq!(read(c.join("a.txt")).as_deref(), Some("x\n"));
    assert_eq!(labels(&r).len(), 1, "a refused step saves nothing");
    assert!(points(&r, "../t1").is_err() && save_point(&r, "a b", "x").is_err());
    assert_eq!(points(&r, "other").unwrap(), vec![]);
    assert_eq!(save_point(&r, "other", "x").unwrap(), None, "no copy, nothing to save");
}

#[test]
fn removing_the_copy_removes_its_points_and_no_others() {
    let (r, _) = start("gone");
    ensure(&r, "t1-b", &[]).unwrap().unwrap();
    save_point(&r, "t1", "x").unwrap().unwrap();
    save_point(&r, "t1-b", "y").unwrap().unwrap();
    super::super::remove(&r, "t1", true).unwrap();
    assert_eq!(points(&r, "t1").unwrap(), vec![]);
    assert_eq!(points(&r, "t1-b").unwrap().len(), 1);
}

#[test]
fn without_the_right_to_run_commands_no_program_of_the_project_starts() {
    let (r, c) = start("plain");
    assert_eq!(no_programs(&r, "t1"), Ok(()));
    fs::write(c.join("a.txt"), "changed\n").unwrap();
    // A file monitor and a hook in the project's settings never run.
    let mark = r.join("ran");
    let program = format!("touch '{}'", mark.display());
    sh(&r, &["config", "core.fsmonitor", &program]);
    fs::write(r.join(".git/hooks/post-index-change"), format!("#!/bin/sh\n{program}\n")).unwrap();
    #[cfg(unix)]
    fs::set_permissions(r.join(".git/hooks/post-index-change"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    assert_eq!(no_programs(&r, "t1"), Ok(()));
    assert_eq!(save_point(&r, "t1", "Step 1").unwrap().unwrap().id, "1");
    assert!(!mark.exists(), "nothing of the project ran");
    // A filter would run on every changed file: refused.
    sh(&r, &["config", "filter.x.clean", &program]);
    assert!(no_programs(&r, "t1").unwrap_err().contains("start other programs"));
    sh(&r, &["config", "--unset", "filter.x.clean"]);
    // Also from a file the settings include.
    fs::write(r.join(".git/more"), "[filter \"y\"]\n\tprocess = z\n").unwrap();
    sh(&r, &["config", "include.path", "more"]);
    assert!(no_programs(&r, "t1").is_err());
    sh(&r, &["config", "--unset", "include.path"]);
    assert_eq!(no_programs(&r, "t1"), Ok(()));
    // A submodule has settings of its own.
    let head = sh(&r, &["rev-parse", "HEAD"]);
    sh(&c, &["update-index", "--add", "--cacheinfo", &format!("160000,{head},sub2")]);
    assert!(no_programs(&r, "t1").unwrap_err().contains("submodules"));
    assert!(no_programs(&r, "../t1").is_err(), "only a task's own copy");
}

#[test]
fn a_repository_inside_the_copy_is_saved_as_its_commit() {
    let (r, copy) = start("inside");
    let inner = copy.join("inner");
    fs::create_dir_all(&inner).unwrap();
    sh(&inner, &["init", "-q"]);
    fs::write(inner.join("f.txt"), "1\n").unwrap();
    sh(&inner, &["add", "f.txt"]);
    sh(&inner, &["commit", "-q", "-m", "one"]);
    super::super::ship::commit(&r, "t1", "With a repository").unwrap();
    fs::write(inner.join("f.txt"), "2\n").unwrap();
    sh(&inner, &["commit", "-q", "-a", "-m", "two"]);
    let two = sh(&inner, &["rev-parse", "HEAD"]);
    let mark = r.join("ran");
    let trap = format!("touch '{}'", mark.display().to_string().replace('\\', "/"));
    fs::write(inner.join(".gitattributes"), "* filter=x\n").unwrap();
    fs::write(inner.join("f.txt"), "3\n").unwrap();
    sh(&inner, &["config", "filter.x.clean", &format!("{trap}; cat")]);
    sh(&inner, &["config", "core.fsmonitor", &trap]);
    let p = save_point(&r, "t1", "x").unwrap().unwrap();
    super::super::changes(&r, "t1").unwrap();
    assert!(super::super::ship::commit(&r, "t1", "Moved").unwrap());
    assert!(!mark.exists());
    for place in [format!("refs/kompanion/t1/{}", p.id), "kompanion/t1".into()] {
        assert_eq!(sh(&r, &["rev-parse", &format!("{place}:inner")]), two, "{place}");
    }
    fs::remove_dir_all(&inner).unwrap();
    assert!(super::super::ship::commit(&r, "t1", "Gone").unwrap());
    assert_eq!(sh(&r, &["ls-tree", "--name-only", "kompanion/t1"]), ".gitignore\na.txt\nsub");
    let _ = fs::remove_dir_all(&r);
}
