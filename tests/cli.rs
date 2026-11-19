//! Integration tests for the `adbsync` binary.
//!
//! Each test runs the real binary against `tests/fixtures/fake-adb`, which
//! stands in for an Android device by mapping device paths into a temporary
//! directory. Requirement IDs refer to `ENGINEERING.md`.

#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "test helpers may panic on setup failures"
)]

use assert_cmd::assert::Assert;
use assert_cmd::cargo::cargo_bin_cmd;
use filetime::{FileTime, set_file_mtime};
use predicates::prelude::*;
use rstest::rstest;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// A modification time on a minute boundary, so minute rounding keeps it.
const BASE: i64 = 1_699_999_980;
const HOUR: i64 = 3_600;
const FAKE_ADB: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake-adb");

/// A fake device, a local directory, and a scratch area for logs and config.
struct Fixture {
    device: TempDir,
    local: TempDir,
    scratch: TempDir,
}

impl Fixture {
    fn new() -> Self {
        Self {
            device: TempDir::new().unwrap(),
            local: TempDir::new().unwrap(),
            scratch: TempDir::new().unwrap(),
        }
    }

    fn local_path(&self, relative: &str) -> PathBuf {
        self.local.path().join(relative)
    }

    fn device_path(&self, android: &str) -> PathBuf {
        self.device.path().join(android.trim_start_matches('/'))
    }

    fn log_path(&self) -> PathBuf {
        self.scratch.path().join("adb.log")
    }

    fn put_local(&self, relative: &str, contents: &str, mtime: i64) {
        put(&self.local_path(relative), contents, mtime);
    }

    fn put_device(&self, android: &str, contents: &str, mtime: i64) {
        put(&self.device_path(android), contents, mtime);
    }

    /// Runs `adbsync <flags> <direction> <first> <second>` with the fake `adb`.
    fn sync(&self, flags: &[&str], direction: &str, first: &str, second: &str) -> Assert {
        self.command(flags)
            .args([direction, first, second])
            .assert()
    }

    fn command(&self, flags: &[&str]) -> assert_cmd::Command {
        let mut command = self.bare_command();
        command.args(["--adb-bin", FAKE_ADB]).args(flags);
        command
    }

    /// The binary with a clean environment and the fake `adb` root, but no
    /// `--adb-bin`, so the `adb` to run comes from configuration.
    fn bare_command(&self) -> assert_cmd::Command {
        let mut command = cargo_bin_cmd!("adbsync");
        command
            .current_dir(self.local.path())
            .env_remove("ADB")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("ADBSYNC_LOG")
            .env_remove("ADBSYNC_ENV")
            .env_remove("NO_COLOR")
            .env("HOME", self.scratch.path())
            .env("XDG_CONFIG_HOME", self.config_home())
            .env("FAKE_ADB_ROOT", self.device.path())
            .env("FAKE_ADB_LOG", self.log_path());
        for name in better_adb_sync_rs::config_env::ADB_VARIABLES {
            command.env_remove(name);
        }
        command
    }

    /// The user configuration root the tests point `XDG_CONFIG_HOME` at.
    fn config_home(&self) -> PathBuf {
        self.scratch.path().join("xdg")
    }

    /// Writes `contents` as `name` in the user configuration directory.
    fn put_user_config(&self, name: &str, contents: &str) {
        let directory = self.config_home().join("adb-sync-rs");
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join(name), contents).unwrap();
    }

    /// Writes `contents` as `name` in the working directory.
    fn put_local_config(&self, name: &str, contents: &str) {
        fs::write(self.local.path().join(name), contents).unwrap();
    }

    /// Pushes `src` with whatever configuration the test set up.
    fn push_with(&self, mut command: assert_cmd::Command) -> Assert {
        self.put_local("src/a.txt", "alpha", BASE);
        let source = format!("{}/", self.local_path("src").display());
        command.args(["push", &source, "/sdcard/dst"]).assert()
    }

    /// Pushes the local `src` directory contents to `/sdcard/dst`.
    fn push_src(&self, flags: &[&str]) -> Assert {
        let source = format!("{}/", self.local_path("src").display());
        self.sync(flags, "push", &source, "/sdcard/dst")
    }

    /// Calls the fake `adb` received that change the device or transfer files.
    fn mutations(&self) -> Vec<String> {
        let log = fs::read_to_string(self.log_path()).unwrap_or_default();
        log.lines()
            .filter(|line| {
                [
                    "push ",
                    "pull ",
                    "shell rm ",
                    "shell mkdir ",
                    "shell touch ",
                ]
                .iter()
                .any(|prefix| line.starts_with(prefix))
            })
            .map(str::to_owned)
            .collect()
    }

    fn clear_log(&self) {
        match fs::remove_file(self.log_path()) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            other => other.unwrap(),
        }
    }
}

fn put(path: &Path, contents: &str, mtime: i64) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
    set_file_mtime(path, FileTime::from_unix_time(mtime, 0)).unwrap();
}

fn mtime(path: &Path) -> i64 {
    FileTime::from_last_modification_time(&fs::metadata(path).unwrap()).unix_seconds()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn push_copies_files_and_preserves_times() {
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "alpha", BASE);
    fixture.put_local("src/sub/b.txt", "beta", BASE - HOUR);

    fixture.push_src(&[]).success();

    assert_eq!(read(&fixture.device_path("sdcard/dst/a.txt")), "alpha");
    assert_eq!(read(&fixture.device_path("sdcard/dst/sub/b.txt")), "beta");
    assert_eq!(mtime(&fixture.device_path("sdcard/dst/a.txt")), BASE);
    assert_eq!(
        mtime(&fixture.device_path("sdcard/dst/sub/b.txt")),
        BASE - HOUR
    );
}

