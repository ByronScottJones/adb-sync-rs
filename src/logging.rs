use crate::cli::LoggingArgs;
use crate::error::{Error, Result};
use tracing_subscriber::EnvFilter;

/// Installs the global `tracing` subscriber for the selected verbosity.
///
/// # Errors
///
/// Returns an error when a global subscriber is already installed.
pub fn init(args: &LoggingArgs) -> Result<()> {
    let level = if args.quiet >= 4 {
        "off"
    } else if args.quiet >= 2 {
        "error"
    } else if args.quiet >= 1 {
        "warn"
    } else if args.verbose >= 1 {
        "debug"
    } else {
        "info"
    };

    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new(level))
        .with_ansi(!args.no_color)
        .without_time()
        .with_target(false)
        .finish();

    tracing::subscriber::set_global_default(subscriber)
        .map_err(|error| Error::Message(format!("failed to initialize logging: {error}")))
}
