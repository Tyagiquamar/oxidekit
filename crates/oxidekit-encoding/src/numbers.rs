use oxidekit_core::{OxideError, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberConversion {
    pub negative: bool,
    pub binary: String,
    pub octal: String,
    pub decimal: String,
    pub hexadecimal: String,
    pub bit_length: usize,
}

/// Converts arbitrarily large signed integers between bases 2, 8, 10, and 16 without f64 loss.
pub fn convert_integer_base(input: &str, input_radix: u32) -> Result<NumberConversion> {
    if !matches!(input_radix, 2 | 8 | 10 | 16) {
        return Err(OxideError::InvalidInput(format!(
            "unsupported radix {input_radix}; expected 2, 8, 10, or 16"
        )));
    }
    let trimmed = input.trim().replace('_', "");
    if trimmed.is_empty() {
        return Err(OxideError::InvalidInput("empty number".into()));
    }
    let (negative, rest) = if let Some(r) = trimmed.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix('+') {
        (false, r)
    } else {
        (false, trimmed.as_str())
    };
    let digits_str = match input_radix {
        16 => rest
            .strip_prefix("0x")
            .or_else(|| rest.strip_prefix("0X"))
            .unwrap_or(rest),
        2 => rest
            .strip_prefix("0b")
            .or_else(|| rest.strip_prefix("0B"))
            .unwrap_or(rest),
        8 => rest
            .strip_prefix("0o")
            .or_else(|| rest.strip_prefix("0O"))
            .unwrap_or(rest),
        _ => rest,
    };
    if digits_str.is_empty() {
        return Err(OxideError::InvalidInput("no digits provided".into()));
    }

    // Little-endian base-2^32 limbs
    let mut limbs: Vec<u32> = vec![0];
    for ch in digits_str.chars() {
        let d = ch.to_digit(input_radix).ok_or_else(|| {
            OxideError::InvalidInput(format!("invalid base-{input_radix} digit '{ch}'"))
        })?;
        let mut carry = d as u64;
        for limb in &mut limbs {
            let v = (*limb as u64) * (input_radix as u64) + carry;
            *limb = v as u32;
            carry = v >> 32;
        }
        if carry > 0 {
            limbs.push(carry as u32);
        }
    }
    while limbs.len() > 1 && *limbs.last().unwrap() == 0 {
        limbs.pop();
    }
    let is_zero = limbs.len() == 1 && limbs[0] == 0;
    let effective_neg = negative && !is_zero;
    let bit_length = if is_zero {
        1
    } else {
        let top = *limbs.last().unwrap();
        (limbs.len() - 1) * 32 + (32 - top.leading_zeros() as usize)
    };
    let fmt_radix = |radix: u32, prefix: &str| {
        let raw = limbs_to_radix(&limbs, radix);
        if effective_neg {
            format!("-{prefix}{raw}")
        } else {
            format!("{prefix}{raw}")
        }
    };

    Ok(NumberConversion {
        negative: effective_neg,
        binary: fmt_radix(2, "0b"),
        octal: fmt_radix(8, "0o"),
        decimal: fmt_radix(10, ""),
        hexadecimal: fmt_radix(16, "0x"),
        bit_length,
    })
}

fn limbs_to_radix(limbs: &[u32], radix: u32) -> String {
    if limbs.len() == 1 && limbs[0] == 0 {
        return "0".into();
    }
    let mut tmp = limbs.to_vec();
    let mut out = Vec::new();
    const DIGITS: &[u8] = b"0123456789abcdef";
    while !(tmp.len() == 1 && tmp[0] == 0) {
        let mut rem = 0u64;
        for limb in tmp.iter_mut().rev() {
            let cur = (rem << 32) | (*limb as u64);
            *limb = (cur / radix as u64) as u32;
            rem = cur % radix as u64;
        }
        while tmp.len() > 1 && *tmp.last().unwrap() == 0 {
            tmp.pop();
        }
        out.push(DIGITS[rem as usize] as char);
    }
    out.iter().rev().collect()
}

#[derive(Debug, Clone)]
pub struct ByteSizeConversion {
    pub bytes: u128,
    pub kb: f64,
    pub mb: f64,
    pub gb: f64,
    pub tb: f64,
    pub kib: f64,
    pub mib: f64,
    pub gib: f64,
    pub tib: f64,
    pub bits: u128,
}

pub fn convert_byte_size(value: f64, unit: &str) -> Result<ByteSizeConversion> {
    if !value.is_finite() || value < 0.0 {
        return Err(OxideError::InvalidInput(
            "byte size must be a finite non-negative number".into(),
        ));
    }
    let mult: f64 = match unit.trim().to_ascii_lowercase().as_str() {
        "b" | "bytes" => 1.0,
        "kb" => 1_000.0,
        "mb" => 1_000_000.0,
        "gb" => 1_000_000_000.0,
        "tb" => 1_000_000_000_000.0,
        "kib" => 1024.0,
        "mib" => 1024.0_f64.powi(2),
        "gib" => 1024.0_f64.powi(3),
        "tib" => 1024.0_f64.powi(4),
        other => {
            return Err(OxideError::InvalidInput(format!(
                "unknown byte unit: {other}"
            )));
        }
    };
    let b = value * mult;
    let bytes = b.round() as u128;
    Ok(ByteSizeConversion {
        bytes,
        kb: b / 1_000.0,
        mb: b / 1_000_000.0,
        gb: b / 1_000_000_000.0,
        tb: b / 1_000_000_000_000.0,
        kib: b / 1024.0,
        mib: b / 1024.0_f64.powi(2),
        gib: b / 1024.0_f64.powi(3),
        tib: b / 1024.0_f64.powi(4),
        bits: bytes.saturating_mul(8),
    })
}

#[derive(Debug, Clone)]
pub struct Ieee754View {
    pub bits_label: &'static str,
    pub value_repr: String,
    pub raw_hex: String,
    pub sign_bit: u8,
    pub exponent_bits: String,
    pub exponent_raw: u64,
    pub exponent_unbiased: i32,
    pub mantissa_bits: String,
    pub classification: &'static str,
}

pub fn inspect_f32(value: f32) -> Ieee754View {
    let bits = value.to_bits();
    let sign_bit = ((bits >> 31) & 1) as u8;
    let exp = (bits >> 23) & 0xFF;
    let mant = bits & 0x7F_FFFF;
    Ieee754View {
        bits_label: "f32 (binary32)",
        value_repr: format!("{value:?}"),
        raw_hex: format!("0x{bits:08X}"),
        sign_bit,
        exponent_bits: format!("{exp:08b}"),
        exponent_raw: exp as u64,
        exponent_unbiased: if exp == 0 { -126 } else { exp as i32 - 127 },
        mantissa_bits: format!("{mant:023b}"),
        classification: classify_f32(value),
    }
}

pub fn inspect_f64(value: f64) -> Ieee754View {
    let bits = value.to_bits();
    let sign_bit = ((bits >> 63) & 1) as u8;
    let exp = (bits >> 52) & 0x7FF;
    let mant = bits & 0x000F_FFFF_FFFF_FFFF;
    Ieee754View {
        bits_label: "f64 (binary64)",
        value_repr: format!("{value:?}"),
        raw_hex: format!("0x{bits:016X}"),
        sign_bit,
        exponent_bits: format!("{exp:011b}"),
        exponent_raw: exp,
        exponent_unbiased: if exp == 0 { -1022 } else { exp as i32 - 1023 },
        mantissa_bits: format!("{mant:052b}"),
        classification: classify_f64(value),
    }
}

fn classify_f32(v: f32) -> &'static str {
    match v.classify() {
        std::num::FpCategory::Nan => "NaN",
        std::num::FpCategory::Infinite => "Infinity",
        std::num::FpCategory::Zero => "Zero",
        std::num::FpCategory::Subnormal => "Subnormal",
        std::num::FpCategory::Normal => "Normal",
    }
}

fn classify_f64(v: f64) -> &'static str {
    match v.classify() {
        std::num::FpCategory::Nan => "NaN",
        std::num::FpCategory::Infinite => "Infinity",
        std::num::FpCategory::Zero => "Zero",
        std::num::FpCategory::Subnormal => "Subnormal",
        std::num::FpCategory::Normal => "Normal",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_arbitrary_precision_integers() {
        let big = "1234567890123456789012345678901234567890";
        let conv = convert_integer_base(big, 10).unwrap();
        let back = convert_integer_base(&conv.hexadecimal, 16).unwrap();
        assert_eq!(back.decimal, big);
        assert!(conv.bit_length > 128);
    }

    #[test]
    fn inspects_ieee754() {
        let v = inspect_f32(0.15625);
        assert_eq!(v.sign_bit, 0);
        assert_eq!(v.raw_hex, "0x3E200000");
        assert_eq!(v.classification, "Normal");

        let v64 = inspect_f64(f64::NAN);
        assert_eq!(v64.classification, "NaN");
    }
}
