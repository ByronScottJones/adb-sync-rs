use crate::adb::{AdbBackendKind, AdbTransportKind};
use crate::error::{Error, Result};
use crate::logging::LogLevel;
use serde::Deserialize;
use std::ffi::OsString;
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

/// The directory name that every platform's configuration root gets.
pub const APP_DIRECTORY: &str = "adb-sync-rs";

/// The global config file, read from the system-wide then the user directory.
pub const GLOBAL_FILE: &str = "adbsync_config.toml";

/// The local override file, read from the working directory; not committed.
pub const LOCAL_FILE: &str = "adbsync_config_local.toml";

/// The variable that names the environment (`dev`, `prod`) whose
/// `adbsync_config_<name>.toml` is read.
pub const ENVIRONMENT_SELECTOR: &str = "ADBSYNC_ENV";

/// Old names, read as deprecated fallbacks for one release (DEC-3).
const LEGACY_WORKING_DIRECTORY_FILES: [&str; 2] = ["adbsync.toml", ".adbsync.toml"];
const LEGACY_USER_FILE: &str = "config.toml";

impl FileConfig {
    /// Applies `higher` over `self`: a scalar `higher` sets wins, one it
    /// leaves unset keeps the lower value, and lists are added, lower first.
    #[must_use]
    pub fn merged_with(self, higher: Self) -> Self {
        Self {
            adb: self.adb.merged_with(higher.adb),
            logging: LoggingFileConfig {
                level: higher.logging.level.or(self.logging.level),
            },
        }
    }
}

impl AdbFileConfig {
    fn merged_with(self, higher: Self) -> Self {
        let mut external_flags = self.external_flags;
        external_flags.extend(higher.external_flags);
        let mut external_options = self.external_options;
        external_options.extend(higher.external_options);
        Self {
            backend: higher.backend.or(self.backend),
            transport: higher.transport.or(self.transport),
            address: higher.address.or(self.address),
            private_key: higher.private_key.or(self.private_key),
            usb_vendor_id: higher.usb_vendor_id.or(self.usb_vendor_id),
            usb_product_id: higher.usb_product_id.or(self.usb_product_id),
            fallback_external: higher.fallback_external.or(self.fallback_external),
            external_bin: higher.external_bin.or(self.external_bin),
            external_flags,
            external_options,
            encoding: higher.encoding.or(self.encoding),
        }
    }
}

/// The operating system families that have different configuration roots.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Platform {
    Linux,
    MacOs,
    Windows,
}

impl Platform {
    /// The platform this binary was built for.
    #[must_use]
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}

/// Where the config files are looked for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Locations {
    /// The system-wide directory, when the platform has one.
    pub system_directory: Option<PathBuf>,
    /// The user-specific directory, when it can be found.
    pub user_directory: Option<PathBuf>,
    /// The directory of the local override file and the old `adbsync.toml`.
    pub working_directory: PathBuf,
    /// Where earlier versions kept the user file (`config.toml`).
    pub legacy_user_directory: Option<PathBuf>,
}

