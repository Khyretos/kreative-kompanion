//! A task's own copy shares one list of set-aside work ("stash") with the user's own folder: a `git stash pop` in
//! the copy takes what the user set aside. It reads what a model types; it is no shell parser.

/// What the model reads, and the user on the step's card.
pub const NO_STASH: &str = "`git stash` can't be used in a task's own copy: its list is shared with your project folder, so it could take or remove what is set aside there. \
     Nothing was run. Keep the change where it is, or commit it on this branch.";

/// Whether a shell command runs `git stash` (any form of it).
pub fn uses_stash(command: &str) -> bool {
    let (parts, inner) = split(command);
    parts.iter().any(|p| part_stashes(p)) || inner.iter().any(|c| uses_stash(c))
}

fn part_stashes(words: &[String]) -> bool {
    // What may stand before the program: VAR=x, words of the shell itself, and programs that start another one.
    const SHELL_WORDS: [&str; 8] = ["then", "do", "else", "elif", "if", "while", "until", "!"];
    const STARTERS: [&str; 9] = ["sudo", "env", "command", "exec", "time", "nohup", "timeout", "nice", "xargs"];
    let mut rest = words;
    while let Some(w) = rest.first() {
        let set = !w.starts_with('-') && w.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        if !set && !SHELL_WORDS.contains(&w.as_str()) {
            break;
        }
        rest = &rest[1..];
    }
    if rest.first().is_some_and(|w| STARTERS.contains(&name(w))) {
        let Some(at) = rest.iter().position(|w| name(w) == "git" || is_shell(w)) else { return false };
        rest = &rest[at..];
    }
    let Some((program, args)) = rest.split_first() else { return false };
    if program == "eval" {
        return uses_stash(&args.join(" "));
    }
    if is_shell(program) {
        // bash -c "…", also -lc.
        let script = args.iter().position(|a| a.starts_with('-') && !a.starts_with("--") && a.ends_with('c'));
        return script.and_then(|i| args.get(i + 1)).is_some_and(|c| uses_stash(c));
    }
    name(program) == "git" && git_command(args) == Some("stash")
}

/// The last part of a program's path, without ".exe".
fn name(word: &str) -> &str {
    let last = word.rsplit(['/', '\\']).next().unwrap_or(word);
    last.strip_suffix(".exe").unwrap_or(last)
}

fn is_shell(word: &str) -> bool {
    matches!(name(word), "sh" | "bash" | "zsh" | "dash" | "ksh" | "fish" | "pwsh" | "powershell")
}

/// Git's own command after its general options (`git -C x -c a=b stash`).
fn git_command(args: &[String]) -> Option<&str> {
    let mut i = 0;
    while let Some(a) = args.get(i) {
        match a.as_str() {
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--config-env" | "--exec-path" => i += 2,
            a if a.starts_with('-') => i += 1,
            a => return Some(a),
        }
    }
    None
}

/// The words of each simple command, quotes taken off, and the `$(…)` texts that stand inside double quotes.
fn split(command: &str) -> (Vec<Vec<String>>, Vec<String>) {
    let (mut parts, mut inner) = (vec![Vec::new()], Vec::new());
    let mut word: Option<String> = None;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                let w = word.get_or_insert_default();
                w.extend(chars.by_ref().take_while(|c| *c != '\''));
            }
            '"' => {
                let mut text = String::new();
                // Where a command inside the quotes starts; with a backslash before it, it is only text.
                let mut starts: Option<usize> = None;
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => {
                            text.extend(chars.next());
                            continue;
                        }
                        '`' => _ = starts.get_or_insert(text.len() + 1),
                        '$' if chars.peek() == Some(&'(') => _ = starts.get_or_insert(text.len() + 2),
                        _ => {}
                    }
                    text.push(c);
                }
                if let Some(at) = starts {
                    inner.push(text[at..].to_string());
                }
                word.get_or_insert_default().push_str(&text);
            }
            '\\' => match chars.next() {
                Some('\n') | None => {}
                Some(c) => word.get_or_insert_default().push(c),
            },
            '#' if word.is_none() => while chars.next_if(|c| *c != '\n').is_some() {},
            c if ";|&\n(){}`".contains(c) => {
                parts.last_mut().unwrap().extend(word.take());
                parts.push(Vec::new());
            }
            c if c.is_whitespace() => parts.last_mut().unwrap().extend(word.take()),
            c => word.get_or_insert_default().push(c),
        }
    }
    parts.last_mut().unwrap().extend(word);
    (parts, inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_to_type_git_stash_is_seen() {
        for c in [
            "git stash", "git stash pop", "git stash list", "cd src && git stash", "git status; git stash push -m x", "git -C /w/app stash",
            "git -c user.name=a --no-pager stash drop", "FOO=1 git stash", "sudo git stash", "timeout 10 git stash", "/usr/bin/git stash", "git.exe stash",
            "bash -c 'git stash'", "bash -lc \"cd x && git stash pop\"", "eval 'git stash'", "echo \"$(git stash)\"", "x=$(git stash create)", "echo `git stash`",
            "echo \"`git stash`\"", "echo \"\\`x\\` `date` $(git stash pop)\"", "bash -c \"echo \\`git stash\\`\"",
            "(git stash)", "if true; then git stash; fi", "git \\\n  stash", "git \"stash\"", "git diff --quiet || git stash", "{ git stash; }",
        ] {
            assert!(uses_stash(c), "{c}");
        }
    }

    #[test]
    fn ordinary_work_goes_on() {
        for c in [
            "git commit -m 'explain git stash'", "git commit -am \"no more git stash\"", "git add -A && git commit -m done", "git log --grep stash", "git show HEAD:stash",
            "grep -rn 'git stash' docs", "echo git stash", "git checkout -- a.py", "git reset --hard HEAD~1", "git switch -c x", "git diff stash.py", "python3 -m unittest",
            "ls # git stash", "cat stash", "git", "", "echo 'it", "git config --get x.stash",
            "git commit -m \"explain \\`git stash\\`\"", "git commit -m \"what \\$(git stash) does\"", "echo \"$",
        ] {
            assert!(!uses_stash(c), "{c}");
        }
    }
}
