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
}

impl Fixture {
    fn new() -> Self {
        Self {
            device: TempDir::new().unwrap(),
            local: TempDir::new().unwrap(),
        }
    }

    /// Runs `adbsync <flags> push <local>/ /sdcard/dst` and returns the events
    /// and the result.
    fn push(&self, flags: &[&str]) -> (Vec<SyncEvent>, bool) {
        let source = format!("{}/", self.local.path().display());
        let mut arguments = vec!["adbsync", "--adb-bin", FAKE_ADB];
        arguments.extend_from_slice(flags);
        arguments.extend(["push", &source, "/sdcard/dst"]);
        let Action::Sync(config) = Cli::try_parse_from(arguments)
            .unwrap()
            .into_action()
            .unwrap()
        else {
            panic!("expected a sync");
        };
        let recorder = Recorder::default();
        let result = temp_env_run(self.device.path(), || run_with_observer(&config, &recorder));
        (recorder.events(), result.is_ok())
    }
}

/// Runs `body` with `FAKE_ADB_ROOT` set, serialized against other tests here.
fn temp_env_run<T>(root: &std::path::Path, body: impl FnOnce() -> T) -> T {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // SAFETY: every test in this file holds `LOCK` while it reads or writes the
    // environment, and no other thread in this process touches it.
    unsafe { std::env::set_var("FAKE_ADB_ROOT", root) };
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
