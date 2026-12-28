//! W2: a task runs by itself on a computer, in a folder: the orchestrator plans,
//! the worker does each step with the computer's tools (steps under a standing
//! grant run without asking, others wait for an approval card), the check
//! command runs, and a reviewer reads the result. Up to 3 reviews (2 at Low effort) with a repair between them, then the
//! task needs the user. Everything shows in the task's own chat.
//! (Claude rewrote the loop after two failed model drafts; parse.rs is the model's.)
pub mod copy;
pub mod gitguard;
pub mod ladder;
pub mod notes;
pub mod parse;
pub mod protect;
pub mod restart;
pub mod tests_ran;

use axum::{Extension, Json, extract::{Path, State}, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{AppState, api::{self, RoleAssignment}, auth::User, error::{ApiError, ApiResult}, events::Event, llm, pcagent, scheduler::{Verdict, check_verdict}, util};

/// Tasks the user stopped: the run ends at the next step, and the running step is stopped.
static STOPPED: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<String>>> = std::sync::LazyLock::new(Default::default);

/// Tasks the user paused from the project thread: the run waits before its next step.
static PAUSED: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<String>>> = std::sync::LazyLock::new(Default::default);

/// OVR-01: context the Overseer (or the user) added to a running task; the run reads it before its next step.
static NOTES: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, Vec<String>>>> = std::sync::LazyLock::new(Default::default);

/// Adds context to a running task (OVR-01); it is given to the worker before the next step.
pub fn interject(task_id: &str, text: &str) {
    NOTES.lock().unwrap().entry(task_id.to_string()).or_default().push(text.to_string());
}

/// The context added since the last step, oldest first (empties the list).
pub fn take_notes(task_id: &str) -> Vec<String> {
    NOTES.lock().unwrap().remove(task_id).unwrap_or_default()
}

/// A step instruction with the context added since the last step (OVR-01).
pub(crate) fn with_notes(instruction: String, notes: &[String]) -> String {
    if notes.is_empty() {
        return instruction;
    }
    let list = notes.iter().map(|n| format!("- {n}")).collect::<Vec<_>>().join("\n");
    format!("{instruction}\n\nContext added while this task runs (use it where it applies):\n{list}")
}

pub fn is_stopped(task_id: &str) -> bool {
    STOPPED.lock().unwrap().contains(task_id)
}

pub fn pause(task_id: &str) {
    PAUSED.lock().unwrap().insert(task_id.to_string());
}

/// Lets a paused task go on; false when it wasn't paused.
pub fn resume(task_id: &str) -> bool {
    PAUSED.lock().unwrap().remove(task_id)
}

pub fn is_paused(task_id: &str) -> bool {
    PAUSED.lock().unwrap().contains(task_id)
}

/// True when a run of the task is going (its row says so; the server's restart marks the rows of a lost run).
async fn run_is_going(s: &AppState, task_id: &str) -> sqlx::Result<bool> {
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM runs WHERE task_id = ? AND status = 'running'").bind(task_id).fetch_one(&s.db).await?;
    Ok(n > 0)
}

/// POST /tasks/{id}/stop
pub async fn stop(State(s): State<AppState>, Extension(u): Extension<User>, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let row: Option<(String, Option<String>)> = sqlx::query_as("SELECT state, chat_id FROM tasks WHERE id = ? AND user_id = ?")
        .bind(&id)
        .bind(&u.id)
        .fetch_optional(&s.db)
        .await?;
    let Some((state, chat_id)) = row else { return Err(ApiError::NotFound) };
    if state != "running" {
        return Err(ApiError::BadRequest("This task isn't running.".into()));
    }
    // A task marked running with no run going (imported from the tracker, or a run lost some other way) has nothing that
    // would ever read the stop flag: it is ended here, at once, instead of staying "stopping" for ever.
    if !run_is_going(&s, &id).await? {
        sqlx::query("UPDATE tasks SET state = 'needs_input', step = 'stopped by you', updated_at = ? WHERE id = ? AND state = 'running'")
            .bind(util::now())
            .bind(&id)
            .execute(&s.db)
            .await?;
        s.bus.send(&u.id, Event::Changed { what: "tasks", machine_id: None });
        return Ok(StatusCode::ACCEPTED);
    }
    STOPPED.lock().unwrap().insert(id.clone());
    if let Some(chat) = chat_id {
        let running: Vec<(String,)> = sqlx::query_as("SELECT id FROM pc_actions WHERE chat_id = ? AND state = 'running'")
            .bind(&chat)
            .fetch_all(&s.db)
            .await?;
        for (action,) in running {
            let _ = pcagent::stop_action(&s, &u.id, &action).await;
        }
    }
    Ok(StatusCode::ACCEPTED)
}

/// Ends a stopped run: true when the user stopped it (and it has been finished).
async fn stopped_here(s: &AppState, r: &Run) -> bool {
    if !STOPPED.lock().unwrap().remove(&r.task_id) {
        return false;
    }
    note(s, r, "Stopped by you.").await;
    finish_with(s, r, "needs_input", "stopped by you", false).await;
    true
}

/// Waits while the user has the task paused. True when the run must end (stopped while paused).
async fn held_or_stopped(s: &AppState, r: &Run) -> bool {
    if stopped_here(s, r).await {
        return true;
    }
    if !is_paused(&r.task_id) {
        return false;
    }
    progress_step(s, r, "paused by you").await;
    while is_paused(&r.task_id) {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        if stopped_here(s, r).await {
            return true;
        }
    }
    false
}

/// Where the user lifts the block on tests.
const ALLOW_TESTS: &str = "To allow it, start the task again with \"This task may change tests\" on.";

/// How far a task is once its review passed but it still needs the user (core/route.ts shows the review as done from here).
const REVIEWED: f64 = 0.95;

/// The task's own chat, also when its title changed. Without one: a chat with its title that no other task has, so two
/// tasks with the same title never talk in one chat.
async fn own_chat(db: &sqlx::SqlitePool, user_id: &str, project_id: &str, task_id: &str, title: &str) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT c.id FROM chats c JOIN tasks t ON t.id = ? WHERE c.user_id = ? AND (c.id = t.chat_id OR (t.chat_id IS NULL AND c.project_id = ? AND c.title = ?
         AND NOT EXISTS (SELECT 1 FROM tasks o WHERE o.chat_id = c.id))) LIMIT 1",
    )
    .bind(task_id)
    .bind(user_id)
    .bind(project_id)
    .bind(title)
    .fetch_optional(db)
    .await
}

/// Shows a step text on the task without changing its progress.
async fn progress_step(s: &AppState, r: &Run, step: &str) {
    let _ = sqlx::query("UPDATE tasks SET step = ?, updated_at = ? WHERE id = ?")
        .bind(step)
        .bind(util::now())
        .bind(&r.task_id)
        .execute(&s.db)
        .await;
    s.bus.send(&r.user_id, Event::Changed { what: "tasks", machine_id: None });
}

#[derive(Deserialize, Debug, PartialEq)]
pub struct StartBody {
    pub machine_id: String,
    pub folder: String,
    #[serde(default)]
    pub check: String,
    #[serde(default)]
    pub protected: Vec<String>,
    #[serde(default)]
    pub tests_may_change: bool,
    /// SHIELD-01: on, unless the user turned it off for this start.
    #[serde(default = "shield_on")]
    pub shield: bool,
    /// The reviewer reads this task's changes without a card. Only when the user ticked it.
    #[serde(default)]
    pub review_unasked: bool,
    /// EF-01: the level to run at; None keeps the task's own.
    #[serde(default)]
    pub effort: Option<String>,
}

pub(crate) fn shield_on() -> bool {
    true
}

struct Run {
    user_id: String,
    task_id: String,
    title: String,
    description: String,
    chat_id: String,
    machine_id: String,
    machine_name: String,
    folder: String,
    check: Option<String>,
    orchestrator: RoleAssignment,
    worker: RoleAssignment,
    reviewer: RoleAssignment,
    run_id: String,
    /// EF-01: tool rounds per step, fix rounds and the provider mapping follow it.
    effort: crate::effort::Effort,
    /// The level Auto picked after the plan (Auto until then, which calls run as Medium).
    picked: crate::effort::Effort,
    protected: Vec<String>,
    tests_may_change: bool,
    shield: bool,
    review_unasked: bool,
    /// DOGFOOD: test files the description asks to change (protect::named_in).
    tests_allowed: Vec<String>,
    /// KG-03: the limits of a run the scheduler started (None: a run started by hand).
    budget: Option<crate::scheduler::Budget>,
    /// KG-04: the fix rounds the current ladder rung may use (None: the effort level's).
    rung_rounds: Option<i64>,
    /// TREE-01: the branch of the task's own copy; `folder` is then the copy. None: the user's folder itself.
    branch: Option<String>,
}

