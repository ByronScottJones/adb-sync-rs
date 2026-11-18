use crate::adb::{AdbBackendKind, AdbTransportKind};
use crate::error::{Error, Result};
use crate::logging::LogLevel;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FileConfig {
    pub adb: AdbFileConfig,
    pub logging: LoggingFileConfig,
}

/// The `[logging]` table: `level` is `none`, `minimal`, `normal`, or `verbose`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LoggingFileConfig {
    pub level: Option<LogLevel>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct AdbFileConfig {
    pub backend: Option<AdbBackendKind>,
    pub transport: Option<AdbTransportKind>,
    pub address: Option<String>,
    pub private_key: Option<PathBuf>,
    pub usb_vendor_id: Option<u16>,
    pub usb_product_id: Option<u16>,
    pub fallback_external: Option<bool>,
    pub external_bin: Option<PathBuf>,
    pub external_flags: Vec<String>,
    pub external_options: Vec<[String; 2]>,
    pub encoding: Option<String>,
}

/// Loads the config file named by `explicit_path`, or the first file found by
/// discovery, or the defaults when there is none.
///
/// # Errors
///
/// Returns [`Error::ConfigRead`] when the file cannot be read and
/// [`Error::ConfigParse`] when it is not valid configuration.
pub fn load_config(explicit_path: Option<&Path>) -> Result<FileConfig> {
    let Some(path) = config_path(explicit_path) else {
        return Ok(FileConfig::default());
    };
    let contents = std::fs::read_to_string(&path).map_err(|source| Error::ConfigRead {
        path: path.clone(),
        source,
    })?;
    toml::from_str(&contents).map_err(|source| Error::ConfigParse {
        path,
        location: error_location(&contents, &source),
    })
}

/// Describes where a parse error is, as ` at line N, column M`, without any of
/// the text, which can hold a rejected value.
fn error_location(contents: &str, error: &toml::de::Error) -> String {
    let Some(span) = error.span() else {
        return String::new();
    };
    let before = &contents[..span.start.min(contents.len())];
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .map_or(0, |text| text.chars().count())
        + 1;
    format!(" at line {line}, column {column}")
}

fn config_path(explicit_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = explicit_path {
        return Some(path.to_owned());
    }
    let mut candidates = vec![
        PathBuf::from("adbsync.toml"),
        PathBuf::from(".adbsync.toml"),
    ];
    if let Some(path) = home_config_path() {
        candidates.push(path);
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn home_config_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(path).join("adb-sync-rs").join("config.toml"));
    }

    #[cfg(windows)]
    {
        let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("USERPROFILE"))?;
        return Some(PathBuf::from(base).join("adb-sync-rs").join("config.toml"));
    }

    #[cfg(not(windows))]
    {
        let home = std::env::var_os("HOME")?;
        Some(
            PathBuf::from(home)
                .join(".config")
                .join("adb-sync-rs")
                .join("config.toml"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adb::{AdbBackendKind, AdbTransportKind};

    #[test]
    fn parses_adb_config() {
        let config: FileConfig = toml::from_str(
            r#"
            [adb]
            backend = "auto"
            transport = "wifi"
            address = "192.0.2.10:43743"
            fallback-external = true
            external-options = [["s", "192.0.2.10:43743"]]
            encoding = "UTF-8"
            "#,
        )
        .unwrap();

        assert_eq!(config.adb.backend, Some(AdbBackendKind::Auto));
        assert_eq!(config.adb.transport, Some(AdbTransportKind::Wifi));
        assert_eq!(config.adb.address.as_deref(), Some("192.0.2.10:43743"));
        assert_eq!(config.adb.fallback_external, Some(true));
        assert_eq!(
            config.adb.external_options,
            vec![["s".to_owned(), "192.0.2.10:43743".to_owned()]]
        );
        assert_eq!(config.adb.encoding.as_deref(), Some("UTF-8"));
    }
}
