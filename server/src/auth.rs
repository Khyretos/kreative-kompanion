//! Sign-in with a session cookie (HttpOnly, SameSite=Strict, Secure), the
//! first-run setup code, and the guard every API request passes through.
//! An unauthenticated agent server is remote code execution for anyone who
//! can reach it (OpenCode CVE-2026-22812), so nothing is open by default.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use axum::{
    Json,
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, Method, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    AppState,
    error::{ApiError, ApiResult},
    util,
};

pub const COOKIE: &str = "kk_session";
const SESSION_DAYS: i64 = 30;

#[derive(Clone, Debug)]
pub struct User {
    pub id: String,
    pub name: String,
}

/// Failed sign-ins per user name, to slow down password guessing.
#[derive(Default)]
pub struct Throttle(Mutex<HashMap<String, (u32, Instant)>>);

impl Throttle {
    pub fn check(&self, key: &str) -> ApiResult<()> {
        let map = self.0.lock().unwrap();
        if let Some((n, since)) = map.get(key)
            && *n >= 10
            && since.elapsed() < Duration::from_secs(600)
        {
            return Err(ApiError::TooMany);
        }
        Ok(())
    }
    pub fn fail(&self, key: &str) {
        let mut map = self.0.lock().unwrap();
        let e = map.entry(key.to_string()).or_insert((0, Instant::now()));
        if e.1.elapsed() > Duration::from_secs(600) {
            *e = (0, Instant::now());
        }
        e.0 += 1;
    }
    fn clear(&self, key: &str) {
        self.0.lock().unwrap().remove(key);
    }
}

pub fn hash_password(password: &str) -> anyhow::Result<String> {
    // argon2 draws the random salt itself.
    let hash: PasswordHash = Argon2::default()
        .hash_password(password.as_bytes())
        .map_err(|e| anyhow::anyhow!("hashing failed: {e}"))?;
    Ok(hash.to_string())
}

fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| {
            Argon2::default()
                .verify_password(password.as_bytes(), &h)
                .is_ok()
        })
        .unwrap_or(false)
}

pub fn session_cookie(state: &AppState, token: &str, max_age: i64) -> String {
    let secure = if state.config.secure_cookies != Some(false) {
        "; Secure"
    } else {
        ""
    };
    format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={max_age}{secure}")
}

fn cookie_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| {
            c.trim()
                .strip_prefix(&format!("{COOKIE}="))
                .map(str::to_string)
        })
}

pub async fn current_user(state: &AppState, headers: &HeaderMap) -> ApiResult<Option<User>> {
    let Some(token) = cookie_token(headers) else {
        return crate::solo::user(state, headers).await;
    };
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT u.id, u.name FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = ? AND s.expires_at > ?",
    )
    .bind(util::sha256_hex(&token))
    .bind(util::now())
    .fetch_optional(&state.db)
    .await?;
    match row {
        Some((id, name)) => Ok(Some(User { id, name })),
        None => crate::solo::user(state, headers).await,
    }
}

/// Accounts to sign in with; the user of a server without accounts (solo.rs) is not one.
pub(crate) async fn accounts_exist(state: &AppState) -> ApiResult<bool> {
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE solo = 0")
        .fetch_one(&state.db)
        .await?;
    Ok(n > 0)
}

/// Prints a one-time setup code when no account exists yet. Only someone who
/// can read the server log can create the first account.
pub async fn ensure_setup_code(state: &AppState) -> anyhow::Result<()> {
    if !accounts_exist(state).await? && !crate::solo::on(state).await? {
        let code = util::random_token()[..12].to_string();
        tracing::warn!(
            "No account yet. Open the app and use this setup code to create one: {code}"
        );
        *state.setup_code.lock().unwrap() = Some(code);
    }
    Ok(())
}

