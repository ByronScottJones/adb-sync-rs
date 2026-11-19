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

Create a starting file with every setting commented out:

```sh
adbsync config init
```

It writes `adbsync_config.toml` in your user configuration directory
(`~/.config/adb-sync-rs/` on Linux, `~/Library/Application Support/adb-sync-rs/`
on macOS, `%APPDATA%\adb-sync-rs\` on Windows; `XDG_CONFIG_HOME` moves it) and
refuses to replace an existing file unless you add `--force`. Use `--path FILE`
to write somewhere else, or `--stdout` to print it.

Settings are read from six places, and a later one overrides an earlier one:

1. Built-in defaults.
2. `adbsync_config.toml` in the system-wide directory (`/etc/adb-sync-rs/`,
   `/Library/Application Support/adb-sync-rs/`, or `%PROGRAMDATA%\adb-sync-rs\`),
   then in your user directory.
3. `adbsync_config_<name>.toml` in those directories, when you set
   `ADBSYNC_ENV=<name>`, for example `dev` or `prod`.
4. `adbsync_config_local.toml` in the current directory, for overrides that you
   do not commit.
5. `ADBSYNC_*` environment variables: `ADBSYNC_ADB_BACKEND`,
   `ADBSYNC_ADB_TRANSPORT`, `ADBSYNC_ADB_ADDRESS`, `ADBSYNC_ADB_PRIVATE_KEY`,
   `ADBSYNC_ADB_USB_VENDOR_ID`, `ADBSYNC_ADB_USB_PRODUCT_ID`,
   `ADBSYNC_ADB_FALLBACK_EXTERNAL`, `ADBSYNC_ADB_EXTERNAL_BIN`,
   `ADBSYNC_ADB_ENCODING`, and `ADBSYNC_LOG`.
6. Command line options.

`--config PATH` reads only that file instead of 2 to 4. `external-flags` and
`external-options` add up across files instead of replacing each other. A
mistake in a file is reported with its file, line, and column but never the
value.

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

### Moving from the old file names

Earlier versions read `adbsync.toml` or `.adbsync.toml` in the current
directory, or `config.toml` in the user directory. They still work for now and
print a warning that names the new name. Rename `adbsync.toml` and
`.adbsync.toml` to `adbsync_config_local.toml`, and `config.toml` to
`adbsync_config.toml`. Renaming is not always enough for the user file: earlier
versions kept `config.toml` in `~/.config/adb-sync-rs/` on every system, but on
macOS (without `XDG_CONFIG_HOME`) and on Windows the user directory is now a
different place, so move the renamed `adbsync_config.toml` into it (the warning
prints the full path to use). A new-named file overrides an old one. The old
names will stop being read in a later release.

## Libraries and SBOM

`adbsync --libs-version` prints the libraries the program was built with, one
`name  version` per line, and `adbsync --sbom` prints its CycloneDX software bill
of materials as JSON. Both work without a device, `adb`, or a config file, and
you can pipe them (`adbsync --sbom > bom.json`). If the build did not have
`cargo-cyclonedx`, the SBOM is a minimal one (names and versions only); its
`adbsync:sbom-source` property says `minimal`. Release builds carry the full
one.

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
