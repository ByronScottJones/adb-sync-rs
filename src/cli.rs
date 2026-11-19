use crate::adb::{
    AdbBackendKind, AdbRuntimeConfig, AdbTransportKind, find_adb_executable, is_known_encoding,
};
use crate::config_file::{Locations, load_config};
use crate::config_init::default_destination;
use crate::error::{Error, Result};
use crate::logging::{LOG_LEVEL_VARIABLE, LogLevel, LogSettings, color_enabled, resolve_level};
use clap::{Args, Parser, Subcommand};
use std::io::IsTerminal;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one boolean per command line flag"
)]
#[command(
    name = "adbsync",
    version,
    about = "Sync files between a computer and an Android device"
)]
pub struct Cli {
    #[command(flatten)]
    pub logging: LoggingArgs,

    #[arg(short = 'n', long = "dry-run")]
    pub dry_run: bool,

    #[arg(short = 'L', long = "copy-links")]
    pub copy_links: bool,

    #[arg(long = "exclude")]
    pub exclude: Vec<String>,

    #[arg(long = "exclude-from", value_name = "EXCLUDE_FROM")]
    pub exclude_from: Vec<PathBuf>,

    #[arg(long = "del")]
    pub delete: bool,

    #[arg(long = "delete-excluded")]
    pub delete_excluded: bool,

    #[arg(long = "force")]
    pub force: bool,

    #[arg(long = "show-progress")]
    pub show_progress: bool,

    #[arg(long = "config", value_name = "CONFIG")]
    pub config: Option<PathBuf>,

    #[arg(long = "adb-backend", value_enum)]
    pub adb_backend: Option<AdbBackendKind>,

    #[arg(long = "adb-transport", value_enum)]
    pub adb_transport: Option<AdbTransportKind>,

    #[arg(long = "adb-address", value_name = "HOST:PORT")]
    pub adb_address: Option<String>,

    #[arg(long = "adb-private-key", value_name = "PRIVATE_KEY")]
    pub adb_private_key: Option<PathBuf>,

    #[arg(long = "adb-usb-vendor-id", value_parser = parse_u16_maybe_hex)]
    pub adb_usb_vendor_id: Option<u16>,

    #[arg(long = "adb-usb-product-id", value_parser = parse_u16_maybe_hex)]
    pub adb_usb_product_id: Option<u16>,

    #[arg(long = "no-adb-fallback")]
    pub no_adb_fallback: bool,

    #[arg(long = "adb-encoding")]
    pub adb_encoding: Option<String>,

    #[arg(long = "skip-permission-denied")]
    pub skip_permission_denied: bool,

    #[arg(long = "adb-bin")]
    pub adb_bin: Option<PathBuf>,

    #[arg(long = "adb-flag", value_name = "ADB_FLAG")]
    pub adb_flags: Vec<String>,

    #[arg(long = "adb-option", value_names = ["OPTION", "VALUE"], num_args = 2)]
    pub adb_options: Vec<String>,

    #[command(subcommand)]
    pub direction: DirectionArgs,
}

/// Options that control logging. `--log-level`, `-v`, and `-q` each choose
/// the level, so at most one may be given; `--no-color` works with any of them.
#[derive(Debug, Args)]
pub struct LoggingArgs {
    #[arg(
        long = "log-level",
        value_enum,
        value_name = "LEVEL",
        conflicts_with_all = ["verbose", "quiet"],
        help = "Log level: none, minimal, normal (default), or verbose"
    )]
    pub log_level: Option<LogLevel>,

    #[arg(long = "no-color", help = "Disable ANSI color in logs")]
    pub no_color: bool,

    #[arg(
        short = 'v',
        long = "verbose",
        action = clap::ArgAction::Count,
        conflicts_with = "quiet",
        help = "Same as --log-level verbose"
    )]
    pub verbose: u8,

    #[arg(
        short = 'q',
        long = "quiet",
        action = clap::ArgAction::Count,
        help = "Same as --log-level minimal; repeat (-qq) for none"
    )]
    pub quiet: u8,
}

impl LoggingArgs {
    /// The level the command line asked for, if any.
    #[must_use]
    pub fn requested_level(&self) -> Option<LogLevel> {
        self.log_level
            .or_else(|| LogLevel::from_counts(self.verbose, self.quiet))
    }
}

