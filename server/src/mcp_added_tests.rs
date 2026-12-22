use super::*;

async fn state() -> AppState {
    let opts = sqlx::sqlite::SqliteConnectOptions::new().in_memory(true).foreign_keys(true);
    let db = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(opts).await.unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    for q in [
        "INSERT INTO users (id, name, password_hash, created_at, is_admin) VALUES ('u1','ada','x','2026',1), ('u2','bob','x','2026',0)",
        "INSERT INTO machines (id, user_id, name, token_hash, created_at) VALUES ('m1','u1','desk','h','2026'), ('m2','u2','lap','h','2026')",
    ] {
        sqlx::query(q).execute(&db).await.unwrap();
    }
    let mut cfg: crate::config::Config = toml::from_str("").unwrap();
    cfg.mcp.push(crate::mcp::tests::server("http://127.0.0.1:9/mcp", None)); // called "stub"
    AppState::for_tests(cfg, db)
}

fn form(v: Value) -> Form {
    serde_json::from_value(v).unwrap()
}
fn why(v: Value) -> String {
    check("i", "u1", &form(v), &["Web".into(), "Docs".into()], &["/run/secrets".into()]).err().unwrap()
}
fn user(id: &str) -> User {
    User { id: id.into(), name: id.into() }
}

#[test]
fn a_form_that_is_not_clear_is_refused_with_a_reason() {
    assert!(why(json!({"name": " ", "kind": "http"})).contains("name"));
    assert!(why(json!({"name": "docs", "kind": "http", "url": "https://a.example/mcp"})).contains("already"));
    assert!(why(json!({"name": "A", "kind": "http", "url": "file:///etc/passwd"})).contains("https://"));
    assert!(why(json!({"name": "A", "kind": "http", "url": "https://me:secret@a.example/mcp"})).contains("login"));
    assert!(why(json!({"name": "A", "kind": "http", "url": "https://a.example/mcp", "tokenEnv": "PATH"})).contains("_TOKEN"));
    assert!(why(json!({"name": "A", "kind": "http", "url": "https://a.example/mcp", "tokenFile": "/etc/shadow"})).contains("/run/secrets"));
    assert!(why(json!({"name": "A", "kind": "http", "url": "https://a.example/mcp", "tokenEnv": "A_KEY", "tokenFile": "/run/secrets/a"})).contains("one place"));
    assert!(why(json!({"name": "A", "kind": "program", "command": "npx x"})).contains("computer"));
    assert!(why(json!({"name": "A", "kind": "program", "machineId": "m1", "command": " "})).contains("command"));
    assert!(why(json!({"name": "A", "kind": "program", "machineId": "m1", "command": "npx x", "folder": "app"})).contains("full path"));
    assert!(why(json!({"name": "A", "kind": "other"})).contains("address or a program"));
}

#[test]
fn full_paths_on_every_system() {
    assert!(full_path("/home/ada") && full_path("C:\\Users\\ada") && full_path("D:/work"));
    assert!(!full_path("work") && !full_path("~/work") && !full_path("C:") && !full_path("/a\nb"));
}

#[tokio::test]
async fn an_added_address_belongs_to_its_user_and_stands_next_to_the_config_files() {
    let s = state().await;
    let f = json!({"name": "Docs  site", "kind": "http", "url": "https://docs.example/mcp", "tokenEnv": "DOCS_TOKEN", "description": "Our docs"});
    let v = create(State(s.clone()), Extension(user("u1")), Json(form(f.clone()))).await.unwrap().0;
    assert_eq!((v["name"].as_str(), v["tokenEnv"].as_str()), (Some("Docs site"), Some("DOCS_TOKEN")));
    let names = |l: Vec<McpServerConfig>| l.into_iter().map(|c| c.name).collect::<Vec<_>>();
    assert_eq!(names(all(&s, "u1").await), ["stub", "Docs site"]);
    assert_eq!(names(all(&s, "u2").await), ["stub"]);
    // The same name twice, a name of the config file, and somebody who is no admin.
    assert!(create(State(s.clone()), Extension(user("u1")), Json(form(f.clone()))).await.is_err());
    assert!(create(State(s.clone()), Extension(user("u1")), Json(form(json!({"name": "Stub", "kind": "http", "url": "https://a.example"})))).await.is_err());
    assert!(matches!(create(State(s.clone()), Extension(user("u2")), Json(form(f))).await, Err(ApiError::Forbidden(_))));
    // Another user can neither change nor remove it.
    let id = v["id"].as_str().unwrap().to_string();
    assert!(matches!(delete(State(s.clone()), Extension(user("u2")), Path(id.clone())).await, Err(ApiError::NotFound)));
    delete(State(s.clone()), Extension(user("u1")), Path(id)).await.unwrap();
    assert_eq!(names(all(&s, "u1").await), ["stub"]);
}

