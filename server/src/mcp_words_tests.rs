use super::*;

fn w(line: &str) -> Vec<String> {
    split(line).unwrap()
}

#[test]
fn a_command_line_becomes_the_words_a_shell_would_give() {
    assert_eq!(w("npx -y @playwright/mcp"), ["npx", "-y", "@playwright/mcp"]);
    assert_eq!(w("  uvx   mcp-server-git\t--repository  /home/ada/app "), ["uvx", "mcp-server-git", "--repository", "/home/ada/app"]);
    assert_eq!(w(r#"run "two words" 'it''s' a"b c"d"#), ["run", "two words", "its", "ab cd"]);
    assert_eq!(w(r#"run "say \"hi\" \\ \n" a\ b"#), ["run", r#"say "hi" \\ \n"#, "a b"]);
    assert_eq!(w(r"run 'C:\Tools\x' C:/Tools/y"), ["run", r"C:\Tools\x", "C:/Tools/y"]);
    assert_eq!(w("run '' \"\""), ["run", "", ""]);
}

#[test]
fn a_windows_path_stays_as_typed() {
    let words = w(r#"C:\Tools\server.exe --root D:\work "C:\Program Files\x""#);
    assert_eq!(words, [r"C:\Tools\server.exe", "--root", r"D:\work", r"C:\Program Files\x"]);
    assert_eq!(w(&show(&words)), words);
    // A folder on the network, and what the user reads before the yes is what runs.
    let words = w(r#"\\nas\tools\server.exe "\\nas\my files\x" 'D:\it'\''s\'"#);
    assert_eq!(words, [r"\\nas\tools\server.exe", r"\\nas\my files\x", r"D:\it's\"]);
    assert_eq!(show(&words), r#"'\\nas\tools\server.exe' '\\nas\my files\x' 'D:\it'\''s\'"#);
    assert_eq!(w(&show(&words)), words);
}

#[test]
fn nothing_a_shell_would_do_more_is_done() {
    assert_eq!(w("run $HOME `id` $(id) a;b *.txt"), ["run", "$HOME", "`id`", "$(id)", "a;b", "*.txt"]);
}

#[test]
fn a_line_that_is_not_clear_is_refused() {
    for bad in ["", "   ", "run \"open", "run 'open", "run end\\", "a\nb", "a\u{0}b", "\"\" x"] {
        assert!(split(bad).is_err(), "{bad:?}");
    }
    assert!(split(&"x ".repeat(3000)).is_err(), "too long");
}

#[test]
fn shown_words_can_be_read_back() {
    assert_eq!(show(&w("npx -y @playwright/mcp")), "npx -y @playwright/mcp");
    for line in [r#"run "two words" '' it\'s "a\"b" 'x\y' $HOME"#, "a 'b c' d"] {
        let words = w(line);
        assert_eq!(w(&show(&words)), words, "{line}");
    }
    assert_eq!(show(&["run".to_string(), "two words".to_string(), String::new(), "it's".to_string()]), r#"run "two words" "" "it's""#);
}
