use crate::adb::AdbBackend;
use crate::adb::parser::{AndroidKind, ParsedLsLine, parse_ls_line};
use crate::error::{Error, Result};
use crate::fs::{FileKind, FileStat, FileSystem};
use crate::tree::Metadata;
use chrono::{DateTime, Utc};
use std::cell::RefCell;
use std::fmt;
use std::sync::Arc;

/// The Android device's filesystem, reached through `adb shell`.
pub struct AndroidFileSystem {
    adb: Arc<dyn AdbBackend + Send + Sync>,
    skip_permission_denied: bool,
    skipped: RefCell<Vec<String>>,
}

impl fmt::Debug for AndroidFileSystem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AndroidFileSystem")
            .field("skip_permission_denied", &self.skip_permission_denied)
            .finish_non_exhaustive()
    }
}

impl AndroidFileSystem {
    /// Creates an Android filesystem that runs its commands through `adb`.
    #[must_use]
    pub fn new(adb: Arc<dyn AdbBackend + Send + Sync>, skip_permission_denied: bool) -> Self {
        Self {
            adb,
            skip_permission_denied,
            skipped: RefCell::new(Vec::new()),
        }
    }
}

impl FileSystem for AndroidFileSystem {
    fn side(&self) -> &'static str {
        "android"
    }

    fn sep(&self) -> &'static str {
        "/"
    }

    fn unlink(&self, path: &str) -> Result<()> {
        for line in self.adb.shell_lines(&command(&["rm", path]))? {
            if !line.is_empty() {
                return Err(Error::AdbParse(line));
            }
        }
        Ok(())
    }

    fn remove_dir_all(&self, path: &str) -> Result<()> {
        for line in self.adb.shell_lines(&command(&["rm", "-r", path]))? {
            if !line.is_empty() {
                return Err(Error::AdbParse(line));
            }
        }
        Ok(())
    }

    fn make_dirs(&self, path: &str) -> Result<()> {
        for line in self.adb.shell_lines(&command(&["mkdir", "-p", path]))? {
            if !line.is_empty() {
                return Err(Error::AdbParse(line));
            }
        }
        Ok(())
    }

    fn realpath(&self, path: &str) -> Result<String> {
        let lines = self.adb.shell_lines(&command(&["realpath", path]))?;
        if let Some(line) = lines.into_iter().next() {
            if line.contains("No such file or directory") {
                return Err(std::io::Error::new(std::io::ErrorKind::NotFound, line).into());
            }
            if line.contains("Not a directory") {
                return Err(std::io::Error::new(std::io::ErrorKind::NotADirectory, line).into());
            }
            return Ok(line);
        }
        Err(Error::AdbParse("realpath produced no output".to_owned()))
    }

    fn lstat(&self, path: &str) -> Result<FileStat> {
        let lines = self.adb.shell_lines(&command(&["ls", "-ladb", path]))?;
        if let Some(line) = lines.into_iter().next() {
            return stat_from_line(&line);
        }
        Err(Error::AdbParse("ls -ladb produced no output".to_owned()))
    }

    fn lstat_in_dir(&self, path: &str) -> Result<Vec<(String, FileStat)>> {
        let mut entries = Vec::new();
        for line in self.adb.shell_lines(&command(&["ls", "-lab", path]))? {
            match parse_ls_line(&line)? {
                ParsedLsLine::Total => {}
                ParsedLsLine::Entry(stat) => {
                    if let Some(filename) = stat.filename {
                        entries.push((
                            filename,
                            FileStat {
                                kind: file_kind(stat.kind),
                                metadata: stat.metadata,
                            },
                        ));
                    }
                }
            }
        }
        Ok(entries)
    }

    fn set_times(&self, path: &str, metadata: Metadata) -> Result<()> {
        let atime = touch_timestamp(metadata.atime)?;
        let mtime = touch_timestamp(metadata.mtime)?;
        for line in self
            .adb
            .shell_lines(&command(&["touch", "-at", &atime, "-mt", &mtime, path]))?
        {
            if !line.is_empty() {
                return Err(Error::AdbParse(line));
            }
        }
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
        match path.rsplit_once('/') {
            Some((head, tail)) => (head.to_owned(), tail.to_owned()),
            None => (String::new(), path.to_owned()),
        }
    }

    fn normpath(&self, path: &str) -> String {
        normalize_android(path)
    }

    fn push_file_here(&self, source: &str, destination: &str, show_progress: bool) -> Result<()> {
        self.adb.push(source, destination, show_progress)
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

fn command(args: &[&str]) -> Vec<String> {
    args.iter().map(|value| (*value).to_owned()).collect()
}

fn file_kind(kind: AndroidKind) -> FileKind {
    match kind {
        AndroidKind::Regular => FileKind::Regular,
        AndroidKind::Directory => FileKind::Directory,
        AndroidKind::Symlink => FileKind::Symlink,
        AndroidKind::Block => FileKind::Block,
        AndroidKind::Char => FileKind::Char,
        AndroidKind::Fifo => FileKind::Fifo,
        AndroidKind::Socket => FileKind::Socket,
    }
}

fn stat_from_line(line: &str) -> Result<FileStat> {
    match parse_ls_line(line)? {
        ParsedLsLine::Total => Err(Error::AdbParse(line.to_owned())),
        ParsedLsLine::Entry(stat) => Ok(FileStat {
            kind: file_kind(stat.kind),
            metadata: stat.metadata,
        }),
    }
}

fn touch_timestamp(timestamp: i64) -> Result<String> {
    let datetime = DateTime::<Utc>::from_timestamp(timestamp, 0)
        .ok_or_else(|| Error::Message(format!("invalid timestamp {timestamp}")))?;
    Ok(datetime.format("%Y%m%d%H%M").to_string())
}

fn normalize_android(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut components = Vec::new();
    for component in path.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                components.pop();
            }
            value => components.push(value),
        }
    }
    let mut result = components.join("/");
    if absolute {
        result.insert(0, '/');
    }
    if result.is_empty() {
        ".".to_owned()
    } else {
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adb::parser::parse_android_timestamp;

    #[test]
    fn normalizes_android_paths() {
        assert_eq!(
            normalize_android("/sdcard/./Music/../Download"),
            "/sdcard/Download"
        );
    }

    #[test]
    fn formats_touch_timestamps() {
        assert_eq!(
            touch_timestamp(parse_android_timestamp("2022-01-01 01:00").unwrap()).unwrap(),
            "202201010100"
        );
    }
}
