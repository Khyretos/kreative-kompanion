use super::*;
use serde_json::json;

fn at(v: serde_json::Value) -> Option<(String, String, String)> {
    read(&v).map(|n| (n.text, n.file, n.quote))
}
fn s(a: &str, b: &str, c: &str) -> Option<(String, String, String)> {
    Some((a.into(), b.into(), c.into()))
}

#[test]
fn a_finding_is_a_sentence_or_an_object() {
    assert_eq!(at(json!("  Add a test. ")), s("Add a test.", "", ""));
    assert_eq!(at(json!({"file": " src/a.rs ", "quote": "  let x = 1;", "text": " Name it. "})), s("Name it.", "src/a.rs", "let x = 1;"));
    assert_eq!(at(json!({"text": "Name it.", "file": null, "quote": 7})), s("Name it.", "", ""));
}

#[test]
fn other_names_for_the_text_are_read_too() {
    for k in ["finding", "message", "comment"] {
        assert_eq!(at(json!({k: "Name it.", "file": "a.rs"})), s("Name it.", "a.rs", ""), "{k}");
    }
    assert_eq!(at(json!({"message": "no", "text": "yes"})), s("yes", "", ""));
}

#[test]
fn nothing_said_is_no_finding() {
    for v in [json!(""), json!("  "), json!({"file": "a.rs", "text": " "}), json!({}), json!(3), json!(null), json!(["x"])] {
        assert_eq!(at(v.clone()), None, "{v}");
    }
}

#[test]
fn long_ones_are_cut_and_a_quote_is_one_line() {
    let n = read(&json!({"text": "é".repeat(3000), "file": "f".repeat(900), "quote": format!("first\nsecond {}", "x".repeat(900))})).unwrap();
    assert_eq!((n.text.chars().count(), n.file.chars().count(), n.quote.as_str()), (2000, 400, "first"));
    assert_eq!(read(&json!({"text": "t", "quote": "y".repeat(900)})).unwrap().quote.chars().count(), 400);
}

#[test]
fn the_worker_reads_it_as_one_line() {
    let line = |v| read(&v).unwrap().line();
    assert_eq!(line(json!("Add a test.")), "Add a test.");
    assert_eq!(line(json!({"text": "Name it.", "file": "a.rs"})), "a.rs: Name it.");
    assert_eq!(line(json!({"text": "Name it.", "file": "a.rs", "quote": "let x = 1;"})), "a.rs (`let x = 1;`): Name it.");
    assert_eq!(line(json!({"text": "Name it.", "quote": "let x = 1;"})), "`let x = 1;`: Name it.");
}

#[test]
fn what_is_kept_has_no_empty_fields_and_is_cut() {
    assert_eq!(read(&json!({"text": "Name it.", "file": "a.rs"})).unwrap().kept(), json!({"text": "Name it.", "file": "a.rs"}));
    assert_eq!(Note::said("x".repeat(9000)).kept()["text"].as_str().unwrap().len(), 2000);
    assert_eq!(Note::said("x".repeat(9000)).line().len(), 9000, "the worker gets all of a failed check");
}
