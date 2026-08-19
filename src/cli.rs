use crate::adb::find_adb_executable;
use crate::error::Result;
use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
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

    #[arg(long = "adb-encoding", default_value = "UTF-8")]
    pub adb_encoding: String,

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

#[derive(Debug, Args)]
#[group(multiple = false)]
pub struct LoggingArgs {
    #[arg(long = "no-color")]
    pub no_color: bool,

    #[arg(short = 'v', long = "verbose", action = clap::ArgAction::Count)]
    pub verbose: u8,

    #[arg(short = 'q', long = "quiet", action = clap::ArgAction::Count)]
    pub quiet: u8,
}

#[derive(Debug, Subcommand)]
pub enum DirectionArgs {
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

#[derive(Clone, Debug)]
pub struct Config {
    pub dry_run: bool,
    pub copy_links: bool,
    pub exclude: Vec<String>,
    pub delete: bool,
    pub delete_excluded: bool,
    pub force: bool,
    pub show_progress: bool,
    pub adb_encoding: String,
    pub skip_permission_denied: bool,
    pub adb_arguments: Vec<String>,
    pub direction: Direction,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Direction {
    Push { local: String, android: String },
    Pull { android: String, local: String },
}

impl Cli {
    pub fn into_config(mut self) -> Result<Config> {
        for path in &self.exclude_from {
            let contents = std::fs::read_to_string(path)?;
            self.exclude.extend(
                contents
                    .lines()
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned),
            );
        }

        let adb_bin = match self.adb_bin {
            Some(path) => path,
            None => find_adb_executable()?,
        };
        let mut adb_arguments = vec![adb_bin.to_string_lossy().into_owned()];
        adb_arguments.extend(self.adb_flags.into_iter().map(|flag| format!("-{flag}")));
        for pair in self.adb_options.chunks_exact(2) {
            adb_arguments.push(format!("-{}", pair[0]));
            adb_arguments.push(pair[1].clone());
        }

        let direction = match self.direction {
            DirectionArgs::Push { local, android } => Direction::Push { local, android },
            DirectionArgs::Pull { android, local } => Direction::Pull { android, local },
        };

        Ok(Config {
            dry_run: self.dry_run,
            copy_links: self.copy_links,
            exclude: self.exclude,
            delete: self.delete,
            delete_excluded: self.delete_excluded,
            force: self.force,
            show_progress: self.show_progress,
            adb_encoding: self.adb_encoding,
            skip_permission_denied: self.skip_permission_denied,
            adb_arguments,
            direction,
        })
    }
}
