# End User Guide

## What This Tool Does

`adbsync` synchronizes files between your computer and an Android device. It
supports pushing local files to Android, pulling Android files to local storage,
excluding paths, dry-runs, and optional destination cleanup.

## Requirements

- Rust toolchain if building from source.
- Android Platform-Tools with `adb` when using the default external backend or
  external fallback.
- An Android device with USB debugging or wireless debugging enabled.
- An authorized ADB connection.

Check that ADB can see the device before running syncs:

```sh
adb devices -l
```

If multiple devices are connected, pass a target device with `--adb-option s`:

```sh
adbsync --adb-option s SERIAL_OR_HOST_PORT push ./files /sdcard/files
```

## Build

From this repository:

```sh
cargo build --release
```

The binary will be at:

```sh
target/release/adbsync
```

## Basic Commands

Push from local computer to Android:

```sh
adbsync push LOCAL ANDROID
```

Pull from Android to local computer:

```sh
adbsync pull ANDROID LOCAL
```

Preview without writing:

```sh
adbsync --dry-run push ./photos /sdcard/Pictures/photos
```

## Important Options

- `--dry-run`, `-n`: show planned actions without copying or deleting.
- `--copy-links`, `-L`: follow symlinks instead of ignoring them.
- `--exclude PATTERN`: skip matching paths relative to the destination root.
- `--exclude-from FILE`: load exclude patterns from a file.
- `--del`: delete destination files that are not present in the source.
- `--delete-excluded`: delete destination files matching exclude patterns.
- `--force`: allow replacing files with directories, or directories with files.
- `--show-progress`: let `adb push` / `adb pull` show transfer progress.
- `--config PATH`: load a TOML config file.
- `--adb-backend external|native|auto`: choose external `adb`, native
  `adb_client`, or native with configurable external fallback. The default is
  `external`.
- `--adb-transport auto|usb|wifi`: choose native transport. `auto` uses Wi-Fi
  when an address is supplied, otherwise USB autodetect.
- `--adb-address HOST:PORT`: Wi-Fi endpoint for the native backend.
- `--adb-private-key PATH`: private ADB key for the native backend.
- `--adb-usb-vendor-id ID` and `--adb-usb-product-id ID`: explicit USB device
  IDs for the native backend. Decimal and `0x` hexadecimal forms are accepted.
- `--no-adb-fallback`: disable external fallback for `native` or `auto`.
- `--adb-bin PATH`: use a specific `adb` binary.
- `--adb-option OPTION VALUE`: pass an ADB option such as `-s SERIAL`.
- `--adb-flag FLAG`: pass an ADB flag such as `-d`.
- `--skip-permission-denied`: skip inaccessible directories instead of failing.
- `--log-level none|minimal|normal|verbose`: how much to report. `normal` is the
  default and shows the trees and each action; `minimal` shows warnings only;
  `none` shows nothing, though failures still print `error: ...`. `-v` means
  `verbose`, `-q` means `minimal`, and `-qq` means `none`.
- `--no-color`: turn off color. Color is also off when `NO_COLOR` is set, when
  `TERM=dumb`, and when output is not a terminal.

Logs go to standard error, so `adbsync ... 2>sync.log` saves them. The level
can also be set with the `ADBSYNC_LOG` environment variable or `level` under
`[logging]` in the config file; a command line option wins.

## Config File

When `--config` is not supplied, `adbsync` checks `adbsync.toml`,
`.adbsync.toml`, then `$HOME/.config/adb-sync-rs/config.toml`.

Example:

```toml
[adb]
backend = "auto"
transport = "wifi"
address = "DEVICE_IP:PORT"
fallback-external = true
external-options = [["s", "DEVICE_IP:PORT"]]
encoding = "UTF-8"
```

## Examples

Push a directory, excluding temporary files:

```sh
adbsync --exclude '*.tmp' push ./Music /sdcard/Music
```

Pull downloads from Android:

```sh
adbsync pull /sdcard/Download ./AndroidDownload
```

Back up accessible shared storage:

```sh
adbsync \
  --skip-permission-denied \
  pull /sdcard/ ~/AndroidBackup/sdcard
```

This is the broadest practical backup scope for normal ADB access. Android
usually does not expose app-private data, protected system paths, some
scoped-storage content, or permission-gated files through a regular ADB shell.
`adbsync` copies files it can read; it is not an app, settings, or full-device
image backup tool.

Delete stale destination files after previewing:

```sh
adbsync --dry-run --del push ./Backup /sdcard/Backup
adbsync --del push ./Backup /sdcard/Backup
```

Target a wireless debugging device:

```sh
adbsync \
  --adb-option s DEVICE_IP:PORT \
  push ./TestFiles /sdcard/Download/TestFiles
```

Use native Wi-Fi first, then fall back to external `adb` if the native
connection fails:

```sh
adbsync \
  --adb-backend auto \
  --adb-transport wifi \
  --adb-address DEVICE_IP:PORT \
  --adb-option s DEVICE_IP:PORT \
  push ./TestFiles /sdcard/Download/TestFiles
```

Use native USB autodetect without requiring the external `adb` binary:

```sh
adbsync \
  --adb-backend native \
  --adb-transport usb \
  --no-adb-fallback \
  push ./TestFiles /sdcard/Download/TestFiles
```

## Safety Notes

Use `--dry-run` before any sync involving `--del`, `--delete-excluded`, or
`--force`.

The tool refuses file-directory replacement unless `--force` is set. This is
intentional because replacing a directory with a file, or the reverse, can
destroy a lot of data.

Use disposable Android paths such as `/sdcard/Download/adbsync-test` when
testing new commands.

## Troubleshooting ADB

If `adb devices -l` is empty:

- Unlock the phone.
- Enable Developer Options and USB debugging.
- Revoke USB debugging authorizations and reconnect.
- Set USB mode to File Transfer / Android Auto.
- For Samsung devices, check `USB controlled by` and use `This device`.
- Try wireless debugging if USB does not expose an ADB interface.

Wireless debugging usually requires:

```sh
adb pair IP:PAIR_PORT
adb connect IP:CONNECT_PORT
```

The pairing port, connection port, and pairing code are shown on the phone.