#[derive(Debug, Subcommand)]
pub enum DirectionArgs {
    #[command(
        name = "libs-version",
        long_flag = "libs-version",
        about = "Print the libraries this program was built with, then exit"
    )]
    LibsVersion,
    #[command(
        name = "sbom",
        long_flag = "sbom",
        about = "Print the CycloneDX software bill of materials, then exit"
    )]
    Sbom,
    #[command(about = "Work with the configuration file")]
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    #[command(about = "Push from computer to phone")]
    Push {
        #[arg(value_name = "LOCAL")]
        local: String,
        #[arg(value_name = "ANDROID")]
        android: String,
    },
    #[command(about = "Pull from phone to computer")]
    Pull {
        #[arg(value_name = "ANDROID")]
        android: String,
        #[arg(value_name = "LOCAL")]
        local: String,
    },
}

/// What `adbsync config` can do.
#[derive(Debug, Subcommand)]
pub enum ConfigAction {
    #[command(about = "Write a default configuration file with every setting commented out")]
    Init {
        #[arg(
            long = "stdout",
            conflicts_with_all = ["path", "force"],
            help = "Print the file instead of writing it"
        )]
        stdout: bool,
        #[arg(
            long = "path",
            value_name = "FILE",
            help = "Write here instead of the user configuration directory"
        )]
        path: Option<PathBuf>,
        #[arg(long = "force", help = "Replace the file if it exists")]
        force: bool,
    },
}

/// What a command line asks the program to do.
#[derive(Debug)]
pub enum Action {
    /// Sync, with everything resolved. Boxed because it is much larger.
    Sync(Box<Config>),
    /// Write (or print) the default configuration file.
    InitConfig {
        destination: InitDestination,
        force: bool,
    },
    /// Print the libraries the program was built with, then exit.
    LibsVersion,
    /// Print the software bill of materials, then exit.
    Sbom,
}

/// Where `config init` puts the default file.
#[derive(Debug, Eq, PartialEq)]
pub enum InitDestination {
    Stdout,
    Path(PathBuf),
}

#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one boolean per command line flag"
)]
pub struct Config {
    pub dry_run: bool,
    pub copy_links: bool,
    pub exclude: Vec<String>,
    pub delete: bool,
    pub delete_excluded: bool,
    pub force: bool,
    pub show_progress: bool,
    pub skip_permission_denied: bool,
    pub adb: AdbRuntimeConfig,
    pub direction: Direction,
    pub log: LogSettings,
    /// Notices from reading the config, logged once logging has started.
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Direction {
    Push { local: String, android: String },
    Pull { android: String, local: String },
}

impl Cli {
    /// Works out what to do: a `config` command, or a sync with the command
    /// line merged over the configuration.
    ///
    /// # Errors
    ///
    /// Returns an error when the config cannot be read or is invalid, when an
    /// exclude file cannot be read, when USB ids are not given as a pair, or
    /// when `adb` cannot be found for the external backend.
    pub fn into_action(self) -> Result<Action> {
        match self.direction {
            DirectionArgs::LibsVersion => return Ok(Action::LibsVersion),
            DirectionArgs::Sbom => return Ok(Action::Sbom),
            _ => {}
        }
        if let DirectionArgs::Config { action } = self.direction {
            let ConfigAction::Init {
                stdout,
                path,
                force,
            } = action;
            let destination = if stdout {
                InitDestination::Stdout
            } else if let Some(path) = path {
                InitDestination::Path(path)
            } else {
                InitDestination::Path(default_destination(&Locations::current())?)
            };
            return Ok(Action::InitConfig { destination, force });
        }
        self.into_config()
            .map(|config| Action::Sync(Box::new(config)))
    }

    fn into_config(mut self) -> Result<Config> {
        let loaded = load_config(self.config.as_deref())?;
        let adb_file = loaded.config.adb;
        let log = resolve_log_settings(&self.logging, loaded.config.logging.level)?;
        let warnings = loaded.warnings;

        for path in &self.exclude_from {
            let contents = std::fs::read_to_string(path)?;
            self.exclude.extend(
                contents
                    .lines()
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned),
            );
        }

        let adb_backend = self
            .adb_backend
            .or(adb_file.backend)
            .unwrap_or(AdbBackendKind::External);
        let adb_transport = self
            .adb_transport
            .or(adb_file.transport)
            .unwrap_or(AdbTransportKind::Auto);
        let usb_vendor_id = self.adb_usb_vendor_id.or(adb_file.usb_vendor_id);
        let usb_product_id = self.adb_usb_product_id.or(adb_file.usb_product_id);
        ensure_usb_id_pair(usb_vendor_id, usb_product_id)?;
        let fallback_external = if self.no_adb_fallback {
            false
        } else {
            adb_file.fallback_external.unwrap_or(true)
        };
        let external_arguments =
            if matches!(adb_backend, AdbBackendKind::External) || fallback_external {
                Some(build_external_adb_arguments(
                    self.adb_bin.or(adb_file.external_bin),
                    adb_file.external_flags,
                    self.adb_flags,
                    adb_file.external_options,
                    &self.adb_options,
                )?)
            } else {
                None
            };

