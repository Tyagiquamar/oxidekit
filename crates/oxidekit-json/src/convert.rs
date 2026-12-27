use crate::parse_json;
use oxidekit_core::{OxideError, Result, SecurityLimits};
use quick_xml::{
    Reader, Writer,
    events::{BytesEnd, BytesStart, BytesText, Event},
};
use saphyr::{LoadableYamlNode, YamlOwned};
use serde_json::{Map, Number, Value};
use std::io::Cursor;

#[derive(Debug, Clone)]
pub struct ConversionResult {
    pub output: String,
    pub warnings: Vec<String>,
}

/// Converts JSON text to YAML while preserving large integers safely and reporting lossiness.
pub fn json_to_yaml(input: &str, limits: &SecurityLimits) -> Result<ConversionResult> {
    let val = parse_json(input, limits)?;
    let mut warnings = Vec::new();
    let mut out = String::new();
    write_yaml_value(&val, 0, &mut out, &mut warnings);
    Ok(ConversionResult {
        output: out,
        warnings,
    })
}

fn write_yaml_value(val: &Value, indent: usize, out: &mut String, warnings: &mut Vec<String>) {
    let pad = "  ".repeat(indent);
    match val {
        Value::Null => out.push_str("null\n"),
        Value::Bool(b) => out.push_str(if *b { "true\n" } else { "false\n" }),
        Value::Number(n) => {
            let s = n.to_string();
            if s.parse::<i64>().is_err() && s.parse::<f64>().is_err() {
                warnings.push(format!(
                    "Large integer {s} emitted as string to preserve precision in YAML consumers."
                ));
                out.push('"');
                out.push_str(&s);
                out.push_str("\"\n");
            } else {
                out.push_str(&s);
                out.push('\n');
            }
        }
        Value::String(s) => {
            out.push_str(&yaml_quote_if_needed(s));
            out.push('\n');
        }
        Value::Array(items) => {
            if items.is_empty() {
                out.push_str("[]\n");
                return;
            }
            for item in items {
                out.push_str(&pad);
                out.push_str("- ");
                match item {
                    Value::Object(m) if !m.is_empty() => {
                        let mut iter = m.iter();
                        if let Some((k, v)) = iter.next() {
                            out.push_str(&yaml_quote_key(k));
                            out.push(':');
                            if is_compound_nonempty(v) {
                                out.push('\n');
                                write_yaml_value(v, indent + 2, out, warnings);
                            } else {
                                out.push(' ');
                                write_yaml_value(v, indent + 2, out, warnings);
                            }
                        }
                        for (k, v) in iter {
                            out.push_str(&"  ".repeat(indent + 1));
                            out.push_str(&yaml_quote_key(k));
                            out.push(':');
                            if is_compound_nonempty(v) {
                                out.push('\n');
                                write_yaml_value(v, indent + 2, out, warnings);
                            } else {
                                out.push(' ');
                                write_yaml_value(v, indent + 2, out, warnings);
                            }
                        }
                    }
                    Value::Array(a) if !a.is_empty() => {
                        out.push('\n');
                        write_yaml_value(item, indent + 1, out, warnings);
                    }
                    _ => write_yaml_value(item, indent + 1, out, warnings),
                }
            }
        }
        Value::Object(map) => {
            if map.is_empty() {
                out.push_str("{}\n");
                return;
            }
            for (k, v) in map {
                out.push_str(&pad);
                out.push_str(&yaml_quote_key(k));
                out.push(':');
                if is_compound_nonempty(v) {
                    out.push('\n');
                    write_yaml_value(v, indent + 1, out, warnings);
                } else {
                    out.push(' ');
                    write_yaml_value(v, indent + 1, out, warnings);
                }
            }
        }
    }
}

fn is_compound_nonempty(v: &Value) -> bool {
    matches!(v, Value::Object(m) if !m.is_empty()) || matches!(v, Value::Array(a) if !a.is_empty())
}

fn yaml_quote_key(k: &str) -> String {
    if !k.is_empty()
        && k.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        && !matches!(k, "true" | "false" | "null" | "yes" | "no" | "~")
    {
        k.to_string()
    } else {
        serde_json::to_string(k).unwrap_or_else(|_| format!("\"{k}\""))
    }
}

fn yaml_quote_if_needed(s: &str) -> String {
    if s.is_empty()
        || s.contains('\n')
        || s.contains(": ")
        || s.starts_with([
            ' ', '#', '*', '&', '!', '[', '{', '\'', '"', '|', '>', '%', '@', '`', '-', '?',
        ])
        || s.ends_with(' ')
        || matches!(
            s,
            "true" | "false" | "null" | "yes" | "no" | "on" | "off" | "~"
        )
        || s.parse::<f64>().is_ok()
    {
        serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\""))
    } else {
        s.to_string()
    }
}

