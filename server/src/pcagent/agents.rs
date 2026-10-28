//! AGENTS-01: what is working now, for the Agents tab: the answers running in the user's chats and the tasks
//! running for them, each with what it is doing at this moment. Stop is the same as everywhere:
//! POST /chats/{id}/stop and POST /tasks/{id}/stop.

use super::*;

/// What the card says: "stopping" after Stop, "approval" while a step waits for the user, else "working".
pub fn state_of(stopped: bool, step_state: Option<&str>) -> &'static str {
    if stopped {
        "stopping"
    } else if step_state == Some("pending") {
        "approval"
    } else {
        "working"
    }
}

/// The step the chat is on now: its newest card that is not finished (summary and state).
async fn current_step(s: &AppState, chat_id: &str) -> Option<(String, String)> {
    sqlx::query_as("SELECT summary, state FROM pc_actions WHERE chat_id = ? AND state IN ('pending', 'granting', 'running') ORDER BY created_at DESC LIMIT 1")
        .bind(chat_id)
        .fetch_optional(&s.db)
        .await
        .ok()
        .flatten()
}

/// GET /agents: the user's running agents, oldest first.
pub async fn list(State(s): State<AppState>, Extension(u): Extension<User>) -> ApiResult<Json<Vec<Value>>> {
    let mut out: Vec<(String, Value)> = Vec::new();
    for (chat_id, a) in active_for(&u.id) {
        let row: Option<(String, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT c.title, (SELECT name FROM projects p WHERE p.id = c.project_id), (SELECT name FROM machines m WHERE m.id = c.machine_id) FROM chats c WHERE c.id = ?",
        )
        .bind(&chat_id)
        .fetch_optional(&s.db)
        .await?;
        let Some((title, project, machine)) = row else { continue };
        let step = current_step(&s, &chat_id).await;
        out.push((a.since.clone(), json!({
            "kind": "chat", "id": chat_id, "chatId": chat_id, "title": title, "project": project, "machine": machine,
            "since": a.since, "queued": a.waiting,
            "state": state_of(chat_stopped(&chat_id), step.as_ref().map(|x| x.1.as_str())),
            "step": step.map(|x| x.0),
        })));
    }
    // Tasks running for the user (their chat is the task's own, not listed above). Only a task with a run going is an
    // agent: one that is merely marked "running" (imported from the tracker) has nothing to stop.
    let tasks: Vec<(String, String, String, Option<String>, String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT t.id, t.title, t.step, t.chat_id, p.name,
                (SELECT r.started_at FROM runs r WHERE r.task_id = t.id AND r.status = 'running' ORDER BY r.started_at DESC LIMIT 1),
                (SELECT m.name FROM runs r JOIN machines m ON m.id = r.machine_id WHERE r.task_id = t.id AND r.status = 'running' ORDER BY r.started_at DESC LIMIT 1)
         FROM tasks t JOIN projects p ON p.id = t.project_id
         WHERE t.user_id = ? AND t.state = 'running' AND EXISTS (SELECT 1 FROM runs r WHERE r.task_id = t.id AND r.status = 'running')",
    )
    .bind(&u.id)
    .fetch_all(&s.db)
    .await?;
    for (id, title, step, chat_id, project, since, machine) in tasks {
        let now = match &chat_id {
            Some(c) => current_step(&s, c).await,
            None => None,
        };
        let since = since.unwrap_or_default();
        out.push((since.clone(), json!({
            "kind": "task", "id": id, "chatId": chat_id, "title": title, "project": project, "machine": machine,
            "since": since, "queued": false,
            "state": state_of(crate::taskrun::is_stopped(&id), now.as_ref().map(|x| x.1.as_str())),
            "step": now.map(|x| x.0).or(Some(step).filter(|t| !t.is_empty())),
        })));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(Json(out.into_iter().map(|x| x.1).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_says_stopping_then_approval_then_working() {
        assert_eq!(state_of(true, Some("pending")), "stopping");
        assert_eq!(state_of(false, Some("pending")), "approval");
        assert_eq!(state_of(false, Some("running")), "working");
        assert_eq!(state_of(false, None), "working");
    }

    async fn state() -> AppState {
        let opts = sqlx::sqlite::SqliteConnectOptions::new().in_memory(true).foreign_keys(true);
        let db = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(opts).await.unwrap();
        sqlx::migrate!().run(&db).await.unwrap();
        for q in [
            "INSERT INTO users (id, name, password_hash, created_at) VALUES ('u1','kees','x','2026')",
            "INSERT INTO projects (id, name, updated_at, user_id) VALUES ('p1','Shop','2026','u1')",
            // Imported from the tracker as "running": no run, no chat.
            "INSERT INTO tasks (id, project_id, title, state, position, updated_at, user_id) VALUES ('ghost','p1','Imported','running',1,'2026','u1')",
            // A real one: a run is going.
            "INSERT INTO tasks (id, project_id, title, state, position, updated_at, user_id) VALUES ('live','p1','Working','running',2,'2026','u1')",
            "INSERT INTO chats (id, project_id, title, updated_at, user_id) VALUES ('c1','p1','Thread','2026','u1')",
            "INSERT INTO machines (id, user_id, name, token_hash, created_at) VALUES ('m1','u1','pc','h','2026')",
            "INSERT INTO runs (id, task_id, user_id, chat_id, machine_id, folder, started_at, status) VALUES ('r1','live','u1','c1','m1','/srv','2026-10-24T10:00:00Z','running')",
        ] {
            sqlx::query(q).execute(&db).await.unwrap();
        }
        AppState::for_tests(toml::from_str("").unwrap(), db)
    }

    fn user() -> Extension<User> {
        Extension(User { id: "u1".into(), name: "kees".into() })
    }

    #[tokio::test]
    async fn a_task_that_is_only_marked_running_is_not_an_agent_and_stop_ends_it_at_once() {
        let s = state().await;
        let Json(list) = list(State(s.clone()), user()).await.unwrap();
        let ids: Vec<&str> = list.iter().map(|a| a["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["live"], "only the task with a run going is listed");
        // Stop on the imported one has nothing to wait for: it leaves "running" now and no stop flag stays behind.
        let code = crate::taskrun::stop(State(s.clone()), user(), Path("ghost".into())).await.unwrap();
        assert_eq!(code, StatusCode::ACCEPTED);
        let (state, step): (String, String) = sqlx::query_as("SELECT state, step FROM tasks WHERE id = 'ghost'").fetch_one(&s.db).await.unwrap();
        assert_eq!((state.as_str(), step.as_str()), ("needs_input", "stopped by you"));
        assert!(!crate::taskrun::is_stopped("ghost"), "nothing would ever clear the flag");
        // A second Stop says it is not running.
        assert!(crate::taskrun::stop(State(s.clone()), user(), Path("ghost".into())).await.is_err());
        // The task with a run keeps the old way: a flag the run reads.
        crate::taskrun::stop(State(s.clone()), user(), Path("live".into())).await.unwrap();
        assert!(crate::taskrun::is_stopped("live"));
    }
}
