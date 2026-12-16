//! Minimal RFC 6238 TOTP implementation.
//!
//! The app uses the standard SHA-1 / six-digit / 30-second parameters that
//! GitHub, GitLab, Proton and most other services use by default. Keeping the
//! implementation here avoids a dependency on an external OTP crate.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

pub const PERIOD: u64 = 30;
pub const DIGITS: u32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TotpError {
    EmptySecret,
    InvalidBase32,
    SecretTooShort,
}

impl fmt::Display for TotpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TotpError::EmptySecret => write!(f, "the secret is empty"),
            TotpError::InvalidBase32 => write!(f, "the secret is not valid Base32"),
            TotpError::SecretTooShort => write!(f, "the secret is too short"),
        }
    }
}

impl std::error::Error for TotpError {}

/// Returns the current Unix time in seconds. A clock before 1970 is treated as
/// the epoch instead of panicking.
pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Uppercases a secret and removes the characters users often copy from
/// formatted setup screens: spaces, hyphens and Base32 padding.
pub fn normalize_secret(secret: &str) -> String {
    secret
        .chars()
        .filter(|character| !character.is_whitespace() && *character != '-' && *character != '=')
        .flat_map(char::to_uppercase)
        .collect()
}

/// Decodes an RFC 4648 Base32 string without padding. Both padded and
/// unpadded secrets are accepted.
pub fn decode_base32(secret: &str) -> Result<Vec<u8>, TotpError> {
    let secret = normalize_secret(secret);
    if secret.is_empty() {
        return Err(TotpError::EmptySecret);
    }

    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    let mut output = Vec::with_capacity(secret.len() * 5 / 8);

    for character in secret.chars() {
        let value = match character {
            'A'..='Z' => character as u32 - 'A' as u32,
            '2'..='7' => character as u32 - '2' as u32 + 26,
            _ => return Err(TotpError::InvalidBase32),
        };
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            output.push((buffer >> bits) as u8);
            buffer &= (1u32 << bits) - 1;
        }
    }

    // A single Base32 character carries less than one byte and cannot form a
    // useful key. Reject obviously truncated secrets as well.
    if output.len() < 5 {
        return Err(TotpError::SecretTooShort);
    }

    Ok(output)
}

pub fn validate_secret(secret: &str) -> Result<(), TotpError> {
    decode_base32(secret).map(|_| ())
}

/// Encodes raw key bytes as an unpadded RFC 4648 Base32 string, the format
/// expected by `decode_base32` and by otpauth URIs.
pub fn encode_base32(data: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

    let mut output = String::with_capacity(data.len().div_ceil(5) * 8);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;

    for byte in data {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            output.push(ALPHABET[((buffer >> bits) & 0x1f) as usize] as char);
        }
        buffer &= (1u32 << bits) - 1;
    }
    if bits > 0 {
        output.push(ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize] as char);
    }
    output
}

/// Generates a six-digit TOTP code for `secret` at `unix_time`.
pub fn code_at(secret: &str, unix_time: u64) -> Result<String, TotpError> {
    let key = decode_base32(secret)?;
    let counter = unix_time / PERIOD;
    Ok(hotp(&key, counter, DIGITS))
}

pub fn code_now(secret: &str) -> Result<String, TotpError> {
    code_at(secret, unix_now())
}

/// Seconds until the current code expires, in the range 1..=30.
pub fn seconds_remaining(unix_time: u64) -> u64 {
    PERIOD - (unix_time % PERIOD)
}

/// The counter value for the current code. It changes exactly when a new code
/// becomes valid.
pub fn counter_at(unix_time: u64) -> u64 {
    unix_time / PERIOD
}

/// Formats a code as `123 456` for display. Copying always uses the plain
/// six-digit string.
pub fn format_code(code: &str) -> String {
    if code.len() == 6 {
        format!("{} {}", &code[..3], &code[3..])
    } else {
        code.to_string()
    }
}

fn hotp(key: &[u8], counter: u64, digits: u32) -> String {
    let hash = hmac_sha1(key, &counter.to_be_bytes());
    let offset = (hash[19] & 0x0f) as usize;
    let binary = ((hash[offset] as u32 & 0x7f) << 24)
        | ((hash[offset + 1] as u32) << 16)
        | ((hash[offset + 2] as u32) << 8)
        | (hash[offset + 3] as u32);
    let modulus = 10u32.pow(digits);
    format!("{:0width$}", binary % modulus, width = digits as usize)
}

