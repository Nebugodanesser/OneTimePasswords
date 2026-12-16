//! Parses account secrets from QR code contents.
//!
//! Two formats are supported:
//! - standard `otpauth://totp/...` URIs;
//! - Google Authenticator migration URIs (`otpauth-migration://offline?data=...`),
//!   which carry a Base64-encoded protobuf message with one or more accounts.

use std::fmt;

use base64::Engine;

use crate::store::Account;
use crate::totp;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedAccounts {
    pub accounts: Vec<Account>,
    pub skipped: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportError {
    /// The QR code is not an otpauth or Google Authenticator payload, or its
    /// data is malformed.
    Unsupported,
    /// The payload was understood but contained no usable accounts (for
    /// example every entry used SHA-256, eight digits, or counter-based HOTP).
    NoAccounts,
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportError::Unsupported => write!(
                f,
                "the QR code does not contain otpauth:// or Google Authenticator data"
            ),
            ImportError::NoAccounts => write!(f, "no supported accounts found in the QR code"),
        }
    }
}

impl std::error::Error for ImportError {}

/// Parses the text of a decoded QR code.
pub fn parse_content(content: &str) -> Result<ImportedAccounts, ImportError> {
    let content = content.trim();
    if content.starts_with("otpauth-migration://") {
        parse_migration_uri(content)
    } else if content.starts_with("otpauth://") {
        let account = parse_otpauth_uri(content)?;
        Ok(ImportedAccounts {
            accounts: vec![account],
            skipped: 0,
        })
    } else {
        Err(ImportError::Unsupported)
    }
}

fn parse_otpauth_uri(uri: &str) -> Result<Account, ImportError> {
    let rest = uri
        .strip_prefix("otpauth://")
        .ok_or(ImportError::Unsupported)?;
    let (target, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (kind, raw_label) = target.split_once('/').ok_or(ImportError::Unsupported)?;
    if !kind.eq_ignore_ascii_case("totp") {
        return Err(ImportError::Unsupported);
    }

    let mut raw_secret = None;
    let mut issuer = None;
    let mut algorithm = None;
    let mut digits = None;
    let mut period = None;
    for (key, value) in query_pairs(query) {
        let value = percent_decode(value)?;
        match key {
            "secret" => raw_secret = Some(value),
            "issuer" => issuer = Some(value),
            "algorithm" => algorithm = Some(value),
            "digits" => digits = Some(value),
            "period" => period = Some(value),
            _ => {}
        }
    }

    let secret = totp::normalize_secret(&raw_secret.ok_or(ImportError::Unsupported)?);
    if totp::validate_secret(&secret).is_err() {
        return Err(ImportError::Unsupported);
    }
    if algorithm.is_some_and(|value| !value.eq_ignore_ascii_case("SHA1")) {
        return Err(ImportError::Unsupported);
    }
    if digits.is_some_and(|value| value.trim() != "6") {
        return Err(ImportError::Unsupported);
    }
    if period.is_some_and(|value| value.trim() != "30") {
        return Err(ImportError::Unsupported);
    }

    let label = percent_decode(raw_label.trim_start_matches('/'))?;
    let label = label.trim();
    let issuer = issuer.unwrap_or_default();
    let issuer = issuer.trim();
    let name = if label.is_empty() {
        issuer.to_string()
    } else if !issuer.is_empty() && label != issuer && !label.contains(':') {
        format!("{issuer}: {label}")
    } else {
        label.to_string()
    };
    if name.is_empty() {
        return Err(ImportError::Unsupported);
    }

    Ok(Account { name, secret })
}

fn parse_migration_uri(uri: &str) -> Result<ImportedAccounts, ImportError> {
    let query = uri
        .split_once('?')
        .map(|(_, query)| query)
        .ok_or(ImportError::Unsupported)?;
    let encoded = query_pairs(query)
        .find_map(|(key, value)| (key == "data").then_some(value))
        .ok_or(ImportError::Unsupported)?;
    let encoded = percent_decode(encoded)?;
    let payload = decode_base64_url(&encoded).map_err(|_| ImportError::Unsupported)?;
    let parameters = parse_migration_payload(&payload).map_err(|_| ImportError::Unsupported)?;

    let mut accounts = Vec::new();
    let mut skipped = 0usize;
    for otp in parameters {
        if !matches!(otp.algorithm, 0 | 1)
            || !matches!(otp.digits, 0 | 1)
            || !matches!(otp.kind, 0 | 2)
            || otp.secret.is_empty()
        {
            skipped += 1;
            continue;
        }

        let secret = totp::encode_base32(&otp.secret);
        if totp::validate_secret(&secret).is_err() {
            skipped += 1;
            continue;
        }
        let name = combine_name(&otp.issuer, &otp.name);
        if name.is_empty() {
            skipped += 1;
            continue;
        }

        accounts.push(Account { name, secret });
    }

    if accounts.is_empty() {
        return Err(ImportError::NoAccounts);
    }
    Ok(ImportedAccounts { accounts, skipped })
}

fn combine_name(issuer: &str, name: &str) -> String {
    let issuer = issuer.trim();
    let name = name.trim();
    match (issuer.is_empty(), name.is_empty()) {
        (false, false) => {
            if name == issuer || name.contains(':') {
                name.to_string()
            } else {
                format!("{issuer}: {name}")
            }
        }
        (false, true) => issuer.to_string(),
        (true, false) => name.to_string(),
        (true, true) => String::new(),
    }
}

fn query_pairs(query: &str) -> impl Iterator<Item = (&str, &str)> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| pair.split_once('=').unwrap_or((pair, "")))
}

