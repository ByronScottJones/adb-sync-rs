use crate::adb::build_adb_backend;
use crate::cli::{Config, Direction};
use crate::error::{Error, Result};
use crate::fs::android::AndroidFileSystem;
use crate::fs::local::LocalFileSystem;
use crate::fs::{FileKind, FileSystem};
use crate::tree::{Metadata, TreeNode, log_tree};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Diff {
    pub delete: Option<TreeNode>,
    pub copy: Option<TreeNode>,
    pub excluded_source: Option<TreeNode>,
    pub unaccounted_destination: Option<TreeNode>,
    pub excluded_destination: Option<TreeNode>,
}

/// Runs the sync described by `config`.
///
/// # Errors
///
/// Returns an error when the device cannot be reached, a tree cannot be read,
/// a type overwrite is refused, or a delete or copy step fails.
pub fn run(config: &Config) -> Result<()> {
    let adb = build_adb_backend(&config.adb)?;
    adb.test_connection()?;

    let local_fs = LocalFileSystem::new(Arc::clone(&adb), config.skip_permission_denied);
    let android_fs = AndroidFileSystem::new(Arc::clone(&adb), config.skip_permission_denied);

    let (path_source, fs_source, path_destination, fs_destination): (
        &str,
        &dyn FileSystem,
        &str,
        &dyn FileSystem,
    ) = match &config.direction {
        Direction::Push { local, android } => (local, &local_fs, android, &android_fs),
        Direction::Pull { android, local } => (android, &android_fs, local, &local_fs),
    };

    let (path_source, path_destination) =
        fix_destination_path(path_source, fs_source, path_destination, fs_destination)?;
    let path_source = fs_source.normpath(&path_source);
    let path_destination = fs_destination.normpath(&path_destination);

    let source_tree = fs_source
        .get_tree(&path_source, config.copy_links)?
        .ok_or_else(|| Error::Message(format!("source {path_source} has no syncable content")))?;
    let destination_tree = match fs_destination.get_tree(&path_destination, config.copy_links) {
        Ok(tree) => tree,
        Err(Error::Fs { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => None,
        Err(Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };

    tracing::info!("Source tree:");
    log_tree(&path_source, &source_tree, true);
    tracing::info!("Destination tree:");
    if let Some(destination_tree) = &destination_tree {
        log_tree(&path_destination, destination_tree, true);
    }

    let exclude_patterns = build_exclude_patterns(
        &source_tree,
        &path_destination,
        fs_destination,
        &config.exclude,
    );
    tracing::debug!("Exclude patterns: {:?}", exclude_patterns);
    let diff = diff_trees(
        Some(&source_tree),
        destination_tree.as_ref(),
        &path_source,
        &path_destination,
        &exclude_patterns,
        fs_source,
        fs_destination,
        !config.dry_run && !config.force,
    )?;
    log_diff(&diff, &path_source, &path_destination);

    tracing::info!("SYNCING");
    let endpoints = Endpoints {
        fs_source,
        fs_destination,
        path_source: &path_source,
        path_destination: &path_destination,
    };
    apply_diff(config, &endpoints, &diff)
}

/// Both sides of a sync, with the path being processed on each.
#[derive(Clone, Copy)]
struct Endpoints<'a> {
    fs_source: &'a dyn FileSystem,
    fs_destination: &'a dyn FileSystem,
    path_source: &'a str,
    path_destination: &'a str,
}

fn log_diff(diff: &Diff, path_source: &str, path_destination: &str) {
    log_optional("Delete tree", path_destination, diff.delete.as_ref());
    log_optional(
        "Copy tree",
        &format!("{path_source} --> {path_destination}"),
        diff.copy.as_ref(),
    );
    log_optional(
        "Source excluded tree",
        path_source,
        diff.excluded_source.as_ref(),
    );
    log_optional(
        "Destination unaccounted tree",
        path_destination,
        diff.unaccounted_destination.as_ref(),
    );
    log_optional(
        "Destination excluded tree",
        path_destination,
        diff.excluded_destination.as_ref(),
    );
}

fn apply_diff(config: &Config, endpoints: &Endpoints<'_>, diff: &Diff) -> Result<()> {
    let Endpoints {
        fs_source,
        fs_destination,
        path_source,
        path_destination,
    } = *endpoints;

    if let Some(tree) = &diff.delete {
        remove_tree(fs_destination, path_destination, tree, config.dry_run)?;
    }

    if config.delete_excluded
        && let Some(tree) = &diff.excluded_destination
    {
        remove_tree_contents(fs_destination, path_destination, tree, config.dry_run)?;
    }

    if config.delete {
        let unaccounted = if config.delete_excluded {
            diff.unaccounted_destination.clone()
        } else {
            remove_excluded_folders_from_unaccounted_tree(
                diff.unaccounted_destination.as_ref(),
                diff.excluded_destination.as_ref(),
            )
        };
        if let Some(tree) = &unaccounted {
            remove_tree_contents(fs_destination, path_destination, tree, config.dry_run)?;
        }
    }

    if let Some(tree) = &diff.copy {
        let relative = if matches!(tree, TreeNode::File(_)) {
            fs_destination.split(path_source).1
        } else {
            ".".to_owned()
        };
        copy_tree(
            config,
            &Endpoints {
                fs_source,
                fs_destination,
                path_source,
                path_destination,
            },
            &relative,
            tree,
        )?;
    }

    Ok(())
}

/// Computes what to delete and copy to make `destination` match `source`.
///
/// `refuse_type_overwrite` makes a file-versus-directory conflict an error
/// instead of a delete and copy.
///
/// # Errors
///
/// Returns [`Error::RefuseOverwrite`] when `refuse_type_overwrite` is set and a
/// file would replace a directory or the reverse.
#[allow(
    clippy::too_many_arguments,
    reason = "public planner entry point kept stable; arguments are bundled internally"
)]
pub fn diff_trees(
    source: Option<&TreeNode>,
    destination: Option<&TreeNode>,
    path_source: &str,
    path_destination: &str,
    exclude_patterns: &[String],
    fs_source: &dyn FileSystem,
    fs_destination: &dyn FileSystem,
    refuse_type_overwrite: bool,
) -> Result<Diff> {
    DiffContext {
        exclude_patterns,
        fs_source,
        fs_destination,
        refuse_type_overwrite,
    }
    .diff(source, destination, path_source, path_destination)
}

