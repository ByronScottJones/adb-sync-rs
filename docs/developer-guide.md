# Developer Guide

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
- `src/cli.rs`: `clap` definitions and conversion into `Config`.
- `src/sync.rs`: path normalization, exclude handling, tree diffing, and plan
  execution.
- `src/tree.rs`: typed file/directory tree representation and tree logging.
- `src/fs/mod.rs`: `FileSystem` trait and shared traversal behavior.
- `src/fs/local.rs`: local filesystem adapter.
- `src/fs/android.rs`: Android filesystem adapter using an `AdbBackend`.
- `src/adb/mod.rs`: shell-backed ADB implementation and executable discovery.
- `src/adb/parser.rs`: Android `ls` output parser.
- `src/error.rs`: user-facing error model.
- `src/logging.rs`: tracing subscriber setup.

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

## ADB Backend

`AdbBackend` is intentionally narrow:

- `test_connection`
- `shell_lines`
- `push`
- `pull`

The current implementation, `ShellAdbBackend`, shells out to `adb`. Future
direct-protocol work should add another backend behind this trait rather than
changing the planner.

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
cargo test
cargo clippy --all-targets -- -D warnings
```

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

## Manual Device Test

Use a disposable path only:

```sh
ADB=/path/to/adb
SERIAL=192.168.0.12:43743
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

## Release Checklist

- Run `cargo fmt`.
- Run `cargo test`.
- Run `cargo clippy --all-targets -- -D warnings`.
- Run the manual device test against a disposable Android path.
- Confirm `target/` is ignored.
- Confirm docs reflect any changed CLI behavior.
