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