/// Converts YAML text into JSON using pure-Rust `saphyr`, reporting non-string keys and multi-doc notes.
pub fn yaml_to_json(input: &str, limits: &SecurityLimits) -> Result<ConversionResult> {
    if input.len() > limits.max_parse_bytes {
        return Err(OxideError::LimitExceeded(format!(
            "YAML input ({} bytes) exceeds limit",
            input.len()
        )));
    }
    let docs = YamlOwned::load_from_str(input)
        .map_err(|e| OxideError::Parse(format!("YAML parse error: {e}")))?;
    let mut warnings = Vec::new();
    if docs.is_empty() {
        return Ok(ConversionResult {
            output: "null".into(),
            warnings: vec!["Empty YAML document converted to null.".into()],
        });
    }
    let value = if docs.len() == 1 {
        let doc = docs.into_iter().next().unwrap();
        yaml_owned_to_json(doc, 0, limits.max_json_depth, &mut warnings)?
    } else {
        warnings.push(format!(
            "YAML contained {} documents; exported as a JSON array.",
            docs.len()
        ));
        let mut arr = Vec::with_capacity(docs.len());
        for d in docs {
            arr.push(yaml_owned_to_json(
                d,
                0,
                limits.max_json_depth,
                &mut warnings,
            )?);
        }
        Value::Array(arr)
    };
    let output =
        serde_json::to_string_pretty(&value).map_err(|e| OxideError::Conversion(e.to_string()))?;
    Ok(ConversionResult { output, warnings })
}

fn yaml_owned_to_json(
    node: YamlOwned,
    depth: usize,
    max_depth: usize,
    warnings: &mut Vec<String>,
) -> Result<Value> {
    if depth > max_depth {
        return Err(OxideError::LimitExceeded(format!(
            "YAML nesting depth exceeds limit ({max_depth})"
        )));
    }
    match node {
        YamlOwned::Value(scalar) => match scalar {
            saphyr::ScalarOwned::Null => Ok(Value::Null),
            saphyr::ScalarOwned::Boolean(b) => Ok(Value::Bool(b)),
            saphyr::ScalarOwned::Integer(i) => Ok(Value::Number(Number::from(i))),
            saphyr::ScalarOwned::FloatingPoint(f) => {
                let raw = f.into_inner();
                Number::from_f64(raw).map(Value::Number).ok_or_else(|| {
                    OxideError::Conversion(format!(
                        "YAML float '{raw}' (NaN/Infinity) cannot be represented in strict JSON"
                    ))
                })
            }
            saphyr::ScalarOwned::String(s) => Ok(Value::String(s)),
        },
        YamlOwned::Sequence(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(yaml_owned_to_json(item, depth + 1, max_depth, warnings)?);
            }
            Ok(Value::Array(out))
        }
        YamlOwned::Mapping(map) => {
            let mut out = Map::with_capacity(map.len());
            for (k, v) in map {
                let key_str = match k {
                    YamlOwned::Value(saphyr::ScalarOwned::String(s)) => s,
                    YamlOwned::Value(saphyr::ScalarOwned::Integer(i)) => {
                        warnings.push(format!("Non-string YAML key {i} coerced to string."));
                        i.to_string()
                    }
                    YamlOwned::Value(saphyr::ScalarOwned::Boolean(b)) => {
                        warnings.push(format!("Boolean YAML key {b} coerced to string."));
                        b.to_string()
                    }
                    YamlOwned::Value(saphyr::ScalarOwned::Null) => {
                        warnings.push("Null YAML key coerced to \"null\".".into());
                        "null".into()
                    }
                    other => {
                        let s = format!("{other:?}");
                        warnings.push(format!("Complex YAML key coerced to string: {s}"));
                        s
                    }
                };
                out.insert(
                    key_str,
                    yaml_owned_to_json(v, depth + 1, max_depth, warnings)?,
                );
            }
            Ok(Value::Object(out))
        }
        YamlOwned::Tagged(_tag, inner) => {
            warnings.push("YAML custom tag metadata was discarded during JSON conversion.".into());
            yaml_owned_to_json(*inner, depth + 1, max_depth, warnings)
        }
        YamlOwned::Alias(_) => Err(OxideError::Unsupported(
            "Unresolved YAML alias encountered".into(),
        )),
        YamlOwned::BadValue => Err(OxideError::Parse("Malformed YAML node".into())),
        YamlOwned::Representation(raw, _, _) => Ok(Value::String(raw)),
    }
}

