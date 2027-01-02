<h1 align="center"><img src="docs/banner.svg" alt="Agent Session Picker. Find an old coding session and pick up where you left off." width="100%"></h1>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-0b76b8" alt="License: MIT"></a>
  <a href="https://github.com/rexllz/agent-session-picker/releases/latest"><img src="https://img.shields.io/github/v/release/rexllz/agent-session-picker?label=release&amp;color=2f8f5b" alt="Latest release"></a>
  <a href="#install"><img src="https://img.shields.io/badge/platform-Linux-3d6f86" alt="Platform: Linux"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/language-Rust-c2562d" alt="Written in Rust"></a>
  <a href="https://github.com/rexllz/agent-session-picker/actions/workflows/checks.yml"><img src="https://img.shields.io/github/actions/workflow/status/rexllz/agent-session-picker/checks.yml?branch=main&amp;label=checks" alt="Automated checks"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#find-a-conversation">Examples</a> ·
  <a href="#what-it-reads">Supported tools</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

## What is Agent Session Picker?

Find a coding session by name, topic or folder. Run `session` to preview
the command and resume in the original tool and working directory.

## Install

Tested on Linux. Use recent stable Rust, pkg-config and SQLite development
files with JSON support. On Debian or Ubuntu install `pkg-config libsqlite3-dev`.
On Arch install `pkgconf sqlite`. Use SQLite 3.54.0 or later, or a distribution
build with the [security fix](SECURITY.md) backported. Only the CLI you
resume needs to be on PATH.

Check `command -v session` first. If another tool already uses that name,
install with `--root DIR` and call `DIR/bin/session` explicitly.

```sh
cargo install --locked --tag v0.1.1 \
  --git https://github.com/rexllz/agent-session-picker
session list --dry-run
```

In a terminal, select a session and press **Enter** to print its command
without launching it. An empty history shows `No matching sessions.`
Run `session` without the flag to select and resume a conversation.
Remove the default installation with `cargo uninstall agent-session-picker`.

### Arch Linux package

To let pacman manage the picker, build a package:

```sh
sudo pacman -S --needed git base-devel
git clone --depth 1 https://github.com/rexllz/agent-session-picker.git
cd agent-session-picker/packaging/arch
makepkg -si
```

[The recipe](packaging/arch/PKGBUILD) compiles the released version as your user, runs its tests and then asks for your password to install it.
Remove it with `sudo pacman -R agent-session-picker`.

![Terminal picker with five fictional conversations](docs/session.png)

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

Copyright (c) 2026 rexllz. Keep the license notice when you redistribute the code.
If you build on it, please credit it with a link:

```md
Based on [agent-session-picker](https://github.com/rexllz/agent-session-picker) by rexllz
```
