//! Logic shared by `build.rs` and the unit tests, so it can be tested without
//! running a build. `build.rs` includes this file with `#[path]`; `src/lib.rs`
//! includes it under `cfg(test)`.
//!
//! The binary reports its own dependencies (`--libs-version`) and software bill
//! of materials (`--sbom`), both written at build time and embedded with
//! `include_str!` (`ENGINEERING.md` 3.6).

// Each of `build.rs` and the tests uses only part of this file.
#![allow(dead_code)]

use std::fmt::Write as _;

/// How `build.rs` should get the SBOM, chosen by the `ADBSYNC_SBOM` variable.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// Use `cargo-cyclonedx` when it is installed, and otherwise fall back to
    /// the minimal SBOM with a warning. The default.
    Auto,
    /// Always generate the minimal SBOM, even when `cargo-cyclonedx` exists.
    Minimal,
    /// Require `cargo-cyclonedx`; the build fails without it. Release packaging
    /// uses this so a shipped binary always carries the full SBOM.
    Full,
}

/// What `build.rs` does, given the mode and whether the tool is installed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Plan {
    /// Run `cargo-cyclonedx` and embed its output.
    Full,
    /// Generate the minimal SBOM; `warn` says to tell the builder why.
    Minimal { warn: bool },
    /// Stop the build: the full SBOM was required and cannot be made.
    Fail,
}

/// Reads `ADBSYNC_SBOM`: empty or `auto`, `minimal`, or `full`.
///
/// # Errors
///
/// Returns a message when the value is none of those.
pub fn parse_mode(value: Option<&str>) -> Result<Mode, String> {
    match value.map(str::trim) {
        None | Some("" | "auto") => Ok(Mode::Auto),
        Some("minimal") => Ok(Mode::Minimal),
        Some("full") => Ok(Mode::Full),
        Some(_) => Err("ADBSYNC_SBOM must be auto, minimal, or full".to_owned()),
    }
}

/// Chooses what to do.
#[must_use]
pub const fn plan(mode: Mode, tool_available: bool) -> Plan {
    match (mode, tool_available) {
        (Mode::Minimal, _) => Plan::Minimal { warn: false },
        (Mode::Auto | Mode::Full, true) => Plan::Full,
        (Mode::Auto, false) => Plan::Minimal { warn: true },
        (Mode::Full, false) => Plan::Fail,
    }
}

/// The warning printed when `cargo-cyclonedx` is missing and the build falls
/// back to the minimal SBOM.
pub const FALLBACK_WARNING: &str = "cargo-cyclonedx is not installed, so the binary embeds a minimal SBOM that build.rs generates itself: a subset of `make sbom` with names and versions only. Run `make sbom/install` and rebuild (`cargo clean -p better-adb-sync-rs`) for the full one.";

/// Turns the output of `cargo tree --prefix none --edges normal --format {p}`
/// into the text `make libs-version` prints: `name`, padding to 40 columns, then
/// `version`, sorted by byte order with duplicates removed.
///
/// The first line is the project itself and is left out. Other lines look like
/// `name v1.2.3`, `name v1.2.3 (proc-macro)`, or `name v1.2.3 (*)`.
#[must_use]
pub fn format_libs(tree_output: &str) -> String {
    let mut libraries: Vec<(String, String)> = tree_output
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let name = words.next()?;
            let version = words.next()?;
            Some((name.to_owned(), version.trim_start_matches('v').to_owned()))
        })
        .collect();
    // `LC_ALL=C sort -u` of "name<TAB>version" lines, as scripts/libs-version.sh.
    libraries.sort_by_key(|(name, version)| format!("{name}\t{version}"));
    libraries.dedup();
    let mut text = String::new();
    for (name, version) in &libraries {
        let _infallible = writeln!(text, "{name:<40} {version}");
    }
    text
}

/// Reads the `(name, version)` pairs back out of [`format_libs`] output.
#[must_use]
pub fn parse_libs(libs_text: &str) -> Vec<(String, String)> {
    libs_text
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some((words.next()?.to_owned(), words.next()?.to_owned()))
        })
        .collect()
}

/// Escapes text for a JSON string.
#[must_use]
pub fn json_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            control if u32::from(control) < 0x20 => {
                let _infallible = write!(escaped, "\\u{:04x}", u32::from(control));
            }
            other => escaped.push(other),
        }
    }
    escaped
}

/// A package URL for a Cargo crate, percent-encoding what a purl does not
/// allow (a `+` in a version, for example).
#[must_use]
pub fn purl(name: &str, version: &str) -> String {
    let encode = |text: &str| {
        text.bytes()
            .map(|byte| {
                if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_') {
                    char::from(byte).to_string()
                } else {
                    format!("%{byte:02X}")
                }
            })
            .collect::<String>()
    };
    format!("pkg:cargo/{}@{}", encode(name), encode(version))
}

/// The note stored in the minimal SBOM.
pub const MINIMAL_NOTE: &str = "Generated by build.rs from `cargo tree` because cargo-cyclonedx was not used for this build. It lists names and versions only, with no licenses, hashes, or dependency graph. Install cargo-cyclonedx (`make sbom/install`) and rebuild for the full SBOM.";

