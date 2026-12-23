use super::*;

fn client() -> reqwest::Client {
    crate::llm::http_client()
}

/// The listener once per process, as in the server.
async fn up() {
    static UP: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();
    // Each test has its own runtime, so the listener gets one that stays.
    UP.get_or_init(|| async {
        std::thread::spawn(|| {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            rt.block_on(async {
                listen().await.unwrap();
                std::future::pending::<()>().await
            })
        });
        while PORT.get().is_none() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
}

async fn wait_for(machine_id: &str, hold: Duration) -> Option<Ask> {
    wait_for_run(machine_id, hold, None).await
}

fn piece(data: &'static str, end: bool) -> Part {
    Part { status: 200, kind: "text/event-stream".into(), data: Bytes::from_static(data.as_bytes()), end, broken: false }
}

#[tokio::test]
async fn a_question_goes_to_the_computers_runner_and_the_answer_comes_back_in_pieces() {
    up().await;
    let pc = tokio::spawn(async {
        let a = wait_for("pc-a", Duration::from_secs(10)).await.unwrap();
        assert_eq!((a.method.as_str(), a.path.as_str(), a.body.as_str()), ("POST", "v1/chat/completions", r#"{"model":"m"}"#));
        assert_eq!(deliver("pc-other", &a.id, 0, piece("no", true)).await, StatusCode::GONE, "another computer cannot answer");
        assert_eq!(deliver("pc-a", &a.id, 0, piece("Hel", false)).await, StatusCode::NO_CONTENT);
        assert_eq!(deliver("pc-a", &a.id, 0, piece("Hel", false)).await, StatusCode::NO_CONTENT, "a piece that was sent twice counts once");
        assert_eq!(deliver("pc-a", &a.id, 1, piece("lo", false)).await, StatusCode::NO_CONTENT);
        assert_eq!(deliver("pc-a", &a.id, 2, piece("", true)).await, StatusCode::NO_CONTENT);
        a.id
    });
    let r = client().post(format!("{}/chat/completions", base_url("pc-a"))).bearer_auth(key()).body(r#"{"model":"m"}"#).send().await.unwrap();
    assert_eq!((r.status().as_u16(), r.headers()["content-type"].to_str().unwrap()), (200, "text/event-stream"));
    assert_eq!(r.text().await.unwrap(), "Hello");
    let id = pc.await.unwrap();
    assert_eq!(deliver("pc-a", &id, 3, piece("late", false)).await, StatusCode::GONE);
}

#[tokio::test]
async fn only_this_server_and_only_model_calls_get_through() {
    up().await;
    desk().asked.insert("pc-b".into(), Instant::now());
    let url = base_url("pc-b");
    let status = |r: reqwest::Result<reqwest::Response>| r.unwrap().status().as_u16();
    assert_eq!(status(client().get(format!("{url}/models")).send().await), 401);
    assert_eq!(status(client().get(format!("{url}/models")).bearer_auth("guess").send().await), 401);
    let root = url.trim_end_matches("/v1");
    assert_eq!(status(client().post(format!("{root}/api/pull")).bearer_auth(key()).body("{}").send().await), 404);
    assert_eq!(status(client().delete(format!("{root}/api/delete")).bearer_auth(key()).send().await), 404);
    assert!(desk().waiting.get("pc-b").is_none_or(|q| q.is_empty()), "none of these reached the computer");
}

#[tokio::test]
async fn a_computer_that_is_off_says_so_soon() {
    up().await;
    let t = Instant::now();
    let r = client().get(format!("{}/models", base_url("pc-off"))).bearer_auth(key()).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 502);
    assert!(r.text().await.unwrap().contains("is off"));
    assert!(t.elapsed() < Duration::from_secs(10), "the settings page waits 10 s for a list");
}

#[tokio::test]
async fn an_answer_nobody_waits_for_is_stopped_and_a_broken_one_is_an_error() {
    up().await;
    let pc = tokio::spawn(async {
        let a = wait_for("pc-c", Duration::from_secs(10)).await.unwrap();
        deliver("pc-c", &a.id, 0, piece("one", false)).await;
        // The one who asked goes away; one of the next pieces hears it.
        for seq in 1..200 {
            tokio::time::sleep(Duration::from_millis(20)).await;
            if deliver("pc-c", &a.id, seq, piece("more", false)).await == StatusCode::GONE {
                return true;
            }
        }
        false
    });
    let r = client().post(format!("{}/chat/completions", base_url("pc-c"))).bearer_auth(key()).body("{}").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 200);
    drop(r);
    assert!(pc.await.unwrap());

    let pc = tokio::spawn(async {
        let a = wait_for("pc-d", Duration::from_secs(10)).await.unwrap();
        deliver("pc-d", &a.id, 0, piece("half", false)).await;
        deliver("pc-d", &a.id, 1, Part { broken: true, ..piece("", false) }).await;
    });
    // The line can break before the first piece is out, or after it.
    let whole = match client().post(format!("{}/chat/completions", base_url("pc-d"))).bearer_auth(key()).body("{}").send().await {
        Ok(r) => r.text().await.is_ok(),
        Err(_) => false,
    };
    assert!(!whole, "half an answer must not look like a whole one");
    pc.await.unwrap();
}

/// A runner with no room says so: it is there, and a question that waits for it stays for the next real look.
#[tokio::test]
async fn a_busy_computer_is_still_there() {
    desk().waiting.entry("pc-e".into()).or_default().push_back(Ask { id: "q".into(), method: "GET".into(), path: "v1/models".into(), body: String::new() });
    assert!(!there("pc-e"));
    seen("pc-e", None);
    assert!(there("pc-e"));
    assert_eq!(wait_for("pc-e", Duration::from_secs(1)).await.unwrap().id, "q");
}

/// The reader is slow and the runner gives up on a piece: it is not lost, and it counts once.
#[tokio::test]
async fn a_piece_that_found_no_room_is_not_taken_for_received() {
    let (parts, mut answer) = mpsc::channel(1);
    desk().open.insert("slow".into(), Open { machine_id: "pc-f".into(), parts, next: 0, by: None });
    assert_eq!(deliver("pc-f", "slow", 0, piece("a", false)).await, StatusCode::NO_CONTENT);
    assert!(tokio::time::timeout(Duration::from_millis(50), deliver("pc-f", "slow", 1, piece("b", true))).await.is_err());
    assert_eq!(answer.recv().await.unwrap().data, "a");
    assert_eq!(deliver("pc-f", "slow", 1, piece("b", true)).await, StatusCode::NO_CONTENT);
    assert_eq!(answer.recv().await.unwrap().data, "b");
    assert_eq!(deliver("pc-f", "slow", 1, piece("b", true)).await, StatusCode::NO_CONTENT);
    assert!(answer.try_recv().is_err(), "sent twice, counted once");
    desk().open.remove("slow");
}

/// The runner starts again while it answers: the one who asked hears that at once. A question nobody took yet stays.
#[tokio::test]
async fn an_answer_ends_when_its_runner_started_again() {
    let open = |id: &str| {
        let (parts, answer) = mpsc::channel(4);
        desk().open.insert(id.into(), Open { machine_id: "pc-g".into(), parts, next: 0, by: None });
        desk().waiting.entry("pc-g".into()).or_default().push_back(Ask { id: id.into(), method: "GET".into(), path: "v1/models".into(), body: String::new() });
        answer
    };
    let (mut taken, mut later) = (open("g1"), open("g2"));
    assert_eq!(take("pc-g", Some("one")).unwrap().id, "g1");
    seen("pc-g", Some("one"));
    assert!(matches!(taken.try_recv(), Err(mpsc::error::TryRecvError::Empty)), "the same start: it goes on");
    seen("pc-g", Some("two"));
    assert!(matches!(taken.try_recv(), Err(mpsc::error::TryRecvError::Disconnected)));
    assert!(matches!(later.try_recv(), Err(mpsc::error::TryRecvError::Empty)));
    assert_eq!(take("pc-g", Some("two")).unwrap().id, "g2");
    assert!(take("pc-g", Some("one")).is_none());
    assert!(matches!(later.try_recv(), Err(mpsc::error::TryRecvError::Empty)), "a leftover of the last start ends nothing");
    desk().open.remove("g2");
}