fn percent_decode(input: &str) -> Result<String, ImportError> {
    let bytes = input.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let high = bytes.get(index + 1).copied().and_then(hex_value);
            let low = bytes.get(index + 2).copied().and_then(hex_value);
            let (Some(high), Some(low)) = (high, low) else {
                return Err(ImportError::Unsupported);
            };
            output.push((high << 4) | low);
            index += 3;
        } else {
            output.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(output).map_err(|_| ImportError::Unsupported)
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn decode_base64_url(input: &str) -> Result<Vec<u8>, ()> {
    let normalized: String = input
        .trim()
        .chars()
        .filter(|character| *character != '=')
        .map(|character| match character {
            '+' => '-',
            '/' => '_',
            other => other,
        })
        .collect();
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(normalized)
        .map_err(|_| ())
}

// ----------------------------------------------------------------------
// Minimal protobuf reader for Google Authenticator migration payloads
// ----------------------------------------------------------------------

#[derive(Debug, Default)]
struct MigrationOtp {
    secret: Vec<u8>,
    name: String,
    issuer: String,
    algorithm: u64,
    digits: u64,
    kind: u64,
}

const WIRE_VARINT: u64 = 0;
const WIRE_I64: u64 = 1;
const WIRE_LEN: u64 = 2;
const WIRE_I32: u64 = 5;

fn parse_migration_payload(bytes: &[u8]) -> Result<Vec<MigrationOtp>, ()> {
    let mut position = 0usize;
    let mut parameters = Vec::new();
    while position < bytes.len() {
        let tag = read_varint(bytes, &mut position)?;
        let field = tag >> 3;
        let wire = tag & 0x07;
        match (field, wire) {
            (1, WIRE_LEN) => {
                let chunk = read_len(bytes, &mut position)?;
                parameters.push(parse_migration_otp(chunk)?);
            }
            (_, WIRE_VARINT) => {
                read_varint(bytes, &mut position)?;
            }
            (_, WIRE_LEN) => {
                read_len(bytes, &mut position)?;
            }
            (_, WIRE_I64) => skip_bytes(bytes, &mut position, 8)?,
            (_, WIRE_I32) => skip_bytes(bytes, &mut position, 4)?,
            _ => return Err(()),
        }
    }
    Ok(parameters)
}

fn parse_migration_otp(bytes: &[u8]) -> Result<MigrationOtp, ()> {
    let mut position = 0usize;
    let mut otp = MigrationOtp::default();
    while position < bytes.len() {
        let tag = read_varint(bytes, &mut position)?;
        let field = tag >> 3;
        let wire = tag & 0x07;
        match (field, wire) {
            (1, WIRE_LEN) => otp.secret = read_len(bytes, &mut position)?.to_vec(),
            (2, WIRE_LEN) => otp.name = read_string(bytes, &mut position)?,
            (3, WIRE_LEN) => otp.issuer = read_string(bytes, &mut position)?,
            (4, WIRE_VARINT) => otp.algorithm = read_varint(bytes, &mut position)?,
            (5, WIRE_VARINT) => otp.digits = read_varint(bytes, &mut position)?,
            (6, WIRE_VARINT) => otp.kind = read_varint(bytes, &mut position)?,
            (_, WIRE_VARINT) => {
                read_varint(bytes, &mut position)?;
            }
            (_, WIRE_LEN) => {
                read_len(bytes, &mut position)?;
            }
            (_, WIRE_I64) => skip_bytes(bytes, &mut position, 8)?,
            (_, WIRE_I32) => skip_bytes(bytes, &mut position, 4)?,
            _ => return Err(()),
        }
    }
    Ok(otp)
}

fn read_varint(bytes: &[u8], position: &mut usize) -> Result<u64, ()> {
    let mut value = 0u64;
    let mut shift = 0u32;
    loop {
        let byte = *bytes.get(*position).ok_or(())?;
        *position += 1;
        if shift >= 64 || (shift == 63 && byte & 0x7f > 1) {
            return Err(());
        }
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
        shift += 7;
    }
}

fn read_len<'a>(bytes: &'a [u8], position: &mut usize) -> Result<&'a [u8], ()> {
    let length = usize::try_from(read_varint(bytes, position)?).map_err(|_| ())?;
    let end = (*position).checked_add(length).ok_or(())?;
    let chunk = bytes.get(*position..end).ok_or(())?;
    *position = end;
    Ok(chunk)
}

