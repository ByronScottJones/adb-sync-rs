use crate::error::{Error, Result};
use encoding_rs::Encoding;
use regex::Regex;
use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

pub mod parser;

pub trait AdbBackend {
    fn test_connection(&self) -> Result<()>;
    fn shell_lines(&self, command: &[String]) -> Result<Vec<String>>;
    fn push(&self, local: &str, android: &str, show_progress: bool) -> Result<()>;
    fn pull(&self, android: &str, local: &str, show_progress: bool) -> Result<()>;
}

#[derive(Clone, Debug)]
pub struct ShellAdbBackend {
    adb_arguments: Vec<String>,
    encoding: String,
}

impl ShellAdbBackend {
    pub fn new(adb_arguments: Vec<String>, encoding: String) -> Self {
        Self {
            adb_arguments,
            encoding,
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.adb_arguments[0]);
        command.args(&self.adb_arguments[1..]);
        command
    }

    fn decode(&self, bytes: &[u8]) -> Result<String> {
        if self.encoding.eq_ignore_ascii_case("utf-8") || self.encoding.eq_ignore_ascii_case("utf8")
        {
            String::from_utf8(bytes.to_vec()).map_err(|error| Error::Encoding {
                encoding: self.encoding.clone(),
                message: error.to_string(),
            })
        } else {
            let encoding =
                Encoding::for_label(self.encoding.as_bytes()).ok_or_else(|| Error::Encoding {
                    encoding: self.encoding.clone(),
                    message: "unknown encoding label".to_owned(),
                })?;
            let (decoded, _, had_errors) = encoding.decode(bytes);
            if had_errors {
                return Err(Error::Encoding {
                    encoding: self.encoding.clone(),
                    message: "decoded adb output with replacement characters".to_owned(),
                });
            }
            Ok(decoded.into_owned())
        }
    }
}

impl AdbBackend for ShellAdbBackend {
    fn test_connection(&self) -> Result<()> {
        let lines = self.shell_lines(&[":".to_owned()])?;
        for line in lines {
            if test_daemon_not_running().is_match(&line) || test_daemon_started().is_match(&line) {
                continue;
            }
            return Err(Error::AdbCommand {
                command: "adb shell :".to_owned(),
            });
        }
        Ok(())
    }

    fn shell_lines(&self, command: &[String]) -> Result<Vec<String>> {
        let output = self.command().arg("shell").args(command).output()?;
        let mut combined = output.stdout;
        combined.extend(output.stderr);
        let text = self.decode(&combined)?;
        Ok(text
            .lines()
            .map(|line| line.trim_end_matches('\r').to_owned())
            .collect())
    }

    fn push(&self, local: &str, android: &str, show_progress: bool) -> Result<()> {
        let mut command = self.command();
        command.arg("push").arg(local).arg(android);
        if !show_progress {
            command.stdout(Stdio::null()).stderr(Stdio::null());
        }
        let status = command.status()?;
        if status.success() {
            Ok(())
        } else {
            Err(Error::AdbCommand {
                command: format!("adb push {local} {android}"),
            })
        }
    }

    fn pull(&self, android: &str, local: &str, show_progress: bool) -> Result<()> {
        let mut command = self.command();
        command.arg("pull").arg(android).arg(local);
        if !show_progress {
            command.stdout(Stdio::null()).stderr(Stdio::null());
        }
        let status = command.status()?;
        if status.success() {
            Ok(())
        } else {
            Err(Error::AdbCommand {
                command: format!("adb pull {android} {local}"),
            })
        }
    }
}

pub fn find_adb_executable() -> Result<PathBuf> {
    let executable = if cfg!(windows) { "adb.exe" } else { "adb" };

    if let Some(path) = env::var_os("ADB").map(PathBuf::from)
        && is_executable_file(&path)
    {
        return Ok(path);
    }

    if let Some(android_home) = env::var_os("ANDROID_HOME") {
        let candidate = PathBuf::from(android_home)
            .join("platform-tools")
            .join(executable);
        if is_executable_file(&candidate) {
            return Ok(candidate);
        }
    }

    for path in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        let candidate = path.join(executable);
        if is_executable_file(&candidate) {
            return Ok(candidate);
        }
    }

    Err(Error::AdbNotFound)
}

fn is_executable_file(path: &Path) -> bool {
    path.is_file()
}

fn test_daemon_not_running() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\* daemon not running; starting now at tcp:\d+$").unwrap())
}

fn test_daemon_started() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\* daemon started successfully$").unwrap())
}
