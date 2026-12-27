---
name: worker/rust
description: Writing Rust.
roles: [worker, reviewer]
tags: [rust, sqlx, axum, tokio]
paths: ["**/*.rs", "**/Cargo.toml"]
---
# Worker: Rust

Topic lessons are in cards of their own (processes-files, axum-api), loaded when a job needs them.

7. (2026-10-03) Traits must be in scope for their methods, e.g. `use openidconnect::OAuth2TokenResponse as _;` for `access_token()`.
10. (2026-10-03) Parsing "key: value" lines: use `split_once(':')`, never `split(':')` (PCI slots like 0000:03:00.0 contain colons); strip units like " ns" before parsing numbers.
13. Context files are for reading signatures. Never copy them into your output: write only the
    file you were asked for, and call the other modules through `use crate::...`.
14. `?` only works in functions that return `Result` or `Option`. In a function returning
    `Outcome`, use `let Some(x) = ... else { return Outcome { .. } };` or `match`.
16. Every element of a `Vec<String>` must be a `String`. Mixing `"--needed"` (a `&str`) in does not
    compile. Use a helper: `fn argv(parts: &[&str]) -> Vec<String> { parts.iter().map(|s| s.to_string()).collect() }`.
17. An edit replaces only the matched text: `content.replacen(old, new, 1)`. Never write `new`
    as the whole file; that destroys the rest of the file.
19. `Option::and_then` needs a closure that returns an `Option`. For a plain value, use `.map`
    (`fs::read_to_string(p).ok().map(|s| s.trim().to_string())`). `?` inside a closure
    only works when the closure itself returns `Option` or `Result`.
22. To iterate an `Option` or `Result` of an iterator, use `.into_iter().flatten()`
    (`fs::read_dir(p).into_iter().flatten()`). `Option<ReadDir>` has no `.flatten()`.
    Compare `&&str` with `String` by dereferencing: `list.iter().any(|a| *a == s)`.
24. Time: keep units straight. Seconds since the epoch become days with `div_euclid(86_400)`.
    Timestamps compared as strings must use one format (RFC 3339 UTC with time of day).
    Test date code with known real dates (`civil(20_729) == (2026, 10, 3)`). A clock bug
    once made every expiring grant look expired.
32. The `regex` crate has no lookahead or lookbehind. When the regex only answers yes or no, turn
    `(?=X)` into a plain group `(X)`; when the match text is used, match more and trim it in code.
40. The `time` crate parses RFC 3339 only with its "parsing" feature; `OffsetDateTime::parse` is
    missing otherwise.
46. (2026-10-05) `Instant` and `Duration` don't compare: use `start.elapsed() < limit`. Socket helpers
    write answers to the socket, not stdout, and return errors instead of panicking.
51. (2026-10-06) Slicing off quotes or brackets: check the length first (`s.len() >= 2`); a token
   that is one quote character makes `&s[1..s.len() - 1]` panic.
52. (2026-10-06) Every call to an `async fn` ends in `.await`; a match arm that returns its result
   without it hands back a future, not a String.
55. (2026-10-06) A fix round fixes only errors in the file you edit. An error in another file is
   not yours: leave unrelated code (another function, another query's binds) unchanged.
56. (2026-10-06) A type that a context file already defines is used, never defined again in your
   file: read its fields there (a `toml::Table` field is a map, not a `toml::Value`; iterate it
   directly). `as_integer()` returns `Option<i64>`, so compare with `Some(20)`, not `Some(&20)`.
   A test asserts what the spec says ("unchanged" means equal to the input), not a guess.
65. (2026-10-06) One range check for int and float parameters: a closure taking `f64`
   (`in_range(n as f64)?`), never `i64 < f64`. `Option` has no `or_insert_with`: on a JSON object
   use `as_object_mut()` and `.entry(k).or_insert_with(..)`. Bind values by reference in an sqlx
   chain (`.bind(&id)`) when they are used after the query, and build each query once, as one
   chain. A variable made inside one `.map(|..| ..)` closure does not exist in the next `.map`.
96. (2026-10-07) A nullable column read with `sqlx::query_scalar` goes into `Option<T>` with
   `.fetch_one(..)`. `.fetch_optional(..)` into `Option<T>` makes the column type `T`, so a NULL
   fails at run time (a 500), while it still compiles.
