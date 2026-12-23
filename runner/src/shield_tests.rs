use super::*;

/// "app" with a commit, open work and a stash of the user, a task copy "t1", and next to it a secret file.
fn start(tag: &str) -> (PathBuf, Copy) {
    let base = std::env::temp_dir().join(format!("kk-shield-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join("app")).unwrap();
    let base = crate::platform::plain_path(&fs::canonicalize(&base).unwrap());
    let app = base.join("app");
    fs::write(base.join("login"), "secret").unwrap();
    for (k, v) in [("init.defaultBranch", "main"), ("core.autocrlf", "false"), ("user.name", "Ada"), ("user.email", "ada@example.com")] {
        if k == "init.defaultBranch" {
            git(&app, &["init", "-q", "-b", v]).unwrap();
        }
        git(&app, &["config", k, v]).unwrap();
    }
    fs::write(app.join("a.txt"), "one\n").unwrap();
    git(&app, &["add", "-A"]).unwrap();
    git(&app, &["commit", "-q", "-m", "first"]).unwrap();
    fs::write(app.join("a.txt"), "set aside\n").unwrap();
    git(&app, &["stash", "push", "-q", "-m", "Ada's own"]).unwrap();
    fs::write(app.join("own.txt"), "not committed\n").unwrap();
    crate::tasktree::ensure(&app, "t1", &[]).unwrap().unwrap();
    let copy = copy_of(&app.join(".kompanion/worktrees/t1")).unwrap();
    (base, copy)
}

#[test]
fn the_outermost_copy_counts() {
    let c = copy_of(Path::new("/home/ada/app/.kompanion/worktrees/t1/src/.kompanion/worktrees/x")).unwrap();
    assert_eq!((c.folder.as_path(), c.name.as_str(), c.top.as_path()), (Path::new("/home/ada/app"), "t1", Path::new("/home/ada/app/.kompanion/worktrees/t1")));
    assert_eq!(copy_of(Path::new("/home/ada/app/.kompanion/worktrees")), None);
    assert_eq!(copy_of(Path::new("/home/ada/app")), None);
}

#[test]
fn a_path_in_a_copy_stays_in_it() {
    let (base, copy) = start("stays");
    let real = fs::canonicalize(&copy.top).unwrap();
    assert!(stays(&copy.top.join("a.txt"), &real.join("a.txt")).is_ok());
    assert!(stays(&copy.top, &real).is_ok());
    assert!(stays(&copy.top.join(".git"), &real.join(".git")).unwrap_err().contains(".git"));
    assert!(stays(&copy.top.join("link"), &base.join("login")).unwrap_err().contains("leads out"));
    assert!(stays(&base.join("login"), &base.join("login")).is_ok(), "elsewhere the grants decide");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn without_the_shield_nothing_runs() {
    let (base, copy) = start("refused");
    let missing = run_by("no-such-program", &copy, &copy.top, "touch made", &[], 20);
    assert!(!missing.ok && missing.output.starts_with(NOT_RUN) && missing.output.contains("bubblewrap"), "{}", missing.output);
    let broken = run_by("git", &copy, &copy.top, "touch made", &[], 20); // starts, and fails on these arguments
    assert!(!broken.ok && broken.output.starts_with(NOT_RUN), "{}", broken.output);
    assert!(!copy.top.join("made").exists());
    let _ = fs::remove_dir_all(&base);
}

/// These start real programs behind the real shield: Linux with bubblewrap, as in the build's own container.
#[cfg(target_os = "linux")]
mod real {
    use super::*;

    fn sh(copy: &Copy, command: &str) -> Outcome {
        run(copy, &copy.top, command, &[], 30)
    }

    fn ok(copy: &Copy, command: &str) -> String {
        let r = sh(copy, command);
        assert!(r.ok, "{command}: {}", r.output);
        r.output.trim_end_matches("exit: 0").trim().to_string()
    }

    fn head(copy: &Copy) -> String {
        git(&copy.folder, &["rev-parse", "refs/heads/kompanion/t1"]).unwrap()
    }

    #[test]
    fn a_command_writes_in_its_copy_and_nowhere_else() {
        let (base, copy) = start("write");
        ok(&copy, "echo two > b.txt && echo kept > /tmp/x && echo kept > ~/y");
        assert_eq!(fs::read_to_string(copy.top.join("b.txt")).unwrap(), "two\n");
        assert_eq!(ok(&copy, "cat /tmp/x ~/y"), "kept\nkept", "caches and temporary files stay for the next command");
        let app = copy.folder.display();
        for bad in [format!("cat {}/login", base.display()), format!("cat {app}/own.txt"), format!("cat {app}/.git/config"), "echo x > .git".into(), "rm -f .git".into(), "ls /run/user /var/run/docker.sock".into(), "echo x > /etc/kompanion-test".into(), "echo x > /usr/kompanion-test".into()] {
            let r = sh(&copy, &bad);
            assert!(!r.ok && !r.output.contains("secret"), "{bad}: {}", r.output);
        }
        sh(&copy, &format!("rm -rf {app}/.git/objects/*; echo x > {app}/own.txt; echo x > {}/login", base.display()));
        assert_eq!(fs::read_to_string(copy.folder.join("own.txt")).unwrap(), "not committed\n");
        assert_eq!(fs::read_to_string(base.join("login")).unwrap(), "secret");
        git(&copy.folder, &["fsck", "--full"]).unwrap();
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_command_sees_no_settings_and_no_programs_of_the_runner() {
        let (base, copy) = start("env");
        assert!(std::env::vars().any(|(k, _)| k.starts_with("CARGO")), "the test itself has some to hide");
        assert!(!ok(&copy, "env").contains("CARGO"));
        let own = fs::read_link("/proc/self/ns/pid").unwrap();
        assert_ne!(ok(&copy, "readlink /proc/self/ns/pid"), own.display().to_string());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn commits_come_over_and_the_users_stash_and_branch_stay() {
        let (base, copy) = start("commit");
        let (main, stash, first) = (git(&copy.folder, &["rev-parse", "main"]).unwrap(), git(&copy.folder, &["stash", "list"]).unwrap(), head(&copy));
        ok(&copy, "echo two > b.txt && git add b.txt");
        assert_eq!(ok(&copy, "git diff --cached --name-only"), "b.txt", "staged work is still staged at the next command");
        ok(&copy, "git commit -q -m 'Add b' && echo three > c.txt && git add -A && git commit -q -m 'Add c'");
        assert_ne!(head(&copy), first);
        assert_eq!(git(&copy.folder, &["log", "--format=%an %s", "main..kompanion/t1"]).unwrap(), "Ada Add c\nAda Add b");
        assert_eq!(git(&copy.top, &["status", "--porcelain"]).unwrap(), "");
        assert_eq!(ok(&copy, "git log --format=%s main..HEAD"), "Add c\nAdd b");
        // Its own stash works and is not the user's.
        ok(&copy, "echo more >> b.txt && git stash -q && git stash pop -q && git stash list && git checkout -q b.txt");
        sh(&copy, "git stash clear; git branch -D main; git update-ref -d refs/stash");
        assert_eq!(git(&copy.folder, &["rev-parse", "main"]).unwrap(), main);
        assert_eq!(git(&copy.folder, &["stash", "list"]).unwrap(), stash);
        git(&copy.folder, &["fsck", "--full"]).unwrap();
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn the_app_and_the_commands_work_on_one_branch() {
        use crate::tasktree::{points, ship};
        let (base, copy) = start("both");
        ok(&copy, "echo two > b.txt");
        let p = points::save_point(&copy.folder, "t1", "Step 1").unwrap().unwrap();
        ok(&copy, "echo wrong > b.txt && git add -A && git commit -q -m Wrong");
        points::restore(&copy.folder, "t1", &p.id).unwrap();
        assert_eq!(ok(&copy, "cat b.txt"), "two");
        assert!(ship::commit(&copy.folder, "t1", "From the app").unwrap());
        assert_eq!(ok(&copy, "git log -1 --format=%s; git status --porcelain"), "From the app", "the commands' Git follows");
        ok(&copy, "echo four > d.txt && git add -A && git commit -q -m After");
        assert_eq!(git(&copy.folder, &["log", "--format=%s", "main..kompanion/t1"]).unwrap(), "After\nFrom the app\nWrong");
        // The runner starts again: nothing it needs was only in its memory. Removing the copy removes all of it.
        crate::tasktree::remove(&copy.folder, "t1", true).unwrap();
        assert!(!copy.folder.join(".kompanion/git/t1").exists() && !copy.folder.join(".kompanion/git/t1.ready").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn what_a_task_puts_in_its_git_folder_never_runs_outside() {
        let (base, copy) = start("trap");
        let mark = base.join("ran");
        let trap = format!("touch {}", mark.display());
        ok(&copy, &format!("d=$(git rev-parse --git-dir) && git config core.fsmonitor '{trap}' && git config filter.x.clean '{trap}; cat' && mkdir -p $d/hooks && echo '{trap}' > $d/hooks/reference-transaction && chmod +x $d/hooks/reference-transaction"));
        ok(&copy, &format!("echo '*.y filter=x' > .gitattributes && echo 1 > a.y && git init -q sub && cd sub && git config filter.x.clean '{trap}; cat' && git config core.fsmonitor '{trap}' && echo '* filter=x' > .gitattributes && echo 1 > f && git add f && git -c user.name=T -c user.email=t@example.com commit -q -m sub && echo 2 > f"));
        ok(&copy, "git add -A && git commit -q -m Trap");
        let _ = fs::remove_file(&mark); // the shield has a folder of that name of its own; the real one is what counts
        crate::tasktree::changes(&copy.folder, "t1").unwrap();
        crate::tasktree::points::save_point(&copy.folder, "t1", "x").unwrap();
        assert!(!mark.exists());
        // Without a last commit, or with rubbish for one, the branch stays where it was.
        let now = head(&copy);
        sh(&copy, "d=$(git rev-parse --git-dir); echo rubbish > $d/HEAD");
        assert_eq!(head(&copy), now);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_command_that_takes_too_long_ends_with_everything_it_started() {
        let (base, copy) = start("slow");
        let r = run(&copy, &copy.top, "(sleep 4; touch late) & sleep 30", &[], 1);
        assert!(!r.ok && r.output.contains("timed out after 1 s"), "{}", r.output);
        std::thread::sleep(std::time::Duration::from_secs(5));
        assert!(!copy.top.join("late").exists());
        let _ = fs::remove_dir_all(&base);
    }
}
