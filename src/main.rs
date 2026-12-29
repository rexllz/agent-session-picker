//! Find local conversations and hand the terminal to their original CLI.
mod picker;
mod sources;
#[cfg(test)]
mod tests;

use serde_json::json;
use std::{
    env,
    io::{self, IsTerminal, Write},
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Command, ExitCode},
    time::{SystemTime, UNIX_EPOCH},
};

const HELP: &str =
    "session list [WORDS...] [--agent CLI] [--named] [--all] [--plain | --json | --dry-run]
session resume [CLI:]ID [--agent CLI] [--all] [--dry-run]

Type to search by topic, CLI, directory or ID. Use arrows and Enter to resume,
Esc to cancel. With no arguments, open the same picker. Redirected lists are plain.
CLI: codex, claude, agy, grok, opencode. A unique ID prefix also works.
--all      Include archived and child records from the indexes when available.
--named    Only show rows with a separate saved name (marked @).
--dry-run  Print the selected command without starting an agent.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Agent {
    Codex,
    Claude,
    Agy,
    Grok,
    OpenCode,
}
use Agent::*;
const AGENTS: [Agent; 5] = [Codex, Claude, Agy, Grok, OpenCode];

impl Agent {
    fn command(self) -> (&'static str, &'static str) {
        match self {
            Codex => ("codex", "resume"),
            Claude => ("claude", "--resume"),
            Agy => ("agy", "--conversation"),
            Grok => ("grok", "--resume"),
            OpenCode => ("opencode", "--session"),
        }
    }
    fn name(self) -> &'static str {
        self.command().0
    }
    fn parse(s: &str) -> Result<Self, String> {
        AGENTS
            .into_iter()
            .find(|a| a.name() == s)
            .ok_or_else(|| "Unknown CLI. See session --help.".into())
    }
}

#[derive(Debug)]
struct Session {
    agent: Agent,
    id: String,
    cwd: PathBuf,
    title: String,
    name: Option<String>,
    updated: i64,
    extra: bool,
}

fn safe(c: char) -> bool {
    !c.is_control()
        && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{200e}'|'\u{200f}')
}

fn topic(s: &str) -> String {
    let mut title = String::new();
    for line in s.lines().map(str::trim) {
        if line.is_empty()
            || line.starts_with("```")
            || (line.starts_with('<') && line.ends_with('>'))
        {
            continue;
        }
        for word in line.split_whitespace() {
            if !title.is_empty() {
                title.push(' ');
            }
            title.extend(word.chars().filter(|&c| safe(c)).take(160));
            if title.len() >= 480 {
                break;
            }
        }
        if !title.is_empty() {
            break;
        }
    }
    if title.is_empty() {
        return "(untitled)".into();
    }
    console::truncate_str(&title, 140, "…").into_owned()
}

impl Session {
    fn valid(&self) -> bool {
        self.id.starts_with(|c: char| c.is_ascii_alphanumeric())
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            && self.cwd.to_str().is_some_and(|s| s.chars().all(safe))
            && (self.cwd.is_absolute() || self.cwd.as_os_str().is_empty())
    }

    fn label(&self) -> String {
        format!("{}:{}", self.agent.name(), self.id)
    }
    fn display_title(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.title)
    }
    fn caption(&self) -> String {
        match &self.name {
            Some(name) => format!("@{name}"),
            None => self.title.clone(),
        }
    }
    fn search(&self) -> String {
        format!(
            "{} {} {} {}",
            self.label(),
            self.caption(),
            self.title,
            self.cwd.display()
        )
        .to_lowercase()
    }
    fn command_line(&self) -> String {
        let (cli, flag) = self.agent.command();
        let cwd = self.cwd.to_string_lossy().replace('\'', "'\\''");
        format!("cd -- '{cwd}' && {cli} {flag} {}", self.id)
    }
    fn resume(&self, dry: bool) -> Result<(), String> {
        if self.cwd.as_os_str().is_empty() {
            return Err("No saved working directory for this session.".into());
        }
        if dry {
            println!("{}", self.command_line());
            return Ok(());
        }
        if !self.cwd.is_dir() {
            return Err(format!("Missing directory: {}", self.cwd.display()));
        }
        let (cli, flag) = self.agent.command();
        let err = Command::new(cli)
            .args([flag, &self.id])
            .current_dir(&self.cwd)
            .exec();
        Err(format!(
            "Cannot start {cli} in {}: {err}",
            self.cwd.display()
        ))
    }
}