impl Locations {
    /// Works out the directories for `platform` from environment variables.
    ///
    /// `XDG_CONFIG_HOME` moves the user directory on every platform, as
    /// `agents/configuration.md` allows. A variable that is empty counts as
    /// unset.
    #[must_use]
    pub fn from_environment(
        platform: Platform,
        get: &dyn Fn(&str) -> Option<OsString>,
        working_directory: PathBuf,
    ) -> Self {
        let variable = |name: &str| {
            get(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        let xdg = variable("XDG_CONFIG_HOME");
        let home = variable("HOME");
        let app = |base: PathBuf| base.join(APP_DIRECTORY);

        let (system_directory, platform_user_directory) = match platform {
            Platform::Linux => (
                Some(PathBuf::from("/etc")),
                home.as_ref().map(|home| home.join(".config")),
            ),
            Platform::MacOs => (
                Some(PathBuf::from("/Library/Application Support")),
                home.as_ref()
                    .map(|home| home.join("Library").join("Application Support")),
            ),
            Platform::Windows => (
                variable("PROGRAMDATA"),
                variable("APPDATA").or_else(|| variable("LOCALAPPDATA")),
            ),
        };
        let user_directory = xdg.clone().or(platform_user_directory).map(app);
        // Earlier versions honored XDG_CONFIG_HOME first on every platform.
        let legacy_user_directory = match platform {
            Platform::Windows => xdg
                .or_else(|| variable("APPDATA"))
                .or_else(|| variable("USERPROFILE")),
            _ => xdg.or_else(|| home.map(|home| home.join(".config"))),
        }
        .map(app);

        Self {
            system_directory: system_directory.map(app),
            user_directory,
            working_directory,
            legacy_user_directory,
        }
    }

    /// The locations for this process.
    #[must_use]
    pub fn current() -> Self {
        let working_directory =
            std::env::current_dir().unwrap_or_else(|_unknown| PathBuf::from("."));
        Self::from_environment(
            Platform::current(),
            &|name| std::env::var_os(name),
            working_directory,
        )
    }
}

/// A config file layered from the sources in order, with warnings to log once
/// logging starts.
#[derive(Clone, Debug, Default)]
pub struct LoadedConfig {
    pub config: FileConfig,
    pub warnings: Vec<String>,
}

/// Reads the config for this run: the files (or the one `--config` file),
/// then the `ADBSYNC_*` environment variables on top.
///
/// # Errors
///
/// Returns [`Error::ConfigRead`] when a file that exists cannot be read,
/// [`Error::ConfigParse`] when one is not valid configuration, and an error
/// when an environment variable holds an invalid value.
pub fn load_config(explicit_path: Option<&Path>) -> Result<LoadedConfig> {
    let get = |name: &str| std::env::var_os(name);
    let mut loaded = if let Some(path) = explicit_path {
        LoadedConfig {
            config: read_config_file(path)?,
            warnings: Vec::new(),
        }
    } else {
        let selected = selected_environment(&get)?;
        load_layered(&Locations::current(), selected.as_deref())?
    };
    let from_environment = crate::config_env::from_environment(&get)?;
    loaded.config = loaded.config.merged_with(from_environment);
    Ok(loaded)
}

/// Validates `ADBSYNC_ENV`: a plain name of letters, digits, `-`, and `_`.
/// It becomes part of a file name, so anything else is refused, and the value
/// is never echoed.
///
/// # Errors
///
/// Returns an error when the variable is set to something that is not a plain
/// name.
pub fn selected_environment(get: &dyn Fn(&str) -> Option<OsString>) -> Result<Option<String>> {
    let Some(value) = get(ENVIRONMENT_SELECTOR).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let plain = value.to_str().filter(|name| {
        name.len() <= 64
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    });
    plain.map(|name| Some(name.to_owned())).ok_or_else(|| {
        Error::Message(format!(
            "{ENVIRONMENT_SELECTOR} must be a name of letters, digits, '-' and '_' (at most 64)"
        ))
    })
}

/// Layers the config files, lowest priority first: the old-named file (a
/// deprecated fallback), the global file from the system then the user
/// directory, the environment-specific file when `environment` is given, and
/// the local file.
///
/// # Errors
///
/// Returns [`Error::ConfigRead`] or [`Error::ConfigParse`] for a file that
/// exists but cannot be read or parsed.
pub fn load_layered(locations: &Locations, environment: Option<&str>) -> Result<LoadedConfig> {
    let mut config = FileConfig::default();
    let mut warnings = Vec::new();

    if let Some((path, replacement)) = legacy_file(locations)? {
        config = config.merged_with(read_config_file(&path)?);
        let advice = replacement.map_or_else(
            || "no user configuration directory could be found, so set XDG_CONFIG_HOME or use --config".to_owned(),
            |new| format!("rename it to {}", new.display()),
        );
        warnings.push(format!(
            "config file {} uses a deprecated name and will stop being read in a later release; {advice}",
            path.display(),
        ));
    }

    let directories = [&locations.system_directory, &locations.user_directory];
    let mut layer = |path: PathBuf| -> Result<()> {
        if is_file(&path)? {
            config = std::mem::take(&mut config).merged_with(read_config_file(&path)?);
        }
        Ok(())
    };
    for directory in directories.into_iter().flatten() {
        layer(directory.join(GLOBAL_FILE))?;
    }
    if let Some(name) = environment {
        for directory in directories.into_iter().flatten() {
            layer(directory.join(format!("adbsync_config_{name}.toml")))?;
        }
    }
    layer(locations.working_directory.join(LOCAL_FILE))?;

    Ok(LoadedConfig { config, warnings })
}

/// Whether `path` is an existing file. Only a missing path is `false`: a path
/// that cannot be examined (an unreachable parent directory, say) is an error,
/// so an unreadable file is never skipped silently.
fn is_file(path: &Path) -> Result<bool> {
    match std::fs::metadata(path) {
        Ok(metadata) => Ok(metadata.is_file()),
        Err(source)
            if matches!(
                source.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(false)
        }
        Err(source) => Err(Error::ConfigRead {
            path: path.to_owned(),
            source,
        }),
    }
}

/// The first old-named file that exists, with the name to give it instead, if
/// there is a user configuration directory to give it in.
fn legacy_file(locations: &Locations) -> Result<Option<(PathBuf, Option<PathBuf>)>> {
    let working = LEGACY_WORKING_DIRECTORY_FILES.iter().map(|name| {
        (
            locations.working_directory.join(name),
            Some(locations.working_directory.join(LOCAL_FILE)),
        )
    });
    let user = locations.legacy_user_directory.iter().map(|old| {
        (
            old.join(LEGACY_USER_FILE),
            locations
                .user_directory
                .as_ref()
                .map(|new| new.join(GLOBAL_FILE)),
        )
    });
    for (path, replacement) in working.chain(user) {
        if is_file(&path)? {
            return Ok(Some((path, replacement)));
        }
    }
    Ok(None)
}

fn read_config_file(path: &Path) -> Result<FileConfig> {
    let contents = std::fs::read_to_string(path).map_err(|source| Error::ConfigRead {
        path: path.to_owned(),
        source,
    })?;
    toml::from_str(&contents).map_err(|source| Error::ConfigParse {
        path: path.to_owned(),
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

    fn lookup<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _value)| *key == name)
                .map(|(_key, value)| OsString::from(*value))
        }
    }

