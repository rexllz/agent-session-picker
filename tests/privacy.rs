//! Exercise the packaged CLI without reading any of the developer's agent data.
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};
use tempfile::tempdir;

fn run(home: &Path, args: &[&str]) -> String {
    let result = Command::new(env!("CARGO_BIN_EXE_session"))
        .env_clear()
        .env("HOME", home)
        .current_dir(home)
        .args(args)
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(result.stderr.is_empty());
    String::from_utf8(result.stdout).unwrap()
}

#[test]
fn named_session_can_match_its_prompt_without_exporting_it() {
    let home = tempdir().unwrap();
    let home = home.path();
    let project = home.join(".claude/projects/demo");
    fs::create_dir_all(&project).unwrap();
    let prompt = json!({
        "type": "user", "sessionId": "demo-123", "cwd": "/work/demo",
        "message": {"content": "Fictional draft to find by keyword"}
    });
    let title = json!({"type": "custom-title", "customTitle": "Design notes"});
    fs::write(
        project.join("demo-123.jsonl"),
        format!("{prompt}\n{title}\n"),
    )
    .unwrap();

    let output = run(home, &["list", "--named", "--json", "fictional"]);
    let mut rows: Vec<Value> = serde_json::from_str(&output).unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0]["updated"].is_i64());
    rows[0].as_object_mut().unwrap().remove("updated");
    assert_eq!(
        rows[0],
        json!({
            "agent": "claude", "id": "demo-123", "cwd": "/work/demo",
            "title": "Design notes", "name": "Design notes", "extra": false
        })
    );

    let plain = run(home, &["list", "--plain", "fictional"]);
    assert!(plain.contains("@Design notes"));
    assert!(!plain.contains("Fictional draft"));
    assert_eq!(
        run(home, &["resume", "claude:demo", "--dry-run"]),
        "cd -- '/work/demo' && claude --resume demo-123\n"
    );
}

#[test]
fn listing_an_empty_home_leaves_it_empty() {
    let home = tempdir().unwrap();
    assert_eq!(run(home.path(), &["list", "--json"]), "[]\n");
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
}
