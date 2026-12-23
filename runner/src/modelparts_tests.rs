use super::*;
use std::io::{self, Read};

/// Gives the text in the pieces it was made of, as a model that is still writing does.
struct Pieces(Vec<io::Result<&'static str>>);
impl Read for Pieces {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.0.is_empty() {
            return Ok(0);
        }
        let s = self.0.remove(0)?;
        buf[..s.len()].copy_from_slice(s.as_bytes());
        Ok(s.len())
    }
}

#[test]
fn only_what_a_model_needs_may_be_asked() {
    for (m, p) in [("GET", "v1/models"), ("GET", "api/tags"), ("GET", "api/ps"), ("GET", "api/version"), ("POST", "v1/chat/completions"), ("POST", "v1/embeddings"), ("POST", "api/show")] {
        assert!(allowed(m, p), "{m} {p}");
    }
    for (m, p) in [("POST", "api/pull"), ("DELETE", "api/delete"), ("POST", "v1/models"), ("GET", "v1/chat/completions"), ("GET", "/v1/models"), ("GET", "v1/models/../../api/pull"), ("GET", "v1/models?x=1"), ("GET", ""), ("get", "v1/models")] {
        assert!(!allowed(m, p), "{m} {p}");
    }
}

#[test]
fn every_piece_is_sent_at_once_with_its_number_and_the_last_one_says_so() {
    let mut got = Vec::new();
    let done = pump(Pieces(vec![Ok("Hel"), Ok("lo")]), |seq, data, end| {
        got.push((seq, String::from_utf8(data.to_vec()).unwrap(), end));
        Ok(true)
    });
    assert_eq!(done, Ok(()));
    assert_eq!(got, [(0, "Hel".to_string(), false), (1, "lo".to_string(), false), (2, String::new(), true)]);
}

#[test]
fn an_empty_answer_is_one_last_piece() {
    let mut got = Vec::new();
    pump(Pieces(vec![]), |seq, data, end| { got.push((seq, data.len(), end)); Ok(true) }).unwrap();
    assert_eq!(got, [(0, 0, true)]);
}

#[test]
fn nothing_more_is_read_when_nobody_listens_any_more() {
    let mut n = 0;
    let done = pump(Pieces(vec![Ok("a"), Ok("b"), Ok("c")]), |_, _, _| { n += 1; Ok(n < 2) });
    assert_eq!((done, n), (Ok(()), 2));
}

#[test]
fn errors_come_back_as_text() {
    let e = pump(Pieces(vec![Ok("a"), Err(io::Error::other("it broke"))]), |_, _, end| { assert!(!end); Ok(true) });
    assert!(e.unwrap_err().contains("it broke"));
    assert_eq!(pump(Pieces(vec![Ok("a")]), |_, _, _| Err("no way".to_string())), Err("no way".to_string()));
    // A read that was interrupted is simply done again.
    let mut n = 0;
    pump(Pieces(vec![Err(io::ErrorKind::Interrupted.into()), Ok("a")]), |_, _, _| { n += 1; Ok(true) }).unwrap();
    assert_eq!(n, 2);
}