pub fn json_to_toml(input: &str, limits: &SecurityLimits) -> Result<ConversionResult> {
    let val = parse_json(input, limits)?;
    let mut warnings = Vec::new();
    let tv = json_to_toml_value(&val, &mut warnings)?;
    let table = tv
        .as_table()
        .ok_or_else(|| OxideError::Conversion("TOML root document must be a JSON object".into()))?;
    let output =
        toml::to_string_pretty(table).map_err(|e| OxideError::Conversion(e.to_string()))?;
    Ok(ConversionResult { output, warnings })
}

fn json_to_toml_value(val: &Value, warnings: &mut Vec<String>) -> Result<toml::Value> {
    match val {
        Value::Null => {
            warnings.push(
                "JSON null values have no TOML equivalent and were converted to empty strings."
                    .into(),
            );
            Ok(toml::Value::String(String::new()))
        }
        Value::Bool(b) => Ok(toml::Value::Boolean(*b)),
        Value::Number(n) => {
            let s = n.to_string();
            if let Ok(i) = s.parse::<i64>() {
                Ok(toml::Value::Integer(i))
            } else if let Ok(f) = s.parse::<f64>() {
                if !s.contains('.') && !s.contains('e') && !s.contains('E') {
                    warnings.push(format!("Integer {s} exceeds TOML i64 range; stored as string to avoid precision loss."));
                    Ok(toml::Value::String(s))
                } else {
                    Ok(toml::Value::Float(f))
                }
            } else {
                warnings.push(format!(
                    "Numeric value {s} stored as TOML string to preserve precision."
                ));
                Ok(toml::Value::String(s))
            }
        }
        Value::String(s) => Ok(toml::Value::String(s.clone())),
        Value::Array(items) => {
            let mut arr = Vec::with_capacity(items.len());
            for item in items {
                arr.push(json_to_toml_value(item, warnings)?);
            }
            Ok(toml::Value::Array(arr))
        }
        Value::Object(map) => {
            let mut tbl = toml::map::Map::new();
            for (k, v) in map {
                tbl.insert(k.clone(), json_to_toml_value(v, warnings)?);
            }
            Ok(toml::Value::Table(tbl))
        }
    }
}

pub fn toml_to_json(input: &str, limits: &SecurityLimits) -> Result<ConversionResult> {
    if input.len() > limits.max_parse_bytes {
        return Err(OxideError::LimitExceeded("TOML input exceeds limit".into()));
    }
    let tv: toml::Value =
        toml::from_str(input).map_err(|e| OxideError::Parse(format!("TOML parse error: {e}")))?;
    let mut warnings = Vec::new();
    let jv = toml_to_json_value(tv, &mut warnings);
    let output =
        serde_json::to_string_pretty(&jv).map_err(|e| OxideError::Conversion(e.to_string()))?;
    Ok(ConversionResult { output, warnings })
}

fn toml_to_json_value(tv: toml::Value, warnings: &mut Vec<String>) -> Value {
    match tv {
        toml::Value::String(s) => Value::String(s),
        toml::Value::Integer(i) => Value::Number(Number::from(i)),
        toml::Value::Float(f) => Number::from_f64(f).map(Value::Number).unwrap_or_else(|| {
            warnings.push(format!("TOML float '{f}' coerced to string."));
            Value::String(f.to_string())
        }),
        toml::Value::Boolean(b) => Value::Bool(b),
        toml::Value::Datetime(dt) => {
            warnings.push("TOML native datetime converted to ISO string.".into());
            Value::String(dt.to_string())
        }
        toml::Value::Array(arr) => Value::Array(
            arr.into_iter()
                .map(|x| toml_to_json_value(x, warnings))
                .collect(),
        ),
        toml::Value::Table(tbl) => Value::Object(
            tbl.into_iter()
                .map(|(k, v)| (k, toml_to_json_value(v, warnings)))
                .collect(),
        ),
    }
}

pub fn json_to_xml(input: &str, limits: &SecurityLimits) -> Result<ConversionResult> {
    let val = parse_json(input, limits)?;
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), ' ', 2);
    let mut warnings = vec![
        "XML conversion encodes JSON types as element names; numeric/boolean/null type distinctions are not preserved natively in plain XML.".into(),
    ];
    write_xml_node(&mut writer, "root", &val, &mut warnings)?;
    let xml = String::from_utf8(writer.into_inner().into_inner())
        .map_err(|e| OxideError::Conversion(e.to_string()))?;
    Ok(ConversionResult {
        output: xml,
        warnings,
    })
}

