use super::*;

#[test]
fn a_copy_is_named_after_the_task_and_stays_unique() {
    assert_eq!(copy_name("Fix the login page!", "019A2B3C-4D5E-7000"), "fix-the-login-page-019a2b3c");
    assert_eq!(copy_name("  Añadir  test -- para `x`  ", "abcdef1234"), "a-adir-test-para-x-abcdef12");
    assert_eq!(copy_name("修正", "abcdef1234"), "task-abcdef12");
    let long = copy_name(&"word ".repeat(40), "abcdef1234");
    assert!(long.len() <= 49 && long.ends_with("-abcdef12") && !long.contains("--"), "{long}");
    assert_eq!(copy_name("x", "t1"), "x-t1");
}

#[test]
fn the_check_runs_in_the_copy_also_when_it_names_the_folder() {
    let (from, to) = ("/home/k/app", "/home/k/app/.kompanion/worktrees/x-1");
    assert_eq!(moved("cargo test", from, to), "cargo test");
    assert_eq!(moved("cd /home/k/app && make", from, to), format!("cd {to} && make"));
    assert_eq!(moved("make -C '/home/k/app' && /home/k/app/run.sh", from, to), format!("make -C '{to}' && {to}/run.sh"));
    assert_eq!(moved("ls /home/k/app-old /home/k/app2 /home/k/app.bak", from, to), "ls /home/k/app-old /home/k/app2 /home/k/app.bak");
    assert_eq!(moved("ls /mnt/home/k/app", from, to), "ls /mnt/home/k/app");
    assert_eq!(moved("Fix the bug in /home/k/app. Then stop", from, to), format!("Fix the bug in {to}. Then stop"));
    assert_eq!(moved("a:/home/k/app:b", from, to), format!("a:{to}:b"));
    assert_eq!(moved("echo é/home/k/app", from, to), "echo é/home/k/app");
    assert_eq!(moved("type C:\\app\\a.py", "C:\\app", "C:\\copy"), "type C:\\copy\\a.py");
}

#[test]
fn a_folder_inside_a_copy_leads_back_to_the_users_folder() {
    assert_eq!(users_folder("/home/k/app"), "/home/k/app");
    assert_eq!(users_folder("/home/k/app/.kompanion/worktrees/x-1"), "/home/k/app");
    assert_eq!(users_folder("/home/k/repo/app/.kompanion/worktrees/x-1/app"), "/home/k/repo/app");
    assert_eq!(users_folder("/home/k/.kompanion-notes/app"), "/home/k/.kompanion-notes/app");
    assert_eq!(users_folder("C:\\Users\\k\\app\\.kompanion\\worktrees\\x-1"), "C:\\Users\\k\\app");
}

#[test]
fn the_runners_answer_is_a_copy_none_or_an_error() {
    let json = r#"{"folder":"/p/.kompanion/worktrees/x-1","branch":"kompanion/x-1","base":"abc","created":true,"userOpen":2}"#;
    let c = answer("done", json).unwrap().unwrap();
    assert_eq!((c.folder.as_str(), c.user_open), ("/p/.kompanion/worktrees/x-1", 2));
    let text = started(&c);
    assert!(text.contains("`kompanion/x-1`") && text.contains("2 files with changes that are not committed"), "{text}");
    assert_eq!(answer("done", "none\n"), Ok(None));
    assert_eq!(answer("failed", " disk full "), Err("disk full".into()));
    assert!(answer("done", "?").is_err());
}

#[test]
fn a_linux_computer_with_an_old_runner_never_starts_without_the_shield() {
    let why = may_start(true, Some("CachyOS"), Some("0.6.12"), "my-pc").unwrap_err();
    assert!(why.contains("my-pc") && why.contains("Update it in Devices"), "{why}");
    assert!(may_start(true, None, None, "my-pc").is_err(), "a computer that says nothing gets no benefit of the doubt");
    assert!(may_start(true, Some("CachyOS"), Some("0.6.13"), "my-pc").is_ok());
    assert!(may_start(false, Some("CachyOS"), Some("0.6.12"), "my-pc").is_ok(), "the user turned it off");
    assert!(may_start(true, Some("Windows 11"), Some("0.6.12"), "my-pc").is_ok());
    assert!(shield_note(true, Some("CachyOS")).starts_with("The shield is on"));
    assert!(shield_note(false, Some("CachyOS")).starts_with("You turned the shield off"));
    assert!(shield_note(true, Some("Windows 11")).contains("on Linux only"));
}

#[test]
fn the_reviewer_gets_the_changes_and_hears_what_is_missing() {
    assert_eq!(changes_in(r#"{"patch":"+a","cut":0}"#).as_deref(), Some("+a"));
    assert_eq!(changes_in(r#"{"patch":"","cut":0}"#).as_deref(), Some("(no changes)"));
    assert!(changes_in(r#"{"patch":"+a","cut":2}"#).unwrap().contains("2 more changed files"));
    assert_eq!(changes_in("none"), None);
}