pub async fn status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<serde_json::Value>> {
    let user = current_user(&state, &headers).await?;
    let settings = crate::admin::load(&state.db).await?;
    // CHAT-03: "Knowledge" joins the Tools menu once the user has a collection.
    let has_knowledge = match &user {
        Some(u) => sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM knowledge_collection WHERE user_id = ?").bind(&u.id).fetch_one(&state.db).await.unwrap_or(0) > 0,
        None => false,
    };
    let (admin, adult, theme, refresh, pins, cards) = match &user {
        Some(u) => sqlx::query_as::<_, (bool, bool, String, i64, String, String)>(
            "SELECT is_admin, adult, theme, machines_refresh, gpu_pins, card_style FROM users WHERE id = ?",
        )
        .bind(&u.id)
        .fetch_optional(&state.db)
        .await?
        .unwrap_or((false, false, "system".into(), 5, "[]".into(), "{}".into())),
        None => (false, false, "system".into(), 5, "[]".into(), "{}".into()),
    };
    let solo = crate::solo::on(&state).await?;
    // SOLO-01: an admin who has not picked a model yet.
    let first_start = match &user {
        Some(u) => sqlx::query_scalar::<_, bool>("SELECT first_start AND is_admin FROM users WHERE id = ?").bind(&u.id).fetch_optional(&state.db).await?.unwrap_or(false),
        None => false,
    };
    // AUTO-01: steps one request may take (1-100); the default when signed out or unset.
    let max_steps = match &user {
        Some(u) => sqlx::query_scalar::<_, i64>("SELECT max_steps FROM users WHERE id = ?").bind(&u.id).fetch_optional(&state.db).await?.unwrap_or(10),
        None => 10,
    };
    // MCP-ADD: the tool servers of kompanion.toml and the user's own.
    let mine = match &user {
        Some(u) => crate::mcp_added::all(&state, &u.id).await,
        None => vec![],
    };
    // CHAT-09: the largest attachment in MB (0 = no limit).
    let max_upload_mb = match &user {
        Some(u) => sqlx::query_scalar::<_, i64>("SELECT max_upload_mb FROM users WHERE id = ?").bind(&u.id).fetch_optional(&state.db).await?.unwrap_or(0),
        None => 0,
    };
    Ok(Json(json!({
        "name": settings.app_name,
        "admin": admin,
        "adult": adult,
        "theme": theme,
        "machinesRefresh": refresh,
        "maxSteps": max_steps,
        "maxUploadMb": max_upload_mb,
        "gpuPins": serde_json::from_str::<serde_json::Value>(&pins).unwrap_or(serde_json::json!([])),
        "cardStyle": serde_json::from_str::<serde_json::Value>(&cards).unwrap_or(serde_json::json!({})),
        // CMD-01: "Explain running actions" (off, compact, the chat's model unless one is picked).
        "explain": match &user {
            Some(u) => json!(crate::explain::prefs(&state.db, &u.id).await),
            None => serde_json::Value::Null,
        },
        "version": env!("CARGO_PKG_VERSION"),
        "sourceUrl": source_url(std::env::var("KOMPANION_SOURCE_URL").ok().as_deref()),
        // OVR-01: the Overseer's name and whether it may add context to running tasks.
        "overseer": match &user {
            Some(u) => { let (name, interject) = crate::overseer::prefs(&state, &u.id).await; json!({ "name": name, "interject": interject }) }
            None => serde_json::Value::Null,
        },
        // HOST-01: the server's own computer, offered as "This server's computer" when pairing.
        // Only for a signed-in user: the setup and sign-in screens need neither (HOST-01, CHAT-01).
        "machineName": if user.is_some() { state.config.machine_name.clone() } else { None },
        // CHAT-01: the tool servers a chat can turn on (names only; their state is on Capabilities).
        // CHAT-02: plus the built-in web tools when [search] is set up.
        "mcp": mine.iter().filter(|m| m.enabled).map(|m| m.name.clone())
            .chain((user.is_some() && state.config.search.searxng_url.is_some()).then(|| crate::chat_tools::WEB.to_string()))
            .chain(has_knowledge.then(|| crate::chat_tools::KNOWLEDGE.to_string()))
            // HIST-01: the user's own past chats, always there for a signed-in user.
            .chain(user.is_some().then(|| crate::chat_tools::HISTORY.to_string()))
            // FACTS: remember / forget in plain chats (computer chats always have them).
            .chain(user.is_some().then(|| crate::chat_tools::MEMORY.to_string()))
            .collect::<Vec<_>>(),
        // UI-02: one-line descriptions for the Tools menu (built-ins are described in the web app).
        "mcpInfo": mine.iter().filter(|m| m.enabled)
            .filter_map(|m| m.description.clone().map(|d| (m.name.clone(), d))).collect::<std::collections::BTreeMap<_, _>>(),
        "features": {
            "assets": state.config.features.assets,
            "gpus": state.config.features.gpus,
            "voice": state.config.features.voice,
            "windshift": state.config.features.windshift,
        },
        "setupNeeded": !accounts_exist(&state).await? && !solo,
        // SOLO-01: no accounts here; without a user this request came from another computer.
        "solo": solo,
        "firstStart": first_start,
        "user": user.map(|u| u.name),
        "logoVersion": crate::admin::logo_version(&state.db).await?,
        "windshift": if state.windshift { "connected" } else { "not configured" },
        "windshiftWarning": crate::windshift::LAST_ERROR.lock().unwrap().as_ref()
            .map(|(at, why)| format!("The last sync at {} failed: {why}", &at[..16.min(at.len())])),
        "signIn": {
            "password": state.config.password_login(),
            "oidc": state.config.oidc.as_ref().map(|o| o.label.clone()),
        },
    })))
}