/// A `CycloneDX` 1.5 document built from the dependency list alone. It marks
/// itself as the minimal one in a property, and holds no timestamp or random
/// serial number, so the same inputs give the same document.
#[must_use]
pub fn minimal_sbom(app_name: &str, app_version: &str, libraries: &[(String, String)]) -> String {
    let application = purl(app_name, app_version);
    let components: Vec<String> = libraries
        .iter()
        .map(|(name, version)| {
            let reference = purl(name, version);
            format!(
                "    {{\"type\": \"library\", \"bom-ref\": \"{reference}\", \"name\": \"{}\", \"version\": \"{}\", \"purl\": \"{reference}\"}}",
                json_escape(name),
                json_escape(version)
            )
        })
        .collect();
    format!(
        "{{\n  \"bomFormat\": \"CycloneDX\",\n  \"specVersion\": \"1.5\",\n  \"version\": 1,\n  \"metadata\": {{\n    \"component\": {{\"type\": \"application\", \"bom-ref\": \"{application}\", \"name\": \"{}\", \"version\": \"{}\", \"purl\": \"{application}\"}},\n    \"properties\": [\n      {{\"name\": \"adbsync:sbom-source\", \"value\": \"minimal\"}},\n      {{\"name\": \"adbsync:sbom-note\", \"value\": \"{}\"}}\n    ]\n  }},\n  \"components\": [\n{}\n  ]\n}}\n",
        json_escape(app_name),
        json_escape(app_version),
        json_escape(MINIMAL_NOTE),
        components.join(",\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREE: &str = "better-adb-sync-rs v0.1.0 (/work)\nzeta v2.0.0\nalpha v1.2.3 (proc-macro)\nalpha-beta v0.1.0\nalpha v1.2.3 (*)\nzeta v1.10.0\n";

    #[test]
    fn the_mode_comes_from_the_variable() {
        assert_eq!(parse_mode(None), Ok(Mode::Auto));
        assert_eq!(parse_mode(Some("")), Ok(Mode::Auto));
        assert_eq!(parse_mode(Some("auto")), Ok(Mode::Auto));
        assert_eq!(parse_mode(Some("minimal")), Ok(Mode::Minimal));
        assert_eq!(parse_mode(Some("full")), Ok(Mode::Full));
        assert!(parse_mode(Some("loud-secret")).is_err());
        assert!(
            !parse_mode(Some("loud-secret"))
                .unwrap_err()
                .contains("loud")
        );
    }

    #[test]
    fn the_plan_follows_the_mode_and_the_tool() {
        assert_eq!(plan(Mode::Auto, true), Plan::Full);
        assert_eq!(plan(Mode::Auto, false), Plan::Minimal { warn: true });
        assert_eq!(plan(Mode::Minimal, true), Plan::Minimal { warn: false });
        assert_eq!(plan(Mode::Minimal, false), Plan::Minimal { warn: false });
        assert_eq!(plan(Mode::Full, true), Plan::Full);
        assert_eq!(plan(Mode::Full, false), Plan::Fail);
    }

    #[test]
    fn libs_are_sorted_deduplicated_and_aligned_like_the_make_target() {
        let text = format_libs(TREE);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines,
            [
                format!("{:<40} 1.2.3", "alpha"),
                format!("{:<40} 0.1.0", "alpha-beta"),
                format!("{:<40} 1.10.0", "zeta"),
                format!("{:<40} 2.0.0", "zeta"),
            ]
        );
    }

    #[test]
    fn libs_round_trip_through_the_text() {
        assert_eq!(
            parse_libs(&format_libs(TREE)),
            [
                ("alpha".to_owned(), "1.2.3".to_owned()),
                ("alpha-beta".to_owned(), "0.1.0".to_owned()),
                ("zeta".to_owned(), "1.10.0".to_owned()),
                ("zeta".to_owned(), "2.0.0".to_owned()),
            ]
        );
    }

    #[test]
    fn json_text_is_escaped() {
        assert_eq!(json_escape("a\"b\\c\nd\u{1}"), "a\\\"b\\\\c\\nd\\u0001");
    }

    #[test]
    fn purls_encode_what_they_must() {
        assert_eq!(purl("serde", "1.0.0"), "pkg:cargo/serde@1.0.0");
        assert_eq!(purl("x", "1.0.0+build.5"), "pkg:cargo/x@1.0.0%2Bbuild.5");
    }

    #[test]
    fn the_minimal_sbom_says_it_is_minimal_and_lists_every_library() {
        let libraries = parse_libs(&format_libs(TREE));
        let document = minimal_sbom("app", "0.1.0", &libraries);

        assert!(document.contains("\"bomFormat\": \"CycloneDX\""));
        assert!(document.contains("\"specVersion\": \"1.5\""));
        assert!(document.contains("\"name\": \"adbsync:sbom-source\", \"value\": \"minimal\""));
        for (name, version) in &libraries {
            assert!(document.contains(&format!("\"purl\": \"pkg:cargo/{name}@{version}\"")));
        }
        assert!(document.contains("\"purl\": \"pkg:cargo/app@0.1.0\""));
        assert!(
            !document.contains("serialNumber"),
            "no random serial number"
        );
        assert!(!document.contains("timestamp"), "no timestamp");
        assert_eq!(
            document,
            minimal_sbom("app", "0.1.0", &libraries),
            "deterministic"
        );
    }
}
