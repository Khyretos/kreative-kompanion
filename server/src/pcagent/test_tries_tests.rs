//! RUN-01: a task that may not change tests stops trying, and one in its own copy leaves the user's stash alone.
use super::*;
use axum::{Router, routing::post};

const COPY: &str = "/w/app/.kompanion/worktrees/t-1";

/// A model that gives these commands one by one (every one as its own answer), then says it is done.
async fn state(commands: Vec<Value>) -> AppState {
    let left = std::sync::Arc::new(std::sync::Mutex::new(commands.into_iter()));
    let app = Router::new().route("/v1/chat/completions", post(move || {
        let left = left.clone();
        async move {
            let message = match left.lock().unwrap().next() {
                Some(calls) => json!({ "role": "assistant", "content": "", "tool_calls": calls }),
                None => json!({ "role": "assistant", "content": "All done." }),
            };
            Json(json!({ "choices": [{ "message": message, "finish_reason": "stop" }], "usage": {} }))
        }
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let db = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    for q in [
        "INSERT INTO users (id, name, password_hash, created_at) VALUES ('u1','a','x','2026')",
        "INSERT INTO machines (id, user_id, name, token_hash, created_at) VALUES ('m1','u1','desk','h','2026')",
        "INSERT INTO projects (id, name, updated_at, user_id) VALUES ('p1','app','2026','u1')",
        "INSERT INTO chats (id, project_id, title, updated_at, user_id) VALUES ('c1','p1','Task: x','2026','u1')",
    ] {
        sqlx::query(q).execute(&db).await.unwrap();
    }
    let config = format!("solo = false\n[[provider]]\nid = \"p\"\nname = \"P\"\nkind = \"openai-compatible\"\nbase_url = \"http://{addr}/v1\"\nlocal = true\n");
    AppState::for_tests(toml::from_str(&config).unwrap(), db)
}

fn call(id: &str, name: &str, args: Value) -> Value {
    json!({ "id": id, "type": "function", "function": { "name": name, "arguments": args.to_string() } })
}

fn shell(folder: &str, command: &str) -> Value {
    json!([call("a", "shell", json!({ "cwd": folder, "command": command }))])
}

async fn run(s: &AppState, protect: Option<Vec<String>>, folder: &str) -> Result<String, String> {
    let role = RoleAssignment { role: "worker".into(), provider_id: "p".into(), model_id: "m".into(), effort: "auto".into() };
    let agent = Agent {
        s: s.clone(), user_id: "u1".into(), chat_id: "c1".into(), machine_id: "m1".into(), role, auto: true, max_steps: 20, effort: crate::effort::Effort::Medium,
        folder: Some(folder.into()), task_id: Some("t1".into()), run_id: None, protect, tests_allowed: vec![],
    };
    agent.run(vec![json!({ "role": "user", "content": "go" })]).await
}

async fn refusals(s: &AppState) -> Vec<String> {
    sqlx::query_scalar("SELECT result FROM pc_actions WHERE state = 'refused' ORDER BY rowid").fetch_all(&s.db).await.unwrap()
}

#[tokio::test]
async fn a_step_ends_after_three_tries_to_change_a_test() {
    let write = |c: &str| shell(COPY, c);
    let s = state(vec![write("echo a >> test_a.py"), write("cp x.py test_a.py"), write("rm test_a.py"), write("tee test_a.py")]).await;
    let why = run(&s, Some(vec![]), COPY).await.unwrap_err();
    assert_eq!(why, "it tried 3 times to change a test file, and this task may not");
    assert!(kept_trying_tests(&why) && !hit_step_limit(&why) && !kept_trying_tests("stopped by you"));
    assert_eq!(refusals(&s).await.len(), 3, "the fourth is never asked for");
}

#[tokio::test]
async fn several_files_in_one_answer_are_one_try() {
    let many: Vec<Value> = (0..4).map(|i| call(&format!("c{i}"), "write_file", json!({ "path": format!("{COPY}/test_{i}.py"), "content": "x" }))).collect();
    let s = state(vec![json!(many)]).await;
    assert_eq!(run(&s, Some(vec![]), COPY).await.as_deref(), Ok("All done."));
    assert_eq!(refusals(&s).await.len(), 4);
}

#[tokio::test]
async fn git_stash_is_refused_in_the_copy_and_the_step_goes_on() {
    let s = state((0..4).map(|_| shell(COPY, "git stash && git stash pop")).collect()).await;
    assert_eq!(run(&s, None, COPY).await.as_deref(), Ok("All done."), "not a try to change a test");
    assert_eq!(refusals(&s).await, vec![crate::taskrun::gitguard::NO_STASH; 4]);
}

/// SHIELD-01: only the user's own choice at the start takes the shield away.
#[tokio::test]
async fn a_command_leaves_the_shield_only_in_a_run_the_user_started_without_it() {
    let s = state(vec![]).await;
    for q in [
        "INSERT INTO tasks (id, project_id, title, state, position, updated_at, user_id) VALUES ('t1','p1','x','running',1,'2026','u1')",
        "INSERT INTO runs (id, task_id, user_id, chat_id, machine_id, folder, started_at, status) VALUES ('on','t1','u1','c1','m1','/w/app','2026','running')",
        "INSERT INTO runs (id, task_id, user_id, chat_id, machine_id, folder, started_at, status, shield) VALUES ('off','t1','u1','c1','m1','/w/app','2026','running',0)",
    ] {
        sqlx::query(q).execute(&s.db).await.unwrap();
    }
    let job = tools::to_job("shell", &json!({ "cwd": COPY, "command": "ls", "shield": false })).unwrap();
    assert_eq!(job, json!({ "tool": "shell", "cwd": COPY, "command": "ls" }), "the model has no say in it");
    for run in [Some("on"), Some("gone"), None] {
        assert_eq!(with_shield(&s, run, job.clone()).await, job, "{run:?}");
    }
    assert_eq!(with_shield(&s, Some("off"), job.clone()).await["shield"], false);
    let read = json!({ "tool": "read_file", "path": "/w/a" });
    assert_eq!(with_shield(&s, Some("off"), read.clone()).await, read);
}
