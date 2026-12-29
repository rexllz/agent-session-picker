use super::{
    AGENTS,
    Agent::{self, *},
    Session, safe, seconds, topic,
};
use percent_encoding::percent_decode_str;
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::{
    env,
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::Duration,
};

fn root(key: &str, default: PathBuf) -> PathBuf {
    env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or(default)
}

pub fn collect(agent: Option<Agent>, all: bool) -> Result<Vec<Session>, String> {
    let home = PathBuf::from(env::var_os("HOME").ok_or("HOME is unset")?);
    let mut rows = Vec::new();
    for a in AGENTS {
        if agent.is_some_and(|only| only != a) {
            continue;
        }
        let result = match a {
            Codex => codex(&root("CODEX_HOME", home.join(".codex")), &mut rows),
            OpenCode => database(
                a,
                &root(
                    "OPENCODE_DB",
                    root("XDG_DATA_HOME", home.join(".local/share")).join("opencode/opencode.db"),
                ),
                &mut rows,
            ),
            Agy => database(
                a,
                &home.join(".gemini/antigravity-cli/conversation_summaries.db"),
                &mut rows,
            ),
            Claude => files(
                a,
                &root("CLAUDE_CONFIG_DIR", home.join(".claude")).join("projects"),
                &mut rows,
            ),
            Grok => files(
                a,
                &root("GROK_HOME", home.join(".grok")).join("sessions"),
                &mut rows,
            ),
        };
        if let Err(e) = result {
            eprintln!("session: cannot read {} index: {e}", a.name())
        }
    }
    rows.retain(|s| (all || !s.extra) && s.valid());
    rows.sort_by(|a, b| {
        b.updated
            .cmp(&a.updated)
            .then(a.agent.cmp(&b.agent))
            .then(a.id.cmp(&b.id))
    });
    Ok(rows)
}

type Scan = Result<(), Box<dyn std::error::Error>>;

pub(super) fn codex(dir: &Path, rows: &mut Vec<Session>) -> Scan {
    if !dir.try_exists()? {
        return Ok(());
    }
    // The numeric suffix is Codex's schema generation. Use only the newest index.
    let db = fs::read_dir(dir)?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let generation = name
                .to_str()?
                .strip_prefix("state_")?
                .strip_suffix(".sqlite")?
                .parse::<u32>()
                .ok()?;
            Some((generation, entry.path()))
        })
        .max();
    if let Some((_, path)) = db {
        let start = rows.len();
        database(Codex, &path, rows)?;
        // Older databases keep the name only in the append-only thread index.
        let threads = &mut rows[start..];
        if threads.iter().any(|s| s.name.is_none())
            && let Ok(index) = File::open(dir.join("session_index.jsonl"))
        {
            let mut names = std::collections::HashMap::new();
            for line in BufReader::new(index).lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str::<Value>(&line) {
                    names.insert(
                        field(&v, "id").to_owned(),
                        saved_name(field(&v, "thread_name")),
                    );
                }
            }
            for s in threads.iter_mut().filter(|s| s.name.is_none()) {
                s.name = names.remove(&s.id).flatten();
            }
        }
    }
    Ok(())
}

pub(super) fn database(agent: Agent, path: &Path, rows: &mut Vec<Session>) -> Scan {
    if !path.try_exists()? {
        return Ok(());
    }
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.busy_timeout(Duration::from_millis(200))?;
    let sql = match agent {
        Codex => {
            let named: bool = db.query_row(
                "select exists(select 1 from pragma_table_info('threads') where name='name')",
                [],
                |r| r.get(0),
            )?;
            let name = if named { "name" } else { "null" };
            format!(
                "select id,cwd,title,updated_at,
              archived or source like '%subagent%', {name} from threads"
            )
        }
        Agy => "select conversation_id, json_extract(workspace_uris,'$[0]'),
          coalesce(nullif(title,''),preview),unixepoch(last_modified_time),non_top_level,null
          from conversation_summaries where json_valid(workspace_uris)"
            .into(),
        OpenCode => {
            let table = if db.table_exists(None, "session_v2")? {
                "session_v2"
            } else {
                "session"
            };
            format!(
                "select id,directory,title,time_updated/1000,
              parent_id is not null or time_archived is not null,null from {table}"
            )
        }
        _ => unreachable!(),
    };
    let mut stmt = db.prepare(&sql)?;
    let mut records = stmt.query([])?;
    while let Some(r) = records.next()? {
        let mut cwd = r.get::<_, Option<String>>(1)?.unwrap_or_default();
        if agent == Agy {
            cwd = cwd
                .strip_prefix("file://")
                .and_then(|uri| percent_decode_str(uri).decode_utf8().ok())
                .map(|p| p.into_owned())
                .unwrap_or_default();
        }
        rows.push(Session {
            agent,
            id: r.get(0)?,
            cwd: cwd.into(),
            title: topic(&r.get::<_, Option<String>>(2)?.unwrap_or_default()),
            updated: r.get::<_, Option<i64>>(3)?.unwrap_or_default(),
            extra: r.get(4)?,
            name: r
                .get::<_, Option<String>>(5)?
                .as_deref()
                .and_then(saved_name),
        });
    }
    Ok(())
}

