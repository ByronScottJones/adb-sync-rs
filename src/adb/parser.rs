use crate::error::{Error, Result};
use crate::tree::Metadata;
use chrono::{NaiveDate, NaiveDateTime};
use regex::Regex;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AndroidKind {
    Regular,
    Block,
    Char,
    Directory,
    Symlink,
    Fifo,
    Socket,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AndroidStat {
    pub kind: AndroidKind,
    pub metadata: Metadata,
    pub filename: Option<String>,
}

pub enum ParsedLsLine {
    Entry(AndroidStat),
    Total,
}

pub fn parse_ls_line(line: &str) -> Result<ParsedLsLine> {
    if total_re().is_match(line) {
        return Ok(ParsedLsLine::Total);
    }
    if no_such_file_re().is_match(line) {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, line).into());
    }
    if not_directory_re().is_match(line) {
        return Err(std::io::Error::new(std::io::ErrorKind::NotADirectory, line).into());
    }
    if let Some(captures) = permission_denied_re().captures(line) {
        let filename = captures.get(1).map(|value| value.as_str()).unwrap_or(line);
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, filename).into());
    }

    let captures = ls_re()
        .captures(line)
        .ok_or_else(|| Error::AdbParse(line.to_owned()))?;
    let kind_char = captures.name("kind").unwrap().as_str();
    let kind = match kind_char {
        "-" => AndroidKind::Regular,
        "b" => AndroidKind::Block,
        "c" => AndroidKind::Char,
        "d" => AndroidKind::Directory,
        "l" => AndroidKind::Symlink,
        "p" => AndroidKind::Fifo,
        "s" => AndroidKind::Socket,
        _ => return Err(Error::AdbParse(line.to_owned())),
    };
    let mtime = parse_android_timestamp(captures.name("mtime").unwrap().as_str())?;
    let filename = captures.name("filename").map(|value| {
        let mut filename = value.as_str().trim_end_matches('\r').to_owned();
        if kind == AndroidKind::Symlink {
            filename = filename
                .split(" -> ")
                .next()
                .unwrap_or(&filename)
                .to_owned();
        }
        filename.replace(r"\ ", " ")
    });

    Ok(ParsedLsLine::Entry(AndroidStat {
        kind,
        metadata: Metadata::rounded_to_minute(mtime, mtime),
        filename,
    }))
}

pub fn parse_android_timestamp(value: &str) -> Result<i64> {
    let datetime = NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M")
        .or_else(|_| {
            let date = NaiveDate::parse_from_str(value, "%Y-%m-%d")?;
            Ok::<NaiveDateTime, chrono::ParseError>(date.and_hms_opt(0, 0, 0).unwrap())
        })
        .map_err(|error| {
            Error::AdbParse(format!("invalid Android timestamp {value:?}: {error}"))
        })?;
    Ok(datetime.and_utc().timestamp())
}

fn ls_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"^(?P<kind>[-bcdlps])[-r][-w][-xsS][-r][-w][-xsS][-r][-w][-xtT]\s+(?:(?:\d+)\s+)?\S+\s+\S+\s+(?:(?:\S+\s+\S+\s+))?(?:(?:\d+)\s+)?(?P<mtime>\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2})\s+(?P<filename>.*)$",
        )
        .unwrap()
    })
}

fn no_such_file_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^.*: No such file or directory$").unwrap())
}

fn not_directory_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^ls: .*: Not a directory$").unwrap())
}

fn permission_denied_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^ls: (.*): Permission denied$").unwrap())
}

fn total_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^total \d+$").unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_regular_file_with_escaped_space() {
        let parsed =
            parse_ls_line("-rw-r--r-- 1 root root 12 2022-01-01 01:00 a\\ file.txt").unwrap();
        match parsed {
            ParsedLsLine::Entry(stat) => {
                assert_eq!(stat.kind, AndroidKind::Regular);
                assert_eq!(stat.filename.as_deref(), Some("a file.txt"));
                assert_eq!(stat.metadata.mtime, 1_640_998_800);
            }
            ParsedLsLine::Total => panic!("expected entry"),
        }
    }

    #[test]
    fn parses_symlink_without_treating_target_as_filename() {
        let parsed = parse_ls_line(
            "lrw-r--r-- 1 root root 21 2022-01-01 01:00 /sdcard -> /storage/self/primary",
        )
        .unwrap();
        match parsed {
            ParsedLsLine::Entry(stat) => {
                assert_eq!(stat.kind, AndroidKind::Symlink);
                assert_eq!(stat.filename.as_deref(), Some("/sdcard"));
            }
            ParsedLsLine::Total => panic!("expected entry"),
        }
    }

    #[test]
    fn supports_pre_1970_dates() {
        assert_eq!(parse_android_timestamp("1969-12-31 23:59").unwrap(), -60);
    }

    #[test]
    fn identifies_total_line() {
        assert!(matches!(
            parse_ls_line("total 16").unwrap(),
            ParsedLsLine::Total
        ));
    }
}