/// The settings shared by every step of a tree diff.
struct DiffContext<'a> {
    exclude_patterns: &'a [String],
    fs_source: &'a dyn FileSystem,
    fs_destination: &'a dyn FileSystem,
    refuse_type_overwrite: bool,
}

/// The five result trees of one directory level, collected from its children.
#[derive(Default)]
struct ChildDiffs {
    delete: BTreeMap<String, TreeNode>,
    copy: BTreeMap<String, TreeNode>,
    excluded_source: BTreeMap<String, TreeNode>,
    unaccounted_destination: BTreeMap<String, TreeNode>,
    excluded_destination: BTreeMap<String, TreeNode>,
}

impl ChildDiffs {
    fn add(&mut self, name: &str, diff: Diff) {
        insert_if_some(&mut self.delete, name, diff.delete);
        insert_if_some(&mut self.copy, name, diff.copy);
        insert_if_some(&mut self.excluded_source, name, diff.excluded_source);
        insert_if_some(
            &mut self.unaccounted_destination,
            name,
            diff.unaccounted_destination,
        );
        insert_if_some(
            &mut self.excluded_destination,
            name,
            diff.excluded_destination,
        );
    }

    fn into_diff(self, metadata: Metadata) -> Diff {
        Diff {
            delete: dir_if_not_empty(metadata, self.delete),
            copy: dir_if_not_empty(metadata, self.copy),
            excluded_source: dir_if_not_empty(metadata, self.excluded_source),
            unaccounted_destination: dir_if_not_empty(metadata, self.unaccounted_destination),
            excluded_destination: dir_if_not_empty(metadata, self.excluded_destination),
        }
    }
}

