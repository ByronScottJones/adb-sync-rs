# Developer Guide

The requirements and design rules live in [`ENGINEERING.md`](../ENGINEERING.md);
this guide is the hands-on companion. Outstanding work is in
[`HANDOFF.md`](../HANDOFF.md).

## Architecture

The crate is split around three boundaries:

- CLI/config parsing in `src/cli.rs`.
- Pure sync planning in `src/sync.rs` and `src/tree.rs`.
- Side-effecting filesystem and ADB adapters in `src/fs/` and `src/adb/`.

The planner should stay independent of subprocesses, real filesystems, and
logging side effects beyond trace/debug diagnostics. This keeps the riskiest
sync behavior unit-testable without a phone.

## Main Modules

- `src/main.rs`: parse CLI, initialize logging, run sync.
- `src/cli.rs`: `clap` definitions, config-file merge, and conversion into
  `Config`.
- `src/config_file.rs`: TOML config-file structures, locations, layering, and
  merge rules; `src/config_env.rs`: `ADBSYNC_*` variables;
  `src/config_init.rs`: the default-file generator.
- `src/sync.rs`: path normalization, exclude handling, tree diffing, and plan
  execution.
- `src/tree.rs`: typed file/directory tree representation and tree logging.
- `src/fs/mod.rs`: `FileSystem` trait and shared traversal behavior.
- `src/fs/local.rs`: local filesystem adapter.
- `src/fs/android.rs`: Android filesystem adapter using an `AdbBackend`.
- `src/adb/mod.rs`: external and native ADB backends, fallback selection, and
  executable discovery.
- `src/adb/parser.rs`: Android `ls` output parser.
- `src/error.rs`: user-facing error model.
- `src/logging.rs`: tracing subscriber setup.
- `src/progress.rs`: `SyncEvent` and `SyncObserver`; `sync::run_with_observer`
  reports each step for a front end such as the planned TUI.
- `src/self_report.rs`, `build.rs`, `build_support.rs`: the embedded
  `--libs-version` and `--sbom` text, and the build script that writes it.

## Data Model

`TreeNode` is either:

- `File(Metadata)`
- `Directory { metadata, children }`

`Metadata` stores access and modification times rounded to minute resolution to
match the Python implementation and Android timestamp granularity.

The planner returns a `Diff` with independent trees for:

- `delete`: type-overwrite cleanup required before copying.
- `copy`: source content to copy.
- `excluded_source`: source content skipped by excludes.
- `unaccounted_destination`: destination content absent from source.
- `excluded_destination`: destination content matching excludes.

Destination-only content is not deleted by the planner directly. Execution only
removes it when `--del` or `--delete-excluded` is enabled.

## ADB Backends

`AdbBackend` is intentionally narrow:

- `test_connection`
- `shell_lines`
- `push`
- `pull`

Implemented backends:

- `ShellAdbBackend`: shells out to `adb shell`, `adb push`, and `adb pull`.
- `NativeAdbBackend`: uses `adb_client` directly. Wi-Fi uses a `host:port`
  socket address. USB either autodetects the first eligible device or connects
  with explicit vendor/product IDs.
- `FallbackAdbBackend`: tries native first and delegates to `ShellAdbBackend`
  when fallback is enabled.

The native backend opens a fresh device connection per operation. That keeps the
existing immutable trait usable from both local and Android filesystem adapters.
The sync planner should remain backend-agnostic.

`--show-progress` is only meaningful for the external backend. The native
backend logs a debug note because `adb_client` does not expose transfer progress
callbacks through the APIs used here.

## Config Merge

Settings are layered from six sources (`ENGINEERING.md` 3.3): defaults, the global
file, the environment-specific file, the local file, `ADBSYNC_*` variables, and
the command line, each overriding the one before. `src/config_file.rs` works out
the directories (`Locations`, per `Platform`) and layers the files
(`load_layered`); `src/config_env.rs` reads the variables;
`FileConfig::merged_with` is the one place that decides how two layers combine:
a higher scalar wins, and `external-flags` and `external-options` are added,
lower first. `Cli::into_config` then applies the command line over the result.
The default backend is `external` to preserve existing behavior.

Old file names (`adbsync.toml`, `.adbsync.toml`, and the old user `config.toml`)
are read below every new file and log a deprecation warning. To add a key, add
it to `AdbFileConfig`, to its variable in `config_env.rs` (and `ADB_VARIABLES`),
to `src/default_config.toml`, and to `ENGINEERING.md` 3.3 and 3.4; the tests in
`src/config_init.rs` and `tests/spec.rs` fail until all of them agree.

## Excludes

Exclude patterns are normalized against the destination root and matched with a
small fnmatch-style matcher. Important behavior:

- `*` matches any sequence.
- `?` matches one character.
- simple character classes like `[abc]` and `[!abc]` are supported.
- directory contents are recursively checked even when the destination directory
  does not exist yet.

When changing exclude behavior, include tests for both existing and missing
destination trees.

## Tests

Run:

```sh
cargo test --workspace --all-targets --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo deny check
```

`make check` runs the first parts. Integration tests in `tests/cli.rs` run the
real binary against `tests/fixtures/fake-adb`, a Python script that maps device
paths into a temporary directory and logs every call. They are Unix-only and
need `python3`. `tests/spec.rs` and `tests/docs.rs` keep `ENGINEERING.md`,
`HANDOFF.md`, and `CHANGELOG.md` true; when one fails, fix whichever of the
document or the code is wrong.

