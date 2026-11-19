use better_adb_sync_rs::cli::{Action, Cli, InitDestination};
use better_adb_sync_rs::config_init::{DEFAULT_CONFIG, write_default};
use better_adb_sync_rs::error::Result;
use better_adb_sync_rs::sync;
use clap::Parser;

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
        Action::InitConfig { destination, force } => {
            match destination {
                InitDestination::Stdout => print!("{DEFAULT_CONFIG}"),
                InitDestination::Path(path) => {
                    write_default(&path, force)?;
                    println!("Wrote the default configuration to {}", path.display());
                }
            }
            Ok(())
        }
    }
}
