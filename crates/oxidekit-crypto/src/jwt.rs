use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use oxidekit_core::{OxideError, Result};
use serde_json::Value;
use zeroize::Zeroizing;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimTimestamp {
    pub claim: &'static str,
    pub unix_seconds: i64,
    pub iso_utc: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerificationStatus {
    /// Signature was NOT checked. Decoded content must be treated as untrusted.
    NotVerified,
    /// Signature verified locally with user-supplied verification material.
    Verified { algorithm: String },
    /// Signature verification attempted and failed.
    Failed { reason: String },
}

#[derive(Debug, Clone)]
pub struct JwtInspection {
    pub header_json: String,
    pub payload_json: String,
    pub algorithm: String,
    pub token_type: Option<String>,
    pub signature_present: bool,
    pub timestamps: Vec<ClaimTimestamp>,
    pub warnings: Vec<String>,
    pub verification: VerificationStatus,
}

/// Decodes a JWT locally without contacting any remote service or persisting secrets.
pub fn inspect_jwt(token: &str) -> Result<JwtInspection> {
    let trimmed = token
        .trim()
        .strip_prefix("Bearer ")
        .or_else(|| token.trim().strip_prefix("bearer "))
        .unwrap_or(token.trim());
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() != 3 {
        return Err(OxideError::InvalidInput(format!(
            "JWT must have 3 dot-separated segments, found {}",
            parts.len()
        )));
    }

    let header_bytes = URL_SAFE_NO_PAD
        .decode(parts[0].trim_end_matches('='))
        .map_err(|e| OxideError::InvalidInput(format!("invalid JWT header Base64URL: {e}")))?;
    let payload_bytes = URL_SAFE_NO_PAD
        .decode(parts[1].trim_end_matches('='))
        .map_err(|e| OxideError::InvalidInput(format!("invalid JWT payload Base64URL: {e}")))?;

    let header_val: Value = serde_json::from_slice(&header_bytes)
        .map_err(|e| OxideError::Parse(format!("JWT header is not valid JSON: {e}")))?;
    let payload_val: Value = serde_json::from_slice(&payload_bytes)
        .map_err(|e| OxideError::Parse(format!("JWT payload is not valid JSON: {e}")))?;

    let algorithm = header_val
        .get("alg")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    let token_type = header_val
        .get("typ")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let mut warnings = Vec::new();
    if algorithm.eq_ignore_ascii_case("none") {
        warnings.push(
            "Algorithm is 'none': token is unsigned and offers no integrity protection.".into(),
        );
    }
    if parts[2].is_empty() {
        warnings.push("Signature segment is empty.".into());
    }
    warnings.push("Decoded locally only. Signature has NOT been verified yet.".into());

    let now = Utc::now().timestamp();
    let mut timestamps = Vec::new();
    for claim in ["iat", "nbf", "exp"] {
        if let Some(ts) = extract_i64_claim(&payload_val, claim) {
            let iso_utc = DateTime::<Utc>::from_timestamp(ts, 0)
                .map(|dt| dt.to_rfc3339())
                .unwrap_or_else(|| "out-of-range timestamp".into());
            let delta = ts - now;
            let status = match claim {
                "exp" if delta < 0 => format!("Expired {}s ago", delta.abs()),
                "exp" => format!("Valid for {delta}s"),
                "nbf" if delta > 0 => format!("Not valid yet (starts in {delta}s)"),
                "nbf" => "Active".into(),
                _ if delta > 0 => format!("In the future (+{delta}s)"),
                _ => format!("Issued {}s ago", delta.abs()),
            };
            timestamps.push(ClaimTimestamp {
                claim,
                unix_seconds: ts,
                iso_utc,
                status,
            });
        }
    }

    Ok(JwtInspection {
        header_json: serde_json::to_string_pretty(&header_val).unwrap_or_default(),
        payload_json: serde_json::to_string_pretty(&payload_val).unwrap_or_default(),
        algorithm,
        token_type,
        signature_present: !parts[2].is_empty(),
        timestamps,
        warnings,
        verification: VerificationStatus::NotVerified,
    })
}

/// Verifies a JWT signature locally using caller-supplied secret or PEM public key.
/// Verification material is wrapped in `Zeroizing` and never stored.
pub fn verify_jwt_signature(
    token: &str,
    secret_or_pem: &str,
    validate_exp: bool,
) -> Result<JwtInspection> {
    let mut inspection = inspect_jwt(token)?;
    let trimmed = token
        .trim()
        .strip_prefix("Bearer ")
        .or_else(|| token.trim().strip_prefix("bearer "))
        .unwrap_or(token.trim());
    let material = Zeroizing::new(secret_or_pem.as_bytes().to_vec());

    let alg = match inspection.algorithm.as_str() {
        "HS256" => Algorithm::HS256,
        "HS384" => Algorithm::HS384,
        "HS512" => Algorithm::HS512,
        "RS256" => Algorithm::RS256,
        "RS384" => Algorithm::RS384,
        "RS512" => Algorithm::RS512,
        "ES256" => Algorithm::ES256,
        "ES384" => Algorithm::ES384,
        "EdDSA" => Algorithm::EdDSA,
        other => {
            inspection.verification = VerificationStatus::Failed {
                reason: format!("unsupported or insecure algorithm '{other}'"),
            };
            return Ok(inspection);
        }
    };

    let key = match alg {
        Algorithm::HS256 | Algorithm::HS384 | Algorithm::HS512 => {
            match DecodingKey::from_secret(&material) {
                Ok(k) => k,
                Err(e) => {
                    inspection.verification = VerificationStatus::Failed {
                        reason: format!("invalid HMAC secret: {e}"),
                    };
                    return Ok(inspection);
                }
            }
        }
        Algorithm::RS256 | Algorithm::RS384 | Algorithm::RS512 => {
            match DecodingKey::from_rsa_pem(&material) {
                Ok(k) => k,
                Err(e) => {
                    inspection.verification = VerificationStatus::Failed {
                        reason: format!("invalid RSA PEM public key: {e}"),
                    };
                    return Ok(inspection);
                }
            }
        }
        Algorithm::ES256 | Algorithm::ES384 => match DecodingKey::from_ec_pem(&material) {
            Ok(k) => k,
            Err(e) => {
                inspection.verification = VerificationStatus::Failed {
                    reason: format!("invalid EC PEM public key: {e}"),
                };
                return Ok(inspection);
            }
        },
        Algorithm::EdDSA => match DecodingKey::from_ed_pem(&material) {
            Ok(k) => k,
            Err(e) => {
                inspection.verification = VerificationStatus::Failed {
                    reason: format!("invalid EdDSA PEM public key: {e}"),
                };
                return Ok(inspection);
            }
        },
        _ => unreachable!(),
    };

    let mut validation = Validation::new(alg);
    validation.validate_exp = validate_exp;
    validation.validate_aud = false;
    validation.required_spec_claims.clear();

    match decode::<Value>(trimmed, &key, &validation) {
        Ok(_) => {
            inspection
                .warnings
                .retain(|w| !w.contains("NOT been verified"));
            inspection.verification = VerificationStatus::Verified {
                algorithm: inspection.algorithm.clone(),
            };
        }
        Err(e) => {
            inspection.verification = VerificationStatus::Failed {
                reason: e.to_string(),
            };
        }
    }
    Ok(inspection)
}

fn extract_i64_claim(payload: &Value, key: &str) -> Option<i64> {
    let val = payload.get(key)?;
    if let Some(n) = val.as_i64() {
        return Some(n);
    }
    // Handle serde_json arbitrary_precision stringified numbers gracefully
    val.as_number()
        .and_then(|n| n.to_string().parse::<i64>().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonwebtoken::{EncodingKey, Header, encode};

    #[test]
    fn decodes_and_verifies_hs256_jwt() {
        let claims = serde_json::json!({
            "sub": "oxidekit-user",
            "iat": 1_700_000_000,
            "exp": 4_102_444_800i64
        });
        let secret = "super-secret-test-key-32-bytes!!";
        let token = encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &EncodingKey::from_secret(secret.as_bytes()).unwrap(),
        )
        .unwrap();

        let decoded = inspect_jwt(&token).unwrap();
        assert_eq!(decoded.verification, VerificationStatus::NotVerified);
        assert_eq!(decoded.algorithm, "HS256");
        assert_eq!(decoded.timestamps.len(), 2);

        let verified = verify_jwt_signature(&token, secret, true).unwrap();
        assert!(matches!(
            verified.verification,
            VerificationStatus::Verified { .. }
        ));

        let wrong = verify_jwt_signature(&token, "wrong-secret", true).unwrap();
        assert!(matches!(
            wrong.verification,
            VerificationStatus::Failed { .. }
        ));
    }
}