    fn locations(platform: Platform, pairs: &[(&str, &str)]) -> Locations {
        Locations::from_environment(platform, &lookup(pairs), PathBuf::from("/work"))
    }

    #[test]
    fn linux_paths_follow_xdg_then_home() {
        let plain = locations(Platform::Linux, &[("HOME", "/home/u")]);
        assert_eq!(
            plain.user_directory,
            Some(PathBuf::from("/home/u/.config/adb-sync-rs"))
        );
        assert_eq!(
            plain.system_directory,
            Some(PathBuf::from("/etc/adb-sync-rs"))
        );

        let xdg = locations(
            Platform::Linux,
            &[("HOME", "/home/u"), ("XDG_CONFIG_HOME", "/x")],
        );
        assert_eq!(xdg.user_directory, Some(PathBuf::from("/x/adb-sync-rs")));
    }

    #[test]
    fn macos_uses_application_support_unless_xdg_is_set() {
        let plain = locations(Platform::MacOs, &[("HOME", "/Users/u")]);
        assert_eq!(
            plain.user_directory,
            Some(PathBuf::from(
                "/Users/u/Library/Application Support/adb-sync-rs"
            ))
        );
        assert_eq!(
            plain.system_directory,
            Some(PathBuf::from("/Library/Application Support/adb-sync-rs"))
        );
        // Earlier versions used ~/.config on macOS; that stays the legacy place.
        assert_eq!(
            plain.legacy_user_directory,
            Some(PathBuf::from("/Users/u/.config/adb-sync-rs"))
        );

        let xdg = locations(
            Platform::MacOs,
            &[("HOME", "/Users/u"), ("XDG_CONFIG_HOME", "/x")],
        );
        assert_eq!(xdg.user_directory, Some(PathBuf::from("/x/adb-sync-rs")));
    }

    #[test]
    fn windows_uses_appdata_and_programdata() {
        let paths = locations(
            Platform::Windows,
            &[
                ("APPDATA", "C:/Users/u/AppData/Roaming"),
                ("PROGRAMDATA", "C:/ProgramData"),
            ],
        );
        assert_eq!(
            paths.user_directory,
            Some(PathBuf::from("C:/Users/u/AppData/Roaming/adb-sync-rs"))
        );
        assert_eq!(
            paths.system_directory,
            Some(PathBuf::from("C:/ProgramData/adb-sync-rs"))
        );

        let local = locations(Platform::Windows, &[("LOCALAPPDATA", "C:/L")]);
        assert_eq!(
            local.user_directory,
            Some(PathBuf::from("C:/L/adb-sync-rs"))
        );
        assert_eq!(local.system_directory, None);
    }

    #[test]
    fn empty_variables_count_as_unset() {
        let paths = locations(
            Platform::Linux,
            &[("HOME", "/home/u"), ("XDG_CONFIG_HOME", "")],
        );
        assert_eq!(
            paths.user_directory,
            Some(PathBuf::from("/home/u/.config/adb-sync-rs"))
        );
        assert_eq!(locations(Platform::Linux, &[]).user_directory, None);
    }

