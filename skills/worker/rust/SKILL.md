---
extends: worker/rust/SKILL
repos: [kreative-kompanion]
---
4. (2026-10-03) Use the helpers that exist instead of re-reading tables: `admin::load(&db)` for settings, `util::now()` for timestamps, `auth::create_session*` for sessions.
8. (2026-10-03) Errors shown to people: never pass a raw response body through. Use `llm::readable_error` (no HTML, at most 200 characters, a plain word for known GPU failures).
36. The drafting pipeline (`tools/qwen/pipeline.py`) strips code fences from whole-file answers, so
    a file with a ``` inside a string or doc comment comes back cut to a fragment. Use
    `"mode": "patch"` (search/replace blocks) for such files.
115. (2026-10-08) The prompt must say "do not add a tests module or tests": a job whose file already ends in `#[path = "x_tests.rs"] mod tests;` got a second inline `mod tests` (E0428) and a scanner with `Lines::peek` and an out-of-scope `j`, 3 fix rounds and still red; a string scanner of 30 lines is cheaper for Claude to write after the first failed draft (CHAT-05).
116. (2026-10-08) Text searches on HTML: work on `&str` with `find`/`rfind` on an
    `to_ascii_lowercase()` copy (same byte offsets) and slice the original; never compare a `&str`
    slice with a byte string (`b"<main "`) or call `is_whitespace` on a `u8` (two KNOW-02 drafts).
120. (2026-10-08) A handler that calls another handler with a body it builds (`serde_json::from_value(json!(...))`) uses that struct's serde names (`rename_all = "camelCase"`: `projectId`, not `project_id`), behind a small fn with a test that deserializes it. The web mock never runs the server, so live-check every new endpoint once (OVR-01c). The test also runs the target's validation (here `clean_description`), not only serde: the second live failure was a rejected one-line description (OVR-01d).
20. Tests call functions with exactly their signature (`&[String]`, so `&["htop".to_string()]`,
    not `vec![...]`), and only use APIs that exist. `Grants` has no `Default`; an empty
    `Grants` comes from `Grants::load` on a path that does not exist. An empty file is
    invalid JSON.
34. (2026-10-04) The deploy image builds on musl (`rust:1-alpine`). A crate with C code can build
    on glibc and fail on musl: sqlite-vec 0.1.9 uses `u_int8_t`, so the deploy broke while CI was
    green. CI's server job now uses the same image; `CFLAGS` in the Dockerfile and in build.yml map
    the BSD names to `uint8_t`/`uint16_t`/`uint64_t`. Before adding a `-sys` or C crate, build the
    Docker image (or watch the server job) once.
50. (2026-10-05) Use only crates listed in `Cargo.toml` (a made-up `glob` crate broke the build);
    reuse the module's own helpers. Skill cards are Markdown with a `---` header, never JSON.
    `?` works only in a function or closure that returns Option/Result; in a closure returning
    bool chain `.and_then(..).is_some_and(..)`. `trim_matches` takes one pattern: pass a closure
    (`|c: char| "()[]".contains(c)`). Cut strings with `strip_prefix`/`strip_suffix`, never at
    hand-counted indexes (`[12..]` for the 13-character "_model-notes/" left a "/"). When porting
    Python, its `'text'` strings become `"text"` in Rust: single quotes are one `char`.
53. (2026-10-06) A guard that should apply to some tools names them (`matches!(job["tool"].as_str(),
   Some("edit_file" | "write_file"))`), and uses the helper the prompt names, never a hand-made
   `contains`. A refusal on every tool blocked reading the files too.
104. (2026-10-07) Qwen's chat template accepts system text only as the first message: a
   `system` message added after the user's turn made OVMS answer 400. Add late context (tool
   results) to the first system message instead.
165. (2026-10-11) Write every early return in a spec's list (one dropped guard re-rolled helmet pairs that must
   keep one seed). When a `use` line grows (`use serde_json::{json, Map, Value};`), replace the old line instead of
   adding a second one (E0252 "defined multiple times").
