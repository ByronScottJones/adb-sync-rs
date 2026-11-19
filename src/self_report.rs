//! What the binary reports about itself (`--libs-version` and `--sbom`),
//! written by `build.rs` and embedded at build time, so no tool is needed to
//! read it at run time.

use crate::error::{Error, Result};

/// The libraries the binary was built with, as `make libs-version` prints them.
/// Empty when `build.rs` could not list them.
const LIBS_VERSION: &str = include_str!(concat!(env!("OUT_DIR"), "/libs-version.txt"));

/// The `CycloneDX` SBOM: from `cargo-cyclonedx` when the build had it, otherwise
/// the minimal one `build.rs` generates (it says so in a property). Empty when
/// `build.rs` could not make either.
const SBOM: &str = include_str!(concat!(env!("OUT_DIR"), "/bom.json"));

/// The text of `--libs-version`.
///
/// # Errors
///
/// Returns an error when the build could not list the dependencies.
pub fn libs_version() -> Result<&'static str> {
    available(LIBS_VERSION, "the list of libraries")
}

/// The text of `--sbom`.
///
/// # Errors
///
/// Returns an error when the build could not make an SBOM.
pub fn sbom() -> Result<&'static str> {
    available(SBOM, "the SBOM")
}

fn available(text: &'static str, what: &str) -> Result<&'static str> {
    if text.is_empty() {
        Err(Error::Message(format!(
            "{what} was not available when this binary was built; rebuild with cargo and cargo tree installed"
        )))
    } else {
        Ok(text)
    }
}
