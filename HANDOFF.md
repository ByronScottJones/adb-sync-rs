# HANDOFF: adb-sync-rs

This file holds only open work. It describes the project as it will be once the
branch that ships it merges. History is in [`CHANGELOG.md`](CHANGELOG.md) and
the specification is [`ENGINEERING.md`](ENGINEERING.md).

## 1. Status

- Last updated: 2026-11-17T21:42:42Z
- In flight: none. The branch `chore/agent-guidance` completes phase 1 of the
  standards plan (agent files, specification, handoff, and changelog).
- Build, test, and CI results, last verified 2026-11-17T21:42:42Z, before any
  code change:
  - `cargo fmt --all -- --check`: passes.
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`:
    fails (`chunks_exact_to_as_chunks` at `src/cli.rs`).
  - `cargo test`: not verified. Linking failed in the agent sandbox on an
    `xcrun` cache error. Run it outside the sandbox first (see section 2).
  - `cargo deny check`: fails (no `deny.toml`; advisory RUSTSEC-2026-0382 on
    `rustls-webpki` 0.103.14; yanked `chacha20` 0.10.1).
  - CI: none exists yet.

## 2. Resume here

Next step is H-1. Run these first, outside the agent sandbox, to record the
real baseline:

```sh
cargo test --workspace --all-targets --all-features
cargo test --workspace --doc --all-features
```

Then branch from `main` as `chore/rust-toolchain-and-lints`.

Order of the remaining work: H-1, H-2, H-4, H-3, H-6, H-5, H-7. Each is its
own branch and pull request, and the owner reviews and merges each before the
next dependent one starts.

## 3. In progress

- `add-makefile-support`: holds the first Makefile task runner (commit
  "feat: add Makefile task runner for cargo workflow"). It has no `CHANGELOG.md`
  entry yet, because the changelog lands with phase 1. Add its entry when that
  branch is updated from `main`. H-3 rebuilds the Makefile and must start after
  this branch lands, to avoid conflicts in `Makefile` and `README.md`.

## 4. Outstanding work

Owner of every item: Byron Scott Jones, with an AI agent assisting.

| ID | Item | Reason | Acceptance criteria | Blocked by |
| --- | --- | --- | --- | --- |
| H-1 | Rust toolchain, lints, and error handling | Clippy fails today; the guidance requires `[lints]`, no `unwrap` in library code, and `rustfmt.toml` | Fix `src/cli.rs` clippy error; add `rustfmt.toml`, `rust-version`, `rust-toolchain.toml`, and the `[lints]` block from `agents/rust_style_guide.md`; remove library `unwrap` and `expect`; add `# Errors` and `# Panics` docs; the four-command pipeline passes with `-D warnings` | none |
| H-2 | Dependency policy | `cargo deny check` fails | Add `deny.toml` from `agents/snippets/rust/cargo_deny.toml`; run `cargo update -p rustls-webpki -p chacha20` and clear the advisories (time-boxed ignores with owner and expiry only if an update cannot); `cargo deny check` passes; `rust-version` recorded in `ENGINEERING.md` section 9 | H-1 |
| H-3 | Makefile to the standard layout | Only a subset of the 12 sections exists | All sections with banners, strict shell flags, `guard/*`, `build/*`, `run/*`, `fmt/check`, `lint`, `test/*`, `coverage`, `libs-version`, `sbom`, `sbom/install`, `release/*`, `ci/*`, `clean`, `distclean`, `purge`, grouped `.PHONY`; `scripts/libs-version.sh` and `scripts/sbom.sh`; `make changelog/status`; `make`, `make help`, and `make clean` twice succeed | `add-makefile-support` landed; H-4 for `ci/*` |
| H-4 | Tests, CI, and hooks | `tests/` is empty; no CI; the specification can drift from the code | Integration tests with a fake `adb` covering exit codes, `--dry-run`, `--del`, `--force`, and fallback (REQ-SAFE-2..4, REQ-ADB-2); `rstest` for parameterized planner cases; a test that reads `ENGINEERING.md` and fails on drift (shown to fail once); a test that `HANDOFF.md` and `CHANGELOG.md` hold no commit ids or pull request numbers; `.github/workflows/ci.yml` from the snippet, manual by default; the pre-commit hook | H-1, H-2 |
| H-5 | Config layout and self-reporting | DEC-3 and the global rule that every executable has `--libs-version` and `--sbom` | Six-level precedence; `adbsync_config*.toml`; platform paths; `ADBSYNC_*` variables; default-file generator; old names read as deprecated fallbacks with a warning; schema validation that never echoes values; `--libs-version` and `--sbom` output match `make libs-version` and `make sbom`; `ENGINEERING.md` section 3 updated | H-3 |
| H-6 | Logging levels and streams | DEC-2 and the current exclusive flag group | Named levels `none`, `minimal`, `verbose` selectable by flag, config, and `ADBSYNC_LOG`; `--no-color` usable with any level; diagnostics to stderr; `NO_COLOR` respected; spec section 3.5 updated | H-1 |
| H-7 | Terminal UI | DEC-5 | Full-window TUI that picks local and Android files and folders, shows the planned `Diff` before running, and monitors transfers (per-file state, bytes, errors, cancel); built on the existing planner and `AdbBackend`; follows `agents/tui.md` (help options, manpage, HTML help, resize handling, keyboard map, `NO_COLOR`, terminal restore on exit and signals, non-interactive fallback); theme colors from config; tests drive it with a fake backend; spec section added | H-1, H-4, H-5, H-6; needs an `AdbBackend` transfer-progress hook, since the native backend reports none |

## 5. Decisions needed

- TUI library: `ratatui` with `crossterm` is the recommendation (maintained,
  pure Rust, cross-platform). Alternative: `cursive`. Decide before H-7 starts.
- TUI transfer progress on the native backend: add a chunked-copy wrapper in
  the adapter, or accept per-file progress only. Recommendation: per-file
  progress first, byte progress for the external backend.

## 6. Known issues, risks, and unverified areas

- `--no-color` cannot be combined with `-v` or `-q` (H-6).
- Logs go to stdout, not stderr (H-6).
- Real-device behavior is verified only by the manual procedure in
  `docs/developer-guide.md`. No automated device test exists.
- The native backend reports no transfer progress.
- A broad pedantic lint pass in H-1 touches most source files, so it needs its
  own reviewable pull request.

## 7. Environment and access notes

- The agent sandbox cannot link Rust test binaries on this macOS host (an
  `xcrun` cache error). Run `cargo test` outside the sandbox or in your shell.
- GitHub operations go through `ghx` with the owner's token; the owner pushes
  and merges. Never record tokens.
- `cargo-deny` and `cargo-audit` are installed. `cargo-cyclonedx` is not yet;
  H-3 installs it pinned.

## 8. Cleanup debt

- None.
