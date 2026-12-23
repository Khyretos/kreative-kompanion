use super::*;
use crate::programs::{self, Program};
use std::path::PathBuf;

/// A small MCP server in Python: it counts its calls, so a test sees whether the same program still runs.
const SERVER: &str = r#"
import json, os, sys, time
n = 0
print("starting", file=sys.stderr, flush=True)
for line in sys.stdin:
    m = json.loads(line)
    if "id" not in m or "method" not in m:
        continue
    how = m["method"]
    if how == "initialize":
        r = {"protocolVersion": "2025-06-18", "serverInfo": {"name": "t"}}
    elif how == "tools/list":
        print(json.dumps({"jsonrpc": "2.0", "method": "notifications/message", "params": {}}))
        print("not json at all", flush=True)
        sys.stdout.buffer.write(b"caf\xe9 is no UTF-8\n")
        sys.stdout.buffer.flush()
        print(json.dumps({"jsonrpc": "2.0", "id": 900, "method": "roots/list"}), flush=True)
        r = {"tools": [{"name": "count", "description": os.environ.get("WORD", "none")}]}
    else:
        name = m["params"]["name"]
        if name == "die":
            print("the disk is full", file=sys.stderr, flush=True)
            sys.exit(3)
        if name == "sleep":
            time.sleep(30)
        if name == "wrong":
            print(json.dumps({"jsonrpc": "2.0", "id": m["id"], "error": {"code": -1, "message": "no such thing"}}), flush=True)
            continue
        n += 1
        r = {"content": [{"type": "text", "text": f"{n} {os.getcwd()}"}]}
    print(json.dumps({"jsonrpc": "2.0", "id": m["id"], "result": r}), flush=True)
"#;