    #[test]
    fn merging_lets_the_higher_scalar_win_and_adds_lists_lower_first() {
        let lower: FileConfig = toml::from_str(
            "[adb]\nbackend = \"native\"\naddress = \"low\"\nexternal-flags = [\"a\"]\nexternal-options = [[\"s\", \"1\"]]\n[logging]\nlevel = \"minimal\"\n",
        )
        .unwrap();
        let higher: FileConfig = toml::from_str(
            "[adb]\nbackend = \"auto\"\nexternal-flags = [\"b\"]\nexternal-options = [[\"t\", \"2\"]]\n",
        )
        .unwrap();

        let merged = lower.merged_with(higher);

        assert_eq!(merged.adb.backend, Some(AdbBackendKind::Auto));
        assert_eq!(
            merged.adb.address.as_deref(),
            Some("low"),
            "unset keeps the lower value"
        );
        assert_eq!(merged.adb.external_flags, ["a", "b"]);
        assert_eq!(
            merged.adb.external_options,
            [
                ["s".to_owned(), "1".to_owned()],
                ["t".to_owned(), "2".to_owned()]
            ]
        );
        assert_eq!(merged.logging.level, Some(LogLevel::Minimal));
    }

    fn write(directory: &Path, name: &str, contents: &str) {
        std::fs::create_dir_all(directory).unwrap();
        std::fs::write(directory.join(name), contents).unwrap();
    }

    fn layered_locations(root: &Path) -> Locations {
        Locations {
            system_directory: Some(root.join("system")),
            user_directory: Some(root.join("user")),
            working_directory: root.join("work"),
            legacy_user_directory: Some(root.join("legacy")),
        }
    }

    #[test]
    fn layers_apply_in_the_documented_order() {
        let root = tempfile::tempdir().unwrap();
        let places = layered_locations(root.path());
        // Every layer sets `address`, so the survivor shows which layer won;
        // `encoding` is set by one layer only and must survive underneath.
        write(
            &root.path().join("system"),
            "adbsync_config.toml",
            "[adb]\naddress = \"system\"\nencoding = \"EUC-KR\"\n",
        );
        write(
            &root.path().join("user"),
            "adbsync_config.toml",
            "[adb]\naddress = \"user\"\n",
        );
        write(
            &root.path().join("user"),
            "adbsync_config_dev.toml",
            "[adb]\naddress = \"dev\"\n",
        );
        write(
            &root.path().join("work"),
            "adbsync_config_local.toml",
            "[adb]\naddress = \"local\"\n",
        );

        let all = load_layered(&places, Some("dev")).unwrap().config.adb;
        assert_eq!(all.address.as_deref(), Some("local"));
        assert_eq!(all.encoding.as_deref(), Some("EUC-KR"));

        std::fs::remove_file(root.path().join("work/adbsync_config_local.toml")).unwrap();
        let without_local = load_layered(&places, Some("dev")).unwrap().config.adb;
        assert_eq!(without_local.address.as_deref(), Some("dev"));

        let no_environment = load_layered(&places, None).unwrap().config.adb;
        assert_eq!(no_environment.address.as_deref(), Some("user"));

        std::fs::remove_file(root.path().join("user/adbsync_config.toml")).unwrap();
        let system_only = load_layered(&places, None).unwrap().config.adb;
        assert_eq!(system_only.address.as_deref(), Some("system"));
    }

    #[test]
    fn an_old_file_is_below_every_new_file_and_warns_with_the_new_name() {
        let root = tempfile::tempdir().unwrap();
        let places = layered_locations(root.path());
        write(
            &root.path().join("work"),
            ".adbsync.toml",
            "[adb]\naddress = \"old\"\nencoding = \"old\"\n",
        );
        write(
            &root.path().join("user"),
            "adbsync_config.toml",
            "[adb]\naddress = \"new\"\n",
        );

        let loaded = load_layered(&places, None).unwrap();

        assert_eq!(loaded.config.adb.address.as_deref(), Some("new"));
        assert_eq!(loaded.config.adb.encoding.as_deref(), Some("old"));
        assert_eq!(loaded.warnings.len(), 1);
        assert!(
            loaded.warnings[0].contains(".adbsync.toml"),
            "{:?}",
            loaded.warnings
        );
        assert!(
            loaded.warnings[0].contains("adbsync_config_local.toml"),
            "{:?}",
            loaded.warnings
        );
    }

