# Better ADB Sync RS

Rust v2 of Better ADB Sync, an rsync-like command line tool for syncing files
between a local computer and an Android device through `adb`.

This implementation keeps the familiar `adbsync push` and `adbsync pull`
workflow while improving safety, testability, and internal structure. It can
shell out to the Android Platform-Tools `adb` binary or use the native
`adb_client` Rust crate for USB and Wi-Fi transports.

## Quick Start

Build and test:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Or use the Makefile, which wraps the same workflow (run `make help` for the
full target list):

```sh
make check          # fmt/check, lint, test
make build          # debug build
make build/release  # optimized build
make run ARGS="--help"
make libs-version   # libraries the binary depends on
make sbom           # CycloneDX SBOM (run `make sbom/install` once)
```

The binary reports the same information itself: `adbsync --libs-version` lists
its libraries and `adbsync --sbom` prints its CycloneDX SBOM, with no other tool
needed.

Push local files to Android:

```sh
cargo run -- push ./Music /sdcard/Music
```

Pull Android files to local storage:

```sh
cargo run -- pull /sdcard/Download ./Download
```

Back up accessible shared storage:

```sh
cargo run -- --skip-permission-denied pull /sdcard/ ~/AndroidBackup/sdcard
```

Use a specific ADB binary or device:

```sh
cargo run -- \
  --adb-bin /path/to/adb \
  --adb-option s DEVICE_IP:PORT \
  push ./src /sdcard/Download/adbsync-test
```

Use the native backend over Wi-Fi, with external `adb` fallback enabled:

```sh
cargo run -- \
  --adb-backend auto \
  --adb-transport wifi \
  --adb-address DEVICE_IP:PORT \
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

Project documents:

- [ENGINEERING.md](ENGINEERING.md): the primary specification.
- [HANDOFF.md](HANDOFF.md): outstanding work and where to resume.
- [CHANGELOG.md](CHANGELOG.md): history of all work.
- [AGENTS.md](AGENTS.md): guidance for coding agents.

The project is licensed under Apache-2.0.

## Current Status

Implemented and tested:

- CLI parsing for push, pull, excludes, delete modes, ADB options, verbosity,
  dry-run, native ADB options, and progress passthrough.
- Local filesystem adapter.
- Android filesystem adapter backed by interchangeable external and native ADB
  backends.
- Native `adb_client` backend for USB autodetect and Wi-Fi `host:port`
  connections.
- Layered TOML configuration (global, environment, and local files, `ADBSYNC_*`
  variables, command line) with a default-file generator, `adbsync config init`.
- Typed sync tree and pure sync planner.
- Android `ls` parser tests.
- Live Android smoke test over wireless ADB covering push, pull, excludes, and
  scoped `--del`.

Known limitations:

- Native backend transfer progress is not exposed by `adb_client`; use external
  `adb` if terminal progress is required.
- Real-device tests are manual. Automated integration tests run the binary against a
  fake `adb` (Unix only, needs `python3`).
- Output is functional but still verbose and intended for early validation.

## AI Notice

I am a software engineer with nearly 50 years of experience. I now use AI tools to assist me with development. For this project, I have used Claude.ai. After each feature update, I reviewed the application to ensure that it was working as I intended. As someone with Frontotemporal Dementia, AI tools are literally saving my career, and allowing me to continue working longer in a field that I love. If you don't like AI, you are welcome to not use my application.

If you do not like that I use AI, tough. In the words of Bender:

![Bender](assets/Byron-Bender-Bite-thumb.jpg "Bender - Bite My Shiny Metal Ass")
