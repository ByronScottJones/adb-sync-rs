# CHANGELOG: adb-sync-rs

Every unit of work, newest first, one entry per branch. Entries hold only what
was known when the work was done; pull request numbers, merge times, and commit
ids are not recorded here and come from git (`make changelog/status`). All
timestamps are ISO 8601 UTC and mark when the entry was written.

People: Byron Scott Jones (GitHub `ByronScottJones`; owner, author, reviewer,
and merger). Git aliases: "Byron Scott Jones @ Elsevier" and the
`byronjones-elsevier` noreply address.

---

## feat/handoff-items: outstanding items as data, a generated HANDOFF table, and the handoff tool

- Branch: `feat/handoff-items`, base `main`
- Entry written: 2026-11-20T00:05:22Z
- Worked on by: Byron Scott Jones (owner, reviewer); Claude Sonnet 5.5, via
  Claude Code (author)
- What it did:
  - Moved the outstanding-work items into docs/handoff-items.toml; the table in
    HANDOFF.md section 4 is generated between marker comments, and everything
    else in HANDOFF.md stays prose.
  - Added scripts/handoff.py (Python 3.11, standard library only): check,
    render, add (next unused ID, never reusing a finished one), remove and split
    (retargeting 'blocked by' and printing the changelog wording), traces (the
    lines that still name an item), and changelog-entry (template field order,
    clock timestamp, 80 columns, refuses a second entry for a branch). The
    installer now installs it under the handoff skill; the owner chose a Python
    tool kept under the agent tooling, with Rust as a later item.
  - Wired the table check and the tool's unit tests into make docs/check, and
    added tests/docs.rs tests for the table and the installer; the handoff skill
    draft now says when to use the tool.
  - Measured a token baseline by replaying one finished branch's documents (by
    hand, with the skill, with the skill draft plus the tool): about 82,000,
    69,000, and 78,000 subagent tokens in one run each, so no saving is shown;
    the figures and caveats are in HANDOFF.md section 6.
  - Dogfooded the tool on this branch: removed H-11 and added H-13 (the Rust
    version) with it, and wrote this entry with it. The replay found that a
    value holding several bullets was merged into one; fixed with a test.
- Spec and docs: ENGINEERING.md section 3.8, the file table, and the
  make docs/check paragraph; HANDOFF.md: H-11 removed, H-13 added.
  `docs/handoff-skill-issues.md` records the measurement and the thinner-skill
  direction.
- Verification: scripts/test_handoff.py (22 tests, a temporary project each),
  cargo fmt, clippy, cargo test --workspace --all-targets, doc tests, cargo
  deny, and make docs/check pass (the results are recorded in HANDOFF.md section
  1). The replay agents ran cargo test --test docs --test spec in their copies.
- Not exercised: The installed copy under ~/.agents (the sandbox cannot write
  there; the installer was run only against a temporary directory); Python
  versions other than 3.14 (3.11 is the stated minimum, untested here); other
  projects; Windows; CI on GitHub; a repeat of the token replay or a longer
  branch.

---

## feat/tui: progress events for the sync (the hook of the former H-7)

- Branch: `feat/tui`, base `main`
- Entry written: 2026-11-19T23:21:00Z
- Worked on by: Byron Scott Jones (owner, reviewer); Claude Sonnet 5.5, via
  Claude Code (author)
- What it did:
  - Split H-7 in two, on the owner's choice: this branch adds the progress hook
    the terminal UI needs, and the UI itself is the new item H-12.
  - Added `src/progress.rs` (`SyncEvent`, `SyncObserver`, `NoObserver`) and
    `sync::run_with_observer`; `sync::run` is unchanged for callers and uses
    `NoObserver`. The sync reports the plan, each removal, each file copy, and
    the first failure, in order; a dry run reports every step and changes
    nothing. Observers are `Sync` so a worker thread can run the sync while
    another draws.
  - Events carry no byte counts, since `AdbBackend` reports none; byte progress
    and cancel stay with H-12.
- Spec and docs: `ENGINEERING.md` REQ-PROG-1, section 3.7, the file table, the
  verification plan, and DEC-5 (now naming H-12); the developer and AI agent
  guides. `HANDOFF.md`: H-7 removed, H-12 added.
