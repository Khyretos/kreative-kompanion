use super::*;
use axum::{Router, http::StatusCode, response::IntoResponse, routing::post};
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}/v1")
}

#[derive(Clone, Copy)]
enum Model {
    /// Reads the picture: answers with its colour.
    Sees,
    /// Ignores the picture and says it cannot see one.
    Blind,
    /// A server that refuses a picture in words.
    Refuses,
    /// Fails for a reason that says nothing about pictures.
    Broken,
    /// Sees red, but is wrong about green.
    OnlyRed,
}

/// A fake OpenAI-compatible chat server for `kind`; counts the requests it gets.
async fn state(kind: Model) -> (AppState, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let n = calls.clone();
    let app = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
        let n = n.clone();
        async move {
            n.fetch_add(1, Ordering::SeqCst);
            let url = body["messages"][0]["content"][0]["image_url"]["url"].as_str().unwrap_or("").to_string();
            let colour = if url.ends_with(RED_PNG) { "Red" } else if url.ends_with(GREEN_PNG) { "Green" } else { "nothing" };
            let said = match kind {
                Model::Sees => colour.to_string(),
                Model::Blind => "I cannot see any picture.".to_string(),
                Model::OnlyRed => "Red".to_string(),
                Model::Refuses => return (StatusCode::BAD_REQUEST, "Image input is not supported by this model").into_response(),
                Model::Broken => return (StatusCode::BAD_REQUEST, "the request body is not valid").into_response(),
            };
            Json(json!({ "choices": [{ "message": { "role": "assistant", "content": said }, "finish_reason": "stop" }] })).into_response()
        }
    }));
    let url = serve(app).await;
    let opts = sqlx::sqlite::SqliteConnectOptions::new().in_memory(true).foreign_keys(true);
    let db = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(opts).await.unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    sqlx::query("INSERT INTO users (id, name, password_hash, created_at, is_admin) VALUES ('a','admin','x','2026',1), ('u','user','x','2026',0)").execute(&db).await.unwrap();
    let cfg = format!("[[provider]]\nid = \"fake\"\nname = \"Fake\"\nkind = \"openai-compatible\"\nbase_url = \"{url}\"\nlocal = true\n\
                       [[provider]]\nid = \"cloud\"\nname = \"Cloud\"\nkind = \"openai-compatible\"\nbase_url = \"{url}\"\n");
    (AppState::for_tests(toml::from_str(&cfg).unwrap(), db), calls)
}

fn user(id: &str) -> User {
    User { id: id.into(), name: id.into() }
}

#[test]
fn the_name_is_only_the_last_word_and_an_alias_cannot_hide_a_model_that_was_asked() {
    // OVMS "Coder" is a Qwen3.5 with a vision encoder: the name says no.
    assert_eq!(decide(&Row::default(), "Coder"), Vision { sees: false, source: Source::Guess });
    assert_eq!(decide(&Row::default(), "qwen3.5:9b"), Vision { sees: true, source: Source::Guess });
    let asked = Row { detected: Some(true), ..Default::default() };
    assert_eq!(decide(&asked, "Coder"), Vision { sees: true, source: Source::Detected }, "what the model did beats its name");
    let told = Row { manual: Some(false), detected: Some(true), ..Default::default() };
    assert_eq!(decide(&told, "qwen3.5:9b"), Vision { sees: false, source: Source::Manual }, "the admin's word beats everything");
}

#[test]
fn a_colour_is_a_whole_word_and_only_a_clear_refusal_counts() {
    assert!(names("Red.", "red") && names("It is a solid RED square", "red") && names("green", "green"));
    assert!(!names("colored", "red") && !names("I am tired", "red") && !names("hundred", "red") && !names("", "red"));
    assert!(refuses_pictures("Fake answered 400 (the request was refused): Image input is not supported by this model"));
    assert!(refuses_pictures("this model is text-only and does not take a picture"));
    assert!(!refuses_pictures("Fake answered 400 (the request was refused): image too small"), "a bad picture is not a text-only model");
    assert!(!refuses_pictures("Fake answered 500 (the server failed)"));
    assert!(!refuses_pictures("Fake could not be reached: no answer in time"));
}

