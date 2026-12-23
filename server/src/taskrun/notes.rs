//! What the reviewer said about one spot: a sentence, or an object that quotes the line it is about (REVIEW-01).
//! (Claude finished this after three failed model drafts.)
use serde_json::{Value, json};

const TEXT: usize = 2000;
const PLACE: usize = 400;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Note {
    pub text: String,
    pub file: String,
    pub quote: String,
}

fn cut(s: &str, max: usize) -> String {
    s.trim().chars().take(max).collect()
}

pub fn read(v: &Value) -> Option<Note> {
    let field = |k: &str| v.get(k).and_then(Value::as_str);
    let said = v.as_str().or_else(|| ["text", "finding", "message", "comment"].iter().find_map(|k| field(k)))?;
    let quote = field("quote").unwrap_or_default().trim().lines().next().unwrap_or_default();
    let note = Note { text: cut(said, TEXT), file: cut(field("file").unwrap_or_default(), PLACE), quote: cut(quote, PLACE) };
    (!note.text.is_empty()).then_some(note)
}

impl Note {
    /// Words about the work as a whole.
    pub fn said(text: String) -> Self {
        Note { text, ..Default::default() }
    }

    /// Paths as the changes screen names them: from the project's folder. Models like to give the whole path, or one
    /// they shortened themselves ("/tmp/.../prices.py"), and then the remark finds no line to stand on.
    pub fn inside(&mut self, folder: &str) {
        let folder = folder.trim_end_matches(['/', '\\']);
        if folder.is_empty() {
            return;
        }
        for sep in ["/", "\\"] {
            let whole = format!("{folder}{sep}");
            self.text = self.text.replace(&whole, "");
            self.file = self.file.replace(&whole, "");
        }
        if let Some((_, rest)) = self.file.rsplit_once(".../").or_else(|| self.file.rsplit_once("…/")) {
            self.file = rest.to_string();
        }
    }

    /// What the worker reads.
    pub fn line(&self) -> String {
        let Note { text, file, quote } = self;
        match (file.is_empty(), quote.is_empty()) {
            (true, true) => text.clone(),
            (false, true) => format!("{file}: {text}"),
            (false, false) => format!("{file} (`{quote}`): {text}"),
            (true, false) => format!("`{quote}`: {text}"),
        }
    }

    /// What the run keeps for the changes screen, without empty fields.
    pub fn kept(&self) -> Value {
        let mut v = json!({ "text": cut(&self.text, TEXT) });
        for (k, s) in [("file", &self.file), ("quote", &self.quote)] {
            if !s.is_empty() {
                v[k] = json!(s);
            }
        }
        v
    }
}

#[cfg(test)]
#[path = "notes_tests.rs"]
mod tests;
