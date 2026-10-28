use super::*;
use std::sync::{Arc, Mutex};

fn log() -> Arc<Mutex<Vec<&'static str>>> {
    Arc::new(Mutex::new(Vec::new()))
}

#[tokio::test]
async fn one_answer_runs_at_a_time_and_only_one_waits() {
    let (order, chat) = (log(), "stop-test-serial".to_string());
    let o = order.clone();
    let a = tokio::spawn(serialized(chat.clone(), async move {
        o.lock().unwrap().push("a-start");
        tokio::time::sleep(Duration::from_millis(700)).await;
        o.lock().unwrap().push("a-end");
    }));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(chat_busy(&chat), "the chat is busy while an answer runs");
    let o = order.clone();
    let b = tokio::spawn(serialized(chat.clone(), async move { o.lock().unwrap().push("b") }));
    tokio::time::sleep(Duration::from_millis(50)).await;
    let o = order.clone();
    let c = tokio::spawn(serialized(chat.clone(), async move { o.lock().unwrap().push("c") }));
    let _ = tokio::join!(a, b, c);
    assert_eq!(*order.lock().unwrap(), vec!["a-start", "a-end", "b"], "b waited for a; c was dropped (b answers the newest message)");
    assert!(!chat_busy(&chat), "the chat is free again");
}

#[tokio::test]
async fn stop_drops_the_message_that_was_waiting() {
    let (order, chat) = (log(), "stop-test-drop".to_string());
    let o = order.clone();
    let a = tokio::spawn(serialized(chat.clone(), async move {
        o.lock().unwrap().push("a");
        tokio::time::sleep(Duration::from_millis(700)).await;
    }));
    tokio::time::sleep(Duration::from_millis(100)).await;
    let o = order.clone();
    let b = tokio::spawn(serialized(chat.clone(), async move { o.lock().unwrap().push("b") }));
    tokio::time::sleep(Duration::from_millis(100)).await;
    STOPPED_CHATS.lock().unwrap().insert(chat.clone());
    let _ = tokio::join!(a, b);
    clear_stop(&chat);
    assert_eq!(*order.lock().unwrap(), vec!["a"], "after Stop the waiting message does not start an agent");
}

#[tokio::test]
async fn a_chat_is_free_when_its_answer_ends() {
    let chat = "stop-test-free".to_string();
    serialized(chat.clone(), async {}).await;
    assert!(!chat_busy(&chat));
    let o = log();
    let o2 = o.clone();
    serialized(chat, async move { o2.lock().unwrap().push("again") }).await;
    assert_eq!(*o.lock().unwrap(), vec!["again"]);
}

#[test]
fn stop_words_are_recognised_and_questions_are_not() {
    for t in ["stop", "Stop!", " please stop. ", "STOP IT", "cancel", "stoppen", "para"] {
        assert!(is_stop_word(t), "{t}");
    }
    for t in ["stop the server", "don't stop", "why did you stop?", "stopwatch", "", "go on"] {
        assert!(!is_stop_word(t), "{t}");
    }
}
