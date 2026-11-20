# ENGINEERING: adb-sync-rs

- Status: active development, pre-1.0
- Last reviewed against the code: 2026-11-20T00:16:21Z
- Base branch: `main`
- Audience: engineers and agents who must understand, rebuild, or extend the
  project without having seen the code.

This is the primary specification. It describes the system as it is now.
History belongs in [`CHANGELOG.md`](CHANGELOG.md) and unfinished work in
[`HANDOFF.md`](HANDOFF.md). Where the code does not yet meet a requirement, the
requirement carries a stated exception that points to a `HANDOFF.md` item.

## 1. Overview

`adbsync` is an rsync-like command line tool that synchronizes a directory tree
or a single file between a local computer and an Android device over the
Android Debug Bridge (ADB). It is the Rust v2 of Better ADB Sync and keeps the
`adbsync push` and `adbsync pull` workflow, with safer defaults, a typed
internal model, and a testable planner.

Scope:

- One-way sync in either direction (push or pull).
- Copy of new and newer files, with optional deletion of destination-only
  content and of excluded content.
- Two ADB transports: the Android Platform-Tools `adb` executable (external)
  and the native `adb_client` crate (USB and Wi-Fi).

Non-goals:

- Two-way merge or conflict resolution.
- Content hashing or delta transfer; comparison uses modification time only.
- Device pairing, ADB server management, or rooting.
- Operating as a long-running service. Telemetry export (OpenTelemetry) is out
  of scope (see decision DEC-4).

## 2. Requirements

### Functional

- REQ-CLI-1: The program MUST provide the subcommands `push LOCAL ANDROID` and
  `pull ANDROID LOCAL`.
- REQ-PLAN-1: The planner MUST be pure: given two trees and options it returns
  a `Diff` without touching a filesystem, subprocess, or the network.
- REQ-PLAN-2: A file MUST be copied only when it is absent at the destination
  or its source `mtime` is strictly greater than the destination `mtime`.
- REQ-PLAN-3: Timestamps MUST be compared at minute resolution.
- REQ-PLAN-4: Symbolic links MUST be ignored with a warning unless
  `--copy-links` is given.
- REQ-SAFE-1: When a source file would replace a destination directory, or the
  reverse, the program MUST refuse with `RefuseOverwrite` unless `--force` or
  `--dry-run` is given.
- REQ-SAFE-2: Destination-only content MUST be removed only with `--del`, and
  excluded destination content only with `--delete-excluded`.
- REQ-SAFE-3: The program MUST refuse a destination that is a symbolic link.
- REQ-SAFE-4: With `--dry-run` the program MUST NOT modify either side.
- REQ-SAFE-5: The program MUST remove only the entries that section 5.5 lists.
  A directory that exists on both sides MUST NOT be removed as a whole, and no
  entry is removed twice.
- REQ-EXC-1: `--exclude` patterns MUST be resolved against the destination
  root and matched with the fnmatch-style rules in section 5.3.
- REQ-ADB-1: The program MUST support the backends `external`, `native`, and
  `auto`, and the transports `auto`, `usb`, and `wifi`.
- REQ-ADB-2: With `auto`, a failed native operation MUST fall back to the
  external backend unless `--no-adb-fallback` is given.
- REQ-CFG-1: ADB settings MUST be readable from a TOML file; command line
  values MUST override file values.
- REQ-CFG-2: Configuration MUST be layered from six sources in the order of 3.3
  (defaults, global file, environment-specific file, local file, `ADBSYNC_*`
  variables, command line), the higher source winning; the old file names MUST
  still be read, below every new file, with a deprecation warning.
- REQ-CFG-3: `adbsync config init` MUST write a valid default file that keeps an
  existing file unless `--force` is given. An error about configuration MUST
  NOT echo a configuration or environment value.
- REQ-LOG-1: Diagnostic output MUST go through `tracing`, to standard error,
  with the named levels `none`, `minimal`, `normal`, and `verbose` selectable
  from the command line, the environment, and the config file (3.5).
- REQ-LOG-2: Color MUST be off when `--no-color` is given, `NO_COLOR` is
  non-empty, `TERM` is `dumb`, or standard error is not a terminal, and
  `--no-color` MUST work with every level.
- REQ-SELF-1: The program MUST report its own dependencies and software bill of
  materials without any tool at run time: `--libs-version` prints the text
  `make libs-version` prints, and `--sbom` prints a CycloneDX 1.5 document that
  lists every library `--libs-version` lists (3.6).
- REQ-PROG-1: The sync MUST report each step to an observer, in order, so a
  front end can show progress: the plan, each removal, each file copy, and the
  first failure (3.7).

### Non-functional

- REQ-NFR-1 (safety): Behavior is conservative by default; destructive
  behavior requires an explicit flag.
- REQ-NFR-2 (security): Android paths MUST be passed to `adb shell` quoted so
  that file names cannot inject commands. Both backends quote through
  `shell_join`, and the external backend passes the result as one argument.
  Integration tests use file names with spaces, quotes, `;`, `$`, backquotes,
  `*`, parentheses, `&`, and `|`, against a fake `adb` that runs the command
  line through a shell as a device does.