impl Run {
    /// From here on the run works in the copy, also where the task or its check names the user's folder.
    fn enter(&mut self, c: copy::Copy) {
        self.check = self.check.as_ref().map(|x| copy::moved(x, &self.folder, &c.folder));
        self.description = copy::moved(&self.description, &self.folder, &c.folder);
        self.folder = c.folder;
        self.branch = Some(c.branch);
    }

    /// The level one role's calls use: the task's, else the role's default, else Auto's pick.
    fn effort_for(&self, role: &RoleAssignment) -> crate::effort::Effort {
        crate::effort::Effort::for_role(self.effort, &role.effort, self.picked)
    }
}

async fn role(s: &AppState, user_id: &str, name: &str) -> ApiResult<Option<RoleAssignment>> {
    api::user_role(s, user_id, name).await
}

/// Starts a task on a computer, in a folder.
pub async fn start(
    State(s): State<AppState>,
    Extension(u): Extension<User>,
    Path(id): Path<String>,
    Json(b): Json<StartBody>,
) -> ApiResult<StatusCode> {
    start_task(&s, &u.id, &id, b, false).await?;
    Ok(StatusCode::ACCEPTED)
}

/// Starts a task on a computer; `scheduled` (KG-03) puts it under its time and token budget.
pub async fn start_task(s: &AppState, user_id: &str, id: &str, b: StartBody, scheduled: bool) -> ApiResult<()> {
    let (s, id) = (s.clone(), id.to_string());
    let u = User { id: user_id.to_string(), name: String::new() };
    let task: Option<(String, String, String, String, String)> =
        sqlx::query_as("SELECT title, description, project_id, state, effort FROM tasks WHERE id = ? AND user_id = ?")
            .bind(&id)
            .bind(&u.id)
            .fetch_optional(&s.db)
            .await?;
    let Some((title, description, project_id, state, task_effort)) = task else { return Err(ApiError::NotFound) };
    if state == "running" {
        return Err(ApiError::BadRequest("This task is already running.".into()));
    }
    let description = crate::changes::with_comments(&s.db, &id, description).await;
    if description.trim().is_empty() {
        return Err(ApiError::BadRequest("Write what the task should do first (goal, steps, done when).".into()));
    }
    let machine: Option<(String,)> = sqlx::query_as("SELECT name FROM machines WHERE id = ? AND user_id = ?")
        .bind(&b.machine_id)
        .bind(&u.id)
        .fetch_optional(&s.db)
        .await?;
    let Some((machine_name,)) = machine else { return Err(ApiError::NotFound) };
    let folder = copy::users_folder(b.folder.trim()).trim_end_matches(['/', '\\']).to_string();
    if !machine_stats::paths::folder_ok(&folder) {
        return Err(ApiError::BadRequest("Use an absolute folder.".into()));
    }
    let Some(orchestrator) = role(&s, &u.id, "orchestrator").await? else {
        return Err(ApiError::BadRequest("Set the orchestrator model first.".into()));
    };
    let worker = role(&s, &u.id, "worker").await?.unwrap_or_else(|| orchestrator.clone());
    let reviewer = role(&s, &u.id, "reviewer").await?.unwrap_or_else(|| orchestrator.clone());

    let chat_title = format!("Task: {title}");
    let chat_id = match own_chat(&s.db, &u.id, &project_id, &id, &chat_title).await? {
        Some(c) => c,
        None => {
            let c = util::new_id();
            sqlx::query("INSERT INTO chats (id, project_id, title, updated_at, user_id) VALUES (?, ?, ?, ?, ?)")
                .bind(&c)
                .bind(&project_id)
                .bind(&chat_title)
                .bind(util::now())
                .bind(&u.id)
                .execute(&s.db)
                .await?;
            c
        }
    };
    let effort = b.effort.as_deref().and_then(crate::effort::Effort::parse).unwrap_or_else(|| crate::effort::Effort::parse(&task_effort).unwrap_or_default());
    let check = Some(b.check.trim().to_string()).filter(|c| !c.is_empty());
    sqlx::query(
        "UPDATE tasks SET machine_id = ?, folder = ?, check_cmd = ?, chat_id = ?, state = 'running', progress = 0, effort = ?, reviewed_at = NULL, tests = NULL,
         step = 'planning', updated_at = ? WHERE id = ? AND user_id = ?",
    )
    .bind(&b.machine_id)
    .bind(&folder)
    .bind(&check)
    .bind(&chat_id)
    .bind(effort.as_str())
    .bind(util::now())
    .bind(&id)
    .bind(&u.id)
    .execute(&s.db)
    .await?;
    // The message box of this chat shows the computer the task works on, and an answer there uses that one.
    sqlx::query("UPDATE chats SET machine_id = ? WHERE id = ?").bind(&b.machine_id).bind(&chat_id).execute(&s.db).await?;
    let run_id = util::new_id();
    sqlx::query(
        "INSERT INTO runs (id, task_id, user_id, chat_id, machine_id, folder, check_cmd, started_at, effort) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&run_id)
    .bind(&id)
    .bind(&u.id)
    .bind(&chat_id)
    .bind(&b.machine_id)
    .bind(&folder)
    .bind(&check)
    .bind(util::now())
    .bind(effort.as_str())
    .execute(&s.db)
    .await?;
    // Only now: the Agents list counts a task by its run, so a client that refetches on these events finds it.
    s.bus.send(&u.id, Event::Changed { what: "tasks", machine_id: None });
    s.bus.send(&u.id, Event::Changed { what: "chats", machine_id: None });
    let mut protected = b.protected.clone();
    if let Some(cmd) = &check {
        protected.extend(protect::check_files(cmd));
    }
    let budget = if scheduled { Some(crate::scheduler::budget_of(&s, &id).await) } else { None };
    let tests_allowed = protect::named_in(&description, &protected);
    let r = Run {
        user_id: u.id.clone(), task_id: id, title, description, chat_id, machine_id: b.machine_id,
        machine_name, folder, check, orchestrator, worker, reviewer, run_id, effort, picked: crate::effort::Effort::Auto,
        tests_allowed,
        protected,
        tests_may_change: b.tests_may_change,
        shield: b.shield,
        review_unasked: b.review_unasked,
        budget,
        rung_rounds: None,
        branch: None,
    };
    let _ = sqlx::query(
        "UPDATE runs SET protected = ?, tests_may_change = ?, shield = ?, review_unasked = ?, effort = ? WHERE id = ?",
    )
    .bind(serde_json::to_string(&r.protected).unwrap_or_default())
    .bind(r.tests_may_change)
    .bind(r.shield)
    .bind(r.review_unasked)
    .bind(r.effort.as_str())
    .bind(&r.run_id)
    .execute(&s.db)
    .await;
    tokio::spawn(run(s.clone(), r));
    Ok(())
}

async fn note(s: &AppState, r: &Run, text: &str) {
    match api::insert_message(s, &r.chat_id, "orchestrator", text).await {
        Ok(message) => s.bus.send(&r.user_id, Event::Message { message }),
        Err(e) => tracing::warn!("task note: {e}"),
    }
}

async fn progress(s: &AppState, r: &Run, progress: f64, step: &str) {
    let _ = sqlx::query("UPDATE tasks SET progress = ?, step = ?, updated_at = ? WHERE id = ?")
        .bind(progress)
        .bind(step)
        .bind(util::now())
        .bind(&r.task_id)
        .execute(&s.db)
        .await;
    s.bus.send(&r.user_id, Event::Changed { what: "tasks", machine_id: None });
}

async fn finish(s: &AppState, r: &Run, state: &str, step: &str) {
    finish_with(s, r, state, step, true).await;
}

/// Ends a run. `replan` is false only when the user pressed Stop, so no re-plan proposal is made for it.
async fn finish_with(s: &AppState, r: &Run, state: &str, step: &str, replan: bool) {
    let _ = sqlx::query(
        "UPDATE tasks SET state = ?, step = ?, progress = CASE WHEN ? = 'done' THEN 1.0 ELSE progress END,
         updated_at = ? WHERE id = ?",
    )
    .bind(state)
    .bind(step)
    .bind(state)
    .bind(util::now())
    .bind(&r.task_id)
    .execute(&s.db)
    .await;
    let _ = sqlx::query("UPDATE runs SET status = ?, step = ?, ended_at = ? WHERE id = ?")
        .bind(state)
        .bind(step)
        .bind(util::now())
        .bind(&r.run_id)
        .execute(&s.db)
        .await;
    s.bus.send(&r.user_id, Event::Changed { what: "tasks", machine_id: None });
    if state == "done" {
        crate::changes::run_ended(&s.db, &r.task_id, take_notes(&r.task_id).is_empty()).await;
        let _ = crate::capmatrix::record(&s.db, &r.worker.provider_id, &r.worker.model_id, crate::capmatrix::task_type(&r.title, &r.description), true).await;
        crate::statesum::refresh_for_task(s.db.clone(), r.task_id.clone(), r.user_id.clone());
    }
    if state != "done" && replan {
        crate::planner_web::spawn_replan(s.clone(), r.user_id.clone(), r.task_id.clone(), step.to_string());
    }
    let text = match state {
        "done" => {
            let tests: Option<String> = sqlx::query_scalar("SELECT tests FROM tasks WHERE id = ?").bind(&r.task_id).fetch_optional(&s.db).await.ok().flatten().flatten();
            format!("Done: **{}** ({step}).{}{} [Open the task](#task={})", r.title, tests_ran::words(tests.as_deref()), where_it_is(r), r.task_id)
        }
        _ => format!("**{}** needs you: {step}. [Open the task](#task={})", r.title, r.task_id),
    };
    // Post first, so the notification can open the thread at this message.
    let posted = crate::thread::post_run(s, &r.run_id, &text).await;
    let hash = posted.map(|m| format!("chat={}&msg={}", m.chat_id, m.id)).unwrap_or_else(|| format!("task={}", r.task_id));
    crate::notify::task_changed_at(s.db.clone(), r.user_id.clone(), r.task_id.clone(), r.title.clone(), "running".into(), state.into(), hash);
}

/// The first answer with steps in it. A small model sometimes gets stuck on one word or date; asked again it mostly
/// answers well, so an answer without steps gets one more try.
async fn first_plan<F: Future<Output = Result<String, String>>>(ask: impl Fn() -> F) -> Result<Vec<parse::PlanStep>, String> {
    let steps = parse::plan(&ask().await?);
    if steps.is_empty() { Ok(parse::plan(&ask().await?)) } else { Ok(steps) }
}

/// One answer from a model, without tools (plans and reviews), recorded with the run.
/// What to do in a task after another model was chosen.
pub(crate) const START_AGAIN: &str = "start the task again; what is done so far is kept";

async fn ask_model(s: &AppState, r: &Run, role: &RoleAssignment, reason: &str, system: &str, user: &str) -> Result<String, String> {
    let Some(p) = s.provider(&role.provider_id) else {
        return Err(format!("The provider {} is not configured.", role.provider_id));
    };
    let (p, model_id) = crate::effort::apply(&p, &role.model_id, r.effort_for(role));
    let messages = [json!({ "role": "system", "content": system }), json!({ "role": "user", "content": user })];
    let started = std::time::Instant::now();
    let answer = llm::chat_with_tools_full(&s.http, &p, &model_id, &messages, &json!([])).await;
    let (msg, usage, err) = match answer {
        Ok((m, u)) => (m, u, None),
        Err(e) => {
            let mut text = format!("{e:#}");
            // CTX-02: a server that refused the prompt as too long names its limit: keep it for this model.
            let chars: usize = messages.iter().map(|m| m.to_string().chars().count()).sum();
            if let Some(note) = crate::context_windows::learn(s, &p.id, &model_id, &text, chars).await {
                text = format!("{text}\n\n{note}");
            }
            (Value::Null, Value::Null, Some(text))
        }
    };
    api::log_call(s, &r.user_id, &r.chat_id, Some(&r.run_id), &role.role, role, reason, &json!({ "messages": messages }), &msg, &usage,
        started.elapsed().as_millis(), err.as_deref(), r.effort_for(role)).await;
    if let Some(e) = err {
        return Err(llm::for_people(&p.name, &role.role, &e, START_AGAIN));
    }
    Ok(msg["content"].as_str().unwrap_or("").to_string())
}

/// After a review with findings: the reviewer turns them into lessons for the cards the steps
/// used, and each is proposed in the project thread (the user accepts, edits or dismisses it).
async fn propose_lessons(s: &AppState, r: &Run, findings: &[String], cards: &[String]) {
    if findings.is_empty() || cards.is_empty() {
        return;
    }
    let project: Option<(String,)> = sqlx::query_as("SELECT project_id FROM tasks WHERE id = ?")
        .bind(&r.task_id)
        .fetch_optional(&s.db)
        .await
        .unwrap_or(None);
    let Some((project_id,)) = project else { return };
    let system = format!(
        "You turn review findings into lessons for a future worker model. Answer only with a JSON array of at most 3 \
         objects {{\"card\": \"...\", \"lesson\": \"...\", \"finding\": \"...\", \"layer\": \"...\"}}. card is one of: {}. \
         lesson is one short imperative rule that would have prevented the finding, general enough for other tasks; \
         finding is the finding it comes from; layer is \"general\" when the lesson holds for any project and names no host, \
         address, path, person or tool of this setup, else \"private\". Leave out findings that only concern this one task.",
        cards.join(", ")
    );
    let user = format!("Task: {}\n\nFindings:\n{}", r.title, findings.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n"));
    let Ok(answer) = ask_model(s, r, &r.reviewer, "Draft lessons from the findings.", &system, &user).await else { return };
    let Some(serde_json::Value::Array(items)) = parse::json_in(&answer) else { return };
    for item in items.iter().take(3) {
        let field = |k: &str| item.get(k).and_then(serde_json::Value::as_str).unwrap_or("").trim().to_string();
        let card = field("card");
        if !cards.contains(&card) {
            continue;
        }
        crate::lessons::propose(s, &r.user_id, &project_id, &r.run_id, &r.task_id, &card, &field("lesson"), &field("finding"), &field("layer"), &r.reviewer.model_id).await;
    }
}

fn worker_prompt(r: &Run) -> String {
    let copy = if r.branch.is_some() {
        " This folder is the task's own copy of the project (a git worktree on its own branch): what git ignores, such as \
         installed packages and build output, may be missing; install or build it here when a step needs it. Never switch branches."
    } else {
        ""
    };
    format!(
        "You are Kreative Kompanion's worker on {}. Work only inside {}. Use the tools; steps outside your \
         grants wait for the user's approval. Make the smallest change that does the step, look before you \
         change, and never create files the task doesn't need. To find your way, ask repo_map, repo_symbols and \
         repo_decisions before reading files. When the step is done, answer with one short \
         line saying what you did.{copy}",
        r.machine_name, r.folder
    )
}

fn agent(s: &AppState, r: &Run, max_steps: usize) -> pcagent::Agent {
    pcagent::Agent {
        s: s.clone(),
        user_id: r.user_id.clone(),
        chat_id: r.chat_id.clone(),
        machine_id: r.machine_id.clone(),
        role: r.worker.clone(),
        auto: true,
        max_steps,
        effort: r.effort_for(&r.worker),
        folder: Some(r.folder.clone()),
        task_id: Some(r.task_id.clone()),
        run_id: Some(r.run_id.clone()),
        protect: if r.tests_may_change { None } else { Some(r.protected.clone()) },
        tests_allowed: r.tests_allowed.clone(),
    }
}

/// Runs the worker on one instruction: Ok(its last line) or Err(why it stopped).
async fn work(s: &AppState, r: &Run, max_steps: usize, instruction: String) -> Result<String, String> {
    work_with(s, r, max_steps, instruction, "").await
}

/// Like work(), with the skill cards of this step after the worker's own prompt.
async fn work_with(
    s: &AppState,
    r: &Run,
    max_steps: usize,
    instruction: String,
    skills: &str,
) -> Result<String, String> {
    let system = if skills.is_empty() {
        worker_prompt(r)
    } else {
        format!("{}\n\nFollow these rules:\n\n{skills}", worker_prompt(r))
    };
    agent(s, r, max_steps)
        .run(vec![json!({ "role": "system", "content": system }), json!({ "role": "user", "content": instruction })])
        .await
}

/// The worker's instruction for one step: only that step, stopping once its "done when" holds.
fn step_instruction(task: &str, i: usize, n: usize, step: &parse::PlanStep, plan_list: &str) -> String {
    let task = cut(task, 3000);
    let done = if step.done_when.is_empty() { String::new() } else { format!("\nDone when: {}", step.done_when) };
    format!(
        "The task, for context:\n{}\n\nStep {} of {n}: {}{done}\n\nThe whole plan, for context only:\n{plan_list}\n\nDo only step {}; the other steps are done \
         separately. Stop as soon as it is done: don't run the tests or re-check it again. If it is already done, say so \
         and change nothing.",
        task,
        i + 1,
        step.what,
        i + 1
    )
}

fn cut(text: &str, max: usize) -> String {
    util::cut_marked(text, max)
}

/// The protected files (tests, the check's own files) the steps in this chat edited or wrote since `since`.
/// Shell steps count by the files their command writes (RUN-01); files the task asks to change don't count.
/// An error means nobody looked, so it must never count as "nothing was changed".
pub(crate) async fn protected_changed(db: &sqlx::SqlitePool, chat_id: &str, since: &str, protected: &[String], allowed: &[String]) -> sqlx::Result<Vec<String>> {
    let rows: Vec<(Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT json_extract(tool, '$.tool'), json_extract(tool, '$.path'), json_extract(tool, '$.command') FROM pc_actions
         WHERE chat_id = ? AND created_at >= ? AND state = 'done' AND json_extract(tool, '$.tool') IN ('edit_file', 'write_file', 'shell')",
    )
    .bind(chat_id)
    .bind(since)
    .fetch_all(db)
    .await?;
    let mut out: Vec<String> = Vec::new();
    for (tool, path, command) in rows {
        let paths = if tool.as_deref() == Some("shell") { protect::shell_writes(command.as_deref().unwrap_or("")) } else { path.into_iter().collect() };
        for p in paths {
            if protect::guarded(&p, protected, allowed) && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    Ok(out)
}

/// The file changes the steps of this run made, from the edit/write results themselves
/// (the reviewer once said "no changes" because git diff ran in another folder).
async fn edits_since(s: &AppState, r: &Run, since: &str) -> String {
    let rows: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT tool, result FROM pc_actions WHERE chat_id = ? AND created_at >= ? AND state = 'done'
         AND json_extract(tool, '$.tool') IN ('edit_file', 'write_file') ORDER BY created_at",
    )
    .bind(&r.chat_id)
    .bind(since)
    .fetch_all(&s.db)
    .await
    .unwrap_or_default();
    if rows.is_empty() {
        return "(no file was edited or written)".into();
    }
    rows.into_iter()
        .map(|(tool, result)| {
            let t: serde_json::Value = serde_json::from_str(&tool).unwrap_or_default();
            format!("{} {}:\n{}", t["tool"].as_str().unwrap_or(""), t["path"].as_str().unwrap_or(""), result.unwrap_or_default())
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// KG-03: ends a scheduled run that has used up its time or token budget. True when it ended.
async fn out_of_budget(s: &AppState, r: &Run, began: std::time::Instant) -> bool {
    let Some(b) = &r.budget else { return false };
    let minutes = (began.elapsed().as_secs() / 60) as i64;
    let Some(why) = crate::scheduler::exceeded(b, minutes, crate::scheduler::tokens_used(s, &r.run_id).await) else { return false };
    note(s, r, &format!("Stopping: {why}.")).await;
    finish(s, r, "needs_input", &why).await;
    true
}

/// TESTS-01: what the tests say about the files as they are now. When the task changed test files and none ran since the last
/// change, the worker runs exactly those, with the usual rights and cards.
async fn tests_now(s: &AppState, r: &Run) -> tests_ran::Tests {
    let steps = tests_ran::steps_of(s, r).await;
    let own = tests_ran::own_tests(&steps);
    let mut now = tests_ran::since_last_change(&steps);
    if now == tests_ran::Tests::NoneRan && !own.is_empty() {
        progress(s, r, 0.82, "running its tests").await;
        let _ = work(s, r, 4, tests_ran::ask(&r.folder, &own)).await;
        now = tests_ran::since_last_change(&tests_ran::steps_of(s, r).await);
    }
    tests_ran::keep(s, r, now.kept()).await;
    now
}

/// KG-03: a task is done only when its check command exits 0. Kompanion runs it itself, once a round, after the last step
/// that could change a file: one card for the user, and no model between the exit code and the answer.
async fn run_check(s: &AppState, r: &Run) -> Option<Verdict> {
    let cmd = r.check.as_ref()?;
    Some(match pcagent::check(s, &r.user_id, &r.chat_id, &r.machine_id, &r.run_id, &r.folder, cmd).await {
        Ok((state, output)) => check_verdict(&state, &output),
        Err(why) if why.contains("declined") => Verdict::NotRun("you said no to the check".into()),
        Err(why) if why.contains("did not answer") => Verdict::NotRun("nobody answered the card for the check".into()),
        Err(why) => Verdict::NotRun(why.trim_end_matches('.').to_string()),
    })
}

/// Where a round starts. With a check still to come the task is at its tests: at the review, the route would say
/// "No tests ran" while the user is asked whether they may.
fn round_starts(has_check: bool, review_step: &str) -> (f64, &str) {
    if has_check { (0.82, "collecting the changes for the check") } else { (0.85, review_step) }
}

/// What the reviewer reads about the check.
fn check_said(cmd: Option<&str>, checked: Option<&Verdict>) -> String {
    let cmd = cmd.unwrap_or_default();
    match checked {
        None => "(no check command)".into(),
        Some(Verdict::Pass) => format!("The check command `{cmd}` passed."),
        Some(Verdict::Fail(out)) => format!("The check command `{cmd}` failed:\n{out}"),
        Some(Verdict::NotRun(why)) => format!("The check could not run: {why}"),
    }
}

/// Where the changes of a task with its own copy are, for its last message.
fn where_it_is(r: &Run) -> String {
    r.branch.as_ref().map(|b| format!(" The changes are on the branch `{b}`, in `{}`, not in your own folder.", r.folder)).unwrap_or_default()
}

/// TREE-01: moves the run into the task's own copy. A folder without git, a runner that is too old and a
/// "no" from the user keep the work in the folder itself, and the chat says so. Err: why it cannot go on;
/// an error never means working in the user's own files after all.
async fn own_copy(s: &AppState, r: &mut Run) -> Result<(), String> {
    copy::may_start(r.shield, s.host.os(&r.machine_id).as_deref(), s.host.runner_version(&r.machine_id).as_deref(), &r.machine_name)?;
    if !pcagent::tools::runner_copies(s.host.runner_version(&r.machine_id).as_deref()) {
        note(s, r, &format!("I work in your own folder: the runner on {} is too old to give a task its own copy. Update it for that.", r.machine_name)).await;
        return Ok(());
    }
    // A task that waited for others starts with their work, which is not in the user's own files yet.
    let after: Vec<String> = sqlx::query_scalar(
        "SELECT t.copy_name FROM task_deps d JOIN tasks t ON t.id = d.depends_on
         WHERE d.task_id = ? AND t.copy_name IS NOT NULL AND t.machine_id = ? AND t.folder = ? ORDER BY t.updated_at",
    )
    .bind(&r.task_id)
    .bind(&r.machine_id)
    .bind(&r.folder)
    .fetch_all(&s.db)
    .await
    .map_err(|e| e.to_string())?;
    let old: Option<String> = sqlx::query_scalar("SELECT copy_name FROM tasks WHERE id = ?").bind(&r.task_id).fetch_one(&s.db).await.map_err(|e| e.to_string())?;
    let name = old.unwrap_or_else(|| copy::copy_name(&r.title, &r.task_id));
    let (state, result) = pcagent::task_tree(s, &r.user_id, &r.chat_id, &r.machine_id, &r.run_id, &r.folder, &name, &after).await;
    // No answer in time is not a no: that ends below as an error, and nothing was changed.
    if state == "denied" && result.is_empty() {
        note(s, r, &format!("You said no to an own copy, so I work in your own folder.{}", copy::NO_COPY_NO_SHIELD)).await;
        return Ok(());
    }
    let Some(c) = copy::answer(&state, &result)? else {
        note(s, r, &format!("This folder has no git history, so I work in the folder itself.{}", copy::NO_COPY_NO_SHIELD)).await;
        return Ok(());
    };
    let saved = sqlx::query("UPDATE tasks SET copy_name = ?, branch = ?, base = CASE WHEN ? THEN ? ELSE COALESCE(base, ?) END WHERE id = ?").bind(&name).bind(&c.branch).bind(c.created).bind(&c.base).bind(&c.base).bind(&r.task_id).execute(&s.db).await;
    saved.map_err(|e| e.to_string())?;
    let _ = sqlx::query("UPDATE runs SET folder = ? WHERE id = ?").bind(&c.folder).bind(&r.run_id).execute(&s.db).await;
    note(s, r, &copy::started(&c)).await;
    note(s, r, copy::shield_note(r.shield, s.host.os(&r.machine_id).as_deref())).await;
    r.enter(c);
    if let Err(why) = save_point(s, r, "Before the run").await {
        note(s, r, &format!("There are no saved points to go back to in this run: {why}.")).await;
    }
    Ok(())
}

/// The commit this task's own copy started from.
async fn base_of(s: &AppState, r: &Run) -> Option<String> {
    r.branch.as_ref()?;
    sqlx::query_scalar::<_, Option<String>>("SELECT base FROM tasks WHERE id = ?").bind(&r.task_id).fetch_optional(&s.db).await.ok()??
}

/// Since that commit: a task may commit its own work, and then a plain `git diff` shows the reviewer nothing.
fn show_changes(folder: &str, base: Option<&str>) -> String {
    let base = base.filter(|b| b.len() >= 12 && b.bytes().all(|c| c.is_ascii_hexdigit())).map(|b| format!(" {}", &b[..12])).unwrap_or_default();
    format!("Show the changes: run `git -C {folder} diff --stat{base}` and `git -C {folder} diff{base}` with the shell tool and report them.")
}

/// What the task changed, for the reviewer, when the user ticked that it may read that without a card. The computer runs
/// its own fixed Git commands for it: no words of a model are in it, it changes nothing, and the right to read ends with it.
/// None: the user did not tick it, or it can't be done this way here; then the worker asks for the usual commands.
async fn changes_unasked(s: &AppState, r: &Run) -> Option<String> {
    let name = r.branch.as_deref()?.strip_prefix("kompanion/")?;
    if !r.review_unasked || !pcagent::tools::runner_shields(s.host.runner_version(&r.machine_id).as_deref()) {
        return None;
    }
    let base: Option<String> = sqlx::query_scalar("SELECT base FROM tasks WHERE id = ?").bind(&r.task_id).fetch_one(&s.db).await.ok()?;
    let job = json!({ "tool": "task_tree", "action": "review", "folder": copy::users_folder(&r.folder), "name": name, "base": base? });
    let (state, result) = pcagent::by_user(s, &r.user_id, &r.machine_id, &job).await;
    if state != "done" {
        tracing::info!("the reviewer has to ask for the changes of task {}: {result}", r.task_id);
        return None;
    }
    copy::changes_in(&result)
}

/// UNDO-01: keeps the copy's files as they are now, to go back to later. Best effort: a run never stops for a
/// missing point, and says so once. It needs only the write right: the computer uses its own fixed git commands for it,
/// in this task's copy, and refuses where git would start a program of the project. The yes to the own copy names it.
async fn save_point(s: &AppState, r: &Run, label: &str) -> Result<(), String> {
    let Some(name) = r.branch.as_deref().and_then(|b| b.strip_prefix("kompanion/")) else { return Ok(()) };
    let version = s.host.runner_version(&r.machine_id);
    let old = !pcagent::tools::runner_saves_plainly(version.as_deref());
    let all = json!({ "tool": "task_tree", "action": "restore", "folder": copy::users_folder(&r.folder) });
    if !pcagent::tools::runner_points(version.as_deref()) || (old && !pcagent::covered(s, &r.machine_id, &all).await) {
        return Err(format!("the runner on {} is too old for it; update it in Devices", r.machine_name));
    }
    let job = json!({ "tool": "task_tree", "action": "save", "folder": copy::users_folder(&r.folder), "name": name, "label": label });
    let (state, result) = pcagent::by_user(s, &r.user_id, &r.machine_id, &job).await;
    if state != "done" {
        tracing::warn!("no saved point for task {}: {result}", r.task_id);
        return Err(result.trim().chars().take(300).collect());
    }
    Ok(())
}

async fn run(s: AppState, mut r: Run) {
    let began = std::time::Instant::now();
    let started = util::now();
    crate::thread::post_run(&s, &r.run_id, &format!("Started **{}** on {}.", r.title, r.machine_name)).await;
    STOPPED.lock().unwrap().remove(&r.task_id); // a stop from an earlier run doesn't count
    // 0. The folder must exist on that computer: otherwise stop at once and say so (a wrong
    // folder once cost three empty review rounds).
    progress(&s, &r, 0.0, "checking the folder").await;
    let why = match crate::folders::check(&s, &r.user_id, &r.machine_id, &r.folder, std::time::Duration::from_secs(90)).await {
        Ok(crate::folders::Folder::Missing) => Some(format!("Folder not found on {}: {}. Pick the folder as {} sees it and start again.", r.machine_name, r.folder, r.machine_name)),
        Ok(crate::folders::Folder::NotAFolder) => Some(format!("{} on {} is a file, not a folder.", r.folder, r.machine_name)),
        Ok(crate::folders::Folder::NoAnswer) => Some(format!("{} didn't answer (offline?), so I couldn't check {}.", r.machine_name, r.folder)),
        Err(e) => Some(format!("I couldn't check the folder: {e}")),
        Ok(_) => None,
    };
    if let Some(why) = why {
        note(&s, &r, &why).await;
        return finish(&s, &r, "needs_input", "folder not found").await;
    }
    // TREE-01: then the task's own copy, so it never works in the user's files or in another task's.
    progress(&s, &r, 0.0, "making its own copy").await;
    let made = own_copy(&s, &mut r).await;
    if stopped_here(&s, &r).await {
        return;
    }
    if let Err(why) = made {
        note(&s, &r, &format!("I could not make the task's own copy, so I changed nothing: {why}")).await;
        return finish(&s, &r, "needs_input", "no own copy could be made").await;
    }

    // KG-04: the worker role first; when it cannot finish, the next `[[ladder]]` rung tries, and
    // the user is asked only after the last one.
    let rungs = s.config.ladder.clone();
    let mut used = vec![(r.worker.provider_id.clone(), r.worker.model_id.clone())];
    let mut tried: Vec<ladder::Tried> = Vec::new();
    let (mut name, mut reason) = ("Worker role".to_string(), "worker role".to_string());
    // KG-08: a worker role the capability matrix knows to fail this task type is skipped for a rung it knows to pass.
    let ttype = crate::capmatrix::task_type(&r.title, &r.description);
    let matrix = crate::capmatrix::load(&s.db).await;
    if let Some(start) = crate::capmatrix::pick_start(&used[0], &rungs, ttype, &matrix, |p| s.provider(p).is_some()) {
        let line = format!("The capability matrix says {} rarely finishes {ttype} tasks alone; starting with {} ({}).", r.worker.model_id, start.label(), start.model);
        note(&s, &r, &line).await;
        use_rung(&mut r, start);
        used.push((start.provider.clone(), start.model.clone()));
        name = start.label();
        reason = format!("capability matrix ({ttype})");
    }
    loop {
        let tokens_before = crate::scheduler::tokens_used(&s, &r.run_id).await;
        let rung_began = std::time::Instant::now();
        let why = match attempt(&s, &mut r, began, &started).await {
            Outcome::Failed(why) => why,
            Outcome::Ended => return,
        };
        let _ = crate::capmatrix::record(&s.db, &r.worker.provider_id, &r.worker.model_id, ttype, false).await;
        tried.push(ladder::Tried {
            rung: tried.len(),
            name: name.clone(),
            provider: r.worker.provider_id.clone(),
            model: r.worker.model_id.clone(),
            reason: reason.clone(),
            tokens: crate::scheduler::tokens_used(&s, &r.run_id).await - tokens_before,
            minutes: (rung_began.elapsed().as_secs() / 60) as i64,
            rounds: rounds_for(&r) as i64,
            outcome: why.clone(),
        });
        let _ = sqlx::query("UPDATE runs SET ladder = ? WHERE id = ?")
            .bind(serde_json::to_string(&tried).unwrap_or_default())
            .bind(&r.run_id)
            .execute(&s.db)
            .await;
        let Some(next) = ladder::next_rung(&rungs, &used, |p| s.provider(p).is_some()) else {
            if tried.len() > 1 {
                note(&s, &r, &ladder::ask_user_text(&tried)).await;
            }
            return finish(&s, &r, "needs_input", &why).await;
        };
        let line = format!("{} did not finish ({why}). Trying {} ({}).", name, next.label(), next.model);
        note(&s, &r, &line).await;
        crate::thread::post_run(&s, &r.run_id, &format!("**{}**: {line}", r.title)).await;
        use_rung(&mut r, next);
        used.push((next.provider.clone(), next.model.clone()));
        name = next.label();
        reason = format!("after: {why}");
    }
}

/// How one try at a task ended (KG-04): finished or ended for good (stopped, out of budget, needs the
/// user for a reason another model cannot fix), or failed in a way the next rung may fix.
enum Outcome {
    Ended,
    Failed(String),
}

/// Ends the run for good and says so.
async fn end(s: &AppState, r: &Run, state: &str, step: &str) -> Outcome {
    finish(s, r, state, step).await;
    Outcome::Ended
}

/// Did this run try to change a test file while it may not?
async fn refused_a_test(db: &sqlx::SqlitePool, chat_id: &str, started: &str) -> bool {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM pc_actions WHERE chat_id = ? AND created_at >= ? AND state = 'refused' AND result LIKE ?")
        .bind(chat_id)
        .bind(started)
        .bind(format!("%{}%", pcagent::NO_TEST_CHANGES))
        .fetch_one(db)
        .await
        .is_ok_and(|n| n > 0)
}

/// Fix rounds one try may use: the effort level's, capped by the scheduler budget and the rung.
fn rounds_for(r: &Run) -> usize {
    let cap = [r.budget.and_then(|b| b.rounds), r.rung_rounds].into_iter().flatten().min();
    crate::scheduler::fix_rounds(r.effort_for(&r.worker).fix_rounds(), cap)
}

/// The next rung plans and works the task; the reviewer stays the one that judged the rung before.
fn use_rung(r: &mut Run, rung: &crate::config::LadderRung) {
    for role in [&mut r.orchestrator, &mut r.worker] {
        role.provider_id = rung.provider.clone();
        role.model_id = rung.model.clone();
    }
    r.rung_rounds = rung.fix_rounds;
}

/// The names of the repository a task works in, for the skill cards that only count there.
async fn repos_of(db: &sqlx::SqlitePool, task_id: &str, folder: &str) -> Vec<String> {
    let row: Option<(Option<String>, String)> = sqlx::query_as("SELECT p.repo_git, p.name FROM tasks t JOIN projects p ON p.id = t.project_id AND p.user_id = t.user_id WHERE t.id = ?").bind(task_id).fetch_optional(db).await.ok().flatten();
    let (git, name) = row.unwrap_or_default();
    let git: Value = git.and_then(|g| serde_json::from_str(&g).ok()).unwrap_or(Value::Null);
    crate::skills::repo_names(git["remote"].as_str().unwrap_or(""), copy::users_folder(folder), &name)
}

/// Plans, works the steps and reviews with fix rounds, with the roles the run has now.
async fn attempt(s: &AppState, r: &mut Run, began: std::time::Instant, started: &str) -> Outcome {
    // 1. Plan.
    let skills_root = crate::skills::dir();
    let repos = repos_of(&s.db, &r.task_id, &r.folder).await;
    let skills_root = crate::skills::Place { root: &skills_root, repos: Some(&repos) };
    let areas = crate::skills::areas(skills_root);
    let lessons_dir = crate::lessons::data_dir(&s);
    let plan_user = format!(
        "Task: {}\n\n{}\n\nWork in the folder {} on {}.\n\nWhat Kompanion has (for planning only):\n{}",
        r.title,
        r.description,
        r.folder,
        r.machine_name,
        crate::capabilities::summary(&s, &r.user_id).await
    );
    let plan_system = format!(
        "You plan coding and admin tasks on the user's computer. Answer only with a JSON array of 1 to 6 steps, each \
         {{\"step\": \"...\", \"done_when\": \"...\", \"area\": \"...\"}}. A step is one change the user would notice (\"add char_count \
         to textutil.py\"), never only opening, reading or finding something, and never running the tests or the \
         check: that runs by itself afterwards. done_when is one fact the worker can see, such as \"textutil.py \
         defines char_count\". A small task is one or two steps. area is the kind of work, one of: {}.",
        areas.join(", ")
    );
    let run: &Run = r;
    let steps = match first_plan(|| ask_model(s, run, &run.orchestrator, "Plan the task.", &plan_system, &plan_user)).await {
        Ok(steps) => steps,
        Err(e) => {
            note(&s, &r, &format!("Planning failed: {e}")).await;
            return Outcome::Failed("planning failed".into());
        }
    };
    if steps.is_empty() {
        note(&s, &r, "I couldn't make a plan; the task description may need more detail.").await;
        return Outcome::Failed("no plan".into());
    }
    // Each step gets the cards for its area and its words, within the budget for the worker's model.
    let notes = crate::skills::notes_for(skills_root, &r.worker.model_id);
    let budget = s.config.skills.budget(&r.worker.model_id);
    let picked: Vec<Vec<String>> = steps
        .iter()
        .map(|x| {
            // Files the step names decide the area when the planner picked a wrong one, and count for the cards.
            let paths = crate::skills::paths_in(&format!("{} {}", x.what, x.done_when));
            let area = crate::skills::area_for(skills_root, if areas.contains(&x.area) { x.area.as_str() } else { "worker" }, &paths);
            crate::skills::select(skills_root, &area, &format!("{} {} {}", r.title, x.what, x.done_when), &paths, notes.as_deref(), budget)
        })
        .collect();
    let plan_list = steps
        .iter()
        .enumerate()
        .map(|(i, x)| if x.done_when.is_empty() { format!("{}. {}", i + 1, x.what) } else { format!("{}. {} (done when: {})", i + 1, x.what, x.done_when) })
        .collect::<Vec<_>>()
        .join("\n");
    let plan_note = steps
        .iter()
        .zip(&picked)
        .enumerate()
        .map(|(i, (x, k))| format!("{}. {}\n   skills: {}", i + 1, x.what, k.join(", ")))
        .collect::<Vec<_>>()
        .join("\n");
    note(&s, &r, &format!("Plan:\n{plan_note}")).await;
    let plan_json = json!(steps.iter().zip(&picked).map(|(x, k)| json!({ "step": x.what, "done_when": x.done_when, "area": x.area, "skills": k })).collect::<Vec<_>>());
    let _ = sqlx::query("UPDATE runs SET plan = ? WHERE id = ?").bind(plan_json.to_string()).bind(&r.run_id).execute(&s.db).await;

    // EF-01: with the task at Auto, pick a level from the step cards' `effort` front matter and the plan's size, and say which.
    if r.effort == crate::effort::Effort::Auto {
        let names: Vec<String> = picked.iter().flatten().cloned().collect();
        let levels = crate::skills::efforts(&crate::skills::layered(skills_root), &names);
        r.picked = crate::effort::Effort::auto_pick(&levels, steps.len(), r.description.len());
        let used = r.effort_for(&r.worker);
        let by_auto = used == r.picked;
        let text = if by_auto {
            format!("Effort: Auto picked {}.", r.picked.label())
        } else {
            format!("Effort: {} (the worker role's default).", used.label())
        };
        note(&s, &r, &text).await;
        let _ = sqlx::query("UPDATE runs SET effort = ?, effort_picked = ? WHERE id = ?")
            .bind(used.as_str())
            .bind(by_auto)
            .bind(&r.run_id)
            .execute(&s.db)
            .await;
    }

    // 2. The steps.
    let n = steps.len();
    for (i, step) in steps.iter().enumerate() {
        if held_or_stopped(&s, &r).await || out_of_budget(&s, &r, began).await {
            return Outcome::Ended;
        }
        progress(&s, &r, i as f64 / n as f64 * 0.8, &format!("Step {}/{n}: {}", i + 1, step.what)).await;
        let added = take_notes(&r.task_id);
        if !added.is_empty() {
            note(&s, &r, &format!("Context added: {}", added.join(" / "))).await;
        }
        let instruction = with_notes(step_instruction(&r.description, i, n, step, &plan_list), &added);
        let worked = work_with(&s, &r, r.effort_for(&r.worker).tool_rounds() * 2, instruction, &crate::skills::text_with(skills_root, &lessons_dir, &picked[i])).await;
        let _ = save_point(&s, &r, &format!("Step {}: {}", i + 1, step.what)).await;
        match worked {
            Ok(line) => {
                note(&s, &r, &format!("Step {}: {line}", i + 1)).await;
                crate::thread::post_run(&s, &r.run_id, &format!("**{}**, step {}/{n} done: {line}", r.title, i + 1)).await;
            },
            Err(_) if stopped_here(&s, &r).await => return Outcome::Ended,
            Err(why) => {
                if pcagent::hit_step_limit(&why) {
                    note(&s, &r, &format!("Step {} used all its tool calls; the check decides.", i + 1)).await;
                    continue;
                }
                if pcagent::kept_trying_tests(&why) {
                    note(&s, &r, &format!("Step {} stopped early: {why}. The work so far is kept.", i + 1)).await;
                    continue;
                }
                note(&s, &r, &format!("Step {} stopped: {why}", i + 1)).await;
                return Outcome::Failed(format!("step {} needs you", i + 1));
            }
        }
    }

    // The reviewer checks against its own core plus every card the steps used; fixes get the steps' cards.
    let mut used: Vec<String> = Vec::new();
    for name in picked.iter().flatten() {
        if !used.contains(name) {
            used.push(name.clone());
        }
    }
    let fix_skills = crate::skills::text_with(skills_root, &lessons_dir, &used);
    let review_skills = crate::skills::text_with(skills_root, &lessons_dir, &[vec!["reviewer/SKILL".to_string()], used.clone()].concat());
    // 3. Check and review, with fix rounds.
    let rounds = rounds_for(r);
    for round in 1..=rounds {
        if held_or_stopped(&s, &r).await || out_of_budget(&s, &r, began).await {
            return Outcome::Ended;
        }
        let review_step = format!("review, round {round}");
        let (at, step) = round_starts(r.check.is_some(), &review_step);
        progress(&s, &r, at, step).await;
        // TESTS-01: the task's own tests really run, and their exit code decides, not the reviewer.
        let mut tests = tests_now(&s, &r).await;
        if held_or_stopped(&s, &r).await {
            return Outcome::Ended;
        }
        let diff_text = match changes_unasked(&s, &r).await {
            Some(patch) => patch,
            None => work(
                &s,
                &r,
                3,
                show_changes(&r.folder, base_of(&s, &r).await.as_deref()),
            )
            .await
            .unwrap_or_else(|_| "(no git diff)".to_string()),
        };
        if r.check.is_some() {
            progress(&s, &r, 0.82, "running the check").await;
        }
        let checked = run_check(&s, &r).await;
        if checked.is_some() {
            progress(&s, &r, 0.85, &review_step).await;
        }
        if held_or_stopped(&s, &r).await {
            return Outcome::Ended;
        }
        if let Some(Verdict::NotRun(why)) = &checked {
            note(&s, &r, &format!("Not done: {why}.")).await;
            return end(&s, &r, "needs_input", &format!("check could not run: {why}")).await;
        }
        let check_text = check_said(r.check.as_deref(), checked.as_ref());
        let review_user = format!(
            "Task: {}\n\n{}\n\nCheck result:\n{}\n\nTests:\n{}\n\nEdits the steps made (from the tools themselves):\n{}\n\ngit diff in {}:\n{}",
            r.title,
            cut(&r.description, 6000),
            cut(&check_text, 6000),
            cut(&tests.said(), 4000),
            cut(&edits_since(&s, &r, &started).await, 6000),
            r.folder,
            cut(&diff_text, 6000)
        );
        let mut review = match ask_model(
            &s,
            &r,
            &r.reviewer,
            "Review the result.",
            &format!("You review a finished task. Answer only with JSON: {{\"ok\": true|false, \"findings\": [{{\"file\": \"...\", \"quote\": \"...\", \"text\": \"...\"}}]}}. \
             text says what is wrong and what to do. quote is the one line of the diff it is about, copied exactly, and file is its path; leave both out when it is about no single line. \
             ok only when the check passed and the changes do what the task asks, nothing more.\n\nThe rules the worker had to follow:\n\n{review_skills}"),
            &review_user,
        )
        .await
        {
            Ok(t) => {
                let mut v = parse::review(&t);
                v.findings.iter_mut().for_each(|n| n.inside(&r.folder));
                v
            }
            Err(e) => {
                note(&s, &r, &format!("The review failed: {e}")).await;
                return end(&s, &r, "needs_input", "review failed").await;
            }
        };
        // A changed test can't pass review, whatever the reviewer said (RUN-01).
        let changed = if r.tests_may_change { Ok(vec![]) } else { protected_changed(&s.db, &r.chat_id, &started, &r.protected, &r.tests_allowed).await };
        let changed = match changed {
            Ok(files) => files,
            Err(e) => {
                tracing::warn!(error = %e, run = %r.run_id, "the changed test files could not be read");
                note(&s, &r, "Not done: I could not check whether test files were changed. Try again.").await;
                return end(&s, &r, "needs_input", "test files not checked").await;
            }
        };
        if !changed.is_empty() {
            review.ok = false;
            review.findings.push(notes::Note::said(format!(
                "Changed test files: {}. The task may not change tests: undo that and fix the code instead.",
                changed.join(", ")
            )));
        }
        if tests.why().is_some() {
            review.ok = false;
            review.findings.insert(0, notes::Note::said(tests.said()));
        }
        if let Some(Verdict::Fail(_)) = &checked {
            review.ok = false;
            review.findings.push(notes::Note::said(check_text.clone()));
        }
        // The task's own check command runs tests and failed: that is a failing test too.
        if let (false, Some(cmd), Some(last)) = (review.ok, r.check.as_deref().filter(|c| tests_ran::is_test_command(c)), review.findings.last())
            && tests.why().is_none()
            && last.text.starts_with("The check command `")
        {
            tests = tests_ran::Tests::Failed { command: cmd.into(), names: tests_ran::failed_names(&last.text), output: String::new() };
            tests_ran::keep(&s, &r, tests.kept()).await;
        }
        let lines: Vec<String> = review.findings.iter().map(notes::Note::line).collect();
        let _ = sqlx::query("UPDATE runs SET rounds = json_insert(rounds, '$[#]', json(?)) WHERE id = ?")
            .bind(json!({ "round": round, "ok": review.ok, "findings": lines, "notes": review.findings.iter().map(notes::Note::kept).collect::<Vec<_>>() }).to_string())
            .bind(&r.run_id)
            .execute(&s.db)
            .await;
        if review.ok {
            // A check command of the task itself passed; say "check" where no test program ran.
            let known = if tests == tests_ran::Tests::NoneRan && r.check.is_some() {
                if r.check.as_deref().is_some_and(tests_ran::is_test_command) { "passed" } else { "check" }
            } else {
                tests.kept()
            };
            tests_ran::keep(&s, &r, known).await;
            let refused = refused_a_test(&s.db, &r.chat_id, &started).await;
            let missing = if refused { format!(" The task wanted to change a test file and may not, so a test can be missing. {ALLOW_TESTS}") } else { String::new() };
            note(&s, &r, &format!("Review: looks good.{}{missing}", tests_ran::words(Some(known)))).await;
            // Nothing tested the work, and the reviewer can't make up for the test that was refused.
            if refused && known == "none" {
                progress(&s, &r, REVIEWED, "the task may not change tests").await; // its review passed: the route shows it
                return end(&s, &r, "needs_input", "the task may not change tests").await;
            }
            return end(&s, &r, "done", &format!("done after {round} round(s)")).await;
        }
        let findings = lines.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n");
        note(&s, &r, &format!("Review, round {round}:\n{findings}")).await;
        crate::thread::post_run(&s, &r.run_id, &format!("**{}**, review round {round}: {} finding(s). [Open the task](#task={})", r.title, review.findings.len(), r.task_id)).await;
        propose_lessons(&s, &r, &lines, &used).await;
        if round == rounds {
            // Changed tests, or a refused try at it: the impossible test is the likely cause.
            let tried = refused_a_test(&s.db, &r.chat_id, &started).await;
            let why_tests = if tried { format!(" The task wanted to change a test file and may not. {ALLOW_TESTS}") } else { String::new() };
            note(&s, &r, &format!("Still not right after {rounds} round(s); it needs you.{why_tests}")).await;
            let times = if rounds == 1 { "once".to_string() } else { format!("{rounds} times") };
            let why = if changed.is_empty() && !tried { format!("review failed {times}") } else { "the task may not change tests".to_string() };
            if changed.is_empty() && !tried {
                return Outcome::Failed(tests.why().unwrap_or(why));
            }
            return end(&s, &r, "needs_input", &why).await;
        }
        let worked = work_with(&s, &r, r.effort_for(&r.worker).tool_rounds() * 2, format!("The task:\n{}\n\nFix these review findings, then answer with one short line:\n{findings}", cut(&r.description, 3000)), &fix_skills).await;
        let _ = save_point(&s, &r, &format!("Fixes after review {round}")).await;
        match worked {
            Ok(line) => note(&s, &r, &format!("Fix {round}: {line}")).await,
            Err(_) if stopped_here(&s, &r).await => return Outcome::Ended,
            Err(why) => {
                if pcagent::hit_step_limit(&why) {
                    note(&s, &r, &format!("Fix {round} used all its tool calls; checking again.")).await;
                    continue;
                }
                if pcagent::kept_trying_tests(&why) {
                    note(&s, &r, &format!("Fix {round} stopped early: {why}. The work so far is kept; checking again.")).await;
                    continue;
                }
                note(&s, &r, &format!("The fix stopped: {why}")).await;
                return Outcome::Failed("fix needs you".into());
            }
        }
    }
    Outcome::Ended
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role() -> RoleAssignment {
        RoleAssignment { role: "worker".into(), provider_id: "p".into(), model_id: "m".into(), effort: "auto".into() }
    }

    #[tokio::test]
    async fn a_refused_try_to_change_a_test_is_found_at_the_end_of_the_run() {
        let db = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::query("CREATE TABLE pc_actions (chat_id TEXT, created_at TEXT, state TEXT, result TEXT)").execute(&db).await.unwrap();
        let add = async |chat: &str, at: &str, state: &str, result: String| {
            sqlx::query("INSERT INTO pc_actions VALUES (?, ?, ?, ?)").bind(chat).bind(at).bind(state).bind(result).execute(&db).await.unwrap();
        };
        add("c", "2026-01-01", "refused", pcagent::tests_refused("test_prices.py")).await; // an earlier run
        add("other", "2026-01-03", "refused", pcagent::tests_refused("test_prices.py")).await;
        add("c", "2026-01-03", "refused", "you said no".into()).await;
        assert!(!refused_a_test(&db, "c", "2026-01-02").await);
        add("c", "2026-01-03", "refused", pcagent::tests_refused("test_prices.py")).await;
        assert!(refused_a_test(&db, "c", "2026-01-02").await);
    }

    #[tokio::test]
    async fn changed_tests_that_cannot_be_read_are_an_error_not_none() {
        let db = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        let protected = ["test_prices.py".to_string()];
        assert!(protected_changed(&db, "c", "2026-01-02", &protected, &[]).await.is_err());
        sqlx::query("CREATE TABLE pc_actions (chat_id TEXT, created_at TEXT, state TEXT, tool TEXT)").execute(&db).await.unwrap();
        assert!(protected_changed(&db, "c", "2026-01-02", &protected, &[]).await.unwrap().is_empty());
        sqlx::query("INSERT INTO pc_actions VALUES ('c', '2026-01-03', 'done', '{\"tool\":\"edit_file\",\"path\":\"test_prices.py\"}')").execute(&db).await.unwrap();
        assert_eq!(protected_changed(&db, "c", "2026-01-02", &protected, &[]).await.unwrap(), protected);
    }

    #[tokio::test]
    async fn two_tasks_with_one_title_never_share_a_chat() {
        let db = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        for q in [
            "CREATE TABLE chats (id TEXT, user_id TEXT, project_id TEXT, title TEXT)",
            "CREATE TABLE tasks (id TEXT, chat_id TEXT)",
            "INSERT INTO chats VALUES ('c1','u','p','Task: A'), ('c2','u','p','Task: B'), ('c3','other','p','Task: C')",
            "INSERT INTO tasks VALUES ('first','c1'), ('twin',NULL), ('free',NULL), ('gone','deleted')",
        ] {
            sqlx::query(q).execute(&db).await.unwrap();
        }
        let chat = async |task: &str, title: &str| own_chat(&db, "u", "p", task, title).await.unwrap();
        assert_eq!(chat("first", "Task: A").await.as_deref(), Some("c1"));
        assert_eq!(chat("first", "Task: another name").await.as_deref(), Some("c1"), "a new title keeps the chat");
        assert_eq!(chat("twin", "Task: A").await, None, "that chat is the first task's");
        assert_eq!(chat("free", "Task: B").await.as_deref(), Some("c2"));
        assert_eq!(chat("free", "Task: C").await, None, "not another user's");
        assert_eq!(chat("gone", "Task: A").await, None);
    }

    #[test]
    fn worker_prompt_names_the_folder_and_machine() {
        let r = Run {
            user_id: "u".into(), task_id: "t".into(), title: "T".into(), description: "D".into(), chat_id: "c".into(),
            machine_id: "m".into(), machine_name: "soucouyant".into(), folder: "/home/k/app".into(), check: None,
            orchestrator: role(), worker: role(), reviewer: role(), run_id: "r".into(), effort: crate::effort::Effort::Auto, picked: crate::effort::Effort::Auto, protected: vec![], tests_may_change: false, shield: true, review_unasked: false, tests_allowed: vec![], budget: None, rung_rounds: None, branch: None,
        };
        let p = worker_prompt(&r);
        assert!(p.contains("/home/k/app") && p.contains("soucouyant") && !p.contains("own copy"));
        assert_eq!(where_it_is(&r), "");
        // TREE-01: in its own copy, the worker, the check and the task's text name the copy.
        let mut r = Run { check: Some("cd /home/k/app && make".into()), description: "Fix /home/k/app/a.rs".into(), ..r };
        let to = "/home/k/app/.kompanion/worktrees/t-1";
        r.enter(copy::Copy { folder: to.into(), branch: "kompanion/t-1".into(), base: "abc".into(), created: true, user_open: 0 });
        assert_eq!((r.check.as_deref(), r.description.as_str()), (Some(format!("cd {to} && make").as_str()), format!("Fix {to}/a.rs").as_str()));
        assert!(worker_prompt(&r).contains(to) && worker_prompt(&r).contains("own copy") && where_it_is(&r).contains("`kompanion/t-1`"));
    }

    #[test]
    fn the_reviewer_reads_the_exit_code_of_the_check_not_a_models_words_about_it() {
        let said = |v: Option<&Verdict>| check_said(v.map(|_| "make test"), v);
        assert_eq!(said(None), "(no check command)");
        assert_eq!(said(Some(&check_verdict("done", "ok\nexit: 0"))), "The check command `make test` passed.");
        assert_eq!(said(Some(&check_verdict("done", "1 failed\nexit: 1"))), "The check command `make test` failed:\n1 failed\nexit: 1");
    }

    #[test]
    fn a_round_with_a_check_starts_at_the_tests_and_one_without_at_the_review() {
        assert_eq!(round_starts(false, "review, round 1"), (0.85, "review, round 1"));
        let (at, step) = round_starts(true, "review, round 1");
        assert!((0.8..0.85).contains(&at) && !step.starts_with("review"), "the route calls 0.8 to 0.85 the tests");
    }

    #[test]
    fn a_rung_takes_over_planning_and_work_but_not_the_review_and_caps_the_fix_rounds() {
        let mut r = Run {
            user_id: "u".into(), task_id: "t".into(), title: "T".into(), description: "D".into(), chat_id: "c".into(),
            machine_id: "m".into(), machine_name: "x".into(), folder: "/f".into(), check: None,
            orchestrator: role(), worker: role(), reviewer: role(), run_id: "r".into(), effort: crate::effort::Effort::High, picked: crate::effort::Effort::Auto, protected: vec![], tests_may_change: false, shield: true, review_unasked: false, tests_allowed: vec![], budget: None, rung_rounds: None, branch: None,
        };
        let before = rounds_for(&r);
        assert!(before >= 2);
        let rung = crate::config::LadderRung { name: None, provider: "anthropic".into(), model: "claude".into(), fix_rounds: Some(1) };
        use_rung(&mut r, &rung);
        assert_eq!((r.worker.provider_id.as_str(), r.worker.model_id.as_str()), ("anthropic", "claude"));
        assert_eq!(r.orchestrator.model_id, "claude");
        assert_eq!(r.reviewer.model_id, "m");
        assert_eq!(rounds_for(&r), 1);
        // A small task: one repair, but never more than the budget or the rung allows.
        r.effort = crate::effort::Effort::Low;
        assert_eq!(rounds_for(&r), 1);
        r.rung_rounds = None;
        assert_eq!(rounds_for(&r), 2);
        r.budget = Some(crate::scheduler::Budget { minutes: None, rounds: Some(1), tokens: None });
        assert_eq!(rounds_for(&r), 1);
    }

    #[test]
    fn added_context_goes_into_the_next_step_once() {
        interject("t-ovr", "The API key lives in .env");
        interject("t-ovr", "Use port 8095");
        let notes = take_notes("t-ovr");
        assert_eq!(notes, vec!["The API key lives in .env".to_string(), "Use port 8095".to_string()]);
        assert!(take_notes("t-ovr").is_empty());
        let s = with_notes("Do step 1.".into(), &notes);
        assert!(s.starts_with("Do step 1.\n\nContext added while this task runs"));
        assert!(s.contains("- Use port 8095"));
        assert_eq!(with_notes("Do step 1.".into(), &[]), "Do step 1.");
    }

    #[tokio::test]
    async fn an_answer_without_steps_is_asked_for_once_more() {
        let asked = &std::cell::Cell::new(0);
        let run = |answers: &'static [&'static str]| {
            asked.set(0);
            first_plan(move || {
                let n = asked.get();
                asked.set(n + 1);
                async move { Ok(answers[n].to_string()) }
            })
        };
        const STUCK: &str = "2023-01-15T18:00:00.000Z\n2023-01-15T18:00:00.000Z";
        assert_eq!(run(&[STUCK, r#"["Add rate"]"#]).await.unwrap()[0].what, "Add rate");
        assert_eq!(asked.get(), 2);
        assert!(run(&[STUCK, STUCK]).await.unwrap().is_empty());
        assert_eq!(asked.get(), 2, "not a third time");
        assert_eq!(run(&[r#"["Add rate"]"#]).await.unwrap().len(), 1);
        assert_eq!(asked.get(), 1, "a good answer is asked for once");
        assert_eq!(first_plan(|| async { Err("no answer".to_string()) }).await, Err("no answer".to_string()));
    }

    #[test]
    fn a_step_instruction_names_only_its_step_and_its_done_when() {
        let step = parse::PlanStep { what: "add char_count".into(), done_when: "textutil.py defines char_count".into(), ..Default::default() };
        let t = step_instruction("T", 0, 2, &step, "1. add char_count\n2. add a test");
        assert!(t.starts_with("The task, for context:\nT\n\n"));
        assert!(t.contains("Step 1 of 2: add char_count\nDone when: textutil.py defines char_count"));
        assert!(t.contains("Do only step 1"));
        let bare = parse::PlanStep { what: "x".into(), done_when: String::new(), ..Default::default() };
        assert!(!step_instruction("X", 1, 2, &bare, "").contains("Done when"));
    }

    #[test]
    fn the_reviewer_sees_work_that_the_task_committed_itself() {
        let said = show_changes("/x/t1", Some("7652e643d15dd1dc74a7841295af7efb82509f67"));
        assert!(said.contains("`git -C /x/t1 diff --stat 7652e643d15d`") && said.contains("`git -C /x/t1 diff 7652e643d15d`"), "{said}");
        for none in [None, Some(""), Some("7652e64; rm -rf")] {
            assert!(show_changes("/x/t1", none).contains("`git -C /x/t1 diff`"));
        }
    }
}
