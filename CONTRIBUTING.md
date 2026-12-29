# Contributing to Agent Session Picker

For a bug report, include the picker version, CLI version and a small
invented example. A table definition with one fictional row is enough
for a SQLite change. Keep real conversation files, query output and
screenshots private. Use [private reporting](SECURITY.md) for security
issues.

## Where to make changes

- [src/sources.rs](src/sources.rs) reads local indexes and transcripts.
  Keep database access read-only and bound the amount of transcript data read.
- [src/main.rs](src/main.rs) validates IDs, resolves ambiguous prefixes,
  renders exported rows and invokes the chosen CLI.
- [src/picker.rs](src/picker.rs) filters rows and draws the terminal UI.
- [src/tests.rs](src/tests.rs) builds temporary records for reader tests.
  [tests/privacy.rs](tests/privacy.rs) runs the CLI with an isolated home.

## Check a change

Install the prerequisites in the [README](README.md). Run these commands
from the repository root. No installed agent or personal history is needed.

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

Test a missing field or an older schema alongside the new case. For a
resume change, use a fictional ID and check the command and directory
with `--dry-run`. Never start a real agent in a test. For CLI or format
changes, update the supported-source table. Use English for documentation
and messages. Non-ASCII fixtures are welcome for text handling tests.
