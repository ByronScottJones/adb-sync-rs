# HANDOFF: adb-sync-rs

This file holds only open work. It describes the project as it will be once the
branch that ships it merges. History is in [`CHANGELOG.md`](CHANGELOG.md) and
the specification is [`ENGINEERING.md`](ENGINEERING.md).

## 1. Status

- Last updated: 2026-11-20T00:16:21Z
- In flight: the branch `feat/handoff-items` (the outstanding-work items as
  TOML data, the generated `HANDOFF.md` table, and `scripts/handoff.py`). Its
  work is complete and verified. A Rust version of the tool is now H-13.
- Results last verified 2026-11-20T00:16:21Z:
  - `cargo fmt --all -- --check`: passes.
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`:
    passes.
  - `cargo test --workspace --all-targets --all-features`: passes.
  - `cargo test --workspace --doc --all-features`: passes (no doc tests yet).
  - `make docs/check` (Markdown lint, `tests/docs.rs`, `tests/spec.rs`): passes.
  - Integration tests need `python3`; they are skipped on Windows (`cfg(unix)`).
  - `cargo deny check`: passes, with two accepted advisories (`ENGINEERING.md`
    DEC-6, review by 2027-02-17).
  - CI: `.github/workflows/ci.yml` exists but has not run on GitHub yet; start it
    by hand to verify the Linux and macOS jobs. `ci/lint` now also runs
    `make docs/check`, which needs `node` and downloads `markdownlint-cli2`.

## 2. Resume here

1. Check whether the pull request for the branch in section 1 has merged. If it
   has not, ask the owner before starting new work on top of it.
2. Start H-12 from an up-to-date `main`. Create the branch with
   `git switch -c <name> origin/main`, then check `git branch --show-current`.
   In the sandbox the switch can half-fail (it cannot write `.git/config`): the
   branch is created but `HEAD` stays on the old branch, and a later commit
   lands there. If so, run `git switch <name>`.
3. When Copilot or the owner leaves review comments, fix each valid finding on
   the same branch with a test that fails before the fix (every earlier finding
   was real), add a "Review follow-up" line to the changelog entry, then commit
   and push with `git push origin <branch>` (new branches have no upstream).
   Reply on each thread with the evidence, but do not resolve threads; the owner
   does that. Posting replies speaks for the owner, so ask first.

Run first, on whichever branch you are on:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo test --workspace --doc --all-features
cargo deny check
make docs/check
```

At the end of a branch, update the documents with the `handoff` skill steps in
`docs/handoff-skill.md`, and finish with `make docs/stamp ARGS=--apply` and
`make docs/check`.

Order of the remaining work: H-12, then H-13 (independent of each other).
Each is its own branch and pull request. The owner merges each before the next dependent one starts. When
branches are stacked, merge them in order from the base up (the owner has asked
for this to be stated plainly).

## 3. In progress

None.

## 4. Outstanding work

Owner of every item: Byron Scott Jones, with an AI agent assisting.

<!-- handoff-items:begin (generated from docs/handoff-items.toml; edit that file, then run handoff.py render) -->
| ID | Item | Reason | Acceptance criteria | Blocked by |
| --- | --- | --- | --- | --- |
| H-12 | Terminal UI (`ratatui` with `crossterm`) | DEC-5 | Full-window TUI that picks local and Android files and folders, shows the planned `Diff` before running, and monitors transfers from `sync::run_with_observer` events (per-file state and errors; cancel needs a hook added with it; byte counts need one too); built on the existing planner and `AdbBackend`; follows `agents/tui.md` (help options, manpage, HTML help, resize handling, keyboard map, `NO_COLOR`, terminal restore on exit and signals, non-interactive fallback); theme colors from config; tests drive it with a fake backend; spec section added | none |
| H-13 | Handoff tool in Rust | The owner wants the handoff tool in Rust eventually; the first version is Python (docs/handoff-skill-issues.md) | A Rust implementation of the operations of scripts/handoff.py (check, render, add, remove, split, traces, changelog-entry) with the same behavior and tests; the Python tool is retired; where it lives (this project or the shared tooling under ~/.agents) is the owner's decision when it starts | none |
<!-- handoff-items:end -->

## 5. Decisions needed

- Log levels: the owner asked for `none`, `minimal`, and `verbose`; the code has
  a fourth, `normal`, for the previous default so that output does not change.
  Ask the owner to confirm four levels, or to say how today's output (trees,
  `SYNCING`, each action) should map onto three.
- Logs moved from stdout to stderr (H-6 acceptance criteria). Confirm the owner
  accepts that scripts reading stdout must change.
- TUI transfer progress on the native backend: add a chunked-copy wrapper in
  the adapter, or accept per-file progress only. Recommendation: per-file
  progress first, byte progress for the external backend. Per-file progress
  is done (`ENGINEERING.md` 3.7); byte progress and cancel remain for H-12.

## 6. Known issues, risks, and unverified areas

