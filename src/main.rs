use better_adb_sync_rs::cli::{Action, Cli, InitDestination};
use better_adb_sync_rs::config_init::{DEFAULT_CONFIG, write_default};
use better_adb_sync_rs::error::Result;
use better_adb_sync_rs::self_report;
use better_adb_sync_rs::sync;
use clap::Parser;
use std::io::Write as _;

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    match Cli::parse().into_action()? {
        Action::Sync(config) => {
            better_adb_sync_rs::logging::init(config.log)?;
            for warning in &config.warnings {
                tracing::warn!("{warning}");
            }
            sync::run(&config)
        }
        Action::LibsVersion => write_stdout(self_report::libs_version()?),
        Action::Sbom => write_stdout(self_report::sbom()?),
        Action::InitConfig { destination, force } => {
            match destination {
                InitDestination::Stdout => write_stdout(DEFAULT_CONFIG)?,
                InitDestination::Path(path) => {
                    write_default(&path, force)?;
                    println!("Wrote the default configuration to {}", path.display());
                }
            }
            Ok(())
        }
    }
}

/// Writes text to standard output, adding a final newline when it has none.
/// A closed pipe (`adbsync --sbom | head`) is not an error: the reader has what
/// it wanted, so this ends quietly instead of panicking as `print!` would.
fn write_stdout(text: &str) -> Result<()> {
    let mut out = std::io::stdout().lock();
    let written = out
        .write_all(text.as_bytes())
        .and_then(|()| {
            if text.ends_with('\n') {
                Ok(())
            } else {
                out.write_all(b"\n")
            }
        })
        .and_then(|()| out.flush());
    match written {
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        other => other.map_err(Into::into),
    }
}
