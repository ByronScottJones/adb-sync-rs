# HANDOFF: adb-sync-rs

This file holds only open work. It describes the project as it will be once the
branch that ships it merges. History is in [`CHANGELOG.md`](CHANGELOG.md) and
the specification is [`ENGINEERING.md`](ENGINEERING.md).

## 1. Status

- Last updated: 2026-11-17T21:52:31Z
- In flight: none. The branch `chore/rust-toolchain-and-lints` completes phase 2
  (toolchain, lints, error handling, dependency policy).
- Results last verified 2026-11-17T21:52:31Z:
  - `cargo fmt --all -- --check`: passes.
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`:
    passes.
  - `cargo test --workspace --all-targets --all-features`: passes.
  - `cargo test --workspace --doc --all-features`: passes (no doc tests yet).
  - `cargo deny check`: passes, with two accepted advisories (`ENGINEERING.md`
    DEC-6, review by 2027-02-17).
  - CI: none exists yet.

## 2. Resume here

Next step is H-4 (tests, CI, hooks), then H-3 (Makefile). Branch from `main` as
`feat/tests-and-ci`. Run first:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo deny check
```

Order of the remaining work: H-4, H-3, H-8, H-6, H-5, H-7. Each is its own
branch and pull request, and the owner reviews and merges each before the next
dependent one starts.

## 3. In progress

None.

## 4. Outstanding work

Owner of every item: Byron Scott Jones, with an AI agent assisting.

| ID | Item | Reason | Acceptance criteria | Blocked by |
| --- | --- | --- | --- | --- |
| H-3 | Makefile to the standard layout | Only a subset of the 12 sections exists | All sections with banners, strict shell flags, `guard/*`, `build/*`, `run/*`, `fmt/check`, `lint`, `test/*`, `coverage`, `libs-version`, `sbom`, `sbom/install`, `release/*`, `ci/*`, `clean`, `distclean`, `purge`, grouped `.PHONY`; `scripts/libs-version.sh` and `scripts/sbom.sh`; `make changelog/status`; pinned `cargo-deny` and `cargo-cyclonedx`; `make`, `make help`, and `make clean` twice succeed | H-4 for `ci/*` |
| H-4 | Tests, CI, and hooks | `tests/` is empty; no CI; the specification can drift from the code | Integration tests with a fake `adb` covering exit codes, `--dry-run`, `--del`, `--force`, and fallback (REQ-SAFE-2..4, REQ-ADB-2); `rstest` for parameterized planner cases; a test that reads `ENGINEERING.md` and fails on drift (shown to fail once); a test that `HANDOFF.md` and `CHANGELOG.md` hold no commit ids or pull request numbers; `.github/workflows/ci.yml` from the snippet, manual by default, with the same toolchain as `rust-toolchain.toml`; the pre-commit hook | none |
| H-5 | Config layout and self-reporting | DEC-3 and the global rule that every executable has `--libs-version` and `--sbom` | Six-level precedence; `adbsync_config*.toml`; platform paths; `ADBSYNC_*` variables; default-file generator; old names read as deprecated fallbacks with a warning; schema validation that never echoes values; `--libs-version` and `--sbom` output match `make libs-version` and `make sbom`; `ENGINEERING.md` section 3 updated | H-3 |
| H-6 | Logging levels and streams | DEC-2 and the current exclusive flag group | Named levels `none`, `minimal`, `verbose` selectable by flag, config, and `ADBSYNC_LOG`; `--no-color` usable with any level; diagnostics to stderr; `NO_COLOR` respected; spec section 3.5 updated | none |
| H-7 | Terminal UI (`ratatui` with `crossterm`) | DEC-5 | Full-window TUI that picks local and Android files and folders, shows the planned `Diff` before running, and monitors transfers (per-file state, bytes, errors, cancel); built on the existing planner and `AdbBackend`; follows `agents/tui.md` (help options, manpage, HTML help, resize handling, keyboard map, `NO_COLOR`, terminal restore on exit and signals, non-interactive fallback); theme colors from config; tests drive it with a fake backend; spec section added | H-4, H-5, H-6; needs an `AdbBackend` transfer-progress hook, since the native backend reports none |
| H-8 | Quote arguments for the external backend | `ShellAdbBackend::shell_lines` passes arguments unquoted to `adb shell`, so file names with spaces or shell metacharacters are re-parsed by the device shell (REQ-NFR-2 exception) | Arguments go through `shell_join`; tests with names containing spaces, quotes, `;`, `$()`, and `*` for both backends using a fake `adb`; `ENGINEERING.md` REQ-NFR-2 exception removed; verified on a device with a disposable path | H-4 for the fake `adb` |

## 5. Decisions needed

- TUI transfer progress on the native backend: add a chunked-copy wrapper in
  the adapter, or accept per-file progress only. Recommendation: per-file
  progress first, byte progress for the external backend.

## 6. Known issues, risks, and unverified areas

- External-backend arguments are not quoted for `adb shell` (H-8). Until it is
  fixed, avoid unusual characters in Android file names, or use the native
  backend.
- Two dependency advisories are accepted until 2027-02-17 (DEC-6). Re-check
  `adb_client` releases for a fixed `rsa` and a maintained time library.
- `--no-color` cannot be combined with `-v` or `-q` (H-6).
- Logs go to stdout, not stderr (H-6).
- Real-device behavior is verified only by the manual procedure in
  `docs/developer-guide.md`. No automated device test exists.
- The native backend reports no transfer progress.

## 7. Environment and access notes

- Inside the agent sandbox, Rust builds print `xcrun` cache errors. They are
  replayed build-script warnings, not failures; check the exit status and the
  `test result` lines.
- GitHub operations go through `ghx` with the owner's token; the owner pushes
  and merges. Never record tokens.
- `cargo-deny` and `cargo-audit` are installed. `cargo-cyclonedx` is not yet;
  H-3 installs it pinned. `rustup` is not installed on this host (Rust comes
  from Homebrew), so `rust-toolchain.toml` is advisory here and enforced
  where `rustup` is used, such as CI.

## 8. Cleanup debt

- None.