#[test]
fn second_push_transfers_nothing() {
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "alpha", BASE);
    fixture.push_src(&[]).success();
    fixture.clear_log();

    fixture.push_src(&[]).success();

    assert_eq!(fixture.mutations(), Vec::<String>::new());
}

#[test]
fn dry_run_changes_nothing() {
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "alpha", BASE);
    fixture.put_device("sdcard/dst/old.txt", "old", BASE);

    fixture.push_src(&["--dry-run", "--del"]).success();

    assert_eq!(fixture.mutations(), Vec::<String>::new());
    assert!(!fixture.device_path("sdcard/dst/a.txt").exists());
    assert!(fixture.device_path("sdcard/dst/old.txt").exists());
}

#[test]
fn pull_copies_files_from_device() {
    let fixture = Fixture::new();
    fixture.put_device("sdcard/src/a.txt", "alpha", BASE);
    fixture.put_device("sdcard/src/sub/b.txt", "beta", BASE - HOUR);
    let destination = fixture.local_path("out");

    fixture
        .sync(&[], "pull", "/sdcard/src/", destination.to_str().unwrap())
        .success();

    assert_eq!(read(&destination.join("a.txt")), "alpha");
    assert_eq!(read(&destination.join("sub/b.txt")), "beta");
    assert_eq!(mtime(&destination.join("a.txt")), BASE);
}

#[test]
fn newer_source_replaces_only_that_file() {
    // REQ-PLAN-2: files that did not change must survive an update.
    let fixture = Fixture::new();
    fixture.put_local("src/changed.txt", "new", BASE);
    fixture.put_local("src/same.txt", "same", BASE);
    fixture.put_device("sdcard/dst/changed.txt", "old", BASE - HOUR);
    fixture.put_device("sdcard/dst/same.txt", "same", BASE);

    fixture.push_src(&[]).success();

    assert_eq!(read(&fixture.device_path("sdcard/dst/changed.txt")), "new");
    assert_eq!(read(&fixture.device_path("sdcard/dst/same.txt")), "same");
}

#[test]
fn pull_update_replaces_only_the_changed_file() {
    // The local filesystem is the destination here, so this covers the other
    // `FileSystem` implementation and transfer direction.
    let fixture = Fixture::new();
    fixture.put_device("sdcard/src/changed.txt", "new", BASE);
    fixture.put_device("sdcard/src/same.txt", "same", BASE);
    fixture.put_local("out/changed.txt", "old", BASE - HOUR);
    fixture.put_local("out/same.txt", "same", BASE);
    let destination = fixture.local_path("out");

    fixture
        .sync(&[], "pull", "/sdcard/src/", destination.to_str().unwrap())
        .success();

    assert_eq!(read(&destination.join("changed.txt")), "new");
    assert_eq!(read(&destination.join("same.txt")), "same");
}

#[test]
fn pull_update_in_a_subdirectory_keeps_unchanged_siblings() {
    let fixture = Fixture::new();
    fixture.put_device("sdcard/src/sub/changed.txt", "new", BASE);
    fixture.put_device("sdcard/src/sub/same.txt", "same", BASE);
    fixture.put_local("out/sub/changed.txt", "old", BASE - HOUR);
    fixture.put_local("out/sub/same.txt", "same", BASE);
    let destination = fixture.local_path("out");

    fixture
        .sync(&[], "pull", "/sdcard/src/", destination.to_str().unwrap())
        .success();

    assert_eq!(read(&destination.join("sub/changed.txt")), "new");
    assert_eq!(read(&destination.join("sub/same.txt")), "same");
}

#[test]
fn pull_with_del_keeps_excluded_files_and_removes_other_local_extras() {
    let fixture = Fixture::new();
    fixture.put_device("sdcard/src/a.txt", "alpha", BASE);
    fixture.put_local("out/a.txt", "alpha", BASE);
    fixture.put_local("out/gone/y.txt", "y", BASE);
    fixture.put_local("out/gone/keep.tmp", "keep", BASE);
    let destination = fixture.local_path("out");

    fixture
        .sync(
            &["--exclude", "*.tmp", "--del"],
            "pull",
            "/sdcard/src/",
            destination.to_str().unwrap(),
        )
        .success();

    assert_eq!(read(&destination.join("a.txt")), "alpha");
    assert!(destination.join("gone/keep.tmp").exists());
    assert!(!destination.join("gone/y.txt").exists());
}

#[test]
fn newer_nested_source_replaces_only_that_file() {
    // REQ-PLAN-2, one directory level down.
    let fixture = Fixture::new();
    fixture.put_local("src/sub/changed.txt", "new", BASE);
    fixture.put_local("src/sub/same.txt", "same", BASE);
    fixture.put_device("sdcard/dst/sub/changed.txt", "old", BASE - HOUR);
    fixture.put_device("sdcard/dst/sub/same.txt", "same", BASE);

    fixture.push_src(&[]).success();

    assert_eq!(
        read(&fixture.device_path("sdcard/dst/sub/changed.txt")),
        "new"
    );
    assert_eq!(
        read(&fixture.device_path("sdcard/dst/sub/same.txt")),
        "same"
    );
}

#[test]
fn older_source_is_left_alone() {
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "older", BASE - HOUR);
    fixture.put_device("sdcard/dst/a.txt", "newer", BASE);

    fixture.push_src(&[]).success();

    assert_eq!(read(&fixture.device_path("sdcard/dst/a.txt")), "newer");
}

#[rstest]
#[case::without_del(&[], true)]
#[case::with_del(&["--del"], false)]
fn destination_only_files_need_del_to_be_removed(#[case] flags: &[&str], #[case] survives: bool) {
    // REQ-SAFE-2
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "alpha", BASE);
    fixture.put_device("sdcard/dst/extra.txt", "extra", BASE);

    fixture.push_src(flags).success();

    assert_eq!(
        fixture.device_path("sdcard/dst/extra.txt").exists(),
        survives
    );
    assert_eq!(read(&fixture.device_path("sdcard/dst/a.txt")), "alpha");
}

