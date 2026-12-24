//! UNDO-01: rights for one step count for that step only, and end with it, however it ends.
use super::*;

const FOLDER: &str = "/w/app";

async fn state() -> AppState {
    let db = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    for q in [
        "INSERT INTO users (id, name, password_hash, created_at) VALUES ('u1','a','x','2026')",
        "INSERT INTO machines (id, user_id, name, token_hash, created_at) VALUES ('m1','u1','desk','h','2026'), ('m2','u1','laptop','h2','2026'), ('m3','u1','mini','h3','2026'), ('m4','u1','tower','h4','2026'), ('m5','u1','box','h5','2026')",
    ] {
        sqlx::query(q).execute(&db).await.unwrap();
    }
    AppState::for_tests(toml::from_str("solo = false").unwrap(), db)
}

async fn grant(s: &AppState, machine: &str, rights: &str) {
    sqlx::query("INSERT OR REPLACE INTO machine_grants (machine_id, target, rights, granted_by, granted_at, expires) VALUES (?, ?, ?, 'a', '2026-01-01T00:00:00Z', '2099-01-01T00:00:00Z')")
        .bind(machine).bind(FOLDER).bind(rights).execute(&s.db).await.unwrap();
}

fn shell(folder: &str) -> Value {
    json!({ "tool": "shell", "cwd": folder, "command": "ls" })
}

async fn jobs(s: &AppState, machine: &str) -> Vec<Value> {
    let rows: Vec<(String,)> = sqlx::query_as("SELECT tool FROM machine_jobs WHERE machine_id = ? ORDER BY created_at, rowid").bind(machine).fetch_all(&s.db).await.unwrap();
    rows.into_iter().map(|(t,)| serde_json::from_str(&t).unwrap()).collect()
}

