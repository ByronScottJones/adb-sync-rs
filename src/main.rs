use better_adb_sync_rs::cli::Cli;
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
    let cli = Cli::parse();
    better_adb_sync_rs::logging::init(&cli.logging)?;
    sync::run(&cli.into_config()?)
}
