use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{side} path {path:?}: {source}")]
    Fs {
        side: &'static str,
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("adb command failed: {command}")]
    AdbCommand { command: String },
    #[error("adb shell returned an unexpected line: {0}")]
    AdbParse(String),
    #[error("adb executable not found; set --adb-bin or ADB")]
    AdbNotFound,
    #[error("invalid adb configuration: {0}")]
    AdbConfig(String),
    #[error("native adb backend failed: {0}")]
    NativeAdb(String),
    #[error("failed to read config {path:?}: {source}")]
    ConfigRead {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("failed to write config {path:?}: {source}")]
    ConfigWrite {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The message gives the place but never the text, because the parser's
    /// own message and source excerpt can quote a rejected value.
    #[error("failed to parse config {path:?}{location}: a key is unknown or a value is invalid")]
    ConfigParse { path: PathBuf, location: String },
    #[error(
        "refusing to overwrite {destination_kind} {destination} with {source_kind} {source_path}; use --force if this is intended"
    )]
    RefuseOverwrite {
        source_kind: &'static str,
        source_path: String,
        destination_kind: &'static str,
        destination: String,
    },
    #[error("destination is a symlink: {0}; refusing because the target behavior is ambiguous")]
    DestinationSymlink(String),
    #[error("invalid exclude pattern {pattern:?}: {message}")]
    InvalidExcludePattern { pattern: String, message: String },
    #[error("invalid adb line encoding with {encoding}: {message}")]
    Encoding { encoding: String, message: String },
    #[error("{0}")]
    Message(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl Error {
    pub fn local(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Fs {
            side: "local",
            path: path.into(),
            source,
        }
    }
}
