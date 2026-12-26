//! UNDO-01: saved points of a task's copy: its files as they were, as commits under `refs/kompanion/<name>/<number>`.
//! No branch shows them and a push does not send them.
use super::{check_name, git, git_with, guard, is_tree, top_of, with_files};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub id: String,
    pub label: String,
    /// Seconds since 1970.
    pub at: i64,
}

fn place(name: &str, id: &str) -> String {
    format!("refs/kompanion/{name}/{id}")
}

/// One plain line: it is the first line of a commit message.
fn plain(label: &str) -> String {
    let clean: String = label.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let line: String = clean.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect();
    if line.is_empty() { "Saved".into() } else { line }
}

fn tree_of(folder: &Path, name: &str, id: &str) -> Result<String, String> {
    git(folder, &["rev-parse", "--verify", "-q", &format!("{}^{{tree}}", place(name, id))])
}

/// Saves `tree` as the next point. None: the newest point has the same files.
fn keep(folder: &Path, name: &str, top: &Path, tree: &str, label: &str) -> Result<Option<Point>, String> {
    let newest = points(folder, name)?.into_iter().next();
    if let Some(p) = &newest
        && tree_of(folder, name, &p.id)? == tree
    {
        return Ok(None);
    }
    let id = newest.and_then(|p| p.id.parse::<u32>().ok()).map_or(1, |n| n + 1).to_string();
    let head = git(top, &["rev-parse", "HEAD"])?;
    let commit = git(top, &["commit-tree", tree, "-p", &head, "-m", &plain(label)])?;
    git(folder, &["update-ref", &place(name, &id), &commit, ""])?; // the empty value: it must not be there yet
    Ok(points(folder, name)?.into_iter().next())
}

/// The saved points, newest first.
pub fn points(folder: &Path, name: &str) -> Result<Vec<Point>, String> {
    check_name(name)?;
    let form = "--format=%(refname:lstrip=3)%09%(committerdate:unix)%09%(contents:subject)";
    let out = git(folder, &["for-each-ref", form, &format!("refs/kompanion/{name}/")])?;
    let mut all: Vec<(u32, Point)> = out
        .lines()
        .filter_map(|l| {
            let mut parts = l.splitn(3, '\t');
            let n: u32 = parts.next()?.parse().ok()?;
            let at = parts.next()?.parse().ok()?;
            Some((n, Point { id: n.to_string(), label: parts.next()?.to_string(), at }))
        })
        .collect();
    all.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    Ok(all.into_iter().map(|(_, p)| p).collect())
}

/// Err: git would start a program for this copy that the project's own settings name (a filter), or look into a submodule or
/// at another server, so saving needs the right to run commands. Settings of the user or the system are the user's own.
/// Hooks and the file monitor are off for every git command here.
pub fn no_programs(folder: &Path, name: &str) -> Result<(), String> {
    check_name(name)?;
    let top = top_of(folder, name);
    if !is_tree(folder, &top) {
        return Ok(()); // there is nothing to save either
    }
    let starts = |line: &str| {
        let (scope, key) = line.split_once('\t').unwrap_or(("", line));
        !matches!(scope, "system" | "global" | "command") && (key.starts_with("filter.") || key.ends_with(".promisor") || key == "extensions.partialclone")
    };
    if git(&top, &["config", "--list", "--show-scope", "--name-only"])?.lines().any(starts) {
        return Err("the Git settings of this project start other programs, and Kompanion may not run commands here".into());
    }
    if git(&top, &["ls-files", "--stage"])?.lines().any(|l| l.starts_with("160000 ")) {
        return Err("this project has Git submodules, and Kompanion may not run commands here".into());
    }
    Ok(())
}

/// Saves the copy's files as they are now. None: no copy, or nothing changed since the newest point.
pub fn save_point(folder: &Path, name: &str, label: &str) -> Result<Option<Point>, String> {
    check_name(name)?;
    let top = top_of(folder, name);
    if !is_tree(folder, &top) {
        return Ok(None);
    }
    with_files(&top, |_, tree| keep(folder, name, &top, tree, label))
}

/// Puts the copy's files back to a saved point; what is there now is saved first. The branch does not move.
pub fn restore(folder: &Path, name: &str, id: &str) -> Result<String, String> {
    check_name(name)?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err("not a saved point".into());
    }
    let top = top_of(folder, name);
    if !is_tree(folder, &top) {
        return Err("this task has no copy here".into());
    }
    let point = points(folder, name)?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or("that saved point is gone")?;
    let target = tree_of(folder, name, &point.id)?;
    guard(&top, Some(&place(name, &point.id)))?;
    with_files(&top, |index, tree| {
        let msg = format!("Before going back to: {}", point.label);
        keep(folder, name, &top, tree, &msg)?;
        // The index matches the files, so git changes only the files that differ and leaves ignored ones alone.
        git_with(&top, &["read-tree", "-m", "-u", tree, &target], Some(index))
    })?;
    // What was staged before belongs to the files that are gone now: without this the next commit would bring it back.
    git(&top, &["reset", "-q"])?;
    Ok(format!("back to: {}", point.label))
}

/// For a copy that is removed.
pub fn forget(folder: &Path, name: &str) -> Result<(), String> {
    for p in points(folder, name)? {
        let ref_path = place(name, &p.id);
        git(folder, &["update-ref", "-d", &ref_path])?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "points_tests.rs"]
mod tests;
