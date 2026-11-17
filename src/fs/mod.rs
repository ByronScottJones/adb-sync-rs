use crate::error::Result;
use crate::tree::{Metadata, TreeNode};

pub mod android;
pub mod local;

/// One side of a sync: the local computer or the Android device.
///
/// Paths are strings in the side's own syntax. Every fallible method returns
/// an error when the underlying operation fails.
pub trait FileSystem {
    /// Short name of this side, used in messages.
    fn side(&self) -> &'static str;
    /// Path separator of this side.
    fn sep(&self) -> &'static str;
    /// Removes a file.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be removed.
    fn unlink(&self, path: &str) -> Result<()>;
    /// Removes a directory and everything below it.
    ///
    /// # Errors
    ///
    /// Returns an error when the directory cannot be removed.
    fn remove_dir_all(&self, path: &str) -> Result<()>;
    /// Creates a directory and any missing parents.
    ///
    /// # Errors
    ///
    /// Returns an error when a directory cannot be created.
    fn make_dirs(&self, path: &str) -> Result<()>;
    /// Resolves symbolic links in `path`.
    ///
    /// # Errors
    ///
    /// Returns an error when `path` does not exist or cannot be resolved.
    fn realpath(&self, path: &str) -> Result<String>;
    /// Describes `path` without following a final symbolic link.
    ///
    /// # Errors
    ///
    /// Returns an error when `path` cannot be inspected.
    fn lstat(&self, path: &str) -> Result<FileStat>;
    /// Lists the entries of a directory with their descriptions.
    ///
    /// # Errors
    ///
    /// Returns an error when the directory cannot be listed.
    fn lstat_in_dir(&self, path: &str) -> Result<Vec<(String, FileStat)>>;
    /// Sets the access and modification times of `path`.
    ///
    /// # Errors
    ///
    /// Returns an error when the times cannot be set.
    fn set_times(&self, path: &str, metadata: Metadata) -> Result<()>;
    /// Joins a base path and a name.
    fn join(&self, base: &str, leaf: &str) -> String;
    /// Splits a path into its parent and its last component.
    fn split(&self, path: &str) -> (String, String);
    /// Normalizes a path lexically.
    fn normpath(&self, path: &str) -> String;
    /// Copies the file `source`, which is on the other side, to `destination`
    /// on this side.
    ///
    /// # Errors
    ///
    /// Returns an error when the transfer fails.
    fn push_file_here(&self, source: &str, destination: &str, show_progress: bool) -> Result<()>;
    /// Whether unreadable directories are skipped instead of failing.
    fn skip_permission_denied(&self) -> bool;
    /// Remembers a directory that was skipped for lack of permission.
    fn record_permission_denied(&self, path: &str);
    /// Directories skipped so far for lack of permission.
    fn permission_denied_skipped(&self) -> Vec<String>;

    /// Reads the tree below `path`, or `None` when it holds nothing to sync.
    ///
    /// # Errors
    ///
    /// Returns an error when `path` or a descendant cannot be read, except
    /// for permission errors that are skipped on request.
    fn get_tree(&self, path: &str, follow_links: bool) -> Result<Option<TreeNode>> {
        let stat = self.lstat(path)?;
        self.get_tree_from_stat(path, stat, follow_links)
    }

    /// Reads the tree below `path` given its already-known `stat`.
    ///
    /// # Errors
    ///
    /// Same as [`FileSystem::get_tree`].
    fn get_tree_from_stat(
        &self,
        path: &str,
        stat: FileStat,
        follow_links: bool,
    ) -> Result<Option<TreeNode>> {
        if stat.kind == FileKind::Symlink {
            if !follow_links {
                tracing::warn!("Ignoring symlink {path}");
                return Ok(None);
            }
            let realpath = self.realpath(path)?;
            let real_stat = self.lstat(&realpath)?;
            return self.get_tree_from_stat(&realpath, real_stat, follow_links);
        }

        match stat.kind {
            FileKind::Regular => Ok(Some(TreeNode::File(stat.metadata))),
            FileKind::Directory => {
                let mut children = std::collections::BTreeMap::new();
                match self.lstat_in_dir(path) {
                    Ok(entries) => {
                        for (name, child_stat) in entries {
                            if name == "." || name == ".." {
                                continue;
                            }
                            if let Some(child) = self.get_tree_from_stat(
                                &self.join(path, &name),
                                child_stat,
                                follow_links,
                            )? {
                                children.insert(name, child);
                            }
                        }
                        Ok(Some(TreeNode::Directory {
                            metadata: stat.metadata,
                            children,
                        }))
                    }
                    Err(error)
                        if self.skip_permission_denied()
                            && error.kind() == Some(std::io::ErrorKind::PermissionDenied) =>
                    {
                        self.record_permission_denied(path);
                        tracing::warn!("Skipping sync of directory {path} - access denied");
                        Ok(None)
                    }
                    Err(error) => Err(error),
                }
            }
            FileKind::Symlink => unreachable!("symlink handled above"),
            _ => Err(crate::error::Error::Message(format!(
                "{} path {path}: unsupported file type",
                self.side()
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FileStat {
    pub kind: FileKind,
    pub metadata: Metadata,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileKind {
    Regular,
    Directory,
    Symlink,
    Block,
    Char,
    Fifo,
    Socket,
}

trait ErrorKindExt {
    fn kind(&self) -> Option<std::io::ErrorKind>;
}

impl ErrorKindExt for crate::error::Error {
    fn kind(&self) -> Option<std::io::ErrorKind> {
        match self {
            crate::error::Error::Io(error) => Some(error.kind()),
            crate::error::Error::Fs { source, .. } => Some(source.kind()),
            _ => None,
        }
    }
}
