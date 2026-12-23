# Deepwash

Deepwash frees disk space by removing project build output, unused containers, images and caches. It runs on Linux, macOS and Windows, in an interactive terminal interface or from scripts. It is written in Rust and licensed under AGPL-3.0-or-later.

It deletes people's files. When speed, size or elegance conflicts with safety, safety wins.

## Layout

| Path | Role |
|---|---|
| `crates/deepwash-core` | Scanning, plan, safety checks, removal, journal. Never prints, reads arguments or touches the terminal |
| `crates/deepwash` | Command line, text and JSON output, terminal interface |
| `crates/deepwash-bench` | Unpublished. Generates test data and measures speed |

Every removal follows one path: a provider scans into a `Plan`, a `Selection` ticks items, the safety gate checks each one, `exec` removes it, the journal records it.

## Commands

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

All three must pass before a commit. The minimum Rust version is 1.90.

## Code style

- No comments in the code: no `//`, `/* */`, `///` or `//!`. If a line needs explaining, rename something or extract a well-named function. When a lint has to be lifted, give the reason in the attribute: `#[allow(..., reason = "...")]`.
- Names are full words that say what a thing is or does: `unreadable_folders`, not `unrd` or `n`. Functions start with a verb, booleans read as a yes or no question. No single-letter names, except `T` for a generic type.
- One responsibility per file. Group related files in a folder with a short `mod.rs` that only declares and re-exports. Split a file before it passes about 250 lines.
- Tests live in their own file next to the code (`selection/tests.rs`) or in the crate's `tests/` folder, never at the end of a source file. A test name states the expected behaviour: `running_container_is_never_removed`.
- Short functions, early returns, no deep nesting. No `unwrap` or `expect` outside tests.
- Platform code stays in `platform/`. Keep `unsafe` blocks inside small functions there that expose a safe interface.
- Prefer the standard library, then a dependency already in the workspace. Do not add abstractions, options or dependencies for later.

## Safety rules

- Only `deepwash-core::exec` may delete, rename, move to the Trash or start a process. Clippy and a test enforce this. The unpublished bench crate may start `git`.
- Nothing is removed without a preview. Scripts remove nothing without `--apply`, and `--dry-run` always wins.
- When unsure, skip the item and show the reason. A folder that cannot be read is partial, never empty.
- Running containers, tagged images and volumes are never selected by default.
- Tests never touch the real home folder or a real container engine. Use temporary folders and fakes.

## Commits

- One subject line, no description and no trailer: `feat(core): add safety gate`.
- Use `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `ci` or `chore`. Say what changes for the reader, not which files moved.
- One commit is one coherent change that passes the three commands above.
- Never push, tag, publish or open a pull request unless the owner asked for it.

## Writing

- Code, interface text, documentation and commits are in English.
- Never name another cleanup tool in code, documentation, interface text or commits. Do not copy code or rule tables from one.
- `docs/` is ignored by Git and holds local working notes. Do not commit it.
