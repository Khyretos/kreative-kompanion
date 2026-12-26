use super::*;
use crate::grants::Grants;

const NOW: &str = "2026-10-03T20:00:00Z";

/// A temp dir with "inside/" granted `rights` and a sibling "outside/".
fn setup(tag: u32, rights: &str) -> (std::path::PathBuf, Grants) {
    let base = std::env::temp_dir().join(format!("kk-tools-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("inside/sub")).unwrap();
    std::fs::create_dir_all(base.join("outside")).unwrap();
    let base = std::fs::canonicalize(&base).unwrap();
    std::fs::write(base.join("inside/a.txt"), "hello").unwrap();
    std::fs::write(base.join("outside/b.txt"), "secret").unwrap();
    let target = serde_json::to_string(&base.join("inside").display().to_string()).unwrap();
    let file = base.join("grants.json");
    std::fs::write(
        &file,
        format!(r#"[{{"target":{target},"rights":[{rights}],"granted_by":"k","granted_at":"2026-10-03T18:00:00Z"}}]"#,),
    )
    .unwrap();
    let g = Grants::load(&file).unwrap();
    (base, g)
}

fn p(base: &std::path::Path, rel: &str) -> String {
    base.join(rel).display().to_string()
}

#[test]
fn read_image_needs_the_read_grant_and_a_real_picture() {
    let (b, g) = setup(91, r#""read""#);
    let png = [0x89u8, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3];
    std::fs::write(b.join("inside/pic.png"), png).unwrap();
    std::fs::write(b.join("outside/pic.png"), png).unwrap();
    let ok = run(&g, &Tool::ReadImage { path: p(&b, "inside/pic.png") }, NOW);
    assert!(ok.ok && ok.output == format!("data:image/png;base64,{}", base64(&png)), "{}", ok.output);
    assert!(!run(&g, &Tool::ReadImage { path: p(&b, "outside/pic.png") }, NOW).ok, "no read grant there");
    let text = run(&g, &Tool::ReadImage { path: p(&b, "inside/a.txt") }, NOW);
    assert!(!text.ok && text.output.contains("not a PNG"), "{}", text.output);
    let _ = std::fs::remove_dir_all(&b);
}

#[test]
fn image_type_comes_from_the_bytes_and_base64_matches_the_standard_vectors() {
    assert_eq!(image_mime(&[0xff, 0xd8, 0xff, 0xe0]), Some("image/jpeg"));
    assert_eq!(image_mime(b"GIF89a.."), Some("image/gif"));
    assert_eq!(image_mime(b"RIFF\x00\x00\x00\x00WEBPVP8 "), Some("image/webp"));
    assert_eq!(image_mime(b"hello"), None);
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foo"), "Zm9v");
    assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    // Padding after zero bytes: one byte gives two padding signs, two bytes give one.
    assert_eq!(base64(&[0]), "AA==");
    assert_eq!(base64(&[0, 0]), "AAA=");
    assert_eq!(base64(&[0, 0, 0]), "AAAA");
    // The last two symbols of the standard alphabet ('+' and '/'), and every symbol once: bytes 0..=47 are 64 sextets.
    assert_eq!(base64(&[0xfb, 0xff, 0xbf]), "+/+/");
    let all: Vec<u8> = (0..48).collect();
    let enc = base64(&all);
    assert_eq!(enc, "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4v");
    assert!(enc.len() % 4 == 0 && enc.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'+' || c == b'/'));
}

#[test]
fn read_inside_outside_and_escape() {
    let (b, g) = setup(1, r#""read""#);
    let ok = run(&g, &Tool::ReadFile { path: p(&b, "inside/a.txt"), offset: None, length: None }, NOW);
    assert!(ok.ok && ok.output.contains("hello"), "{}", ok.output);
    assert!(!run(&g, &Tool::ReadFile { path: p(&b, "outside/b.txt"), offset: None, length: None }, NOW).ok);
    assert!(!run(&g, &Tool::ReadFile { path: p(&b, "inside/../outside/b.txt"), offset: None, length: None }, NOW).ok);
    let _ = std::fs::remove_dir_all(&b);
}

#[test]
fn read_a_slice_of_a_file() {
    let (b, g) = setup(20, r#""read""#);
    let slice = run(&g, &Tool::ReadFile { path: p(&b, "inside/a.txt"), offset: Some(1), length: Some(3) }, NOW);
    assert!(slice.ok && slice.output.starts_with("ell\n"), "{}", slice.output);
    assert!(slice.output.contains("more follows, continue with offset 4"), "{}", slice.output);
    let tail = run(&g, &Tool::ReadFile { path: p(&b, "inside/a.txt"), offset: Some(3), length: None }, NOW);
    assert!(tail.ok && tail.output.starts_with("lo\n") && tail.output.contains("end of file"), "{}", tail.output);
    let past = run(&g, &Tool::ReadFile { path: p(&b, "inside/a.txt"), offset: Some(99), length: Some(1) }, NOW);
    assert!(!past.ok && past.output.contains("past the end"), "{}", past.output);
    let _ = std::fs::remove_dir_all(&b);
}

#[test]
fn a_slice_still_needs_the_read_grant() {
    let (b, g) = setup(21, r#""read""#);
    let out = run(&g, &Tool::ReadFile { path: p(&b, "outside/b.txt"), offset: Some(0), length: Some(2) }, NOW);
    assert!(!out.ok && out.output.contains("not granted"), "{}", out.output);
    let _ = std::fs::remove_dir_all(&b);
}

#[test]
fn a_big_file_needs_a_slice_and_a_slice_reads_it() {
    let (b, g) = setup(22, r#""read""#);
    let big = b.join("inside/big.txt");
    std::fs::write(&big, "x".repeat(300 * 1024)).unwrap();
    let whole = run(&g, &Tool::ReadFile { path: p(&b, "inside/big.txt"), offset: None, length: None }, NOW);
    assert!(!whole.ok && whole.output.contains("offset and length"), "{}", whole.output);
    let part = run(&g, &Tool::ReadFile { path: p(&b, "inside/big.txt"), offset: Some(299 * 1024), length: Some(10) }, NOW);
    assert!(part.ok && part.output.starts_with("xxxxxxxxxx\n"), "{}", part.output);
    let _ = std::fs::remove_dir_all(&b);
}

#[test]
fn write_needs_write() {
    let (b, g) = setup(2, r#""read""#);
    assert!(!run(&g, &Tool::WriteFile { path: p(&b, "inside/new.txt"), content: "x".into(), append: false, offset: None }, NOW).ok);
    let (b2, g2) = setup(3, r#""read","write""#);
    let w = run(&g2, &Tool::WriteFile { path: p(&b2, "inside/new.txt"), content: "x".into(), append: false, offset: None }, NOW);
    assert!(w.ok, "{}", w.output);
    assert_eq!(std::fs::read_to_string(b2.join("inside/new.txt")).unwrap(), "x");
    let _ = std::fs::remove_dir_all(&b);
    let _ = std::fs::remove_dir_all(&b2);
}

#[test]
fn a_big_file_is_written_in_parts_and_a_part_sent_again_lands_in_place() {
    let (b, g) = setup(23, r#""read","write""#);
    let w = |content: &str, append: bool, offset: Option<u64>| run(&g, &Tool::WriteFile { path: p(&b, "inside/big.txt"), content: content.into(), append, offset }, NOW);
    // A part at an offset needs the file to be there.
    let none = w("x", false, Some(0));
    assert!(!none.ok && none.output.contains("write the first part without offset"), "{}", none.output);
    assert!(w("part1|", false, None).ok);
    let second = w("part2|", true, None);
    assert!(second.ok && second.output.contains("the file is 12 bytes now"), "{}", second.output);
    // Sent again at the offset the first part ended: replaces what was there, nothing doubled.
    let again = w("PART2|", false, Some(6));
    assert!(again.ok && again.output.contains("at byte 6"), "{}", again.output);
    assert!(w("part3", true, None).ok);
    assert_eq!(std::fs::read_to_string(b.join("inside/big.txt")).unwrap(), "part1|PART2|part3");
    let past = w("x", false, Some(99));
    assert!(!past.ok && past.output.contains("past the end"), "{}", past.output);
    let both = w("x", true, Some(1));
    assert!(!both.ok && both.output.contains("not both"), "{}", both.output);
    // Append makes the file when it is missing; parts still need the write grant.
    assert!(run(&g, &Tool::WriteFile { path: p(&b, "inside/fresh.txt"), content: "a".into(), append: true, offset: None }, NOW).ok);
    let out = run(&g, &Tool::WriteFile { path: p(&b, "outside/x.txt"), content: "a".into(), append: true, offset: None }, NOW);
    assert!(!out.ok && out.output.contains("not granted"), "{}", out.output);
    // JSON from the server: the old shape still works.
    let t: Tool = serde_json::from_str(r#"{"tool":"write_file","path":"/a","content":"x"}"#).unwrap();
    assert!(matches!(t, Tool::WriteFile { append: false, offset: None, .. }));
    let _ = std::fs::remove_dir_all(&b);
}

#[test]
fn list_dir_marks_folders() {
    let (b, g) = setup(4, r#""read""#);
    let l = run(&g, &Tool::ListDir { path: p(&b, "inside") }, NOW);
    assert!(l.ok && l.output.contains("sub/") && l.output.contains("a.txt"), "{}", l.output);
    let _ = std::fs::remove_dir_all(&b);
}

#[test]
fn shell_needs_shell_and_reports_exit() {
    let (b, g) = setup(5, r#""read""#);
    assert!(!run(&g, &Tool::Shell { cwd: p(&b, "inside"), command: "echo hi".into(), shield: true }, NOW).ok);
    let (b2, g2) = setup(6, r#""shell""#);
    let ok = run(&g2, &Tool::Shell { cwd: p(&b2, "inside"), command: "echo hi".into(), shield: true }, NOW);
    assert!(ok.ok && ok.output.contains("hi") && ok.output.ends_with("exit: 0"), "{}", ok.output);
    assert!(run(&g2, &Tool::Shell { cwd: p(&b2, "inside"), command: "echo hi> made.txt".into(), shield: true }, NOW).ok);
    assert!(b2.join("inside/made.txt").exists(), "the command runs in the folder that was asked");
    // No __pycache__ in the user's work after a test run.
    let py = if cfg!(windows) { "echo [%PYTHONDONTWRITEBYTECODE%]" } else { "echo [$PYTHONDONTWRITEBYTECODE]" };
    let quiet = run(&g2, &Tool::Shell { cwd: p(&b2, "inside"), command: py.into(), shield: true }, NOW);
    assert!(quiet.output.contains("[1]"), "{}", quiet.output);
    let bad = run(&g2, &Tool::Shell { cwd: p(&b2, "inside"), command: "exit 3".into(), shield: true }, NOW);
    assert!(!bad.ok && bad.output.ends_with("exit: 3"), "{}", bad.output);
    let _ = std::fs::remove_dir_all(&b);
    let _ = std::fs::remove_dir_all(&b2);
}

#[test]
fn a_tasks_own_copy_needs_write_and_shell_on_the_folder() {
    let git = |dir: &std::path::Path, args: &[&str]| {
        assert!(std::process::Command::new("git").current_dir(dir).args(["-c", "user.name=T", "-c", "user.email=t@example.com"]).args(args).status().unwrap().success());
    };
    for (tag, rights, ok) in [(95, r#""read","write""#, false), (96, r#""read","shell""#, false), (97, r#""write","shell""#, true)] {
        let (b, g) = setup(tag, rights);
        git(&b.join("inside"), &["init", "-q", "-b", "main"]);
        git(&b.join("inside"), &["add", "a.txt"]);
        git(&b.join("inside"), &["commit", "-q", "-m", "first"]);
        std::fs::write(b.join("inside/open.txt"), "x").unwrap();
        let call = |action: &str| run(&g, &Tool::TaskTree { action: action.into(), folder: p(&b, "inside"), name: "t1".into(), force: false, after: vec![], base: String::new(), label: "Step 1".into(), point: "1".into(), body: String::new(), pr: false }, NOW);
        let r = call("ensure");
        assert_eq!(r.ok, ok, "{rights}: {}", r.output);
        assert_eq!(b.join("inside/.kompanion").exists(), ok);
        if ok {
            let v: serde_json::Value = serde_json::from_str(&r.output).unwrap();
            assert!(!v["folder"].as_str().unwrap().starts_with("\\\\?\\"), "{v}");
            assert_eq!((v["branch"].as_str(), v["userOpen"].as_u64()), (Some("kompanion/t1"), Some(1)));
            assert!(call("changes").output.contains(r#""commits":0"#));
            assert_eq!(call("save").output, "1");
            assert_eq!(call("restore").output, "back to: Step 1");
            std::fs::write(std::path::PathBuf::from(v["folder"].as_str().unwrap()).join("n.txt"), "n").unwrap();
            let said: serde_json::Value = serde_json::from_str(&call("ship").output).unwrap();
            assert_eq!((said["committed"].as_bool(), said["pushed"].as_bool(), said["why"].is_null()), (Some(true), Some(false), true));
            assert!(call("remove").ok && !call("remove").ok && !call("other").ok);
        } else {
            assert!(r.output.starts_with("not granted"), "{}", r.output);
        }
        let _ = std::fs::remove_dir_all(&b);
    }
}

/// SOLO-01: a folder is picked before anything is allowed, so this needs no grant; reading still does.
#[test]
fn folders_can_be_picked_before_anything_is_allowed() {
    let d = std::env::temp_dir().join(format!("kk-pick-{}", std::process::id()));
    std::fs::create_dir_all(d.join("app")).unwrap();
    std::fs::write(d.join("notes.txt"), "private").unwrap();
    let file = d.join("grants.json");
    std::fs::write(&file, "[]").unwrap();
    let none = Grants::load(&file).unwrap();
    let tool: Tool = serde_json::from_value(serde_json::json!({ "tool": "browse", "path": d.to_str().unwrap() })).unwrap();
    let out = run(&none, &tool, NOW);
    assert!(out.ok && out.output.contains("app") && !out.output.contains("notes"), "{}", out.output);
    let read: Tool = serde_json::from_value(serde_json::json!({ "tool": "list_dir", "path": d.to_str().unwrap() })).unwrap();
    assert!(!run(&none, &read, NOW).ok);
    let _ = std::fs::remove_dir_all(&d);
}

/// UNDO-01: with only write, the task tree does one thing: save a point.
#[test]
fn write_alone_saves_a_point_and_nothing_more() {
    let (b, g) = setup(98, r#""write","shell""#);
    let git = |args: &[&str]| assert!(std::process::Command::new("git").current_dir(b.join("inside")).args(["-c", "user.name=T", "-c", "user.email=t@example.com"]).args(args).status().unwrap().success());
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "first"]);
    let call = |g: &Grants, action: &str| run(g, &Tool::TaskTree { action: action.into(), folder: p(&b, "inside"), name: "t1".into(), force: false, after: vec![], base: String::new(), label: "Step 1".into(), point: "1".into(), body: String::new(), pr: false }, NOW);
    assert!(call(&g, "ensure").ok);
    let mut w = g.clone();
    let mut only = w.list[0].clone();
    w.list.clear();
    only.rights = vec![Right::Write];
    w.list.push(only);
    for action in ["ensure", "diff", "changes", "remove", "restore", "ship", "other"] {
        let r = call(&w, action);
        assert!(!r.ok && r.output.starts_with("not granted"), "{action}: {}", r.output);
    }
    let r = call(&w, "save");
    assert!(r.ok && r.output == "1", "{}", r.output);
    // The filter leaves a mark when git starts it, so the test sees that it did not, and that it could have.
    let mark = b.join("filter-ran");
    git(&["config", "filter.x.clean", &format!("touch '{}'; cat", mark.display().to_string().replace('\\', "/"))]);
    let copy = b.join("inside/.kompanion/worktrees/t1");
    std::fs::write(copy.join(".gitattributes"), "* filter=x\n").unwrap();
    std::fs::write(copy.join("n.txt"), "n").unwrap();
    let r = call(&w, "save");
    assert!(!r.ok && r.output.contains("start other programs"), "{}", r.output);
    assert!(!mark.exists(), "refused before git could start it");
    assert!(call(&g, "save").ok, "with a filter only the right to run commands will do");
    assert!(mark.exists(), "then it does run");
    w.list.clear();
    assert!(!call(&w, "save").ok);
    let _ = std::fs::remove_dir_all(&b);
}

/// With only read, the task tree does one thing: show the changes to the reviewer, without starting a program.
#[test]
fn read_alone_shows_the_changes_and_nothing_more() {
    let (b, g) = setup(99, r#""write","shell""#);
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git").current_dir(b.join("inside")).args(["-c", "user.name=T", "-c", "user.email=t@example.com"]).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "first"]);
    let base = git(&["rev-parse", "HEAD"]);
    let call = |g: &Grants, action: &str| run(g, &Tool::TaskTree { action: action.into(), folder: p(&b, "inside"), name: "t1".into(), force: false, after: vec![], base: base.clone(), label: "x".into(), point: "1".into(), body: String::new(), pr: false }, NOW);
    assert!(call(&g, "ensure").ok);
    let copy = b.join("inside/.kompanion/worktrees/t1");
    std::fs::write(copy.join("n.txt"), "new file\n").unwrap();
    let mut r = g.clone();
    let mut only = r.list[0].clone();
    r.list.clear();
    only.rights = vec![Right::Read];
    r.list.push(only);
    for action in ["ensure", "diff", "changes", "remove", "restore", "ship", "save", "other"] {
        let a = call(&r, action);
        assert!(!a.ok && a.output.starts_with("not granted"), "{action}: {}", a.output);
    }
    let a = call(&r, "review");
    assert!(a.ok && a.output.contains("+new file"), "{}", a.output);
    assert_eq!(git(&["-C", copy.to_str().unwrap(), "status", "--porcelain"]), "?? n.txt", "nothing was staged or committed");
    // A program in the project's own settings is not started for it: no filter, no external diff, no text conversion.
    let mark = b.join("ran");
    let trap = format!("touch '{}'; cat", mark.display().to_string().replace('\\', "/"));
    git(&["config", "diff.external", &trap]);
    git(&["config", "diff.x.textconv", &trap]);
    std::fs::write(copy.join(".gitattributes"), "* diff=x\n").unwrap();
    assert!(call(&r, "review").ok);
    assert!(!mark.exists());
    git(&["config", "filter.x.clean", &trap]);
    std::fs::write(copy.join(".gitattributes"), "* filter=x\n").unwrap();
    let a = call(&r, "review");
    assert!(!a.ok && a.output.contains("start other programs"), "{}", a.output);
    assert!(!mark.exists());
    let _ = std::fs::remove_dir_all(&b);
}

/// A link in a task's copy that leads out of it is no place to run a command in, also where the grant would allow it.
#[cfg(unix)]
#[test]
fn a_command_does_not_start_behind_a_link_out_of_the_copy() {
    let (b, g) = setup(97, r#""shell""#);
    let copy = b.join("inside/.kompanion/worktrees/t1");
    std::fs::create_dir_all(&copy).unwrap();
    std::os::unix::fs::symlink(b.join("inside/sub"), copy.join("link")).unwrap();
    for cwd in ["inside/.kompanion/worktrees/t1/link", "inside/.kompanion/worktrees/../worktrees/t1/link", "inside/.kompanion/worktrees/t1/../../../sub"] {
        let r = run(&g, &Tool::Shell { cwd: p(&b, cwd), command: "touch made".into(), shield: false }, NOW);
        assert!(!r.ok && r.output.contains("leads out"), "{cwd}: {}", r.output);
    }
    assert!(!b.join("inside/sub/made").exists());
    let _ = std::fs::remove_dir_all(&b);
}
