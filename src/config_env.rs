//! The `ADBSYNC_*` environment variables, level 5 of the configuration
//! precedence (`ENGINEERING.md` 3.3). Each one sets the config key of the same
//! name under `[adb]`; the command line still wins. `ADBSYNC_LOG` (3.5) and
//! `ADBSYNC_ENV` (3.3) are read where they are used.
//!
//! A variable that is empty counts as unset. An invalid value is an error that
//! names the variable and never echoes the value.

use crate::adb::{AdbBackendKind, AdbTransportKind, is_known_encoding};
use crate::cli::parse_u16_maybe_hex;
use crate::config_file::FileConfig;
use crate::error::{Error, Result};
use clap::ValueEnum;
use std::ffi::OsString;
use std::path::PathBuf;

/// Variable names, one per scalar `[adb]` key. List keys have no variable.
pub const ADB_VARIABLES: [&str; 9] = [
    "ADBSYNC_ADB_BACKEND",
    "ADBSYNC_ADB_TRANSPORT",
    "ADBSYNC_ADB_ADDRESS",
    "ADBSYNC_ADB_PRIVATE_KEY",
    "ADBSYNC_ADB_USB_VENDOR_ID",
    "ADBSYNC_ADB_USB_PRODUCT_ID",
    "ADBSYNC_ADB_FALLBACK_EXTERNAL",
    "ADBSYNC_ADB_EXTERNAL_BIN",
    "ADBSYNC_ADB_ENCODING",
];

/// Reads the environment into a config layer.
///
/// # Errors
///
/// Returns an error naming the variable when a value is not valid: not
/// Unicode, or not one of the allowed values.
pub fn from_environment(get: &dyn Fn(&str) -> Option<OsString>) -> Result<FileConfig> {
    let value = |name: &str| get(name).filter(|value| !value.is_empty());
    let text = |name: &str, expected: &str| -> Result<Option<String>> {
        value(name)
            .map(|raw| {
                raw.into_string()
                    .map_err(|_not_unicode| invalid(name, expected))
            })
            .transpose()
    };
    let mut config = FileConfig::default();
    let adb = &mut config.adb;

    adb.backend = text("ADBSYNC_ADB_BACKEND", "one of: external, native, auto")?
        .map(|word| {
            AdbBackendKind::from_str(&word, true).map_err(|_unknown| {
                invalid("ADBSYNC_ADB_BACKEND", "one of: external, native, auto")
            })
        })
        .transpose()?;
    adb.transport = text("ADBSYNC_ADB_TRANSPORT", "one of: auto, usb, wifi")?
        .map(|word| {
            AdbTransportKind::from_str(&word, true)
                .map_err(|_unknown| invalid("ADBSYNC_ADB_TRANSPORT", "one of: auto, usb, wifi"))
        })
        .transpose()?;
    adb.address = text("ADBSYNC_ADB_ADDRESS", "a HOST:PORT address")?;
    adb.private_key = value("ADBSYNC_ADB_PRIVATE_KEY").map(PathBuf::from);
    adb.usb_vendor_id = number("ADBSYNC_ADB_USB_VENDOR_ID", &text)?;
    adb.usb_product_id = number("ADBSYNC_ADB_USB_PRODUCT_ID", &text)?;
    adb.fallback_external = text("ADBSYNC_ADB_FALLBACK_EXTERNAL", "true or false")?
        .map(|word| match word.to_ascii_lowercase().as_str() {
            "true" | "1" => Ok(true),
            "false" | "0" => Ok(false),
            _ => Err(invalid("ADBSYNC_ADB_FALLBACK_EXTERNAL", "true or false")),
        })
        .transpose()?;
    adb.external_bin = value("ADBSYNC_ADB_EXTERNAL_BIN").map(PathBuf::from);
    adb.encoding = text(
        "ADBSYNC_ADB_ENCODING",
        "a known encoding label such as UTF-8",
    )?
    .map(|label| {
        if is_known_encoding(&label) {
            Ok(label)
        } else {
            Err(invalid(
                "ADBSYNC_ADB_ENCODING",
                "a known encoding label such as UTF-8",
            ))
        }
    })
    .transpose()?;
    Ok(config)
}

