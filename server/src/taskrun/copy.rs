//! TREE-01: names and paths of a task's own copy (a git worktree that the runner makes at
//! `<folder>/.kompanion/worktrees/<name>`).

/// The copy's name: the task's title in plain letters, and a part of its id so two tasks never share one.
pub fn copy_name(title: &str, task_id: &str) -> String {
    let mut slug = String::new();
    for c in title.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.truncate(40);
    let slug = slug.trim_end_matches('-');
    let id: String = task_id.chars().filter(char::is_ascii_alphanumeric).take(8).collect();
    format!("{}-{}", if slug.is_empty() { "task" } else { slug }, id.to_lowercase())
}

/// Replaces whole mentions of the folder `from` with `to` in a command or a task's text.
pub fn moved(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        return text.to_string();
    }
    let edge = |c: char| c.is_whitespace() || "'\":;&|<>`,".contains(c);
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(from) {
        // Text already replaced ends with `from`'s own last part, never with an edge, so `out` is safe to look at.
        let before = rest[..at].chars().last().or_else(|| out.chars().last());
        let end = at + from.len();
        // "/home/k/app." at the end of a sentence is the folder; "/home/k/app.bak" is not.
        let after = rest[end..].trim_start_matches(['.', '!', '?']).chars().next();
        let whole = before.is_none_or(|c| edge(c) || c == '=' || c == '(') && after.is_none_or(|c| edge(c) || matches!(c, '/' | '\\' | ')'));
        out.push_str(&rest[..at]);
        out.push_str(if whole { to } else { from });
        rest = &rest[end..];
    }
    out + rest
}

/// The user's own folder, also when given the folder of a copy inside it.
pub fn users_folder(folder: &str) -> &str {
    folder.split_once("/.kompanion/worktrees/").or_else(|| folder.split_once("\\.kompanion\\worktrees\\")).map_or(folder, |(own, _)| own)
}

/// What the runner said about the copy it made or found.
#[derive(Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Copy {
    pub folder: String,
    pub branch: String,
    pub base: String,
    pub created: bool,
    pub user_open: u64,
}

/// The runner's answer: Ok(None) when the folder has no git or no commit yet.
pub fn answer(state: &str, result: &str) -> Result<Option<Copy>, String> {
    if state != "done" {
        return Err(result.trim().to_string());
    }
    if result.trim() == "none" {
        return Ok(None);
    }
    serde_json::from_str(result).map(Some).map_err(|e| format!("the computer's answer was not clear: {e}"))
}

/// What the user reads when the task starts in its copy.
pub fn started(c: &Copy) -> String {
    let what = if c.created { "I work in my own copy of the project" } else { "I go on in this task's own copy of the project" };
    let mut text = format!("{what}, on the branch `{}`. Your own files stay as they are. The copy is in `{}`.", c.branch, c.folder);
    if c.user_open > 0 {
        let files = if c.user_open == 1 { "1 file".to_string() } else { format!("{} files", c.user_open) };
        text += &format!(" You have {files} with changes that are not committed; the copy does not have those.");
    }
    text
}

#[cfg(test)]
#[path = "copy_tests.rs"]
mod tests;
