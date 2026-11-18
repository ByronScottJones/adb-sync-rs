//! Log level selection and the `tracing` subscriber.
//!
//! Logs go to standard error, so standard output stays free for program
//! results. The level comes from, in order: `--log-level`, `-v` or `-q`, the
//! `ADBSYNC_LOG` environment variable, the `[logging]` table of the config
//! file, then the default.

use crate::error::{Error, Result};
use clap::ValueEnum;
use serde::Deserialize;
use std::ffi::OsStr;
use tracing_subscriber::EnvFilter;

/// The environment variable that selects the log level.
pub const LOG_LEVEL_VARIABLE: &str = "ADBSYNC_LOG";

/// How much the program reports about itself.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum LogLevel {
    /// Nothing is logged. Failures still print `error: <message>` and exit 1.
    None,
    /// Warnings only, such as skipped files.
    Minimal,
    /// The trees, the planned actions, and warnings. This is the default.
    #[default]
    Normal,
    /// Everything in `normal`, plus debug detail.
    Verbose,
}

impl LogLevel {
    /// The `tracing` filter directive that implements the level.
    const fn filter(self) -> &'static str {
        match self {
            Self::None => "off",
            Self::Minimal => "warn",
            Self::Normal => "info",
            Self::Verbose => "debug",
        }
    }

    /// The level that `-v` and `-q` request, if either was given.
    ///
    /// `-v` is `verbose`, `-q` is `minimal`, and `-qq` or more is `none`.
    #[must_use]
    pub const fn from_counts(verbose: u8, quiet: u8) -> Option<Self> {
        if quiet >= 2 {
            Some(Self::None)
        } else if quiet == 1 {
            Some(Self::Minimal)
        } else if verbose >= 1 {
            Some(Self::Verbose)
        } else {
            None
        }
    }
}

/// The resolved logging choices.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LogSettings {
    /// How much to log.
    pub level: LogLevel,
    /// Whether to colorize output with ANSI escapes.
    pub color: bool,
}

/// Picks the log level from the sources in precedence order.
///
/// # Errors
///
/// Returns an error when `environment` is not a level name.
pub fn resolve_level(
    requested: Option<LogLevel>,
    environment: Option<&OsStr>,
    file: Option<LogLevel>,
) -> Result<LogLevel> {
    if let Some(level) = requested {
        return Ok(level);
    }
    if let Some(value) = environment.filter(|value| !value.is_empty()) {
        // A value that is not valid Unicode is an invalid level, not an unset
        // variable, and neither case echoes the value.
        return value
            .to_str()
            .and_then(|text| LogLevel::from_str(text, true).ok())
            .ok_or_else(|| {
                Error::Message(format!(
                    "{LOG_LEVEL_VARIABLE} must be one of: none, minimal, normal, verbose"
                ))
            });
    }
    Ok(file.unwrap_or_default())
}

/// Decides whether to use color.
///
/// Color is off when `--no-color` is given, when `NO_COLOR` is set to a
/// non-empty value, when `TERM` is `dumb`, or when standard error is not a
/// terminal.
#[must_use]
pub fn color_enabled(
    no_color_flag: bool,
    no_color_variable: Option<&OsStr>,
    term: Option<&OsStr>,
    stderr_is_terminal: bool,
) -> bool {
    let no_color_requested = no_color_variable.is_some_and(|value| !value.is_empty());
    let dumb_terminal = term.is_some_and(|value| value == "dumb");
    stderr_is_terminal && !no_color_flag && !no_color_requested && !dumb_terminal
}