        let external_encoding = self
            .adb_encoding
            .or(adb_file.encoding)
            .unwrap_or_else(|| "UTF-8".to_owned());
        if !is_known_encoding(&external_encoding) {
            // Whichever source gave it, the value is not echoed.
            return Err(Error::AdbConfig(
                "the adb output encoding is not a known encoding label; use a label such as UTF-8"
                    .to_owned(),
            ));
        }

        let adb = AdbRuntimeConfig {
            backend: adb_backend,
            transport: adb_transport,
            address: self.adb_address.or(adb_file.address),
            private_key: self.adb_private_key.or(adb_file.private_key),
            usb_vendor_id,
            usb_product_id,
            fallback_external,
            external_arguments,
            external_encoding,
        };

        let direction = match self.direction {
            DirectionArgs::Push { local, android } => Direction::Push { local, android },
            DirectionArgs::Pull { android, local } => Direction::Pull { android, local },
            DirectionArgs::Config { .. } | DirectionArgs::LibsVersion | DirectionArgs::Sbom => {
                unreachable!("handled by into_action")
            }
        };

        Ok(Config {
            dry_run: self.dry_run,
            copy_links: self.copy_links,
            exclude: self.exclude,
            delete: self.delete,
            delete_excluded: self.delete_excluded,
            force: self.force,
            show_progress: self.show_progress,
            skip_permission_denied: self.skip_permission_denied,
            adb,
            direction,
            log,
            warnings,
        })
    }
}

fn resolve_log_settings(
    logging: &LoggingArgs,
    file_level: Option<LogLevel>,
) -> Result<LogSettings> {
    let environment = std::env::var_os(LOG_LEVEL_VARIABLE);
    let level = resolve_level(
        logging.requested_level(),
        environment.as_deref(),
        file_level,
    )?;
    let color = color_enabled(
        logging.no_color,
        std::env::var_os("NO_COLOR").as_deref(),
        std::env::var_os("TERM").as_deref(),
        std::io::stderr().is_terminal(),
    );
    Ok(LogSettings { level, color })
}

fn build_external_adb_arguments(
    adb_bin: Option<PathBuf>,
    file_flags: Vec<String>,
    cli_flags: Vec<String>,
    file_options: Vec<[String; 2]>,
    cli_options: &[String],
) -> Result<Vec<String>> {
    let adb_bin = match adb_bin {
        Some(path) => path,
        None => find_adb_executable()?,
    };
    let mut adb_arguments = vec![adb_bin.to_string_lossy().into_owned()];
    adb_arguments.extend(file_flags.into_iter().map(|flag| format!("-{flag}")));
    adb_arguments.extend(cli_flags.into_iter().map(|flag| format!("-{flag}")));
    for pair in file_options {
        adb_arguments.push(format!("-{}", pair[0]));
        adb_arguments.push(pair[1].clone());
    }
    for [option, value] in cli_options.as_chunks::<2>().0 {
        adb_arguments.push(format!("-{option}"));
        adb_arguments.push(value.clone());
    }
    Ok(adb_arguments)
}

pub(crate) fn parse_u16_maybe_hex(value: &str) -> std::result::Result<u16, String> {
    let value = value.trim();
    let parsed = if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u16::from_str_radix(hex, 16)
    } else {
        value.parse()
    };
    parsed.map_err(|error| format!("invalid u16 value {value:?}: {error}"))
}

fn ensure_usb_id_pair(vendor_id: Option<u16>, product_id: Option<u16>) -> Result<()> {
    if vendor_id.is_some() == product_id.is_some() {
        Ok(())
    } else {
        Err(Error::AdbConfig(
            "USB vendor and product IDs must be supplied together".to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_decimal_and_hex_usb_ids() {
        assert_eq!(parse_u16_maybe_hex("1256").unwrap(), 1256);
        assert_eq!(parse_u16_maybe_hex("0x04e8").unwrap(), 0x04e8);
        assert_eq!(parse_u16_maybe_hex("0X6860").unwrap(), 0x6860);
    }

    #[test]
    fn requires_usb_ids_as_pair() {
        assert!(ensure_usb_id_pair(Some(0x04e8), Some(0x6860)).is_ok());
        assert!(ensure_usb_id_pair(None, None).is_ok());
        assert!(ensure_usb_id_pair(Some(0x04e8), None).is_err());
        assert!(ensure_usb_id_pair(None, Some(0x6860)).is_err());
    }
}