fn resolve<'a>(rows: &'a [Session], key: &str) -> Result<&'a Session, String> {
    let (agent, id) = match key.split_once(':') {
        Some((cli, id)) => (Some(Agent::parse(cli)?), id),
        None => (None, key),
    };
    if id.is_empty() {
        return Err("Expected an ID.".into());
    }
    let mut matches = rows
        .iter()
        .filter(|s| agent.is_none_or(|a| a == s.agent) && s.id.starts_with(id))
        .collect::<Vec<_>>();
    if matches.iter().any(|s| s.id == id) {
        matches.retain(|s| s.id == id)
    }
    match matches.as_slice() {
        [s] => Ok(s),
        [] => Err("Session not found. Try session list --all.".into()),
        _ => Err("Ambiguous ID. Use CLI:ID or a longer prefix.".into()),
    }
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1).peekable();
    let resume = match args.peek().map(String::as_str) {
        Some("list") | None => {
            args.next();
            false
        }
        Some("resume") => {
            args.next();
            true
        }
        Some("--help" | "-h" | "help") => {
            println!("{HELP}");
            return Ok(());
        }
        Some("--version" | "-V") => {
            println!("session {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        _ => return Err(HELP.into()),
    };
    let (mut agent, mut all, mut plain, mut json, mut dry) = (None, false, false, false, false);
    let mut words = Vec::new();
    let mut named = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--agent" => agent = Some(Agent::parse(&args.next().ok_or(HELP)?)?),
            "--all" => all = true,
            "--named" if !resume => named = true,
            "--plain" => plain = true,
            "--json" => json = true,
            "--dry-run" => dry = true,
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            _ if arg.starts_with('-') => return Err(HELP.into()),
            _ => words.push(arg),
        }
    }
    if (plain && json) || ((plain || json) && (dry || resume)) || (resume && words.len() != 1) {
        return Err(HELP.into());
    }
    let mut rows = sources::collect(agent, all)?;
    if named {
        rows.retain(|s| s.name.is_some());
    }
    if resume {
        return resolve(&rows, &words[0])?.resume(dry);
    }
    let query = words.join(" ");
    let interactive = io::stdin().is_terminal() && io::stdout().is_terminal() && !plain && !json;
    if interactive {
        if rows.is_empty() {
            eprintln!("No matching sessions.");
        } else if let Some(s) = picker::pick(&rows, query, dry).map_err(|e| e.to_string())? {
            s.resume(dry)?
        }
        return Ok(());
    }
    let filtered = picker::filter(&rows, &query);
    if dry {
        return Err("Selection needs a terminal. Use session resume ID --dry-run.".into());
    }
    if json {
        let data = filtered
            .iter()
            .map(|s| {
                json!({
                    "agent": s.agent.name(),
                    "id": s.id,
                    "cwd": s.cwd,
                    "title": s.display_title(),
                    "name": s.name,
                    "updated": s.updated,
                    "extra": s.extra
                })
            })
            .collect::<Vec<_>>();
        let mut out = io::stdout().lock();
        if let Err(e) = writeln!(out, "{}", serde_json::Value::Array(data))
            && e.kind() != io::ErrorKind::BrokenPipe
        {
            return Err(e.to_string());
        }
    } else {
        if filtered.is_empty() {
            eprintln!("No matching sessions.");
        }
        let mut out = io::stdout().lock();
        for s in filtered {
            if let Err(e) = writeln!(
                out,
                "{}\t{}\t{}{}\t{}",
                picker::age(s.updated),
                s.label(),
                if s.extra { "[extra] " } else { "" },
                s.caption(),
                s.cwd.display()
            ) {
                if e.kind() != io::ErrorKind::BrokenPipe {
                    return Err(e.to_string());
                }
                break;
            }
        }
    }
    Ok(())
}

fn seconds(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("session: {e}");
            ExitCode::FAILURE
        }
    }
}
