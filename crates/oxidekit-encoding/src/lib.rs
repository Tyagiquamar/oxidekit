pub mod numbers;
pub mod text;

use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD},
};
use oxidekit_core::{OxideError, Result};
use serde::{Deserialize, Serialize};
use url::form_urlencoded;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Base64Variant {
    Standard,
    StandardNoPad,
    UrlSafe,
    UrlSafeNoPad,
}

impl Base64Variant {
    pub const ALL: &'static [Self] = &[
        Self::Standard,
        Self::StandardNoPad,
        Self::UrlSafe,
        Self::UrlSafeNoPad,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard (padded)",
            Self::StandardNoPad => "Standard (no padding)",
            Self::UrlSafe => "URL-safe (padded)",
            Self::UrlSafeNoPad => "URL-safe (no padding)",
        }
    }
}

pub fn base64_encode(bytes: &[u8], variant: Base64Variant) -> String {
    match variant {
        Base64Variant::Standard => STANDARD.encode(bytes),
        Base64Variant::StandardNoPad => STANDARD_NO_PAD.encode(bytes),
        Base64Variant::UrlSafe => URL_SAFE.encode(bytes),
        Base64Variant::UrlSafeNoPad => URL_SAFE_NO_PAD.encode(bytes),
    }
}

pub fn base64_decode(input: &str, variant: Base64Variant) -> Result<Vec<u8>> {
    let raw_bytes = input.as_bytes();
    let cleaned_buf: Vec<u8>;
    let slice: &[u8] = if raw_bytes.iter().any(|b| b.is_ascii_whitespace()) {
        cleaned_buf = raw_bytes
            .iter()
            .copied()
            .filter(|b| !b.is_ascii_whitespace())
            .collect();
        &cleaned_buf
    } else {
        raw_bytes
    };
    let res = match variant {
        Base64Variant::Standard => STANDARD.decode(slice),
        Base64Variant::StandardNoPad => STANDARD_NO_PAD.decode(trim_eq(slice)),
        Base64Variant::UrlSafe => URL_SAFE.decode(slice),
        Base64Variant::UrlSafeNoPad => URL_SAFE_NO_PAD.decode(trim_eq(slice)),
    };
    res.map_err(|e| OxideError::InvalidInput(format!("invalid Base64 input: {e}")))
}

fn trim_eq(mut bytes: &[u8]) -> &[u8] {
    while let Some(b'=') = bytes.last() {
        bytes = &bytes[..bytes.len() - 1];
    }
    bytes
}

#[derive(Debug, Clone)]
pub struct DecodedTextReport {
    pub bytes: Vec<u8>,
    pub utf8_valid: bool,
    pub text: String,
}

pub fn base64_decode_report(input: &str, variant: Base64Variant) -> Result<DecodedTextReport> {
    let bytes = base64_decode(input, variant)?;
    match String::from_utf8(bytes.clone()) {
        Ok(text) => Ok(DecodedTextReport {
            bytes,
            utf8_valid: true,
            text,
        }),
        Err(_) => Ok(DecodedTextReport {
            text: format!(
                "<binary payload: {} bytes>\nHex: {}",
                bytes.len(),
                hex_encode(&bytes, true)
            ),
            bytes,
            utf8_valid: false,
        }),
    }
}

pub fn url_encode_component(input: &str) -> String {
    form_urlencoded::byte_serialize(input.as_bytes()).collect()
}

pub fn url_encode_path_like(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            use std::fmt::Write;
            let _ = write!(&mut out, "%{b:02X}");
        }
    }
    out
}

pub fn url_decode(input: &str, plus_as_space: bool) -> Result<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' if plus_as_space => {
                out.push(b' ');
                i += 1;
            }
            b'%' => {
                if i + 2 >= bytes.len() {
                    return Err(OxideError::InvalidInput(
                        "truncated percent-escape sequence at end of input".into(),
                    ));
                }
                let hi = hex_nibble(bytes[i + 1])?;
                let lo = hex_nibble(bytes[i + 2])?;
                out.push((hi << 4) | lo);
                i += 3;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out)
        .map_err(|e| OxideError::InvalidInput(format!("decoded bytes are not valid UTF-8: {e}")))
}

fn hex_nibble(b: u8) -> Result<u8> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(OxideError::InvalidInput(format!(
            "invalid hex digit '{}' in percent-escape",
            b as char
        ))),
    }
}

pub fn html_encode(input: &str) -> String {
    html_escape::encode_safe(input).into_owned()
}

pub fn html_decode(input: &str) -> String {
    html_escape::decode_html_entities(input).into_owned()
}

