use super::{Session, safe, seconds};
use console::{Key, Term, truncate_str};
use std::{io, time::SystemTime};

pub fn age(updated: i64) -> String {
    let t = seconds(SystemTime::now()).saturating_sub(updated);
    match t {
        ..60 => "now".into(),
        60..3600 => format!("{}m", t / 60),
        3600..86400 => format!("{}h", t / 3600),
        _ => format!("{}d", t / 86400),
    }
}

pub fn filter<'a>(rows: &'a [Session], query: &str) -> Vec<&'a Session> {
    let lower = query.to_lowercase();
    rows.iter()
        .filter(|s| {
            let text = s.search();
            lower.split_whitespace().all(|w| text.contains(w))
        })
        .collect()
}

fn line(term: &Term, width: usize, text: &str) -> io::Result<()> {
    term.write_line(&truncate_str(text, width, "…"))
}

pub fn pick(rows: &[Session], mut query: String, dry: bool) -> io::Result<Option<&Session>> {
    let term = Term::buffered_stdout();
    let action = if dry { "print command" } else { "resume" };
    query.retain(safe);
    let mut selected = 0usize;
    loop {
        let hits = filter(rows, &query);
        let (height, width) = term.size();
        let width = usize::from(width).saturating_sub(1).max(1);
        let page = usize::from(height).saturating_sub(6).clamp(1, 14);
        let start = selected / page * page;
        let count = (hits.len() - start).min(page);
        line(
            &term,
            width,
            &format!(
                "Sessions  {}/{}   ↑↓ move   Enter {action}   Esc cancel",
                hits.len(),
                rows.len()
            ),
        )?;
        line(&term, width, &format!("Search › {query}"))?;
        for (i, s) in hits.iter().enumerate().skip(start).take(count) {
            let cursor = if i == selected { "›" } else { " " };
            let id = &s.id[..s.id.len().min(8)];
            let label = if s.extra { "*" } else { " " };
            let row = if width < 52 {
                format!("{cursor} {:8}{label} {}", s.agent.name(), s.caption())
            } else {
                format!(
                    "{cursor} {:>4}  {:8} {id:8}{label} {}",
                    age(s.updated),
                    s.agent.name(),
                    s.caption()
                )
            };
            let row = truncate_str(&row, width, "…");
            if i == selected && term.features().colors_supported() {
                term.write_line(&format!("\x1b[1;36m{row}\x1b[0m"))?;
            } else {
                term.write_line(&row)?
            }
        }
        if let Some(s) = hits.get(selected) {
            let (cli, flag) = s.agent.command();
            line(&term, width, &format!("  $ {cli} {flag} {}", s.id))?;
            let dir = if s.cwd.as_os_str().is_empty() {
                "(unknown directory)".into()
            } else {
                s.cwd.display().to_string()
            };
            line(&term, width, &format!("  {dir}"))?;
        } else {
            line(
                &term,
                width,
                "No matches. Backspace to edit, Ctrl+U to clear.",
            )?;
            term.write_line("")?;
        }
        term.flush()?;
        let key = term.read_key_raw();
        term.clear_last_lines(count + 4)?;
        term.flush()?;
        let last = hits.len().saturating_sub(1);
        match key? {
            Key::Escape | Key::CtrlC => return Ok(None),
            Key::Enter if !hits.is_empty() => return Ok(Some(hits[selected])),
            Key::ArrowUp | Key::BackTab => selected = selected.checked_sub(1).unwrap_or(last),
            Key::ArrowDown | Key::Tab => selected = if selected >= last { 0 } else { selected + 1 },
            Key::PageUp => selected = selected.saturating_sub(page),
            Key::PageDown => selected = (selected + page).min(last),
            Key::Home => selected = 0,
            Key::End => selected = last,
            Key::Backspace => {
                query.pop();
                selected = 0
            }
            Key::Char('\x15') => {
                query.clear();
                selected = 0
            }
            Key::Char(c) if safe(c) => {
                query.push(c);
                selected = 0
            }
            _ => {}
        }
    }
}