/// Where people get the source of the Kompanion they use (AGPL section 13): the project's own page, or the address of whoever
/// runs a changed version. Anything that is not a web address counts as not set.
const SOURCE_URL: &str = "https://git.kreative-kompas.com/khyretos/kreative-kompanion";

fn source_url(set: Option<&str>) -> &str {
    set.map(str::trim).filter(|u| u.starts_with("https://") || u.starts_with("http://")).unwrap_or(SOURCE_URL)
}

#[cfg(test)]
mod source_tests {
    use super::{source_url, SOURCE_URL};

    #[test]
    fn the_source_link_is_the_set_address_or_the_projects_page() {
        assert_eq!(source_url(Some(" https://example.com/mine ")), "https://example.com/mine");
        for bad in [None, Some(""), Some("javascript:alert(1)"), Some("example.com")] {
            assert_eq!(source_url(bad), SOURCE_URL);
        }
    }
}

#[derive(Deserialize)]
pub struct SetupBody {
    code: String,
    name: String,
    password: String,
}

pub async fn setup(
    State(state): State<AppState>,
    Json(body): Json<SetupBody>,
) -> ApiResult<Response> {
    if accounts_exist(&state).await? {
        return Err(ApiError::Forbidden(
            "Setup is already done. Sign in instead.".into(),
        ));
    }
    state.throttle.check("setup")?;
    let expected = state.setup_code.lock().unwrap().clone().unwrap_or_default();
    if expected.is_empty() || !util::ct_eq(body.code.trim(), &expected) {
        state.throttle.fail("setup");
        return Err(ApiError::BadRequest(
            "That setup code is wrong. It is printed in the server log.".into(),
        ));
    }
    validate_credentials(&body.name, &body.password)?;
    let hash = hash_password(&body.password)?;
    // SOLO-01: a server that ran without accounts before: its user gets the name and password, and keeps everything.
    let before: Option<String> = sqlx::query_scalar("SELECT id FROM users WHERE solo = 1").fetch_optional(&state.db).await?;
    let id = match before {
        Some(id) => {
            sqlx::query("UPDATE users SET name = ?, password_hash = ?, solo = 0 WHERE id = ?").bind(body.name.trim()).bind(&hash).bind(&id).execute(&state.db).await?;
            id
        }
        None => {
            let id = util::new_id();
            sqlx::query("INSERT INTO users (id, name, password_hash, created_at, first_start) VALUES (?, ?, ?, ?, 1)")
                .bind(&id)
                .bind(body.name.trim())
                .bind(&hash)
                .bind(util::now())
                .execute(&state.db)
                .await?;
            id
        }
    };
    *state.setup_code.lock().unwrap() = None;
    tracing::info!(user = %body.name.trim(), "first account created");
    crate::admin::ensure_admin(&state.db).await?;
    start_session(&state, &id).await
}

