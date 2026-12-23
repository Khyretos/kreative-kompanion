//! Runs a program without a shell, with a timeout and capped output. Used by
//! the PC-control tools. (Claude wrote this after two failed model drafts; the
//! tests are the model's.)

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::tools::Outcome;

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    /// Set by the job thread before it runs a tool: when it turns true, the running command
    /// is killed and reported as "stopped by you".
    pub static STOP: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

/// The signal target for the process group `pid`: -pgid; None for ids below 2 (0 and 1 mean everyone) and for ids that do not fit an i32.
#[cfg_attr(windows, allow(dead_code))]
fn group_target(pid: u32) -> Option<i32> {
    if 2 <= pid && pid <= i32::MAX as u32 {
        Some(-(pid as i32))
    } else {
        None
    }
}

/// Kills the process group `pid` (the command and everything it started) by calling kill(2).
#[cfg(unix)]
pub(crate) fn kill_group(pid: u32) {
    if let Some(target) = group_target(pid) {
        // SAFETY: plain syscall; the target is a negative group id of a child we started, never 0, -1 or positive.
        unsafe { libc::kill(target, libc::SIGKILL) };
    }
}

#[cfg(windows)]
pub(crate) fn kill_group(pid: u32) {
    let _ = Command::new("taskkill")
        .args(crate::platform::taskkill_args(pid))
        .status();
}

const CAP: u64 = 64 * 1024;

/// Runs `program args` (no shell), stdin closed, stdout+stderr drained in threads
/// (64 KiB cap each), killed after `timeout_secs`. Output is stdout then stderr,
/// cut to 64 KiB, then a line `exit: N` (-1 on timeout or kill). ok = exit 0.
pub fn run_cmd(program: &str, args: &[String], cwd: Option<&Path>, envs: &[(String, String)], timeout_secs: u64) -> Outcome {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .envs(envs.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(d) = cwd {
        cmd.current_dir(crate::platform::plain_path(d));
    }
    // Put the child in its own process group so we can kill the whole tree.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let _ = cmd.process_group(0);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return Outcome { ok: false, output: format!("could not start {program}: {e}") },
    };
    // Drain both pipes in threads so a chatty command can't block on a full
    // pipe; anything past the cap is read and dropped.
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut p) = pipe {
                let _ = Read::take(&mut p, CAP).read_to_end(&mut buf);
                let _ = std::io::copy(&mut p, &mut std::io::sink());
            }
            buf
        })
    };
    let out_t = drain(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let err_t = drain(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let start = Instant::now();
    let mut timed_out = false;
    let stop = STOP.with(|s| s.borrow().clone());
    let mut stopped = false;
    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code().unwrap_or(-1),
            Ok(None) if stop.as_ref().is_some_and(|f| f.load(Ordering::Relaxed)) => {
                stopped = true;
                kill_group(child.id());
                let _ = child.kill();
                let _ = child.wait();
                break -1;
            }
            Ok(None) if start.elapsed() < Duration::from_secs(timeout_secs) => thread::sleep(Duration::from_millis(50)),
            Ok(None) => {
                timed_out = true;
                kill_group(child.id());
                let _ = child.kill();
                let _ = child.wait();
                break -1;
            }
            Err(_) => break -1,
        }
    };
    let mut bytes = out_t.join().unwrap_or_default();
    bytes.extend(err_t.join().unwrap_or_default());
    bytes.truncate(CAP as usize);
    let mut output = String::from_utf8_lossy(&bytes).into_owned();
    if !output.is_empty() && !output.ends_with('\n') {
        output.push('\n');
    }
    if timed_out {
        output.push_str(&format!("timed out after {timeout_secs} s\n"));
    }
    if stopped {
        output.push_str("stopped by you\n");
    }
    output.push_str(&format!("exit: {code}"));
    Outcome { ok: code == 0, output }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_target_is_the_negative_group_id() {
        // kill(-pgid) signals the group; never shell out to `kill -PID` (procps 4.x reads -1234567 as -1 = everyone).
        assert_eq!(group_target(1234567), Some(-1234567));
        assert_eq!(group_target(2), Some(-2));
    }

    #[test]
    fn group_target_refuses_ids_that_mean_everyone_or_overflow() {
        assert_eq!(group_target(0), None);
        assert_eq!(group_target(1), None);
        assert_eq!(group_target(u32::MAX), None);
        assert_eq!(group_target(i32::MAX as u32 + 1), None);
        assert!(group_target(i32::MAX as u32).is_some());
    }

    fn a(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|s| s.to_string()).collect()
    }

    /// The program and arguments that run a one-line script in the OS's own shell: `sh -c` on unix, `cmd /C` on Windows.
    fn shell(unix: &str, windows: &str) -> (&'static str, Vec<String>) {
        if cfg!(windows) {
            ("cmd", a(&["/C", windows]))
        } else {
            ("sh", a(&["-c", unix]))
        }
    }

    #[test]
    fn test_echo_hi() {
        let (program, args) = shell("echo hi", "echo hi");
        let mut outcome = run_cmd(program, &args, None, &[], 10);
        outcome.output = outcome.output.replace("\r\n", "\n");
        assert!(outcome.ok);
        assert!(outcome.output.starts_with("hi\n"));
        assert!(outcome.output.ends_with("exit: 0"));
    }

    #[test]
    fn test_exit_3() {
        let (program, args) = shell("exit 3", "exit 3");
        let outcome = run_cmd(program, &args, None, &[], 10);
        assert!(!outcome.ok);
        assert!(outcome.output.ends_with("exit: 3"));
    }

    #[test]
    fn test_timeout_kills_children() {
        let start = Instant::now();
        let (program, args) = shell("sleep 30 & sleep 30; echo never", "ping -n 30 127.0.0.1 >nul");
        let outcome = run_cmd(program, &args, None, &[], 1);
        let elapsed = start.elapsed();
        assert!(!outcome.ok);
        assert!(outcome.output.contains("timed out"));
        assert!(elapsed < Duration::from_secs(5));
    }

    #[test]
    fn test_stop_flag() {
        let f = Arc::new(AtomicBool::new(false));
        STOP.with(|s| *s.borrow_mut() = Some(f.clone()));
        let f2 = f.clone();
        let stopper = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            f2.store(true, Ordering::Relaxed);
        });
        let start = Instant::now();
        let (program, args) = shell("sleep 30", "ping -n 30 127.0.0.1 >nul");
        let outcome = run_cmd(program, &args, None, &[], 60);
        let elapsed = start.elapsed();
        assert!(!outcome.ok);
        assert!(outcome.output.contains("stopped by you"));
        assert!(elapsed < Duration::from_secs(5));
        STOP.with(|s| *s.borrow_mut() = None);
        stopper.join().ok();
    }

    #[test]
    fn test_missing_program() {
        let outcome = run_cmd("nonexistent_program_xyz", &[], None, &[], 10);
        assert!(!outcome.ok);
        assert!(outcome.output.contains("could not start"));
    }

    #[test]
    fn test_cwd() {
        let tmpdir = std::env::temp_dir().join(format!("kk-cwd-test-{}", std::process::id()));
        std::fs::create_dir_all(&tmpdir).expect("failed to create temp dir");
        let (program, args) = shell("pwd", "cd");
        let outcome = run_cmd(program, &args, Some(&tmpdir), &[], 10);
        assert!(outcome.ok);
        assert!(outcome.output.contains(tmpdir.to_string_lossy().as_ref()));
        std::fs::remove_dir_all(&tmpdir).expect("failed to remove temp dir");
    }
}