fn hmac_sha1(key: &[u8], message: &[u8]) -> [u8; 20] {
    const BLOCK: usize = 64;

    let mut key_block = [0u8; BLOCK];
    if key.len() > BLOCK {
        key_block[..20].copy_from_slice(&sha1(key));
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut inner_pad = [0x36u8; BLOCK];
    let mut outer_pad = [0x5cu8; BLOCK];
    for index in 0..BLOCK {
        inner_pad[index] ^= key_block[index];
        outer_pad[index] ^= key_block[index];
    }

    let mut inner = Vec::with_capacity(BLOCK + message.len());
    inner.extend_from_slice(&inner_pad);
    inner.extend_from_slice(message);
    let inner_hash = sha1(&inner);

    let mut outer = Vec::with_capacity(BLOCK + inner_hash.len());
    outer.extend_from_slice(&outer_pad);
    outer.extend_from_slice(&inner_hash);
    sha1(&outer)
}

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut state: [u32; 5] = [
        0x6745_2301,
        0xefcd_ab89,
        0x98ba_dcfe,
        0x1032_5476,
        0xc3d2_e1f0,
    ];

    let bit_length = (data.len() as u64).wrapping_mul(8);
    let mut message = Vec::with_capacity(data.len() + 72);
    message.extend_from_slice(data);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_length.to_be_bytes());

    for chunk in message.chunks_exact(64) {
        let mut words = [0u32; 80];
        for (index, word) in words.iter_mut().take(16).enumerate() {
            let start = index * 4;
            *word = u32::from_be_bytes([
                chunk[start],
                chunk[start + 1],
                chunk[start + 2],
                chunk[start + 3],
            ]);
        }
        for index in 16..80 {
            words[index] =
                (words[index - 3] ^ words[index - 8] ^ words[index - 14] ^ words[index - 16])
                    .rotate_left(1);
        }

        let [mut a, mut b, mut c, mut d, mut e] = state;
        for (index, word) in words.iter().enumerate() {
            let (function, constant) = match index {
                0..=19 => ((b & c) | ((!b) & d), 0x5a82_7999),
                20..=39 => (b ^ c ^ d, 0x6ed9_eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdc),
                _ => (b ^ c ^ d, 0xca62_c1d6),
            };
            let temporary = a
                .rotate_left(5)
                .wrapping_add(function)
                .wrapping_add(e)
                .wrapping_add(constant)
                .wrapping_add(*word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temporary;
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
    }

    let mut output = [0u8; 20];
    for (index, word) in state.iter().enumerate() {
        output[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn sha1_known_vectors() {
        assert_eq!(hex(&sha1(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(
            hex(&sha1(b"abc")),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            hex(&sha1(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
    }

    #[test]
    fn hmac_sha1_known_vectors() {
        assert_eq!(
            hex(&hmac_sha1(
                b"key",
                b"The quick brown fox jumps over the lazy dog"
            )),
            "de7c9b85b8b78aa6bc8a7a36f70a90701c9db4d9"
        );
        assert_eq!(
            hex(&hmac_sha1(&[0x0b; 20], b"Hi There")),
            "b617318655057264e28bc0b6fb378c8ef146be00"
        );
    }

    #[test]
    fn hotp_rfc4226_vectors() {
        let key = b"12345678901234567890";
        let expected = [
            "755224", "287082", "359152", "969429", "338314", "254676", "287922", "162583",
            "399871", "520489",
        ];
        for (counter, code) in expected.iter().enumerate() {
            assert_eq!(hotp(key, counter as u64, 6), *code);
        }
    }

    #[test]
    fn totp_rfc6238_sha1_vector() {
        // RFC 6238 uses this ASCII secret. Base32 of "12345678901234567890"
        // is GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ.
        let secret = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
        assert_eq!(code_at(secret, 59).unwrap(), "287082");
        assert_eq!(code_at(secret, 1_111_111_109).unwrap(), "081804");
        assert_eq!(code_at(secret, 1_111_111_111).unwrap(), "050471");
        assert_eq!(code_at(secret, 1_234_567_890).unwrap(), "005924");
    }

    #[test]
    fn github_example_secret() {
        assert_eq!(
            code_at("L6M2Q6LTRO5YVJIR", 1_796_560_745).unwrap(),
            "574331"
        );
        assert_eq!(
            code_at("L6M2Q6LTRO5YVJIR", 1_796_560_775).unwrap(),
            "356664"
        );
    }

    #[test]
    fn secrets_are_normalized() {
        assert_eq!(
            normalize_secret(" l6m2-q6lt ro5y vjir=== "),
            "L6M2Q6LTRO5YVJIR"
        );
        assert_eq!(decode_base32("l6m2 q6lt-ro5y vjir").unwrap().len(), 10);
    }

    #[test]
    fn invalid_secrets_are_rejected() {
        assert_eq!(decode_base32(""), Err(TotpError::EmptySecret));
        assert_eq!(decode_base32("ABC1"), Err(TotpError::InvalidBase32));
        assert_eq!(decode_base32("A"), Err(TotpError::SecretTooShort));
    }

    #[test]
    fn base32_encoding_roundtrips() {
        for raw in [
            b"12345678901234567890".as_slice(),
            &[0x2d, 0x29, 0xe8, 0x6f, 0xb0, 0xf6, 0xf1, 0x74, 0x2a, 0x0d],
        ] {
            let encoded = encode_base32(raw);
            assert_eq!(decode_base32(&encoded).unwrap(), raw);
        }
        assert_eq!(encode_base32(b""), "");
        assert_eq!(encode_base32(b"f"), "MY");
        assert_eq!(
            encode_base32(b"12345678901234567890"),
            "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"
        );
    }

    #[test]
    fn countdown_wraps_at_thirty_seconds() {
        assert_eq!(seconds_remaining(0), 30);
        assert_eq!(seconds_remaining(1), 29);
        assert_eq!(seconds_remaining(29), 1);
        assert_eq!(seconds_remaining(30), 30);
        assert_eq!(counter_at(29), 0);
        assert_eq!(counter_at(30), 1);
    }

    #[test]
    fn codes_are_grouped_for_display() {
        assert_eq!(format_code("123456"), "123 456");
        assert_eq!(format_code("12345678"), "12345678");
    }
}