fn files(agent: Agent, base: &Path, rows: &mut Vec<Session>) -> Scan {
    if !base.try_exists()? {
        return Ok(());
    }
    for project in fs::read_dir(base)?.flatten() {
        if !project.file_type()?.is_dir() {
            continue;
        }
        for entry in fs::read_dir(project.path())?.flatten() {
            let path = entry.path();
            let record = match agent {
                Claude
                    if entry.file_type()?.is_file()
                        && path.extension().is_some_and(|x| x == "jsonl") =>
                {
                    claude(&path)
                }
                Grok if entry.file_type()?.is_dir() => grok(&path.join("summary.json")),
                _ => continue,
            };
            match record {
                Ok(Some(s)) => rows.push(s),
                Ok(None) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => eprintln!("session: skipped {} record: {e}", agent.name()),
            }
        }
    }
    Ok(())
}

fn saved_name(raw: &str) -> Option<String> {
    let name = raw.trim().chars().filter(|&c| safe(c)).collect::<String>();
    (!name.is_empty()).then_some(name)
}

fn field<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

pub(super) fn grok(path: &Path) -> io::Result<Option<Session>> {
    let file = File::open(path)?;
    let updated = seconds(file.metadata()?.modified()?);
    let v: Value = serde_json::from_reader(file.take(1024 * 1024))?;
    let info = &v["info"];
    let title = ["generated_title", "session_summary", "title"]
        .iter()
        .map(|k| field(&v, k))
        .find(|s| !s.trim().is_empty())
        .unwrap_or_default();
    let extra = v["hidden"]
        .as_bool()
        .unwrap_or_else(|| field(&v, "session_kind").starts_with("subagent"));
    Ok(Some(Session {
        agent: Grok,
        name: if v["title_is_manual"] == true {
            saved_name(field(&v, "generated_title"))
        } else {
            None
        },
        id: field(info, "id").into(),
        cwd: field(info, "cwd").into(),
        title: topic(title),
        updated,
        extra,
    }))
}

// The first user message carries the project path. Claude repeats titles near
// the end. Bound reads even when a transcript contains large tool responses.
pub(super) fn claude(path: &Path) -> io::Result<Option<Session>> {
    const WINDOW: u64 = 64 * 1024;
    let mut file = File::open(path)?;
    let meta = file.metadata()?;
    let id = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let mut data = Vec::new();
    (&mut file).take(WINDOW).read_to_end(&mut data)?;
    if meta.len() > WINDOW {
        if meta.len() > 2 * WINDOW {
            file.seek(SeekFrom::End(-(WINDOW as i64)))?;
            data.push(b'\n');
        }
        file.take(WINDOW).read_to_end(&mut data)?;
    }
    let (mut cwd, mut custom, mut ai, mut prompt) =
        (String::new(), String::new(), String::new(), String::new());
    for line in data.split(|&b| b == b'\n') {
        let Ok(v) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        if v["sessionId"].as_str().is_some_and(|sid| sid != id) || v["isSidechain"] == true {
            continue;
        }
        if cwd.is_empty() {
            cwd = field(&v, "cwd").into()
        }
        match field(&v, "type") {
            "custom-title" => custom = field(&v, "customTitle").into(),
            "ai-title" => ai = field(&v, "aiTitle").into(),
            "user" if prompt.is_empty() && v["isMeta"] != true && v["isCompactSummary"] != true => {
                let content = &v["message"]["content"];
                if let Some(text) = content.as_str() {
                    prompt = text.into()
                } else if let Some(blocks) = content.as_array()
                    && let Some(text) = blocks.iter().find(|b| b["type"] == "text")
                {
                    prompt = field(text, "text").into()
                }
            }
            _ => {}
        }
    }
    if cwd.is_empty() && custom.is_empty() && ai.is_empty() && prompt.is_empty() {
        return Ok(None);
    }
    let title = [ai, prompt]
        .into_iter()
        .find(|t| !t.trim().is_empty())
        .unwrap_or_default();
    Ok(Some(Session {
        agent: Claude,
        name: saved_name(&custom),
        id,
        cwd: cwd.into(),
        title: topic(&title),
        updated: seconds(meta.modified()?),
        extra: false,
    }))
}
