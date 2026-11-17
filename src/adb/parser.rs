use crate::error::{Error, Result};
use crate::tree::Metadata;
use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use regex::Regex;
use std::sync::LazyLock;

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

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ParsedLsLine {
    Entry(AndroidStat),
    Total,
}

/// Parses one line of Android `ls -lab` output.
///
/// # Errors
///
/// Returns an I/O error wrapped in [`Error`] for `No such file or directory`,
/// `Not a directory`, and `Permission denied` messages, and
/// [`Error::AdbParse`] for any other line that is not a listing entry.
pub fn parse_ls_line(line: &str) -> Result<ParsedLsLine> {
    if TOTAL_RE.is_match(line) {
        return Ok(ParsedLsLine::Total);
    }
    if NO_SUCH_FILE_RE.is_match(line) {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, line).into());
    }
    if NOT_DIRECTORY_RE.is_match(line) {
        return Err(std::io::Error::new(std::io::ErrorKind::NotADirectory, line).into());
    }
    if let Some(captures) = PERMISSION_DENIED_RE.captures(line) {
        let filename = captures.get(1).map_or(line, |value| value.as_str());
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, filename).into());
    }

    let captures = LS_RE
        .captures(line)
        .ok_or_else(|| Error::AdbParse(line.to_owned()))?;
    let kind_char = captures
        .name("kind")
        .ok_or_else(|| Error::AdbParse(line.to_owned()))?
        .as_str();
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
    let mtime = parse_android_timestamp(
        captures
            .name("mtime")
            .ok_or_else(|| Error::AdbParse(line.to_owned()))?
            .as_str(),
    )?;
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

/// Parses an Android `ls` timestamp, either `YYYY-MM-DD HH:MM` or `YYYY-MM-DD`,
/// as UTC seconds since the Unix epoch.
///
/// # Errors
///
/// Returns [`Error::AdbParse`] when `value` matches neither format.
pub fn parse_android_timestamp(value: &str) -> Result<i64> {
    let datetime = NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M")
        .or_else(|_| {
            let date = NaiveDate::parse_from_str(value, "%Y-%m-%d")?;
            Ok::<NaiveDateTime, chrono::ParseError>(date.and_time(NaiveTime::MIN))
        })
        .map_err(|error| {
            Error::AdbParse(format!("invalid Android timestamp {value:?}: {error}"))
        })?;
    Ok(datetime.and_utc().timestamp())
}

/// Compiles a constant pattern.
///
/// Every call site passes a string literal that the unit tests exercise, so a
/// failure here is a programming error, not a runtime condition.
#[expect(
    clippy::expect_used,
    reason = "patterns are compile-time constants covered by tests"
)]
pub(crate) fn constant_regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("constant regex pattern is valid")
}

static LS_RE: LazyLock<Regex> = LazyLock::new(|| {
    constant_regex(
        r"^(?P<kind>[-bcdlps])[-r][-w][-xsS][-r][-w][-xsS][-r][-w][-xtT]\s+(?:(?:\d+)\s+)?\S+\s+\S+\s+(?:(?:\S+\s+\S+\s+))?(?:(?:\d+)\s+)?(?P<mtime>\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2})\s+(?P<filename>.*)$",
    )
});
static NO_SUCH_FILE_RE: LazyLock<Regex> =
    LazyLock::new(|| constant_regex(r"^.*: No such file or directory$"));
static NOT_DIRECTORY_RE: LazyLock<Regex> =
    LazyLock::new(|| constant_regex(r"^ls: .*: Not a directory$"));
static PERMISSION_DENIED_RE: LazyLock<Regex> =
    LazyLock::new(|| constant_regex(r"^ls: (.*): Permission denied$"));
static TOTAL_RE: LazyLock<Regex> = LazyLock::new(|| constant_regex(r"^total \d+$"));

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

    #[test]
    fn maps_error_messages_to_io_error_kinds() {
        let kind = |line: &str| match parse_ls_line(line) {
            Err(Error::Io(error)) => Some(error.kind()),
            _ => None,
        };
        assert_eq!(
            kind("ls: /x: No such file or directory"),
            Some(std::io::ErrorKind::NotFound)
        );
        assert_eq!(
            kind("ls: /x: Not a directory"),
            Some(std::io::ErrorKind::NotADirectory)
        );
        assert_eq!(
            kind("ls: /x: Permission denied"),
            Some(std::io::ErrorKind::PermissionDenied)
        );
    }

    #[test]
    fn rejects_unrecognized_listing_lines() {
        assert!(matches!(
            parse_ls_line("not a listing"),
            Err(Error::AdbParse(_))
        ));
    }

    #[test]
    fn parses_date_only_timestamp() {
        assert_eq!(parse_android_timestamp("1970-01-02").unwrap(), 86_400);
    }
}
