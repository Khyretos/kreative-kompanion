//! SOLO-01: the folders a user can pick from. Names of folders only, never of files, and nothing that is in them, so this
//! needs no grant. Only the user's own Browse button asks for it; a model has no tool for it.
use serde_json::json;
use std::fs;
use std::path::Path;

const MOST: usize = 300;

fn text(p: &Path) -> String {
    crate::platform::plain_path_str(&p.to_string_lossy())
}

fn drives() -> Vec<(String, String)> {
    let mut list = Vec::new();
    for letter in 'A'..='Z' {
        let d = format!("{letter}:\\");
        if Path::new(&d).is_dir() {
            list.push((d.clone(), d));
        }
    }
    list
}

pub fn folders(path: &str, home: &Path) -> Result<String, String> {
    let path = path.trim();
    if cfg!(windows) && path == "/" {
        return Ok(answer("/", None, drives()));
    }
    let asked = if path.is_empty() {
        home
    } else {
        Path::new(path)
    };
    if !asked.is_absolute() {
        return Err("use a whole path".into());
    }
    let at = fs::canonicalize(asked).map_err(|_| "that folder is not there".to_string())?;
    if !at.is_dir() {
        return Err("that is a file, not a folder".into());
    }
    let entries = match fs::read_dir(&at) {
        Ok(rd) => rd,
        Err(_) => return Err("that folder cannot be opened".to_string()),
    };
    let mut list = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else { continue };
        let p = entry.path();
        if p.is_dir() {
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            if !name.starts_with('.') {
                list.push((name, text(&p)));
            }
        }
    }
    list.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    let mut parent = at.parent().map(text);
    if parent.is_none() && cfg!(windows) {
        parent = Some("/".to_string());
    }
    Ok(answer(&text(&at), parent, list))
}

fn answer(path: &str, parent: Option<String>, mut list: Vec<(String, String)>) -> String {
    let more = list.len() > MOST;
    if more {
        list.truncate(MOST);
    }
    json!({
        "path": path,
        "parent": parent,
        "folders": list.iter().map(|(n, p)| json!({"name": n, "path": p})).collect::<Vec<_>>(),
        "more": more
    })
    .to_string()
}

#[cfg(test)]
#[path = "browse_tests.rs"]
mod tests;