#[test]
fn del_removes_destination_only_directories() {
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "alpha", BASE);
    fixture.put_device("sdcard/dst/gone/deep/x.txt", "x", BASE);

    fixture.push_src(&["--del"]).success();

    assert!(!fixture.device_path("sdcard/dst/gone").exists());
    assert!(fixture.device_path("sdcard/dst/a.txt").exists());
}

#[test]
fn del_keeps_excluded_files_inside_destination_only_directories() {
    // REQ-SAFE-2: an excluded file is only removed with --delete-excluded.
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "alpha", BASE);
    fixture.put_device("sdcard/dst/gone/keep.tmp", "keep", BASE);
    fixture.put_device("sdcard/dst/gone/y.txt", "y", BASE);

    fixture.push_src(&["--exclude", "*.tmp", "--del"]).success();

    assert!(fixture.device_path("sdcard/dst/gone/keep.tmp").exists());
    assert!(!fixture.device_path("sdcard/dst/gone/y.txt").exists());
}

#[test]
fn delete_excluded_keeps_synced_siblings_of_excluded_files() {
    // REQ-SAFE-2: --delete-excluded removes the excluded file, not its directory.
    let fixture = Fixture::new();
    fixture.put_local("src/sub/a.txt", "alpha", BASE);
    fixture.put_device("sdcard/dst/sub/a.txt", "alpha", BASE);
    fixture.put_device("sdcard/dst/sub/old.tmp", "old", BASE);

    fixture
        .push_src(&["--exclude", "*.tmp", "--delete-excluded"])
        .success();

    assert!(!fixture.device_path("sdcard/dst/sub/old.tmp").exists());
    assert_eq!(read(&fixture.device_path("sdcard/dst/sub/a.txt")), "alpha");
}

#[test]
fn del_with_delete_excluded_succeeds_when_an_excluded_file_is_destination_only() {
    // The excluded file must be removed once, not twice.
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "alpha", BASE);
    fixture.put_device("sdcard/dst/old.tmp", "old", BASE);

    fixture
        .push_src(&["--exclude", "*.tmp", "--del", "--delete-excluded"])
        .success();

    assert!(!fixture.device_path("sdcard/dst/old.tmp").exists());
}

#[test]
fn excluded_files_are_not_copied() {
    // REQ-EXC-1
    let fixture = Fixture::new();
    fixture.put_local("src/keep.txt", "keep", BASE);
    fixture.put_local("src/skip.tmp", "skip", BASE);

    fixture.push_src(&["--exclude", "*.tmp"]).success();

    assert!(fixture.device_path("sdcard/dst/keep.txt").exists());
    assert!(!fixture.device_path("sdcard/dst/skip.tmp").exists());
}

#[test]
fn exclude_from_reads_one_pattern_per_line() {
    let fixture = Fixture::new();
    fixture.put_local("src/keep.txt", "keep", BASE);
    fixture.put_local("src/skip.tmp", "skip", BASE);
    fixture.put_local("src/skip.bak", "skip", BASE);
    let patterns = fixture.scratch.path().join("excludes.txt");
    fs::write(&patterns, "*.tmp\n\n*.bak\n").unwrap();

    fixture
        .push_src(&["--exclude-from", patterns.to_str().unwrap()])
        .success();

    assert!(fixture.device_path("sdcard/dst/keep.txt").exists());
    assert!(!fixture.device_path("sdcard/dst/skip.tmp").exists());
    assert!(!fixture.device_path("sdcard/dst/skip.bak").exists());
}

#[rstest]
#[case::kept_by_default(&["--del"], true)]
#[case::removed_with_delete_excluded(&["--del", "--delete-excluded"], false)]
fn excluded_destination_files_need_delete_excluded(#[case] flags: &[&str], #[case] survives: bool) {
    // REQ-SAFE-2
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "alpha", BASE);
    fixture.put_device("sdcard/dst/old.tmp", "old", BASE);
    let mut all_flags = vec!["--exclude", "*.tmp"];
    all_flags.extend_from_slice(flags);

    fixture.push_src(&all_flags).success();

    assert_eq!(fixture.device_path("sdcard/dst/old.tmp").exists(), survives);
}

#[test]
fn file_over_directory_is_refused_without_force() {
    // REQ-SAFE-1
    let fixture = Fixture::new();
    fixture.put_local("src/x", "file", BASE);
    fixture.put_device("sdcard/dst/x/inner.txt", "inner", BASE);

    fixture
        .push_src(&[])
        .code(1)
        .stderr(predicate::str::contains("refusing to overwrite directory"));

    assert!(fixture.device_path("sdcard/dst/x/inner.txt").exists());
}

#[test]
fn file_over_directory_is_replaced_with_force() {
    let fixture = Fixture::new();
    fixture.put_local("src/x", "file", BASE);
    fixture.put_device("sdcard/dst/x/inner.txt", "inner", BASE);

    fixture.push_src(&["--force"]).success();

    assert_eq!(read(&fixture.device_path("sdcard/dst/x")), "file");
}

#[test]
fn symlinks_are_ignored_unless_copy_links_is_set() {
    // REQ-PLAN-4
    let fixture = Fixture::new();
    fixture.put_local("src/real.txt", "real", BASE);
    symlink("real.txt", fixture.local_path("src/link.txt")).unwrap();

    fixture.push_src(&[]).success();
    assert!(!fixture.device_path("sdcard/dst/link.txt").exists());

    fixture.push_src(&["--copy-links"]).success();
    assert_eq!(read(&fixture.device_path("sdcard/dst/link.txt")), "real");
}

