//! The sync reports its steps to an observer (`ENGINEERING.md` 3.7, REQ-PROG-1).
//! Runs the library against `tests/fixtures/fake-adb`, which stands in for a
//! device by mapping device paths into a temporary directory.

#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "test helpers may panic on setup failures"
)]

use better_adb_sync_rs::cli::{Action, Cli};
use better_adb_sync_rs::progress::{SyncEvent, SyncObserver};
use better_adb_sync_rs::sync::run_with_observer;
use clap::Parser;
use std::fs;
use std::sync::Mutex;
use tempfile::TempDir;

const FAKE_ADB: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake-adb");

#[derive(Default)]
struct Recorder(Mutex<Vec<SyncEvent>>);

impl SyncObserver for Recorder {
    fn event(&self, event: &SyncEvent) {
        self.0.lock().unwrap().push(event.clone());
    }
}

impl Recorder {
    fn events(&self) -> Vec<SyncEvent> {
        self.0.lock().unwrap().clone()
    }
}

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

    /// Runs `adbsync <flags> push <local>/ /sdcard/dst` and returns the events
    /// and whether it succeeded.
    fn push(&self, flags: &[&str]) -> (Vec<SyncEvent>, bool) {
        self.push_in(flags, &[])
    }

    /// As [`Self::push`], with `extra_env` set in the environment first, to
    /// show that inherited settings cannot redirect the sync to a real device.
    fn push_in(&self, flags: &[&str], extra_env: &[(&str, &str)]) -> (Vec<SyncEvent>, bool) {
        let empty_config = self.scratch.path().join("empty.toml");
        fs::write(&empty_config, "").unwrap();
        let source = format!("{}/", self.local.path().display());
        let config_path = empty_config.to_string_lossy().into_owned();
        let mut arguments = vec![
            "adbsync",
            "--config",
            &config_path,
            "--adb-backend",
            "external",
            "--adb-bin",
            FAKE_ADB,
        ];
        arguments.extend_from_slice(flags);
        arguments.extend(["push", &source, "/sdcard/dst"]);

        let recorder = Recorder::default();
        let result = isolated_env(self.device.path(), self.scratch.path(), extra_env, || {
            let Action::Sync(config) = Cli::try_parse_from(arguments)
                .unwrap()
                .into_action()
                .unwrap()
            else {
                panic!("expected a sync");
            };
            run_with_observer(&config, &recorder)
        });
        (recorder.events(), result.is_ok())
    }
}

/// Runs `body` in a clean environment: no `ADB*` variables, a scratch `HOME`
/// and `XDG_CONFIG_HOME`, and `FAKE_ADB_ROOT` pointing at the fake device, plus
/// `extra_env`. Serialized against the other tests here, because the
/// environment belongs to the whole process.
fn isolated_env<T>(
    device: &std::path::Path,
    scratch: &std::path::Path,
    extra_env: &[(&str, &str)],
    body: impl FnOnce() -> T,
) -> T {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // SAFETY: every test in this file holds `LOCK` while it reads or writes the
    // environment, and no other thread in this process touches it.
    unsafe {
        for name in better_adb_sync_rs::config_env::ADB_VARIABLES {
            std::env::remove_var(name);
        }
        for name in ["ADB", "ADBSYNC_ENV", "ADBSYNC_LOG", "NO_COLOR"] {
            std::env::remove_var(name);
        }
        std::env::set_var("HOME", scratch);
        std::env::set_var("XDG_CONFIG_HOME", scratch.join("xdg"));
        std::env::set_var("FAKE_ADB_ROOT", device);
        for (name, value) in extra_env {
            std::env::set_var(name, value);
        }
    }
    body()
}

