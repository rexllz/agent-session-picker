# Agent Session Picker

Run **`session`** to find a coding conversation and continue it in its original
working directory. Search by saved name, topic, CLI, directory or ID. The
picker previews the exact command and folder before you press Enter.

![Terminal picker with five fictional conversations](docs/session.png)

## Install

Tested on Linux. Use recent stable Rust, pkg-config and SQLite development
files with JSON support. On Debian or Ubuntu install `pkg-config libsqlite3-dev`.
On Arch install `pkgconf sqlite`. Use SQLite 3.54.0 or later, or a distribution
build with the [security fix](SECURITY.md) backported. Only the CLI you
resume needs to be on PATH.

```sh
cargo install --locked --git https://github.com/rexllz/agent-session-picker --tag v0.1.1
session list --dry-run
```

The executable is named `session`. If that name is taken, use a separate
`cargo install --root DIR` and invoke `DIR/bin/session`. Use
`cargo uninstall agent-session-picker` to remove the default installation.

## Find a conversation

Type search words in any order. All words must match. Use ↑/↓ or Tab to
move, Ctrl+U to clear, Esc to cancel and Enter to resume. By default, only
main conversations appear. The CLI resumes by ID even when titles repeat.

```sh
session                          # same as session list
session list renderer            # begin with a search
session list --agent claude      # one CLI
session list --named             # only separate names, marked @
session list --all --plain       # include child or archived index entries
session list --json              # local metadata, including private paths
session resume codex:c42da1e7 --dry-run
```

The last example uses an illustrative ID. Replace it with a full ID or
unique prefix from your list. Ambiguous prefixes and missing directories
stop the launch. With redirected input or output, lists are plain text.
JSON includes `agent`, `id`, `cwd`, `title` (preferred display text), `name`
(or null), `updated` (Unix seconds) and `extra` (entries marked with an asterisk).

## What it reads

| CLI | Local source | Resume command |
| --- | --- | --- |
| Codex | Latest numbered state SQLite index under `~/.codex`, thread index for missing names | `codex resume ID` |
| Claude Code | First and last 64 KiB of project JSONL files under `~/.claude/projects` | `claude --resume ID` |
| Antigravity CLI | `~/.gemini/antigravity-cli/conversation_summaries.db` | `agy --conversation ID` |
| Grok Build | Session summary files under `~/.grok/sessions` | `grok --resume ID` |
| OpenCode | `~/.local/share/opencode/opencode.db` (session or session_v2) | `opencode --session ID` |

Absolute paths in `CODEX_HOME`, `CLAUDE_CONFIG_DIR`, `GROK_HOME`, `XDG_DATA_HOME`
and `OPENCODE_DB` override the corresponding defaults. The picker opens
SQLite read-only and keeps no independent conversation cache. No network
request or model call is needed to list sessions. The selected agent runs
normally and may access the network or change files.

Codex names may be generated. Claude custom titles and explicitly manual
Grok titles are treated as names. OpenCode and agy expose a single title
here. Search also matches the original topic when available. Long Claude
logs can have metadata outside both windows. Missing records, older schemas,
remote workspaces and archived conversations may not be resumable. Grok
support has been tested with fixtures only.

Treat terminal output, exported lists and screenshots as private. They can
contain prompt excerpts. Only resume trusted projects with trusted CLIs
on PATH. Never attach real session databases or transcripts to an issue.

## Scope and development

This tool focuses on selecting and resuming in the original CLI. For more
agents and deeper searches, try [agf](https://github.com/subinium/agf).
For cross-agent transfers see [OmniSession](https://github.com/bvolpato/omnisession).

Run `cargo fmt --check`, `cargo test --locked` and
`cargo clippy --locked --all-targets -- -D warnings`. Use fictional data
when adding support for a new record format.

[Contributing](CONTRIBUTING.md) · [Security and privacy](SECURITY.md) · [MIT license](LICENSE)