fn sanitize_xml_tag(name: &str) -> String {
    let mut out = String::new();
    for (i, ch) in name.chars().enumerate() {
        let valid = ch.is_ascii_alphanumeric() || ch == '_' || (i > 0 && (ch == '-' || ch == '.'));
        if valid {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("_{out}")
    } else {
        out
    }
}

fn write_xml_node(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    tag: &str,
    val: &Value,
    warnings: &mut Vec<String>,
) -> Result<()> {
    let safe_tag = sanitize_xml_tag(tag);
    if safe_tag != tag {
        warnings.push(format!(
            "JSON key '{tag}' sanitized to XML tag '<{safe_tag}>'."
        ));
    }
    match val {
        Value::Object(map) => {
            writer
                .write_event(Event::Start(BytesStart::new(safe_tag.clone())))
                .map_err(|e| OxideError::Conversion(e.to_string()))?;
            for (k, v) in map {
                write_xml_node(writer, k, v, warnings)?;
            }
            writer
                .write_event(Event::End(BytesEnd::new(safe_tag)))
                .map_err(|e| OxideError::Conversion(e.to_string()))?;
        }
        Value::Array(items) => {
            for item in items {
                write_xml_node(writer, &safe_tag, item, warnings)?;
            }
        }
        scalar => {
            let text = match scalar {
                Value::Null => String::new(),
                Value::Bool(b) => b.to_string(),
                Value::Number(n) => n.to_string(),
                Value::String(s) => s.clone(),
                _ => unreachable!(),
            };
            writer
                .write_event(Event::Start(BytesStart::new(safe_tag.clone())))
                .map_err(|e| OxideError::Conversion(e.to_string()))?;
            writer
                .write_event(Event::Text(BytesText::new(&text)))
                .map_err(|e| OxideError::Conversion(e.to_string()))?;
            writer
                .write_event(Event::End(BytesEnd::new(safe_tag)))
                .map_err(|e| OxideError::Conversion(e.to_string()))?;
        }
    }
    Ok(())
}

/// Safe XML-to-JSON conversion with strict nesting depth and no external entity expansion.
pub fn xml_to_json(input: &str, limits: &SecurityLimits) -> Result<ConversionResult> {
    if input.len() > limits.max_parse_bytes {
        return Err(OxideError::LimitExceeded("XML input exceeds limit".into()));
    }
    let mut reader = Reader::from_str(input);
    reader.config_mut().trim_text(true);
    reader.config_mut().expand_empty_elements = true;

    let mut stack: Vec<(String, Map<String, Value>, String)> = Vec::new();
    let mut root: Option<(String, Value)> = None;
    let warnings =
        vec!["XML text nodes are imported as strings; attributes are prefixed with '@'.".into()];

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                if stack.len() + 1 > limits.max_xml_depth {
                    return Err(OxideError::LimitExceeded(format!(
                        "XML nesting depth exceeds limit ({})",
                        limits.max_xml_depth
                    )));
                }
                let name = e.name().as_ref().to_string();
                let mut attrs = Map::new();
                for attr in e.attributes().flatten() {
                    let k = format!("@{}", attr.key.as_ref());
                    let v = attr
                        .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                        .map_err(|err| OxideError::Parse(err.to_string()))?
                        .into_owned();
                    attrs.insert(k, Value::String(v));
                }
                stack.push((name, attrs, String::new()));
            }
            Ok(Event::Text(t)) => {
                if let Some(top) = stack.last_mut() {
                    let decoded = t.xml_content(quick_xml::XmlVersion::Implicit1_0);
                    top.2.push_str(&decoded);
                }
            }
            Ok(Event::End(_)) => {
                if let Some((name, mut map, text)) = stack.pop() {
                    let val = if map.is_empty() {
                        Value::String(text)
                    } else {
                        if !text.is_empty() {
                            map.insert("#text".into(), Value::String(text));
                        }
                        Value::Object(map)
                    };
                    if let Some((_, parent_map, _)) = stack.last_mut() {
                        match parent_map.get_mut(&name) {
                            Some(Value::Array(arr)) => arr.push(val),
                            Some(existing) => {
                                let prev = std::mem::replace(existing, Value::Null);
                                *existing = Value::Array(vec![prev, val]);
                            }
                            None => {
                                parent_map.insert(name, val);
                            }
                        }
                    } else {
                        root = Some((name, val));
                    }
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(OxideError::Parse(format!("XML parse error: {e}"))),
        }
    }

    let final_val = match root {
        Some((name, val)) => {
            let mut m = Map::new();
            m.insert(name, val);
            Value::Object(m)
        }
        None => Value::Null,
    };
    let output = serde_json::to_string_pretty(&final_val)
        .map_err(|e| OxideError::Conversion(e.to_string()))?;
    Ok(ConversionResult { output, warnings })
}

