use super::*;

async fn state(cfg: &str) -> AppState {
    let opts = sqlx::sqlite::SqliteConnectOptions::new().in_memory(true).foreign_keys(true);
    let db = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(opts).await.unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    sqlx::query("INSERT INTO users (id, name, password_hash, created_at, is_admin, first_start) VALUES ('a','ada','x','2026',1,1), ('u','bob','x','2026',0,1)").execute(&db).await.unwrap();
    AppState::for_tests(toml::from_str(cfg).unwrap(), db)
}

/// A model server on this computer.
async fn models() -> String {
    let app = axum::Router::new().route("/v1/models", axum::routing::get(|| async { Json(json!({ "data": [{ "id": "qwen3.5:9b" }, { "id": "nomic-embed-text" }] })) }));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await });
    format!("[[provider]]\nid = \"mine\"\nname = \"Mine\"\nkind = \"openai-compatible\"\nbase_url = \"http://{at}/v1\"\nlocal = true\n")
}

fn user(id: &str) -> Extension<User> {
    Extension(User { id: id.into(), name: id.into() })
}

fn picked(server: &str, model: &str) -> Json<Pick> {
    Json(Pick { server: Some(server.into()), model: Some(model.into()) })
}

#[test]
fn a_place_that_is_a_provider_already_is_not_asked_twice() {
    let all = places(&[]);
    assert_eq!(all.len(), KNOWN.len() * HOSTS.len());
    let mine = candidate("my-own", "Ollama", "host.docker.internal", 11434);
    let list = places(std::slice::from_ref(&mine));
    assert!(list[0].1 && list[0].0.id == "my-own");
    assert!(!list.iter().any(|(p, _)| p.id == "ollama"));
    // A cloud provider is not on this computer.
    assert!(!places(&[ProviderConfig { local: false, ..mine }]).iter().any(|(_, known)| *known));
}

#[tokio::test]
async fn one_model_fills_every_role() {
    let s = state(&models().await).await;
    let Json(v) = get(State(s.clone()), user("a")).await.unwrap();
    let mine = v["servers"].as_array().unwrap().iter().find(|x| x["id"] == "mine").unwrap().clone();
    assert_eq!(mine["models"], json!(["qwen3.5:9b"]), "a model that makes vectors can't talk");
    assert!(pick(State(s.clone()), user("a"), picked("mine", "gone")).await.is_err());
    assert!(pick(State(s.clone()), user("a"), picked("http://evil.example", "qwen3.5:9b")).await.is_err());
    assert_eq!(pick(State(s.clone()), user("a"), picked("mine", "qwen3.5:9b")).await.unwrap(), StatusCode::NO_CONTENT);
    let roles = crate::api::user_roles(&s, "a").await.unwrap();
    assert_eq!(roles.len(), 4);
    assert!(roles.iter().all(|r| r.provider_id == "mine" && r.model_id == "qwen3.5:9b"));
    assert_eq!(sqlx::query_scalar::<_, i64>("SELECT first_start FROM users WHERE id = 'a'").fetch_one(&s.db).await.unwrap(), 0);
}

#[tokio::test]
async fn a_found_server_leaves_another_one_with_its_name_alone() {
    assert_eq!(free_id("ollama", &["ovms".into()]), "ollama");
    assert_eq!(free_id("ollama", &["ollama".into(), "ollama-2".into()]), "ollama-3");
    let s = state("[[provider]]\nid = \"ollama\"\nname = \"Elsewhere\"\nkind = \"openai-compatible\"\nbase_url = \"http://192.0.2.1/v1\"\n").await;
    let found = Found { provider: candidate("ollama", "Ollama", "localhost", 11434), known: false, models: vec!["m".into()] };
    use_it(&s, "a", &found, "m").await.unwrap();
    assert!(crate::api::user_roles(&s, "a").await.unwrap().iter().all(|r| r.provider_id == "ollama-2"));
    assert_eq!(s.provider("ollama").unwrap().base_url, "http://192.0.2.1/v1");
}

#[tokio::test]
async fn skipping_changes_no_role_and_others_may_not_look() {
    let s = state("").await;
    assert!(get(State(s.clone()), user("u")).await.is_err());
    pick(State(s.clone()), user("a"), Json(Pick { server: None, model: None })).await.unwrap();
    assert!(crate::api::user_roles(&s, "a").await.unwrap().is_empty());
}