#[test]
fn symlink_destination_is_refused() {
    // REQ-SAFE-3
    let fixture = Fixture::new();
    fixture.put_device("sdcard/src/a.txt", "alpha", BASE);
    let target = fixture.local_path("target");
    fs::create_dir(&target).unwrap();
    let link = fixture.local_path("link");
    symlink(&target, &link).unwrap();

    fixture
        .sync(&[], "pull", "/sdcard/src/", link.to_str().unwrap())
        .code(1)
        .stderr(predicate::str::contains("destination is a symlink"));
}

#[test]
fn unreadable_directories_fail_unless_skipped() {
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "alpha", BASE);
    let locked = fixture.local_path("src/locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    // Permission checks do not apply to the superuser; skip the test then.
    let enforced = fs::read_dir(&locked).is_err();

    if enforced {
        fixture.push_src(&[]).code(1);
        fixture.push_src(&["--skip-permission-denied"]).success();
        assert!(fixture.device_path("sdcard/dst/a.txt").exists());
    }

    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
}

/// File names that a shell would split, expand, or run if they were not quoted.
const AWKWARD_NAMES: [&str; 10] = [
    "with space.txt",
    "it's.txt",
    "say \"hi\".txt",
    "semi;colon.txt",
    "price$HOME.txt",
    "$(touch PWNED).txt",
    "`touch PWNED`.txt",
    "star*.txt",
    "paren(1).txt",
    "a&b|c.txt",
];

impl Fixture {
    /// Whether a command injected through a file name ran on the fake device.
    fn injected_a_command(&self) -> bool {
        self.device.path().join("PWNED").exists()
    }
}

#[test]
fn push_handles_file_names_that_a_shell_would_misread() {
    // REQ-NFR-2
    let fixture = Fixture::new();
    for name in AWKWARD_NAMES {
        fixture.put_local(&format!("src/{name}"), name, BASE);
    }

    fixture.push_src(&[]).success();

    for name in AWKWARD_NAMES {
        assert_eq!(
            read(&fixture.device_path(&format!("sdcard/dst/{name}"))),
            name
        );
    }
    assert!(!fixture.injected_a_command());
    fixture.clear_log();
    fixture.push_src(&[]).success();
    assert_eq!(fixture.mutations(), Vec::<String>::new());
}

#[test]
fn push_handles_directory_names_that_a_shell_would_misread() {
    // REQ-NFR-2
    let fixture = Fixture::new();
    fixture.put_local("src/semi;dir (1)/it's here/a.txt", "alpha", BASE);

    fixture.push_src(&[]).success();

    assert_eq!(
        read(&fixture.device_path("sdcard/dst/semi;dir (1)/it's here/a.txt")),
        "alpha"
    );
    assert!(!fixture.injected_a_command());
}

#[test]
fn pull_handles_file_names_that_a_shell_would_misread() {
    // REQ-NFR-2
    let fixture = Fixture::new();
    for name in AWKWARD_NAMES {
        fixture.put_device(&format!("sdcard/src/{name}"), name, BASE);
    }
    let destination = fixture.local_path("out");

    fixture
        .sync(&[], "pull", "/sdcard/src/", destination.to_str().unwrap())
        .success();

    for name in AWKWARD_NAMES {
        assert_eq!(read(&destination.join(name)), name);
    }
    assert!(!fixture.injected_a_command());
}

#[test]
fn del_removes_destination_files_whose_names_a_shell_would_misread() {
    // REQ-NFR-2, REQ-SAFE-2
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "alpha", BASE);
    for name in AWKWARD_NAMES {
        fixture.put_device(&format!("sdcard/dst/{name}"), name, BASE);
    }

    fixture.push_src(&["--del"]).success();

    for name in AWKWARD_NAMES {
        assert!(!fixture.device_path(&format!("sdcard/dst/{name}")).exists());
    }
    assert!(!fixture.injected_a_command());
}

#[test]
fn missing_source_exits_with_an_error_message() {
    let fixture = Fixture::new();

    fixture
        .sync(&[], "push", "/nonexistent/source", "/sdcard/dst")
        .code(1)
        .stderr(predicate::str::starts_with("error: "));
}

#[test]
fn missing_adb_executable_exits_with_an_error() {
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "alpha", BASE);
    let source = format!("{}/", fixture.local_path("src").display());

    fixture
        .bare_command()
        .args([
            "--adb-bin",
            "/nonexistent/adb",
            "push",
            &source,
            "/sdcard/dst",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("error: "));
}

#[rstest]
#[case::no_arguments(&[])]
#[case::unknown_flag(&["--no-such-flag", "push", "a", "b"])]
#[case::missing_paths(&["push"])]
#[case::conflicting_log_flags(&["-v", "-q", "push", "a", "b"])]
#[case::level_with_verbose(&["--log-level", "none", "-v", "push", "a", "b"])]
#[case::level_with_quiet(&["--log-level", "none", "-q", "push", "a", "b"])]
#[case::unknown_level(&["--log-level", "loud", "push", "a", "b"])]
fn usage_errors_exit_with_status_2(#[case] arguments: &[&str]) {
    cargo_bin_cmd!("adbsync").args(arguments).assert().code(2);
}

#[test]
fn usb_ids_must_be_given_together() {
    let fixture = Fixture::new();

    fixture
        .sync(
            &["--adb-usb-vendor-id", "0x18d1"],
            "push",
            "/nonexistent",
            "/sdcard/dst",
        )
        .code(1)
        .stderr(predicate::str::contains(
            "USB vendor and product IDs must be supplied together",
        ));
}

