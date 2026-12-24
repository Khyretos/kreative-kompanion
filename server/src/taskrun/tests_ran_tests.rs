use super::*;

fn step(tool: &str, what: &str, state: &str, result: &str) -> Step {
    let (path, command) = if tool == "shell" { (None, Some(what.to_string())) } else { (Some(what.to_string()), None) };
    (Some(tool.into()), path, command, state.into(), Some(result.into()))
}

const BROKEN: &str = "======\nERROR: test_discounted (test_prices.Prices.test_discounted)\n------\nNameError: name 'discounted' is not defined\n\nRan 3 tests in 0.006s\n\nFAILED (errors=1)\nexit: 1";

#[test]
fn test_commands_are_known_and_others_are_not() {
    for c in [
        "pytest -q", "python3 -m pytest test_prices.py -v", "python -m unittest test_prices.py", "py -3 -m pytest", "python3 test_prices.py", "cd web && npm test", "npm run test:unit",
        "cargo test --test x", "cargo +nightly nextest run", "go test ./...", "npx vitest run a.test.ts", "CI=1 pnpm test", "./gradlew test", "uv run pytest", "node --test", "make check",
        "C:\\py\\python.exe -m pytest", "timeout 60 pytest",
    ] {
        assert!(is_test_command(c), "{c}");
    }
    for c in ["git diff", "cat test_prices.py", "python3 -c \"from prices import total\"", "npm install jest", "cargo build", "ls tests", "go build", "npm run build", "echo pytest", "pip install pytest"] {
        assert!(!is_test_command(c), "{c}");
    }
}

#[test]
fn files_with_tests_are_told_from_their_data() {
    for f in ["/w/test_prices.py", "tests/route.rs", "a/route.test.mts", "x.spec.tsx", r"C:\w\tests\a.py", "PricesTest.java", "price_test.go"] {
        assert!(is_test_file(f), "{f}");
    }
    for f in ["prices.py", "tests/data.json", "latest.py", "README.md", "contest.rs"] {
        assert!(!is_test_file(f), "{f}");
    }
}

#[test]
fn the_failing_test_is_named() {
    assert_eq!(failed_names(BROKEN), ["test_discounted"]);
    assert_eq!(failed_names("FAILED test_prices.py::Prices::test_total - AssertionError: 5\nFAILED test_prices.py::test_b"), ["test_total", "test_b"]);
    assert_eq!(failed_names("test a::adds ... ok\ntest a::takes_off ... FAILED"), ["a::takes_off"]);
    assert_eq!(failed_names("--- FAIL: TestPrices (0.00s)"), ["TestPrices"]);
    assert_eq!(failed_names("  ✕ rounds the price (3 ms)\n  ✓ adds"), ["rounds the price"]);
    assert_eq!(failed_names("not ok 2 - takes off"), ["takes off"]);
    assert_eq!(failed_names("ERROR: could not open file\nOK"), Vec::<String>::new());
}

#[test]
fn only_what_ran_after_the_last_change_counts() {
    let cmd = "python3 -m unittest test_prices.py";
    let edit = || step("edit_file", "/w/prices.py", "done", "ok");
    assert_eq!(since_last_change(&[]), Tests::NoneRan);
    assert_eq!(since_last_change(&[edit(), step("shell", "git diff", "done", "exit: 0")]), Tests::NoneRan);
    assert_eq!(since_last_change(&[edit(), step("shell", cmd, "done", "OK\nexit: 0")]), Tests::Passed);
    assert_eq!(since_last_change(&[step("shell", cmd, "done", "OK\nexit: 0"), edit()]), Tests::NoneRan, "the file changed after the test");
    let failed = since_last_change(&[edit(), step("shell", cmd, "done", BROKEN)]);
    assert_eq!(failed.kept(), "failed");
    assert_eq!(failed.why().unwrap(), "the test `test_discounted` fails");
    assert!(failed.said().contains("NameError"));
    assert_eq!(since_last_change(&[step("shell", cmd, "done", BROKEN), step("shell", cmd, "done", "OK\nexit: 0")]), Tests::Passed, "the newest try of the same command");
    assert_eq!(since_last_change(&[step("shell", cmd, "done", BROKEN), step("shell", "pytest test_b.py", "done", "1 passed\nexit: 0")]).kept(), "failed", "another command does not make up for it");
}

#[test]
fn a_test_that_did_not_run_is_never_called_passed_or_failed() {
    for (cmd, state, out) in [
        ("python3 -m pytest test_a.py", "done", "/usr/bin/python3: No module named pytest\nexit: 1"),
        ("python3 -m unittest", "done", "Ran 0 tests in 0.000s\n\nNO TESTS RAN\nexit: 5"),
        ("pytest", "denied", ""),
        ("pytest", "refused", "no rights"),
        ("pytest -q | tail -3", "done", "3 passed\nexit: 0"),
    ] {
        assert_eq!(since_last_change(&[step("shell", cmd, state, out)]), Tests::NoneRan, "{cmd}: {out}");
    }
    assert_eq!(since_last_change(&[step("shell", "pytest | tail -3", "done", "FAILED a.py::test_x - No\nexit: 0")]).kept(), "failed", "the pipe hides the exit code, not the words");
}

#[test]
fn the_tasks_own_tests_are_the_test_files_it_changed() {
    let steps = [
        step("edit_file", "/w/prices.py", "done", ""),
        step("edit_file", "/w/test_prices.py", "done", ""),
        step("write_file", "/w/test_prices.py", "done", ""),
        step("write_file", "/w/test_no.py", "refused", ""),
    ];
    assert_eq!(own_tests(&steps), ["/w/test_prices.py"]);
}

#[test]
fn the_words_for_the_user_claim_nothing_that_is_not_known() {
    assert_eq!(words(Some("none")), " No tests ran.");
    assert_eq!(words(Some("passed")), " The tests passed.");
    assert_eq!(words(None), "");
}
