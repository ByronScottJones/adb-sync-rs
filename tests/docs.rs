//! Tests for the living project documents.
//!
//! `HANDOFF.md` and `CHANGELOG.md` must hold only facts known when the work is
//! done. Commit ids, pull request numbers, and merge state do not exist until
//! after the entry is written and go stale at the merge, so they live in git.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers may panic on setup failures"
)]

use regex::Regex;
use std::fs;
use std::path::PathBuf;

fn read(name: &str) -> String {
    fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(name)).unwrap()
}

const DOCUMENTS: [&str; 2] = ["HANDOFF.md", "CHANGELOG.md"];

#[test]
fn documents_hold_no_commit_ids() {
    // A hex word of 7 to 40 characters with at least one digit and one letter.
    let commit_id = Regex::new(r"\b(?:[0-9a-f]{7,40})\b").unwrap();
    for name in DOCUMENTS {
        for line in read(name).lines() {
            for found in commit_id.find_iter(line) {
                let word = found.as_str();
                let mixed = word.chars().any(|c| c.is_ascii_digit())
                    && word.chars().any(|c| c.is_ascii_lowercase());
                assert!(
                    !mixed,
                    "{name} contains what looks like a commit id: {line}"
                );
            }
        }
    }
}

#[test]
fn documents_hold_no_pull_request_references_or_merge_state() {
    let pull_request = Regex::new(r"(?i)(#\d+|\bpr\s*\d+|pull request\s*#?\d+)").unwrap();
    let state = [
        "awaiting review",
        "pending merge",
        "in flight: pr",
        "merge commit",
    ];
    for name in DOCUMENTS {
        let text = read(name);
        for line in text.lines() {
            assert!(
                !pull_request.is_match(line),
                "{name} refers to a pull request number: {line}"
            );
        }
        let lower = text.to_lowercase();
        for phrase in state {
            assert!(
                !lower.contains(phrase),
                "{name} records merge state: {phrase}"
            );
        }
    }
}

#[test]
fn every_entry_and_status_carries_an_iso_8601_utc_timestamp() {
    let timestamp = Regex::new(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z").unwrap();

    let handoff = read("HANDOFF.md");
    let updated = handoff
        .lines()
        .find(|line| line.starts_with("- Last updated:"))
        .expect("HANDOFF.md has no 'Last updated' line");
    assert!(timestamp.is_match(updated), "{updated}");

    let spec = read("ENGINEERING.md");
    let reviewed = spec
        .lines()
        .find(|line| line.starts_with("- Last reviewed against the code:"))
        .expect("ENGINEERING.md has no 'Last reviewed' line");
    assert!(timestamp.is_match(reviewed), "{reviewed}");

    let changelog = read("CHANGELOG.md");
    let entries: Vec<&str> = changelog.split("\n## ").skip(1).collect();
    assert!(!entries.is_empty(), "CHANGELOG.md has no entries");
    for entry in entries {
        let title = entry.lines().next().unwrap();
        let stamped = entry.lines().any(|line| {
            (line.starts_with("- Entry written:") || line.starts_with("- Backfilled on"))
                && timestamp.is_match(line)
        });
        assert!(stamped, "CHANGELOG.md entry has no timestamp: {title}");
    }
}

/// The item IDs in the outstanding-work table of `HANDOFF.md`.
fn open_items() -> Vec<String> {
    let row = Regex::new(r"(?m)^\| (H-\d+) \|").unwrap();
    let ids: Vec<String> = row
        .captures_iter(&read("HANDOFF.md"))
        .map(|found| found[1].to_owned())
        .collect();
    ids
}

#[test]
fn no_open_handoff_item_is_marked_done_in_the_changelog() {
    // An entry that finishes an item says "H-N removed". If the item is still
    // in the table, the handoff is stale. Matching across a line wrap.
    let removed = Regex::new(r"(H-\d+)\s+removed").unwrap();
    let open = open_items();
    for found in removed.captures_iter(&read("CHANGELOG.md")) {
        assert!(
            !open.contains(&found[1].to_owned()),
            "CHANGELOG.md says {} was removed from HANDOFF.md, but it is still listed",
            &found[1]
        );
    }
}

#[test]
fn the_spec_points_only_at_open_handoff_items() {
    // A requirement exception or decision that names an item the handoff no
    // longer lists is stale: the item is done, so the spec should now state the
    // behavior as met.
    let item = Regex::new(r"\bH-\d+\b").unwrap();
    let open = open_items();
    for found in item.find_iter(&read("ENGINEERING.md")) {
        assert!(
            open.iter().any(|id| id == found.as_str()),
            "ENGINEERING.md refers to {}, which is not in HANDOFF.md",
            found.as_str()
        );
    }
}

#[test]
fn the_handoff_table_has_no_duplicate_item_ids() {
    let mut ids = open_items();
    let total = ids.len();
    assert!(total > 0, "HANDOFF.md lists no items");
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), total, "HANDOFF.md repeats an item ID");
}