#[test]
fn config_file_supplies_the_adb_executable() {
    // REQ-CFG-1
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "alpha", BASE);
    let config = fixture.scratch.path().join("config.toml");
    fs::write(&config, format!("[adb]\nexternal-bin = \"{FAKE_ADB}\"\n")).unwrap();
    let source = format!("{}/", fixture.local_path("src").display());

    fixture
        .bare_command()
        .args([
            "--config",
            config.to_str().unwrap(),
            "push",
            &source,
            "/sdcard/dst",
        ])
        .assert()
        .success();

    assert!(fixture.device_path("sdcard/dst/a.txt").exists());
}

#[test]
fn config_file_with_unknown_key_is_rejected() {
    let fixture = Fixture::new();
    let config = fixture.scratch.path().join("config.toml");
    fs::write(&config, "[adb]\nno-such-key = 1\n").unwrap();

    fixture
        .command(&["--config", config.to_str().unwrap()])
        .args(["push", "/nonexistent", "/sdcard/dst"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("failed to parse config"));
}

/// Output from a push of one file and one symlink, which logs at every level:
/// the `SYNCING` banner at `normal`, a debug line at `verbose`, and a warning
/// about the ignored symlink at `minimal` and above.
struct LoggedRun {
    stdout: String,
    stderr: String,
    code: Option<i32>,
}

impl Fixture {
    fn logged_run(&self, flags: &[&str], environment: &[(&str, &str)]) -> LoggedRun {
        self.put_local("src/a.txt", "alpha", BASE);
        symlink("a.txt", self.local_path("src/link.txt")).unwrap();
        let source = format!("{}/", self.local_path("src").display());
        let mut command = self.command(flags);
        for (name, value) in environment {
            command.env(name, value);
        }
        let output = command
            .args(["push", &source, "/sdcard/dst"])
            .output()
            .unwrap();
        LoggedRun {
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            code: output.status.code(),
        }
    }
}

const BANNER: &str = "SYNCING";
const DEBUG_LINE: &str = "Exclude patterns";
const WARNING: &str = "Ignoring symlink";

#[rstest]
#[case::default(&[], &[], true, false, true)]
#[case::none(&["--log-level", "none"], &[], false, false, false)]
#[case::minimal(&["--log-level", "minimal"], &[], false, false, true)]
#[case::normal(&["--log-level", "normal"], &[], true, false, true)]
#[case::verbose(&["--log-level", "verbose"], &[], true, true, true)]
#[case::dash_v(&["-v"], &[], true, true, true)]
#[case::dash_q(&["-q"], &[], false, false, true)]
#[case::dash_qq(&["-qq"], &[], false, false, false)]
#[case::environment(&[], &[("ADBSYNC_LOG", "verbose")], true, true, true)]
#[case::environment_none(&[], &[("ADBSYNC_LOG", "none")], false, false, false)]
#[case::flag_beats_environment(&["--log-level", "verbose"], &[("ADBSYNC_LOG", "none")], true, true, true)]
#[case::dash_q_beats_environment(&["-q"], &[("ADBSYNC_LOG", "verbose")], false, false, true)]
fn log_levels_control_what_is_reported(
    #[case] flags: &[&str],
    #[case] environment: &[(&str, &str)],
    #[case] banner: bool,
    #[case] debug: bool,
    #[case] warning: bool,
) {
    // DEC-2
    let run = Fixture::new().logged_run(flags, environment);

    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(
        run.stderr.contains(BANNER),
        banner,
        "banner: {}",
        run.stderr
    );
    assert_eq!(
        run.stderr.contains(DEBUG_LINE),
        debug,
        "debug: {}",
        run.stderr
    );
    assert_eq!(
        run.stderr.contains(WARNING),
        warning,
        "warning: {}",
        run.stderr
    );
    assert_eq!(run.stdout, "", "logs must not go to stdout");
}

#[rstest]
#[case::default(&[], &[])]
#[case::no_color_flag(&["--no-color", "--log-level", "verbose"], &[])]
#[case::no_color_variable(&[], &[("NO_COLOR", "1")])]
fn logs_carry_no_color_codes_when_stderr_is_not_a_terminal(
    #[case] flags: &[&str],
    #[case] environment: &[(&str, &str)],
) {
    let run = Fixture::new().logged_run(flags, environment);

    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert!(!run.stderr.contains('\u{1b}'), "{:?}", run.stderr);
}

#[test]
fn no_color_works_with_every_log_level() {
    for level in ["none", "minimal", "normal", "verbose"] {
        let run = Fixture::new().logged_run(&["--no-color", "--log-level", level], &[]);
        assert_eq!(run.code, Some(0), "{level}: {}", run.stderr);
    }
}

#[test]
fn failures_are_reported_even_when_the_level_is_none() {
    let fixture = Fixture::new();

    fixture
        .command(&["--log-level", "none"])
        .args(["push", "/nonexistent", "/sdcard/dst"])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("error: "));
}