- Verification: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets --all-features -- -D warnings`, `cargo test --workspace
  --all-targets --all-features`, the doc tests, and `cargo deny check` pass (two
  accepted advisories). `tests/progress.rs` (new) runs the library against the
  fake `adb`: plan and per-file order, dry run, deletions, and a failing copy
  that stops the sync.
- Not exercised: native backend and real devices; CI on GitHub; Windows (the
  tests are `cfg(unix)`); any UI, since none exists yet.
- Notes: the tests set `FAKE_ADB_ROOT` in the process environment under a lock,
  because the library reads the environment, not a per-test setting.
- Review follow-up: Copilot found that the `tests/progress.rs` tests pinned only
  `--adb-bin`, so inherited configuration (`native` or `auto`) could have sent
  `--del` to a real device's `/sdcard/dst`. The tests now pass `--config` with
  an empty file and `--adb-backend external`, and run in a clean environment;
  a new test sets a hostile native, Wi-Fi, no-fallback environment and fails
  without the pin.

---

## feat/self-reporting: `--libs-version` and `--sbom` embedded at build time

- Branch: `feat/self-reporting`, base `main`
- Entry written: 2026-11-19T16:13:00Z
- Worked on by: Byron Scott Jones (owner, reviewer); Claude Sonnet 5.5, via
  Claude Code (author)
- What it did:
  - Added `adbsync --libs-version` and `adbsync --sbom`, flag-style subcommands
    that stand alone, need no config, device, or `adb`, and end quietly on a
    closed pipe (`adbsync config init --stdout` got the same fix).
  - Added `build.rs`, which writes the dependency list (identical to `make
    libs-version`) and the SBOM into `OUT_DIR`; `src/self_report.rs` embeds
    them with `include_str!`. The SBOM comes from `cargo-cyclonedx` when it is
    installed; otherwise the build prints a warning and generates a minimal
    CycloneDX 1.5 document (names, versions, package URLs; the property
    `adbsync:sbom-source` says `minimal`).
  - Added the build variable `ADBSYNC_SBOM` (`auto`, `minimal`, `full`);
    `make release/package` sets `full` and requires `cargo-cyclonedx`.
  - The logic that can be tested without a build is in `build_support.rs`,
    shared by `build.rs` and the unit tests.
  - Found that the full SBOM lists 15 optional dependencies of `Cargo.lock`
    that are not compiled (through `rcgen`), so it is a superset of
    `--libs-version`; the integration test and the spec say so.
  - Added H-11 (structured handoff items and a tool) to `HANDOFF.md`.
- Spec and docs: `ENGINEERING.md` REQ-SELF-1, section 3.6, the options table,
  the file table, the Makefile paragraph, and the verification plan; `README.md`,
  the end-user, developer, and AI agent guides. `HANDOFF.md`: H-10 removed, H-11
  added.
- Verification: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets --all-features -- -D warnings`, `cargo test --workspace
  --all-targets --all-features`, the doc tests, and `cargo deny check` pass (two
  accepted advisories). New tests: library formatting, mode and plan, and the
  minimal SBOM (unit); `--libs-version` equals `scripts/libs-version.sh`; the
  SBOM lists every library; stand-alone flags; no config needed; closed pipe (the
  closed-pipe tests failed before the fix). By hand in a temporary copy: the
  fallback with the tool hidden, `minimal`, `full` without the tool (build
  fails), an invalid value (fails, not echoed), the tool restored, and `make
  release/package` (packaged binary carries the full SBOM and 116 libraries).
- Not exercised: the missing-`cargo-cyclonedx` build has no automated test; Linux
  and Windows builds; CI on GitHub; `cargo-cyclonedx` versions other than 0.5.10;
  the token baseline asked for in H-11.
- Notes: Cargo does not rerun `build.rs` when `cargo-cyclonedx` is installed
  after a build; the warning and the spec say how to refresh.

---

## feat/config-layout: layered configuration and `adbsync config init`

- Branch: `feat/config-layout`, base `main`
- Entry written: 2026-11-19T15:57:11Z
- Worked on by: Byron Scott Jones (owner, reviewer); Claude Sonnet 5.5, via
  Claude Code (author)
