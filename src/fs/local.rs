use crate::adb::AdbBackend;
use crate::error::{Error, Result};
use crate::fs::{FileKind, FileStat, FileSystem};
use crate::tree::Metadata;
use filetime::{FileTime, set_file_times};
use std::cell::RefCell;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The local computer's filesystem.
pub struct LocalFileSystem {
    adb: Arc<dyn AdbBackend + Send + Sync>,
    skip_permission_denied: bool,
    skipped: RefCell<Vec<String>>,
}

impl fmt::Debug for LocalFileSystem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LocalFileSystem")
            .field("skip_permission_denied", &self.skip_permission_denied)
            .finish_non_exhaustive()
    }
}

impl LocalFileSystem {
    /// Creates a local filesystem that transfers files through `adb`.
    #[must_use]
    pub fn new(adb: Arc<dyn AdbBackend + Send + Sync>, skip_permission_denied: bool) -> Self {
        Self {
            adb,
            skip_permission_denied,
            skipped: RefCell::new(Vec::new()),
        }
    }

    fn path(path: &str) -> PathBuf {
        PathBuf::from(path)
    }

    fn stat_from_metadata(metadata: &fs::Metadata) -> FileStat {
        let file_type = metadata.file_type();
        let kind = if file_type.is_file() {
            FileKind::Regular
        } else if file_type.is_dir() {
            FileKind::Directory
        } else if file_type.is_symlink() {
            FileKind::Symlink
        } else {
            FileKind::Socket
        };
        FileStat {
            kind,
            metadata: Metadata::rounded_to_minute(atime(metadata), mtime(metadata)),
        }
    }
}

impl FileSystem for LocalFileSystem {
    fn side(&self) -> &'static str {
        "local"
    }

    fn sep(&self) -> &'static str {
        std::path::MAIN_SEPARATOR_STR
    }

    fn unlink(&self, path: &str) -> Result<()> {
        fs::remove_file(Self::path(path)).map_err(|error| Error::local(path, error))
    }

    fn remove_dir_all(&self, path: &str) -> Result<()> {
        fs::remove_dir_all(Self::path(path)).map_err(|error| Error::local(path, error))
    }

    fn make_dirs(&self, path: &str) -> Result<()> {
        fs::create_dir_all(Self::path(path)).map_err(|error| Error::local(path, error))
    }

    fn realpath(&self, path: &str) -> Result<String> {
        fs::canonicalize(Self::path(path))
            .map(|path| path.to_string_lossy().into_owned())
            .map_err(|error| Error::local(path, error))
    }

    fn lstat(&self, path: &str) -> Result<FileStat> {
        fs::symlink_metadata(Self::path(path))
            .map(|metadata| Self::stat_from_metadata(&metadata))
            .map_err(|error| Error::local(path, error))
    }

    fn lstat_in_dir(&self, path: &str) -> Result<Vec<(String, FileStat)>> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(Self::path(path)).map_err(|error| Error::local(path, error))? {
            let entry = entry.map_err(|error| Error::local(path, error))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let entry_path = entry.path();
            let stat = fs::symlink_metadata(&entry_path)
                .map(|metadata| Self::stat_from_metadata(&metadata))
                .map_err(|error| Error::local(entry_path, error))?;
            entries.push((name, stat));
        }
        Ok(entries)
    }

    fn set_times(&self, path: &str, metadata: Metadata) -> Result<()> {
        set_file_times(
            Self::path(path),
            FileTime::from_unix_time(metadata.atime, 0),
            FileTime::from_unix_time(metadata.mtime, 0),
        )
        .map_err(|error| Error::local(path, error))
    }

    fn join(&self, base: &str, leaf: &str) -> String {
        Path::new(base).join(leaf).to_string_lossy().into_owned()
    }

    fn split(&self, path: &str) -> (String, String) {
        let path = Path::new(path);
        let head = path
            .parent()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_default();
        let tail = path
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_default();
        (head, tail)
    }

    fn normpath(&self, path: &str) -> String {
        normalize_local(path)
    }

    fn push_file_here(&self, source: &str, destination: &str, show_progress: bool) -> Result<()> {
        self.adb.pull(source, destination, show_progress)
    }

    fn skip_permission_denied(&self) -> bool {
        self.skip_permission_denied
    }

    fn record_permission_denied(&self, path: &str) {
        self.skipped.borrow_mut().push(path.to_owned());
    }

    fn permission_denied_skipped(&self) -> Vec<String> {
        self.skipped.borrow().clone()
    }
}

#[cfg(unix)]
fn atime(metadata: &fs::Metadata) -> i64 {
    use std::os::unix::fs::MetadataExt;
    metadata.atime()
}

#[cfg(not(unix))]
fn atime(metadata: &fs::Metadata) -> i64 {
    mtime(metadata)
}

#[cfg(unix)]
fn mtime(metadata: &fs::Metadata) -> i64 {
    use std::os::unix::fs::MetadataExt;
    metadata.mtime()
}

#[cfg(not(unix))]
fn mtime(metadata: &fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|duration| i64::try_from(duration.as_secs()).ok())
        .unwrap_or_default()
}

fn normalize_local(path: &str) -> String {
    let mut components = Vec::new();
    let absolute = Path::new(path).is_absolute();
    for component in Path::new(path).components() {
        match component {
            std::path::Component::CurDir | std::path::Component::RootDir => {}
            std::path::Component::ParentDir => {
                components.pop();
            }
            value => components.push(value.as_os_str().to_string_lossy().into_owned()),
        }
    }
    let mut result = components.join(std::path::MAIN_SEPARATOR_STR);
    if absolute {
        result.insert(0, std::path::MAIN_SEPARATOR);
    }
    if result.is_empty() {
        ".".to_owned()
    } else {
        result
    }
}