#[test]
fn a_bad_environment_level_is_a_usage_failure_that_hides_the_value() {
    let fixture = Fixture::new();

    fixture
        .command(&[])
        .env("ADBSYNC_LOG", "loud-secret")
        .args(["push", "/nonexistent", "/sdcard/dst"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("ADBSYNC_LOG must be one of"))
        .stderr(predicate::str::contains("loud-secret").not());
}

#[test]
fn a_non_unicode_environment_level_is_rejected_and_a_flag_still_overrides_it() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let fixture = Fixture::new();
    let invalid = OsStr::from_bytes(b"loud\xff-secret");

    fixture
        .command(&[])
        .env("ADBSYNC_LOG", invalid)
        .args(["push", "/nonexistent", "/sdcard/dst"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("ADBSYNC_LOG must be one of"))
        .stderr(predicate::str::contains("secret").not());

    fixture
        .command(&["--log-level", "verbose"])
        .env("ADBSYNC_LOG", invalid)
        .args(["push", "/nonexistent", "/sdcard/dst"])
        .assert()
        .stderr(predicate::str::contains("ADBSYNC_LOG must be one of").not());
}

#[test]
fn config_parse_errors_name_the_file_and_place_but_never_echo_values() {
    // ENGINEERING.md section 7: config values are not echoed in errors.
    for contents in [
        "[logging]\nlevel = \"loud-secret\"\n",
        "[adb]\naddress = 12345678\n",
        "[adb]\nbackend = \"secret-backend\"\n",
    ] {
        let fixture = Fixture::new();
        let config = fixture.scratch.path().join("config.toml");
        fs::write(&config, contents).unwrap();

        fixture
            .command(&["--config", config.to_str().unwrap()])
            .args(["push", "/nonexistent", "/sdcard/dst"])
            .assert()
            .code(1)
            .stderr(predicate::str::contains("failed to parse config"))
            .stderr(predicate::str::contains("config.toml"))
            .stderr(predicate::str::contains("line 2"))
            .stderr(predicate::str::contains("secret").not())
            .stderr(predicate::str::contains("12345678").not());
    }
}

#[test]
fn config_file_sets_the_log_level_and_the_environment_overrides_it() {
    let fixture = Fixture::new();
    let config = fixture.scratch.path().join("config.toml");
    fs::write(&config, "[logging]\nlevel = \"minimal\"\n").unwrap();
    let config = config.to_str().unwrap();

    let from_file = fixture.logged_run(&["--config", config], &[]);
    assert!(!from_file.stderr.contains(BANNER), "{}", from_file.stderr);
    assert!(from_file.stderr.contains(WARNING), "{}", from_file.stderr);

    let overridden =
        Fixture::new().logged_run(&["--config", config], &[("ADBSYNC_LOG", "verbose")]);
    assert!(overridden.stderr.contains(BANNER), "{}", overridden.stderr);
}

#[test]
fn config_file_with_an_unknown_logging_key_or_level_is_rejected() {
    for contents in [
        "[logging]\nlevl = \"none\"\n",
        "[logging]\nlevel = \"loud\"\n",
    ] {
        let fixture = Fixture::new();
        let config = fixture.scratch.path().join("config.toml");
        fs::write(&config, contents).unwrap();

        fixture
            .command(&["--config", config.to_str().unwrap()])
            .args(["push", "/nonexistent", "/sdcard/dst"])
            .assert()
            .code(1)
            .stderr(predicate::str::contains("failed to parse config"));
    }
}

/// Flags that select the native backend over Wi-Fi at a port nothing listens on.
const UNREACHABLE_NATIVE: [&str; 6] = [
    "--adb-backend",
    "auto",
    "--adb-transport",
    "wifi",
    "--adb-address",
    "127.0.0.1:1",
];

#[test]
fn failed_native_backend_falls_back_to_external() {
    // REQ-ADB-2
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "alpha", BASE);

    fixture.push_src(&UNREACHABLE_NATIVE).success();

    assert!(fixture.device_path("sdcard/dst/a.txt").exists());
}

#[test]
fn failed_native_backend_is_fatal_without_fallback() {
    // REQ-ADB-2
    let fixture = Fixture::new();
    fixture.put_local("src/a.txt", "alpha", BASE);
    let mut flags = UNREACHABLE_NATIVE.to_vec();
    flags.push("--no-adb-fallback");

    fixture
        .push_src(&flags)
        .code(1)
        .stderr(predicate::str::contains("native adb backend failed"));

    assert!(!fixture.device_path("sdcard/dst/a.txt").exists());
}

/// A config file that makes the fake `adb` the external `adb`.
fn good_bin() -> String {
    format!("[adb]\nexternal-bin = \"{FAKE_ADB}\"\n")
}

/// A config file that names an `adb` that does not exist.
const BAD_BIN: &str = "[adb]\nexternal-bin = \"/nonexistent/adb\"\n";

#[test]
fn the_global_file_in_the_user_directory_is_read() {
    // REQ-CFG-2, level 2.
    let fixture = Fixture::new();
    fixture.put_user_config("adbsync_config.toml", &good_bin());

    fixture.push_with(fixture.bare_command()).success();

    assert!(fixture.device_path("sdcard/dst/a.txt").exists());
}

#[test]
fn the_local_file_beats_the_global_file() {
    // REQ-CFG-2: level 4 over level 2, in both directions of the mistake.
    let fixture = Fixture::new();
    fixture.put_user_config("adbsync_config.toml", BAD_BIN);
    fixture.put_local_config("adbsync_config_local.toml", &good_bin());
    fixture.push_with(fixture.bare_command()).success();

    let reversed = Fixture::new();
    reversed.put_user_config("adbsync_config.toml", &good_bin());
    reversed.put_local_config("adbsync_config_local.toml", BAD_BIN);
    reversed.push_with(reversed.bare_command()).code(1);
}

#[test]
fn the_environment_specific_file_needs_adbsync_env_and_sits_between_global_and_local() {
    // REQ-CFG-2: level 3: over the global file, under the local file, read only when
    // ADBSYNC_ENV names it.
    let fixture = Fixture::new();
    fixture.put_user_config("adbsync_config.toml", BAD_BIN);
    fixture.put_user_config("adbsync_config_dev.toml", &good_bin());
    fixture.push_with(fixture.bare_command()).code(1);

    let selected = Fixture::new();
    selected.put_user_config("adbsync_config.toml", BAD_BIN);
    selected.put_user_config("adbsync_config_dev.toml", &good_bin());
    let mut command = selected.bare_command();
    command.env("ADBSYNC_ENV", "dev");
    selected.push_with(command).success();

    let local_wins = Fixture::new();
    local_wins.put_user_config("adbsync_config_dev.toml", &good_bin());
    local_wins.put_local_config("adbsync_config_local.toml", BAD_BIN);
    let mut command = local_wins.bare_command();
    command.env("ADBSYNC_ENV", "dev");
    local_wins.push_with(command).code(1);
}

