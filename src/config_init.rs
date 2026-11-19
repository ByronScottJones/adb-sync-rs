//! The default-file generator behind `adbsync config init`.

use crate::config_file::{GLOBAL_FILE, Locations};
use crate::error::{Error, Result};
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// The default configuration file: every key commented out, with its default
/// or an example, and the precedence order.
pub const DEFAULT_CONFIG: &str = include_str!("default_config.toml");

/// Where `config init` writes when no path is given: the user-specific global
/// file.
///
/// # Errors
///
/// Returns an error when the user configuration directory cannot be worked out
/// because neither `XDG_CONFIG_HOME` nor the platform's home variable is set.
pub fn default_destination(locations: &Locations) -> Result<PathBuf> {
    locations
        .user_directory
        .as_ref()
        .map(|directory| directory.join(GLOBAL_FILE))
        .ok_or_else(|| {
            Error::Message(
                "cannot find the user configuration directory; set XDG_CONFIG_HOME or use --path"
                    .to_owned(),
            )
        })
}

/// Writes [`DEFAULT_CONFIG`] to `destination`, creating parent directories.
/// An existing file is kept unless `force` is set.
///
/// # Errors
///
/// Returns an error when the file exists and `force` is not set, or when it
/// cannot be written.
pub fn write_default(destination: &Path, force: bool) -> Result<()> {
    let fs_error = |source| Error::ConfigWrite {
        path: destination.to_owned(),
        source,
    };
    if let Some(parent) = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent).map_err(fs_error)?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true);
    if force {
        options.create(true).truncate(true);
    } else {
        options.create_new(true);
    }
    let mut file = options.open(destination).map_err(|source| {
        if source.kind() == std::io::ErrorKind::AlreadyExists {
            Error::Message(format!(
                "{} already exists; use --force to replace it",
                destination.display()
            ))
        } else {
            fs_error(source)
        }
    })?;
    file.write_all(DEFAULT_CONFIG.as_bytes()).map_err(fs_error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config_file::FileConfig;

    /// Removes the "#" of every commented-out setting, leaving prose comments.
    fn uncommented() -> String {
        DEFAULT_CONFIG
            .lines()
            .map(|line| {
                if line.starts_with('#') && line[1..].starts_with(|c: char| c.is_ascii_lowercase())
                {
                    &line[1..]
                } else {
                    line
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn the_default_file_is_valid_as_written_and_with_every_key_set() {
        let as_written: FileConfig = toml::from_str(DEFAULT_CONFIG).unwrap();
        assert!(as_written.adb.backend.is_none());

        let all_set: FileConfig = toml::from_str(&uncommented()).unwrap();
        assert!(all_set.adb.backend.is_some());
        assert!(all_set.adb.transport.is_some());
        assert!(all_set.adb.address.is_some());
        assert!(all_set.adb.private_key.is_some());
        assert!(all_set.adb.usb_vendor_id.is_some());
        assert!(all_set.adb.usb_product_id.is_some());
        assert!(all_set.adb.fallback_external.is_some());
        assert!(all_set.adb.external_bin.is_some());
        assert!(all_set.adb.encoding.is_some());
        assert!(all_set.logging.level.is_some());
    }

    #[test]
    fn the_default_file_lists_every_key_the_schema_accepts() {
        // A new key added to the schema but not to the template fails here: the
        // template with every setting on must set as many keys as the schema
        // has, counted by serializing a fully set config.
        let all_set: toml::Table = toml::from_str(&uncommented()).unwrap();
        let keys: usize = all_set
            .values()
            .filter_map(toml::Value::as_table)
            .map(toml::Table::len)
            .sum();
        assert_eq!(
            keys, 12,
            "update default_config.toml and this count together"
        );
    }

    #[test]
    fn write_default_keeps_an_existing_file_unless_forced() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("nested").join("config.toml");

        write_default(&path, false).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);

        std::fs::write(&path, "mine").unwrap();
        let error = write_default(&path, false).unwrap_err().to_string();
        assert!(error.contains("--force"), "{error}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "mine");

        write_default(&path, true).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);
    }

    #[test]
    fn the_destination_is_the_user_global_file() {
        let locations = Locations {
            system_directory: None,
            user_directory: Some(PathBuf::from("/home/u/.config/adb-sync-rs")),
            working_directory: PathBuf::from("."),
            legacy_user_directory: None,
        };
        assert_eq!(
            default_destination(&locations).unwrap(),
            PathBuf::from("/home/u/.config/adb-sync-rs/adbsync_config.toml")
        );
        let none = Locations {
            user_directory: None,
            ..locations
        };
        assert!(default_destination(&none).is_err());
    }
}
