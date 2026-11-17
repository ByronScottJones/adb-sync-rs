# HANDOFF: adb-sync-rs

This file holds only open work. It describes the project as it will be once the
branch that ships it merges. History is in [`CHANGELOG.md`](CHANGELOG.md) and
the specification is [`ENGINEERING.md`](ENGINEERING.md).

## 1. Status

- Last updated: 2026-11-17T22:15:08Z
- In flight: none. The branch `feat/tests-and-ci` completes phase 3 (integration
  tests, drift tests, CI, pre-commit hook, and a fix for destination removal).
- Results last verified 2026-11-17T22:15:08Z:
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

Next step is H-3 (Makefile) or H-8 (quote external-backend arguments); both can
use the fake `adb`. Branch from `main`. Run first:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo deny check
```

Order of the remaining work: H-8, H-3, H-6, H-5, H-7. Each is its own
branch and pull request, and the owner reviews and merges each before the next
dependent one starts.

## 3. In progress

None.

## 4. Outstanding work

Owner of every item: Byron Scott Jones, with an AI agent assisting.

| ID | Item | Reason | Acceptance criteria | Blocked by |
| --- | --- | --- | --- | --- |
| H-3 | Makefile to the standard layout | Only a subset of the 12 sections exists | All sections with banners, strict shell flags, `guard/*`, `build/*`, `run/*`, `fmt/check`, `lint`, `test/*`, `coverage`, `libs-version`, `sbom`, `sbom/install`, `release/*`, `ci/*`, `clean`, `distclean`, `purge`, grouped `.PHONY`; `scripts/libs-version.sh` and `scripts/sbom.sh`; `make changelog/status`; pinned `cargo-deny` and `cargo-cyclonedx`; `ci/*` targets that the workflow calls; `make`, `make help`, and `make clean` twice succeed | none |
| H-5 | Config layout and self-reporting | DEC-3 and the global rule that every executable has `--libs-version` and `--sbom` | Six-level precedence; `adbsync_config*.toml`; platform paths; `ADBSYNC_*` variables; default-file generator; old names read as deprecated fallbacks with a warning; schema validation that never echoes values; `--libs-version` and `--sbom` output match `make libs-version` and `make sbom`; `ENGINEERING.md` section 3 updated | H-3 |
| H-6 | Logging levels and streams | DEC-2 and the current exclusive flag group | Named levels `none`, `minimal`, `verbose` selectable by flag, config, and `ADBSYNC_LOG`; `--no-color` usable with any level; diagnostics to stderr; `NO_COLOR` respected; spec section 3.5 updated | none |
| H-7 | Terminal UI (`ratatui` with `crossterm`) | DEC-5 | Full-window TUI that picks local and Android files and folders, shows the planned `Diff` before running, and monitors transfers (per-file state, bytes, errors, cancel); built on the existing planner and `AdbBackend`; follows `agents/tui.md` (help options, manpage, HTML help, resize handling, keyboard map, `NO_COLOR`, terminal restore on exit and signals, non-interactive fallback); theme colors from config; tests drive it with a fake backend; spec section added | H-5, H-6; needs an `AdbBackend` transfer-progress hook, since the native backend reports none |
| H-8 | Quote arguments for the external backend | `ShellAdbBackend::shell_lines` passes arguments unquoted to `adb shell`, so file names with spaces or shell metacharacters are re-parsed by the device shell (REQ-NFR-2 exception) | Arguments go through `shell_join`; tests with names containing spaces, quotes, `;`, `$()`, and `*` for both backends using the fake `adb` (it already accepts a single quoted argument); `ENGINEERING.md` REQ-NFR-2 exception removed; verified on a device with a disposable path | none |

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
