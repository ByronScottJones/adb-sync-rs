# AI Agent Guide

This guide is for coding agents working on this Rust implementation.

Start with [`AGENTS.md`](../AGENTS.md), then [`ENGINEERING.md`](../ENGINEERING.md),
[`HANDOFF.md`](../HANDOFF.md), and the newest entries of
[`CHANGELOG.md`](../CHANGELOG.md). This guide adds task-specific notes; the
specification wins when they disagree.

## Mission

Preserve the project goal: a safer Rust v2 of Better ADB Sync with familiar
`adbsync push` / `adbsync pull` behavior. Prefer correctness and conservative
destructive behavior over broad rewrites or performance work.

## Ground Rules

- Do not run destructive sync tests outside a disposable Android path.
- Always dry-run before real commands that use `--del`, `--delete-excluded`, or
  `--force`.
- Keep the Python implementation as behavioral reference, but do not port its
  dynamic tree representation directly.
- Keep planner behavior pure and unit-tested.
- Keep native ADB work behind `AdbBackend`; do not let device-specific behavior
  leak into the sync planner. This feature branch explicitly adds native
  `adb_client` support for USB and Wi-Fi.
- Do not remove safety guards to make a test pass.

## Important Commands

Run from this directory:

```sh
cargo fmt
cargo test
cargo clippy --all-targets -- -D warnings
```

Use explicit ADB targeting when more than one transport exists:

```sh
cargo run -- \
  --adb-bin /tmp/adbsync-platform-tools/platform-tools/adb \
  --adb-option s DEVICE_IP:PORT \
  --dry-run \
  push /tmp/source/ /sdcard/Download/adbsync-rust-test
```

Native backend example:

```sh
cargo run -- \
  --adb-backend auto \
  --adb-transport wifi \
  --adb-address DEVICE_IP:PORT \
  --dry-run \
  push /tmp/source/ /sdcard/Download/adbsync-rust-test
```

## Live-Test Context

A prior live test used:

- Wireless ADB endpoint: `DEVICE_IP:PORT`
- Device model: `SM_S938U1`
- Disposable remote path: `/sdcard/Download/adbsync-rust-test`
- Disposable local paths:
  - `/tmp/adbsync-rust-local-src`
  - `/tmp/adbsync-rust-local-pull`

Those values may be stale. Re-discover with:

```sh
adb devices -l
adb mdns services
```

## Known Regression History

Live Android testing found one planner bug: excludes were not applied when the
destination directory did not exist. The fix made missing-destination directory
planning recurse into children before producing the copy tree. Preserve the
regression test:

```text
sync::tests::excludes_child_when_destination_directory_is_missing
```

## Where To Change Things

- CLI flags or argument compatibility: `src/cli.rs`.
- Progress events (`sync::run_with_observer`): `src/progress.rs`.
- Self-reporting (`--libs-version`, `--sbom`): `build.rs`, `build_support.rs`,
  and `src/self_report.rs`.
- Config-file behavior: `src/config_file.rs` (layers and paths), `src/config_env.rs`
  (`ADBSYNC_*`), and `src/config_init.rs` (the default file).
- Sync decisions: `src/sync.rs`.
- Tree representation: `src/tree.rs`.
- ADB command execution, native transport, and fallback behavior:
  `src/adb/mod.rs`.
- Android shell output parsing: `src/adb/parser.rs`.
- Local filesystem behavior: `src/fs/local.rs`.
- Android filesystem behavior: `src/fs/android.rs`.

## Testing Guidance

Add unit tests for planner changes before real-device tests. Planner tests
should use fake filesystems and typed `TreeNode` values, not local temp dirs or
ADB.

Add parser tests for any new Android shell output shape. Android vendors and
versions vary, so parser failures should produce clear `AdbParse` errors.

Manual device tests should verify:

- Dry-run output is sane.
- External `adb` still works as the default backend.
- Native Wi-Fi works when `--adb-address` is supplied.
- Native USB autodetect works when one authorized USB device is connected.
- `--adb-backend auto` falls back to external `adb` when native connection
  setup fails and fallback is enabled.
- Real push writes only expected files.
- Excluded files are absent.
- Pull round-trips file contents.
- `--del` removes only destination-only test files.
- Cleanup removes all disposable test paths.

## Safety Checklist Before Finishing

- `cargo test` passes.
- `cargo clippy --all-targets -- -D warnings` passes.
- No disposable files remain on the Android device.
- No temp test directories remain unless intentionally left for debugging.
- `target/` is not tracked.