#[cfg(unix)]
mod stamp {
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const NOW: &str = "2030-01-02T03:04:05Z";

    fn script() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/docs-stamp.sh")
    }

    fn run(root: &Path, arguments: &[&str]) -> std::process::Output {
        Command::new("bash")
            .arg(script())
            .args(arguments)
            .env("DOCS_ROOT", root)
            .env("DOCS_STAMP_NOW", NOW)
            .output()
            .unwrap()
    }

    fn project(handoff: &str, spec: &str) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("HANDOFF.md"), handoff).unwrap();
        fs::write(root.path().join("ENGINEERING.md"), spec).unwrap();
        root
    }

    const HANDOFF: &str = "# H\n\n- Last updated: 2020-01-01T00:00:00Z\n- In flight: x\n- Results last verified 2020-01-01T00:00:00Z:\n  - ok\n";
    const SPEC: &str =
        "# S\n\n- Status: x\n- Last reviewed against the code: 2020-01-01T00:00:00Z\n";

    #[test]
    fn printing_the_time_changes_no_file() {
        let root = project(HANDOFF, SPEC);
        let output = run(root.path(), &[]);
        assert!(output.status.success());
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), NOW);
        assert_eq!(
            fs::read_to_string(root.path().join("HANDOFF.md")).unwrap(),
            HANDOFF
        );
    }

    #[test]
    fn apply_rewrites_the_three_stamp_lines_and_nothing_else() {
        let root = project(HANDOFF, SPEC);
        let output = run(root.path(), &["--apply"]);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(
            fs::read_to_string(root.path().join("HANDOFF.md")).unwrap(),
            HANDOFF.replace("2020-01-01T00:00:00Z", NOW)
        );
        assert_eq!(
            fs::read_to_string(root.path().join("ENGINEERING.md")).unwrap(),
            SPEC.replace("2020-01-01T00:00:00Z", NOW)
        );
    }

    #[test]
    fn apply_fails_and_writes_nothing_when_a_stamp_line_is_missing() {
        let root = project(HANDOFF, "# S\n\n- Status: x\n");
        let output = run(root.path(), &["--apply"]);
        assert!(!output.status.success());
        assert_eq!(
            fs::read_to_string(root.path().join("HANDOFF.md")).unwrap(),
            HANDOFF
        );
    }

    #[test]
    fn an_unknown_option_is_refused() {
        let root = project(HANDOFF, SPEC);
        assert!(!run(root.path(), &["--bogus"]).status.success());
    }
}

#[test]
fn the_changelog_entry_template_has_every_field_in_order() {
    let template = read("docs/changelog-entry-template.md");
    let fields = [
        "- Branch:",
        "- Entry written:",
        "- Outcome:",
        "- Worked on by:",
        "- What it did:",
        "- Spec and docs:",
        "- Verification:",
        "- Not exercised:",
        "- Notes:",
    ];
    let mut from = 0;
    for field in fields {
        let found = template[from..]
            .find(field)
            .unwrap_or_else(|| panic!("template lacks {field} (or it is out of order)"));
        from += found + field.len();
    }
}

#[cfg(unix)]
#[test]
fn the_skill_installer_copies_the_skill_and_its_helpers() {
    use std::os::unix::fs::PermissionsExt;

    let destination = tempfile::tempdir().unwrap();
    let output = std::process::Command::new("bash")
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scripts/install-handoff-skill.sh"))
        .env("AGENTS_SKILLS_DIR", destination.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");

    let skill = destination.path().join("handoff");
    let text = fs::read_to_string(skill.join("SKILL.md")).unwrap();
    assert!(text.starts_with("---\nname: handoff\n"), "{text}");
    assert!(
        !text.contains("This is a draft"),
        "the draft preamble was installed"
    );
    let stamp = skill.join("scripts/docs-stamp.sh");
    assert_ne!(
        fs::metadata(&stamp).unwrap().permissions().mode() & 0o111,
        0
    );
    assert!(
        skill
            .join("templates/changelog-entry-template.md")
            .is_file()
    );
    let tool = skill.join("scripts/handoff.py");
    assert_ne!(fs::metadata(&tool).unwrap().permissions().mode() & 0o111, 0);
}

#[cfg(unix)]
#[test]
fn the_handoff_table_is_generated_from_the_items_file() {
    // `handoff.py check` fails when HANDOFF.md section 4 differs from
    // docs/handoff-items.toml.
    let output = std::process::Command::new("python3")
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scripts/handoff.py"))
        .args(["--root", env!("CARGO_MANIFEST_DIR"), "check"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

#[cfg(unix)]
#[test]
fn the_handoff_tool_passes_its_own_tests() {
    let output = std::process::Command::new("python3")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "-m",
            "unittest",
            "discover",
            "-s",
            "scripts",
            "-p",
            "test_*.py",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
