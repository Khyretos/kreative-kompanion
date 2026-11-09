//! Project types, set by hand per project (Kees, 2026-10-04): "chat" (as before), "game"
//! (assets from the library attached to it) and "programming" (a repo folder on a computer,
//! the default for W2 "Run it on a computer").
use axum::{Extension, Json, extract::{Path, State}, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{AppState, auth::User, error::{ApiError, ApiResult}, events::Event, util};

const TYPES: &[&str] = &["chat", "game", "programming"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewProject {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    ptype: Option<String>,
}

/// PROV-UI: POST /api/projects {name, description?, ptype?}: a new project of the user's, opened
/// from the sidebar's New project button. The same name twice (not archived) is refused.
pub async fn create(State(s): State<AppState>, Extension(u): Extension<User>, Json(b): Json<NewProject>) -> ApiResult<(StatusCode, Json<Value>)> {
    let name = b.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > 80 {
        return Err(ApiError::BadRequest("Name the project (up to 80 characters).".into()));
    }
    let description = b.description.trim().to_string();
    if description.chars().count() > 500 {
        return Err(ApiError::BadRequest("The description is up to 500 characters.".into()));
    }
    let ptype = b.ptype.unwrap_or_else(|| "chat".into());
    if !TYPES.contains(&ptype.as_str()) {
        return Err(ApiError::BadRequest("The type is chat, game or programming.".into()));
    }
    let taken: Option<String> = sqlx::query_scalar("SELECT id FROM projects WHERE user_id = ? AND lower(name) = lower(?) AND archived_at IS NULL")
        .bind(&u.id)
        .bind(&name)
        .fetch_optional(&s.db)
        .await?;
    if taken.is_some() {
        return Err(ApiError::BadRequest(format!("You already have a project called \"{name}\".")));
    }
    let (id, now) = (util::new_id(), util::now());
    sqlx::query("INSERT INTO projects (id, name, description, ptype, updated_at, created_at, user_id) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(&id)
        .bind(&name)
        .bind(&description)
        .bind(&ptype)
        .bind(&now)
        .bind(&now)
        .bind(&u.id)
        .execute(&s.db)
        .await?;
    s.bus.send(&u.id, Event::Changed { what: "projects", machine_id: None });
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "name": name }))))
}

async fn owned(s: &AppState, project_id: &str, u: &User) -> ApiResult<()> {
    let row: Option<(i64,)> = sqlx::query_as("SELECT 1 FROM projects WHERE id = ? AND user_id = ?")
        .bind(project_id)
        .bind(&u.id)
        .fetch_optional(&s.db)
        .await?;
    row.map(|_| ()).ok_or(ApiError::NotFound)
}

/// An absolute folder without `..`, without the trailing slash; "" clears it.
fn clean_folder(folder: &str) -> ApiResult<String> {
    let f = folder.trim().trim_end_matches('/');
    if f.is_empty() {
        return Ok(String::new());
    }
    if !machine_stats::paths::folder_ok(f) || f.len() > 400 {
        return Err(ApiError::BadRequest("Use an absolute folder, like /home/you/projects/app.".into()));
    }
    Ok(f.to_string())
}

/// A link on the project's overview (repo web page, live site, docs).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Link {
    pub label: String,
    pub url: String,
}

