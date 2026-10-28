use super::*;

async fn state() -> AppState {
    let opts = sqlx::sqlite::SqliteConnectOptions::new().in_memory(true).foreign_keys(true);
    let db = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(opts).await.unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    for q in [
        "INSERT INTO users (id, name, password_hash, created_at) VALUES ('u1','kees','x','2026'), ('u2','ana','x','2026')",
        "INSERT INTO chats (id, title, updated_at, user_id) VALUES ('c1','Mine','2026','u1'), ('c2','Other','2026','u2')",
        "INSERT INTO messages (id, chat_id, author, text, at) VALUES ('m1','c1','user','hi','2026-01-01'), ('m2','c2','user','yo','2026-01-01')",
    ] {
        sqlx::query(q).execute(&db).await.unwrap();
    }
    AppState::for_tests(toml::from_str("").unwrap(), db)
}

fn user(id: &str) -> Extension<User> {
    Extension(User { id: id.into(), name: id.into() })
}

fn react(s: &AppState, who: &str, chat: &str, msg: &str, emoji: &str) -> impl std::future::Future<Output = ApiResult<Json<ByMessage>>> {
    toggle(State(s.clone()), user(who), Path((chat.into(), msg.into())), Json(Body { emoji: emoji.into() }))
}

#[test]
fn an_emoji_is_short_and_more_than_letters() {
    for ok in ["👍", "❤️", "🇳🇱", "👨‍👩‍👧", "🦦"] {
        assert!(valid(ok), "{ok}");
    }
    for bad in ["", "ok", "1", "a b", "👍 👍", "x\n", &"👍".repeat(9)] {
        assert!(!valid(bad), "{bad:?}");
    }
}

#[tokio::test]
async fn the_same_reaction_twice_takes_it_back_and_counts_are_per_person() {
    let s = state().await;
    let Json(a) = react(&s, "u1", "c1", "m1", "👍").await.unwrap();
    assert_eq!(a["m1"], vec![Reaction { emoji: "👍".into(), count: 1, mine: true }]);
    let Json(b) = react(&s, "u1", "c1", "m1", "🎉").await.unwrap();
    assert_eq!(b["m1"].iter().map(|r| r.emoji.as_str()).collect::<Vec<_>>(), ["👍", "🎉"], "in the order they were given");
    let Json(c) = react(&s, "u1", "c1", "m1", "👍").await.unwrap();
    assert_eq!(c["m1"], vec![Reaction { emoji: "🎉".into(), count: 1, mine: true }], "again = taken back");
    let Json(d) = react(&s, "u1", "c1", "m1", "🎉").await.unwrap();
    assert!(d.is_empty(), "no reactions left, no entry");
}

#[tokio::test]
async fn others_see_and_count_them_but_only_who_can_read_the_chat_may_react() {
    let s = state().await;
    react(&s, "u1", "c1", "m1", "👍").await.unwrap();
    // u2 owns another chat only: it is not found for them (not "forbidden": the chat is not theirs to know about).
    assert!(react(&s, "u2", "c1", "m1", "👍").await.is_err());
    assert!(list(State(s.clone()), user("u2"), Path("c1".into())).await.is_err());
    // A message of another chat is not found under this one.
    assert!(react(&s, "u1", "c1", "m2", "👍").await.is_err());
    // A bad emoji is refused.
    assert!(react(&s, "u1", "c1", "m1", "thumbs up").await.is_err());
    let Json(all) = list(State(s.clone()), user("u1"), Path("c1".into())).await.unwrap();
    assert_eq!(all["m1"][0].count, 1);
}

#[tokio::test]
async fn a_message_carries_a_limited_number_of_kinds_and_deleting_it_deletes_them() {
    let s = state().await;
    for i in 0..MAX_KINDS {
        react(&s, "u1", "c1", "m1", &format!("{}", char::from_u32(0x1F600 + i as u32).unwrap())).await.unwrap();
    }
    assert!(react(&s, "u1", "c1", "m1", "🦦").await.is_err(), "one kind too many");
    sqlx::query("DELETE FROM messages WHERE id = 'm1'").execute(&s.db).await.unwrap();
    let (left,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM message_reactions").fetch_one(&s.db).await.unwrap();
    assert_eq!(left, 0);
}
