//! Progress events of a sync, for a front end that shows them (the planned
//! terminal UI). The sync reports each step; what to do with it is up to the
//! observer. `ENGINEERING.md` 3.7.

use crate::tree::TreeNode;

/// One step of a sync, with the path as the log shows it: relative to the sync
/// root for copies, and the full destination path for removals.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SyncEvent {
    /// The plan is known and no step has started. `dry_run` is true when the
    /// steps will be reported but nothing will change.
    Planned {
        copy_files: usize,
        removals: usize,
        dry_run: bool,
    },
    RemoveStarted {
        path: String,
    },
    RemoveFinished {
        path: String,
    },
    CopyStarted {
        path: String,
    },
    CopyFinished {
        path: String,
    },
    /// A step failed; the sync stops and returns the error.
    Failed {
        path: String,
        message: String,
    },
}

/// Receives [`SyncEvent`]s. `Sync` so a worker thread can hold one while
/// another thread draws.
pub trait SyncObserver: Sync {
    fn event(&self, event: &SyncEvent);
}

/// Ignores every event. What [`crate::sync::run`] uses.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoObserver;

impl SyncObserver for NoObserver {
    fn event(&self, _event: &SyncEvent) {}
}

/// The number of files in a tree (directories are not counted).
#[must_use]
pub fn count_files(tree: &TreeNode) -> usize {
    match tree {
        TreeNode::File(_) => 1,
        TreeNode::Directory { children, .. } => children.values().map(count_files).sum(),
    }
}