fn validate_credentials(name: &str, password: &str) -> ApiResult<()> {
    let name = name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(ApiError::BadRequest(
            "Pick a name of 1 to 64 characters.".into(),
        ));
    }
    if password.chars().count() < 12 {
        return Err(ApiError::BadRequest(
            "Use a password of at least 12 characters.".into(),
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct LoginBody {
    name: String,
    password: String,
}

pub async fn login(
    State(state): State<AppState>,
    Json(body): Json<LoginBody>,
) -> ApiResult<Response> {
    if !state.config.password_login() {
        return Err(ApiError::Forbidden(
            "Password sign-in is off. Use single sign-on.".into(),
        ));
    }
    let key = body.name.trim().to_lowercase();
    state.throttle.check(&key)?;
    let row: Option<(String, String)> =
        sqlx::query_as("SELECT id, password_hash FROM users WHERE name = ?")
            .bind(body.name.trim())
            .fetch_optional(&state.db)
            .await?;
    // Verify against a dummy hash when the user doesn't exist, so timing
    // doesn't reveal which names are valid.
    let (id, hash) = row.unwrap_or_else(|| (String::new(), state.dummy_hash.clone()));
    if id.is_empty() || !verify_password(&body.password, &hash) {
        state.throttle.fail(&key);
        return Err(ApiError::BadRequest(
            "That name and password don't match.".into(),
        ));
    }
    state.throttle.clear(&key);
    start_session(&state, &id).await
}

async fn start_session(state: &AppState, user_id: &str) -> ApiResult<Response> {
    let cookie = create_session(state, user_id).await?;
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({ "ok": true }))).into_response())
}

/// Stores a new session and returns the Set-Cookie value for it.
pub async fn create_session(state: &AppState, user_id: &str) -> ApiResult<String> {
    create_session_with(state, user_id, None).await
}

/// A session that remembers the provider's ID token (for signing out there too).
pub async fn create_session_with(state: &AppState, user_id: &str, id_token: Option<&str>) -> ApiResult<String> {
    let token = util::random_token();
    sqlx::query("INSERT INTO sessions (token_hash, user_id, expires_at, id_token) VALUES (?, ?, ?, ?)")
        .bind(util::sha256_hex(&token))
        .bind(user_id)
        .bind(util::in_days(SESSION_DAYS))
        .bind(id_token)
        .execute(&state.db)
        .await?;
    Ok(session_cookie(state, &token, SESSION_DAYS * 86_400))
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let mut redirect = None;
    if let Some(token) = cookie_token(&headers) {
        let hash = util::sha256_hex(&token);
        let row: Option<(Option<String>,)> = sqlx::query_as("SELECT id_token FROM sessions WHERE token_hash = ?")
            .bind(&hash)
            .fetch_optional(&state.db)
            .await?;
        sqlx::query("DELETE FROM sessions WHERE token_hash = ?").bind(&hash).execute(&state.db).await?;
        // Signed in with single sign-on: also end the provider's session.
        if let Some(id_token) = row.and_then(|r| r.0) {
            redirect = crate::oidc::end_session_url(&state, &id_token, &headers).await;
        }
    }
    let cookie = session_cookie(&state, "", 0);
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({ "ok": true, "redirect": redirect }))).into_response())
}

