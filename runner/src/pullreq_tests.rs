use super::*;
use std::io::Read;
use std::net::TcpListener;

/// A site that gives these answers one after the other; gives its address, and what it was asked.
fn site(answers: Vec<(u16, String)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", l.local_addr().unwrap());
    let here = at.clone();
    let t = std::thread::spawn(move || {
        answers.into_iter().map(|(code, body)| {
            let (mut c, _) = l.accept().unwrap();
            let (mut got, mut buf) = (Vec::new(), [0u8; 4096]);
            loop {
                let n = c.read(&mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got).to_string();
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let len = head.lines().find_map(|h| h.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())).unwrap_or(0);
                    if body.len() >= len || n == 0 {
                        break;
                    }
                }
            }
            let body = body.replace("SITE", &here);
            write!(c, "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            String::from_utf8_lossy(&got).to_string()
        }).collect()
    });
    (at, t)
}

fn ask<'a>(site: &'a str) -> Ask<'a> {
    Ask { site, repo: "ada/app", base: "main", branch: "kompanion/t1", title: "Add x", body: "Why" }
}

#[test]
fn github_has_an_address_of_its_own_and_the_rest_is_forgejo() {
    assert_eq!(api(&ask("https://github.com")), "https://api.github.com/repos/ada/app/pulls");
    assert_eq!(api(&ask("https://git.example.com:3000")), "https://git.example.com:3000/api/v1/repos/ada/app/pulls");
}

#[test]
fn a_new_pull_request_gives_its_address() {
    let (at, t) = site(vec![(201, r#"{"html_url":"SITE/ada/app/pulls/7"}"#.into())]);
    let a = ask(&at);
    assert_eq!(send(&a, &api(&a), "Basic x").unwrap(), format!("{at}/ada/app/pulls/7"));
    let got = t.join().unwrap().remove(0);
    assert!(got.starts_with("POST /api/v1/repos/ada/app/pulls "), "{got}");
    assert!(got.to_lowercase().contains("authorization: basic x"));
    let body: Value = serde_json::from_str(got.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(body, json!({"title": "Add x", "body": "Why", "head": "kompanion/t1", "base": "main"}));
}

#[test]
fn an_open_pull_request_for_the_branch_is_used_again() {
    let (at, t) = site(vec![(409, r#"{"message":"exists"}"#.into()), (200, r#"[{"head":{"ref":"other"},"html_url":"SITE/ada/app/pulls/1"},{"head":{"ref":"kompanion/t1"},"html_url":"SITE/ada/app/pulls/2"}]"#.into())]);
    let a = ask(&at);
    assert_eq!(send(&a, &api(&a), "Basic x").unwrap(), format!("{at}/ada/app/pulls/2"));
    t.join().unwrap();
}

#[test]
fn an_open_pull_request_on_a_later_page_is_found_and_none_ends_the_search() {
    let other = r#"[{"head":{"ref":"other"},"html_url":"SITE/ada/app/pulls/9"}]"#;
    let mine = r#"[{"head":{"ref":"kompanion/t1"},"html_url":"SITE/ada/app/pulls/2"}]"#;
    let (at, t) = site(vec![(422, "{}".into()), (200, other.into()), (200, mine.into())]);
    let a = ask(&at);
    assert_eq!(send(&a, &api(&a), "Basic x").unwrap(), format!("{at}/ada/app/pulls/2"));
    assert!(t.join().unwrap()[2].contains("page=2 "));
    let (at, t) = site(vec![(422, r#"{"message":"no commits"}"#.into()), (200, other.into()), (200, "[]".into())]);
    let a = ask(&at);
    assert_eq!(send(&a, &api(&a), "Basic x").unwrap_err(), "the site answered 422: no commits");
    t.join().unwrap();
}

#[test]
fn a_no_says_why_and_an_address_elsewhere_is_not_shown() {
    for (code, body, want) in [
        (403, r#"{"message":"token abc"}"#, "the login that git has here may not make pull requests"),
        (404, r#"{"message":"not found"}"#, "the site answered 404: not found"),
        (500, "oops", "the site answered 500"),
        (302, "{}", "the site answered 302"),
        (201, r#"{"html_url":"https://evil.example/x"}"#, "the site gave no address for the pull request"),
    ] {
        let (at, t) = site(vec![(code, body.into())]);
        let a = ask(&at);
        assert_eq!(send(&a, &api(&a), "Basic x").unwrap_err(), want);
        t.join().unwrap();
    }
}
