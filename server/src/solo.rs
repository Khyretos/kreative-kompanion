//! SOLO-01: Kompanion without an account, for one person on one computer (`KOMPANION_SOLO=1`).
//! Whoever reaches such a server can use it, so it answers on its own computer only: docker-compose.yml then publishes the
//! port on 127.0.0.1, a server outside a container listens there (config.rs), and every request must also look local.
//! As soon as one real account exists this mode is off, whatever the setting says.

use axum::http::{HeaderMap, header};

use crate::{AppState, auth::User, error::ApiResult, util};

/// Whether this server runs without accounts now.
pub async fn on(s: &AppState) -> ApiResult<bool> {
    Ok(s.config.solo && !crate::auth::accounts_exist(s).await?)
}

/// Makes the one user at the first start.
pub async fn prepare(s: &AppState) -> ApiResult<()> {
    if !s.config.solo {
        return Ok(());
    }
    if !on(s).await? {
        tracing::warn!("KOMPANION_SOLO is set, but this server has accounts: signing in is still needed.");
        return Ok(());
    }
    // An empty hash fits no password.
    sqlx::query(
        "INSERT INTO users (id, name, password_hash, created_at, is_admin, solo, first_start)
         SELECT ?, 'You', '', ?, 1, 1, 1 WHERE NOT EXISTS (SELECT 1 FROM users)",
    )
    .bind(util::new_id())
    .bind(util::now())
    .execute(&s.db)
    .await?;
    tracing::info!("No accounts (KOMPANION_SOLO): open http://localhost on this computer.");
    Ok(())
}

/// The user of a request without a session: the one user, when the request comes from this computer.
pub async fn user(s: &AppState, headers: &HeaderMap) -> ApiResult<Option<User>> {
    if !s.config.solo || !local(headers) || !on(s).await? {
        return Ok(None);
    }
    let row: Option<(String, String)> = sqlx::query_as("SELECT id, name FROM users WHERE solo = 1").fetch_optional(&s.db).await?;
    Ok(row.map(|(id, name)| User { id, name }))
}

/// Whether the address in a Host header is this computer itself.
pub fn local_host(host: &str) -> bool {
    let name = match host.rsplit_once(':') {
        Some((name, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => host,
    };
    ["localhost", "127.0.0.1", "[::1]"].contains(&name.to_ascii_lowercase().as_str())
}

/// A request a browser or program on this computer made to `localhost`. A page of another site can make the browser send
/// requests here too (also by pointing its own name at 127.0.0.1): those have another Host, or say "cross-site".
fn local(headers: &HeaderMap) -> bool {
    let value = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    value(header::HOST.as_str()).is_some_and(local_host)
        && ["x-forwarded-for", "x-forwarded-host", "forwarded", "x-real-ip"].iter().all(|h| !headers.contains_key(*h))
        && value("sec-fetch-site").is_none_or(|v| v == "same-origin" || v == "none")
}

#[cfg(test)]
#[path = "solo_tests.rs"]
mod tests;