#[tokio::test]
async fn another_task_is_refused_while_a_step_has_its_rights() {
    let s = state().await;
    grant(&s, "m1", r#"["read","write"]"#).await;
    begin_step(&s, "u1", "m1", FOLDER).await;
    grant(&s, "m1", r#"["read","write","shell"]"#).await; // what the computer reports during the step
    assert!(!covered(&s, "m1", &shell("/w/app/.kompanion/worktrees/other")).await, "another task has to ask");
    assert!(covered(&s, "m1", &json!({ "tool": "read_file", "path": "/w/app/a.py" })).await, "what the user allowed for longer still counts");
    end_step(&s, "u1", "m1", FOLDER, false).await;
    let back = jobs(&s, "m1").await;
    assert_eq!(back[0]["tool"], "revoke_grant");
    assert_eq!(back[1]["grant"]["rights"], json!(["read", "write"]), "the earlier grant comes back, without shell");
}

/// Found in a rehearsal: a point is saved right after the copy was made, and the folder's own grant was gone for good.
#[tokio::test]
async fn a_step_right_after_another_one_keeps_the_users_own_grant() {
    let s = state().await;
    let read = json!({ "tool": "read_file", "path": "/w/app/a.py" });
    grant(&s, "m4", r#"["read","write"]"#).await;
    for _ in 0..3 {
        begin_step(&s, "u1", "m4", FOLDER).await;
        grant(&s, "m4", r#"["read","write","shell"]"#).await;
        end_step(&s, "u1", "m4", FOLDER, false).await;
        assert!(covered(&s, "m4", &read).await && !covered(&s, "m4", &shell(FOLDER)).await);
        // What the computer reports halfway: taken away, not yet given back.
        sqlx::query("DELETE FROM machine_grants WHERE machine_id = 'm4'").execute(&s.db).await.unwrap();
    }
    let back: Vec<Value> = jobs(&s, "m4").await.into_iter().filter(|j| j["tool"] == "add_grant").collect();
    assert_eq!(back.len(), 3);
    assert!(back.iter().all(|j| j["grant"]["rights"] == json!(["read", "write"]) && j["grant"]["expires"] == "2099-01-01T00:00:00Z"), "{back:?}");
}

#[tokio::test]
async fn two_steps_at_once_keep_no_rights_alive() {
    let s = state().await;
    grant(&s, "m2", r#"["read"]"#).await;
    begin_step(&s, "u1", "m2", FOLDER).await;
    grant(&s, "m2", r#"["read","shell"]"#).await;
    begin_step(&s, "u1", "m2", FOLDER).await;
    end_step(&s, "u1", "m2", FOLDER, false).await;
    assert!(jobs(&s, "m2").await.is_empty(), "the other step still needs them");
    end_step(&s, "u1", "m2", FOLDER, false).await;
    assert_eq!(jobs(&s, "m2").await[1]["grant"]["rights"], json!(["read"]), "not what the first step had");
}

/// Many steps begin and end at the same moment while one goes on: its rights stay until it ends, and are taken back once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn many_steps_at_the_same_moment_never_take_the_rights_of_one_that_goes_on() {
    let s = state().await;
    grant(&s, "m5", r#"["read"]"#).await;
    begin_step(&s, "u1", "m5", FOLDER).await;
    grant(&s, "m5", r#"["read","shell"]"#).await;
    let start = std::sync::Arc::new(tokio::sync::Barrier::new(40));
    let steps: Vec<_> = (0..40)
        .map(|_| {
            let (s, start) = (s.clone(), start.clone());
            tokio::spawn(async move {
                start.wait().await;
                for _ in 0..10 {
                    begin_step(&s, "u1", "m5", FOLDER).await;
                    tokio::task::yield_now().await;
                    end_step(&s, "u1", "m5", FOLDER, false).await;
                }
            })
        })
        .collect();
    for step in steps {
        step.await.unwrap();
    }
    let key = ("m5".to_string(), FOLDER.to_string());
    assert_eq!(ONE_STEP.lock().await.get(&key).map(|l| l.users), Some(1), "only the one that goes on");
    assert!(jobs(&s, "m5").await.is_empty(), "nothing was taken back while it goes on");
    end_step(&s, "u1", "m5", FOLDER, false).await;
    let back = jobs(&s, "m5").await;
    assert_eq!((back.len(), back[0]["tool"].as_str(), &back[1]["grant"]["rights"]), (2, Some("revoke_grant"), &json!(["read"])));
}

/// A computer that does every rights job and ends the step itself with `state` and `answer`.
/// It stops between two rounds: cut off halfway it would close the one connection, and the database in memory with it.
async fn computer(s: AppState, state: &'static str, answer: &'static str, stop: std::sync::Arc<std::sync::atomic::AtomicBool>) {
    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT id, tool FROM machine_jobs WHERE state = 'queued'").fetch_all(&s.db).await.unwrap();
        for (id, tool) in rows {
            let (st, out) = if tool.contains("_grant") { ("done", "") } else { (state, answer) };
            sqlx::query("UPDATE machine_jobs SET state = ?, result = ? WHERE id = ?").bind(st).bind(out).bind(&id).execute(&s.db).await.unwrap();
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn the_rights_end_when_the_step_ends_fails_or_is_stopped() {
    for (state_, answer) in [("done", "exit: 0"), ("failed", "it broke"), ("done", "stopped by you"), ("refused", "not granted")] {
        let s = state().await;
        grant(&s, "m3", r#"["read"]"#).await;
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let pc = tokio::spawn(computer(s.clone(), state_, answer, stop.clone()));
        let (got, _) = by_user(&s, "u1", "m3", &shell(FOLDER)).await;
        let key = ("m3".to_string(), FOLDER.to_string());
        for _ in 0..100 {
            if !ONE_STEP.lock().await.contains_key(&key) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        pc.await.unwrap();
        assert_eq!(got, state_);
        let all = jobs(&s, "m3").await;
        let kinds: Vec<&str> = all.iter().map(|j| j["tool"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["add_grant", "shell", "revoke_grant", "add_grant"], "{answer}");
        assert_eq!(all[3]["grant"]["rights"], json!(["read"]), "{answer}");
        assert!(!ONE_STEP.lock().await.contains_key(&key), "forgotten once the computer took it back");
        assert_eq!(sqlx::query_as::<_, (i64,)>("SELECT COUNT(*) FROM one_step_rights").fetch_one(&s.db).await.unwrap().0, 0);
    }
}

#[tokio::test]
async fn a_restart_takes_back_what_a_step_still_had() {
    let s = state().await;
    let earlier = json!({ "target": FOLDER, "rights": ["read", "write"], "granted_by": "a", "granted_at": "2026", "expires": "2099-01-01T00:00:00Z" });
    sqlx::query("INSERT INTO one_step_rights (machine_id, target, user_id, earlier) VALUES ('m1', ?, 'u1', ?)").bind(FOLDER).bind(earlier.to_string()).execute(&s.db).await.unwrap();
    end_steps_after_restart(&s).await;
    let back = jobs(&s, "m1").await;
    assert_eq!((back[0]["tool"].as_str(), &back[1]["grant"]["rights"]), (Some("revoke_grant"), &json!(["read", "write"])));
    end_steps_after_restart(&s).await;
    assert_eq!(jobs(&s, "m1").await.len(), 2, "once");
}

/// KG-03: without a lasting right the check of a task was refused, and the task never got done.
#[tokio::test]
async fn the_check_of_a_task_asks_like_any_other_step() {
    let s = state().await;
    for q in ["INSERT INTO projects (id, name, updated_at) VALUES ('p1','app','2026')", "INSERT INTO chats (id, project_id, title, updated_at, user_id) VALUES ('c1','p1','Task: a','2026','u1')"] {
        sqlx::query(q).execute(&s.db).await.unwrap();
    }
    let run = |s: AppState| tokio::spawn(async move { check(&s, "u1", "c1", "m2", "r1", FOLDER, "make test").await });
    let card = |s: AppState| async move { sqlx::query_as::<_, (String, String)>("SELECT id, state FROM pc_actions WHERE chat_id = 'c1' ORDER BY created_at DESC LIMIT 1").fetch_optional(&s.db).await.unwrap() };
    let wait = || tokio::time::sleep(Duration::from_millis(100));

    let asked = run(s.clone());
    let id = loop {
        if let Some((id, state)) = card(s.clone()).await {
            assert_eq!(state, "pending");
            break id;
        }
        wait().await;
    };
    assert!(jobs(&s, "m2").await.is_empty(), "nothing runs before the yes");
    sqlx::query("UPDATE pc_actions SET state = 'denied' WHERE id = ?").bind(&id).execute(&s.db).await.unwrap();
    assert!(asked.await.unwrap().unwrap_err().contains("declined"));

    // With a lasting right there is no card, and the exit code at the end of a long output is still there.
    grant(&s, "m2", r#"["read","shell"]"#).await;
    let ran = run(s.clone());
    while jobs(&s, "m2").await.is_empty() {
        wait().await;
    }
    assert_eq!(jobs(&s, "m2").await[0]["command"], "make test");
    let long = format!("{}\nexit: 1", "line\n".repeat(3000));
    sqlx::query("UPDATE machine_jobs SET state = 'done', result = ? WHERE machine_id = 'm2'").bind(&long).execute(&s.db).await.unwrap();
    let (state, output) = ran.await.unwrap().unwrap();
    assert!(matches!(crate::scheduler::check_verdict(&state, &output), crate::scheduler::Verdict::Fail(_)));
}
