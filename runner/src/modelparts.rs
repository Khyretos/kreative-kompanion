//! PC-MODELS: what may be asked of the models on this computer, and sending an answer on while it is still being written.
use std::io::{ErrorKind, Read};

pub fn allowed(method: &str, path: &str) -> bool {
    matches!(
        (method, path),
        ("GET", "v1/models")
            | ("GET", "api/tags")
            | ("GET", "api/ps")
            | ("GET", "api/version")
            | ("POST", "v1/chat/completions")
            | ("POST", "v1/embeddings")
            | ("POST", "api/show")
    )
}

pub fn pump(mut from: impl Read, mut send: impl FnMut(u64, &[u8], bool) -> Result<bool, String>) -> Result<(), String> {
    let mut buf = [0u8; 32 * 1024];
    let mut seq = 0u64;

    loop {
        match from.read(&mut buf) {
            Ok(0) => {
                send(seq, &[], true)?;
                return Ok(());
            }
            Ok(n) => {
                if !send(seq, &buf[..n], false)? {
                    return Ok(());
                }
                seq += 1;
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e.to_string()),
        }
    }
}

#[cfg(test)]
#[path = "modelparts_tests.rs"]
mod tests;