- What it did:
  - Layered the configuration from six sources, lowest first: built-in
    defaults, the global file `adbsync_config.toml` (system-wide, then user),
    the environment-specific file `adbsync_config_<name>.toml` (read only when
    `ADBSYNC_ENV=<name>` is set), the local file `adbsync_config_local.toml` in
    the working directory, `ADBSYNC_*` variables, and the command line. Scalars
    take the highest source; `external-flags` and `external-options` add up
    across sources.
  - Added platform directories (Linux, macOS, Windows; `XDG_CONFIG_HOME`
    overrides the user directory) and the `ADBSYNC_ADB_*` variables
    (`src/config_env.rs`). `--config PATH` replaces the file layers only.
  - Kept the old names (`adbsync.toml`, `.adbsync.toml`, and the old user
    `config.toml`) as deprecated fallbacks below every new file, with a warning
    (DEC-3).
  - Added `adbsync config init [--stdout | --path FILE] [--force]`
    (`src/config_init.rs`, `src/default_config.toml`); it keeps an existing file
    unless `--force` is given. Configuration errors name the file, line, and
    column, or the variable, and never echo a value. `.gitignore` lists the
    local file.
  - Ran the corrected `handoff` skill on this branch and corrected it again:
    the lint summary line was misdescribed, and it now covers the order of the
    stamps, splitting an item, the leftover traces of a finished item, and the
    shell's pipe status.
  - Review follow-up: an unknown encoding label (from the variable, the file,
    or `--adb-encoding`) is rejected at startup without echoing it; a config
    file that cannot be reached is an error instead of being skipped; the old
    user file is found on Windows through `XDG_CONFIG_HOME` and `%USERPROFILE%`
    again, even with no new user directory; the test fixture clears every
    `ADBSYNC_ADB_*` variable and the tests that bypassed it now use it; and the
    migration guide says to move the renamed user file on macOS and Windows.
    Each code fix has a regression test that failed before it.
  - Split old H-5: this branch finished the configuration half; the
    self-reporting half is the new item H-10, with the owner's decision on
    embedding recorded in it.
- Spec and docs: `ENGINEERING.md` sections 3.1, 3.3, 3.4, REQ-CFG-2, REQ-CFG-3,
  the file table, the error table, the verification plan, and DEC-3;
  `README.md`, `docs/end-user-guide.md`, `docs/developer-guide.md`,
  `docs/ai-agent-guide.md`; `HANDOFF.md` H-5 removed and H-10 added (H-7 no
  longer blocked by H-5; the SBOM-embedding decision and the stale known issues
  removed).