impl DiffContext<'_> {
    fn is_excluded(&self, path_destination: &str) -> bool {
        self.exclude_patterns.iter().any(|pattern| {
            let matches = fnmatch(pattern, path_destination);
            tracing::debug!(
                "Exclude check pattern={:?} path={:?} matches={}",
                pattern,
                path_destination,
                matches
            );
            matches
        })
    }

    fn child(
        &self,
        name: &str,
        source: Option<&TreeNode>,
        destination: Option<&TreeNode>,
        path_source: &str,
        path_destination: &str,
    ) -> Result<Diff> {
        self.diff(
            source,
            destination,
            &self.fs_source.join(path_source, name),
            &self.fs_destination.join(path_destination, name),
        )
    }

    fn diff(
        &self,
        source: Option<&TreeNode>,
        destination: Option<&TreeNode>,
        path_source: &str,
        path_destination: &str,
    ) -> Result<Diff> {
        if self.is_excluded(path_destination) {
            return Ok(Diff {
                excluded_source: source.cloned(),
                excluded_destination: destination.cloned(),
                unaccounted_destination: if source.is_none() {
                    destination.cloned()
                } else {
                    None
                },
                ..Diff::default()
            });
        }

        match (source, destination) {
            (None, None) => Ok(Diff::default()),
            (None, Some(TreeNode::File(metadata))) => Ok(Diff {
                unaccounted_destination: Some(TreeNode::File(*metadata)),
                ..Diff::default()
            }),
            (None, Some(TreeNode::Directory { metadata, children })) => {
                let mut diffs = ChildDiffs::default();
                for (name, child) in children {
                    let child_diff =
                        self.child(name, None, Some(child), path_source, path_destination)?;
                    diffs.add(name, child_diff);
                }
                Ok(Diff {
                    unaccounted_destination: Some(TreeNode::Directory {
                        metadata: *metadata,
                        children: diffs.unaccounted_destination,
                    }),
                    excluded_destination: dir_if_not_empty(*metadata, diffs.excluded_destination),
                    ..Diff::default()
                })
            }
            (Some(TreeNode::File(metadata)), None) => Ok(Diff {
                copy: Some(TreeNode::File(*metadata)),
                ..Diff::default()
            }),
            (Some(TreeNode::Directory { metadata, children }), None) => {
                let mut diffs = ChildDiffs::default();
                for (name, child) in children {
                    let child_diff =
                        self.child(name, Some(child), None, path_source, path_destination)?;
                    diffs.add(name, child_diff);
                }
                Ok(Diff {
                    copy: Some(TreeNode::Directory {
                        metadata: *metadata,
                        children: diffs.copy,
                    }),
                    excluded_source: dir_if_not_empty(*metadata, diffs.excluded_source),
                    ..Diff::default()
                })
            }
            (Some(TreeNode::File(source_meta)), Some(TreeNode::File(destination_meta))) => {
                if source_meta.mtime > destination_meta.mtime {
                    Ok(Diff {
                        delete: destination.cloned(),
                        copy: source.cloned(),
                        ..Diff::default()
                    })
                } else {
                    Ok(Diff::default())
                }
            }
            (Some(source @ TreeNode::File(_)), Some(destination @ TreeNode::Directory { .. })) => {
                self.type_conflict(source, destination, path_source, path_destination, true)
            }
            (Some(source @ TreeNode::Directory { .. }), Some(destination @ TreeNode::File(_))) => {
                self.type_conflict(source, destination, path_source, path_destination, false)
            }
            (
                Some(TreeNode::Directory {
                    metadata,
                    children: source_children,
                }),
                Some(TreeNode::Directory {
                    children: destination_children,
                    ..
                }),
            ) => self.diff_directories(
                *metadata,
                source_children,
                destination_children,
                path_source,
                path_destination,
            ),
        }
    }

    /// Merges the children of two directories that exist on both sides.
    fn diff_directories(
        &self,
        metadata: Metadata,
        source_children: &BTreeMap<String, TreeNode>,
        destination_children: &BTreeMap<String, TreeNode>,
        path_source: &str,
        path_destination: &str,
    ) -> Result<Diff> {
        let mut diffs = ChildDiffs::default();
        for (name, source_child) in source_children {
            let child_diff = self.child(
                name,
                Some(source_child),
                destination_children.get(name),
                path_source,
                path_destination,
            )?;
            diffs.add(name, child_diff);
        }
        for (name, destination_child) in destination_children {
            if source_children.contains_key(name) {
                continue;
            }
            let child_diff = self.child(
                name,
                None,
                Some(destination_child),
                path_source,
                path_destination,
            )?;
            // A destination-only child has no source, so only its delete,
            // unaccounted, and excluded trees can be non-empty.
            diffs.add(name, child_diff);
        }
        Ok(diffs.into_diff(metadata))
    }

    /// Handles a file on one side and a directory on the other.
    fn type_conflict(
        &self,
        source: &TreeNode,
        destination: &TreeNode,
        path_source: &str,
        path_destination: &str,
        source_is_file: bool,
    ) -> Result<Diff> {
        if self.refuse_type_overwrite {
            let (source_kind, destination_kind) = if source_is_file {
                ("file", "directory")
            } else {
                ("directory", "file")
            };
            return Err(Error::RefuseOverwrite {
                source_kind,
                source_path: path_source.to_owned(),
                destination_kind,
                destination: path_destination.to_owned(),
            });
        }
        Ok(Diff {
            delete: Some(destination.clone()),
            copy: Some(source.clone()),
            // A directory replaced by a file leaves its old contents unaccounted for.
            unaccounted_destination: source_is_file.then(|| destination.clone()),
            ..Diff::default()
        })
    }
}