#[tokio::test]
async fn a_program_is_only_kept_after_its_exact_command_is_confirmed_and_the_computer_took_it() {
    let s = state().await;
    let mut f = json!({"name": "Files", "kind": "program", "machineId": "m1", "command": "npx  -y 'some server'", "folder": "/home/ada"});
    let v = create(State(s.clone()), Extension(user("u1")), Json(form(f.clone()))).await.unwrap().0;
    assert_eq!(v["confirm"], json!({"command": "npx -y \"some server\"", "machine": "desk", "folder": "/home/ada", "envFile": null}));
    // Another command than the one on the screen asks again.
    f["confirmed"] = json!("npx -y other");
    assert!(create(State(s.clone()), Extension(user("u1")), Json(form(f.clone()))).await.unwrap().0["confirm"].is_object());
    // Confirmed, but the computer is off: nothing is kept and nothing waits for it.
    f["confirmed"] = v["confirm"]["command"].clone();
    assert!(create(State(s.clone()), Extension(user("u1")), Json(form(f.clone()))).await.is_err());
    // Somebody else's computer does not exist for this user.
    f["machineId"] = json!("m2");
    assert!(matches!(create(State(s.clone()), Extension(user("u1")), Json(form(f))).await, Err(ApiError::NotFound)));
    let n: i64 = sqlx::query_scalar("SELECT (SELECT COUNT(*) FROM mcp_servers) + (SELECT COUNT(*) FROM machine_jobs)").fetch_one(&s.db).await.unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn a_question_to_a_program_goes_to_its_computer_by_id_and_a_removed_one_is_forgotten_there() {
    let s = state().await;
    let r = check("p1", "u1", &form(json!({"name": "Files", "kind": "program", "machineId": "m1", "command": "npx x"})), &[], &[]).unwrap();
    save(&s, &r).await.unwrap();
    let c = all(&s, "u1").await.pop().unwrap();
    let p = c.program.clone().unwrap();
    assert!(ask(&p, "tools/list", json!({}), 5).await.unwrap_err().to_string().contains("off"));
    sqlx::query("UPDATE machines SET last_seen = ? WHERE id = 'm1'").bind(util::now()).execute(&s.db).await.unwrap();
    let db = s.db.clone();
    let pc = tokio::spawn(async move {
        loop {
            if let Some(j) = access::take_jobs(&db, "m1").await.unwrap().pop() {
                sqlx::query("UPDATE machine_jobs SET state = 'done', result = ? WHERE id = ?")
                    .bind(r#"{"content":[{"type":"text","text":"two files"}]}"#).bind(j["id"].as_str().unwrap()).execute(&db).await.unwrap();
                return j["tool"].clone();
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    let (text, _, _) = mcp::call_tool_full(&s.http, &c, "list", &json!({"at": "/"})).await.unwrap();
    assert_eq!(text, "two files");
    let job = pc.await.unwrap();
    assert_eq!((job["tool"].as_str(), job["id"].as_str(), job["method"].as_str()), (Some("mcp_program"), Some("p1"), Some("tools/call")));
    assert_eq!(job["params"], json!({"name": "list", "arguments": {"at": "/"}}));
    assert!(job.get("argv").is_none(), "a question never holds a command");
    delete(State(s.clone()), Extension(user("u1")), Path("p1".into())).await.unwrap();
    let left = access::take_jobs(&s.db, "m1").await.unwrap();
    assert_eq!(left[0]["tool"], json!({"tool": "mcp_program", "action": "forget", "id": "p1"}));
}
