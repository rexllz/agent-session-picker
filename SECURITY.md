# Security and privacy

Use [GitHub's private report form](https://github.com/rexllz/agent-session-picker/security/advisories/new)
for a security issue in the latest release. Include the CLI name and version,
the picker version and steps using invented records. Keep real databases,
transcripts, terminal recordings and exported lists private.

## What stays local

Listing reads files and SQLite indexes under your account. The picker does
not upload them, call a model or maintain a separate search index. It opens
databases read-only. SQLite can still use its normal shared-memory files.

A saved name takes precedence in list output. The original topic may still
match a search. Without a saved name, a title can come from your first
prompt. Plain text, JSON, the interactive preview and dry runs can reveal
private directories or session IDs. Avoid posting their output, even when
you filter by name.

## What runs when you resume

The picker passes a validated ID directly to the selected CLI in its saved
working directory. A dry run prints a command without starting the CLI.
Use trusted projects, local indexes and executables on `PATH`. A resumed
agent has its own permissions and network behavior.

The Linux build uses the system SQLite library. Keep it patched through
your distribution. For [RUSTSEC-2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459.html),
use SQLite 3.54.0 or newer, or a distribution build with the fix backported.
Updating the Rust bindings alone does not update the system library.
