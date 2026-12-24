//! TESTS-01: what really happened with a task's tests, read from the commands that ran and their exit codes, never from
//! what a model says about them. A task that changed test files gets exactly those run; a failing one keeps it from "done".
use super::{Run, protect};
use crate::{AppState, scheduler::{Verdict, check_verdict}};

#[derive(Debug, Clone, PartialEq)]
pub enum Tests {
    /// No test ran since the last change.
    NoneRan,
    Passed,
    /// The command, the names of the failing tests (when the output gives them) and the end of the output.
    Failed { command: String, names: Vec<String>, output: String },
}

impl Tests {
    pub fn kept(&self) -> &'static str {
        match self {
            Tests::NoneRan => "none",
            Tests::Passed => "passed",
            Tests::Failed { .. } => "failed",
        }
    }

    /// For the step of a task that needs the user: "the test `test_discounted` fails".
    pub fn why(&self) -> Option<String> {
        let Tests::Failed { command, names, .. } = self else { return None };
        Some(match names.as_slice() {
            [] => format!("the tests fail (`{}`)", command.chars().take(80).collect::<String>()),
            [one] => format!("the test `{one}` fails"),
            [one, rest @ ..] => format!("the test `{one}` and {} more fail", rest.len()),
        })
    }

    /// For the reviewer, and for the worker that has to fix it.
    pub fn said(&self) -> String {
        match self {
            Tests::NoneRan => "No tests ran.".into(),
            Tests::Passed => "The tests passed.".into(),
            Tests::Failed { command, names, output } => {
                let which = if names.is_empty() { "The tests fail".to_string() } else { format!("Failing tests: {}", names.join(", ")) };
                format!("{which}. `{command}` printed:\n{output}")
            }
        }
    }
}

/// What the screen and the messages say about the kept value; nothing when it is not known.
pub fn words(kept: Option<&str>) -> &'static str {
    match kept {
        Some("passed") => " The tests passed.",
        Some("none") => " No tests ran.",
        Some("check") => " The check passed.",
        _ => "",
    }
}

const CODE: [&str; 24] = ["rs", "py", "ts", "tsx", "js", "jsx", "mjs", "cjs", "mts", "go", "java", "kt", "cs", "rb", "php", "c", "cc", "cpp", "swift", "lua", "gd", "dart", "ex", "exs"];

/// A file with tests in it, by its name or its folder; not the data that lies beside tests.
pub fn is_test_file(path: &str) -> bool {
    let path = path.replace('\\', "/");
    let name = path.rsplit('/').next().unwrap_or("");
    let Some((stem, ext)) = name.rsplit_once('.') else { return false };
    CODE.contains(&ext)
        && (protect::is_protected(&path, &[]) || stem.ends_with(".test") || stem.ends_with(".spec") || stem.ends_with("_spec") || stem.ends_with("Test") || stem.ends_with("Tests"))
}

/// Whether a shell command runs tests: one of its parts starts a test program.
pub fn is_test_command(command: &str) -> bool {
    command.split(['\n', ';', '|', '&']).any(|part| runs_tests(&part.split_whitespace().collect::<Vec<_>>()))
}

fn runs_tests(words: &[&str]) -> bool {
    let Some((first, rest)) = words.split_first() else { return false };
    if first.contains('=') && !first.starts_with('-') {
        return runs_tests(rest); // NAME=value before the program
    }
    let name = first.trim_matches(['"', '\'']).replace('\\', "/");
    let name = name.rsplit('/').next().unwrap_or("").trim_end_matches(".exe").trim_end_matches(".cmd").trim_end_matches(".bat");
    let next = rest.iter().find(|w| !w.starts_with('-')).copied().unwrap_or("");
    match name {
        "pytest" | "py.test" | "vitest" | "jest" | "mocha" | "ava" | "phpunit" | "rspec" | "ctest" | "tox" | "nox" | "busted" => true,
        "npx" | "bunx" | "pnpx" | "env" | "time" | "nice" | "timeout" => (0..rest.len()).any(|i| runs_tests(&rest[i..])),
        "uv" | "poetry" | "pipenv" | "hatch" | "pdm" => next == "run" && (0..rest.len()).any(|i| runs_tests(&rest[i..])),
        "cargo" => rest.iter().find(|w| !w.starts_with(['-', '+'])).is_some_and(|w| matches!(*w, "test" | "t" | "nextest")),
        "go" | "dotnet" | "deno" | "swift" | "dart" | "flutter" | "mix" | "mvn" | "mvnw" | "gradle" | "gradlew" => rest.contains(&"test"),
        "npm" | "pnpm" | "yarn" | "bun" => next == "test" || next == "t" || (next == "run" && rest.iter().any(|w| w.starts_with("test"))),
        "make" | "just" => rest.iter().any(|w| matches!(*w, "test" | "tests" | "check")),
        "node" => rest.contains(&"--test") || is_test_file(next),
        _ if name == "py" || name.starts_with("python") => match rest.iter().position(|w| *w == "-m") {
            Some(i) => rest.get(i + 1).is_some_and(|m| matches!(*m, "pytest" | "unittest")),
            None => is_test_file(next),
        },
        _ => false,
    }
}