#[test]
fn adbsync_env_that_is_not_a_plain_name_is_refused_without_echoing_it() {
    // REQ-CFG-3
    let fixture = Fixture::new();
    let mut command = fixture.bare_command();
    command.env("ADBSYNC_ENV", "../secret");

    fixture
        .push_with(command)
        .code(1)
        .stderr(predicate::str::contains("ADBSYNC_ENV"))
        .stderr(predicate::str::contains("secret").not());
}

#[test]
fn environment_variables_beat_files_and_the_command_line_beats_them() {
    // REQ-CFG-2: level 5 over levels 2 to 4, and level 6 over level 5.
    let fixture = Fixture::new();
    fixture.put_user_config("adbsync_config.toml", BAD_BIN);
    fixture.put_local_config("adbsync_config_local.toml", BAD_BIN);
    let mut command = fixture.bare_command();
    command.env("ADBSYNC_ADB_EXTERNAL_BIN", FAKE_ADB);
    fixture.push_with(command).success();

    let overridden = Fixture::new();
    let mut command = overridden.bare_command();
    command
        .env("ADBSYNC_ADB_EXTERNAL_BIN", FAKE_ADB)
        .args(["--adb-bin", "/nonexistent/adb"]);
    overridden.push_with(command).code(1);
}

#[rstest]
#[case::backend("ADBSYNC_ADB_BACKEND")]
#[case::transport("ADBSYNC_ADB_TRANSPORT")]
#[case::usb_vendor("ADBSYNC_ADB_USB_VENDOR_ID")]
#[case::fallback("ADBSYNC_ADB_FALLBACK_EXTERNAL")]
fn an_invalid_environment_value_names_the_variable_and_hides_the_value(#[case] variable: &str) {
    let fixture = Fixture::new();
    let mut command = fixture.command(&[]);
    command.env(variable, "loud-secret");

    fixture
        .push_with(command)
        .code(1)
        .stderr(predicate::str::contains(variable))
        .stderr(predicate::str::contains("loud-secret").not());
}

#[test]
fn old_config_names_still_work_with_a_deprecation_warning() {
    // REQ-CFG-2, DEC-3: the old names are read as fallbacks for one release.
    let fixture = Fixture::new();
    fixture.put_local_config("adbsync.toml", &good_bin());

    fixture
        .push_with(fixture.bare_command())
        .success()
        .stderr(predicate::str::contains("deprecated"))
        .stderr(predicate::str::contains("adbsync_config_local.toml"));
    assert!(fixture.device_path("sdcard/dst/a.txt").exists());
}

#[test]
fn a_new_file_beats_an_old_file() {
    let fixture = Fixture::new();
    fixture.put_local_config("adbsync.toml", &good_bin());
    fixture.put_user_config("adbsync_config.toml", BAD_BIN);

    fixture.push_with(fixture.bare_command()).code(1);
}

#[test]
fn the_old_user_file_name_is_a_deprecated_fallback_too() {
    let fixture = Fixture::new();
    fixture.put_user_config("config.toml", &good_bin());

    fixture
        .push_with(fixture.bare_command())
        .success()
        .stderr(predicate::str::contains("deprecated"))
        .stderr(predicate::str::contains("adbsync_config.toml"));
}