fn fix_destination_path(
    source: &str,
    fs_source: &dyn FileSystem,
    destination: &str,
    fs_destination: &dyn FileSystem,
) -> Result<(String, String)> {
    let destination_stat = match fs_destination.lstat(destination) {
        Ok(stat) => stat,
        Err(Error::Fs {
            source: io_source, ..
        }) if io_source.kind() == std::io::ErrorKind::NotFound => {
            return Ok((source.to_owned(), destination.to_owned()));
        }
        Err(Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok((source.to_owned(), destination.to_owned()));
        }
        Err(error) => return Err(error),
    };

    if destination_stat.kind == FileKind::Symlink {
        return Err(Error::DestinationSymlink(destination.to_owned()));
    }
    if destination_stat.kind != FileKind::Directory {
        return Ok((source.to_owned(), destination.to_owned()));
    }

    let source_stat = fs_source.lstat(source)?;
    let source_has_trailing_slash = source.ends_with('/') || source.ends_with('\\');
    if source_stat.kind == FileKind::Regular
        || (source_stat.kind == FileKind::Directory && !source_has_trailing_slash)
    {
        let basename = fs_source.split(source).1;
        return Ok((
            source.to_owned(),
            fs_destination.join(destination, &basename),
        ));
    }
    Ok((source.to_owned(), destination.to_owned()))
}

fn remove_tree(fs: &dyn FileSystem, path: &str, tree: &TreeNode, dry_run: bool) -> Result<()> {
    tracing::info!("Removing {path}");
    if dry_run {
        return Ok(());
    }
    match tree {
        TreeNode::File(_) => fs.unlink(path),
        TreeNode::Directory { .. } => fs.remove_dir_all(path),
    }
}

fn remove_tree_contents(
    fs: &dyn FileSystem,
    path: &str,
    tree: &TreeNode,
    dry_run: bool,
) -> Result<()> {
    match tree {
        TreeNode::File(_) => remove_tree(fs, path, tree, dry_run),
        TreeNode::Directory { children, .. } => {
            for (name, child) in children {
                remove_tree(fs, &fs.join(path, name), child, dry_run)?;
            }
            Ok(())
        }
    }
}

fn copy_tree(
    config: &Config,
    endpoints: &Endpoints<'_>,
    relative_path: &str,
    tree: &TreeNode,
) -> Result<()> {
    let Endpoints {
        fs_source,
        fs_destination,
        path_source,
        path_destination,
    } = *endpoints;
    match tree {
        TreeNode::File(metadata) => {
            tracing::info!("{relative_path}");
            if !config.dry_run {
                fs_destination.push_file_here(
                    path_source,
                    path_destination,
                    config.show_progress,
                )?;
                fs_destination.set_times(path_destination, *metadata)?;
            }
        }
        TreeNode::Directory { metadata, children } => {
            tracing::info!("{}{}", relative_path, fs_destination.sep());
            if !config.dry_run {
                fs_destination.make_dirs(path_destination)?;
                fs_destination.set_times(path_destination, *metadata)?;
            }
            for (name, child) in children {
                copy_tree(
                    config,
                    &Endpoints {
                        path_source: &fs_source.join(path_source, name),
                        path_destination: &fs_destination.join(path_destination, name),
                        ..*endpoints
                    },
                    &fs_source.join(relative_path, name),
                    child,
                )?;
            }
        }
    }
    Ok(())
}

fn remove_excluded_folders_from_unaccounted_tree(
    unaccounted: Option<&TreeNode>,
    excluded: Option<&TreeNode>,
) -> Option<TreeNode> {
    match (unaccounted, excluded) {
        (Some(node), None) => Some(node.clone()),
        (
            Some(TreeNode::Directory { metadata, children }),
            Some(TreeNode::Directory {
                children: excluded_children,
                ..
            }),
        ) => {
            let children = children
                .iter()
                .filter_map(|(name, child)| {
                    remove_excluded_folders_from_unaccounted_tree(
                        Some(child),
                        excluded_children.get(name),
                    )
                    .map(|node| (name.clone(), node))
                })
                .collect();
            dir_if_not_empty(*metadata, children)
        }
        (None, _) | (Some(_), Some(_)) => None,
    }
}