/// The overview links, trimmed and checked, as the JSON text stored in `projects.links`.
fn clean_links(links: &[Link]) -> ApiResult<String> {
    if links.len() > 10 {
        return Err(ApiError::BadRequest("At most 10 links.".into()));
    }
    let mut cleaned = Vec::with_capacity(links.len());
    for link in links {
        let label = link.label.trim();
        let url = link.url.trim();
        if label.len() < 1 || label.len() > 60 {
            return Err(ApiError::BadRequest("A link needs a label of 1 to 60 characters.".into()));
        }
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err(ApiError::BadRequest("Links must be http or https addresses.".into()));
        }
        if url.len() > 500 || url.chars().any(char::is_whitespace) {
            return Err(ApiError::BadRequest("Links must be http or https addresses.".into()));
        }
        cleaned.push(Link { label: label.to_string(), url: url.to_string() });
    }
    Ok(serde_json::to_string(&cleaned).unwrap_or_else(|_| "[]".into()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsBody {
    #[serde(rename = "type")]
    ptype: Option<String>,
    repo_folder: Option<String>,
    repo_machine_id: Option<String>,
    /// OVR-01b: the Overseer answers every chat of this project.
    overseer: Option<bool>,
    /// AUTO-RUN: run steps in every chat of this project without asking first.
    auto_run: Option<bool>,
    /// PROJ-ARCHIVE: true archives the project (the first date is kept), false unarchives it.
    archived: Option<bool>,
    /// PROJ-OVERVIEW: the project name (1-80 characters).
    name: Option<String>,
    /// PROJ-OVERVIEW: a short description (one line, at most 200 characters).
    description: Option<String>,
    /// PROJ-OVERVIEW: markdown content (at most 20,000 bytes).
    about: Option<String>,
    /// PROJ-OVERVIEW: links to external resources (at most 10, http or https).
    links: Option<Vec<Link>>,
}

/// PATCH /projects/{id}/settings: the type, and for programming projects the repo.
pub async fn settings(
    State(s): State<AppState>,
    Extension(u): Extension<User>,
    Path(id): Path<String>,
    Json(b): Json<SettingsBody>,
) -> ApiResult<StatusCode> {
    owned(&s, &id, &u).await?;

    // PROJ-OVERVIEW: check every overview field first, so a refused value changes nothing.
    if b.name.is_some() || b.description.is_some() {
        let kind: String = sqlx::query_scalar("SELECT kind FROM projects WHERE id = ?").bind(&id).fetch_one(&s.db).await?;
        if kind == "windshift" {
            return Err(ApiError::BadRequest("This project is synced with Windshift: change its name and description there.".into()));
        }
    }
    let name = b.name.as_deref().map(str::trim);
    if name.is_some_and(|n| !(1..=80).contains(&n.chars().count())) {
        return Err(ApiError::BadRequest("A name has 1 to 80 characters.".into()));
    }
    let description = b.description.as_deref().map(str::trim);
    if description.is_some_and(|d| d.chars().count() > 200 || d.contains(['\n', '\r'])) {
        return Err(ApiError::BadRequest("The description is one line of at most 200 characters.".into()));
    }
    let about = b.about.as_deref().map(str::trim);
    if about.is_some_and(|a| a.len() > crate::overview::ABOUT_MAX) {
        return Err(ApiError::BadRequest("The about text is at most 20,000 bytes.".into()));
    }
    let links = b.links.as_deref().map(clean_links).transpose()?;
    if let Some(t) = &b.ptype {
        if !TYPES.contains(&t.as_str()) {
            return Err(ApiError::BadRequest("A project is a chat, game or programming project.".into()));
        }
    }
    let folder = b.repo_folder.as_deref().map(clean_folder).transpose()?;
    let machine = b.repo_machine_id.as_deref().map(str::trim);
    if let Some(m) = machine.filter(|m| !m.is_empty()) {
        let mine: Option<(i64,)> = sqlx::query_as("SELECT 1 FROM machines WHERE id = ? AND user_id = ?").bind(m).bind(&u.id).fetch_optional(&s.db).await?;
        if mine.is_none() {
            return Err(ApiError::BadRequest("Pick one of your computers.".into()));
        }
    }

    // Everything is valid: save.
    for (column, value) in [("name", name), ("description", description), ("about", about), ("links", links.as_deref())] {
        if let Some(v) = value {
            sqlx::query(sqlx::AssertSqlSafe(format!("UPDATE projects SET {column} = ? WHERE id = ?"))).bind(v).bind(&id).execute(&s.db).await?;
        }
    }
    if let Some(t) = &b.ptype {
        sqlx::query("UPDATE projects SET ptype = ? WHERE id = ?").bind(t).bind(&id).execute(&s.db).await?;
    }
    if let Some(f) = &folder {
        sqlx::query("UPDATE projects SET repo_folder = NULLIF(?, '') WHERE id = ?").bind(f).bind(&id).execute(&s.db).await?;
    }
    if let Some(m) = machine {
        sqlx::query("UPDATE projects SET repo_machine_id = NULLIF(?, '') WHERE id = ?").bind(m).bind(&id).execute(&s.db).await?;
    }
    if let Some(on) = b.overseer {
        sqlx::query("UPDATE projects SET overseer = ? WHERE id = ?").bind(on).bind(&id).execute(&s.db).await?;
    }
    if let Some(on) = b.auto_run {
        sqlx::query("UPDATE projects SET auto_run = ? WHERE id = ?").bind(on).bind(&id).execute(&s.db).await?;
    }
    if let Some(archived) = b.archived {
        if archived {
            sqlx::query("UPDATE projects SET archived_at = COALESCE(archived_at, ?) WHERE id = ?").bind(util::now()).bind(&id).execute(&s.db).await?;
        } else {
            sqlx::query("UPDATE projects SET archived_at = NULL WHERE id = ?").bind(&id).execute(&s.db).await?;
        }
    }
    s.bus.send(&u.id, Event::Changed { what: "projects", machine_id: None });
    Ok(StatusCode::NO_CONTENT)
}

type AssetRow = (i64, String, String, String, Option<String>, Option<String>, i64, Option<String>);

/// GET /projects/{id}/assets: the assets attached to a game project, newest first, in the
/// fields the Assets cards use. Empty when the asset library can't be read.
pub async fn assets(State(s): State<AppState>, Extension(u): Extension<User>, Path(id): Path<String>) -> ApiResult<Json<Vec<Value>>> {
    owned(&s, &id, &u).await?;
    let rows: Vec<AssetRow> = match sqlx::query_as(
        "SELECT a.id, a.name, a.category, p.name, a.preview_kind, a.preview_state, a.preview_v, a.missing_since
         FROM project_asset pa JOIN asset a ON a.id = pa.asset_id JOIN asset_pack p ON p.id = a.pack_id
         WHERE pa.project_id = ? ORDER BY pa.added_at DESC, a.id",
    )
    .bind(&id)
    .fetch_all(&s.db)
    .await
    {
        Ok(rows) => rows,
        Err(e) => {
            tracing::warn!(error = %e, "project assets: the asset library can't be read");
            Vec::new()
        }
    };
    Ok(Json(
        rows.into_iter()
            .map(|(id, name, category, pack, kind, state, pv, missing)| {
                json!({
                    "id": id, "name": name, "category": category, "pack": pack,
                    "preview": if state.as_deref() == Some("ok") { kind } else { None },
                    "pv": pv, "missing": missing.is_some(),
                })
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachBody {
    asset_id: i64,
}

/// POST /projects/{id}/assets: attach a library asset (again is fine).
pub async fn attach(
    State(s): State<AppState>,
    Extension(u): Extension<User>,
    Path(id): Path<String>,
    Json(b): Json<AttachBody>,
) -> ApiResult<StatusCode> {
    owned(&s, &id, &u).await?;
    let known: Option<(i64,)> = sqlx::query_as("SELECT 1 FROM asset WHERE id = ?").bind(b.asset_id).fetch_optional(&s.db).await.ok().flatten();
    if known.is_none() {
        return Err(ApiError::NotFound);
    }
    sqlx::query("INSERT OR IGNORE INTO project_asset (project_id, asset_id, added_at) VALUES (?, ?, ?)")
        .bind(&id)
        .bind(b.asset_id)
        .bind(util::now())
        .execute(&s.db)
        .await?;
    s.bus.send(&u.id, Event::Changed { what: "project-assets", machine_id: None });
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /projects/{id}/assets/{asset}: detach it (the asset itself stays in the library).
pub async fn detach(State(s): State<AppState>, Extension(u): Extension<User>, Path((id, asset)): Path<(String, i64)>) -> ApiResult<StatusCode> {
    owned(&s, &id, &u).await?;
    sqlx::query("DELETE FROM project_asset WHERE project_id = ? AND asset_id = ?").bind(&id).bind(asset).execute(&s.db).await?;
    s.bus.send(&u.id, Event::Changed { what: "project-assets", machine_id: None });
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::SqlitePool;

    async fn db() -> SqlitePool {
        let opts = sqlx::sqlite::SqliteConnectOptions::new().in_memory(true).foreign_keys(true);
        let db = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(opts).await.unwrap();
        sqlx::migrate!().run(&db).await.unwrap();
        for q in [
            "INSERT INTO users (id, name, password_hash, created_at) VALUES ('u1', 'u1', 'x', '2026'), ('u2', 'u2', 'x', '2026')",
            "INSERT INTO projects (id, name, updated_at, user_id) VALUES ('p1', 'Game', '2026', 'u1')",
            "INSERT INTO machines (id, user_id, name, token_hash, created_at) VALUES ('m1', 'u1', 'pc', 'h', '2026'), ('m2', 'u2', 'pc2', 'h2', '2026')",
            "INSERT INTO asset_pack (id, key, name, kind) VALUES (1, 'forest.zip', 'Forest pack', 'zip')",
            "INSERT INTO asset (id, pack_id, path, name, ext, size, category, rule) VALUES (7, 1, 'tree.png', 'tree.png', 'png', 10, 'sprite', 'ext')",
        ] {
            sqlx::query(q).execute(&db).await.unwrap();
        }
        db
    }

    fn user(id: &str) -> User {
        User { id: id.into(), name: id.into() }
    }

    fn state(db: SqlitePool) -> AppState {
        AppState::for_tests(toml::from_str("").unwrap(), db)
    }

    fn body(v: Value) -> Json<SettingsBody> {
        Json(serde_json::from_value(v).unwrap())
    }

    #[tokio::test]
    async fn a_new_project_is_the_users_own_with_a_unique_name_and_a_known_type() {
        let s = state(db().await);
        let new = |v: Value| Json(serde_json::from_value::<NewProject>(v).unwrap());
        let (code, Json(p)) = create(State(s.clone()), Extension(user("u2")), new(json!({ "name": "  Shop   site ", "description": "Landing page", "ptype": "programming" }))).await.unwrap();
        assert_eq!(code, StatusCode::CREATED);
        let row: (String, String, String, String) = sqlx::query_as("SELECT name, description, ptype, user_id FROM projects WHERE id = ?").bind(p["id"].as_str().unwrap()).fetch_one(&s.db).await.unwrap();
        assert_eq!(row, ("Shop site".into(), "Landing page".into(), "programming".into(), "u2".into()));
        // Another user may use the same name; the same user may not (any case).
        assert!(create(State(s.clone()), Extension(user("u2")), new(json!({ "name": "shop SITE" }))).await.is_err());
        assert!(create(State(s.clone()), Extension(user("u1")), new(json!({ "name": "Shop site" }))).await.is_ok());
        assert!(create(State(s.clone()), Extension(user("u1")), new(json!({ "name": " " }))).await.is_err());
        assert!(create(State(s.clone()), Extension(user("u1")), new(json!({ "name": "X", "ptype": "film" }))).await.is_err());
        let (_, Json(chat)) = create(State(s.clone()), Extension(user("u1")), new(json!({ "name": "Plain" }))).await.unwrap();
        let t: String = sqlx::query_scalar("SELECT ptype FROM projects WHERE id = ?").bind(chat["id"].as_str().unwrap()).fetch_one(&s.db).await.unwrap();
        assert_eq!(t, "chat");
    }

    #[test]
    fn links_are_trimmed_checked_and_stored_as_json() {
        let l = |label: &str, url: &str| Link { label: label.into(), url: url.into() };
        assert_eq!(clean_links(&[l(" Repo ", " https://g.test/k "), l("Site", "http://s.test")]).unwrap(), r#"[{"label":"Repo","url":"https://g.test/k"},{"label":"Site","url":"http://s.test"}]"#);
        assert_eq!(clean_links(&[]).unwrap(), "[]");
        for bad in [l("x", "javascript:alert(1)"), l("x", "ftp://a.test"), l("x", "https://a.test/a b"), l("", "https://a.test"), l(&"x".repeat(61), "https://a.test"), l("x", &format!("https://a.test/{}", "p".repeat(500)))] {
            assert!(matches!(clean_links(&[bad]), Err(ApiError::BadRequest(_))));
        }
        let eleven: Vec<Link> = (0..11).map(|_| l("x", "https://a.test")).collect();
        assert!(clean_links(&eleven).is_err());
        assert!(clean_links(&eleven[..10]).is_ok());
    }

    /// PROJ-OVERVIEW: name, description, about and links are checked, trimmed and saved; a Windshift
    /// project keeps its name and description (they are edited in Windshift).
    #[tokio::test]
    async fn overview_fields_are_checked_and_saved() {
        let db = db().await;
        let s = state(db.clone());
        let mut events = s.bus.subscribe();
        let patch = |v: Value| settings(State(s.clone()), Extension(user("u1")), Path("p1".into()), body(v));
        patch(json!({
            "name": " Forest ", "description": " A calm game ", "about": "# Why\nBecause.",
            "links": [{ "label": " Repo ", "url": " https://git.example.com/k/forest " }, { "label": "Site", "url": "http://forest.test" }],
        }))
        .await
        .unwrap();
        assert!(matches!(events.try_recv(), Ok((ref u, crate::events::Event::Changed { what: "projects", .. })) if u == "u1"));
        let row: (String, String, String, String) = sqlx::query_as("SELECT name, description, about, links FROM projects WHERE id = 'p1'").fetch_one(&db).await.unwrap();
        assert_eq!((row.0.as_str(), row.1.as_str(), row.2.as_str()), ("Forest", "A calm game", "# Why\nBecause."));
        let links: Value = serde_json::from_str(&row.3).unwrap();
        assert_eq!(links, json!([{ "label": "Repo", "url": "https://git.example.com/k/forest" }, { "label": "Site", "url": "http://forest.test" }]));
        // An empty list clears the links; an empty about clears it.
        patch(json!({ "links": [], "about": "" })).await.unwrap();
        let row: (String, String) = sqlx::query_as("SELECT about, links FROM projects WHERE id = 'p1'").fetch_one(&db).await.unwrap();
        assert_eq!(row, (String::new(), "[]".into()));
        // Refused, and nothing changes.
        let link = |label: &str, url: &str| json!({ "links": [{ "label": label, "url": url }] });
        let eleven: Vec<Value> = (0..11).map(|i| json!({ "label": format!("L{i}"), "url": "https://a.test" })).collect();
        for bad in [
            json!({ "name": "  " }),
            json!({ "name": "x".repeat(81) }),
            json!({ "description": "two\nlines" }),
            json!({ "description": "x".repeat(201) }),
            json!({ "about": "x".repeat(20_001) }),
            json!({ "links": eleven }),
            link("Bad", "javascript:alert(1)"),
            link("Ftp", "ftp://files.test"),
            link("Space", "https://a.test/x y"),
            link("", "https://a.test"),
            link(&"x".repeat(61), "https://a.test"),
        ] {
            assert!(matches!(patch(bad.clone()).await, Err(ApiError::BadRequest(_))), "{bad}");
        }
        let name: String = sqlx::query_scalar("SELECT name FROM projects WHERE id = 'p1'").fetch_one(&db).await.unwrap();
        assert_eq!(name, "Forest");
        // 80 characters, 200 characters and 20,000 bytes are still fine.
        patch(json!({ "name": "é".repeat(80), "description": "d".repeat(200), "about": "a".repeat(20_000) })).await.unwrap();
        // Windshift projects: name and description are read-only here, about and links are not.
        sqlx::query("UPDATE projects SET kind = 'windshift' WHERE id = 'p1'").execute(&db).await.unwrap();
        assert!(matches!(patch(json!({ "name": "Renamed" })).await, Err(ApiError::BadRequest(m)) if m.contains("Windshift")));
        assert!(matches!(patch(json!({ "description": "New" })).await, Err(ApiError::BadRequest(m)) if m.contains("Windshift")));
        patch(json!({ "about": "Still editable." })).await.unwrap();
        // Someone else's project: not found.
        let other = settings(State(s.clone()), Extension(user("u2")), Path("p1".into()), body(json!({ "about": "x" })));
        assert!(matches!(other.await, Err(ApiError::NotFound)));
    }

    #[test]
    fn folders_must_be_absolute() {
        assert_eq!(clean_folder(" /home/k/app/ ").unwrap(), "/home/k/app");
        assert_eq!(clean_folder("").unwrap(), "");
        assert!(clean_folder("app").is_err());
        assert!(clean_folder("/home/../etc").is_err());
    }

    #[tokio::test]
    async fn type_and_repo_are_saved_and_checked() {
        let db = db().await;
        let s = state(db.clone());
        let body = |t: Option<&str>, f: Option<&str>, m: Option<&str>| body(json!({ "type": t, "repoFolder": f, "repoMachineId": m }));
        settings(State(s.clone()), Extension(user("u1")), Path("p1".into()), body(Some("programming"), Some("/home/k/app/"), Some("m1")))
            .await
            .unwrap();
        let row: (String, Option<String>, Option<String>) =
            sqlx::query_as("SELECT ptype, repo_folder, repo_machine_id FROM projects WHERE id = 'p1'").fetch_one(&db).await.unwrap();
        assert_eq!(row, ("programming".into(), Some("/home/k/app".into()), Some("m1".into())));
        // Someone else's computer, an unknown type, someone else's project: refused.
        assert!(settings(State(s.clone()), Extension(user("u1")), Path("p1".into()), body(None, None, Some("m2"))).await.is_err());
        assert!(settings(State(s.clone()), Extension(user("u1")), Path("p1".into()), body(Some("movie"), None, None)).await.is_err());
        assert!(matches!(
            settings(State(s.clone()), Extension(user("u2")), Path("p1".into()), body(Some("game"), None, None)).await,
            Err(ApiError::NotFound)
        ));
        // "" clears the repo.
        settings(State(s), Extension(user("u1")), Path("p1".into()), body(None, Some(""), Some(""))).await.unwrap();
        let row: (Option<String>, Option<String>) =
            sqlx::query_as("SELECT repo_folder, repo_machine_id FROM projects WHERE id = 'p1'").fetch_one(&db).await.unwrap();
        assert_eq!(row, (None, None));
    }

    /// PROJ-ARCHIVE: archive keeps its first date, unarchive clears it, only the owner may, the list
    /// carries `archivedAt`, a running task keeps running, and every change is announced.
    #[tokio::test]
    async fn archive_and_unarchive_a_project() {
        let db = db().await;
        let s = state(db.clone());
        let mut events = s.bus.subscribe();
        sqlx::query("INSERT INTO tasks (id, project_id, title, description, state, updated_at, user_id) VALUES ('t1', 'p1', 'T', 'd', 'running', '2026', 'u1')")
            .execute(&db)
            .await
            .unwrap();
        let archive = |on: bool, who: &str| {
            settings(
                State(s.clone()),
                Extension(user(who)),
                Path("p1".into()),
                body(json!({ "archived": on })),
            )
        };
        let archived_at = || async { sqlx::query_scalar::<_, Option<String>>("SELECT archived_at FROM projects WHERE id = 'p1'").fetch_one(&db).await.unwrap() };
        archive(true, "u1").await.unwrap();
        assert!(archived_at().await.is_some(), "archiving sets the date");
        assert!(matches!(events.try_recv(), Ok((ref u, crate::events::Event::Changed { what: "projects", .. })) if u == "u1"));
        // A second archive keeps the first date.
        sqlx::query("UPDATE projects SET archived_at = '2026-10-01T09:00:00Z' WHERE id = 'p1'").execute(&db).await.unwrap();
        archive(true, "u1").await.unwrap();
        assert_eq!(archived_at().await.as_deref(), Some("2026-10-01T09:00:00Z"));
        // The list carries it as archivedAt.
        let Json(list) = crate::api::projects(State(s.clone()), Extension(user("u1"))).await.unwrap();
        assert_eq!(serde_json::to_value(&list[0]).unwrap()["archivedAt"], "2026-10-01T09:00:00Z");
        // Someone else's project: not found, nothing changes.
        assert!(matches!(archive(false, "u2").await, Err(ApiError::NotFound)));
        assert!(archived_at().await.is_some());
        // Archiving never stops a running task.
        let st: String = sqlx::query_scalar("SELECT state FROM tasks WHERE id = 't1'").fetch_one(&db).await.unwrap();
        assert_eq!(st, "running");
        // Unarchive clears it.
        archive(false, "u1").await.unwrap();
        assert_eq!(archived_at().await, None);
        let Json(list) = crate::api::projects(State(s), Extension(user("u1"))).await.unwrap();
        assert!(serde_json::to_value(&list[0]).unwrap()["archivedAt"].is_null());
    }

    #[tokio::test]
    async fn assets_attach_list_detach_and_cascade() {
        let db = db().await;
        let s = state(db.clone());
        let attach_it = |a: i64| attach(State(s.clone()), Extension(user("u1")), Path("p1".into()), Json(AttachBody { asset_id: a }));
        attach_it(7).await.unwrap();
        attach_it(7).await.unwrap(); // twice is fine
        assert!(matches!(attach_it(99).await, Err(ApiError::NotFound)));
        let Json(list) = assets(State(s.clone()), Extension(user("u1")), Path("p1".into())).await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!((list[0]["name"].as_str(), list[0]["pack"].as_str()), (Some("tree.png"), Some("Forest pack")));
        assert!(list[0]["preview"].is_null());
        // Only the owner sees them.
        assert!(assets(State(s.clone()), Extension(user("u2")), Path("p1".into())).await.is_err());
        // Deleting the asset from the library removes the link.
        sqlx::query("DELETE FROM asset WHERE id = 7").execute(&db).await.unwrap();
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM project_asset").fetch_one(&db).await.unwrap();
        assert_eq!(n, 0);
        attach_it(7).await.unwrap_err();
        // Detach.
        sqlx::query("INSERT INTO asset (id, pack_id, path, name, ext, size, category, rule) VALUES (8, 1, 'a.ogg', 'a.ogg', 'ogg', 1, 'sound', 'ext')")
            .execute(&db)
            .await
            .unwrap();
        attach_it(8).await.unwrap();
        detach(State(s.clone()), Extension(user("u1")), Path(("p1".into(), 8))).await.unwrap();
        let Json(list) = assets(State(s), Extension(user("u1")), Path("p1".into())).await.unwrap();
        assert!(list.is_empty());
    }

    /// PROJ-OVERVIEW follow-up: a refused change saves nothing, not even the fields checked before the refusal.
    #[tokio::test]
    async fn a_refused_settings_change_saves_nothing() {
        let db = db().await;
        let s = state(db.clone());
        let patch = |v: Value| settings(State(s.clone()), Extension(user("u1")), Path("p1".into()), body(v));
        for bad in [
            json!({ "type": "programming", "repoFolder": "/home/u/app", "repoMachineId": "m2" }),
            json!({ "type": "programming", "repoFolder": "relative/path" }),
            json!({ "type": "programming", "name": "Renamed", "repoMachineId": "m2" }),
            json!({ "name": "Renamed", "type": "nonsense" }),
        ] {
            assert!(matches!(patch(bad).await, Err(ApiError::BadRequest(_))));
            let row: (String, String, Option<String>, Option<String>) = sqlx::query_as("SELECT name, ptype, repo_folder, repo_machine_id FROM projects WHERE id = 'p1'").fetch_one(&db).await.unwrap();
            assert_eq!(row, ("Game".into(), "chat".into(), None, None));
        }
        patch(json!({ "type": "programming", "repoFolder": "/home/u/app", "repoMachineId": "m1" })).await.unwrap();
        let row: (String, Option<String>, Option<String>) = sqlx::query_as("SELECT ptype, repo_folder, repo_machine_id FROM projects WHERE id = 'p1'").fetch_one(&db).await.unwrap();
        assert_eq!(row, ("programming".into(), Some("/home/u/app".into()), Some("m1".into())));
    }
}