type TextReader<'a> = dyn Fn(&str, &str) -> Result<Option<String>> + 'a;

fn number(name: &str, text: &TextReader<'_>) -> Result<Option<u16>> {
    const EXPECTED: &str = "a number from 0 to 65535, decimal or 0x hex";
    text(name, EXPECTED)?
        .map(|word| parse_u16_maybe_hex(&word).map_err(|_bad| invalid(name, EXPECTED)))
        .transpose()
}

fn invalid(name: &str, expected: &str) -> Error {
    Error::Message(format!("{name} must be {expected}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn environment(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, OsString> = pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), OsString::from(*value)))
            .collect();
        move |name| map.get(name).cloned()
    }

    #[test]
    fn every_variable_sets_the_key_of_its_name() {
        let get = environment(&[
            ("ADBSYNC_ADB_BACKEND", "Native"),
            ("ADBSYNC_ADB_TRANSPORT", "wifi"),
            ("ADBSYNC_ADB_ADDRESS", "192.0.2.10:43743"),
            ("ADBSYNC_ADB_PRIVATE_KEY", "/keys/adbkey"),
            ("ADBSYNC_ADB_USB_VENDOR_ID", "0x04e8"),
            ("ADBSYNC_ADB_USB_PRODUCT_ID", "26720"),
            ("ADBSYNC_ADB_FALLBACK_EXTERNAL", "false"),
            ("ADBSYNC_ADB_EXTERNAL_BIN", "/opt/adb"),
            ("ADBSYNC_ADB_ENCODING", "UTF-8"),
        ]);
        let adb = from_environment(&get).unwrap().adb;

        assert_eq!(adb.backend, Some(AdbBackendKind::Native));
        assert_eq!(adb.transport, Some(AdbTransportKind::Wifi));
        assert_eq!(adb.address.as_deref(), Some("192.0.2.10:43743"));
        assert_eq!(adb.private_key, Some(PathBuf::from("/keys/adbkey")));
        assert_eq!(adb.usb_vendor_id, Some(0x04e8));
        assert_eq!(adb.usb_product_id, Some(26720));
        assert_eq!(adb.fallback_external, Some(false));
        assert_eq!(adb.external_bin, Some(PathBuf::from("/opt/adb")));
        assert_eq!(adb.encoding.as_deref(), Some("UTF-8"));
    }

    #[test]
    fn empty_variables_are_unset() {
        let get = environment(&[("ADBSYNC_ADB_BACKEND", ""), ("ADBSYNC_ADB_ADDRESS", "")]);
        let adb = from_environment(&get).unwrap().adb;
        assert_eq!(adb.backend, None);
        assert_eq!(adb.address, None);
    }

    #[test]
    fn invalid_values_name_the_variable_and_hide_the_value() {
        for (name, value) in [
            ("ADBSYNC_ADB_BACKEND", "loud-secret"),
            ("ADBSYNC_ADB_TRANSPORT", "loud-secret"),
            ("ADBSYNC_ADB_USB_VENDOR_ID", "loud-secret"),
            ("ADBSYNC_ADB_USB_VENDOR_ID", "70000"),
            ("ADBSYNC_ADB_FALLBACK_EXTERNAL", "loud-secret"),
            ("ADBSYNC_ADB_ENCODING", "loud-secret"),
        ] {
            let message = from_environment(&environment(&[(name, value)]))
                .unwrap_err()
                .to_string();
            assert!(message.contains(name), "{message}");
            assert!(!message.contains(value), "{message}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_value_that_is_not_unicode_is_invalid() {
        use std::os::unix::ffi::OsStringExt;
        let get = |name: &str| {
            (name == "ADBSYNC_ADB_BACKEND").then(|| OsString::from_vec(b"na\xffve".to_vec()))
        };
        let message = from_environment(&get).unwrap_err().to_string();
        assert!(message.contains("ADBSYNC_ADB_BACKEND"), "{message}");
    }
}