- Android shared storage rejects names containing `|`, `*`, `"`, `?`, `<`, `>`,
  `:`, or `\`. A copy of such a file fails with a generic `adb push` error.
  Recommend a clear error or a skip with a warning.
- `--dry-run` and the other global options must come before the subcommand;
  after it, clap rejects them. Recommend accepting them in both places, since a
  user who then drops the flag runs a real sync.
- Two dependency advisories are accepted until 2027-02-17 (DEC-6). Re-check
  `adb_client` releases for a fixed `rsa` and a maintained time library.
- Real-device behavior is verified only by the manual procedure in
  `docs/developer-guide.md`. No automated device test exists.
- The native backend reports no transfer progress.
- The `handoff` skill (`docs/handoff-skill.md`) was run twice (on the branch
  that added it and on the configuration branch) and corrected after each run;
  the tool-using steps added by the handoff-items branch have been run only by
  the replay below. The installed copy under `~/.agents/skills` is current only
  after the owner runs `scripts/install-handoff-skill.sh` outside the sandbox
  again (it now also installs `scripts/handoff.py`); the installer is tested
  only against a temporary directory. The owner will carry further skill work to
  a separate session under `~/.agents`; `docs/handoff-skill-issues.md` is the
  brief for it.
- Token baseline, measured once by replaying the documents of one finished
  branch (the progress hook, with an item split) in three copies, each agent
  told the verification had passed: by hand 82,229 subagent tokens, 13 tool
  calls, 78 seconds; with the `handoff` skill 69,393, 17, 68 seconds; with the
  skill draft plus the tool 78,189, 14, 77 seconds. One run each, so the
  differences are within noise, and the tool did not reduce tokens here. The
  tool's value shown so far is correctness of the item operations (retargeting,
  traces, never reusing an ID), not tokens; the cost is mostly reading the
  documents and writing prose, which no tool removes. Not measured: a longer
  branch, repeated runs, and the debugging cost of building the tool. The
  direction that follows is a thinner skill (judgment checklist only, with the
  procedure in `HANDOFF.md`), in `docs/handoff-skill-issues.md`; the owner's
  separate `~/.agents` session carries it out, and H-13 waits on a better
  measurement.
- `tests/docs.rs` rejects commit ids, pull request numbers, and a few fixed
  phrases, but not every wording of review or merge state; keep such state out
  by hand.
- Design weaknesses worth deciding on (no item yet; recommendations):
  - A file edited within the same minute as its copy is not re-synced, because
    comparison uses `mtime` at minute resolution only. Recommend adding size to
    `Metadata` and treating a size difference as changed.
  - `--adb-backend native` still falls back to the external backend unless
    `--no-adb-fallback` is given. Recommend fallback only for `auto`.
  - Every failure exits 1, so a partial failure cannot be told from a total
    one. Recommend a distinct status for a partially completed sync.
  - Copies are not atomic: an interrupted transfer leaves a partial file whose
    `mtime` is not yet set. Recommend copying to a temporary name and renaming.
  - `--exclude` patterns match across `/` (`*` crosses directories), unlike
    rsync. Document it for users, or add a `**` distinction.
  - The native backend opens a new connection per operation and lists
    directories with one `ls` each, which is slow for large trees.
- `make coverage` needs `cargo-llvm-cov`, which is not installed here, so that
  target is untested. Install it and run it once, or drop the target.
- `make release/package` names the binary with `git describe`, which reads
  `-dirty` in an unclean tree and a short commit id when no tag exists.
- The CI workflow calls `make ci/*`; it has still not run on GitHub.
- Color on a terminal is verified by hand (the sandbox cannot open a pseudo
  terminal), not by an automated test; the rules are unit tested.
- The layered configuration was verified through the real binary against the
  fake `adb` and by unit tests. The real platform paths for macOS
  `/Library/Application Support` and Windows `%PROGRAMDATA%` are unit tested as
  path computation only; Windows and the system-wide directory were not
  exercised on a real host.

## 7. Environment and access notes

- Owner's rule for testing: do any test that creates, deletes, or rewrites
  files in a temporary directory (a copy of the project under the scratchpad,
  with `CARGO_INSTALL_ROOT` set to a temporary directory for install or purge
  tests), and never touch files outside it. Build and test outputs in the
  project's own `target/` are normal. Use `$TMPDIR` inside the sandbox;
  outside it `$TMPDIR` is a different directory, so use an absolute path
  (`/tmp/claude-501/...`) and check that it exists before `cd`.
- Real phone: the owner's Samsung SM-S938U1 was used once (`adb devices` shows its serial). adb
  cannot see USB devices from inside the sandbox; the adb server had to be
  restarted outside it (`adb kill-server`, then a command with the sandbox
  disabled). Test only under a disposable folder such as `/sdcard/adbsync-test`
  and remove it afterwards. Android shared storage refuses names containing
  `|`, `*`, `"`, `?`, `<`, `>`, `:`, or `\`.
- The sandbox also blocks opening a pseudo terminal, so terminal behavior (color,
  and later the TUI) needs a command run with the sandbox disabled, in a
  temporary directory.
- The agent sandbox cannot write `~/.agents`; anything that belongs there (the
  `handoff` skill) is installed by the owner with a script, outside the sandbox.
- `ghx` is the GitHub command. Quote heredocs that hold pull request bodies
  with `'EOF'` and do not add backslashes before backticks.
- Inside the agent sandbox, Rust builds print `xcrun` cache errors. They are
  replayed build-script warnings, not failures; check the exit status and the
  `test result` lines.
- GitHub operations go through `ghx` with the owner's token; the owner pushes
  and merges. Never record tokens.
- `cargo-deny` and `cargo-audit` are installed; `make sbom/install` installs
  `cargo-cyclonedx` at the pinned version. `rustup` is not installed on this
  host (Rust comes from Homebrew), so `rust-toolchain.toml` is advisory here and enforced
  where `rustup` is used, such as CI.

## 8. Cleanup debt

- None.