- Verification: the tests were written first and failed first: new unit tests
  in `src/config_file.rs`, `src/config_env.rs`, and `src/config_init.rs`, 14 new
  integration tests in `tests/cli.rs` that run every layer through the real
  binary against the fake `adb`, and new tests in `tests/spec.rs`. Three
  precedence mutations (scalar order reversed in the merge, local file applied
  before the environment file, environment variables applied under the files)
  each made a test fail and were reverted. `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
  `cargo test --workspace --all-targets --all-features`,
  `cargo test --workspace --doc --all-features` (no doc tests yet), and
  `cargo deny check` (two accepted advisories) pass, and so does
  `make docs/check`.
- Not exercised: Windows and the system-wide directories on a real host (the
  macOS `/Library/Application Support` and Windows `%PROGRAMDATA%` paths are
  tested as path computation only); CI on GitHub; a real device with a
  layered configuration; terminal color; the `handoff` skill after this round
  of corrections (not run again), and its installed copy until the owner runs
  the installer again.
- Notes: the `handoff` skill ran on this branch as its second real run; its
  findings are applied in `docs/handoff-skill.md`. The findings of both runs,
  what is fixed, and what needs a tool are written down in
  `docs/handoff-skill-issues.md`, a brief for a separate session under
  `~/.agents` that will make the skill generic.

---

## feat/handoff-tooling: document stamp script, docs check, and handoff skill draft

- Branch: `feat/handoff-tooling`, base `main`
- Entry written: 2026-11-19T13:55:11Z
- Worked on by: Byron Scott Jones (owner, reviewer); Claude Sonnet 5.5, via
  Claude Code (author)
- What it did:
  - Added `scripts/docs-stamp.sh`: it prints the current UTC time, and with
    `--apply` rewrites the three timestamp lines (`Last updated` and `Results
    last verified` in `HANDOFF.md`, `Last reviewed against the code` in
    `ENGINEERING.md`). It writes nothing unless all three lines exist.
  - Added `make docs/check` (Markdown lint with `markdownlint-cli2` pinned by
    `MARKDOWNLINT_VERSION`, then `tests/docs.rs` and `tests/spec.rs`) and
    `make docs/stamp`. `ci/lint` now runs `docs/check`, so the Markdown lint
    runs in CI for the first time.
  - Added `globs` to `.markdownlint-cli2.jsonc`: without it `make docs/check`
    linted zero files and so checked nothing. `make docs/check` now also fails
    when the linter reports no files checked.
  - Added `docs/changelog-entry-template.md`, the entry every branch fills in.
  - Added tests that fail when `HANDOFF.md` lists an item the changelog says
    was removed, when `ENGINEERING.md` names an item the handoff no longer
    lists, when the handoff repeats an item ID, and when the template loses a
    field. The last check found three stale item references in
    `ENGINEERING.md` (H-3 and H-4, already done), which are now reworded.
  - Drafted the `handoff` skill in `docs/handoff-skill.md`, ran it once on this
    branch, and corrected it from the run: a path for fixing an existing entry
    and refreshing its stamp, reading the real diff, fetching first, the banned
    phrases, a check that the lint saw files, the order of bullets and stamp,
    and a "Not exercised" checklist. Added
    `scripts/install-handoff-skill.sh`, which installs it at user level
    (`~/.agents/skills/handoff/`) with the stamp script and the template. The
    sandbox cannot write `~/.agents`, so the owner runs the installer.
- Spec and docs: `ENGINEERING.md` sections 6, 10, and 11 (file table, Makefile
  targets, pinned tools, verification plan); `docs/developer-guide.md`;
  `HANDOFF.md` H-9 removed; the skill is installed at user level.
- Verification: the new tests were written first and failed (the stamp script
  was missing, and the spec held stale item references). Each of the item
  tests, and the template test, was then mutated (an `H-9 removed.` line, a
  stale `H-4` in the spec, a missing template field) and failed as intended,
  and the files were restored. The installer is tested against a temporary
  skills directory. `cargo fmt --all -- --check`, clippy with
  `-D warnings`, the full test suite, the doc tests (none exist yet),
  `cargo deny check`, and `make docs/check` pass. The zero-file guard was tested
  by removing the `globs` line, which made `make docs/check` fail, and the line
  was restored. The skill was run once, from `docs/handoff-skill.md` by an
  agent following its steps, to check the entry and the handoff against the
  diff.
- Not exercised: the corrected skill (not run again) and the installer against
  the real `~/.agents/skills` (tested only against a temporary directory; the
  sandbox cannot write there); `make docs/check` inside GitHub Actions (CI has not run, and `npx` needs network access there);
  `scripts/docs-stamp.sh` on a GNU/Linux host (it avoids `sed -i` and uses only
  `awk`, `grep`, and `date -u`, but was run on macOS only); Windows.

---

## feat/logging-levels: named log levels, stderr, and color rules

- Branch: `feat/logging-levels`, base `main`
- Entry written: 2026-11-17T22:54:18Z
- Worked on by: Byron Scott Jones (owner, reviewer); Claude Sonnet 5.5, via
  Claude Code (author)
- What it did:
  - Added the levels `none`, `minimal`, `normal` (the default, and the output
    of earlier versions), and `verbose`, chosen with `--log-level`, the
    `ADBSYNC_LOG` variable, or `[logging] level` in the config file, in that
    order of precedence. `-v` is `verbose`, `-q` is `minimal`, and `-qq` is
    `none`.
  - `--no-color` now works with every level. Color is also off for a non-empty
    `NO_COLOR`, `TERM=dumb`, and when standard error is not a terminal.
  - **Behavior change:** logs now go to standard error instead of standard
    output. A script that read the trees or `SYNCING` lines from stdout must
    read stderr.
  - The config file is read before logging starts, so the config key takes
    effect.
  - A bad `ADBSYNC_LOG` value is an error that does not echo the value.
  - Review follow-up: a config parse error no longer echoes the rejected value
    (it gives path, line, and column only), and an `ADBSYNC_LOG` value that is
    not valid Unicode is now rejected instead of treated as unset. Each has a
    regression test that failed before the fix.
- Spec and docs: `ENGINEERING.md` REQ-LOG-1, REQ-LOG-2, sections 3.1 to 3.3
  and 3.5, DEC-2; README; `HANDOFF.md` H-6 removed.
- Verification: unit tests for level resolution and color rules; 23 new
  integration test cases drive the real binary through every level, every source,
  the precedence order, and error cases. Mutating the code (logs to stdout,
  `minimal` set to `info`) made them fail. Color was checked on a real
  pseudo terminal in a temporary copy of the project: on by default, off for
  `--no-color`, `NO_COLOR=1`, and `TERM=dumb`, and an empty `NO_COLOR` is
  ignored. Not exercised: Windows, and color through the automated tests
  (they run without a terminal).

---

## chore/makefile-standard-layout: Makefile to the standard layout

- Branch: `chore/makefile-standard-layout`, base `main`
- Entry written: 2026-11-17T22:47:41Z
- Worked on by: Byron Scott Jones (owner, reviewer); Claude Sonnet 5.5, via
  Claude Code (author)
- What it did:
  - Rewrote the `Makefile` in the twelve-section layout (strict shell flags,
    `guard/tool-%` and `guard/env-%`, `build/*`, `run/*`, `fmt/check`, `lint`,
    `test/*`, `coverage`, `deny`, `release/*`, `ci/*`, `clean`, `distclean`,
    `purge`, grouped `.PHONY`). It works with GNU Make 3.81.
  - Added `libs-version`, `sbom`, and `sbom/install` (`cargo-cyclonedx`
    0.5.10, pinned), `make changelog/status`, and the scripts behind them in
    `scripts/`.
  - The CI workflow now calls the `ci/*` targets instead of repeating cargo
    commands.
  - Renamed `fmt-check` to `fmt/check` and `release` to `build/release`.
  - Found a flaw in the standard's own `purge` example: listing `distclean` as
    a prerequisite removes files before `CONFIRM=yes` is checked. `purge` now
    checks first and then calls `distclean`.
- Spec and docs: `ENGINEERING.md` section 10 and the file table; README;
  `HANDOFF.md` H-3 removed.
- Verification: in a copy under a temporary directory, with a temporary Cargo
  install root, `make ci/all` passed (format, lint, audit, 82 tests, release
  build, package, checksums), `release/verify` passed, `purge` refused without
  `CONFIRM=yes` and left files alone, and `clean` succeeded twice. The SBOM has
  131 components and no dev-only crates. Not exercised: `make coverage`
  (`cargo-llvm-cov` is not installed), the CI workflow on GitHub, and Linux.

---

## fix/quote-external-adb-arguments: quote arguments for the external backend

- Branch: `fix/quote-external-adb-arguments`, base `main`
- Entry written: 2026-11-17T22:34:35Z
- Worked on by: Byron Scott Jones (owner, reviewer); Claude Sonnet 5.5, via
  Claude Code (author)
- What it did:
  - **Fixed command injection through file names.** The external backend gave
    `adb shell` unquoted arguments, which the device shell splits and expands,
    so a file name with a space, quote, `;`, `$()`, or backquote failed or ran
    a command on the device. Arguments now go through `shell_join` as one
    command line, as the native backend already did. Earlier versions are
    affected when the external backend is used with such names.
  - Made the fake `adb` run the command line through `sh`, as a device does,
    and added four integration tests with ten awkward names (push, directory
    push, pull, and `--del`) that also check no injected command ran.
- Spec and docs: `ENGINEERING.md` REQ-NFR-2 exception removed; `HANDOFF.md`
  H-8 removed.
- Verification: formatting, tests, and the new tests, which failed before the
  fix (three of four; pull already worked) and pass after.
- Device verification (2026-11-17T22:40:36Z): on a Samsung SM-S938U1 with the external backend
  and `--no-adb-fallback`, a disposable folder received eight names with
  spaces, quotes, `;`, `$()`, backquotes, `&`, and `$HOME` correctly; a second
  push copied nothing; a pull returned an identical tree; `--del` removed only
  the extra entries; no injected command ran. The test folder was removed.
  Found while testing: Android shared storage rejects names with `|`, `*`,
  `"`, `?`, `<`, `>`, `:`, or `\`, and `adbsync` then reports only a generic
  `adb push` failure; and `--dry-run` is rejected after the subcommand.

---

## feat/tests-and-ci: integration tests, drift tests, CI, hook, and a removal fix

- Branch: `feat/tests-and-ci`, base `main` (it was stacked on
  `chore/rust-toolchain-and-lints` while that branch was open)
- Entry written: 2026-11-17T22:15:08Z
- Worked on by: Byron Scott Jones (owner, reviewer); Claude Sonnet 5.5, via
  Claude Code (author)
- What it did:
  - Added a Python fake `adb` and 33 integration tests that run the binary
    against it (push, pull, dry run, updates, `--del`, `--delete-excluded`,
    excludes, type overwrites, symlinks, permissions, exit codes, config, and
    fallback), plus `rstest` unit tests.
  - **Fixed data loss.** Updating one newer file ran `rm -r` on the whole
    destination directory and copied back only the changed file, so unchanged
    siblings were deleted, in both push and pull. The same flaw let
    `--delete-excluded` remove the synced siblings of an excluded file, let
    `--del` remove excluded files inside a destination-only directory, and
    made `--del` with `--delete-excluded` remove a file twice (an error on a
    device). Removal is now planned by a pure function from the full trees, so
    a directory that exists on both sides is never removed as a whole.
    Versions before this change are affected.
  - Added `tests/spec.rs` (the specification matches the dependency table,
    `rust-version`, CI toolchain, command line options, error messages, and
    requirement IDs) and `tests/docs.rs` (no commit ids, pull request numbers,
    or merge state; timestamps present).
  - Added `.github/workflows/ci.yml` from the standard snippet (manual by
    default, Linux and macOS, toolchain 1.98) and `scripts/githooks/pre-commit`.
- Spec and docs: `ENGINEERING.md` REQ-SAFE-5, section 5.5 (removal planning),
  sections 5.1, 6, 9, 10, 11; README and developer guide.
- Verification: `cargo fmt --check`, `cargo clippy -D warnings`, all tests,
  and `cargo deny check` pass locally. Each drift test was shown to fail by
  altering the specification (and, for `tests/docs.rs`, `HANDOFF.md`) once and
  restoring it. The integration tests that exposed the bugs failed before the
  fix and pass after. Not exercised: the CI workflow on GitHub, a real device
  (the fake `adb` mimics `ls`, `rm`, `mkdir`, `touch`, `push`, and `pull`), and
  Windows.
- Review follow-up (2026-11-17T22:26:44Z): GitHub Copilot's review found three gaps, all
  fixed. The pre-commit hook now also runs when the project documents,
  `tests/`, the toolchain files, or the CI workflow are staged. Three pull
  regression tests were added (they fail on the code before the fix, which
  confirms pull was affected). The dependency drift test now also fails on a
  stale row in the specification.
- Notes: the fake `adb` also accepts a single quoted argument, ready for
  `HANDOFF.md` H-8. The snippet's action pins were checked against GitHub and
  all four commits exist.

---

## chore/rust-toolchain-and-lints: toolchain, lints, error handling, dependency policy

- Branch: `chore/rust-toolchain-and-lints`, base `main` (it was stacked on
  `chore/agent-guidance` while that branch was open)
- Entry written: 2026-11-17T21:52:31Z
- Worked on by: Byron Scott Jones (owner, reviewer); Claude Sonnet 5.5, via
  Claude Code (author)
- What it did:
  - Added `rustfmt.toml`, `clippy.toml`, `rust-toolchain.toml` (channel 1.98),
    `rust-version = "1.98"`, and the standard `[lints]` tables.
  - Fixed every resulting finding with no behavior change: removed library
    `unwrap` calls (regexes now build through one documented helper in
    `LazyLock` statics), added `# Errors` and `# Panics` docs, `#[must_use]`,
    and `Debug` implementations, merged identical match arms, and split the
    long `run` and `diff_trees` functions (a private `DiffContext` carries the
    shared settings; the public `diff_trees` signature is unchanged).
  - Added `deny.toml`, updated the locked `rustls`, `rustls-webpki`, `rustix`,
    and `chacha20` to clear their advisories, and recorded two advisories with
    no available fix as time-boxed exceptions (DEC-6).
  - Found that the external ADB backend does not quote arguments passed to
    `adb shell`; recorded as an exception to REQ-NFR-2 and HANDOFF item H-8,
    not changed here.
  - Backfilled the changelog for the Makefile work and the asset files that
    reached `main` while the previous phase was open.
- Spec and docs: `ENGINEERING.md` sections 7, 9, 10, 12 (REQ-NFR-2 exception,
  DEC-5 library choice, DEC-6); `HANDOFF.md` rebuilt for the remaining work.
- Verification: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets --all-features -- -D warnings`, `cargo test --workspace
  --all-targets --all-features` (20 tests, 4 added), `cargo test --workspace
  --doc --all-features`, and `cargo deny check` all pass. Not exercised: a real
  device, and the Windows-only code paths (not compiled on this host).
- Notes: `adb_client` 4.0.0 compiles unchanged but still uses the flagged
  `rsa` and `chrono`, so it was not adopted. `rustup` is not installed on this
  host, so `rust-toolchain.toml` is not enforced locally.

---

## chore/agent-guidance: agent files, specification, handoff, and changelog

- Branch: `chore/agent-guidance`, base `main`
- Entry written: 2026-11-17T21:42:42Z
- Worked on by: Byron Scott Jones (owner, reviewer); Claude Sonnet 5.5, via
  Claude Code (author of the review and these documents)
- What it did:
  - Reviewed the project against `~/.agents` and produced a five-phase plan,
    plus a sixth phase for a terminal UI.
  - Added `AGENTS.md` and an `agents/` folder with project snapshots of the
    relevant topic files and the Rust snippets.
  - Added `ENGINEERING.md` (primary specification), `HANDOFF.md`, and this
    file, with backfilled history below.
  - Added `.markdownlint.json`, linked the new documents from `README.md`, and
    updated the guides in `docs/` to route to them.
- Spec and docs: `ENGINEERING.md` created (all sections; REQ-CLI-1 through
  REQ-NFR-4; DEC-1 through DEC-5).
- Verification: Markdown linted with `markdownlint-cli2`. Two claims in the
  specification were checked against the built binary (`--no-color -v` is
  rejected with exit 2; the version string). No Rust code changed, so the build
  and tests were not re-run for this change.
- Notes: The baseline found `clippy -D warnings` failing and `cargo deny check`
  failing; see `HANDOFF.md` H-1 and H-2. Rust tests could not be linked in the
  agent sandbox and are unverified.

---

## add-makefile-support: Makefile task runner (backfilled)

- Branch: `add-makefile-support`, base `main`
- Backfilled on 2026-11-17T21:52:31Z from repository history.
- Worked on by: Byron Scott Jones (author, reviewer, merger); Claude Sonnet 5,
  via Claude Code (named in the commit trailer; exact model version as
  recorded there)
- What it did: added a `Makefile` that wraps the cargo workflow (`build`,
  `release`, `test`, `fmt`, `clippy`, `check`, `install`, and others) with a
  self-documenting `make help`, and pointed the README and developer guide at
  it.
- Spec and docs: README and `docs/developer-guide.md`.
- Verification: not recorded.
- Notes: the Makefile does not yet follow the standard layout; see
  `HANDOFF.md` H-3.

---

## assets: architecture diagram (backfilled, direct to `main`)

- Branch: committed directly to `main`
- Backfilled on 2026-11-17T21:52:31Z from repository history.
- Worked on by: Byron Scott Jones (author)
- What it did: added `assets/architecture-diagram.png` and an `assets/README.md`
  describing it.
- Spec and docs: none.
- Verification: not applicable.
- Notes: the diagram is not yet reflected in `ENGINEERING.md`; check it against
  section 6 when the architecture next changes.

---

## add-adb-client: native ADB backend and documentation (backfilled)

- Branch: `add-adb-client`, base `main`
- Backfilled on 2026-11-17T21:42:42Z from repository history; the original
  work was not recorded at the time, so details are summarized from the commit
  messages.
- Worked on by: Byron Scott Jones (author, reviewer, merger); an AI agent (not
  recorded); Copilot Autofix (two review-suggested fixes, shown by commit
  trailers)
- What it did: added the native `adb_client` backend (USB and Wi-Fi) with
  external fallback; documented backing up Android shared storage; replaced
  hard-coded device addresses in examples with placeholders; applied two
  automated pull request review fixes.
- Spec and docs: README and the three guides in `docs/`.
- Verification: not recorded. The README states a live wireless-ADB smoke test
  covered push, pull, excludes, and scoped `--del`.
- Notes: none.

---

## initial-implementation: first Rust adbsync (backfilled, direct to `main`)

- Branch: committed directly to `main`
- Backfilled on 2026-11-17T21:42:42Z from repository history.
- Worked on by: Byron Scott Jones (author); an AI agent (not recorded)
- What it did: created the crate with the CLI, local and Android filesystem
  adapters, the external ADB backend, the Android `ls` parser, the typed sync
  tree, the pure sync planner, and unit tests.
- Spec and docs: README and the guides in `docs/`.
- Verification: not recorded.
- Notes: none.