pub fn hex_encode(bytes: &[u8], spaced: bool) -> String {
    if !spaced {
        return hex::encode(bytes);
    }
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn hex_decode(input: &str) -> Result<Vec<u8>> {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ':' && *c != '-')
        .collect();
    let stripped = cleaned
        .strip_prefix("0x")
        .or_else(|| cleaned.strip_prefix("0X"))
        .unwrap_or(&cleaned);
    hex::decode(stripped).map_err(|e| OxideError::InvalidInput(format!("invalid hex input: {e}")))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnicodeCharInfo {
    pub index: usize,
    pub ch: char,
    pub codepoint: String,
    pub utf8_hex: String,
    pub utf16_hex: String,
    pub is_ascii: bool,
    pub category: &'static str,
}

pub fn inspect_unicode(input: &str, max_chars: usize) -> Vec<UnicodeCharInfo> {
    input
        .chars()
        .take(max_chars)
        .enumerate()
        .map(|(index, ch)| {
            let mut u8_buf = [0u8; 4];
            let u8_slice = ch.encode_utf8(&mut u8_buf);
            let utf8_hex = u8_slice
                .as_bytes()
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join(" ");
            let mut u16_buf = [0u16; 2];
            let u16_slice = ch.encode_utf16(&mut u16_buf);
            let utf16_hex = u16_slice
                .iter()
                .map(|u| format!("{u:04X}"))
                .collect::<Vec<_>>()
                .join(" ");
            let category = if ch.is_control() {
                "Control"
            } else if ch.is_ascii_alphabetic() {
                "ASCII Letter"
            } else if ch.is_ascii_digit() {
                "ASCII Digit"
            } else if ch.is_whitespace() {
                "Whitespace"
            } else if ch.is_ascii_punctuation() {
                "ASCII Punctuation"
            } else if ch.is_alphabetic() {
                "Unicode Letter"
            } else if ch.is_numeric() {
                "Unicode Number"
            } else {
                "Symbol / Other"
            };
            UnicodeCharInfo {
                index,
                ch,
                codepoint: format!("U+{:04X}", ch as u32),
                utf8_hex,
                utf16_hex,
                is_ascii: ch.is_ascii(),
                category,
            }
        })
        .collect()
}

pub fn validate_utf8(bytes: &[u8]) -> std::result::Result<(), (usize, String)> {
    match std::str::from_utf8(bytes) {
        Ok(_) => Ok(()),
        Err(e) => Err((e.valid_up_to(), e.to_string())),
    }
}

pub fn extract_url_query_params(input: &str) -> Vec<(String, String)> {
    if let Ok(parsed) = url::Url::parse(input.trim()) {
        return parsed.query_pairs().into_owned().collect();
    }
    let query = input.trim().strip_prefix('?').unwrap_or(input.trim());
    form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn base64_variants_round_trip() {
        let data = b"OxideKit > DevToys? Yes! \x00\xff";
        for v in Base64Variant::ALL {
            let enc = base64_encode(data, *v);
            let dec = base64_decode(&enc, *v).unwrap();
            assert_eq!(dec, data);
        }
    }

    #[test]
    fn base64_invalid_rejected() {
        assert!(base64_decode("!!!not-base64!!!", Base64Variant::Standard).is_err());
    }

    #[test]
    fn url_and_html_and_hex_round_trip() {
        let sample = "hello world & rust=100% /🦀";
        assert_eq!(
            url_decode(&url_encode_component(sample), true).unwrap(),
            sample
        );
        assert_eq!(
            url_decode(&url_encode_path_like(sample), false).unwrap(),
            sample
        );
        assert!(url_decode("%2", false).is_err());
        assert_eq!(
            html_decode(&html_encode("<script>alert('x')</script>")),
            "<script>alert('x')</script>"
        );
        assert_eq!(
            hex_decode(&hex_encode(b"\xde\xad\xbe\xef", true)).unwrap(),
            b"\xde\xad\xbe\xef"
        );
        assert_eq!(hex_decode("0xdeadbeef").unwrap(), b"\xde\xad\xbe\xef");
    }

    #[test]
    fn unicode_and_utf8_inspection() {
        let info = inspect_unicode("A🦀", 10);
        assert_eq!(info.len(), 2);
        assert_eq!(info[0].codepoint, "U+0041");
        assert_eq!(info[1].codepoint, "U+1F980");
        assert_eq!(info[1].utf8_hex, "F0 9F A6 80");
        assert!(validate_utf8(b"valid").is_ok());
        assert_eq!(validate_utf8(&[b'a', 0xff]).unwrap_err().0, 1);
    }

    proptest! {
        #[test]
        fn prop_base64_roundtrip(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
            let enc = base64_encode(&bytes, Base64Variant::Standard);
            prop_assert_eq!(base64_decode(&enc, Base64Variant::Standard).unwrap(), bytes);
        }

        #[test]
        fn prop_hex_roundtrip(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
            let enc = hex_encode(&bytes, false);
            prop_assert_eq!(hex_decode(&enc).unwrap(), bytes);
        }
    }
}