/// The names of failing tests in what the common test programs print; at most five.
pub fn failed_names(output: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in output.lines().map(str::trim) {
        let name = if let Some(x) = line.strip_prefix("FAIL: ").or_else(|| line.strip_prefix("ERROR: ")) {
            x.split_once(" (").map(|(n, _)| n) // unittest: "FAIL: test_x (test_prices.Prices.test_x)"
        } else if let Some(x) = line.strip_prefix("FAILED ").filter(|x| x.contains("::")) {
            x.split(" - ").next().and_then(|n| n.rsplit("::").next()) // pytest: "FAILED test_a.py::Prices::test_x - Name…"
        } else if let Some(x) = line.strip_prefix("test ").and_then(|x| x.strip_suffix(" ... FAILED")) {
            Some(x) // cargo test
        } else if let Some(x) = line.strip_prefix("--- FAIL: ") {
            x.split(" (").next() // go test
        } else if let Some(x) = line.strip_prefix("not ok ") {
            x.split_once(" - ").map(|(_, n)| n) // TAP
        } else if let Some(x) = ["✕ ", "× ", "✖ "].iter().find_map(|m| line.strip_prefix(m)) {
            x.split(" (").next().filter(|n| !n.starts_with("failing tests")) // jest, vitest, node
        } else {
            None
        };
        let Some(name) = name.map(str::trim).filter(|n| !n.is_empty()) else { continue };
        let name: String = name.chars().take(80).collect();
        if !names.contains(&name) && names.len() < 5 {
            names.push(name);
        }
    }
    names
}

/// The test program itself is missing or found nothing to run: that says nothing about the tests.
fn nothing_ran(output: &str) -> bool {
    let low = output.to_lowercase();
    ["no module named pytest", "no module named unittest", "command not found", "is not recognized", "no tests ran", "ran 0 tests", "no test files found", "no tests found", "missing script: \"test\""]
        .iter()
        .any(|w| low.contains(w))
}

/// One shell step's end state and output, as far as it is about tests.
fn one(command: &str, state: &str, output: &str) -> Option<Tests> {
    if !is_test_command(command) || nothing_ran(output) {
        return None;
    }
    let names = failed_names(output);
    let failed = |out: String| Some(Tests::Failed { command: command.into(), names: names.clone(), output: out });
    match check_verdict(state, output) {
        Verdict::Fail(out) => failed(out),
        // After `| tail` or `; echo` the exit code is that of the last program, so only what the tests print counts.
        Verdict::Pass if !names.is_empty() => failed(output.trim().to_string()),
        Verdict::Pass if command.contains(['|', ';']) => None,
        Verdict::Pass => Some(Tests::Passed),
        Verdict::NotRun(_) => None,
    }
}

/// A step of a run, as kept: (tool, path, command, state, result).
pub type Step = (Option<String>, Option<String>, Option<String>, String, Option<String>);

/// What the test commands since the last change of a file say; of the same command only the newest try counts.
pub fn since_last_change(steps: &[Step]) -> Tests {
    let mut newest: Vec<(&str, Tests)> = Vec::new();
    for (tool, _, command, state, result) in steps {
        match (tool.as_deref(), command.as_deref()) {
            (Some("edit_file" | "write_file"), _) if state == "done" => newest.clear(),
            (Some("shell"), Some(command)) => {
                if !protect::shell_writes(command).is_empty() {
                    newest.clear();
                }
                let Some(t) = one(command, state, result.as_deref().unwrap_or("")) else { continue };
                newest.retain(|(c, _)| *c != command);
                newest.push((command, t));
            }
            _ => {}
        }
    }
    let failed = newest.iter().find(|(_, t)| matches!(t, Tests::Failed { .. }));
    failed.or(newest.last()).map_or(Tests::NoneRan, |(_, t)| t.clone())
}

/// The test files the task changed, in all its runs: those are its own tests.
pub fn own_tests(steps: &[Step]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (tool, path, command, state, _) in steps {
        if state != "done" {
            continue;
        }
        let paths = if tool.as_deref() == Some("shell") { protect::shell_writes(command.as_deref().unwrap_or("")) } else { path.clone().into_iter().collect() };
        for p in paths {
            if is_test_file(&p) && !out.contains(&p) && out.len() < 20 {
                out.push(p);
            }
        }
    }
    out
}

pub(super) async fn steps_of(s: &AppState, r: &Run) -> Vec<Step> {
    sqlx::query_as(
        "SELECT json_extract(tool, '$.tool'), json_extract(tool, '$.path'), json_extract(tool, '$.command'), state, result FROM pc_actions
         WHERE run_id IN (SELECT id FROM runs WHERE task_id = ?) AND json_extract(tool, '$.tool') IN ('edit_file', 'write_file', 'shell')
         ORDER BY created_at, rowid",
    )
    .bind(&r.task_id)
    .fetch_all(&s.db)
    .await
    .unwrap_or_default()
}

pub(super) async fn keep(s: &AppState, r: &Run, value: &str) {
    let _ = sqlx::query("UPDATE tasks SET tests = ? WHERE id = ?").bind(value).bind(&r.task_id).execute(&s.db).await;
}

/// What the worker is asked: exactly these files, one plain command. The steps go through the same rights and cards as all
/// others, and the answer that counts is the exit code of the command.
pub fn ask(folder: &str, files: &[String]) -> String {
    format!(
        "Run the tests in exactly these files, with the shell tool in {folder}:\n{}\n\nUse one plain command, like `python3 -m unittest test_x.py`, `cargo test --test x` or \
         `npx vitest run x.test.ts`: no pipe and nothing after it. If the test program is not installed, use another one that can run them. Change no file and fix nothing. Answer with one short line.",
        files.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n")
    )
}

#[cfg(test)]
#[path = "tests_ran_tests.rs"]
mod tests_ran_tests;
