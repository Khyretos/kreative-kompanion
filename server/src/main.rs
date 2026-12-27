mod access;
mod admin;
mod assets;
mod api;
mod auth;
mod capabilities;
mod capmatrix;
mod changes;
mod config;
mod facts;
mod model_vision;
mod reactions;
mod context;
mod context_detect;
mod context_windows;
mod explain;
mod trace;
mod webpush;
mod providers_admin;
mod costs;
mod assetaudio;
mod assetcontract;
mod assetcontract_web;
mod assetimage;
mod assetmodel;
mod assetstyle;
mod devsettings;
mod devsettings_web;
mod contrast;
mod effort;
mod error;
mod events;
mod folders;
mod forge;
mod gpus;
mod live;
mod pairing;
mod pcagent;
mod cli;
mod activity;
mod taskrun;
mod hoststats;
mod import;
mod overseer;
mod overview;
mod lessons;
mod llm;
mod llm_anthropic;
mod mail;
mod mailhtml;
mod mcp;
mod mcp_grants;
mod mcp_added;
mod mcp_words;
mod relay;
mod repomem;
mod chat_tools;
mod chat_history;
mod chat_files;
mod attach_digest;
mod attach_docs;
mod attach_read;
mod chat_attach;
mod chat_attach_web;
mod chat_media;
mod web;
mod knowledge;
mod knowledge_web;
mod notify;
mod push;
mod oidc;
mod project_ctx;
mod projects;
mod runs;
mod sandbox;
mod search;
mod secrets;
mod skills;
mod studio;
mod skillrepo;
mod tasks;
mod tasktree;
mod gameplan;
mod gameplan_web;
mod planner;
mod planner_web;
mod scheduler;
mod sharing;
mod statesum;
mod scheduler_web;
mod thread;
mod solo;
mod firststart;
mod util;
mod voice;
mod windshift;

/// A reqwest client builder. reqwest's rustls runs without a built-in crypto provider (so the
/// image needs no aws-lc toolchain); this installs ring, which lettre already brings, once.
pub(crate) fn http() -> reqwest::ClientBuilder {
    static TLS: std::sync::Once = std::sync::Once::new();
    TLS.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
    reqwest::Client::builder()
}

use std::{
    str::FromStr,
    sync::{Arc, Mutex},
};

use anyhow::Context;
use axum::{
    Router,
    http::{HeaderValue, header},
    middleware,
    routing::{get, patch, post},
};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteSynchronous};
use tower_http::{
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
    trace::TraceLayer,
};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<config::Config>,
    pub db: SqlitePool,
    pub http: reqwest::Client,
    pub bus: events::Bus,
    pub throttle: Arc<auth::Throttle>,
    pub setup_code: Arc<Mutex<Option<String>>>,
    pub dummy_hash: String,
    pub oidc: Arc<oidc::Oidc>,
    pub host: Arc<hoststats::HostStats>,
    /// Windshift sync configured from the environment (WINDSHIFT_URL, WINDSHIFT_TOKEN[_FILE]).
    pub windshift: bool,
    /// PROV-UI: providers an admin added in Settings (custom_providers), next to the config file's.
    pub custom_providers: Arc<std::sync::RwLock<Vec<config::ProviderConfig>>>,
    /// CTX-02: what is known about each model's context size (saved in model_context).
    pub windows: context_windows::Windows,
}

impl AppState {
    /// PROV-UI: a provider by id: from kompanion.toml, else one added in Settings.
    pub fn provider(&self, id: &str) -> Option<config::ProviderConfig> {
        self.config.provider(id).cloned().or_else(|| self.custom_providers.read().ok()?.iter().find(|p| p.id == id).cloned())
    }

    /// Every provider: the config file's first, then those added in Settings.
    pub fn providers(&self) -> Vec<config::ProviderConfig> {
        let mut all = self.config.providers.clone();
        if let Ok(extra) = self.custom_providers.read() {
            all.extend(extra.iter().cloned());
        }
        all
    }
}