#[test]
fn config_init_writes_a_default_file_that_the_program_accepts() {
    // REQ-CFG-3
    let fixture = Fixture::new();
    let written = fixture
        .config_home()
        .join("adb-sync-rs")
        .join("adbsync_config.toml");

    fixture
        .bare_command()
        .args(["config", "init"])
        .assert()
        .success();
    let contents = read(&written);
    assert!(contents.contains("[adb]"), "{contents}");

    // The generated file is valid: a run that reads it still works.
    fixture
        .push_with({
            let mut command = fixture.bare_command();
            command.args(["--adb-bin", FAKE_ADB]);
            command
        })
        .success();

    // A second run refuses to overwrite, and --force replaces the file.
    fs::write(&written, "# mine\n").unwrap();
    fixture
        .bare_command()
        .args(["config", "init"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("--force"));
    assert_eq!(read(&written), "# mine\n");
    fixture
        .bare_command()
        .args(["config", "init", "--force"])
        .assert()
        .success();
    assert!(read(&written).contains("[adb]"));
}

#[test]
fn config_init_can_print_or_write_to_a_chosen_path() {
    let fixture = Fixture::new();

    fixture
        .bare_command()
        .args(["config", "init", "--stdout"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[adb]"));
    assert!(!fixture.config_home().exists());

    let chosen = fixture.scratch.path().join("chosen.toml");
    fixture
        .bare_command()
        .args(["config", "init", "--path", chosen.to_str().unwrap()])
        .assert()
        .success();
    assert!(read(&chosen).contains("[adb]"));
}

#[rstest]
#[case::variable(Some("ADBSYNC_ADB_ENCODING"), None, &[])]
#[case::file(None, Some("[adb]\nencoding = \"loud-secret\"\n"), &[])]
#[case::flag(None, None, &["--adb-encoding", "loud-secret"])]
fn an_unknown_adb_encoding_is_rejected_at_startup_without_echoing_it(
    #[case] variable: Option<&str>,
    #[case] file: Option<&str>,
    #[case] flags: &[&str],
) {
    // REQ-CFG-3: no value in an error, whichever source it came from.
    let fixture = Fixture::new();
    if let Some(contents) = file {
        fixture.put_user_config("adbsync_config.toml", contents);
    }
    let mut command = fixture.command(flags);
    if let Some(name) = variable {
        command.env(name, "loud-secret");
    }

    let assert = fixture.push_with(command).code(1);
    assert.stderr(predicate::str::contains("loud-secret").not());
    assert!(!fixture.device_path("sdcard/dst/a.txt").exists());
}

#[test]
fn an_unknown_encoding_in_the_variable_names_the_variable() {
    let fixture = Fixture::new();
    let mut command = fixture.command(&[]);
    command.env("ADBSYNC_ADB_ENCODING", "loud-secret");

    fixture
        .push_with(command)
        .code(1)
        .stderr(predicate::str::contains("ADBSYNC_ADB_ENCODING"));
}

#[test]
fn a_known_encoding_label_is_accepted() {
    let fixture = Fixture::new();
    let mut command = fixture.command(&[]);
    command.env("ADBSYNC_ADB_ENCODING", "utf-8");

    fixture.push_with(command).success();
}

/// Restores a directory's permissions when dropped, so a failed assertion
/// cannot leave an undeletable directory behind.
struct Unreadable(PathBuf);

impl Unreadable {
    fn new(path: PathBuf) -> Self {
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        Self(path)
    }
}

impl Drop for Unreadable {
    fn drop(&mut self) {
        fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[test]
fn a_config_file_that_cannot_be_reached_is_an_error_not_a_skip() {
    // ENGINEERING.md 3.3: only a missing file is skipped.
    let fixture = Fixture::new();
    fixture.put_user_config("adbsync_config.toml", &good_bin());
    let _guard = Unreadable::new(fixture.config_home().join("adb-sync-rs"));

    fixture
        .push_with(fixture.bare_command())
        .code(1)
        .stderr(predicate::str::contains("failed to read config"));
}

/// The `(name, version)` pairs of the libraries in a `CycloneDX` document, from
/// the `purl` of each component, without the program itself.
fn sbom_libraries(document: &str) -> std::collections::BTreeSet<(String, String)> {
    let purl = regex::Regex::new(r#""purl":\s*"pkg:cargo/([^@"]+)@([^"?#]+)"#).unwrap();
    purl.captures_iter(document)
        .map(|found| (found[1].to_owned(), found[2].replace("%2B", "+")))
        .filter(|(name, _version)| name != "better-adb-sync-rs")
        .collect()
}

fn libs_of(text: &str) -> std::collections::BTreeSet<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some((words.next()?.to_owned(), words.next()?.to_owned()))
        })
        .collect()
}

#[test]
fn libs_version_prints_what_make_libs_version_prints() {
    // REQ-SELF-1: the binary and `scripts/libs-version.sh` agree, byte for byte.
    let fixture = Fixture::new();
    let script = std::process::Command::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/scripts/libs-version.sh"
    ))
    .arg("--locked")
    .output()
    .unwrap();
    assert!(script.status.success(), "{script:?}");

    let output = fixture
        .bare_command()
        .arg("--libs-version")
        .output()
        .unwrap();

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&script.stdout)
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn sbom_is_a_cyclonedx_document_that_lists_every_library() {
    // REQ-SELF-1: whichever generator the build used, the document is
    // CycloneDX 1.5 and lists every library `--libs-version` lists. The minimal
    // SBOM lists exactly those; `cargo-cyclonedx` also lists optional
    // dependencies in `Cargo.lock` that this build does not compile, so its
    // list can be longer.
    let fixture = Fixture::new();
    let libs = fixture
        .bare_command()
        .arg("--libs-version")
        .output()
        .unwrap();
    let sbom = fixture.bare_command().arg("--sbom").output().unwrap();

    assert!(sbom.status.success(), "{sbom:?}");
    let document = String::from_utf8_lossy(&sbom.stdout);
    assert!(
        document.contains("\"bomFormat\": \"CycloneDX\""),
        "{document:.200}"
    );
    assert!(document.contains("\"specVersion\": \"1.5\""));
    let listed = sbom_libraries(&document);
    let expected = libs_of(&String::from_utf8_lossy(&libs.stdout));
    assert!(!expected.is_empty());
    if document.contains("adbsync:sbom-source") {
        assert_eq!(
            listed, expected,
            "the minimal SBOM lists exactly the libraries"
        );
    } else {
        let missing: Vec<_> = expected.difference(&listed).collect();
        assert!(missing.is_empty(), "the SBOM lacks {missing:?}");
    }
}

#[rstest]
#[case::libs_version("--libs-version")]
#[case::sbom("--sbom")]
fn self_reporting_needs_no_config_device_or_adb(#[case] flag: &str) {
    // A broken config file, a bad variable, and no adb do not matter.
    let fixture = Fixture::new();
    fixture.put_user_config("adbsync_config.toml", "[adb]\nno-such-key = 1\n");

    fixture
        .bare_command()
        .env("ADBSYNC_ADB_BACKEND", "loud-secret")
        .arg(flag)
        .assert()
        .success()
        .stdout(predicate::str::is_empty().not());
}

#[rstest]
#[case::with_a_command(&["--sbom", "push", "a", "b"])]
#[case::both(&["--sbom", "--libs-version"])]
fn self_reporting_flags_stand_alone(#[case] arguments: &[&str]) {
    cargo_bin_cmd!("adbsync").args(arguments).assert().code(2);
}

#[rstest]
#[case::libs_version("--libs-version")]
#[case::sbom("--sbom")]
fn a_closed_pipe_ends_quietly_instead_of_panicking(#[case] flag: &str) {
    // `adbsync --sbom | head -c 1` must not print a panic message.
    use std::process::Stdio;
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_adbsync"))
        .arg(flag)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(output.status.success(), "{:?}", output.status);
}
