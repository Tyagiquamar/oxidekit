pub mod convert;
pub mod tree;

use oxidekit_core::{OxideError, Result, SecurityLimits};
use serde_json::Value;
use serde_json_path::JsonPath;
use std::time::Instant;

pub const NUMERIC_LIMITATION_NOTE: &str = "OxideKit enables serde_json `arbitrary_precision` and `preserve_order`, \
so formatting, minifying, and key-order-preserving validation retain exact integer digits beyond 2^53. \
Conversions to TOML/YAML/f64-backed consumers may lose precision for integers outside signed 64-bit range or high-precision floats; warnings are reported explicitly.";

#[derive(Debug, Clone)]
pub struct JsonFormatResult {
    pub output: String,
    pub node_count: usize,
    pub max_depth: usize,
    pub large_integers: Vec<String>,
    pub elapsed_us: u128,
}

#[derive(Debug, Clone)]
pub struct JsonValidationReport {
    pub valid: bool,
    pub error: Option<String>,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub root_type: &'static str,
    pub node_count: usize,
    pub max_depth: usize,
    pub large_integers: Vec<String>,
}

/// Checks raw JSON depth and size before parsing deeply nested untrusted documents.
pub fn preflight_json(input: &str, limits: &SecurityLimits) -> Result<()> {
    if input.len() > limits.max_parse_bytes {
        return Err(OxideError::LimitExceeded(format!(
            "JSON input ({} bytes) exceeds limit ({} bytes)",
            input.len(),
            limits.max_parse_bytes
        )));
    }
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for b in input.bytes() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > limits.max_json_depth {
                    return Err(OxideError::LimitExceeded(format!(
                        "JSON nesting depth exceeds configured safety limit ({})",
                        limits.max_json_depth
                    )));
                }
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Ok(())
}

pub fn parse_json(input: &str, limits: &SecurityLimits) -> Result<Value> {
    preflight_json(input, limits)?;
    serde_json::from_str(input).map_err(|e| OxideError::Parse(format!("JSON syntax error: {e}")))
}

pub fn format_json(
    input: &str,
    indent: usize,
    limits: &SecurityLimits,
) -> Result<JsonFormatResult> {
    let start = Instant::now();
    let value = parse_json(input, limits)?;
    let (node_count, max_depth, large_integers) = inspect_value_metrics(&value);
    let output = if indent == 0 {
        serde_json::to_string(&value)
    } else if indent == 2 {
        serde_json::to_string_pretty(&value)
    } else {
        let mut buf = Vec::with_capacity(input.len());
        let spaces = vec![b' '; indent.min(8)];
        let formatter = serde_json::ser::PrettyFormatter::with_indent(&spaces);
        let mut ser = serde_json::Serializer::with_formatter(&mut buf, formatter);
        serde::Serialize::serialize(&value, &mut ser)
            .map_err(|e| OxideError::Conversion(e.to_string()))?;
        Ok(String::from_utf8(buf).unwrap_or_default())
    }
    .map_err(|e| OxideError::Conversion(e.to_string()))?;

    Ok(JsonFormatResult {
        output,
        node_count,
        max_depth,
        large_integers,
        elapsed_us: start.elapsed().as_micros(),
    })
}

pub fn minify_json(input: &str, limits: &SecurityLimits) -> Result<JsonFormatResult> {
    format_json(input, 0, limits)
}

pub fn validate_json(input: &str, limits: &SecurityLimits) -> JsonValidationReport {
    if let Err(err) = preflight_json(input, limits) {
        return JsonValidationReport {
            valid: false,
            error: Some(err.to_string()),
            line: None,
            column: None,
            root_type: "unknown",
            node_count: 0,
            max_depth: 0,
            large_integers: Vec::new(),
        };
    }
    match serde_json::from_str::<Value>(input) {
        Ok(value) => {
            let (node_count, max_depth, large_integers) = inspect_value_metrics(&value);
            JsonValidationReport {
                valid: true,
                error: None,
                line: None,
                column: None,
                root_type: value_kind(&value),
                node_count,
                max_depth,
                large_integers,
            }
        }
        Err(e) => JsonValidationReport {
            valid: false,
            error: Some(e.to_string()),
            line: Some(e.line()),
            column: Some(e.column()),
            root_type: "invalid",
            node_count: 0,
            max_depth: 0,
            large_integers: Vec::new(),
        },
    }
}

pub fn value_kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

