//! MCP-ADD: the command line of a local program as separate words. No shell ever sees it: no variables, no `;`, no `*`.
//! (Claude wrote this after three failed model drafts.)

/// The words a shell would give for this line, with "..." and '...' and a backslash before a space or a quote.
/// Anywhere else it is a plain character, so C:\Tools\x and \\nas\tools stay as typed.
pub fn split(line: &str) -> Result<Vec<String>, String> {
    if line.len() > 4000 {
        return Err("The command is too long.".into());
    }
    if line.chars().any(|c| c.is_control() && c != '\t') {
        return Err("Write the command on one line.".into());
    }
    let mut words = Vec::new();
    let mut word: Option<String> = None; // None: between two words
    let mut quote = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, ' ' | '\t') => words.extend(word.take()),
            (None, '"' | '\'') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (None, '\\') if chars.peek().is_none() => return Err("The command ends with a backslash.".into()),
            (None, '\\') if matches!(chars.peek(), Some(' ' | '\t' | '"' | '\'')) => word.get_or_insert_default().extend(chars.next()),
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') if chars.peek() == Some(&'"') => word.get_or_insert_default().extend(chars.next()),
            _ => word.get_or_insert_default().push(c),
        }
    }
    if quote.is_some() {
        return Err("A quote in the command is not closed.".into());
    }
    words.extend(word);
    if words.first().is_none_or(|w| w.is_empty()) {
        return Err("Write the command first.".into());
    }
    Ok(words)
}

/// The words as one line that `split` reads back to the same words.
pub fn show(words: &[String]) -> String {
    let plain = |w: &String| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || "@%+=:,./-_$~".contains(c));
    // Between '...' everything is plain; a ' itself stands outside, as \'.
    let quoted = |w: &String| if w.contains(['"', '\\']) { format!("'{}'", w.replace('\'', "'\\''")) } else { format!("\"{w}\"") };
    words.iter().map(|w| if plain(w) { w.clone() } else { quoted(w) }).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
#[path = "mcp_words_tests.rs"]
mod tests;