pub fn json_to_csv(input: &str, limits: &SecurityLimits) -> Result<ConversionResult> {
    let val = parse_json(input, limits)?;
    let rows = match val {
        Value::Array(arr) => arr,
        other => vec![other],
    };
    if rows.is_empty() {
        return Ok(ConversionResult {
            output: String::new(),
            warnings: vec!["Empty array produced empty CSV.".into()],
        });
    }
    let mut warnings = Vec::new();
    let mut headers: Vec<String> = Vec::new();
    let mut nested_seen = false;
    for row in &rows {
        if let Value::Object(map) = row {
            for k in map.keys() {
                if !headers.contains(k) {
                    headers.push(k.clone());
                }
            }
        } else {
            return Err(OxideError::Conversion(
                "JSON-to-CSV expects an object or array of objects".into(),
            ));
        }
    }
    let mut wtr = csv::Writer::from_writer(Vec::new());
    wtr.write_record(&headers)
        .map_err(|e| OxideError::Conversion(e.to_string()))?;
    for row in &rows {
        let map = row.as_object().unwrap();
        let fields: Vec<String> = headers
            .iter()
            .map(|h| match map.get(h) {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(s)) => s.clone(),
                Some(Value::Bool(b)) => b.to_string(),
                Some(Value::Number(n)) => n.to_string(),
                Some(other) => {
                    nested_seen = true;
                    serde_json::to_string(other).unwrap_or_default()
                }
            })
            .collect();
        wtr.write_record(&fields)
            .map_err(|e| OxideError::Conversion(e.to_string()))?;
    }
    if nested_seen {
        warnings
            .push("Nested objects/arrays were serialized as JSON strings inside CSV cells.".into());
    }
    let bytes = wtr
        .into_inner()
        .map_err(|e| OxideError::Conversion(e.to_string()))?;
    let output = String::from_utf8(bytes).map_err(|e| OxideError::Conversion(e.to_string()))?;
    Ok(ConversionResult { output, warnings })
}

pub fn csv_to_json(input: &str, limits: &SecurityLimits) -> Result<ConversionResult> {
    if input.len() > limits.max_parse_bytes {
        return Err(OxideError::LimitExceeded("CSV input exceeds limit".into()));
    }
    let mut rdr = csv::Reader::from_reader(input.as_bytes());
    let headers = rdr
        .headers()
        .map_err(|e| OxideError::Parse(format!("CSV header error: {e}")))?
        .clone();
    if headers.len() > limits.max_csv_fields {
        return Err(OxideError::LimitExceeded(
            "CSV column count exceeds limit".into(),
        ));
    }
    let mut rows = Vec::new();
    for rec in rdr.records() {
        let rec = rec.map_err(|e| OxideError::Parse(format!("CSV row error: {e}")))?;
        let mut map = Map::new();
        for (i, h) in headers.iter().enumerate() {
            map.insert(
                h.to_string(),
                Value::String(rec.get(i).unwrap_or("").to_string()),
            );
        }
        rows.push(Value::Object(map));
    }
    let output = serde_json::to_string_pretty(&Value::Array(rows))
        .map_err(|e| OxideError::Conversion(e.to_string()))?;
    Ok(ConversionResult {
        output,
        warnings: vec!["CSV fields are imported as strings to avoid accidental numeric coercion (e.g. ZIP codes).".into()],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_yaml_toml_xml_csv_conversions() {
        let lim = SecurityLimits::default();
        let src = r#"{"name":"oxide","count":3,"tags":["fast","rust"]}"#;
        let yaml = json_to_yaml(src, &lim).unwrap();
        let back = yaml_to_json(&yaml.output, &lim).unwrap();
        assert!(back.output.contains("\"oxide\""));

        let toml = json_to_toml(src, &lim).unwrap();
        let tback = toml_to_json(&toml.output, &lim).unwrap();
        assert!(tback.output.contains("\"oxide\""));

        let xml = json_to_xml(src, &lim).unwrap();
        let xback = xml_to_json(&xml.output, &lim).unwrap();
        assert!(xback.output.contains("\"oxide\""));

        let csv_in = r#"[{"id":1,"name":"Ada"},{"id":2,"name":"Grace"}]"#;
        let csv_out = json_to_csv(csv_in, &lim).unwrap();
        assert!(csv_out.output.contains("Ada"));
        let jback = csv_to_json(&csv_out.output, &lim).unwrap();
        assert!(jback.output.contains("\"Grace\""));
    }
}
