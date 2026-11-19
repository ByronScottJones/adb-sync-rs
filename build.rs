//! Writes the text the binary reports about itself, to be embedded with
//! `include_str!` (`src/self_report.rs`):
//!
//! - `libs-version.txt`: what `make libs-version` prints, from `cargo tree`.
//! - `bom.json`: the `CycloneDX` SBOM. `cargo-cyclonedx` writes it when it is
//!   installed; otherwise this script says so and generates a minimal one
//!   itself. `ADBSYNC_SBOM` overrides that: `minimal` always generates the
//!   minimal one and `full` fails the build without `cargo-cyclonedx`.
//!
//! The logic that can be tested without a build is in `build_support.rs`.

#[path = "build_support.rs"]
mod support;

use std::path::{Path, PathBuf};
use std::process::Command;
use support::{FALLBACK_WARNING, Mode, Plan};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build_support.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-env-changed=ADBSYNC_SBOM");

    if let Err(message) = run() {
        println!("cargo:warning=build.rs: {message}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let out_dir = PathBuf::from(env("OUT_DIR")?);
    let manifest_dir = PathBuf::from(env("CARGO_MANIFEST_DIR")?);
    let mode = support::parse_mode(std::env::var("ADBSYNC_SBOM").ok().as_deref())?;

    let libs = cargo_tree(&manifest_dir);
    let libs_text = match &libs {
        Ok(tree) => support::format_libs(tree),
        Err(message) => {
            if mode == Mode::Full {
                return Err(format!("cannot list the dependencies: {message}"));
            }
            println!(
                "cargo:warning=cannot list the dependencies ({message}); --libs-version will say so"
            );
            String::new()
        }
    };
    write(&out_dir.join("libs-version.txt"), &libs_text)?;

    let sbom = match support::plan(mode, cyclonedx_available()) {
        Plan::Full => run_cyclonedx(&manifest_dir)?,
        Plan::Minimal { warn } => {
            if warn {
                println!("cargo:warning={FALLBACK_WARNING}");
            }
            if libs_text.is_empty() {
                String::new()
            } else {
                support::minimal_sbom(
                    &env("CARGO_PKG_NAME")?,
                    &env("CARGO_PKG_VERSION")?,
                    &support::parse_libs(&libs_text),
                )
            }
        }
        Plan::Fail => {
            return Err(
                "ADBSYNC_SBOM=full needs cargo-cyclonedx; run `make sbom/install`".to_owned(),
            );
        }
    };
    write(&out_dir.join("bom.json"), &sbom)
}

fn env(name: &str) -> Result<String, String> {
    std::env::var(name).map_err(|_missing| format!("{name} is not set"))
}

fn write(path: &Path, contents: &str) -> Result<(), String> {
    std::fs::write(path, contents)
        .map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// The cargo to run: the one that is running this build.
fn cargo() -> Command {
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    // The lock file is already resolved, so nothing here needs the network.
    command.env("CARGO_NET_OFFLINE", "true");
    command
}

fn cargo_tree(manifest_dir: &Path) -> Result<String, String> {
    let output = cargo()
        .args([
            "tree",
            "--prefix",
            "none",
            "--edges",
            "normal",
            "--format",
            "{p}",
            "--color",
            "never",
            "--offline",
        ])
        .current_dir(manifest_dir)
        .output()
        .map_err(|error| format!("cannot run cargo tree: {error}"))?;
    if !output.status.success() {
        return Err(format!("cargo tree failed with {}", output.status));
    }
    String::from_utf8(output.stdout).map_err(|_not_utf8| "cargo tree printed non-UTF-8".to_owned())
}

fn cyclonedx_available() -> bool {
    cargo()
        .args(["cyclonedx", "--version"])
        .output()
        .is_ok_and(|output| output.status.success())
}

/// Runs `cargo-cyclonedx` as `scripts/sbom.sh` does, and returns the document.
/// The tool writes next to `Cargo.toml`, so the file gets a name of its own and
/// is removed again, which leaves the source tree as it was.
fn run_cyclonedx(manifest_dir: &Path) -> Result<String, String> {
    let name = format!("adbsync-sbom-{}", std::process::id());
    let file = manifest_dir.join(format!("{name}.json"));
    let status = cargo()
        .args([
            "cyclonedx",
            "--format",
            "json",
            "--spec-version",
            "1.5",
            "--no-build-deps",
            "--quiet",
            "--override-filename",
            &name,
        ])
        .current_dir(manifest_dir)
        .status()
        .map_err(|error| format!("cannot run cargo cyclonedx: {error}"))?;
    let contents = std::fs::read_to_string(&file);
    let _ignored = std::fs::remove_file(&file);
    if !status.success() {
        return Err(format!("cargo cyclonedx failed with {status}"));
    }
    contents.map_err(|error| format!("cargo cyclonedx wrote no SBOM: {error}"))
}
