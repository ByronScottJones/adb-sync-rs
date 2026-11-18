# HANDOFF: adb-sync-rs

This file holds only open work. It describes the project as it will be once the
branch that ships it merges. History is in [`CHANGELOG.md`](CHANGELOG.md) and
the specification is [`ENGINEERING.md`](ENGINEERING.md).

## 1. Status

- Last updated: 2026-11-18T01:58:58Z
- In flight: the branch `feat/logging-levels` (named log levels, logs on
  stderr, color rules; item H-6, DEC-2). Its work is complete and verified. The
  owner requested a GitHub Copilot review, whose comments have not been read, so
  review follow-up may still be needed. Nothing else is open.
- Results last verified 2026-11-18T01:58:58Z:
  - `cargo fmt --all -- --check`: passes.
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`:
    passes.
  - `cargo test --workspace --all-targets --all-features`: passes.
  - `cargo test --workspace --doc --all-features`: passes (no doc tests yet).
  - Integration tests need `python3`; they are skipped on Windows (`cfg(unix)`).
  - `cargo deny check`: passes, with two accepted advisories (`ENGINEERING.md`
    DEC-6, review by 2027-02-17).
  - CI: `.github/workflows/ci.yml` exists but has not run on GitHub yet; start it
    by hand to verify the Linux and macOS jobs.

## 2. Resume here

1. Find the open pull request for `feat/logging-levels` with
   `ghx pr list --head feat/logging-levels`. If the owner has merged it, skip to
   step 3.
2. Read its review comments with
   `ghx api repos/ByronScottJones/adb-sync-rs/pulls/<number>/comments` and
   `.../reviews`. Fix each valid finding on the same branch, add a test that
   fails before the fix (earlier Copilot findings were all real: a hook gap, a
   missing pull-direction test, and a one-way drift check), add a "review
   follow-up" line to the changelog entry, then commit and push. Reply on each
   thread with the evidence (`ghx api .../comments/<id>/replies -f body=...`),
   but do not resolve threads; the owner does that. Posting replies speaks for
   the owner, so ask first if the owner is not present.
3. Start H-5 from an up-to-date `main`. Create the branch with
   `git switch -c <name> origin/main`, then check `git branch --show-current`.
   In the sandbox `git switch -C` fails silently (it cannot write
   `.git/config`) and a later commit lands on the old branch.

Run first, on whichever branch you are on:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo deny check
```

Order of the remaining work: H-9, H-5, H-7. H-9 goes first because it cuts the
cost of the document updates that every later branch needs. Each is its own branch and pull request.
The owner merges each before the next dependent one starts. When branches are
stacked, merge them in order from the base up (the owner has asked for this to
be stated plainly).

## 3. In progress

None.

## 4. Outstanding work

Owner of every item: Byron Scott Jones, with an AI agent assisting.

| ID | Item | Reason | Acceptance criteria | Blocked by |
| --- | --- | --- | --- | --- |
| H-9 | Handoff and changelog tooling (a `/handoff` skill and helper scripts) | Each branch has needed a hand-written update of `ENGINEERING.md`, `HANDOFF.md`, and `CHANGELOG.md`, done as large scripted edits across three or four files plus README and guides. It is the biggest recurring token cost and the likeliest place for the documents to drift; the owner asked to be told when it got large, and it did | See the list below this table | none |
| H-5 | Config layout and self-reporting | DEC-3 and the global rule that every executable has `--libs-version` and `--sbom` | Six-level precedence; `adbsync_config*.toml`; platform paths; `ADBSYNC_*` variables; default-file generator; old names read as deprecated fallbacks with a warning; schema validation that never echoes values; `--libs-version` and `--sbom` output match `make libs-version` and `make sbom` (the binary needs the SBOM embedded at build time; decide how, for example `include_str!` of a file `build.rs` writes); `ENGINEERING.md` section 3 updated | none |
| H-7 | Terminal UI (`ratatui` with `crossterm`) | DEC-5 | Full-window TUI that picks local and Android files and folders, shows the planned `Diff` before running, and monitors transfers (per-file state, bytes, errors, cancel); built on the existing planner and `AdbBackend`; follows `agents/tui.md` (help options, manpage, HTML help, resize handling, keyboard map, `NO_COLOR`, terminal restore on exit and signals, non-interactive fallback); theme colors from config; tests drive it with a fake backend; spec section added | H-5; needs an `AdbBackend` transfer-progress hook, since the native backend reports none |

### H-9 scope

Acceptance criteria for H-9, in the order to build them:

1. `scripts/docs-stamp.sh` prints the current time as ISO 8601 UTC, and with
   `--apply` rewrites the three timestamp lines (`Last updated`, `Results last
   verified` in `HANDOFF.md`, and `Last reviewed against the code` in
   `ENGINEERING.md`). Today these are edited by hand and are easy to forget.
