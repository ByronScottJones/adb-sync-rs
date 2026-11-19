use crate::error::{Error, Result};
use adb_client::ADBDeviceExt;
use adb_client::tcp::ADBTcpDevice;
use adb_client::usb::ADBUSBDevice;
use clap::ValueEnum;
use encoding_rs::Encoding;
use regex::Regex;
use serde::Deserialize;
use std::env;
use std::fs::File;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::str::FromStr;
use std::sync::{Arc, LazyLock};

pub mod parser;

use parser::constant_regex;

/// A connection to an Android device through ADB.
pub trait AdbBackend {
    /// Checks that the device answers a trivial shell command.
    ///
    /// # Errors
    ///
    /// Returns an error when the device cannot be reached or answers with
    /// unexpected output.
    fn test_connection(&self) -> Result<()>;

    /// Runs a shell command on the device and returns its combined stdout and
    /// stderr, split into lines.
    ///
    /// # Errors
    ///
    /// Returns an error when the command cannot be run or its output cannot be
    /// decoded.
    fn shell_lines(&self, command: &[String]) -> Result<Vec<String>>;

    /// Copies the local file `local` to `android` on the device.
    ///
    /// # Errors
    ///
    /// Returns an error when the transfer fails.
    fn push(&self, local: &str, android: &str, show_progress: bool) -> Result<()>;

