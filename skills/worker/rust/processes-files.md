---
extends: worker/rust/processes-files
repos: [kreative-kompanion]
---
26. File names with version dots (`kompanion-runner-0.3.1-x86_64-linux-musl`): never use
    `with_extension`, which cuts at the last dot. Build the name: `dir.join(format!("{name}.sha256"))`.
429. Calling git: one argument per item, settings as `-c`, `key=value`. A git command that fails is an error to
    pass on, never "no changes": code that deletes on "no changes" would delete work. Create folders one level
    at a time and refuse a symlink (`symlink_metadata`) before writing below a folder the user granted.
28. Use only the crates in Cargo.toml. There is no `dirs` crate in the runner: the home folder is
    `std::env::var("HOME")`. Trait methods need their trait imported: `Permissions::from_mode` needs
    `std::os::unix::fs::PermissionsExt`, `write_all` needs `std::io::Write`.
29. Know the data shape before reading it. A runner job is flat: `{"tool": "edit_file", "path": ..,
    "old": .., "new": ..}`, with no nested `args`. Read `job["path"]`, never `job["args"]["path"]`,
    and write the tests with the same flat shape.
48. (2026-10-06) When the prompt says to build on an existing function (`cards(root)` walks the
    folders), call it; never re-implement its body. A rewritten walk dropped subfolders, and a
    SEARCH text copied from your rewrite instead of the file fails to apply.
