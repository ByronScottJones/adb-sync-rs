# Better ADB Sync RS

Rust v2 of Better ADB Sync, an rsync-like command line tool for syncing files
between a local computer and an Android device through `adb`.

This implementation keeps the familiar `adbsync push` and `adbsync pull`
workflow while improving safety, testability, and internal structure. The first
backend shells out to `adb`; the code is organized so a direct ADB backend can
be added later.

## Quick Start

Build and test:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Push local files to Android:

```sh
cargo run -- push ./Music /sdcard/Music
```

Pull Android files to local storage:

```sh
cargo run -- pull /sdcard/Download ./Download
```

Use a specific ADB binary or device:

```sh
cargo run -- \
  --adb-bin /path/to/adb \
  --adb-option s 192.168.0.12:43743 \
  push ./src /sdcard/Download/adbsync-test
```

Always use `--dry-run` before destructive syncs:

```sh
cargo run -- --dry-run --del push ./src /sdcard/Download/adbsync-test
```

## Documentation

- [End User Guide](docs/end-user-guide.md)
- [Developer Guide](docs/developer-guide.md)
- [AI Agent Guide](docs/ai-agent-guide.md)

## Current Status

Implemented and tested:

- CLI parsing for push, pull, excludes, delete modes, ADB options, verbosity,
  dry-run, and progress passthrough.
- Local filesystem adapter.
- Android filesystem adapter backed by `adb shell`, `adb push`, and `adb pull`.
- Typed sync tree and pure sync planner.
- Android `ls` parser tests.
- Live Android smoke test over wireless ADB covering push, pull, excludes, and
  scoped `--del`.

Known limitations:

- Direct ADB protocol support is not implemented.
- Real-device tests are manual; there is no automated integration harness yet.
- Output is functional but still verbose and intended for early validation.