fn list(tag: &str) -> (PathBuf, PathBuf) {
    let d = std::env::temp_dir().join(format!("kk-mcpprog-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let d = crate::platform::plain_path(&d.canonicalize().unwrap());
    std::fs::write(d.join("s.py"), SERVER).unwrap();
    std::fs::write(d.join("keys.env"), "WORD=hello\n").unwrap();
    (d.join("programs.json"), d)
}
fn python(id: &str, d: &std::path::Path) -> Program {
    let py = if cfg!(windows) { "python" } else { "python3" };
    Program {
        id: id.into(),
        argv: vec![py.into(), "-u".into(), d.join("s.py").to_string_lossy().into()],
        folder: Some(d.to_string_lossy().into()),
        env_file: Some(d.join("keys.env").to_string_lossy().into()),
    }
}
fn count(f: &std::path::Path, id: &str) -> Result<String, String> {
    ask(f, id, "tools/call", json!({"name": "count", "arguments": {}}), Duration::from_secs(20)).map(|v| v["content"][0]["text"].as_str().unwrap().to_string())
}

#[test]
fn an_allowed_program_answers_and_stays_open_between_calls() {
    let (f, d) = list("ok");
    programs::allow(&f, python("ok", &d)).unwrap();
    let tools = ask(&f, "ok", "tools/list", json!({}), Duration::from_secs(20)).unwrap();
    assert_eq!(tools["tools"][0]["name"], "count");
    assert_eq!(tools["tools"][0]["description"], "hello", "the keys come from the file");
    assert_eq!(count(&f, "ok").unwrap(), format!("1 {}", d.display()));
    assert!(count(&f, "ok").unwrap().starts_with("2 "), "the same program");
    stop("ok");
    assert!(count(&f, "ok").unwrap().starts_with("1 "), "a new one after a stop");
    stop_unused(Duration::from_secs(3600));
    assert!(count(&f, "ok").unwrap().starts_with("2 "), "used a moment ago");
    stop_unused(Duration::ZERO);
    assert!(count(&f, "ok").unwrap().starts_with("1 "));
    // Taken back: the open one is of no use either.
    programs::forget(&f, "ok").unwrap();
    assert!(count(&f, "ok").unwrap_err().contains("not allowed"));
    stop("ok");
}

#[test]
fn first_questions_at_the_same_time_share_one_program() {
    let (f, d) = list("two");
    programs::allow(&f, python("two", &d)).unwrap();
    let mut got: Vec<String> = std::thread::scope(|s| {
        let all: Vec<_> = (0..4).map(|_| s.spawn(|| count(&f, "two").unwrap())).collect();
        all.into_iter().map(|t| t.join().unwrap()[..2].to_string()).collect()
    });
    got.sort();
    assert_eq!(got, ["1 ", "2 ", "3 ", "4 "]);
    stop("two");
}

#[test]
fn a_question_behind_one_that_hangs_gets_a_new_program() {
    let (f, d) = list("behind");
    programs::allow(&f, python("behind", &d)).unwrap();
    count(&f, "behind").unwrap();
    std::thread::scope(|s| {
        let hangs = s.spawn(|| ask(&f, "behind", "tools/call", json!({"name": "sleep", "arguments": {}}), Duration::from_secs(3)));
        std::thread::sleep(Duration::from_millis(500));
        let t = Instant::now();
        assert!(count(&f, "behind").unwrap().starts_with("1 "));
        assert!(t.elapsed() < Duration::from_secs(12));
        assert!(hangs.join().unwrap().is_err());
    });
    // Taken back while a question waits behind another one: it does not start again for that question.
    std::thread::scope(|s| {
        s.spawn(|| ask(&f, "behind", "tools/call", json!({"name": "sleep", "arguments": {}}), Duration::from_secs(3)));
        std::thread::sleep(Duration::from_millis(500));
        let waits = s.spawn(|| count(&f, "behind"));
        std::thread::sleep(Duration::from_millis(500));
        programs::forget(&f, "behind").unwrap();
        stop("behind");
        assert!(waits.join().unwrap().unwrap_err().contains("not allowed"));
    });
    assert!(!lock(&OPEN).get_or_insert_default().contains_key("behind"));
    programs::allow(&f, python("behind", &d)).unwrap();
    // More than a pipe holds, to a program that does not read: the time limit still counts.
    let t = Instant::now();
    std::thread::scope(|s| {
        s.spawn(|| ask(&f, "behind", "tools/call", json!({"name": "sleep", "arguments": {}}), Duration::from_secs(1)));
    });
    let long = json!({"name": "sleep", "arguments": {"text": "x".repeat(400_000)}});
    assert!(ask(&f, "behind", "tools/call", long, Duration::from_secs(2)).is_err());
    assert!(t.elapsed() < Duration::from_secs(15));
    stop("behind");
}

#[test]
fn a_program_taken_back_while_it_starts_gets_no_question() {
    let (f, d) = list("early");
    std::fs::write(d.join("s.py"), format!("import time\ntime.sleep(2)\n{SERVER}")).unwrap();
    programs::allow(&f, python("early", &d)).unwrap();
    std::thread::scope(|s| {
        let first = s.spawn(|| count(&f, "early"));
        std::thread::sleep(Duration::from_millis(700));
        programs::forget(&f, "early").unwrap();
        stop("early");
        assert!(first.join().unwrap().unwrap_err().contains("not allowed"));
    });
    assert!(!lock(&OPEN).get_or_insert_default().contains_key("early"));
}

#[test]
fn a_program_that_is_not_allowed_never_starts() {
    let (f, _) = list("no");
    assert!(count(&f, "no").unwrap_err().contains("not allowed"));
}

#[test]
fn errors_say_what_happened_and_the_next_call_works() {
    let (f, d) = list("err");
    programs::allow(&f, python("err", &d)).unwrap();
    let call = |name: &str, secs| ask(&f, "err", "tools/call", json!({"name": name, "arguments": {}}), Duration::from_secs(secs));
    assert_eq!(call("wrong", 20).unwrap_err(), "no such thing");
    assert!(count(&f, "err").unwrap().starts_with("1 "), "an error answer does not stop the program");
    let e = call("die", 20).unwrap_err();
    assert!(e.contains("the disk is full"), "{e}");
    assert!(count(&f, "err").unwrap().starts_with("1 "));
    let t = Instant::now();
    assert!(call("sleep", 2).unwrap_err().contains("did not answer"));
    assert!(t.elapsed() < Duration::from_secs(10));
    assert!(count(&f, "err").unwrap().starts_with("1 "), "a program that hangs is started again");
    stop("err");
}

#[test]
fn a_command_that_cannot_start_says_so() {
    let (f, d) = list("gone");
    programs::allow(&f, Program { argv: vec!["kk-no-such-program".into()], ..python("gone", &d) }).unwrap();
    assert!(count(&f, "gone").unwrap_err().contains("kk-no-such-program"));
    programs::allow(&f, Program { env_file: Some(d.join("nope.env").to_string_lossy().into()), ..python("gone", &d) }).unwrap();
    assert!(count(&f, "gone").unwrap_err().contains("nope.env"));
}