fn put(root: &std::path::Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

#[test]
fn a_push_reports_the_plan_then_each_file_in_order() {
    let fixture = Fixture::new();
    put(fixture.local.path(), "a.txt", "alpha");
    put(fixture.local.path(), "sub/b.txt", "beta");

    let (events, ok) = fixture.push(&[]);

    assert!(ok, "{events:?}");
    assert_eq!(
        events,
        [
            SyncEvent::Planned {
                copy_files: 2,
                removals: 0,
                dry_run: false
            },
            SyncEvent::CopyStarted {
                path: "./a.txt".into()
            },
            SyncEvent::CopyFinished {
                path: "./a.txt".into()
            },
            SyncEvent::CopyStarted {
                path: "./sub/b.txt".into()
            },
            SyncEvent::CopyFinished {
                path: "./sub/b.txt".into()
            },
        ]
    );
    assert!(fixture.device.path().join("sdcard/dst/sub/b.txt").exists());
}

#[test]
fn a_dry_run_reports_the_steps_but_changes_nothing() {
    let fixture = Fixture::new();
    put(fixture.local.path(), "a.txt", "alpha");

    let (events, ok) = fixture.push(&["--dry-run"]);

    assert!(ok);
    assert_eq!(
        events.first(),
        Some(&SyncEvent::Planned {
            copy_files: 1,
            removals: 0,
            dry_run: true
        })
    );
    assert!(events.contains(&SyncEvent::CopyFinished {
        path: "./a.txt".into()
    }));
    assert!(!fixture.device.path().join("sdcard/dst/a.txt").exists());
}

#[test]
fn deletions_are_reported_with_the_destination_path() {
    let fixture = Fixture::new();
    put(fixture.local.path(), "keep.txt", "keep");
    put(fixture.device.path(), "sdcard/dst/stale.txt", "old");

    let (events, ok) = fixture.push(&["--del"]);

    assert!(ok, "{events:?}");
    assert!(matches!(
        events.first(),
        Some(SyncEvent::Planned { removals: 1, .. })
    ));
    let stale = "/sdcard/dst/stale.txt".to_owned();
    assert!(events.contains(&SyncEvent::RemoveStarted {
        path: stale.clone()
    }));
    assert!(events.contains(&SyncEvent::RemoveFinished { path: stale }));
}

#[test]
fn a_failing_copy_is_reported_and_stops_the_sync() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new();
    put(fixture.local.path(), "a.txt", "alpha");
    put(fixture.local.path(), "b.txt", "beta");
    put(fixture.local.path(), "c.txt", "gamma");
    // The fake `adb` cannot read this file, so its push fails.
    let unreadable = fixture.local.path().join("b.txt");
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).unwrap();

    let (events, ok) = fixture.push(&[]);

    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(!ok, "{events:?}");
    assert!(events.contains(&SyncEvent::CopyFinished {
        path: "./a.txt".into()
    }));
    assert!(events.contains(&SyncEvent::CopyStarted {
        path: "./b.txt".into()
    }));
    assert!(matches!(
        events.last(),
        Some(SyncEvent::Failed { path, .. }) if path == "./b.txt"
    ));
    assert!(
        !events.contains(&SyncEvent::CopyStarted {
            path: "./c.txt".into()
        }),
        "stops at the first failure: {events:?}"
    );
}

#[test]
fn inherited_settings_cannot_send_the_sync_to_a_real_device() {
    // A native backend over Wi-Fi with no fallback would reach a real device
    // (or fail); the tests pin the external backend and the fake `adb`.
    let fixture = Fixture::new();
    put(fixture.local.path(), "a.txt", "alpha");

    let (events, ok) = fixture.push_in(
        &["--del"],
        &[
            ("ADBSYNC_ADB_BACKEND", "native"),
            ("ADBSYNC_ADB_TRANSPORT", "wifi"),
            ("ADBSYNC_ADB_ADDRESS", "192.0.2.1:5555"),
            ("ADBSYNC_ADB_FALLBACK_EXTERNAL", "false"),
        ],
    );

    assert!(ok, "{events:?}");
    assert!(fixture.device.path().join("sdcard/dst/a.txt").exists());
}
