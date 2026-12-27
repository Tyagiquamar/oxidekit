use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use cron::Schedule;
use oxidekit_core::{OxideError, Result};
use rand::RngExt;
use std::str::FromStr;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UuidVersion {
    V4,
    V7,
}

#[derive(Debug, Clone, Copy)]
pub struct UuidOptions {
    pub version: UuidVersion,
    pub count: usize,
    pub uppercase: bool,
    pub hyphens: bool,
    pub urn: bool,
}

impl Default for UuidOptions {
    fn default() -> Self {
        Self {
            version: UuidVersion::V4,
            count: 5,
            uppercase: false,
            hyphens: true,
            urn: false,
        }
    }
}

pub fn generate_uuids(opts: UuidOptions) -> Vec<String> {
    let count = opts.count.clamp(1, 500);
    (0..count)
        .map(|_| {
            let id = match opts.version {
                UuidVersion::V4 => Uuid::new_v4(),
                UuidVersion::V7 => Uuid::now_v7(),
            };
            let mut s = if opts.urn {
                id.urn().to_string()
            } else if opts.hyphens {
                id.hyphenated().to_string()
            } else {
                id.simple().to_string()
            };
            if opts.uppercase {
                s = s.to_uppercase();
            }
            s
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
pub struct PasswordOptions {
    pub length: usize,
    pub lowercase: bool,
    pub uppercase: bool,
    pub digits: bool,
    pub symbols: bool,
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: 24,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
        }
    }
}

pub fn generate_password(opts: PasswordOptions) -> Result<String> {
    let mut alphabet = Vec::new();
    if opts.lowercase {
        alphabet.extend_from_slice(b"abcdefghijklmnopqrstuvwxyz");
    }
    if opts.uppercase {
        alphabet.extend_from_slice(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    }
    if opts.digits {
        alphabet.extend_from_slice(b"0123456789");
    }
    if opts.symbols {
        alphabet.extend_from_slice(b"!@#$%^&*()-_=+[]{};:,.?");
    }
    if alphabet.is_empty() {
        return Err(OxideError::InvalidInput(
            "select at least one character class".into(),
        ));
    }
    let len = opts.length.clamp(4, 256);
    let mut rng = rand::rng();
    let mut out = String::with_capacity(len);
    for _ in 0..len {
        let idx = rng.random_range(0..alphabet.len());
        out.push(alphabet[idx] as char);
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct TimestampConversion {
    pub unix_seconds: i64,
    pub unix_millis: i128,
    pub unix_nanos: i128,
    pub iso_utc: String,
    pub rfc2822_utc: String,
    pub target_tz: String,
    pub target_tz_formatted: String,
}

pub fn convert_timestamp(input: &str, tz_name: &str) -> Result<TimestampConversion> {
    let trimmed = input.trim();
    let tz: Tz = tz_name
        .trim()
        .parse()
        .map_err(|_| OxideError::InvalidInput(format!("unknown IANA timezone '{tz_name}'")))?;

    let dt: DateTime<Utc> = if trimmed.eq_ignore_ascii_case("now") || trimmed.is_empty() {
        Utc::now()
    } else if let Ok(raw) = trimmed.parse::<i128>() {
        let abs = raw.unsigned_abs();
        if abs >= 1_000_000_000_000_000_000 {
            let secs = raw.div_euclid(1_000_000_000) as i64;
            let nanos = raw.rem_euclid(1_000_000_000) as u32;
            DateTime::<Utc>::from_timestamp(secs, nanos).ok_or_else(|| {
                OxideError::InvalidInput("nanosecond timestamp out of range".into())
            })?
        } else if abs >= 1_000_000_000_000 {
            let secs = raw.div_euclid(1_000) as i64;
            let nanos = (raw.rem_euclid(1_000) * 1_000_000) as u32;
            DateTime::<Utc>::from_timestamp(secs, nanos).ok_or_else(|| {
                OxideError::InvalidInput("millisecond timestamp out of range".into())
            })?
        } else {
            DateTime::<Utc>::from_timestamp(raw as i64, 0)
                .ok_or_else(|| OxideError::InvalidInput("second timestamp out of range".into()))?
        }
    } else if let Ok(fixed) = DateTime::parse_from_rfc3339(trimmed) {
        fixed.with_timezone(&Utc)
    } else if let Ok(fixed) = DateTime::parse_from_rfc2822(trimmed) {
        fixed.with_timezone(&Utc)
    } else if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S") {
        tz.from_local_datetime(&naive)
            .single()
            .ok_or_else(|| OxideError::InvalidInput("ambiguous or invalid local datetime".into()))?
            .with_timezone(&Utc)
    } else {
        return Err(OxideError::InvalidInput(
            "expected Unix s/ms/ns integer, RFC 3339/ISO 8601, RFC 2822, 'YYYY-MM-DD HH:MM:SS', or 'now'".into(),
        ));
    };

    let local = dt.with_timezone(&tz);
    Ok(TimestampConversion {
        unix_seconds: dt.timestamp(),
        unix_millis: dt.timestamp_millis() as i128,
        unix_nanos: dt
            .timestamp_nanos_opt()
            .map(|n| n as i128)
            .unwrap_or_else(|| {
                dt.timestamp() as i128 * 1_000_000_000 + dt.timestamp_subsec_nanos() as i128
            }),
        iso_utc: dt.to_rfc3339(),
        rfc2822_utc: dt.to_rfc2822(),
        target_tz: tz.to_string(),
        target_tz_formatted: local.to_rfc3339(),
    })
}

pub fn format_duration_breakdown(seconds: f64) -> Result<String> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(OxideError::InvalidInput(
            "duration must be finite and non-negative".into(),
        ));
    }
    let total = seconds.floor() as u64;
    let days = total / 86_400;
    let hours = (total % 86_400) / 3_600;
    let mins = (total % 3_600) / 60;
    let secs = total % 60;
    let ms = ((seconds - seconds.floor()) * 1_000.0).round() as u64;
    Ok(format!(
        "{days}d {hours}h {mins}m {secs}s {ms}ms ({:.0} ms total)",
        seconds * 1_000.0
    ))
}

#[derive(Debug, Clone)]
pub struct CronPreview {
    pub normalized_expression: String,
    pub explanation: String,
    pub upcoming_utc: Vec<String>,
}

/// Accepts both 5-field standard cron (`min hour dom mon dow`) and 6/7-field cron with seconds.
pub fn preview_cron(expression: &str, count: usize) -> Result<CronPreview> {
    let trimmed = expression.trim();
    let fields: Vec<&str> = trimmed.split_whitespace().collect();
    let normalized = if fields.len() == 5 {
        format!("0 {trimmed}")
    } else if fields.len() == 6 || fields.len() == 7 {
        trimmed.to_string()
    } else {
        return Err(OxideError::InvalidInput(
            "cron expression must have 5, 6, or 7 whitespace-separated fields".into(),
        ));
    };

    let schedule = Schedule::from_str(&normalized)
        .map_err(|e| OxideError::InvalidInput(format!("invalid cron expression: {e}")))?;
    let norm_fields: Vec<&str> = normalized.split_whitespace().collect();
    let explanation = format!(
        "Second: {}, Minute: {}, Hour: {}, Day-of-month: {}, Month: {}, Day-of-week: {}",
        norm_fields[0],
        norm_fields[1],
        norm_fields[2],
        norm_fields[3],
        norm_fields[4],
        norm_fields[5]
    );
    let upcoming_utc: Vec<String> = schedule
        .upcoming(Utc)
        .take(count.clamp(1, 20))
        .map(|dt| dt.to_rfc3339())
        .collect();
    Ok(CronPreview {
        normalized_expression: normalized,
        explanation,
        upcoming_utc,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColorConversion {
    pub hex: String,
    pub rgb: (u8, u8, u8),
    pub hsl: (f64, f64, f64),
}

pub fn convert_hex_color(input: &str) -> Result<ColorConversion> {
    let s = input.trim().strip_prefix('#').unwrap_or(input.trim());
    let expanded = if s.len() == 3 {
        s.chars().flat_map(|c| [c, c]).collect::<String>()
    } else if s.len() == 6 {
        s.to_string()
    } else {
        return Err(OxideError::InvalidInput(
            "expected #RGB or #RRGGBB hex color".into(),
        ));
    };
    let r = u8::from_str_radix(&expanded[0..2], 16)
        .map_err(|_| OxideError::InvalidInput("invalid red channel".into()))?;
    let g = u8::from_str_radix(&expanded[2..4], 16)
        .map_err(|_| OxideError::InvalidInput("invalid green channel".into()))?;
    let b = u8::from_str_radix(&expanded[4..6], 16)
        .map_err(|_| OxideError::InvalidInput("invalid blue channel".into()))?;

    let rf = r as f64 / 255.0;
    let gf = g as f64 / 255.0;
    let bf = b as f64 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) / 2.0;
    let d = max - min;
    let (h, sat) = if d.abs() < f64::EPSILON {
        (0.0, 0.0)
    } else {
        let sat = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        let mut h = if (max - rf).abs() < f64::EPSILON {
            (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
        } else if (max - gf).abs() < f64::EPSILON {
            (bf - rf) / d + 2.0
        } else {
            (rf - gf) / d + 4.0
        };
        h *= 60.0;
        (h, sat * 100.0)
    };
    Ok(ColorConversion {
        hex: format!("#{:02X}{:02X}{:02X}", r, g, b),
        rgb: (r, g, b),
        hsl: (h, sat, l * 100.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuids_and_passwords() {
        let v4 = generate_uuids(UuidOptions::default());
        assert_eq!(v4.len(), 5);
        assert!(Uuid::parse_str(&v4[0]).is_ok());

        let v7 = generate_uuids(UuidOptions {
            version: UuidVersion::V7,
            count: 2,
            uppercase: true,
            hyphens: false,
            urn: false,
        });
        assert_eq!(v7[0].len(), 32);
        let pw = generate_password(PasswordOptions::default()).unwrap();
        assert_eq!(pw.len(), 24);
    }

    #[test]
    fn timestamps_cron_and_color() {
        let ts = convert_timestamp("1700000000", "Asia/Kolkata").unwrap();
        assert_eq!(ts.unix_seconds, 1_700_000_000);
        assert_eq!(ts.unix_millis, 1_700_000_000_000);
        assert!(ts.target_tz_formatted.contains("+05:30"));

        let cron = preview_cron("*/15 * * * *", 3).unwrap();
        assert_eq!(cron.upcoming_utc.len(), 3);

        let color = convert_hex_color("#D95F2B").unwrap();
        assert_eq!(color.rgb, (217, 95, 43));
    }
}
