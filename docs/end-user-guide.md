# End User Guide

## What This Tool Does

`adbsync` synchronizes files between your computer and an Android device using
the Android Debug Bridge (`adb`). It supports pushing local files to Android,
pulling Android files to local storage, excluding paths, dry-runs, and optional
destination cleanup.

## Requirements

- Rust toolchain if building from source.
- Android Platform-Tools with `adb`.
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
- `--adb-bin PATH`: use a specific `adb` binary.
- `--adb-option OPTION VALUE`: pass an ADB option such as `-s SERIAL`.
- `--adb-flag FLAG`: pass an ADB flag such as `-d`.
- `--skip-permission-denied`: skip inaccessible directories instead of failing.

## Examples

Push a directory, excluding temporary files:

```sh
adbsync --exclude '*.tmp' push ./Music /sdcard/Music
```

Pull downloads from Android:

```sh
adbsync pull /sdcard/Download ./AndroidDownload
```

Delete stale destination files after previewing:

```sh
adbsync --dry-run --del push ./Backup /sdcard/Backup
adbsync --del push ./Backup /sdcard/Backup
```

Target a wireless debugging device:

```sh
adbsync \
  --adb-option s 192.168.0.12:43743 \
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