2. `make docs/check` runs markdownlint (`npx markdownlint-cli2`, with the
   committed config), `tests/docs.rs`, and `tests/spec.rs` in one command, and
   `ci/lint` calls it. Markdown lint currently runs only by hand and in no
   Makefile target or CI job.
3. A `handoff` skill that drives the update at the end of a branch. It should:
   read `git status`, `git log origin/main..HEAD`, and the current
   `HANDOFF.md`; run the verification commands and record their results;
   remove finished items from `HANDOFF.md` and add the `CHANGELOG.md` entry from
   the template in `agents/coding.md` (no commit ids, pull request numbers, or
   merge state; ISO UTC stamps); update `ENGINEERING.md` where behavior or
   requirements changed; run `scripts/docs-stamp.sh --apply` and
   `make docs/check`; and print the one-line summary the owner reads. It must
   write nothing outside the project and must not commit unless asked.
4. A changelog entry template file the skill fills in, so entries have the same
   fields every time (branch, entry written, worked on by, what it did, spec and
   docs, verification, not exercised).
5. A test that fails when `HANDOFF.md` lists an item ID that the changelog or
   the spec marks as done, or the reverse. This catches a stale handoff.
6. Handoff lessons already learned, to build in: record unverified areas
   honestly; never record review state, merge state, or numbers of pull requests
   (`tests/docs.rs` enforces it, even inside a warning); move a finished item out of the
   outstanding table in the same branch that finishes it.

Notes for whoever builds it:

- The agent sandbox denies writes to `.claude/skills` and `.claude/hooks`, so
  the owner has to create the skill file, or allow the write, or place the skill
  in the user-level skills folder. Draft it in `docs/handoff-skill.md` first and
  let the owner install it.
- `make changelog/status` already prints, for each entry, the commit that merged it, the pull
  request, and merge time from git, so the skill never needs to copy them.
- Measure the saving: a documentation update for one branch took one large
  scripted edit across `ENGINEERING.md`, `HANDOFF.md`, `CHANGELOG.md`, and
  usually `README.md` and a guide. A skill and the stamp script should shrink
  that to filling in the changelog entry and the spec sections that changed.

## 5. Decisions needed

- Handoff skill location (H-9): a project skill (`.claude/skills/handoff/`,
  versioned with this repository) or a user-level skill that serves every
  project under `~/.agents`. Recommendation: build it generic and keep it at
  user level, with this project's template and scripts in the repository.

- Log levels: the owner asked for `none`, `minimal`, and `verbose`; the code has
  a fourth, `normal`, for the previous default so that output does not change.
  Ask the owner to confirm four levels, or to say how today's output (trees,
  `SYNCING`, each action) should map onto three.
- Logs moved from stdout to stderr (H-6 acceptance criteria). Confirm the owner
  accepts that scripts reading stdout must change.
- H-5, embedding the SBOM in the binary: recommendation is to have `build.rs`
  or a `make` step write the CycloneDX file and embed it with `include_str!`,
  so `--sbom` needs no tool at run time. `make libs-version` output can be
  embedded the same way. Confirm before starting.
- TUI transfer progress on the native backend: add a chunked-copy wrapper in
  the adapter, or accept per-file progress only. Recommendation: per-file
  progress first, byte progress for the external backend.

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
- The config file has no environment-specific layer yet, so `ADBSYNC_LOG` is
  the only `ADBSYNC_*` variable until H-5.

## 7. Environment and access notes

- Owner's rule for testing: do any test that creates, deletes, or rewrites
  files in a temporary directory (a copy of the project under the scratchpad,
  with `CARGO_INSTALL_ROOT` set to a temporary directory for install or purge
  tests), and never touch files outside it. Build and test outputs in the
  project's own `target/` are normal. Use `$TMPDIR` inside the sandbox;
  outside it `$TMPDIR` is a different directory, so use an absolute path
  (`/tmp/claude-501/...`) and check that it exists before `cd`.
- Real phone: a Samsung SM-S938U1 (serial `R5CY12K354B`) was used once. adb
  cannot see USB devices from inside the sandbox; the adb server had to be
  restarted outside it (`adb kill-server`, then a command with the sandbox
  disabled). Test only under a disposable folder such as `/sdcard/adbsync-test`
  and remove it afterwards. Android shared storage refuses names containing
  `|`, `*`, `"`, `?`, `<`, `>`, `:`, or `\`.
- The sandbox also blocks opening a pseudo terminal, so terminal behavior (color,
  and later the TUI) needs a command run with the sandbox disabled, in a
  temporary directory.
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
