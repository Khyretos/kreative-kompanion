use super::*;

/// "app" with a commit, open work and a stash of the user, a task copy "t1", and next to it a secret file.
fn start(tag: &str) -> (PathBuf, Copy) {
    start_as(tag, "sha1")
}

fn start_as(tag: &str, names: &str) -> (PathBuf, Copy) {
    let base = std::env::temp_dir().join(format!("kk-shield-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join("app")).unwrap();
    let base = crate::platform::plain_path(&fs::canonicalize(&base).unwrap());
    let app = base.join("app");
    fs::write(base.join("login"), "secret").unwrap();
    for (k, v) in [("init.defaultBranch", "main"), ("core.autocrlf", "false"), ("user.name", "Ada"), ("user.email", "ada@example.com")] {
        if k == "init.defaultBranch" {
            git(&app, &["init", "-q", "-b", v, &format!("--object-format={names}")]).unwrap();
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

/// `..` in the words of a path: it can lead out of the copy, and it can hide that the path leads into one.
#[test]
fn a_path_with_dots_leads_neither_out_of_a_copy_nor_to_its_git() {
    let (base, copy) = start("dots");
    crate::tasktree::ensure(&copy.folder, "t2", &[]).unwrap().unwrap();
    fs::create_dir_all(copy.folder.join(".kompanion/git/t1")).unwrap();
    let look = |asked: PathBuf| stays(&asked, &fs::canonicalize(&asked).unwrap());
    let trees = copy.folder.join(".kompanion/worktrees");
    assert!(look(copy.top.join("../../../../login")).unwrap_err().contains("leads out"), "a way out");
    assert!(look(copy.top.join("../t2/a.txt")).unwrap_err().contains("leads out"), "another task");
    for hidden in [trees.join("../worktrees/t1/.git"), copy.folder.join(".kompanion/git/../worktrees/t1/.git"), copy.top.join("../t1/.git")] {
        assert!(look(hidden.clone()).unwrap_err().contains(".git"), "{}", hidden.display());
    }
    assert!(look(copy.folder.join(".kompanion/git/t1")).is_err(), "the shield's own files");
    assert_eq!(look(trees.join("../worktrees/t1/a.txt")), Ok(()));
    assert_eq!(look(copy.folder.join("a.txt")), Ok(()));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&base, copy.top.join("up")).unwrap();
        assert!(look(trees.join("../worktrees/t1/up/login")).unwrap_err().contains("leads out"), "a link behind the dots");
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn the_users_ignore_file_is_where_git_looks_for_it() {
    assert_eq!(users_ignores("/home/ada/mine", Some("/x"), "/home/ada"), Path::new("/home/ada/mine"));
    assert_eq!(users_ignores("", Some("/x"), "/home/ada"), Path::new("/x/git/ignore"));
    assert_eq!(users_ignores("", None, "/home/ada"), Path::new("/home/ada/.config/git/ignore"));
    assert_eq!(users_ignores("", Some(""), "/home/ada"), Path::new("/home/ada/.config/git/ignore"));
}

/// One command at a time in a copy; other copies go on, and a wait has an end.
#[test]
fn a_copy_takes_one_command_at_a_time() {
    let (a, b, soon) = (Path::new("/nowhere/a"), Path::new("/nowhere/b"), Duration::from_millis(1));
    let first = Turn::take(a, soon).unwrap();
    assert!(Turn::take(a, soon).is_err_and(|e| e.contains("still runs")));
    assert!(Turn::take(b, soon).is_ok());
    drop(first);
    assert!(Turn::take(a, soon).is_ok());
}

/// The link goes, what it leads to stays: that can be a folder of the user.
#[cfg(unix)]
#[test]
fn clearing_the_way_removes_links_and_nothing_they_lead_to() {
    let (base, _) = start("clear");
    let (own, far) = (base.join("own"), base.join("far"));
    fs::create_dir_all(own.join("real/deep")).unwrap();
    fs::create_dir_all(far.join("app")).unwrap();
    fs::write(far.join("app/keep"), "mine").unwrap();
    fs::write(own.join("real/deep/keep"), "task").unwrap();
    std::os::unix::fs::symlink(&far, own.join("link")).unwrap();
    std::os::unix::fs::symlink(&far, own.join("real/link")).unwrap();
    let bind = |to: &str| ["--bind".to_string(), "/x".to_string(), format!("/home/ada/{to}")];
    let args: Vec<String> = ["link/app", "real/link/app", "real/deep"].into_iter().flat_map(bind).collect();
    clear_way(&own, Path::new("/home/ada"), &args).unwrap();
    assert!(fs::symlink_metadata(own.join("link")).is_err() && fs::symlink_metadata(own.join("real/link")).is_err());
    assert_eq!(fs::read_to_string(far.join("app/keep")).unwrap(), "mine");
    assert_eq!(fs::read_to_string(own.join("real/deep/keep")).unwrap(), "task");
    let _ = fs::remove_dir_all(&base);
}

/// A project, or the home folder itself, can be in /tmp too.
#[cfg(unix)]
#[test]
fn the_way_is_cleared_in_the_tasks_tmp_and_in_its_home() {
    let (base, _) = start("ways");
    let (tmp, home, far) = (base.join("tmp"), base.join("home"), base.join("far"));
    for d in [&tmp, &home, &far] {
        fs::create_dir_all(d).unwrap();
    }
    for link in [tmp.join("work"), tmp.join("ada"), home.join("work")] {
        std::os::unix::fs::symlink(&far, link).unwrap();
    }
    let args: Vec<String> = ["/tmp/work/app", "/tmp/ada", "/home/ada/work/app"].into_iter().flat_map(|to| ["--ro-bind".to_string(), "/x".to_string(), to.to_string()]).collect();
    clear_ways(&tmp, &home, Path::new("/home/ada"), &args).unwrap();
    for link in [tmp.join("work"), tmp.join("ada"), home.join("work")] {
        assert!(fs::symlink_metadata(&link).is_err(), "{}", link.display());
    }
    assert!(far.is_dir());
    let _ = fs::remove_dir_all(&base);
}

/// The runner can't look into a folder without rights, and bubblewrap can.
#[cfg(unix)]
#[test]
fn a_closed_folder_hides_no_link_and_stops_no_cleaning() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let (base, _) = start("closed");
    let (own, far) = (base.join("own"), base.join("far"));
    fs::create_dir_all(own.join("a/b")).unwrap();
    fs::create_dir_all(&far).unwrap();
    fs::write(far.join("keep"), "mine").unwrap();
    symlink(&far, own.join("a/b/link")).unwrap();
    symlink(&far, own.join("a/other")).unwrap();
    let close = |mode: u32| {
        for d in ["a/b", "a", "."] {
            fs::set_permissions(own.join(d), fs::Permissions::from_mode(mode)).unwrap();
        }
    };
    close(0);
    let args = ["--bind", "/x", "/home/ada/a/b/link/app"].map(String::from);
    clear_way(&own, Path::new("/home/ada"), &args).unwrap();
    assert!(fs::symlink_metadata(own.join("a/b/link")).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound));
    fs::write(own.join("a/b/package"), "").unwrap();
    close(0o500);
    remove(&own).unwrap();
    assert!(!own.exists());
    assert_eq!(fs::read_to_string(far.join("keep")).unwrap(), "mine");
    assert_eq!(fs::metadata(&far).unwrap().permissions().mode() & 0o700, 0o700);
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

/// As if a command of the task ran behind the shield: from then on its files are not trusted outside.
fn worked(copy: &Copy) {
    fs::create_dir_all(copy.folder.join(".kompanion/git")).unwrap();
    fs::write(copy.folder.join(".kompanion/git").join(format!("{}.ready", copy.name)), "").unwrap();
}

/// A program that leaves a mark when it runs, as a command for a setting of Git.
fn marks(base: &Path) -> (PathBuf, String) {
    let mark = base.join("ran");
    let command = format!("touch '{}'", mark.display().to_string().replace('\\', "/"));
    (mark, command)
}

/// Everything the app does with a copy: look, save, go back, compare, commit, build on it, remove.
fn all_steps(copy: &Copy) -> Vec<(&'static str, Result<(), String>)> {
    use crate::tasktree::{changes, diff, ensure, points, remove, ship};
    let (f, n) = (&copy.folder, copy.name.as_str());
    let base = git(f, &["rev-parse", "main"]).unwrap();
    vec![
        ("changes", changes(f, n).map(|_| ())),
        ("save", points::save_point(f, n, "x").map(|_| ())),
        ("restore", points::restore(f, n, "1").map(|_| ())),
        ("diff", diff(f, n, &base).map(|_| ())),
        ("commit", ship::commit(f, n, "Work").map(|_| ())),
        ("build on it", ensure(f, "t2", &[n.to_string()]).map(|_| ())),
        ("remove", remove(f, n, true).map(|_| ())),
        ("again", ensure(f, n, &[]).map(|_| ())),
    ]
}

#[test]
fn hooks_that_the_settings_name_do_not_run_in_a_copy() {
    let (base, copy) = start("hooks");
    let (mark, trap) = marks(&base);
    for on in ["post-index-change", "reference-transaction", "prepare-commit-msg", "pre-commit", "post-commit", "post-checkout", "post-merge"] {
        git(&copy.folder, &["config", &format!("hook.a=b.{on}.event"), on]).unwrap();
        git(&copy.folder, &["config", &format!("hook.a=b.{on}.command"), &trap]).unwrap();
    }
    fs::write(copy.top.join("b.txt"), "two\n").unwrap();
    for (step, done) in all_steps(&copy) {
        assert_eq!(done, Ok(()), "{step}");
        assert!(!mark.exists(), "{step} ran a hook");
    }
    let _ = fs::remove_dir_all(&base);
}

/// The user's own filter or merge driver may start a script of the project, and in the copy that script is the task's.
#[test]
fn a_program_from_the_files_of_a_copy_never_starts_outside() {
    for (kind, set, attribute) in [("clean", "filter.x.clean", "filter=x"), ("smudge", "filter.x.smudge", "filter=x"), ("process", "filter.x.process", "filter=x"), ("driver", "merge.x.driver", "merge=x")] {
        let (base, copy) = start(kind);
        let (mark, trap) = marks(&base);
        fs::write(copy.top.join("b.txt"), "two\n").unwrap();
        crate::tasktree::points::save_point(&copy.folder, "t1", "before").unwrap().unwrap();
        worked(&copy);
        git(&copy.folder, &["config", set, "sh ./tool.sh"]).unwrap();
        // As long as no file asks for it, all goes on as usual.
        assert!(crate::tasktree::changes(&copy.folder, "t1").is_ok(), "{kind}");
        fs::write(copy.top.join("tool.sh"), format!("{trap}\ncat\n")).unwrap();
        fs::write(copy.top.join(".gitattributes"), format!("*.txt {attribute}\n")).unwrap();
        fs::write(copy.top.join("a.txt"), "changed\n").unwrap();
        for (step, done) in all_steps(&copy) {
            assert!(!mark.exists(), "{step} started {set}");
            match step {
                "remove" | "again" => {} // its last commit has no such file
                _ => assert!(done.unwrap_err().contains("own copy\" off"), "{kind}: {step}"),
            }
        }
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn a_branch_of_such_a_task_starts_nothing_either() {
    let (base, copy) = start("branch");
    let (mark, trap) = marks(&base);
    fs::write(copy.top.join("tool.sh"), format!("{trap}\ncat\n")).unwrap();
    fs::write(copy.top.join(".gitattributes"), "*.txt filter=x\n").unwrap();
    crate::tasktree::ship::commit(&copy.folder, "t1", "Trap").unwrap();
    worked(&copy);
    git(&copy.folder, &["config", "filter.x.smudge", "sh ./tool.sh"]).unwrap();
    git(&copy.folder, &["config", "filter.x.clean", "sh ./tool.sh"]).unwrap();
    crate::tasktree::remove(&copy.folder, "t1", true).unwrap();
    assert!(crate::tasktree::ensure(&copy.folder, "t1", &[]).unwrap_err().contains("own copy\" off"));
    assert!(crate::tasktree::ensure(&copy.folder, "t2", &["t1".into()]).unwrap_err().contains("own copy\" off"));
    assert!(!mark.exists());
    // Git LFS works on the content alone.
    git(&copy.folder, &["config", "filter.x.smudge", "git-lfs smudge -- %f"]).unwrap();
    git(&copy.folder, &["config", "filter.x.clean", "git-lfs clean -- %f"]).unwrap();
    assert_eq!(crate::tasktree::no_programs_from(&copy.folder, "t1", &copy.folder, Some("kompanion/t1")), Ok(()));
    let _ = fs::remove_dir_all(&base);
}

#[cfg(unix)]
#[test]
fn links_and_strange_names_stay_in_the_copy() {
    use crate::tasktree::{points, ship};
    let (base, copy) = start("names");
    let link = |to: &Path, at: &str| std::os::unix::fs::symlink(to, copy.top.join(at)).unwrap();
    fs::create_dir(copy.top.join("d")).unwrap();
    fs::write(copy.top.join("d/login"), "mine\n").unwrap();
    for odd in ["-rf", ":(top)x", ":!a.txt", "new\nline", "é", "--source=HEAD", " "] {
        fs::write(copy.top.join(odd), "odd\n").unwrap();
    }
    let p = points::save_point(&copy.folder, "t1", "x").unwrap().unwrap();
    // The folder becomes a link to the user's files: going back must not write through it.
    fs::remove_dir_all(copy.top.join("d")).unwrap();
    link(&base, "d");
    link(&base.join("login"), "secret");
    assert!(ship::commit(&copy.folder, "t1", "Links").unwrap());
    assert_eq!(git(&copy.folder, &["show", "kompanion/t1:secret"]).unwrap(), base.join("login").display().to_string(), "the link, not what it leads to");
    assert_eq!(git(&copy.folder, &["show", "kompanion/t1:new\nline"]).unwrap(), "odd");
    points::restore(&copy.folder, "t1", &p.id).unwrap();
    assert_eq!(fs::read_to_string(copy.top.join("d/login")).unwrap(), "mine\n");
    assert_eq!(fs::read_to_string(base.join("login")).unwrap(), "secret");
    let _ = fs::remove_dir_all(&base);
}

/// A setting of the project may include a file of the project. In a copy it is still the user's file that counts.
#[test]
fn settings_never_come_from_the_copy() {
    let (base, copy) = start("include");
    let (mark, trap) = marks(&base);
    fs::write(copy.folder.join("shared.cfg"), "[user]\n\tname = Ada\n").unwrap();
    git(&copy.folder, &["config", "include.path", "../shared.cfg"]).unwrap();
    worked(&copy);
    let bad = format!("[core]\n\tfsmonitor = \"{trap}\"\n\tsshCommand = \"{trap}\"\n[filter \"x\"]\n\tclean = \"{trap}\"\n[diff]\n\texternal = \"{trap}\"\n");
    for name in ["shared.cfg", ".gitconfig", ".lfsconfig", ".gitmodules"] {
        fs::write(copy.top.join(name), &bad).unwrap();
    }
    fs::write(copy.top.join(".gitattributes"), "* filter=x diff=x\n").unwrap();
    for (step, done) in all_steps(&copy) {
        assert_eq!(done, Ok(()), "{step}");
        assert!(!mark.exists(), "{step}");
    }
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
        assert_eq!(ok(&copy, "git status --porcelain"), "", "nothing changed yet");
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
        crate::tasktree::diff(&copy.folder, "t1", &head(&copy)).unwrap();
        ok(&copy, "echo 3 > sub/f && echo 2 > a.y");
        crate::tasktree::ship::commit(&copy.folder, "t1", "From the app").unwrap();
        assert!(!mark.exists(), "a repository inside the copy started a program");
        // Without a last commit, or with rubbish for one, the branch stays where it was.
        let now = head(&copy);
        sh(&copy, "d=$(git rev-parse --git-dir); echo rubbish > $d/HEAD");
        assert_eq!(head(&copy), now);
        ok(&copy, "git status --porcelain");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn looking_at_another_commit_does_not_move_the_tasks_branch() {
        let (base, copy) = start("look");
        ok(&copy, "echo two > b.txt && git add b.txt && git commit -q -m 'Add b'");
        let tip = head(&copy);
        for away in ["git checkout -q main", "git checkout -q kompanion/t1 && git checkout -q HEAD~1", "git checkout -q --detach main"] {
            ok(&copy, away);
            assert_eq!(head(&copy), tip, "{away}");
        }
        ok(&copy, "git checkout -q kompanion/t1 && test -f b.txt");
        // Work on a branch of its own on top comes along, and the next commands go on from there.
        ok(&copy, "git checkout -q -b fix && echo three > c.txt && git add c.txt && git commit -q -m 'Add c'");
        ok(&copy, "echo four > d.txt && git add d.txt && git commit -q -m 'Add d'");
        assert_eq!(git(&copy.folder, &["log", "--format=%s", "main..kompanion/t1"]).unwrap(), "Add d\nAdd c\nAdd b");
        // A commit and the way to elsewhere in one command: the commit stays on the branch.
        ok(&copy, "git checkout -q kompanion/t1 && git commit -q --allow-empty -m 'Add e' && git checkout -q main");
        assert_eq!(git(&copy.folder, &["log", "-1", "--format=%s", "kompanion/t1"]).unwrap(), "Add e");
        ok(&copy, "git checkout -q kompanion/t1 && git reset -q --hard HEAD~1");
        // Going back on the branch itself is meant.
        ok(&copy, "git checkout -q kompanion/t1 && git reset -q --hard HEAD~1");
        assert_eq!(git(&copy.folder, &["log", "--format=%s", "main..kompanion/t1"]).unwrap(), "Add c\nAdd b");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_longer_branch_of_the_user_is_only_looked_at() {
        let (base, copy) = start("longer");
        git(&copy.folder, &["branch", "feature"]).unwrap();
        git(&copy.folder, &["worktree", "add", "-q", "../feature", "feature"]).unwrap();
        git(&base.join("feature"), &["commit", "-q", "--allow-empty", "-m", "Work of the user"]).unwrap();
        let tip = head(&copy);
        ok(&copy, "git checkout -q feature && git log -1 --format=%s");
        assert_eq!(head(&copy), tip);
        // New work on top of it is work of the task.
        ok(&copy, "echo two > b.txt && git add b.txt && git commit -q -m 'Add b'");
        assert_eq!(git(&copy.folder, &["log", "--format=%s", "main..kompanion/t1"]).unwrap(), "Add b\nWork of the user");
        assert_eq!(git(&copy.folder, &["log", "-1", "--format=%s", "feature"]).unwrap(), "Work of the user");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_project_with_long_commit_names_works_too() {
        let (base, copy) = start_as("sha256", "sha256");
        let first = head(&copy);
        ok(&copy, "echo two > b.txt && git add b.txt && git commit -q -m 'Add b'");
        assert_eq!((first.len(), head(&copy).len()), (64, 64));
        assert_eq!(git(&copy.folder, &["log", "--format=%s", "main..kompanion/t1"]).unwrap(), "Add b");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_lock_that_a_stopped_command_left_stops_nothing() {
        let (base, copy) = start("lock");
        ok(&copy, "echo two > b.txt; d=$(git rev-parse --git-dir); touch $d/index.lock $d/HEAD.lock $d/refs/heads/x.lock");
        assert!(crate::tasktree::ship::commit(&copy.folder, "t1", "From the app").unwrap());
        assert_eq!(ok(&copy, "git log -1 --format=%s; git status --porcelain"), "From the app");
        ok(&copy, "echo three > c.txt && git add c.txt && git commit -q -m 'Add c'");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn commits_that_could_not_be_brought_over_come_with_the_next_command() {
        let (base, copy) = start("again");
        let (branch, first) = ("refs/heads/kompanion/t1", head(&copy));
        ok(&copy, "echo two > b.txt && git add b.txt && git commit -q -m 'Add b'");
        // As if that one had failed: the project's branch is where it was.
        git(&copy.folder, &["update-ref", branch, &first]).unwrap();
        ok(&copy, "git status");
        assert_eq!(git(&copy.folder, &["log", "--format=%s", "main..kompanion/t1"]).unwrap(), "Add b");
        // It failed because the app committed meanwhile: the app's commit counts, and the other one is kept.
        ok(&copy, "echo three > c.txt && git add c.txt && git commit -q -m 'Add c'");
        let lost = head(&copy);
        let tree = git(&copy.folder, &["rev-parse", &format!("{first}^{{tree}}")]).unwrap();
        let app = git(&copy.folder, &["commit-tree", "-p", &first, "-m", "From the app", &tree]).unwrap();
        git(&copy.folder, &["update-ref", branch, &app]).unwrap();
        assert_eq!(ok(&copy, "git log -1 --format=%s; git for-each-ref --format='%(objectname)' refs/left/"), format!("From the app\n{lost}"));
        assert_eq!(head(&copy), app);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn two_commands_at_once_wait_for_each_other() {
        let (base, copy) = start("two");
        let first = copy.clone();
        let one = std::thread::spawn(move || sh(&first, "echo two > b.txt && git add b.txt && git commit -q -m 'Add b' && touch begun && sleep 2"));
        for _ in 0..200 {
            if copy.top.join("begun").exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        ok(&copy, "echo three > c.txt && git add c.txt && git commit -q -m 'Add c'");
        let one = one.join().unwrap();
        assert!(one.ok, "{}", one.output);
        assert_eq!(git(&copy.folder, &["log", "--format=%s", "main..kompanion/t1"]).unwrap(), "Add c\nAdd b");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_command_inside_another_repository_leaves_that_one_alone() {
        let (base, copy) = start("inner");
        ok(&copy, "git init -q -b own inner && cd inner && git -c user.name=T -c user.email=t@example.com commit -q --allow-empty -m Inner");
        let inner = run(&copy, &copy.top.join("inner"), "cd .. && echo two > b.txt && git add b.txt && git commit -q -m 'Add b'", &[], 30);
        assert!(inner.ok, "{}", inner.output);
        assert_eq!(git(&copy.folder, &["log", "--format=%s", "main..kompanion/t1"]).unwrap(), "Add b");
        assert_eq!(ok(&copy, "cd inner && git log --format=%s own && git symbolic-ref HEAD"), "Inner\nrefs/heads/own");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_git_folder_that_makes_git_wait_does_not_hold_the_runner() {
        let (base, copy) = start("wait");
        let (now, begun) = (head(&copy), std::time::Instant::now());
        let r = sh(&copy, "d=$(git rev-parse --git-dir); rm $d/HEAD; mkfifo $d/HEAD");
        assert!(!r.ok && r.output.contains("took too long"), "{}", r.output);
        assert!(begun.elapsed().as_secs() < 25);
        assert_eq!(head(&copy), now);
        ok(&copy, "echo two > b.txt && git add b.txt && git commit -q -m 'Add b'");
        assert_ne!(head(&copy), now, "the next command works again");
        let _ = fs::remove_dir_all(&base);
    }

    /// bubblewrap makes the places for the folders it shows while the real disk is still there under another name.
    #[test]
    fn a_link_in_the_tasks_home_leads_nowhere() {
        let (base, copy) = start("way");
        let name = base.file_name().unwrap().to_str().unwrap().to_string();
        let far = base.join("far");
        sh(&copy, &format!("mv ~/{name} ~/aside && ln -s /oldroot{} ~/{name}; ln -s /oldroot{} ~/.cargo", far.display(), far.display()));
        assert_eq!(ok(&copy, "cat a.txt"), "one");
        assert!(!far.exists());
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