    #[test]
    fn only_the_first_old_file_is_read() {
        let root = tempfile::tempdir().unwrap();
        let places = layered_locations(root.path());
        write(
            &root.path().join("work"),
            "adbsync.toml",
            "[adb]\naddress = \"first\"\n",
        );
        write(
            &root.path().join("work"),
            ".adbsync.toml",
            "[adb]\naddress = \"second\"\n",
        );
        write(
            &root.path().join("legacy"),
            "config.toml",
            "[adb]\naddress = \"third\"\n",
        );

        let loaded = load_layered(&places, None).unwrap();

        assert_eq!(loaded.config.adb.address.as_deref(), Some("first"));
        assert_eq!(loaded.warnings.len(), 1);
    }

    #[test]
    fn no_files_means_defaults_and_no_warnings() {
        let root = tempfile::tempdir().unwrap();
        let loaded = load_layered(&layered_locations(root.path()), None).unwrap();
        assert!(loaded.warnings.is_empty());
        assert!(loaded.config.adb.address.is_none());
    }

    #[test]
    fn the_environment_selector_accepts_plain_names_only() {
        let accepted = |value: &str| selected_environment(&lookup(&[("ADBSYNC_ENV", value)]));
        assert_eq!(accepted("dev").unwrap().as_deref(), Some("dev"));
        assert_eq!(accepted("prod-eu_1").unwrap().as_deref(), Some("prod-eu_1"));
        assert_eq!(accepted("").unwrap(), None);
        for bad in ["../x", "a/b", "a.b", "a b", &"x".repeat(65)] {
            let message = accepted(bad).unwrap_err().to_string();
            assert!(message.contains("ADBSYNC_ENV"), "{message}");
            assert!(!message.contains(bad), "{message}");
        }
        assert_eq!(selected_environment(&lookup(&[])).unwrap(), None);
    }

    #[test]
    fn windows_legacy_discovery_still_honors_xdg_config_home() {
        let paths = locations(
            Platform::Windows,
            &[("XDG_CONFIG_HOME", "C:/xdg"), ("APPDATA", "C:/Roaming")],
        );
        assert_eq!(
            paths.legacy_user_directory,
            Some(PathBuf::from("C:/xdg/adb-sync-rs"))
        );
        // The new user directory also follows XDG_CONFIG_HOME.
        assert_eq!(
            paths.user_directory,
            Some(PathBuf::from("C:/xdg/adb-sync-rs"))
        );
    }

    #[test]
    fn windows_userprofile_alone_still_finds_the_legacy_directory() {
        let paths = locations(Platform::Windows, &[("USERPROFILE", "C:/Users/u")]);
        assert_eq!(paths.user_directory, None);
        assert_eq!(
            paths.legacy_user_directory,
            Some(PathBuf::from("C:/Users/u/adb-sync-rs"))
        );
    }

    #[test]
    fn an_old_user_file_is_read_even_when_there_is_no_new_user_directory() {
        let root = tempfile::tempdir().unwrap();
        let places = Locations {
            system_directory: None,
            user_directory: None,
            working_directory: root.path().join("work"),
            legacy_user_directory: Some(root.path().join("legacy")),
        };
        write(
            &root.path().join("legacy"),
            "config.toml",
            "[adb]\naddress = \"old\"\n",
        );

        let loaded = load_layered(&places, None).unwrap();

        assert_eq!(loaded.config.adb.address.as_deref(), Some("old"));
        assert_eq!(loaded.warnings.len(), 1);
        assert!(
            loaded.warnings[0].contains("XDG_CONFIG_HOME"),
            "{:?}",
            loaded.warnings
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_file_behind_an_unreachable_directory_is_an_error_not_a_skip() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let places = layered_locations(root.path());
        write(
            &root.path().join("user"),
            "adbsync_config.toml",
            "[adb]\naddress = \"x\"\n",
        );
        let directory = root.path().join("user");
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o000)).unwrap();

        let result = load_layered(&places, None);

        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o755)).unwrap();
        let error = result.unwrap_err().to_string();
        assert!(error.contains("failed to read config"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn an_old_file_behind_an_unreachable_directory_is_an_error_not_a_skip() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let places = layered_locations(root.path());
        write(
            &root.path().join("legacy"),
            "config.toml",
            "[adb]\naddress = \"x\"\n",
        );
        let directory = root.path().join("legacy");
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o000)).unwrap();

        let result = load_layered(&places, None);

        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(result.is_err());
    }
}