/// Guard for all API routes:
/// - state-changing requests must carry `X-Kompanion: 1` (a custom header no
///   cross-site form or simple request can send) and, when the browser sends
///   an Origin, it must be one we serve from;
/// - everything except status, setup, login and the OIDC redirects needs a
///   signed-in user.
pub async fn guard(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    // Inside the nested /api router the prefix is already stripped.
    let path = req.uri().path();
    let path = path.strip_prefix("/api").unwrap_or(path).to_string();
    // Runner reports carry their own bearer token and no cookie.
    // `kompanion-runner ask` uses the runner token too (POST to ask, GET to poll).
    let runner_ask = path.starts_with("/machines/") && path.split('/').nth(3) == Some("ask");
    let forge_hook = req.method() == Method::POST && path == "/forge/webhook";
    // GPU-03: Kreative Studio reads and sets "Studio runs on" with its own service token.
    let studio_service = path == "/studio/target/service";
    // PC-MODELS: the runner fetches questions for its models and brings the answers.
    let runner_models = path.starts_with("/machines/") && path.split('/').nth(3) == Some("models");
    if runner_ask || runner_models || forge_hook || studio_service || (req.method() == Method::POST && path.starts_with("/machines/") && (path.ends_with("/stats") || path.ends_with("/results"))) {
        return next.run(req).await;
    }
    // KS-01: Kreative Studio's jobs carry the service token and the studio user's e-mail.
    if path.starts_with("/studio/service/") {
        return match crate::studio::service::as_user(&state, &mut req).await {
            Ok(()) => next.run(req).await,
            Err(e) => e.into_response(),
        };
    }
    let open = matches!(
        path.as_str(),
        "/status" | "/theme.css" | "/logo" | "/mail-logo.png" | "/setup" | "/login" | "/auth/oidc/start" | "/auth/oidc/callback" | "/pair"
    );

    if !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        if req
            .headers()
            .get("x-kompanion")
            .and_then(|v| v.to_str().ok())
            != Some("1")
        {
            return ApiError::Forbidden("Missing X-Kompanion header.".into()).into_response();
        }
        if let Some(origin) = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
            && !origin_allowed(&state, req.headers(), origin)
        {
            return ApiError::Forbidden("Requests from this site are not allowed.".into())
                .into_response();
        }
    }

    if !open {
        match current_user(&state, req.headers()).await {
            Ok(Some(user)) => {
                req.extensions_mut().insert(user);
            }
            Ok(None) => return ApiError::Unauthorized.into_response(),
            Err(e) => return e.into_response(),
        }
    }
    next.run(req).await
}

/// Whether the browser reached us over https: a proxy's X-Forwarded-Proto / Forwarded, or an
/// https Origin. A plain-http request (a LAN IP without a proxy) has none of these.
pub fn request_is_https(headers: &HeaderMap) -> bool {
    let value = |name: &str| headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    value("x-forwarded-proto").split(',').next().is_some_and(|p| p.trim() == "https")
        || value("forwarded").split([';', ',']).any(|p| p.trim() == "proto=https")
        || value("origin").starts_with("https://")
}

/// With secure_cookies unset, drop the Secure flag from Set-Cookie on plain-http requests: a browser
/// throws away a Secure cookie that comes over http, so sign-in on http://<LAN-IP>:8080 would fail.
pub async fn cookie_scheme(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let plain_http = state.config.secure_cookies.is_none() && !request_is_https(req.headers());
    let mut res = next.run(req).await;
    if plain_http {
        let cookies: Vec<HeaderValue> = res
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .map(|v| v.to_str().map(|c| c.replace("; Secure", "")).ok().and_then(|c| HeaderValue::from_str(&c).ok()).unwrap_or_else(|| v.clone()))
            .collect();
        res.headers_mut().remove(header::SET_COOKIE);
        for c in cookies {
            res.headers_mut().append(header::SET_COOKIE, c);
        }
    }
    res
}

fn origin_allowed(state: &AppState, headers: &HeaderMap, origin: &str) -> bool {
    if state.config.allowed_origins.iter().any(|o| o == origin) {
        return true;
    }
    // Same origin as the Host header (direct access without a proxy).
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    origin == format!("http://{host}") || origin == format!("https://{host}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.insert(*k, HeaderValue::from_str(v).unwrap());
        }
        h
    }

    #[test]
    fn https_is_seen_through_a_proxy_or_the_origin() {
        assert!(request_is_https(&headers(&[("x-forwarded-proto", "https")])));
        assert!(request_is_https(&headers(&[("x-forwarded-proto", "HTTPS, http")])));
        assert!(request_is_https(&headers(&[("forwarded", "for=1.2.3.4;proto=https")])));
        assert!(request_is_https(&headers(&[("origin", "https://kk.example.org")])));
        assert!(!request_is_https(&headers(&[("origin", "http://192.168.1.5:8080")])));
        assert!(!request_is_https(&headers(&[("x-forwarded-proto", "http")])));
        assert!(!request_is_https(&HeaderMap::new()));
    }
}