    /// Copies `android` on the device to the local file `local`.
    ///
    /// # Errors
    ///
    /// Returns an error when the transfer fails.
    fn pull(&self, android: &str, local: &str, show_progress: bool) -> Result<()>;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum AdbBackendKind {
    #[default]
    External,
    Native,
    Auto,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum AdbTransportKind {
    #[default]
    Auto,
    Usb,
    Wifi,
}

#[derive(Clone, Debug)]
pub struct AdbRuntimeConfig {
    pub backend: AdbBackendKind,
    pub transport: AdbTransportKind,
    pub address: Option<String>,
    pub private_key: Option<PathBuf>,
    pub usb_vendor_id: Option<u16>,
    pub usb_product_id: Option<u16>,
    pub fallback_external: bool,
    pub external_arguments: Option<Vec<String>>,
    pub external_encoding: String,
}

#[derive(Clone, Debug)]
pub struct ShellAdbBackend {
    adb_arguments: Vec<String>,
    encoding: String,
}

impl ShellAdbBackend {
    /// Creates a backend that runs `adb_arguments` (the executable followed by
    /// its leading flags) and decodes its output with `encoding`.
    #[must_use]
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

/// Whether `label` names an encoding that `adb` output can be decoded with:
/// `UTF-8` (any case, with or without the dash) or a label that
/// `encoding_rs` knows.
#[must_use]
pub fn is_known_encoding(label: &str) -> bool {
    label.eq_ignore_ascii_case("utf-8")
        || label.eq_ignore_ascii_case("utf8")
        || Encoding::for_label(label.as_bytes()).is_some()
}

impl AdbBackend for ShellAdbBackend {
    fn test_connection(&self) -> Result<()> {
        let lines = self.shell_lines(&[":".to_owned()])?;
        for line in lines {
            if DAEMON_NOT_RUNNING_RE.is_match(&line) || DAEMON_STARTED_RE.is_match(&line) {
                continue;
            }
            return Err(Error::AdbCommand {
                command: "adb shell :".to_owned(),
            });
        }
        Ok(())
    }

    fn shell_lines(&self, command: &[String]) -> Result<Vec<String>> {
        // `adb shell` joins its arguments and hands them to the device shell, so
        // quote them as one command line (REQ-NFR-2).
        let output = self
            .command()
            .arg("shell")
            .arg(shell_join(command))
            .output()?;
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

#[derive(Clone, Debug)]
pub struct NativeAdbBackend {
    transport: AdbTransportKind,
    address: Option<SocketAddr>,
    private_key: Option<PathBuf>,
    usb_vendor_id: Option<u16>,
    usb_product_id: Option<u16>,
}

impl NativeAdbBackend {
    /// Creates a native backend from the runtime configuration.
    ///
    /// # Errors
    ///
    /// Returns [`Error::AdbConfig`] when the Wi-Fi address is not a valid
    /// `host:port` socket address.
    pub fn new(config: &AdbRuntimeConfig) -> Result<Self> {
        let address = config
            .address
            .as_deref()
            .map(SocketAddr::from_str)
            .transpose()
            .map_err(|error| Error::AdbConfig(format!("invalid adb address: {error}")))?;
        Ok(Self {
            transport: config.transport,
            address,
            private_key: config.private_key.clone(),
            usb_vendor_id: config.usb_vendor_id,
            usb_product_id: config.usb_product_id,
        })
    }

    fn open_device(&self) -> Result<Box<dyn ADBDeviceExt>> {
        match self.transport {
            AdbTransportKind::Wifi => self.open_wifi_device(),
            AdbTransportKind::Usb => self.open_usb_device(),
            AdbTransportKind::Auto => {
                if self.address.is_some() {
                    self.open_wifi_device()
                } else {
                    self.open_usb_device()
                }
            }
        }
    }

    fn open_wifi_device(&self) -> Result<Box<dyn ADBDeviceExt>> {
        let address = self.address.ok_or_else(|| {
            Error::AdbConfig("wifi transport requires --adb-address or adb.address".to_owned())
        })?;
        match &self.private_key {
            Some(path) => ADBTcpDevice::new_with_custom_private_key(address, path)
                .map(ADBTcpDevice::boxed)
                .map_err(native_error),
            None => ADBTcpDevice::new(address)
                .map(ADBTcpDevice::boxed)
                .map_err(native_error),
        }
    }

    fn open_usb_device(&self) -> Result<Box<dyn ADBDeviceExt>> {
        match (self.usb_vendor_id, self.usb_product_id, &self.private_key) {
            (Some(vendor_id), Some(product_id), Some(path)) => {
                ADBUSBDevice::new_with_custom_private_key(vendor_id, product_id, path)
                    .map(ADBUSBDevice::boxed)
                    .map_err(native_error)
            }
            (Some(vendor_id), Some(product_id), None) => ADBUSBDevice::new(vendor_id, product_id)
                .map(ADBUSBDevice::boxed)
                .map_err(native_error),
            (None, None, Some(path)) => {
                ADBUSBDevice::autodetect_with_custom_private_key(path.clone())
                    .map(ADBUSBDevice::boxed)
                    .map_err(native_error)
            }
            (None, None, None) => ADBUSBDevice::autodetect()
                .map(ADBUSBDevice::boxed)
                .map_err(native_error),
            _ => Err(Error::AdbConfig(
                "USB vendor and product IDs must be supplied together".to_owned(),
            )),
        }
    }
}

impl AdbBackend for NativeAdbBackend {
    fn test_connection(&self) -> Result<()> {
        self.shell_lines(&[":".to_owned()]).map(|_| ())
    }

    fn shell_lines(&self, command: &[String]) -> Result<Vec<String>> {
        let mut device = self.open_device()?;
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let shell_command = shell_join(command);
        device
            .shell_command(&shell_command, Some(&mut stdout), Some(&mut stderr))
            .map_err(native_error)?;
        stdout.extend(stderr);
        let text = String::from_utf8_lossy(&stdout);
        Ok(text
            .lines()
            .map(|line| line.trim_end_matches('\r').to_owned())
            .collect())
    }

    fn push(&self, local: &str, android: &str, show_progress: bool) -> Result<()> {
        if show_progress {
            tracing::debug!("native adb push does not expose progress output");
        }
        let mut device = self.open_device()?;
        let mut input = File::open(local).map_err(|source| Error::local(local, source))?;
        device.push(&mut input, &android).map_err(native_error)
    }

    fn pull(&self, android: &str, local: &str, show_progress: bool) -> Result<()> {
        if show_progress {
            tracing::debug!("native adb pull does not expose progress output");
        }
        let mut device = self.open_device()?;
        let mut output = File::create(local).map_err(|source| Error::local(local, source))?;
        device.pull(&android, &mut output).map_err(native_error)
    }
}

#[derive(Debug)]
pub struct FallbackAdbBackend {
    primary: NativeAdbBackend,
    fallback: ShellAdbBackend,
    fallback_enabled: bool,
}

impl FallbackAdbBackend {
    /// Creates a backend that tries `primary` and, when `fallback_enabled` is
    /// set, retries failed operations on `fallback`.
    #[must_use]
    pub fn new(
        primary: NativeAdbBackend,
        fallback: ShellAdbBackend,
        fallback_enabled: bool,
    ) -> Self {
        Self {
            primary,
            fallback,
            fallback_enabled,
        }
    }

    fn fallback<T>(
        &self,
        operation: &'static str,
        result: Result<T>,
        run: impl FnOnce(&ShellAdbBackend) -> Result<T>,
    ) -> Result<T> {
        match result {
            Ok(value) => Ok(value),
            Err(error) if self.fallback_enabled => {
                tracing::warn!(
                    "native adb {operation} failed, falling back to external adb: {error}"
                );
                run(&self.fallback)
            }
            Err(error) => Err(error),
        }
    }
}

impl AdbBackend for FallbackAdbBackend {
    fn test_connection(&self) -> Result<()> {
        self.fallback(
            "test connection",
            self.primary.test_connection(),
            ShellAdbBackend::test_connection,
        )
    }

    fn shell_lines(&self, command: &[String]) -> Result<Vec<String>> {
        self.fallback("shell", self.primary.shell_lines(command), |fallback| {
            fallback.shell_lines(command)
        })
    }

    fn push(&self, local: &str, android: &str, show_progress: bool) -> Result<()> {
        self.fallback(
            "push",
            self.primary.push(local, android, show_progress),
            |fallback| fallback.push(local, android, show_progress),
        )
    }

    fn pull(&self, android: &str, local: &str, show_progress: bool) -> Result<()> {
        self.fallback(
            "pull",
            self.primary.pull(android, local, show_progress),
            |fallback| fallback.pull(android, local, show_progress),
        )
    }
}

/// Builds the backend selected by `config`.
///
/// # Errors
///
/// Returns an error when the selected backend is misconfigured or, for the
/// external backend, when no `adb` executable can be found.
pub fn build_adb_backend(config: &AdbRuntimeConfig) -> Result<Arc<dyn AdbBackend + Send + Sync>> {
    match config.backend {
        AdbBackendKind::External => {
            let shell = shell_backend(config)?;
            Ok(Arc::new(shell))
        }
        AdbBackendKind::Native | AdbBackendKind::Auto => {
            let native = NativeAdbBackend::new(config)?;
            if config.fallback_external {
                let shell = shell_backend(config)?;
                Ok(Arc::new(FallbackAdbBackend::new(native, shell, true)))
            } else {
                Ok(Arc::new(native))
            }
        }
    }
}

fn shell_backend(config: &AdbRuntimeConfig) -> Result<ShellAdbBackend> {
    let arguments = config
        .external_arguments
        .clone()
        .ok_or(Error::AdbNotFound)?;
    Ok(ShellAdbBackend::new(
        arguments,
        config.external_encoding.clone(),
    ))
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "used directly as a `map_err` function"
)]
fn native_error(error: adb_client::RustADBError) -> Error {
    Error::NativeAdb(error.to_string())
}

fn shell_join(command: &[String]) -> String {
    command
        .iter()
        .map(|argument| shell_quote(argument))
        .collect::<Vec<_>>()
        .join(" ")
}

fn shell_quote(argument: &str) -> String {
    if !argument.is_empty()
        && argument
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_./:,@%+= ".contains(character))
        && !argument.contains(' ')
    {
        return argument.to_owned();
    }
    format!("'{}'", argument.replace('\'', "'\\''"))
}

/// Finds the `adb` executable.
///
/// The search order is the `ADB` environment variable, then
/// `ANDROID_HOME/platform-tools`, then `PATH`.
///
/// # Errors
///
/// Returns [`Error::AdbNotFound`] when none of them holds an executable.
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

static DAEMON_NOT_RUNNING_RE: LazyLock<Regex> =
    LazyLock::new(|| constant_regex(r"^\* daemon not running; starting now at tcp:\d+$"));
static DAEMON_STARTED_RE: LazyLock<Regex> =
    LazyLock::new(|| constant_regex(r"^\* daemon started successfully$"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daemon_message_patterns_match_adb_output() {
        assert!(DAEMON_NOT_RUNNING_RE.is_match("* daemon not running; starting now at tcp:5037"));
        assert!(DAEMON_STARTED_RE.is_match("* daemon started successfully"));
        assert!(!DAEMON_STARTED_RE.is_match("error: no devices"));
    }
}