fn build_exclude_patterns(
    source_tree: &TreeNode,
    destination: &str,
    fs_destination: &dyn FileSystem,
    excludes: &[String],
) -> Vec<String> {
    excludes
        .iter()
        .map(|exclude| {
            if matches!(source_tree, TreeNode::Directory { .. }) {
                fs_destination.normpath(&fs_destination.join(destination, exclude))
            } else {
                fs_destination.normpath(&format!("{destination}{exclude}"))
            }
        })
        .collect()
}

fn fnmatch(pattern: &str, candidate: &str) -> bool {
    fn inner(pattern: &[char], candidate: &[char]) -> bool {
        match pattern {
            [] => candidate.is_empty(),
            ['*', rest @ ..] => {
                inner(rest, candidate) || (!candidate.is_empty() && inner(pattern, &candidate[1..]))
            }
            ['?', rest @ ..] => !candidate.is_empty() && inner(rest, &candidate[1..]),
            ['[', rest @ ..] => {
                let Some(end) = rest.iter().position(|value| *value == ']') else {
                    return !candidate.is_empty()
                        && candidate[0] == '['
                        && inner(rest, &candidate[1..]);
                };
                if candidate.is_empty() {
                    return false;
                }
                let class = &rest[..end];
                let negate = class.first() == Some(&'!');
                let class = if negate { &class[1..] } else { class };
                let matched = class.contains(&candidate[0]);
                matched != negate && inner(&rest[end + 1..], &candidate[1..])
            }
            [head, rest @ ..] => {
                !candidate.is_empty() && *head == candidate[0] && inner(rest, &candidate[1..])
            }
        }
    }
    inner(
        &pattern.chars().collect::<Vec<_>>(),
        &candidate.chars().collect::<Vec<_>>(),
    )
}

fn insert_if_some(map: &mut BTreeMap<String, TreeNode>, name: &str, value: Option<TreeNode>) {
    if let Some(value) = value {
        map.insert(name.to_owned(), value);
    }
}

fn dir_if_not_empty(metadata: Metadata, children: BTreeMap<String, TreeNode>) -> Option<TreeNode> {
    if children.is_empty() {
        None
    } else {
        Some(TreeNode::Directory { metadata, children })
    }
}

