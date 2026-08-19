use crate::error::Result;
use crate::tree::{Metadata, TreeNode};

pub mod android;
pub mod local;

pub trait FileSystem {
    fn side(&self) -> &'static str;
    fn sep(&self) -> &'static str;
    fn unlink(&self, path: &str) -> Result<()>;
    fn remove_dir_all(&self, path: &str) -> Result<()>;
    fn make_dirs(&self, path: &str) -> Result<()>;
    fn realpath(&self, path: &str) -> Result<String>;
    fn lstat(&self, path: &str) -> Result<FileStat>;
    fn lstat_in_dir(&self, path: &str) -> Result<Vec<(String, FileStat)>>;
    fn set_times(&self, path: &str, metadata: Metadata) -> Result<()>;
    fn join(&self, base: &str, leaf: &str) -> String;
    fn split(&self, path: &str) -> (String, String);
    fn normpath(&self, path: &str) -> String;
    fn push_file_here(&self, source: &str, destination: &str, show_progress: bool) -> Result<()>;
    fn skip_permission_denied(&self) -> bool;
    fn record_permission_denied(&self, path: &str);
    fn permission_denied_skipped(&self) -> Vec<String>;

    fn get_tree(&self, path: &str, follow_links: bool) -> Result<Option<TreeNode>> {
        let stat = self.lstat(path)?;
        self.get_tree_from_stat(path, stat, follow_links)
    }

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
