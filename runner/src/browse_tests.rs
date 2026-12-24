use super::*;
use serde_json::Value;

fn made(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("kk-browse-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    for f in ["beta/deep", "Alpha", ".hidden", "gamma"] {
        fs::create_dir_all(d.join(f)).unwrap();
    }
    fs::write(d.join("secret-plan.txt"), "do not show").unwrap();
    d
}

fn ask(path: &str, home: &Path) -> Value {
    serde_json::from_str(&folders(path, home).unwrap()).unwrap()
}

fn names(v: &Value) -> Vec<&str> {
    v["folders"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect()
}

#[test]
fn only_the_names_of_folders_are_told() {
    let d = made("names");
    let v = ask("", &d);
    assert_eq!(names(&v), ["Alpha", "beta", "gamma"]);
    assert!(!v.to_string().contains("secret-plan") && !v.to_string().contains("hidden"));
    assert_eq!(v["more"], false);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn each_folder_can_be_opened_and_left_again() {
    let d = made("walk");
    let v = ask("", &d);
    let beta = v["folders"][1]["path"].as_str().unwrap();
    assert!(!beta.starts_with("\\\\?\\"));
    let v2 = ask(beta, Path::new("/nowhere"));
    assert_eq!((names(&v2), &v2["path"], &v2["parent"]), (vec!["deep"], &v["folders"][1]["path"], &v["path"]));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn what_cannot_be_listed_says_why() {
    let d = made("bad");
    assert_eq!(folders(d.join("nope").to_str().unwrap(), &d).unwrap_err(), "that folder is not there");
    assert_eq!(folders(d.join("secret-plan.txt").to_str().unwrap(), &d).unwrap_err(), "that is a file, not a folder");
    assert_eq!(folders("beta", &d).unwrap_err(), "use a whole path");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_very_full_folder_is_cut_and_says_so() {
    let d = made("many");
    for i in 0..310 {
        fs::create_dir(d.join(format!("n{i:03}"))).unwrap();
    }
    let v = ask("", &d);
    assert_eq!((names(&v).len(), &v["more"]), (300, &Value::Bool(true)));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn the_top_has_no_parent_on_linux_and_the_drives_on_windows() {
    if cfg!(windows) {
        assert_eq!(ask("C:\\", Path::new("C:\\"))["parent"], "/");
        let v = ask("/", Path::new("C:\\"));
        assert!(names(&v).contains(&"C:\\") && v["parent"].is_null());
    } else {
        assert!(ask("/", Path::new("/"))["parent"].is_null());
    }
}
