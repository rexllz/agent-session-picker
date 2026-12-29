use super::*;
use rusqlite::Connection;
use std::fs;
use tempfile::tempdir;

fn sample(agent: Agent, id: &str) -> Session {
    Session {
        agent,
        id: id.into(),
        cwd: "/tmp/example's project".into(),
        title: "Build a new renderer".into(),
        name: None,
        updated: 0,
        extra: false,
    }
}

#[test]
fn search_and_disambiguate() {
    let rows = [
        sample(Codex, "abc"),
        sample(Grok, "abcd"),
        sample(Claude, "abcd"),
    ];
    assert_eq!(picker::filter(&rows, "example GROK renderer").len(), 1);
    assert!(resolve(&rows, "a").is_err());
    assert!(resolve(&rows, "abcd").is_err());
    assert!(resolve(&rows, "codex:").is_err());
    assert!(resolve(&rows, "missing").is_err());
    assert_eq!(resolve(&rows, "abc").unwrap().agent, Codex);
    assert_eq!(resolve(&rows, "claude:ab").unwrap().id, "abcd");
}

#[test]
fn terminal_text_and_command_arguments() {
    assert_eq!(
        topic("\n<metadata>\n\x1b[2J  title\u{202e}\nmore"),
        "[2J title"
    );
    assert!(console::measure_text_width(&topic(&"界".repeat(300))) <= 140);
    for id in ["", "--help", "id;ls", "a\nb", "a/b", "$HOME"] {
        assert!(!sample(Grok, id).valid())
    }
    for (agent, command) in [
        (Codex, "codex resume"),
        (Claude, "claude --resume"),
        (Agy, "agy --conversation"),
        (Grok, "grok --resume"),
        (OpenCode, "opencode --session"),
    ] {
        assert_eq!(
            sample(agent, "a-b_0").command_line(),
            format!("cd -- '/tmp/example'\\''s project' && {command} a-b_0")
        );
    }
}

#[test]
fn claude_reads_both_ends_and_ignores_other_sessions() {
    let home = tempdir().unwrap();
    let path = home.path().join("x.jsonl");
    let prompt = json!({"type":"user","sessionId":"x","cwd":"/tmp/new folder","message":{"content":[{"type":"text","text":"Build a bridge"}]}});
    fs::write(&path, format!("{prompt}\n{{")).unwrap();
    assert_eq!(
        sources::claude(&path).unwrap().unwrap().title,
        "Build a bridge"
    );
    let custom = json!({"type":"custom-title","customTitle":"My bridge","sessionId":"x"});
    let ai = json!({"type":"ai-title","aiTitle":"Bridge details","sessionId":"x"});
    let foreign = json!({"type":"custom-title","customTitle":"Wrong","sessionId":"y"});
    fs::write(
        &path,
        format!(
            "{prompt}\n{}\n{custom}\n{ai}\n{foreign}\n{{",
            "x".repeat(200_000)
        ),
    )
    .unwrap();
    let row = sources::claude(&path).unwrap().unwrap();
    assert_eq!(row.display_title(), "My bridge");
    assert_eq!(row.caption(), "@My bridge");
    assert!(row.search().contains("bridge details"));
    assert_eq!(row.cwd.to_str(), Some("/tmp/new folder"));
}

#[test]
fn grok_summaries_and_hidden_sessions() {
    let home = tempdir().unwrap();
    let path = home.path().join("summary.json");
    let mut summary = json!({"info":{"id":"session-a","cwd":"/tmp"},"session_summary":"Initial prompt","session_kind":"subagent-test"});
    fs::write(&path, summary.to_string()).unwrap();
    let s = sources::grok(&path).unwrap().unwrap();
    assert_eq!(s.title, "Initial prompt");
    assert_eq!(s.id, "session-a");
    assert!(s.extra);
    summary["generated_title"] = json!("Saved title");
    summary["hidden"] = json!(false);
    fs::write(&path, summary.to_string()).unwrap();
    let s = sources::grok(&path).unwrap().unwrap();
    assert_eq!(s.title, "Saved title");
    assert!(!s.extra);
}