- REQ-NFR-3 (compatibility): Edition 2024; builds on stable Rust. macOS,
  Linux, and Windows are targets for the external backend.
- REQ-NFR-4 (privacy): No telemetry is sent. No credentials are stored by the
  program; the native backend reads the ADB private key from the path given.

## 3. External interfaces

### 3.1 Command line

`adbsync [OPTIONS] <push|pull> <ARGS>`

`adbsync config init [--stdout | --path FILE] [--force]` writes the default
configuration file (3.3); it does not need `adb`.

| Option | Meaning | Default |
| --- | --- | --- |
| `-n`, `--dry-run` | Plan and log; change nothing | off |
| `-L`, `--copy-links` | Follow symbolic links | off |
| `--exclude PATTERN` | Exclude pattern, repeatable | none |
| `--exclude-from FILE` | One pattern per non-empty line, repeatable | none |
| `--del` | Delete destination-only content | off |
| `--delete-excluded` | Delete excluded content at the destination | off |
| `--force` | Allow file/directory type overwrite | off |
| `--show-progress` | Pass progress through (external backend only) | off |
| `--skip-permission-denied` | Skip unreadable directories with a warning | off |
| `--config PATH` | Config file | discovery (3.3) |
| `--adb-backend` | `external`, `native`, `auto` | `external` |
| `--adb-transport` | `auto`, `usb`, `wifi` | `auto` |
| `--adb-address HOST:PORT` | Wi-Fi device address | none |
| `--adb-private-key PATH` | ADB key for the native backend | none |
| `--adb-usb-vendor-id`, `--adb-usb-product-id` | USB ids, decimal or `0x` hex; MUST be given together | none |
| `--no-adb-fallback` | Disable native-to-external fallback | fallback on |
| `--adb-encoding NAME` | Encoding of `adb` output | `UTF-8` |
| `--adb-bin PATH` | External `adb` executable | discovery (3.4) |
| `--adb-flag FLAG` | Extra `adb` flag without the dash, repeatable | none |
| `--adb-option OPT VALUE` | Extra `adb` option and value, repeatable | none |
| `--log-level LEVEL` | `none`, `minimal`, `normal`, or `verbose` (3.5) | `normal` |
| `-v`, `--verbose` | Same as `--log-level verbose` | off |
| `-q`, `--quiet` | Same as `--log-level minimal`; `-qq` is `none` | off |
| `--no-color` | Disable ANSI color in logs (3.5) | color on a terminal |
| `--libs-version` | Print the libraries the program was built with, then exit; stands alone (3.6) | |
| `--sbom` | Print the CycloneDX SBOM, then exit; stands alone (3.6) | |
| `-V`, `--version`, `-h`, `--help` | Standard clap output | |

`--log-level`, `-v`, and `-q` choose the level, so at most one may be given.
`--no-color` may accompany any of them.

### 3.2 Exit codes and streams

- Exit 0: success.
- Exit 1: a runtime error. The message `error: <message>` is written to stderr.
- Exit 2: a usage error reported by clap.
- Log output from `tracing` is written to stderr. Standard output carries only
  program results, and there are none yet. Versions before this change wrote
  logs to stdout.

### 3.3 Configuration file

TOML, with unknown keys rejected. All keys are under `[adb]`, kebab-case:
`backend`, `transport`, `address`, `private-key`, `usb-vendor-id`,
`usb-product-id`, `fallback-external`, `external-bin`, `external-flags`,
`external-options` (array of `[option, value]` pairs), `encoding`. The
`[logging]` table has one key, `level` (3.5).

Settings come from six sources, applied from the lowest priority to the highest;
the last source that sets a key wins, and a source that does not set a key
leaves the earlier value alone (`agents/configuration.md`):

1. Built-in defaults.
2. The global file `adbsync_config.toml`: the system-wide copy, then the
   user-specific copy.
3. The environment-specific file `adbsync_config_<name>.toml`, from the same two
   directories, read only when `ADBSYNC_ENV=<name>` is set. `<name>` is at most
   64 letters, digits, `-`, and `_`; anything else is an error that does not
   echo it, because the name becomes part of a file name.
4. The local file `adbsync_config_local.toml` in the working directory, for
   development overrides; it is not committed (`.gitignore` lists it).
5. `ADBSYNC_*` environment variables (3.4).
6. Command line options.

Where the directories are (`<app>` is `adb-sync-rs`). `XDG_CONFIG_HOME`, when
set and not empty, replaces the user directory with `$XDG_CONFIG_HOME/<app>` on
every platform:

| Platform | User directory | System-wide directory |
| --- | --- | --- |
| Linux | `~/.config/<app>/` | `/etc/<app>/` |
| macOS | `~/Library/Application Support/<app>/` | `/Library/Application Support/<app>/` |
| Windows | `%APPDATA%\<app>\` (else `%LOCALAPPDATA%`) | `%PROGRAMDATA%\<app>\` |

A file that does not exist is skipped. One that cannot be reached (for
example because its directory denies access), read, or parsed is an error; a
parse error names the file, line, and column, never the value (section 7). `--config PATH` replaces files 2 to 4 with that one file, which
MUST be readable; environment variables and the command line still apply on
top of it.

Merge rules: for a scalar the higher source wins. `external-flags` and
`external-options` are additive across every source, lower first, so a flag set
in the global file and another in the local file are both passed.

Deprecated names (DEC-3): the old files `adbsync.toml` and `.adbsync.toml` in the
working directory, and `config.toml` in the old user directory
(`$XDG_CONFIG_HOME/adb-sync-rs/`, else `~/.config/adb-sync-rs/`; on Windows
`%APPDATA%\adb-sync-rs\`, else `%USERPROFILE%\adb-sync-rs\`) are still read,
the first one found only, just above the built-in defaults, so any new-named file
overrides it. Each use logs a warning that names the file and the new name to
give it (`adbsync_config_local.toml` for the working-directory names,
`adbsync_config.toml` for the user one, as a full path; when no user directory
can be found the warning says to set `XDG_CONFIG_HOME` or use `--config`). The
old user directory is not always the new one (on macOS without
`XDG_CONFIG_HOME`, and on Windows), so the file may have to be moved as well as
renamed. They will stop being read in a later release.

Default file: `adbsync config init` writes a file with every key commented out,
showing its default or an example, and the order above, to the user directory
(`adbsync_config.toml`), or to `--path FILE`, or prints it with `--stdout`. It
refuses to replace an existing file unless `--force` is given, and creates the
directory when needed. Uncommenting every key in it gives a valid file
(`src/config_init.rs` tests this).

### 3.4 Environment variables

- `ADB`: path to the `adb` executable.
- `ANDROID_HOME`: root of the Android SDK; `platform-tools/adb` is tried.
- `PATH`: searched for `adb` (`adb.exe` on Windows).
- `XDG_CONFIG_HOME`, `HOME`, `APPDATA`, `LOCALAPPDATA`, `PROGRAMDATA`,
  `USERPROFILE`: config discovery (3.3).
- `ADBSYNC_ENV`: the environment name whose `adbsync_config_<name>.toml` is read
  (3.3).
- `ADBSYNC_LOG`: the log level (3.5).
- `ADBSYNC_ADB_*`: the `[adb]` keys, level 5 of the precedence in 3.3:
  `ADBSYNC_ADB_BACKEND`, `ADBSYNC_ADB_TRANSPORT`, `ADBSYNC_ADB_ADDRESS`,
  `ADBSYNC_ADB_PRIVATE_KEY`, `ADBSYNC_ADB_USB_VENDOR_ID`,
  `ADBSYNC_ADB_USB_PRODUCT_ID`, `ADBSYNC_ADB_FALLBACK_EXTERNAL` (`true`,
  `false`, `1`, or `0`), `ADBSYNC_ADB_EXTERNAL_BIN`, and `ADBSYNC_ADB_ENCODING`.
  The list keys `external-flags` and `external-options` have no variable. A
  variable that is empty counts as unset; an invalid value is an error that
  names the variable and never echoes the value. An encoding label (the
  `encoding` key, `ADBSYNC_ADB_ENCODING`, or `--adb-encoding`) that is not a
  known label is rejected at startup, before any sync, without echoing it.

`adb` is located in the order: `--adb-bin` or config `external-bin`, then `ADB`,
then `ANDROID_HOME`, then `PATH`. If none exists the error is
`adb executable not found; set --adb-bin or ADB`.

### 3.5 Logging levels

| Level | `tracing` filter | Shows |
| --- | --- | --- |
| `none` | `off` | Nothing. Failures still print `error: <message>` and exit 1. |
| `minimal` | `warn` | Warnings, such as an ignored symlink or a skipped directory |
| `normal` (default) | `info` | The trees, `SYNCING`, each removal and copy, and warnings |
| `verbose` | `debug` | Everything in `normal`, plus debug detail |

The level comes from the first of these that is set:

1. `--log-level`, `-v`, or `-q`.
2. The `ADBSYNC_LOG` environment variable (a level name, any case; an empty
   value is ignored; an invalid value is an error that does not repeat it).
3. `level` in the `[logging]` table of the config file (3.3).
4. `normal`.

`-v` means `verbose`, `-q` means `minimal`, and `-qq` or more means `none`.

Color is used only when standard error is a terminal, `--no-color` is absent,
`NO_COLOR` is unset or empty, and `TERM` is not `dumb` (REQ-LOG-2).

### 3.6 Self-reporting

`adbsync --libs-version` prints the dependency list and `adbsync --sbom` prints
the SBOM, each to standard output, then exit 0. Each stands alone (given with a
command or with the other, it is a usage error, exit 2) and needs no config,
device, or `adb`; a broken config file does not matter. A closed pipe
(`adbsync --sbom | head`) ends quietly with exit 0.

Both texts are written by `build.rs` at build time and embedded with
`include_str!` (`src/self_report.rs`), so no tool is needed at run time:

- `--libs-version` is the output of `make libs-version`, byte for byte: the
  libraries of `cargo tree --edges normal`, one `name` padded to 40 columns and
  `version` per line, sorted, without duplicates. `tests/cli.rs` compares the
  binary with `scripts/libs-version.sh`.
- `--sbom` is a CycloneDX 1.5 JSON document. When `cargo-cyclonedx` is installed
  at build time, `build.rs` runs it with the flags of `scripts/sbom.sh` and
  embeds the result. When it is not, `build.rs` prints a build warning that it
  is not installed and that it falls back to a minimal SBOM, then generates that
  itself from the same dependency list: names, versions, and package URLs, with
  no licenses, hashes, timestamp, serial number, or dependency graph. The
  minimal document says so in its metadata property `adbsync:sbom-source` with
  the value `minimal` (and gives the reason in `adbsync:sbom-note`).
- The minimal SBOM lists exactly the libraries `--libs-version` lists.
  `cargo-cyclonedx` can list more: it includes optional dependencies that are in
  `Cargo.lock` but not compiled (this build's `rcgen` brings `x509-parser` and
  others), so the full SBOM is a superset of the dependency list.
- When the text could not be made (for example `cargo tree` failed), the
  embedded text is empty and the flag prints an error and exits 1.

The build variable `ADBSYNC_SBOM` selects the generator: `auto` (the default,
and the behavior above), `minimal` (always the minimal SBOM), or `full` (the
build fails without `cargo-cyclonedx`). Any other value fails the build without
echoing it. `make release/package` sets `full`, so a shipped binary always
carries the full SBOM. Cargo does not notice that `cargo-cyclonedx` was
installed after a build; rebuild with `cargo clean -p better-adb-sync-rs` or
change `ADBSYNC_SBOM` to get it.

### 3.7 Progress events

`sync::run_with_observer(config, observer)` does what `sync::run` does and
reports each step to a `progress::SyncObserver` (`src/progress.rs`); `run` uses
`NoObserver`. Events, in order:

- `Planned { copy_files, removals, dry_run }`, once, after the plan is made and
  before any step. `copy_files` counts files, not directories.
- `RemoveStarted` and `RemoveFinished` for each removal, with the destination
  path.
- `CopyStarted` and `CopyFinished` for each file, with the path as the log shows
  it (relative to the sync root, such as `./sub/b.txt`).
- `Failed { path, message }` when a step fails, after which the sync stops and
  returns the error, so no later step is reported.

A dry run reports every step but changes nothing (`dry_run` is true in
`Planned`). Directories are not reported. Events carry no byte counts, because
`AdbBackend` reports none; per-file progress is what the terminal UI gets first,
and byte progress for the external backend is a later addition. Observers are
`Sync`, so a worker thread can run the sync while another draws.

### 3.8 Handoff items and tool

The outstanding-work items are data in `docs/handoff-items.toml` (`id`, `title`,
`reason`, `acceptance`, `blocked_by`), and the table of `HANDOFF.md` section 4 is
generated from it between the markers `<!-- handoff-items:begin ... -->` and
`<!-- handoff-items:end -->`. Everything else in `HANDOFF.md` stays prose. The
tool `scripts/handoff.py` does the mechanical operations and nothing that needs
judgment:

- `check` fails when the table differs from the items file (`make docs/check`
  and `tests/docs.rs` run it); `render` rewrites the table.
- `add` takes the next ID that no document has used, finished IDs included, so
  an ID is never reused; `remove` drops an item and removes it from every other
  item's `blocked_by`; `split` replaces an item by two or more new IDs in the
  same place, copies the reason and acceptance criteria, and retargets every
  `blocked_by`. Each prints the changelog wording (`H-N removed; H-M added`).
- `traces` and the reports of `remove` and `split` list the lines of
  `HANDOFF.md` (outside the table), `ENGINEERING.md`, and `CHANGELOG.md` that
  still name an item, which a person or agent then edits (the order line, the
  decisions, the spec).
- `changelog-entry` writes a `CHANGELOG.md` entry in the template's field order
  under the first `---`, with the timestamp from the clock, wrapped at 80
  columns; it refuses a second entry for the same branch and refuses when the
  template's fields differ from the ones it writes.

The tool takes the project root as an argument and reads no project-specific
name, so one installed copy can serve other projects that adopt the same
documents. It writes no commit id, pull request number, or merge state.

## 4. Data

- Trees are `TreeNode::File(Metadata)` or
  `TreeNode::Directory { metadata, children }`, with children in a sorted map
  keyed by name.
- `Metadata` holds `atime` and `mtime` as Unix seconds, each rounded down to a
  multiple of 60.
- Android metadata comes from `ls -lab` and `ls -ladb` output, parsed by
  `src/adb/parser.rs`. Android `ls` prints minute resolution. Pre-1970
  timestamps are supported. Escaped names such as `a\ file.txt` are unescaped.
  Lines `total N` are skipped. Messages `No such file or directory`,
  `Not a directory`, and `Permission denied` map to `NotFound`,
  `NotADirectory`, and `PermissionDenied` I/O errors.
- Android times are written with `touch -at <YYYYMMDDhhmm> -mt <YYYYMMDDhhmm>`
  in UTC.
- Android path separator is `/`; local paths use the platform separator.

## 5. Behavior and algorithms

### 5.1 Run sequence

`sync::run` performs these steps in order:

1. Build the ADB backend and test the connection.
2. Pick source and destination filesystems from the direction.
3. Adjust paths (5.2) and normalize them.
4. Read the source tree. It MUST exist and yield content, otherwise
   `source <path> has no syncable content`.
5. Read the destination tree. A not-found destination is an empty tree.
6. Log both trees at `info`.
7. Resolve exclude patterns (5.3) and compute the `Diff` (5.4).
8. Plan the removals (5.5) and execute them, honoring `--dry-run`; then copy
   `diff.copy` (5.6).

### 5.2 Destination path adjustment

If the destination does not exist, paths are used as given. A destination that
is a symbolic link is refused (REQ-SAFE-3). A destination that is a file is
used as given. If the destination is a directory and the source is a regular
file, or a directory without a trailing separator, the source base name is
appended to the destination (rsync behavior). A source directory with a
trailing separator syncs its contents into the destination.

Worked example: `adbsync push ./Music /sdcard/` with `/sdcard/` existing syncs
into `/sdcard/Music`. `adbsync push ./Music/ /sdcard/` syncs the contents of
`Music` into `/sdcard/`.

### 5.3 Exclude patterns

Each pattern is joined to the destination root (when the source is a
directory) or concatenated to the destination path (when the source is a file),
then normalized. A candidate matches when the whole destination path matches:

- `*` matches any sequence, including `/` and empty.
- `?` matches exactly one character.
- `[abc]` matches one listed character; `[!abc]` matches one not listed.
  There are no ranges. An unterminated `[` matches a literal `[`.
- Any other character matches itself.

A matched path is not copied or deleted by default. Matching is applied
recursively, including when the destination directory does not exist yet.

### 5.4 Tree diff

`diff_trees(source, destination, ...)` returns `Diff` with five independent
trees: `delete`, `copy`, `excluded_source`, `unaccounted_destination`,
`excluded_destination`. For each node pair:

| Source | Destination | Result |
| --- | --- | --- |
| excluded path | any | `excluded_source` and `excluded_destination`; destination is also `unaccounted_destination` when the source is absent |
| none | none | empty |
| none | file or directory | `unaccounted_destination` (directories recurse) |
| file | none | `copy` |
| directory | none | `copy` of every child that is not excluded |
| file | file | when source `mtime` > destination `mtime`: `delete` destination and `copy` source; otherwise empty |
| file | directory | `RefuseOverwrite` error when overwrite is refused; otherwise `delete` and `copy` |
| directory | file | `RefuseOverwrite` error when overwrite is refused; otherwise `delete` and `copy` |
| directory | directory | merge of children, source names first, then destination-only names; a directory is included in a result only when it has children |

Overwrite is refused when neither `--dry-run` nor `--force` is set.

Worked example: the source directory holds `a.txt` (mtime 120) and `b.txt`
(mtime 60). The destination directory holds `a.txt` (mtime 60) and `c.txt`.
The result is:

- `a.txt`: source is newer, so it is in `delete` and in `copy`.
- `b.txt`: absent at the destination, so it is in `copy` only.
- `c.txt`: absent from the source, so it is in `unaccounted_destination`. It
  is removed only when `--del` is given.

### 5.5 Removal planning

Removals are planned from the full destination tree, the source tree, and the
exclude patterns, not from the `Diff` trees (which describe what differs, and
list directories that are only containers for entries). `remove(source,
destination)` walks both trees together and produces an ordered list of files
and directories to remove. A directory is listed only when all of it is to go.

For a destination node whose path matches an exclude pattern: with
`--delete-excluded` list the whole node, otherwise keep it and stop. For every
other node:

| Source | Destination | Listed |
| --- | --- | --- |
| none | file | the file, with `--del` |
| none | directory | see below |
| file | file | the destination file, when the source `mtime` is greater |
| file | directory | the whole directory (a type overwrite) |
| directory | file | the file (a type overwrite) |
| directory | directory | nothing for the directory; walk its children |

A destination-only directory is listed as a whole with `--del` when it holds
no excluded entry or `--delete-excluded` is set. Otherwise, with `--del` or
(`--delete-excluded` and the directory holds an excluded entry), it is kept and
its children are walked, so excluded content and anything else to keep survive.

Worked example: the destination holds `sub/a.txt` (also in the source,
unchanged), `sub/old.tmp`, and the exclude pattern is `*.tmp`. With
`--delete-excluded` only `sub/old.tmp` is listed. With `--del` and
`--delete-excluded` together, a destination-only `old.tmp` is listed once.

### 5.6 Copy

`copy_tree` creates directories with `make_dirs`, then transfers each file with
`adb push` (push) or `adb pull` (pull), then sets the destination times from
the source metadata so the next run sees equal minute-resolution times.

### 5.7 Permission denied

With `--skip-permission-denied`, a directory that cannot be listed is recorded,
logged at `warn`, and treated as absent. Without it, the error aborts the run.

## 6. Architecture

Three boundaries: configuration, a pure planner, and side-effecting adapters.
The planner does not depend on subprocesses, filesystems, or the network.

| File | Purpose |
| --- | --- |
| `src/main.rs` | Parse CLI, initialize logging, run sync or `config init`, map errors to exit 1 |
| `src/lib.rs` | Library root exposing the modules |
| `src/cli.rs` | `clap` definitions, config merge, `Config` construction |
| `src/config_file.rs` | TOML config structures, platform locations, file layering, merge rules, deprecated names |
| `src/config_env.rs` | The `ADBSYNC_ADB_*` environment variables as a config layer |
| `src/config_init.rs`, `src/default_config.toml` | The default-file generator behind `config init`, and the file it writes |
| `src/sync.rs` | Run sequence, tree diff, exclude matching, execution |
| `src/tree.rs` | `TreeNode`, `Metadata`, tree logging |
| `src/fs/mod.rs` | `FileSystem` trait and shared tree traversal |
| `src/fs/local.rs` | Local filesystem adapter |
| `src/fs/android.rs` | Android adapter over `AdbBackend` using `ls`, `rm`, `mkdir`, `touch` |
| `src/adb/mod.rs` | `AdbBackend` trait, external, native, and fallback backends, adb discovery |
| `src/adb/parser.rs` | Android `ls` output parser |
| `src/error.rs` | `Error` type and `Result` alias |
| `src/logging.rs` | `tracing` subscriber setup |
| `src/progress.rs` | `SyncEvent`, `SyncObserver`, and `NoObserver`: the progress events of a sync (3.7) |
| `src/self_report.rs` | The embedded `--libs-version` and `--sbom` text (3.6) |
| `build.rs`, `build_support.rs` | Write that text at build time; `build_support.rs` holds the logic that is unit tested (mode, plan, formatting, the minimal SBOM) |
| `tests/cli.rs` | Integration tests that run the binary against the fake `adb` |
| `tests/spec.rs` | Tests that keep this specification true |
| `tests/docs.rs` | Tests that keep `HANDOFF.md` and `CHANGELOG.md` free of git-derived facts and in step with each other and the spec, and test `scripts/docs-stamp.sh` |
| `tests/fixtures/fake-adb` | Python fake `adb`: maps device paths into a directory, logs calls |
| `.github/workflows/ci.yml` | CI, manual by default; calls the `ci/*` Makefile targets |
| `Makefile` | Task runner (twelve-section layout) |
| `scripts/libs-version.sh`, `scripts/sbom.sh`, `scripts/checksums.sh`, `scripts/changelog-status.sh`, `scripts/docs-stamp.sh` | Logic behind the Makefile targets of the same names |
| `scripts/install-handoff-skill.sh` | Installs the `handoff` skill (`docs/handoff-skill.md`) and the tool below at user level, outside the agent sandbox |
| `scripts/handoff.py`, `scripts/test_handoff.py` | The handoff tool (Python 3.11, standard library only) and its tests; the source is kept here because the agent sandbox cannot write `~/.agents`, and the installer puts the copy there |
| `docs/handoff-items.toml` | The outstanding-work items; `HANDOFF.md` section 4 is generated from it |
| `scripts/githooks/pre-commit` | Pre-commit hook: fmt, clippy, deny, tests |

Key types: `Cli` and `Config` (options), `AdbRuntimeConfig` (backend options),
`AdbBackend` (`test_connection`, `shell_lines`, `push`, `pull`), `FileSystem`,
`TreeNode`, `Diff`.

The native backend opens a new device connection per operation, so the backend
trait stays immutable and shareable. `--show-progress` has no effect on the
native backend because `adb_client` exposes no progress callback.

## 7. Security and privacy model

- Untrusted inputs: file names reported by the device, paths from the command
  line, config files, and `adb` output.
- Trust boundary: the local machine trusts the `adb` executable it runs and the
  device it connects to.
- Mitigations: paths sent to `adb shell` are quoted by both backends
  (REQ-NFR-2); the planner refuses type overwrites and symlink destinations; destructive behavior needs
  explicit flags; `--dry-run` is available everywhere.
- No secrets are logged. Config values are not echoed in errors beyond the file
  path. A config parse error gives the path, line, and column only, never the
  parser's message or excerpt; an `ADBSYNC_LOG` value that is not valid Unicode
  is an invalid level and is not echoed.
- Supply chain: `Cargo.lock` is committed and `deny.toml` sets the policy
  (advisories, licenses, bans, sources). Two advisories are accepted with an
  owner and a review date of 2027-02-17: RUSTSEC-2023-0071 (`rsa` 0.9.x, used
  by `adb_client` to sign the ADB auth token with the user's own key; no fixed
  stable release) and RUSTSEC-2026-0543 (`chrono` unmaintained; also required
  by `adb_client`). See DEC-6.

## 8. Error handling and logging

All fallible functions return `error::Result`. The `Error` variants and their
messages:

| Variant | Message |
| --- | --- |
| `Fs` | `{side} path {path:?}: {source}` |
| `AdbCommand` | `adb command failed: {command}` |
| `AdbParse` | `adb shell returned an unexpected line: {line}` |
| `AdbNotFound` | `adb executable not found; set --adb-bin or ADB` |
| `AdbConfig` | `invalid adb configuration: {message}` |
| `NativeAdb` | `native adb backend failed: {message}` |
| `ConfigWrite` | `failed to write config {path:?}: ...` |
| `ConfigRead`, `ConfigParse` | `failed to read config {path:?}: ...`, `failed to parse config {path:?} at line N, column M: ...` |
| `RefuseOverwrite` | `refusing to overwrite {kind} {dest} with {kind} {src}; use --force if this is intended` |
| `DestinationSymlink` | `destination is a symlink: {path}; refusing because the target behavior is ambiguous` |
| `InvalidExcludePattern`, `Encoding`, `Message`, `Io` | as named |

Every error is fatal and ends the run with exit 1. A failed native operation
with fallback enabled is logged at `warn` and retried on the external backend.

## 9. Technology and dependencies

Rust 2024 edition on stable. The minimum supported version is `rust-version`
1.98 in `Cargo.toml`; `rust-toolchain.toml` selects the same channel and the CI
workflow MUST agree with both. Formatting follows `rustfmt.toml`. Lints
are set in the `[lints]` tables of `Cargo.toml`: `clippy::all` and
`clippy::pedantic` plus the restriction lints of `agents/rust_style_guide.md`.
`clippy.toml` allows `unwrap` and `expect` in tests only. A suppressed lint
uses `#[expect(..., reason = "...")]`.

| Crate | Version | Reason |
| --- | --- | --- |
| `adb_client` | 3.2.3 (`usb` feature, no defaults); 4.0.0 builds with no code change but fixes no advisory, so it is not adopted | Native ADB over USB and TCP |
| `chrono` | 0.4 (`std`) | Android timestamp parse and format |
| `clap` | 4.5 (`derive`) | Command line parsing |
| `encoding_rs` | 0.8 | Decode `adb` output in non-UTF-8 encodings |
| `filetime` | 0.2 | Set local file times |
| `regex` | 1.11 | Parse `ls` and daemon messages |
| `serde` | 1.0 (`derive`) | Config deserialization |
| `thiserror` | 2.0 | Error type |
| `toml` | 0.9 | Config parsing |
| `tracing`, `tracing-subscriber` | 0.1, 0.3 (`env-filter`) | Logging |
| `assert_cmd`, `predicates`, `rstest`, `tempfile` | 2.0, 3.1, 0.28, 3.14 | Dev only: run the binary in integration tests, match output, parameterize cases, make temporary directories |

License: Apache-2.0 (decision DEC-1).

## 10. Build, run, test, and release

- Build: `cargo build` or `make build`; release: `make build/release`.
- Required pipeline (`make check` runs the first three; `make deny` the last):

  ```sh
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets --all-features -- -D warnings
  cargo test --workspace --all-targets --all-features
  cargo test --workspace --doc --all-features
  cargo deny check
  ```

- Task runner: the `Makefile`, in the twelve-section layout of
  `agents/makefile.md`, compatible with GNU Make 3.81. Sections 7 (containers)
  and 8 (database) are marked not applicable. Targets: `build/*`, `run/*`,
  `fmt`, `fmt/check`, `lint`, `test`, `test/unit`, `test/integration`,
  `test/doc`, `coverage`, `deny`, `changelog/status`, `docs/check`,
  `docs/stamp`, `libs-version`, `sbom`,
  `sbom/install`, `release/package`, `release/checksums`, `release/verify`,
  `ci/*`, `clean`, `distclean`, and `purge` (needs `CONFIRM=yes` and checks it
  before removing anything). `ci/*` targets set `FROZEN=1` (lock file only)
  and `WERROR=1`. `make libs-version` lists the libraries the binary ships
  (`cargo tree --edges normal`), `make sbom` writes `artifacts/sbom/bom.json`
  with `cargo-cyclonedx` pinned by `CARGO_CYCLONEDX_VERSION`, and
  `make changelog/status` prints each changelog entry's merge commit, pull
  request, and merge time from git. `make release/package` builds with
  `ADBSYNC_SBOM=full` (3.6) and needs `cargo-cyclonedx`.
  `make docs/check` runs the Markdown lint, `scripts/handoff.py check` (the
  table in `HANDOFF.md` matches `docs/handoff-items.toml`), the tool's own
  tests, `tests/docs.rs`, and `tests/spec.rs`, and `ci/lint` calls it; `make docs/stamp` prints the UTC time
  and, with `ARGS=--apply`, writes it into the three document timestamps
  (`scripts/docs-stamp.sh`).
- CI: `.github/workflows/ci.yml` runs `make ci/deps`, `ci/lint`, `ci/test`, and
  `ci/build` on Linux and macOS, and `cargo deny check`. It runs only when started by hand, or when the repository
  variable `AUTO_CI` is `true`. Its Rust toolchain MUST equal
  `rust-toolchain.toml`.
- Pre-commit hook: `scripts/githooks/pre-commit`. Install with
  `git config core.hooksPath scripts/githooks`.
- Integration tests are Unix-only and need `python3` for the fake `adb`.
- Pinned tool versions: the Rust channel is pinned (see section 9).
  `cargo-cyclonedx` is pinned by `CARGO_CYCLONEDX_VERSION` and `markdownlint-cli2`
  by `MARKDOWNLINT_VERSION`, both in the `Makefile`; `cargo-deny` is not pinned.

## 11. Verification plan

| Requirement | Verification | Status |
| --- | --- | --- |
| REQ-PLAN-1..4, REQ-SAFE-1, REQ-EXC-1 | Unit tests in `src/sync.rs` with fake filesystems | Present |
| REQ-ADB-1, REQ-CFG-1 | Unit tests in `src/cli.rs` and `src/config_file.rs` | Partial |
| REQ-PROG-1 | `tests/progress.rs` runs the library against the fake `adb`: plan and per-file order, dry run, deletions, and a failing copy that stops the sync | Met |
| REQ-SELF-1 | Unit tests in `build_support.rs` (run through `src/lib.rs`: mode and plan, library formatting, the minimal SBOM); integration tests in `tests/cli.rs` comparing `--libs-version` with `scripts/libs-version.sh` and `--sbom` with it, and the closed-pipe case; the fallback and release paths were run by hand in a temporary copy (the build has no automated test for a missing `cargo-cyclonedx`) | Partial |
| REQ-CFG-2, REQ-CFG-3 | Unit tests in `src/config_file.rs`, `src/config_env.rs`, and `src/config_init.rs` (paths per platform, merge rules, layer order, deprecated names, variables, the default file); integration tests in `tests/cli.rs` that run every layer through the binary | Present |
| Android `ls` parsing | Unit tests in `src/adb/parser.rs` | Present |
| REQ-SAFE-1..5, REQ-PLAN-2, REQ-PLAN-4, REQ-EXC-1, REQ-ADB-2, exit codes | Integration tests in `tests/cli.rs` with the fake `adb`; removal planner unit tests in `src/sync.rs` | Present |
| Behavior on a real device | Manual procedure in `docs/developer-guide.md` | Manual only |
| Specification matches code | `tests/spec.rs`: dependency table, `rust-version`, CI toolchain, command line table, error messages, requirement IDs; the section 5.4 worked example is a unit test | Present |
| `HANDOFF.md` and `CHANGELOG.md` hold no commit ids, pull request numbers, or merge state, and carry timestamps | `tests/docs.rs` | Present |
| A finished item is gone from `HANDOFF.md`, and the spec names only open items | `tests/docs.rs` | Present |
| `scripts/docs-stamp.sh` rewrites exactly the three timestamp lines | `tests/docs.rs` | Present |

Realistic validation: run the manual device procedure against a disposable
path, with `--dry-run` first. Results of each run are recorded in
`CHANGELOG.md`. Required coverage: every requirement above has at least one
test, and each unhappy path of the planner is covered.

## 12. Decisions

- DEC-1 (License): Apache-2.0 is kept. Context: the global default is MIT.
  Choice: keep the existing license by owner decision on 2026-11-17.
  Alternatives: relicense to MIT. Consequence: the `deny.toml` allow list and
  README state Apache-2.0.
- DEC-2 (Logging): `tracing` stays the logging layer, with named verbosity
  levels `none`, `minimal`, and `verbose` added (owner decision, 2026-11-17).
  Alternative: replace with OpenTelemetry. Consequence: implemented in 3.5. A
  fourth level, `normal`, names the previous default so that output does not
  change unless a level is chosen; logs moved from stdout to stderr.
- DEC-3 (Config layout): Follow `agents/configuration.md`: six-level
  precedence, `adbsync_config*.toml` names, platform paths, `ADBSYNC_*`
  environment variables, and a default-file generator. The current file names
  stay as deprecated fallbacks for one release (owner decision, 2026-11-17).
  Consequence: a migration note is needed in the release notes; the end-user guide
  has one.
- DEC-4 (Telemetry): No OpenTelemetry export. Rationale: `adbsync` is a
  short-lived CLI, so `observability.md` for services is applied only to its
  local-logging and privacy rules. Alternative: `tracing-opentelemetry`.
- DEC-5 (Terminal UI): A TUI for selecting files and folders and monitoring
  transfers is planned as the last phase (H-12). It will be built on the same
  planner and `AdbBackend`, so the CLI and TUI share behavior. Library:
  `ratatui` with `crossterm` (owner decision, 2026-11-17). Alternative:
  `cursive`.
- DEC-6 (Accepted advisories): RUSTSEC-2023-0071 and RUSTSEC-2026-0543 are
  ignored in `deny.toml` until 2027-02-17. Context: both come through
  `adb_client`, which still uses them in 4.0.0, and neither has a fixed
  release. Rationale: `adbsync` is a local CLI that signs only with the user's
  own key. Alternatives: drop the native backend, or fork `adb_client`.
  Consequence: re-check by the review date, and remove the entries when
  `adb_client` moves to a fixed `rsa` and a maintained time library.
