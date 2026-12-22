//! A computer's report must not fail because the database is busy: 150 of the 152 error 500s in
//! the live log of December 2026 were the last_seen write waiting over 5 s for the write lock.
use super::*;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

#[test]
fn last_seen_is_written_every_15_seconds_or_for_a_new_version() {
    let t0 = Instant::now();
    let after = |s| t0 + Duration::from_secs(s);
    assert!(seen_due(None, None, None, t0), "the first report since the server started");
    assert!(!seen_due(Some(t0), Some("0.6.5"), Some("0.6.5"), after(1)));
    assert!(!seen_due(Some(t0), Some("0.6.5"), None, after(14)), "a missing version is not a new one");
    assert!(seen_due(Some(t0), Some("0.6.5"), Some("0.6.6"), after(1)));
    assert!(seen_due(Some(t0), Some("0.6.5"), Some("0.6.5"), after(15)));
}

#[tokio::test]
async fn a_locked_database_is_a_missed_write_and_not_an_error() {
    let dir = std::env::temp_dir().join(format!("kk-seen-{}-{}", std::process::id(), util::new_id()));
    std::fs::create_dir_all(&dir).unwrap();
    // Like the live pool, with a short wait for the lock so the test is quick.
    let opts = crate::db_options(&dir.join("t.db")).unwrap().busy_timeout(Duration::from_millis(50));
    let db = SqlitePoolOptions::new().max_connections(2).connect_with::<SqliteConnectOptions>(opts).await.unwrap();
    sqlx::query("CREATE TABLE machines (id TEXT PRIMARY KEY, last_seen TEXT, runner_version TEXT)").execute(&db).await.unwrap();
    sqlx::query("INSERT INTO machines (id) VALUES ('m1')").execute(&db).await.unwrap();
    let row = || sqlx::query_as::<_, (Option<String>, Option<String>)>("SELECT last_seen, runner_version FROM machines").fetch_one(&db);

    let mut other = db.acquire().await.unwrap();
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *other).await.unwrap();
    assert!(!save_seen(&db, "m1", Some("0.6.5")).await);
    sqlx::query("ROLLBACK").execute(&mut *other).await.unwrap();
    drop(other);
    assert_eq!(row().await.unwrap(), (None, None));

    assert!(save_seen(&db, "m1", Some("0.6.5")).await);
    assert!(save_seen(&db, "m1", None).await);
    let (seen, version) = row().await.unwrap();
    assert!(seen.is_some());
    assert_eq!(version.as_deref(), Some("0.6.5"), "a report without a version keeps the old one");

    // NORMAL (1): with WAL a commit does not wait for the disk; that wait is what held the lock.
    let sync: i64 = sqlx::query_scalar("PRAGMA synchronous").fetch_one(&db).await.unwrap();
    assert_eq!(sync, 1);
    db.close().await;
    let _ = std::fs::remove_dir_all(&dir);
}
