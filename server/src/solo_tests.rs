use super::*;
use axum::{Json, extract::State};

async fn state(solo: bool) -> AppState {
    let opts = sqlx::sqlite::SqliteConnectOptions::new().in_memory(true).foreign_keys(true);
    let db = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(opts).await.unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    AppState::for_tests(toml::from_str(&format!("solo = {solo}\n")).unwrap(), db)
}

fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
    pairs.iter().map(|(k, v)| (k.parse::<axum::http::HeaderName>().unwrap(), v.parse().unwrap())).collect()
}

#[test]
fn only_requests_from_this_computer_count() {
    for ok in ["localhost", "localhost:8080", "LOCALHOST:8080", "127.0.0.1:8080", "[::1]:8080", "[::1]"] {
        assert!(local(&headers(&[("host", ok)])), "{ok}");
    }
    for no in ["192.168.1.5:8080", "kk.example.org", "localhost.example.org:8080", "127.0.0.1.example.org", "evil.example:8080", "", "localhost:8080:1"] {
        assert!(!local(&headers(&[("host", no)])), "{no}");
    }
    assert!(!local(&HeaderMap::new()));
    // Through a proxy, or asked by a page of another site.
    for (k, v) in [("x-forwarded-for", "10.0.0.9"), ("forwarded", "for=10.0.0.9"), ("sec-fetch-site", "cross-site"), ("sec-fetch-site", "same-site")] {
        assert!(!local(&headers(&[("host", "localhost:8080"), (k, v)])), "{k}: {v}");
    }
    assert!(local(&headers(&[("host", "localhost:8080"), ("sec-fetch-site", "same-origin")])));
}

#[tokio::test]
async fn without_the_setting_nobody_gets_in_without_an_account() {
    let s = state(false).await;
    prepare(&s).await.unwrap();
    assert!(crate::auth::current_user(&s, &headers(&[("host", "localhost:8080")])).await.unwrap().is_none());
    assert_eq!(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users").fetch_one(&s.db).await.unwrap(), 0);
}

#[tokio::test]
async fn the_one_user_is_an_admin_and_only_on_this_computer() {
    let s = state(true).await;
    prepare(&s).await.unwrap();
    prepare(&s).await.unwrap(); // the next start makes no second one
    let u = crate::auth::current_user(&s, &headers(&[("host", "localhost:8080")])).await.unwrap().unwrap();
    assert!(crate::admin::is_admin(&s.db, &u.id).await.unwrap());
    assert!(crate::auth::current_user(&s, &headers(&[("host", "192.168.1.5:8080")])).await.unwrap().is_none());
    let Json(v) = crate::auth::status(State(s.clone()), headers(&[("host", "192.168.1.5:8080")])).await.unwrap();
    assert_eq!((v["solo"].as_bool(), v["setupNeeded"].as_bool(), v["user"].is_null()), (Some(true), Some(false), true));
}

#[tokio::test]
async fn a_real_account_ends_it_and_an_old_server_never_opens() {
    let s = state(true).await;
    sqlx::query("INSERT INTO users (id, name, password_hash, created_at) VALUES ('u', 'ada', 'x', '2026')").execute(&s.db).await.unwrap();
    prepare(&s).await.unwrap();
    assert!(crate::auth::current_user(&s, &headers(&[("host", "localhost:8080")])).await.unwrap().is_none());
    assert_eq!(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users").fetch_one(&s.db).await.unwrap(), 1);
}

#[tokio::test]
async fn the_first_account_takes_over_what_the_one_user_made() {
    let s = state(true).await;
    prepare(&s).await.unwrap();
    let id: String = sqlx::query_scalar("SELECT id FROM users").fetch_one(&s.db).await.unwrap();
    // Started again without the setting: a setup code, and the same user gets a name and a password.
    let off = AppState::for_tests(toml::from_str("solo = false\n").unwrap(), s.db.clone());
    crate::auth::ensure_setup_code(&off).await.unwrap();
    let code = off.setup_code.lock().unwrap().clone().unwrap();
    let body = serde_json::from_value(serde_json::json!({ "code": code, "name": "ada", "password": "a long enough one" })).unwrap();
    crate::auth::setup(State(off.clone()), Json(body)).await.unwrap();
    let users: Vec<(String, String, bool)> = sqlx::query_as("SELECT id, name, solo FROM users").fetch_all(&off.db).await.unwrap();
    assert_eq!(users, [(id, "ada".to_string(), false)]);
}