pub fn inspect_value_metrics(root: &Value) -> (usize, usize, Vec<String>) {
    let mut nodes = 0usize;
    let mut max_depth = 0usize;
    let mut large_ints = Vec::new();
    let mut stack = vec![(root, 1usize)];
    while let Some((val, depth)) = stack.pop() {
        nodes += 1;
        if depth > max_depth {
            max_depth = depth;
        }
        match val {
            Value::Number(n) => {
                let raw = n.to_string();
                if !raw.contains('.') && !raw.contains('e') && !raw.contains('E') {
                    if let Ok(parsed) = raw.parse::<i128>() {
                        if parsed.unsigned_abs() > (1u128 << 53) - 1 && large_ints.len() < 16 {
                            large_ints.push(raw);
                        }
                    } else if large_ints.len() < 16 {
                        large_ints.push(raw);
                    }
                }
            }
            Value::Array(items) => {
                for item in items {
                    stack.push((item, depth + 1));
                }
            }
            Value::Object(map) => {
                for v in map.values() {
                    stack.push((v, depth + 1));
                }
            }
            _ => {}
        }
    }
    (nodes, max_depth, large_ints)
}

pub fn query_jsonpath(input: &str, path_expr: &str, limits: &SecurityLimits) -> Result<String> {
    let value = parse_json(input, limits)?;
    let path = JsonPath::parse(path_expr.trim())
        .map_err(|e| OxideError::InvalidInput(format!("invalid JSONPath expression: {e}")))?;
    let matches: Vec<&Value> = path.query(&value).all();
    serde_json::to_string_pretty(&matches).map_err(|e| OxideError::Conversion(e.to_string()))
}

#[derive(Debug, Clone)]
pub struct SchemaIssue {
    pub instance_path: String,
    pub message: String,
}

/// Validates JSON against a JSON Schema completely offline (no HTTP or file ref resolution).
pub fn validate_json_schema(
    instance_json: &str,
    schema_json: &str,
    limits: &SecurityLimits,
) -> Result<Vec<SchemaIssue>> {
    let instance = parse_json(instance_json, limits)?;
    let schema = parse_json(schema_json, limits)?;
    let validator = jsonschema::validator_for(&schema)
        .map_err(|e| OxideError::Validation(format!("invalid JSON Schema: {e}")))?;
    let issues = validator
        .iter_errors(&instance)
        .take(100)
        .map(|err| SchemaIssue {
            instance_path: err.instance_path().to_string(),
            message: err.to_string(),
        })
        .collect();
    Ok(issues)
}

#[derive(Debug, Clone)]
pub struct NdjsonReport {
    pub total_lines: usize,
    pub valid_records: usize,
    pub blank_lines: usize,
    pub errors: Vec<(usize, String)>,
}

pub fn inspect_ndjson(input: &str, limits: &SecurityLimits) -> NdjsonReport {
    let mut total_lines = 0;
    let mut valid_records = 0;
    let mut blank_lines = 0;
    let mut errors = Vec::new();
    for (idx, line) in input.lines().enumerate() {
        total_lines += 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            blank_lines += 1;
            continue;
        }
        match parse_json(trimmed, limits) {
            Ok(_) => valid_records += 1,
            Err(e) => {
                if errors.len() < 50 {
                    errors.push((idx + 1, e.to_string()));
                }
            }
        }
    }
    NdjsonReport {
        total_lines,
        valid_records,
        blank_lines,
        errors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_large_integers_and_key_order() {
        let input = r#"{"z":90071992547409931234567890,"a":1}"#;
        let res = format_json(input, 2, &SecurityLimits::default()).unwrap();
        assert!(res.output.contains("90071992547409931234567890"));
        let z_pos = res.output.find("\"z\"").unwrap();
        let a_pos = res.output.find("\"a\"").unwrap();
        assert!(z_pos < a_pos);
        assert_eq!(res.large_integers, vec!["90071992547409931234567890"]);
    }

    #[test]
    fn enforces_depth_limit() {
        let deep = "[".repeat(140) + &"]".repeat(140);
        assert!(matches!(
            parse_json(&deep, &SecurityLimits::default()),
            Err(OxideError::LimitExceeded(_))
        ));
    }

    #[test]
    fn jsonpath_and_schema_validation() {
        let data = r#"{"users":[{"name":"Ada","age":36},{"name":"Linus","age":56}]}"#;
        let out = query_jsonpath(data, "$.users[*].name", &SecurityLimits::default()).unwrap();
        assert!(out.contains("Ada") && out.contains("Linus"));

        let schema =
            r#"{"type":"object","required":["id"],"properties":{"id":{"type":"integer"}}}"#;
        let bad =
            validate_json_schema(r#"{"id":"oops"}"#, schema, &SecurityLimits::default()).unwrap();
        assert!(!bad.is_empty());
        let ok = validate_json_schema(r#"{"id":42}"#, schema, &SecurityLimits::default()).unwrap();
        assert!(ok.is_empty());
    }
}