/// Installs the global `tracing` subscriber.
///
/// # Errors
///
/// Returns an error when a global subscriber is already installed.
pub fn init(settings: LogSettings) -> Result<()> {
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new(settings.level.filter()))
        .with_writer(std::io::stderr)
        .with_ansi(settings.color)
        .without_time()
        .with_target(false)
        .finish();

    tracing::subscriber::set_global_default(subscriber)
        .map_err(|error| Error::Message(format!("failed to initialize logging: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::none(LogLevel::None, "off")]
    #[case::minimal(LogLevel::Minimal, "warn")]
    #[case::normal(LogLevel::Normal, "info")]
    #[case::verbose(LogLevel::Verbose, "debug")]
    fn each_level_has_a_filter(#[case] level: LogLevel, #[case] filter: &str) {
        assert_eq!(level.filter(), filter);
    }

    #[rstest]
    #[case::nothing(0, 0, None)]
    #[case::verbose(1, 0, Some(LogLevel::Verbose))]
    #[case::verbose_twice(2, 0, Some(LogLevel::Verbose))]
    #[case::quiet(0, 1, Some(LogLevel::Minimal))]
    #[case::quiet_twice(0, 2, Some(LogLevel::None))]
    #[case::quiet_many(0, 9, Some(LogLevel::None))]
    fn counts_map_to_levels(
        #[case] verbose: u8,
        #[case] quiet: u8,
        #[case] want: Option<LogLevel>,
    ) {
        assert_eq!(LogLevel::from_counts(verbose, quiet), want);
    }

    #[cfg(unix)]
    #[test]
    fn a_non_unicode_environment_value_is_an_invalid_level() {
        use std::os::unix::ffi::OsStrExt;
        let value = OsStr::from_bytes(b"loud\xff-secret");
        let error = resolve_level(None, Some(value), Some(LogLevel::Minimal)).unwrap_err();
        assert!(error.to_string().contains("ADBSYNC_LOG"));
        assert!(!error.to_string().contains("secret"));
        assert_eq!(
            resolve_level(Some(LogLevel::None), Some(value), None).unwrap(),
            LogLevel::None
        );
    }

    #[test]
    fn the_default_level_is_normal() {
        assert_eq!(resolve_level(None, None, None).unwrap(), LogLevel::Normal);
    }

    #[test]
    fn the_command_line_beats_the_environment_and_the_file() {
        let level = resolve_level(
            Some(LogLevel::None),
            Some(OsStr::new("verbose")),
            Some(LogLevel::Minimal),
        );
        assert_eq!(level.unwrap(), LogLevel::None);
    }

    #[test]
    fn the_environment_beats_the_file() {
        let level = resolve_level(None, Some(OsStr::new("verbose")), Some(LogLevel::Minimal));
        assert_eq!(level.unwrap(), LogLevel::Verbose);
    }

    #[test]
    fn the_file_beats_the_default() {
        let level = resolve_level(None, None, Some(LogLevel::Minimal));
        assert_eq!(level.unwrap(), LogLevel::Minimal);
    }

    #[test]
    fn an_empty_environment_value_is_ignored() {
        let level = resolve_level(None, Some(OsStr::new("")), Some(LogLevel::Minimal));
        assert_eq!(level.unwrap(), LogLevel::Minimal);
    }

    #[test]
    fn environment_levels_are_case_insensitive() {
        assert_eq!(
            resolve_level(None, Some(OsStr::new("VERBOSE")), None).unwrap(),
            LogLevel::Verbose
        );
    }

    #[test]
    fn a_bad_environment_value_is_an_error_that_does_not_echo_it() {
        let error = resolve_level(None, Some(OsStr::new("loud-secret")), None).unwrap_err();
        let message = error.to_string();
        assert!(message.contains("ADBSYNC_LOG"));
        assert!(!message.contains("loud-secret"));
    }

    #[rstest]
    #[case::terminal(false, None, Some("xterm"), true, true)]
    #[case::no_term_variable(false, None, None, true, true)]
    #[case::flag(true, None, Some("xterm"), true, false)]
    #[case::no_color_variable(false, Some("1"), Some("xterm"), true, false)]
    #[case::empty_no_color_variable_is_ignored(false, Some(""), Some("xterm"), true, true)]
    #[case::dumb_terminal(false, None, Some("dumb"), true, false)]
    #[case::not_a_terminal(false, None, Some("xterm"), false, false)]
    fn color_follows_the_rules(
        #[case] flag: bool,
        #[case] no_color: Option<&str>,
        #[case] term: Option<&str>,
        #[case] terminal: bool,
        #[case] want: bool,
    ) {
        let enabled = color_enabled(
            flag,
            no_color.map(OsStr::new),
            term.map(OsStr::new),
            terminal,
        );
        assert_eq!(enabled, want);
    }
}