fn read_string(bytes: &[u8], position: &mut usize) -> Result<String, ()> {
    let chunk = read_len(bytes, position)?;
    String::from_utf8(chunk.to_vec()).map_err(|_| ())
}

fn skip_bytes(bytes: &[u8], position: &mut usize, count: usize) -> Result<(), ()> {
    let end = (*position).checked_add(count).ok_or(())?;
    if end > bytes.len() {
        return Err(());
    }
    *position = end;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Example export from Google Authenticator supplied by the user.
    const GOOGLE_EXPORT: &str = "otpauth-migration://offline?data=CjMKCi0p6G%2Bw9vF0Kg0SCkRvc3RhdmlzdGEgASgBMAJCE2M4NzQ0NDE3MzI1MjE4NzU5NzEKMgoKzY8%2FgiqJ5AsaYxIJQXZpYVNhbGVzIAEoATACQhM5ODcyZDExNzMyNTIxOTIwNzg2EAIYASAA";

    #[test]
    fn parses_google_authenticator_export() {
        let imported = parse_content(GOOGLE_EXPORT).unwrap();
        assert_eq!(imported.skipped, 0);
        assert_eq!(
            imported.accounts,
            vec![
                Account {
                    name: "Dostavista".to_string(),
                    secret: "FUU6Q35Q63YXIKQN".to_string(),
                },
                Account {
                    name: "AviaSales".to_string(),
                    secret: "ZWHT7ARKRHSAWGTD".to_string(),
                },
            ]
        );
    }

    #[test]
    fn parses_standard_otpauth_uri() {
        let uri = "otpauth://totp/GitHub:alice%40example.com?secret=L6M2Q6LTRO5YVJIR&issuer=GitHub&algorithm=SHA1&digits=6&period=30";
        let imported = parse_content(uri).unwrap();
        assert_eq!(imported.skipped, 0);
        assert_eq!(
            imported.accounts,
            vec![Account {
                name: "GitHub:alice@example.com".to_string(),
                secret: "L6M2Q6LTRO5YVJIR".to_string(),
            }]
        );
    }

    #[test]
    fn otpauth_label_gets_issuer_prefix_when_missing() {
        let uri = "otpauth://totp/alice?secret=gezdgnbvgy3tqojq&issuer=Example";
        let imported = parse_content(uri).unwrap();
        assert_eq!(imported.accounts[0].name, "Example: alice");
        assert_eq!(imported.accounts[0].secret, "GEZDGNBVGY3TQOJQ");
    }

    #[test]
    fn rejects_unsupported_otpauth_parameters() {
        for uri in [
            "otpauth://hotp/GitHub:alice?secret=L6M2Q6LTRO5YVJIR&counter=1",
            "otpauth://totp/GitHub:alice?secret=L6M2Q6LTRO5YVJIR&algorithm=SHA256",
            "otpauth://totp/GitHub:alice?secret=L6M2Q6LTRO5YVJIR&digits=8",
            "otpauth://totp/GitHub:alice?secret=L6M2Q6LTRO5YVJIR&period=60",
            "otpauth://totp/GitHub:alice?secret=0189!",
        ] {
            assert_eq!(parse_content(uri), Err(ImportError::Unsupported), "{uri}");
        }
    }

    #[test]
    fn rejects_unrelated_or_broken_content() {
        assert_eq!(
            parse_content("https://example.com"),
            Err(ImportError::Unsupported)
        );
        assert_eq!(
            parse_content("otpauth-migration://offline?data=%%%"),
            Err(ImportError::Unsupported)
        );
        assert_eq!(
            parse_content("otpauth-migration://offline?data="),
            Err(ImportError::NoAccounts)
        );
    }
}