`make docs/check` runs the Markdown lint (`markdownlint-cli2`, pinned in the
`Makefile`; needs `node`), `tests/docs.rs`, and `tests/spec.rs`, and `ci/lint`
calls it. At the end of a branch, run the verification commands, then
`make docs/stamp ARGS=--apply` to write the three document timestamps. The
`handoff` skill draft in `docs/handoff-skill.md` and the entry template in
`docs/changelog-entry-template.md` drive the rest of the document update.
Install the skill for every project with `scripts/install-handoff-skill.sh`
(it writes `~/.agents/skills/handoff/`; run it outside an agent sandbox).

Install the pre-commit hook (format, clippy, deny, tests) once per clone:

```sh
git config core.hooksPath scripts/githooks
```

Or `make check` (fmt/check, lint, test). Run `make help` for the full list
of Makefile targets.

Current unit coverage includes:

- Android `ls` parser behavior.
- Pre-1970 Android timestamp parsing.
- Android touch timestamp formatting.
- Android path normalization.
- Newer/older file planning.
- Exclude behavior.
- Missing-destination directory exclude behavior.
- Destination-only unaccounted files.
- File-directory overwrite refusal.
- Removal planning: what is removed for newer files, `--del`, `--delete-excluded`,
  excluded content, and type conflicts.

## Manual Device Test

Use a disposable path only:

```sh
ADB=/path/to/adb
SERIAL=DEVICE_IP:PORT
REMOTE=/sdcard/Download/adbsync-rust-test
LOCAL_SRC=/tmp/adbsync-rust-local-src
LOCAL_PULL=/tmp/adbsync-rust-local-pull
```

Prepare:

```sh
mkdir -p "$LOCAL_SRC/subdir" "$LOCAL_PULL"
printf 'hello\n' > "$LOCAL_SRC/root.txt"
printf 'nested\n' > "$LOCAL_SRC/subdir/nested.txt"
printf 'skip\n' > "$LOCAL_SRC/skip.tmp"
"$ADB" -s "$SERIAL" shell rm -rf "$REMOTE"
```

Dry-run push:

```sh
cargo run -- \
  --adb-bin "$ADB" \
  --adb-option s "$SERIAL" \
  --dry-run \
  --exclude '*.tmp' \
  push "$LOCAL_SRC/" "$REMOTE"
```

Native Wi-Fi dry-run:

```sh
cargo run -- \
  --adb-backend native \
  --adb-transport wifi \
  --adb-address "$SERIAL" \
  --dry-run \
  --exclude '*.tmp' \
  push "$LOCAL_SRC/" "$REMOTE"
```

Native USB dry-run:

```sh
cargo run -- \
  --adb-backend native \
  --adb-transport usb \
  --no-adb-fallback \
  --dry-run \
  --exclude '*.tmp' \
  push "$LOCAL_SRC/" "$REMOTE"
```

Real push and verify:

```sh
cargo run -- \
  --adb-bin "$ADB" \
  --adb-option s "$SERIAL" \
  --exclude '*.tmp' \
  push "$LOCAL_SRC/" "$REMOTE"

"$ADB" -s "$SERIAL" shell find "$REMOTE" -maxdepth 3 -type f -print | sort
```

Pull and compare:

```sh
cargo run -- \
  --adb-bin "$ADB" \
  --adb-option s "$SERIAL" \
  pull "$REMOTE/" "$LOCAL_PULL"

diff -u "$LOCAL_SRC/root.txt" "$LOCAL_PULL/root.txt"
diff -u "$LOCAL_SRC/subdir/nested.txt" "$LOCAL_PULL/subdir/nested.txt"
```

Delete-mode test:

```sh
"$ADB" -s "$SERIAL" shell "printf stale > $REMOTE/stale.txt"

cargo run -- \
  --adb-bin "$ADB" \
  --adb-option s "$SERIAL" \
  --dry-run \
  --del \
  --exclude '*.tmp' \
  push "$LOCAL_SRC/" "$REMOTE"

cargo run -- \
  --adb-bin "$ADB" \
  --adb-option s "$SERIAL" \
  --del \
  --exclude '*.tmp' \
  push "$LOCAL_SRC/" "$REMOTE"
```

Cleanup:

```sh
"$ADB" -s "$SERIAL" shell rm -rf "$REMOTE"
rm -rf "$LOCAL_SRC" "$LOCAL_PULL"
```

## Libraries and SBOM at Build Time

`build.rs` writes `libs-version.txt` (the same text as `make libs-version`) and
`bom.json` into `OUT_DIR`, and `src/self_report.rs` embeds them. The SBOM comes
from `cargo-cyclonedx` when it is installed; otherwise the build prints a
warning and `build.rs` generates a minimal one. `ADBSYNC_SBOM` picks the
generator: `auto` (default), `minimal`, or `full` (fails without the tool).
`make release/package` uses `full`. Cargo does not notice that the tool was
installed after a build, so run `cargo clean -p better-adb-sync-rs` to refresh.
The logic you can test without a build is in `build_support.rs`, which `build.rs`
includes with `#[path]` and `src/lib.rs` includes under `cfg(test)`. Note that
`cargo-cyclonedx` lists optional dependencies from `Cargo.lock` that are not
compiled, so its list can be longer than `--libs-version`.

## Release Checklist

- Run `cargo fmt`.
- Run `cargo test`.
- Run `cargo clippy --all-targets -- -D warnings`.
- Run the manual device test against a disposable Android path.
- Confirm `target/` is ignored.
- Confirm docs reflect any changed CLI behavior.
- Package with `make release/package` (it needs `cargo-cyclonedx`), and check
  that the packaged binary prints a full SBOM with `--sbom`.