#[test]
fn newest_codex_index_and_named_threads() {
    let home = tempdir().unwrap();
    let mut rows = Vec::new();
    for n in [9, 10] {
        let db = Connection::open(home.path().join(format!("state_{n}.sqlite"))).unwrap();
        db.execute_batch(
            "create table threads(id,cwd,title,updated_at,archived,source);
            insert into threads values('x','/tmp','Old',20,0,'cli')",
        )
        .unwrap();
        if n == 10 {
            db.execute_batch(
                "alter table threads add column name; update threads set name='New';
                insert into threads values('y','/tmp','Child',30,0,'subagent',null)",
            )
            .unwrap();
        }
    }
    sources::database(Codex, &home.path().join("state_9.sqlite"), &mut rows).unwrap();
    assert_eq!(rows[0].title, "Old");
    rows.clear();
    sources::codex(home.path(), &mut rows).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().any(|r| r.display_title() == "New" && !r.extra));
    assert!(rows.iter().any(|r| r.title == "Child" && r.extra));
}

#[test]
fn agy_local_workspace_and_time() {
    let home = tempdir().unwrap();
    let path = home.path().join("summaries.db");
    Connection::open(&path).unwrap().execute_batch(r#"create table conversation_summaries(conversation_id,workspace_uris,title,preview,last_modified_time,non_top_level);
        insert into conversation_summaries values('xyz','["file:///tmp/test%20dir"]','','Preview','2026-01-01 00:00:00+00:00',0)"#).unwrap();
    let mut rows = Vec::new();
    sources::database(Agy, &path, &mut rows).unwrap();
    assert_eq!(rows[0].title, "Preview");
    assert_eq!(rows[0].cwd.to_str(), Some("/tmp/test dir"));
    assert_eq!(rows[0].updated, 1767225600);
}

#[test]
fn opencode_schema_variants_and_missing_files() {
    let home = tempdir().unwrap();
    for table in ["session", "session_v2"] {
        let path = home.path().join(table);
        let mut rows = Vec::new();
        sources::database(OpenCode, &path, &mut rows).unwrap();
        assert!(!path.exists());
        Connection::open(&path)
            .unwrap()
            .execute_batch(&format!(
                "create table {table}(id,directory,title,time_updated,parent_id,time_archived);
            insert into {table} values('ses_xyz','/tmp','Branch',45000,null,123)"
            ))
            .unwrap();
        sources::database(OpenCode, &path, &mut rows).unwrap();
        assert_eq!(rows[0].updated, 45);
        assert!(rows[0].extra);
    }
}

#[test]
fn codex_legacy_names_follow_the_last_index_entry() {
    let home = tempdir().unwrap();
    Connection::open(home.path().join("state_1.sqlite"))
        .unwrap()
        .execute_batch(
            "create table threads(id,cwd,title,updated_at,archived,source);
         insert into threads values('a','/tmp','Original',20,0,'cli')",
        )
        .unwrap();
    fs::write(
        home.path().join("session_index.jsonl"),
        concat!(
            "{\"id\":\"a\",\"thread_name\":\"Old\"}\n",
            "{\"id\":\"a\",\"thread_name\":\"<Current>\"}\n",
            "{"
        ),
    )
    .unwrap();
    let mut rows = Vec::new();
    sources::codex(home.path(), &mut rows).unwrap();
    assert_eq!(rows[0].caption(), "@<Current>");
    assert!(rows[0].search().contains("original"));
}

#[test]
fn grok_marks_manual_titles_only() {
    let home = tempdir().unwrap();
    let path = home.path().join("summary.json");
    for manual in [true, false] {
        let summary = json!({"info":{"id":"abc","cwd":"/tmp"},"title_is_manual":manual,"generated_title":"Grok title"});
        fs::write(&path, summary.to_string()).unwrap();
        let row = sources::grok(&path).unwrap().unwrap();
        assert_eq!(row.name.is_some(), manual);
        assert_eq!(row.display_title(), "Grok title");
    }
}
