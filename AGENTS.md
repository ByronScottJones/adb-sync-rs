---
title: "Agent Guidance: adb-sync-rs"
description: "Always active for this project; routes to the project topic files and living documents."
---

# Agent Guidance: adb-sync-rs

This file is authoritative for this project. The files in [`agents/`](agents/)
are snapshots of the global guidance in `~/.agents`, copied on 2026-11-17. This
file refers to the project copies, not the global ones. Refresh a copy from
`~/.agents` when its source changes, and record any deliberate modification in
"Deliberate Modifications" below.

## Project Documents

Read these in order at the start of a session.

1. This file.
2. [`ENGINEERING.md`](ENGINEERING.md): the primary specification. It wins when
   the code or any other document disagrees with it.
3. [`HANDOFF.md`](HANDOFF.md): outstanding work and where to resume.
4. The newest entries of [`CHANGELOG.md`](CHANGELOG.md): history of all work.

[`README.md`](README.md) is the user-facing summary. The guides in
[`docs/`](docs/) are task-focused companions to the specification.

## Required Workflow

- Read [`agents/git.md`](agents/git.md) before any repository work. Create a
  branch for each phase or feature, and commit each completed change after it
  validates. One pull request per major feature.
- Pull requests that could conflict are reviewed and merged one at a time. Stop
  and let the user merge before starting the next dependent branch.
- Write the `CHANGELOG.md` entry and update `HANDOFF.md` in the branch, in the
  same pull request as the work. Never record commit ids, pull request numbers
  or merge state in either file.
- Run the verification pipeline in [`agents/rust.md`](agents/rust.md) before
  finalizing a change.

## Safety Rules for Sync Work

- Never run destructive sync tests outside a disposable Android path.
- Always run `--dry-run` before any command that uses `--del`,
  `--delete-excluded`, or `--force`.
- Keep the sync planner pure and unit-tested. Keep device-specific behavior
  behind the `AdbBackend` trait.
- Do not remove a safety guard to make a test pass.

## Topic Routing

Load the matching file before making decisions or edits in that topic. Load
more than one file when a task spans topics.

| Topic | File to load |
| --- | --- |
| Git repositories, branches, commits, or pull requests | [`agents/git.md`](agents/git.md) |
| Source code, project documents, or general coding practice | [`agents/coding.md`](agents/coding.md) |
| Markdown files or documentation authoring | [`agents/markdown.md`](agents/markdown.md) |
| Rust | [`agents/rust.md`](agents/rust.md) |
| Rust style, API, and lint conventions | [`agents/rust_style_guide.md`](agents/rust_style_guide.md) |
| GNU Makefiles and task runners | [`agents/makefile.md`](agents/makefile.md) |
| Test strategy or test implementation | [`agents/testing.md`](agents/testing.md) |
| Security engineering or supply-chain security | [`agents/security.md`](agents/security.md) |
| Dependency lifecycle or software supply chain | [`agents/dependencies.md`](agents/dependencies.md) |
| Application configuration, settings, or secrets | [`agents/configuration.md`](agents/configuration.md) |
| Logs, metrics, traces, or service health | [`agents/observability.md`](agents/observability.md) |
| GitHub Actions workflows | [`agents/githubactions.md`](agents/githubactions.md) |
| Releases, deployments, or change promotion | [`agents/release.md`](agents/release.md) |
| Software architecture or design decisions | [`agents/architecture.md`](agents/architecture.md) |
| Terminal user interfaces | [`agents/tui.md`](agents/tui.md) |
| API design or service contracts (library surface) | [`agents/api.md`](agents/api.md) |
| Rust config templates, pre-commit hook, CI workflow | [`agents/snippets/rust/`](agents/snippets/rust/) |

Not copied because they do not apply to this project: containers, Kubernetes,
cloud, database, Terraform, Tauri, Swift, Go, .NET, PowerShell, and the CUA TUI
specification (load it from `~/.agents` only if CUA compliance is requested).

## Guidance Precedence

When two files conflict, the more specific file wins: language and framework
files, then `agents/coding.md`, then other topic files, then this file. A
project's own conventions override defaults, as stated in `agents/coding.md`.

## General Behavior

- Be concise and direct. Do not add preamble before code.
- Do not apologize or over-explain errors. Diagnose and fix.
- Recommend one approach and state the trade-off briefly.
- Never add `TODO` comments or placeholder logic.
- Prefer editing existing code over rewriting files.
- When unsure about intent, ask one targeted question.
- When calling command line tools, add a comment at the end of the command line
  explaining its purpose.

## Deliberate Modifications

The copies in `agents/` match `~/.agents` as of 2026-11-17. One project file
derived from a snippet differs on purpose: `scripts/githooks/pre-commit` also
runs when the project documents, `tests/`, the toolchain files, or the CI
workflow are staged, because `tests/spec.rs` and `tests/docs.rs` read them.
`.github/workflows/ci.yml` pins the toolchain to `rust-toolchain.toml` and runs
on Linux and macOS.

The snapshots in `agents/` are excluded from Markdown linting in
`.markdownlint-cli2.jsonc` because they are linted at their source.