#[tokio::test]
async fn a_local_model_that_reads_the_pictures_is_found_once_whatever_its_name() {
    let (s, calls) = state(Model::Sees).await;
    assert!(!resolve(&s, "fake", "Coder").await.sees, "before it is asked, the name's guess");
    ensure(&s, "fake", "Coder").await;
    assert_eq!(resolve(&s, "fake", "Coder").await, Vision { sees: true, source: Source::Detected });
    assert_eq!(calls.load(Ordering::SeqCst), 2, "a red and a green picture");
    ensure(&s, "fake", "Coder").await;
    assert_eq!(calls.load(Ordering::SeqCst), 2, "asked once, then remembered");
    let r = row(&s.db, "fake", "Coder").await;
    assert_eq!(r.detail.as_deref(), Some("red: \"Red\"; green: \"Green\""));
}

#[tokio::test]
async fn a_model_that_does_not_see_is_found_too_and_a_broken_server_is_not_taken_for_one() {
    for (kind, sees) in [(Model::Blind, false), (Model::Refuses, false), (Model::OnlyRed, false)] {
        let (s, _) = state(kind).await;
        ensure(&s, "fake", "qwen3.5:9b").await;
        assert_eq!(resolve(&s, "fake", "qwen3.5:9b").await, Vision { sees, source: Source::Detected }, "the name says it sees; the model showed it does not");
    }
    // A server error says nothing: nothing is saved, the name decides, and the next picture asks again.
    let (s, calls) = state(Model::Broken).await;
    ensure(&s, "fake", "qwen3.5:9b").await;
    assert_eq!(resolve(&s, "fake", "qwen3.5:9b").await, Vision { sees: true, source: Source::Guess });
    let first = calls.load(Ordering::SeqCst);
    ensure(&s, "fake", "qwen3.5:9b").await;
    assert!(calls.load(Ordering::SeqCst) > first, "not remembered, so asked again");
}

#[tokio::test]
async fn a_cloud_model_is_never_asked_and_the_admins_word_ends_the_question() {
    let (s, calls) = state(Model::Sees).await;
    ensure(&s, "cloud", "some-model").await;
    assert_eq!(calls.load(Ordering::SeqCst), 0, "asking a cloud model costs credits");
    assert_eq!(resolve(&s, "cloud", "some-model").await.source, Source::Guess);
    // The admin says a local model sees pictures: it is not asked.
    let f = || Form { provider_id: "fake".into(), model_id: "Coder".into(), sees: Some(true) };
    put(State(s.clone()), Extension(user("a")), Json(f())).await.unwrap();
    ensure(&s, "fake", "Coder").await;
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(resolve(&s, "fake", "Coder").await, Vision { sees: true, source: Source::Manual });
    // Back to automatic: the model is asked when a picture comes next.
    put(State(s.clone()), Extension(user("a")), Json(Form { sees: None, ..f() })).await.unwrap();
    ensure(&s, "fake", "Coder").await;
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(resolve(&s, "fake", "Coder").await.source, Source::Detected);
}

#[tokio::test]
async fn only_an_admin_sets_it_and_the_test_button_asks_now() {
    let (s, calls) = state(Model::Sees).await;
    let f = Form { provider_id: "fake".into(), model_id: "Coder".into(), sees: Some(false) };
    assert!(put(State(s.clone()), Extension(user("u")), Json(f)).await.is_err(), "a user cannot");
    let f = |m: &str| Form { provider_id: "fake".into(), model_id: m.into(), sees: None };
    assert!(test(State(s.clone()), Extension(user("u")), Json(f("Coder"))).await.is_err());
    assert!(put(State(s.clone()), Extension(user("a")), Json(f(""))).await.is_err(), "a model is needed");
    let Json(out) = test(State(s.clone()), Extension(user("a")), Json(f("Coder"))).await.unwrap();
    assert_eq!((out["found"].as_bool(), out["picturesSees"].as_bool(), out["picturesSource"].as_str()), (Some(true), Some(true), Some("detected")));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn the_providers_list_carries_the_picture_fields() {
    let (s, _) = state(Model::Sees).await;
    ensure(&s, "fake", "Coder").await;
    let rows = rows_of(&s.db, "fake").await;
    let v = fields(rows.get("Coder").unwrap(), "Coder");
    assert_eq!((v["picturesSees"].as_bool(), v["picturesSource"].as_str(), v["picturesManual"].is_null()), (Some(true), Some("detected"), true));
    let other = fields(&rows.get("nothing").cloned().unwrap_or_default(), "claude-sonnet-5-5");
    assert_eq!((other["picturesSees"].as_bool(), other["picturesSource"].as_str()), (Some(true), Some("guess")));
}
