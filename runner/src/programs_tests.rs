use super::*;
use std::path::PathBuf;

fn file(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kk-programs-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d.join("programs.json")
}
fn program(id: &str) -> Program {
    Program { id: id.into(), argv: vec!["npx".into(), "-y".into(), "x".into()], folder: None, env_file: None }
}

#[test]
fn an_allowed_program_is_kept_and_found_until_it_is_forgotten() {
    let f = file("keep");
    assert_eq!(find(&f, "p1"), Err("this program is not allowed on this computer".to_string()));
    allow(&f, program("p1")).unwrap();
    allow(&f, Program { folder: Some("/home/ada".into()), ..program("p2") }).unwrap();
    assert_eq!(find(&f, "p1"), Ok(program("p1")));
    assert_eq!(find(&f, "p2").unwrap().folder.as_deref(), Some("/home/ada"));
    // The same id again replaces the old command.
    allow(&f, Program { argv: vec!["other".into()], ..program("p1") }).unwrap();
    assert_eq!(find(&f, "p1").unwrap().argv, ["other"]);
    forget(&f, "p1").unwrap();
    assert!(find(&f, "p1").is_err() && find(&f, "p2").is_ok());
    forget(&f, "p1").unwrap();
}

#[test]
fn a_program_without_a_command_or_with_a_folder_that_is_no_full_path_is_refused() {
    let f = file("bad");
    for bad in [
        Program { argv: vec![], ..program("p") },
        Program { argv: vec!["".into()], ..program("p") },
        Program { argv: vec!["a\0b".into()], ..program("p") },
        Program { folder: Some("app".into()), ..program("p") },
        Program { env_file: Some("x.env".into()), ..program("p") },
        Program { id: "".into(), ..program("p") },
    ] {
        assert!(allow(&f, bad.clone()).is_err(), "{bad:?}");
    }
    assert!(!f.exists());
}

#[test]
fn a_broken_list_allows_nothing_and_is_not_overwritten() {
    let f = file("broken");
    fs::write(&f, "{ not a list").unwrap();
    assert!(find(&f, "p1").unwrap_err().contains("programs.json"));
    assert!(allow(&f, program("p1")).is_err() && forget(&f, "p1").is_err());
    assert_eq!(fs::read_to_string(&f).unwrap(), "{ not a list");
}

#[cfg(unix)]
#[test]
fn only_the_user_can_read_the_list() {
    use std::os::unix::fs::PermissionsExt;
    let f = file("mode");
    allow(&f, program("p1")).unwrap();
    assert_eq!(fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn an_env_file_gives_names_and_values() {
    assert_eq!(env_in("# keys\nA=1\n export B = two words \nC=\"x=y\"\nD='z'\n\nbad line\n=no\nE=\n"),
        [("A", "1"), ("B", "two words"), ("C", "x=y"), ("D", "z"), ("E", "")].map(|(k, v)| (k.to_string(), v.to_string())));
}
