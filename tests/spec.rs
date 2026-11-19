//! Tests that keep `ENGINEERING.md` true.
//!
//! Where the specification quotes the code literally (dependency versions,
//! command line options, error messages, the pinned toolchain), these tests
//! read the specification and fail when the quoted text drifts from the code.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers may panic on setup failures"
)]

use assert_cmd::cargo::cargo_bin_cmd;
use better_adb_sync_rs::error::Error;
use regex::Regex;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(relative: &str) -> String {
    fs::read_to_string(root().join(relative)).unwrap()
}

/// The text of the specification between two headings, exclusive.
fn section(start: &str, end: &str) -> String {
    let spec = read("ENGINEERING.md");
    let from = spec
        .find(start)
        .unwrap_or_else(|| panic!("missing {start}"));
    let rest = &spec[from + start.len()..];
    let to = rest.find(end).unwrap_or_else(|| panic!("missing {end}"));
    rest[..to].to_owned()
}

/// Collapses runs of whitespace so line wrapping does not matter.
fn normalized(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn dependency_table_lists_no_crate_that_is_not_a_dependency() {
    let manifest: toml::Table = read("Cargo.toml").parse().unwrap();
    let table = section("## 9. Technology and dependencies", "## 10.");
    let declared: BTreeSet<String> = ["dependencies", "dev-dependencies"]
        .iter()
        .flat_map(|group| manifest[*group].as_table().unwrap().keys().cloned())
        .collect();
    let quoted = Regex::new(r"`([^`]+)`").unwrap();
    // The first cell of each row names the crates the row is about.
    let documented: BTreeSet<String> = table
        .lines()
        .filter(|line| line.starts_with("| `"))
        .filter_map(|line| line.split('|').nth(1))
        .flat_map(|cell| {
            quoted
                .captures_iter(cell)
                .map(|captures| captures[1].to_owned())
                .collect::<Vec<_>>()
        })
        .collect();

    assert_eq!(
        documented, declared,
        "ENGINEERING.md section 9 and Cargo.toml list different crates"
    );
}

#[test]
fn dependency_table_lists_every_dependency_with_its_version() {
    let manifest: toml::Table = read("Cargo.toml").parse().unwrap();
    let table = section("## 9. Technology and dependencies", "## 10.");

    for group in ["dependencies", "dev-dependencies"] {
        for (name, spec) in manifest[group].as_table().unwrap() {
            let version = match spec {
                toml::Value::String(version) => version.as_str(),
                toml::Value::Table(fields) => fields["version"].as_str().unwrap(),
                other => panic!("unexpected dependency form for {name}: {other}"),
            };
            let row = table
                .lines()
                .find(|line| line.contains(&format!("`{name}`")))
                .unwrap_or_else(|| panic!("ENGINEERING.md section 9 does not list `{name}`"));
            assert!(
                row.contains(version),
                "ENGINEERING.md lists `{name}` without version {version}: {row}"
            );
        }
    }
}

#[test]
fn rust_version_matches_cargo_toml_and_the_toolchain_file() {
    let manifest: toml::Table = read("Cargo.toml").parse().unwrap();
    let rust_version = manifest["package"]["rust-version"].as_str().unwrap();
    let toolchain: toml::Table = read("rust-toolchain.toml").parse().unwrap();

    assert_eq!(
        toolchain["toolchain"]["channel"].as_str(),
        Some(rust_version)
    );
    let text = normalized(&section("## 9. Technology and dependencies", "## 10."));
    assert!(
        text.contains(&format!("`rust-version` {rust_version} in `Cargo.toml`")),
        "ENGINEERING.md section 9 does not state rust-version {rust_version}"
    );
}

#[test]
fn ci_workflow_uses_the_pinned_toolchain() {
    let toolchain: toml::Table = read("rust-toolchain.toml").parse().unwrap();
    let channel = toolchain["toolchain"]["channel"].as_str().unwrap();
    let workflow = read(".github/workflows/ci.yml");

    assert!(
        workflow.contains(&format!("toolchain: \"{channel}\"")),
        "ci.yml does not use toolchain {channel}"
    );
}

fn long_options(text: &str) -> BTreeSet<String> {
    Regex::new(r"--[a-z][a-z-]*")
        .unwrap()
        .find_iter(text)
        .map(|found| found.as_str().to_owned())
        .filter(|option| option != "--help" && option != "--version")
        .collect()
}

#[test]
fn command_line_table_matches_the_help_output() {
    let table = section("### 3.1 Command line", "### 3.2");
    let documented: String = table
        .lines()
        .filter(|line| line.starts_with("| `-"))
        .filter_map(|line| line.split('|').nth(1))
        .collect::<Vec<_>>()
        .join(" ");
    let help = cargo_bin_cmd!("adbsync").arg("--help").output().unwrap();
    let help = String::from_utf8(help.stdout).unwrap();

    assert_eq!(
        long_options(&documented),
        long_options(&help),
        "ENGINEERING.md section 3.1 and `adbsync --help` list different options"
    );
}

/// The message template quoted for `variant` in the section 8 table.
fn quoted_template(variant: &str) -> String {
    let section = section("## 8. Error handling and logging", "## 9.");
    let row = section
        .lines()
        .find(|line| line.starts_with(&format!("| `{variant}` |")))
        .unwrap_or_else(|| panic!("ENGINEERING.md section 8 has no row for {variant}"));
    let cell = row.split('|').nth(2).unwrap().trim();
    cell.trim_matches('`').to_owned()
}

/// Whether `message` fits `template`, where `{...}` stands for any text.
fn fits(template: &str, message: &str) -> bool {
    let escaped = regex::escape(template);
    let pattern = Regex::new(r"\\\{.*?\\\}")
        .unwrap()
        .replace_all(&escaped, ".+");
    Regex::new(&format!("^{pattern}$"))
        .unwrap()
        .is_match(message)
}

#[test]
fn error_messages_quoted_in_the_specification_match_the_code() {
    let samples = [
        (
            "AdbCommand",
            Error::AdbCommand {
                command: "adb x".to_owned(),
            },
        ),
        ("AdbParse", Error::AdbParse("line".to_owned())),
        ("AdbNotFound", Error::AdbNotFound),
        ("AdbConfig", Error::AdbConfig("why".to_owned())),
        ("NativeAdb", Error::NativeAdb("why".to_owned())),
        (
            "RefuseOverwrite",
            Error::RefuseOverwrite {
                source_kind: "file",
                source_path: "/s".to_owned(),
                destination_kind: "directory",
                destination: "/d".to_owned(),
            },
        ),
        (
            "DestinationSymlink",
            Error::DestinationSymlink("/p".to_owned()),
        ),
    ];

    for (variant, error) in samples {
        let template = quoted_template(variant);
        let message = error.to_string();
        assert!(
            fits(&template, &message),
            "{variant}: specification quotes `{template}` but the code says `{message}`"
        );
    }
}

fn source_files(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            source_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn requirement_ids_used_elsewhere_are_defined_in_the_specification() {
    let spec = read("ENGINEERING.md");
    let id = Regex::new(r"REQ-[A-Z]+-\d+").unwrap();
    let definition = Regex::new(r"(?m)^- (REQ-[A-Z]+-\d+)").unwrap();
    let defined: BTreeSet<&str> = definition
        .captures_iter(&spec)
        .map(|captures| captures.get(1).unwrap().as_str())
        .collect();

    let mut files = Vec::new();
    source_files(&root().join("src"), &mut files);
    source_files(&root().join("tests"), &mut files);
    files.push(root().join("HANDOFF.md"));
    files.push(root().join("CHANGELOG.md"));

    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        for found in id.find_iter(&text) {
            assert!(
                defined.contains(found.as_str()),
                "{} refers to {}, which ENGINEERING.md does not define",
                file.display(),
                found.as_str()
            );
        }
    }
}

#[test]
fn configuration_variables_and_file_names_are_in_the_spec() {
    use better_adb_sync_rs::config_env::ADB_VARIABLES;
    use better_adb_sync_rs::config_file::{ENVIRONMENT_SELECTOR, GLOBAL_FILE, LOCAL_FILE};

    let files = section("### 3.3 Configuration file", "### 3.4");
    let variables = section("### 3.4 Environment variables", "### 3.5");
    for name in [GLOBAL_FILE, LOCAL_FILE, "adbsync_config_<name>.toml"] {
        assert!(files.contains(name), "3.3 does not mention {name}");
    }
    assert!(
        variables.contains(ENVIRONMENT_SELECTOR),
        "3.4 lacks {ENVIRONMENT_SELECTOR}"
    );
    for name in ADB_VARIABLES {
        assert!(variables.contains(name), "3.4 does not list {name}");
    }
}

#[test]
fn the_default_config_file_lists_every_documented_key() {
    // The keys in 3.3 and the keys in the generated file must agree.
    let documented = normalized(&section("### 3.3 Configuration file", "Settings come from"));
    let default = better_adb_sync_rs::config_init::DEFAULT_CONFIG;
    let key = Regex::new(r"`([a-z]+(?:-[a-z]+)*)`").unwrap();
    for found in key.captures_iter(&documented) {
        let name = &found[1];
        if ["adb", "logging"].contains(&name) {
            continue;
        }
        assert!(
            default.contains(&format!("#{name} =")),
            "default_config.toml lacks the documented key {name}"
        );
    }
}