#[cfg(test)]
impl AppState {
    pub fn for_tests(config: config::Config, db: SqlitePool) -> Self {
        AppState {
            config: Arc::new(config),
            db,
            http: llm::http_client(),
            bus: events::Bus::new(),
            throttle: Default::default(),
            setup_code: Default::default(),
            dummy_hash: String::new(),
            oidc: Default::default(),
            host: Default::default(),
            windshift: false,
            custom_providers: Default::default(),
            windows: Default::default(),
        }
    }

}

const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
media-src 'self' blob:; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'; \
require-trusted-types-for 'script'; trusted-types app dompurify";

/// How the database is opened. With WAL, NORMAL waits for the disk only at a checkpoint and not at
/// every commit; the database can't get damaged, but a power cut can lose the last few writes.
fn db_options(path: &std::path::Path) -> anyhow::Result<SqliteConnectOptions> {
    Ok(SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    // `kompanion-server gpu-role <coder|comfyui|heartmula|moss-sfx>`: one A770 switch through
    // kompanion-gpu-role, printed with its timings (M6-03 live test; no config or database needed, so it runs before both load).
    if std::env::args().nth(1).as_deref() == Some("gpu-role") {
        let target = std::env::args().nth(2).and_then(|t| gpus::role::target_of(&t))
            .context("usage: kompanion-server gpu-role <coder|comfyui|heartmula|moss-sfx>")?;
        let sw = gpus::role::perform(&crate::http().build().expect("http client"), &target, "cli".into(), "cli".into()).await;
        println!("{}", serde_json::to_string_pretty(&sw)?);
        return Ok(());
    }
    let config = config::Config::load()?;
    // sqlite-vec (asset "similar" search) for every connection the pool opens.
    assets::register_sqlite_extensions();
    let db = SqlitePoolOptions::new()
        .max_connections(8)
        .connect_with(db_options(&config.database)?)
        .await
        .with_context(|| format!("opening {}", config.database.display()))?;
    migrate(&db, &config.database).await?;
    // CHAT-03b: the knowledge vectors (sqlite-vec, so not in a migration).
    knowledge::ensure_vectors(&db).await?;

    let args: Vec<String> = std::env::args().collect();
    // `kompanion-server pair-code <account> [name]`: a one-time pairing code from the server's
    // own shell (docker exec), for pairing a runner on the server's host without the web app.
    if args.get(1).map(String::as_str) == Some("pair-code") {
        let Some(account) = args.get(2) else { anyhow::bail!("usage: kompanion-server pair-code <account> [computer name]") };
        let user: Option<(String,)> = sqlx::query_as("SELECT id FROM users WHERE name = ?").bind(account).fetch_optional(&db).await?;
        let Some((user_id,)) = user else { anyhow::bail!("no account named {account}") };
        let (code, expires) = pairing::new_pair_code(&db, &user_id, args.get(3).map(String::as_str).unwrap_or("")).await?;
        println!("{code} (valid until {expires})");
        return Ok(());
    }
    // `kompanion-server test-mail <address>`: a sample branded task mail via the configured server.
    if args.get(1).map(String::as_str) == Some("test-mail") {
        let Some(to) = args.get(2) else { anyhow::bail!("usage: kompanion-server test-mail <address>") };
        if let Some(u) = config.allowed_origins.iter().find(|o| o.starts_with("https://")) {
            let _ = notify::PUBLIC_URL.set(u.trim_end_matches('/').to_string());
        }
        let print = args.get(3).map(String::as_str) == Some("--print");
        notify::send_test(&db, to, print).await?;
        if !print {
            println!("sent to {to}");
        }
        return Ok(());
    }
    if args.get(1).map(String::as_str) == Some("costs") {
        let path = args.get(2).context("usage: kompanion-server costs <line.json> <user name>")?;
        let user = args.get(3).context("usage: kompanion-server costs <line.json> <user name>")?;
        return costs::record(&db, path, user).await;
    }
    if args.get(1).map(String::as_str) == Some("import") {
        let path = args
            .get(2)
            .context("usage: kompanion-server import <file.json> [user name]")?;
        return import::run(&db, path, args.get(3).map(String::as_str)).await;
    }
    // `kompanion-server user-adult <user name> <on|off>`: toggle adult content for a user.
    if args.get(1).map(String::as_str) == Some("user-adult") {
        let name = args.get(2).context("usage: kompanion-server user-adult <user name> <on|off>")?;
        let switch = args.get(3).context("usage: kompanion-server user-adult <user name> <on|off>")?;
        let on = match switch.as_str() {
            "on" => true,
            "off" => false,
            _ => anyhow::bail!("usage: kompanion-server user-adult <user name> <on|off>"),
        };
        let done = sqlx::query("UPDATE users SET adult = ? WHERE name = ?").bind(on).bind(name).execute(&db).await?;
        if done.rows_affected() == 0 { anyhow::bail!("no user {name}") }
        println!("adult content {switch} for {name}");
        return Ok(());
    }

    // HOST-01: `kompanion-server pair-host [user name]`: a one-time code that pairs the server's own
    // computer under machine_name (default user: the first admin). tools/install-host.sh runs it.
    if args.get(1).map(String::as_str) == Some("pair-host") {
        let host = config.machine_name.clone().filter(|n| !n.trim().is_empty()).context("set machine_name in kompanion.toml first")?;
        let user: Option<(String,)> = match args.get(2) {
            Some(name) => sqlx::query_as("SELECT id FROM users WHERE name = ?").bind(name).fetch_optional(&db).await?,
            None => sqlx::query_as("SELECT id FROM users WHERE is_admin = 1 ORDER BY created_at LIMIT 1").fetch_optional(&db).await?,
        };
        let (user_id,) = user.context("no such user: create the first account in the app first")?;
        let taken: Option<(String,)> = sqlx::query_as("SELECT name FROM machines WHERE user_id = ? AND lower(trim(name)) = lower(trim(?))")
            .bind(&user_id)
            .bind(&host)
            .fetch_optional(&db)
            .await?;
        if let Some((name,)) = taken {
            anyhow::bail!("{name} is already paired: unpair it in Machines first");
        }
        let (code, _) = pairing::new_pair_code(&db, &user_id, &host).await?;
        println!("{code}");
        return Ok(());
    }

    // CHAT-01: `kompanion-server mcp-status`: each [[mcp]] server's state and tools, as JSON (setup check).
    if args.get(1).map(String::as_str) == Some("mcp-status") {
        let status = mcp::status(&llm::http_client(), &config.mcp).await;
        println!("{}", serde_json::to_string_pretty(&status)?);
        return Ok(());
    }
    // CHAT-03: `kompanion-server knowledge-import-openwebui <webui.db> [user name]`: Open WebUI's knowledge
    // collections into the user's (default: the first admin) knowledge collections.
    if args.get(1).map(String::as_str) == Some("knowledge-import-openwebui") {
        let path = args.get(2).context("usage: kompanion-server knowledge-import-openwebui <webui.db> [user name]")?;
        let user: String = match args.get(3) {
            Some(u) => u.clone(),
            None => sqlx::query_scalar("SELECT name FROM users WHERE is_admin = 1 ORDER BY created_at LIMIT 1").fetch_optional(&db).await?.context("no admin user yet")?,
        };
        println!("{}", knowledge::import_openwebui(&db, path, &user).await?);
        return Ok(());
    }

    let windshift = windshift::Windshift::from_env(llm::http_client()).map(Arc::new);
    let state = AppState {
        config: Arc::new(config.clone()),
        db,
        http: llm::http_client(),
        bus: events::Bus::new(),
        throttle: Default::default(),
        setup_code: Default::default(),
        dummy_hash: auth::hash_password(&util::random_token())?,
        oidc: Default::default(),
        host: Default::default(),
        windshift: windshift.is_some() && config.features.windshift,
        custom_providers: Default::default(),
        windows: Default::default(),
    };
    relay::listen().await.context("listening for models on other computers")?;
    providers_admin::load(&state).await;
    context_windows::load(&state).await;
    if args.get(1).map(String::as_str) == Some("studio-run") {
        return studio::cli(&state, &args[2..]).await;
    }
    if args.get(1).map(String::as_str) == Some("studio-audio") {
        return studio::audio::cli(&state, &args[2..]).await;
    }
    pcagent::fail_orphaned_steps(&state).await;
    pcagent::end_steps_after_restart(&state).await;
    taskrun::restart::resume_after_restart(&state).await;
    hoststats::HostStats::spawn_live(state.clone());
    notify::spawn_daily(state.db.clone());
    trace::spawn_retention(state.db.clone());
    let _ = events::BUS.set(state.bus.clone());
    let _ = push::SERVERS.set(state.config.push.servers.clone());
    let _ = assets::ai::CONFIG.set(assets::ai::settings_from(&state.config));
    let _ = voice::SETTINGS.set(if state.config.features.voice { state.config.voice.clone() } else { Default::default() });
    if state.config.features.assets { assets::spawn(state.clone()); }
    import::watch(state.clone());
    // Links in mails go to the first public (https) address the app is served from.
    if let Some(u) = state.config.allowed_origins.iter().find(|o| o.starts_with("https://")) {
        let _ = notify::PUBLIC_URL.set(u.trim_end_matches('/').to_string());
    }
    if state.config.features.gpus { gpus::spawn(state.clone()); }
    scheduler::spawn(state.clone());
    // CHAT-03b: vectors for knowledge chunks, and the Open WebUI re-import when [knowledge] names its database.
    knowledge::spawn(state.db.clone(), state.http.clone(), state.config.knowledge.openwebui_db.clone().map(|p| (p, state.config.knowledge.openwebui_user.clone().unwrap_or_default())),
        state.config.knowledge.folders.iter().map(|f| (f.name.clone(), f.path.clone())).collect(),
        state.config.knowledge.folder_user.clone().or_else(|| state.config.knowledge.openwebui_user.clone()).unwrap_or_default());
    if let Some(ws) = windshift.filter(|_| state.config.features.windshift) {
        tracing::info!("Windshift sync on");
        windshift::spawn(state.db.clone(), ws);
    }
    admin::ensure_admin(&state.db).await?;
    solo::prepare(&state).await?;
    if let Some(missing) = skillrepo::half_set() {
        tracing::warn!("Skill cards can't be saved from the Capabilities page. {missing}");
    }
    auth::ensure_setup_code(&state).await?;

    let api = Router::new()
        .route("/status", get(auth::status))
        .route("/theme.css", get(admin::theme_css))
        .route("/me/theme", axum::routing::put(admin::set_my_theme))
        .route("/admin/settings", get(admin::get_settings).put(admin::put_settings))
        .route("/admin/test-mail", post(admin::test_mail))
        .route("/admin/providers", get(providers_admin::list).post(providers_admin::create))
        .route("/admin/providers/computer", post(providers_admin::from_computer))
        .route("/admin/providers/{id}", axum::routing::put(providers_admin::update).delete(providers_admin::delete))
        .route("/admin/context-size", axum::routing::put(context_windows::put_size))
        .route("/admin/context-size/detect", post(context_windows::detect))
        .route("/admin/pictures", axum::routing::put(model_vision::put))
        .route("/admin/pictures/test", post(model_vision::test))
        .route(
            "/admin/logo",
            axum::routing::put(admin::put_logo)
                .delete(admin::delete_logo)
                .layer(axum::extract::DefaultBodyLimit::max(300 * 1024)),
        )
        .route("/logo", get(admin::get_logo))
        .route("/search", get(search::search))
        .route("/mail-logo.png", get(admin::get_mail_logo))
        .route("/setup", post(auth::setup))
        .route("/first-start", get(firststart::get).post(firststart::pick))
        .route("/login", post(auth::login))
        .route("/logout", post(auth::logout))
        .route("/auth/oidc/start", get(oidc::start))
        .route("/auth/oidc/callback", get(oidc::callback))
        .route("/projects", get(api::projects).post(projects::create))
        .route("/chats", get(api::chats).post(api::create_chat))
        .route("/chats/{id}", patch(api::update_chat).delete(api::delete_chat))
        .route("/chats/{id}/messages", get(api::messages).post(api::send))
        .route("/chats/{id}/messages/{mid}/resend", post(api::resend))
        .route("/chats/{id}/reactions", get(reactions::list))
        .route("/chats/{id}/messages/{mid}/reactions", post(reactions::toggle))
        .route("/facts", get(facts::get).post(facts::create))
        .route("/facts/{id}", patch(facts::update).delete(facts::delete))
        .route("/chats/{id}/context", get(context::get))
        .route("/chats/{id}/compact", post(context::compact_now))
        .route("/chats/{id}/files/{name}", get(chat_files::file))
        .route("/chats/{id}/attachments", post(chat_attach_web::upload).layer(axum::extract::DefaultBodyLimit::disable()))
        .route("/providers", get(api::providers))
        .route("/roles", get(api::roles).put(api::set_role))
        .route("/calls", get(api::calls))
        .route("/tasks", get(tasks::list).post(tasks::create))
        .route("/tasks/order", axum::routing::put(tasks::reorder))
        .route("/tasks/{id}", patch(tasks::update).delete(tasks::delete))
        .route("/tasks/{id}/events", get(tasks::events))
        .route("/projects/{id}/plan", post(planner_web::propose))
        .route("/projects/{id}/game-plan", post(gameplan_web::propose))
        .route("/projects/{id}/plans", get(planner_web::list))
        .route("/plans/{id}/apply", post(planner_web::apply))
        .route("/plans/{id}/dismiss", post(planner_web::dismiss))
        .route("/tasks/{id}/replan", post(planner_web::replan))
        .route("/projects/{id}/scheduler", get(scheduler_web::get).put(scheduler_web::put))
        .route("/projects/{id}/scheduler/tick", post(scheduler_web::tick))
        .route("/model-capabilities", get(capmatrix::get))
        .route("/model-capabilities/bench", post(capmatrix::bench))
        .route("/projects/{id}/state", get(statesum::get))
        .route("/projects/{id}/asset-check", post(assetcontract_web::check).layer(axum::extract::DefaultBodyLimit::max(40 * 1024 * 1024)))
        .route("/projects/{id}/dev-settings", get(devsettings_web::get).put(devsettings_web::put))
        .route("/projects/{id}/dev-settings/run/{kind}", post(devsettings_web::run))
        .route("/tasks/{id}/budget", axum::routing::put(scheduler_web::set_budget))
        .route("/mcp-servers", get(mcp_added::list).post(mcp_added::create))
        .route("/mcp-servers/{id}", axum::routing::put(mcp_added::update).delete(mcp_added::delete))
        .route("/mcp-servers/{id}/check", post(mcp_added::try_now))
        .route("/mcp-grants", get(mcp_grants::list).post(mcp_grants::create))
        .route("/mcp-grants/{id}", axum::routing::delete(mcp_grants::revoke))
        .route("/tasks/{id}/start", post(taskrun::start))
        .route("/tasks/{id}/stop", post(taskrun::stop))
        .route("/tasks/{id}/interject", post(overseer::interject))
        .route("/tasks/{id}/changes", get(changes::get))
        .route("/tasks/{id}/comments", post(changes::comment))
        .route("/tasks/{id}/comments/send", post(changes::send))
        .route("/tasks/{id}/comments/{comment}", axum::routing::delete(changes::delete_comment))
        .route("/tasks/{id}/reviewed", post(changes::reviewed))
        .route("/tasks/{id}/copy/remove", post(changes::remove_copy))
        .route("/tasks/{id}/copy/restore", post(changes::restore))
        .route("/tasks/{id}/ship", post(changes::ship))
        .route("/overseer/tasks", post(overseer::create_tasks))
        .route("/tasks/{id}/runs", get(runs::of_task))
        .route("/tasks/{id}/costs", get(costs::of_task))
        .route("/costs/weekly", get(costs::weekly))
        .route("/runs/{id}/report", get(runs::report))
        .route("/runs/{id}/trace", get(trace::get))
        .route("/chats/{id}/report", get(runs::chat))
        .route("/actions/{id}/stop", post(pcagent::stop))
        .route("/actions/{id}/explain", post(explain::explain))
        .route("/chats/{id}/stop", post(pcagent::stop_chat))
        .route("/agents", get(pcagent::agents::list))
        .route("/projects/{id}", patch(tasks::set_project_kind))
        .route("/projects/{id}/settings", patch(projects::settings))
        .route("/projects/{id}/overview", get(overview::get))
        .route("/projects/{id}/members", get(sharing::members).put(sharing::add))
        .route("/projects/{id}/members/{user}", axum::routing::delete(sharing::remove))
        .route("/projects/{id}/thread", post(thread::open))
        .route("/projects/{id}/assets", get(projects::assets).post(projects::attach))
        .route("/projects/{id}/assets/{asset}", axum::routing::delete(projects::detach))
        .route("/machines", get(hoststats::list).post(hoststats::create))
        .route("/machines/live", post(hoststats::live))
        .route("/machines/pair-code", post(pairing::create_code))
        .route("/pair", post(pairing::pair))
        .route("/machines/{id}/ask", post(cli::ask))
        .route("/machines/{id}/ask/{chat}", get(cli::poll))
        .route("/chats/{id}/actions", get(pcagent::list))
        .route("/chats/{id}/lessons", get(lessons::list))
        .route("/lessons/{id}", post(lessons::decide))
        .route("/actions/{id}/decide", post(pcagent::decide))
        .route("/machines/{id}", axum::routing::delete(hoststats::delete))
        .route("/machines/{id}/models/next", get(relay::next))
        .route("/machines/{id}/models/{ask}", post(relay::part))
        .route("/machines/{id}/results", post(access::results).layer(axum::extract::DefaultBodyLimit::max(6 * 1024 * 1024 + 128 * 1024)))
        .route("/machines/{id}/grants", get(access::list_grants).post(access::add_grant))
        .route("/machines/{id}/grants/revoke", post(access::revoke_grant))
        .route("/machines/{id}/grants/renew", post(access::renew_grant))
        .route("/access", get(access::history))
        .route("/activity", get(activity::list))
        .route("/machines/{id}/folder", post(folders::api))
        .route("/machines/{id}/browse", post(folders::browse))
        .route("/capabilities", get(capabilities::list))
        .route("/knowledge", get(knowledge_web::list).post(knowledge_web::create))
        .route("/knowledge/{id}", axum::routing::delete(knowledge_web::delete))
        .route("/knowledge/{id}/projects", axum::routing::put(knowledge_web::set_projects))
        .route("/knowledge/{id}/docs", get(knowledge_web::docs).post(knowledge_web::upload).layer(axum::extract::DefaultBodyLimit::max(25 * 1024 * 1024)))
        .route("/knowledge/{id}/docs/{doc}", get(knowledge_web::doc).delete(knowledge_web::delete_doc))
        .route("/capabilities/skill", get(capabilities::skill).put(capabilities::save_skill))
        .route("/capabilities/skill/history", get(capabilities::skill_history))
        .route("/capabilities/skill/move", post(capabilities::move_lesson))
        .route("/voice", get(voice::info))
        .route("/voice/transcribe", post(voice::transcribe).layer(axum::extract::DefaultBodyLimit::max(10 * 1024 * 1024)))
        .route("/voice/speak", post(voice::speak))
        .route("/machines/{id}/jobs", post(access::create_job).layer(axum::extract::DefaultBodyLimit::max(1200 * 1024)))
        .route("/machines/{id}/jobs/{job}", get(access::get_job))
        .route(
            "/machines/{id}/stats",
            post(hoststats::report).layer(axum::extract::DefaultBodyLimit::max(64 * 1024)),
        )
        .route("/me/notifications", get(notify::get_prefs).put(notify::put_prefs))
        .route("/push/register", post(push::register).delete(push::unregister))
        .route("/push/web", post(webpush::subscribe).delete(webpush::unsubscribe))
        .route("/push/web/key", get(webpush::key))
        .route("/forge/webhook", post(forge::webhook).layer(axum::extract::DefaultBodyLimit::max(1024 * 1024)))
        .route("/me/prefs", axum::routing::put(admin::set_prefs))
        .route("/events", get(api::events))
        .merge(if state.config.features.assets { assets::routes() } else { Router::new() })
        .merge(if state.config.features.gpus { gpus::routes() } else { Router::new() })
        .merge(if state.config.features.gpus { studio::routes() } else { Router::new() })
        .fallback(|| async { (axum::http::StatusCode::NOT_FOUND, "no such API route") })
        // Inside the guard, so the signed-in user is known.
        .layer(middleware::from_fn_with_state(state.clone(), live::notify_changes))
        .layer(middleware::from_fn_with_state(state.clone(), auth::guard))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ));

    let web =
        ServeDir::new(&config.web_dir).fallback(ServeFile::new(config.web_dir.join("index.html")));

    let app = Router::new()
        .nest("/api", api)
        // One-line runner install (F6): public, the pairing code is the proof.
        .route("/install.sh", get(pairing::install_script))
        .route("/install.ps1", get(pairing::install_script_windows))
        .route("/download/{file}", get(pairing::download))
        // Asset previews: signed-in only, outside /api so the browser may cache them.
        .route("/asset-preview/{file}", get(assets::preview_file))
        // The original files for the in-app viewers (signed in only, Range, private cache).
        .route("/asset-file/{id}/near", get(assets::file_near))
        .route("/asset-file/{id}/{name}", get(assets::file))
        // ARTIFACTS: the HTML preview frame, with its own sandboxing policy (sandbox.rs).
        .route("/sandbox.html", get(sandbox::page))
        .fallback_service(web)
        // A route may set a stricter policy of its own (the uploaded logo).
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(CSP),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        ))
        // Login cookies over plain http (a LAN IP): see auth::cookie_scheme.
        .layer(middleware::from_fn_with_state(state.clone(), auth::cookie_scheme))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&config.bind)
        .await
        .with_context(|| format!("binding {}", config.bind))?;
    tracing::info!("Kreative Kompanion listening on {}", config.bind);
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

/// Applies the built-in migrations. Refuses to start (and changes nothing) when the database has a
/// migration this build doesn't know, or one that changed since it ran: that database was opened by a
/// newer or different build, and running this one could break it.
async fn migrate(db: &sqlx::SqlitePool, path: &std::path::Path) -> anyhow::Result<()> {
    use sqlx::migrate::MigrateError;
    match sqlx::migrate!().run(db).await {
        Ok(()) => Ok(()),
        Err(MigrateError::VersionMissing(v)) => anyhow::bail!(
            "the database {} already has migration {v}, which this build of Kompanion doesn't have: \
             it was used by a newer version. Start that version (or a newer one) instead; nothing was changed.",
            path.display()
        ),
        Err(MigrateError::VersionMismatch(v)) => anyhow::bail!(
            "migration {v} in the database {} differs from the one in this build: \
             this build doesn't match the one that set up the database. Nothing was changed.",
            path.display()
        ),
        Err(e) => Err(e).with_context(|| format!("migrating {}", path.display())),
    }
}
