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
    // Tasks running for the user (their chat is the task's own, not listed above).
    let tasks: Vec<(String, String, String, Option<String>, String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT t.id, t.title, t.step, t.chat_id, p.name,
                (SELECT r.started_at FROM runs r WHERE r.task_id = t.id AND r.status = 'running' ORDER BY r.started_at DESC LIMIT 1),
                (SELECT m.name FROM runs r JOIN machines m ON m.id = r.machine_id WHERE r.task_id = t.id AND r.status = 'running' ORDER BY r.started_at DESC LIMIT 1)
         FROM tasks t JOIN projects p ON p.id = t.project_id WHERE t.user_id = ? AND t.state = 'running'",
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
}
