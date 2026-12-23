//! MCP-ADD: the local programs (MCP servers) the user allowed on this computer, each with its exact command. Only a
//! program from this list is ever started.
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Program {
    pub id: String,
    pub argv: Vec<String>,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub env_file: Option<String>,
}

fn load(file: &Path) -> Result<Vec<Program>, String> {
    let content = match fs::read_to_string(file) {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(format!("cannot read {}: {}", file.display(), e)),
    };
    match serde_json::from_str(&content) {
        Ok(list) => Ok(list),
        Err(_) => Err(format!("cannot read {}: invalid JSON", file.display())),
    }
}

fn save(file: &Path, list: &[Program]) -> Result<(), String> {
    let new_path = file.with_extension("new");
    let json = serde_json::to_string_pretty(list).map_err(|e| format!("cannot serialize: {}", e))?;
    fs::write(&new_path, json).map_err(|e| format!("cannot write {}: {}", new_path.display(), e))?;
    crate::platform::set_private(&new_path, false).map_err(|e| format!("cannot set permissions: {}", e))?;
    fs::rename(&new_path, file).map_err(|e| format!("cannot rename: {}", e))?;
    Ok(())
}

fn problem(p: &Program) -> Option<&'static str> {
    if p.id.is_empty() {
        return Some("the program has no id");
    }
    if p.argv.is_empty() || p.argv[0].is_empty() {
        return Some("the command is empty");
    }
    for word in &p.argv {
        if word.contains('\0') {
            return Some("the command is not valid");
        }
    }
    if let Some(folder) = &p.folder {
        if !crate::platform::is_absolute_target(folder.as_str()) {
            return Some("give the full path");
        }
    }
    if let Some(env_file) = &p.env_file {
        if !crate::platform::is_absolute_target(env_file.as_str()) {
            return Some("give the full path");
        }
    }
    None
}

pub fn allow(file: &Path, p: Program) -> Result<(), String> {
    if let Some(msg) = problem(&p) {
        return Err(msg.to_string());
    }
    let mut list = load(file)?;
    if let Some(idx) = list.iter().position(|x| x.id == p.id) {
        list[idx] = p;
    } else {
        list.push(p);
    }
    save(file, &list)
}

pub fn forget(file: &Path, id: &str) -> Result<(), String> {
    let mut list = load(file)?;
    let initial_len = list.len();
    list.retain(|p| p.id != id);
    if list.len() == initial_len {
        return Ok(());
    }
    save(file, &list)
}

pub fn find(file: &Path, id: &str) -> Result<Program, String> {
    let list = load(file)?;
    list.into_iter().find(|p| p.id == id).ok_or_else(|| "this program is not allowed on this computer".into())
}

pub fn env_in(text: &str) -> Vec<(String, String)> {
    text.lines()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.strip_prefix("export ").unwrap_or(line))
        .filter_map(|line| {
            let eq_idx = line.find('=').map(|i| i + 1)?;
            let name = line[..eq_idx - 1].trim();
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return None;
            }
            let value = line[eq_idx..].trim();
            let mut v = value.to_string();
            if v.len() >= 2 && ((v.starts_with('"') && v.ends_with('"')) || (v.starts_with('\'') && v.ends_with('\''))) {
                v = v[1..v.len() - 1].to_string();
            }
            Some((name.to_string(), v))
        })
        .collect()
}

#[cfg(test)]
#[path = "programs_tests.rs"]
mod tests;
