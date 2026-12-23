use super::*;

async fn db() -> SqlitePool {
    let db = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    for q in [
        "INSERT INTO users (id, name, password_hash, created_at) VALUES ('u1','a','x','2026'), ('u2','b','x','2026')",
        "INSERT INTO projects (id, name, updated_at, user_id) VALUES ('p1','app','2026','u1')",
        "INSERT INTO machines (id, user_id, name, token_hash, created_at) VALUES ('m1','u1','desk','h','2026')",
        "INSERT INTO tasks (id, project_id, title, state, position, updated_at, user_id, machine_id, folder, copy_name, branch, base) VALUES
         ('t1','p1','Fix it','done',1,'2026','u1','m1','/w/app','fix-it-t1','kompanion/fix-it-t1','abc1234'),
         ('t2','p1','Old one','done',2,'2026','u1','m1','/w/app',NULL,NULL,NULL)",
    ] {
        sqlx::query(q).execute(&db).await.unwrap();
    }
    db
}

async fn add(db: &SqlitePool, id: &str, file: &str, side: &str, line: i64, body: &str) {
    sqlx::query("INSERT INTO task_comments (id, task_id, user_id, file, side, line, quote, body, created_at) VALUES (?, 't1', 'u1', ?, ?, ?, ' let x = 1; ', ?, '2026')")
        .bind(id).bind(file).bind(side).bind(line).bind(body).execute(db).await.unwrap();
}

#[tokio::test]
async fn only_the_owner_sees_a_copy_and_a_task_without_one_says_so() {
    let db = db().await;
    let c = copy_of(&db, "t1", "u1").await.unwrap();
    assert_eq!((c.name.as_str(), c.running), ("fix-it-t1", false));
    assert_eq!(job(&c, "diff", false), json!({"tool": "task_tree", "action": "diff", "folder": "/w/app", "name": "fix-it-t1", "base": "abc1234", "force": false}));
    assert!(matches!(copy_of(&db, "t1", "u2").await, Err(ApiError::NotFound)));
    assert!(matches!(copy_of(&db, "t2", "u1").await, Err(ApiError::BadRequest(_))));
}

#[tokio::test]
async fn sent_comments_become_the_next_runs_task_and_are_done_after_it() {
    let db = db().await;
    add(&db, "k2", "src/b.rs", "new", 7, "Give it a clear name").await;
    add(&db, "k1", "src/a.rs", "old", 3, "Why did this go away?").await;
    assert_eq!(with_comments(&db, "t1", "Goal".into()).await, "Goal", "a comment that is not sent stays with the user");
    assert_eq!(turn(&db, "t1", "open", "sent").await.unwrap(), 2);
    let text = with_comments(&db, "t1", "Goal".into()).await;
    assert!(text.starts_with("Goal\n\n## Comments"), "{text}");
    assert!(text.ends_with("- src/a.rs, line 3 before the change (`let x = 1;`): Why did this go away?\n- src/b.rs, line 7 (`let x = 1;`): Give it a clear name"), "{text}");
    run_ended(&db, "t1", true).await;
    assert_eq!(with_comments(&db, "t1", "Goal".into()).await, "Goal");
    let list = comments_of(&db, "t1", "u1").await.unwrap();
    assert!(list.len() == 2 && list.iter().all(|c| c["state"] == "done"));
    assert!(comments_of(&db, "t1", "u2").await.unwrap().is_empty());
}

#[tokio::test]
async fn a_comment_the_run_never_read_goes_back_to_not_sent() {
    let db = db().await;
    add(&db, "k1", "a.rs", "new", 1, "x").await;
    turn(&db, "t1", "open", "sent").await.unwrap();
    run_ended(&db, "t1", false).await;
    assert_eq!(comments_of(&db, "t1", "u1").await.unwrap()[0]["state"], "open");
}

#[tokio::test]
async fn only_a_pull_request_that_was_made_is_kept() {
    let db = db().await;
    let now = async || sqlx::query_as::<_, (Option<String>, Option<String>)>("SELECT pr_url, reviewed_at FROM tasks WHERE id = 't1'").fetch_one(&db).await.unwrap();
    for said in [json!({"committed": true, "link": null, "made": false}), json!({"link": "https://git.example.com/compare/x", "made": false}), json!({"link": "javascript:x", "made": true})] {
        shipped(&db, "t1", &said).await.unwrap();
        assert_eq!(now().await, (None, None), "{said}");
    }
    shipped(&db, "t1", &json!({"link": "https://git.example.com/a/b/pulls/7", "made": true})).await.unwrap();
    let (link, seen) = now().await;
    assert_eq!(link.as_deref(), Some("https://git.example.com/a/b/pulls/7"));
    assert!(seen.is_some());
}

#[tokio::test]
async fn a_comment_of_a_stopped_run_can_be_sent_again() {
    let db = db().await;
    assert!(!unfinished(&db, "t1", false).await.unwrap());
    add(&db, "k1", "a.rs", "new", 1, "Check the range").await;
    turn(&db, "t1", "open", "sent").await.unwrap();
    assert!(!unfinished(&db, "t1", true).await.unwrap(), "the worker is still at it");
    assert!(unfinished(&db, "t1", false).await.unwrap());
    assert!(with_comments(&db, "t1", "Goal".into()).await.contains("Check the range"));
    run_ended(&db, "t1", true).await;
    assert!(!unfinished(&db, "t1", false).await.unwrap());
}

#[tokio::test]
async fn the_reviewers_newest_round_shows_and_an_older_run_has_sentences_only() {
    let db = db().await;
    assert_eq!(review_of(&db, "t1", "u1").await.unwrap(), Value::Null);
    let run = async |id: &str, at: &str, rounds: Value| {
        sqlx::query("INSERT INTO runs (id, task_id, user_id, chat_id, machine_id, folder, started_at, status, rounds) VALUES (?, 't1', 'u1', 'c1', 'm1', '/w/app', ?, 'done', ?)")
            .bind(id).bind(at).bind(rounds.to_string()).execute(&db).await.unwrap();
    };
    run("r1", "2026-01", json!([{"round": 1, "ok": false, "findings": ["Old words"]}])).await;
    assert_eq!(review_of(&db, "t1", "u1").await.unwrap(), json!({"round": 1, "ok": false, "notes": [{"text": "Old words"}]}));
    let note = json!({"text": "Name it", "file": "a.rs", "quote": "let x = 1;"});
    run("r2", "2026-02", json!([{"round": 1, "ok": false, "findings": ["x"], "notes": [{"text": "x"}]}, {"round": 2, "ok": false, "findings": ["y"], "notes": [note]}])).await;
    assert_eq!(review_of(&db, "t1", "u1").await.unwrap(), json!({"round": 2, "ok": false, "notes": [note]}));
    assert_eq!(review_of(&db, "t1", "u2").await.unwrap(), Value::Null, "only the owner");
    run("r3", "2026-03", json!([])).await;
    assert_eq!(review_of(&db, "t1", "u1").await.unwrap(), Value::Null, "a new run starts clean");
}
