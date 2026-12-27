pub mod jwt;

use hmac::{Hmac, KeyInit, Mac};
use md5::Md5;
use oxidekit_core::{CancellationToken, OxideError, Result};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub const LEGACY_HASH_WARNING: &str = "Legacy algorithm: MD5 and SHA-1 are cryptographically broken against collisions. \
Use them only for compatibility and non-security checksum inspection; prefer SHA-256, SHA-512, or BLAKE3.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HashAlgorithm {
    Blake3,
    Sha256,
    Sha512,
    Md5,
    Sha1,
}

impl HashAlgorithm {
    pub const ALL: &'static [Self] = &[
        Self::Blake3,
        Self::Sha256,
        Self::Sha512,
        Self::Sha1,
        Self::Md5,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Blake3 => "BLAKE3",
            Self::Sha256 => "SHA-256",
            Self::Sha512 => "SHA-512",
            Self::Sha1 => "SHA-1 (legacy)",
            Self::Md5 => "MD5 (legacy)",
        }
    }

    pub const fn is_legacy(self) -> bool {
        matches!(self, Self::Md5 | Self::Sha1)
    }

    pub fn parse(name: &str) -> Result<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "blake3" => Ok(Self::Blake3),
            "sha256" | "sha-256" => Ok(Self::Sha256),
            "sha512" | "sha-512" => Ok(Self::Sha512),
            "sha1" | "sha-1" => Ok(Self::Sha1),
            "md5" => Ok(Self::Md5),
            other => Err(OxideError::InvalidInput(format!(
                "unsupported hash algorithm '{other}'"
            ))),
        }
    }
}

pub fn hash_bytes(bytes: &[u8], algo: HashAlgorithm) -> String {
    match algo {
        HashAlgorithm::Blake3 => blake3::hash(bytes).to_hex().to_string(),
        HashAlgorithm::Sha256 => hex::encode(Sha256::digest(bytes)),
        HashAlgorithm::Sha512 => hex::encode(Sha512::digest(bytes)),
        HashAlgorithm::Sha1 => hex::encode(Sha1::digest(bytes)),
        HashAlgorithm::Md5 => hex::encode(Md5::digest(bytes)),
    }
}

#[derive(Debug, Clone)]
pub struct MultiHashReport {
    pub blake3: String,
    pub sha256: String,
    pub sha512: String,
    pub sha1: String,
    pub md5: String,
}

pub fn hash_all_bytes(bytes: &[u8]) -> MultiHashReport {
    MultiHashReport {
        blake3: hash_bytes(bytes, HashAlgorithm::Blake3),
        sha256: hash_bytes(bytes, HashAlgorithm::Sha256),
        sha512: hash_bytes(bytes, HashAlgorithm::Sha512),
        sha1: hash_bytes(bytes, HashAlgorithm::Sha1),
        md5: hash_bytes(bytes, HashAlgorithm::Md5),
    }
}

pub fn hmac_sha256(key: &[u8], message: &[u8]) -> Result<String> {
    type HmacSha256 = Hmac<Sha256>;
    let mut mac = <HmacSha256 as KeyInit>::new_from_slice(key)
        .map_err(|e| OxideError::InvalidInput(format!("invalid HMAC key: {e}")))?;
    mac.update(message);
    Ok(hex::encode(mac.finalize().into_bytes()))
}

pub fn hmac_sha512(key: &[u8], message: &[u8]) -> Result<String> {
    type HmacSha512 = Hmac<Sha512>;
    let mut mac = <HmacSha512 as KeyInit>::new_from_slice(key)
        .map_err(|e| OxideError::InvalidInput(format!("invalid HMAC key: {e}")))?;
    mac.update(message);
    Ok(hex::encode(mac.finalize().into_bytes()))
}

pub fn hash_file_streaming(
    path: &Path,
    algo: HashAlgorithm,
    cancel: &CancellationToken,
) -> Result<String> {
    let mut file = File::open(path)?;
    let mut buf = vec![0u8; 256 * 1024];
    match algo {
        HashAlgorithm::Blake3 => {
            let mut hasher = blake3::Hasher::new();
            loop {
                if cancel.is_cancelled() {
                    return Err(OxideError::Cancelled);
                }
                let n = file.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
            }
            Ok(hasher.finalize().to_hex().to_string())
        }
        HashAlgorithm::Sha256 => {
            let mut hasher = Sha256::new();
            stream_digest(&mut file, &mut buf, &mut hasher, cancel)?;
            Ok(hex::encode(hasher.finalize()))
        }
        HashAlgorithm::Sha512 => {
            let mut hasher = Sha512::new();
            stream_digest(&mut file, &mut buf, &mut hasher, cancel)?;
            Ok(hex::encode(hasher.finalize()))
        }
        HashAlgorithm::Sha1 => {
            let mut hasher = Sha1::new();
            stream_digest(&mut file, &mut buf, &mut hasher, cancel)?;
            Ok(hex::encode(hasher.finalize()))
        }
        HashAlgorithm::Md5 => {
            let mut hasher = Md5::new();
            stream_digest(&mut file, &mut buf, &mut hasher, cancel)?;
            Ok(hex::encode(hasher.finalize()))
        }
    }
}

fn stream_digest<D: Digest>(
    file: &mut File,
    buf: &mut [u8],
    hasher: &mut D,
    cancel: &CancellationToken,
) -> Result<()> {
    loop {
        if cancel.is_cancelled() {
            return Err(OxideError::Cancelled);
        }
        let n = file.read(buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(())
}

pub fn constant_time_hex_eq(expected: &str, actual: &str) -> bool {
    let a = expected.trim().to_ascii_lowercase();
    let b = actual.trim().to_ascii_lowercase();
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn known_vectors_and_streaming_match() {
        assert_eq!(
            hash_bytes(b"hello", HashAlgorithm::Sha256),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
        assert_eq!(
            hash_bytes(b"hello", HashAlgorithm::Md5),
            "5d41402abc4b2a76b9719d911017c592"
        );
        assert_eq!(
            hash_bytes(b"hello", HashAlgorithm::Sha1),
            "aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d"
        );
        assert!(HashAlgorithm::Md5.is_legacy());
        assert!(!HashAlgorithm::Blake3.is_legacy());

        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        tmp.write_all(b"hello").unwrap();
        let streamed =
            hash_file_streaming(tmp.path(), HashAlgorithm::Blake3, &CancellationToken::new())
                .unwrap();
        assert_eq!(streamed, hash_bytes(b"hello", HashAlgorithm::Blake3));
        assert!(constant_time_hex_eq(&streamed.to_uppercase(), &streamed));

        let mac = hmac_sha256(b"key", b"The quick brown fox jumps over the lazy dog").unwrap();
        assert_eq!(
            mac,
            "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
        );
    }
}