fn log_optional(title: &str, root: &str, tree: Option<&TreeNode>) {
    tracing::info!("{title}:");
    if let Some(tree) = tree {
        log_tree(root, tree, false);
    } else {
        tracing::info!("empty");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::{FileStat, FileSystem};
    use crate::tree::Metadata;
    use std::cell::RefCell;

    #[derive(Default)]
    struct FakeFs {
        stats: BTreeMap<String, FileStat>,
        skipped: RefCell<Vec<String>>,
    }

    impl FileSystem for FakeFs {
        fn side(&self) -> &'static str {
            "fake"
        }
        fn sep(&self) -> &'static str {
            "/"
        }
        fn unlink(&self, _path: &str) -> Result<()> {
            Ok(())
        }
        fn remove_dir_all(&self, _path: &str) -> Result<()> {
            Ok(())
        }
        fn make_dirs(&self, _path: &str) -> Result<()> {
            Ok(())
        }
        fn realpath(&self, path: &str) -> Result<String> {
            Ok(path.to_owned())
        }
        fn lstat(&self, path: &str) -> Result<FileStat> {
            self.stats
                .get(path)
                .copied()
                .ok_or_else(|| Error::Message(format!("missing fake stat {path}")))
        }
        fn lstat_in_dir(&self, _path: &str) -> Result<Vec<(String, FileStat)>> {
            Ok(Vec::new())
        }
        fn set_times(&self, _path: &str, _metadata: Metadata) -> Result<()> {
            Ok(())
        }
        fn join(&self, base: &str, leaf: &str) -> String {
            if base.ends_with('/') {
                format!("{base}{leaf}")
            } else {
                format!("{base}/{leaf}")
            }
        }
        fn split(&self, path: &str) -> (String, String) {
            path.rsplit_once('/')
                .map(|(a, b)| (a.to_owned(), b.to_owned()))
                .unwrap_or_default()
        }
        fn normpath(&self, path: &str) -> String {
            path.to_owned()
        }
        fn push_file_here(
            &self,
            _source: &str,
            _destination: &str,
            _show_progress: bool,
        ) -> Result<()> {
            Ok(())
        }
        fn skip_permission_denied(&self) -> bool {
            false
        }
        fn record_permission_denied(&self, path: &str) {
            self.skipped.borrow_mut().push(path.to_owned());
        }
        fn permission_denied_skipped(&self) -> Vec<String> {
            self.skipped.borrow().clone()
        }
    }

    fn file(mtime: i64) -> TreeNode {
        TreeNode::File(Metadata::rounded_to_minute(mtime, mtime))
    }

    fn dir(children: impl IntoIterator<Item = (&'static str, TreeNode)>) -> TreeNode {
        TreeNode::Directory {
            metadata: Metadata::rounded_to_minute(0, 0),
            children: children
                .into_iter()
                .map(|(k, v)| (k.to_owned(), v))
                .collect(),
        }
    }

    #[test]
    fn copies_newer_source_file() {
        let fs = FakeFs::default();
        let diff = diff_trees(
            Some(&file(120)),
            Some(&file(60)),
            "/src/a",
            "/dst/a",
            &[],
            &fs,
            &fs,
            true,
        )
        .unwrap();
        assert_eq!(diff.copy, Some(file(120)));
        assert_eq!(diff.delete, Some(file(60)));
    }

    #[test]
    fn leaves_older_source_file_alone() {
        let fs = FakeFs::default();
        let diff = diff_trees(
            Some(&file(60)),
            Some(&file(120)),
            "/src/a",
            "/dst/a",
            &[],
            &fs,
            &fs,
            true,
        )
        .unwrap();
        assert_eq!(diff, Diff::default());
    }

    #[test]
    fn excludes_matching_destination_path() {
        let fs = FakeFs::default();
        let patterns = vec!["/dst/*.tmp".to_owned()];
        let diff = diff_trees(
            Some(&file(120)),
            Some(&file(60)),
            "/src/a.tmp",
            "/dst/a.tmp",
            &patterns,
            &fs,
            &fs,
            true,
        )
        .unwrap();
        assert_eq!(diff.copy, None);
        assert_eq!(diff.excluded_source, Some(file(120)));
        assert_eq!(diff.excluded_destination, Some(file(60)));
    }

    #[test]
    fn tracks_unaccounted_destination_children() {
        let fs = FakeFs::default();
        let diff = diff_trees(
            Some(&dir([("keep.txt", file(60))])),
            Some(&dir([("keep.txt", file(60)), ("extra.txt", file(60))])),
            "/src",
            "/dst",
            &[],
            &fs,
            &fs,
            true,
        )
        .unwrap();
        assert!(diff.unaccounted_destination.is_some());
        assert!(diff.delete.is_none());
    }

    #[test]
    fn excludes_child_when_destination_directory_is_missing() {
        let fs = FakeFs::default();
        let patterns = vec!["/dst/*.tmp".to_owned()];
        let diff = diff_trees(
            Some(&dir([("keep.txt", file(60)), ("skip.tmp", file(60))])),
            None,
            "/src",
            "/dst",
            &patterns,
            &fs,
            &fs,
            true,
        )
        .unwrap();
        let Some(TreeNode::Directory { children, .. }) = diff.copy else {
            panic!("expected copy directory");
        };
        assert!(children.contains_key("keep.txt"));
        assert!(!children.contains_key("skip.tmp"));
        assert!(diff.excluded_source.is_some());
    }

    #[test]
    fn refuses_file_directory_overwrite() {
        let fs = FakeFs::default();
        let error = diff_trees(
            Some(&file(120)),
            Some(&dir([])),
            "/src/a",
            "/dst/a",
            &[],
            &fs,
            &fs,
            true,
        )
        .unwrap_err();
        assert!(matches!(error, Error::RefuseOverwrite { .. }));
    }

    #[test]
    fn fnmatch_supports_tmp_pattern() {
        assert!(fnmatch(
            "/sdcard/Download/adbsync-rust-test/*.tmp",
            "/sdcard/Download/adbsync-rust-test/skip.tmp"
        ));
        assert!(!fnmatch(
            "/sdcard/Download/adbsync-rust-test/*.tmp",
            "/sdcard/Download/adbsync-rust-test/root.txt"
        ));
    }
}
