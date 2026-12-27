use indexmap::IndexMap;
use oxidekit_core::{OxideError, Result, SecurityLimits};
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone)]
pub struct ParsedUrl {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
    pub username: String,
    pub path: String,
    pub query_params: Vec<(String, String)>,
    pub fragment: Option<String>,
}

pub fn parse_url(input: &str) -> Result<ParsedUrl> {
    let parsed = Url::parse(input.trim())
        .map_err(|e| OxideError::InvalidInput(format!("invalid URL: {e}")))?;
    Ok(ParsedUrl {
        scheme: parsed.scheme().into(),
        host: parsed.host_str().unwrap_or("").into(),
        port: parsed.port(),
        username: parsed.username().into(),
        path: parsed.path().into(),
        query_params: parsed.query_pairs().into_owned().collect(),
        fragment: parsed.fragment().map(str::to_string),
    })
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HttpRequestSpec {
    pub method: String,
    pub url: String,
    pub headers: IndexMap<String, String>,
    pub body: Option<String>,
}

/// Parses a subset of curl commands offline into a structured HTTP request specification.
pub fn parse_curl_command(input: &str) -> Result<HttpRequestSpec> {
    let tokens = shell_split(input.trim())?;
    if tokens.is_empty() {
        return Err(OxideError::InvalidInput("empty cURL command".into()));
    }
    let start = if tokens[0].eq_ignore_ascii_case("curl") {
        1
    } else {
        0
    };
    let mut spec = HttpRequestSpec {
        method: "GET".into(),
        ..Default::default()
    };
    let mut explicit_method = false;
    let mut i = start;
    while i < tokens.len() {
        match tokens[i].as_str() {
            "-X" | "--request" if i + 1 < tokens.len() => {
                spec.method = tokens[i + 1].to_uppercase();
                explicit_method = true;
                i += 2;
            }
            "-H" | "--header" if i + 1 < tokens.len() => {
                if let Some((k, v)) = tokens[i + 1].split_once(':') {
                    spec.headers.insert(k.trim().into(), v.trim().into());
                }
                i += 2;
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" if i + 1 < tokens.len() => {
                spec.body = Some(tokens[i + 1].clone());
                if !explicit_method {
                    spec.method = "POST".into();
                }
                i += 2;
            }
            t if t.starts_with("http://") || t.starts_with("https://") => {
                spec.url = t.to_string();
                i += 1;
            }
            _ => i += 1,
        }
    }
    if spec.url.is_empty() {
        return Err(OxideError::InvalidInput(
            "could not find http:// or https:// URL in cURL command".into(),
        ));
    }
    Ok(spec)
}

fn shell_split(input: &str) -> Result<Vec<String>> {
    let cleaned = input.replace("\\\r\n", " ").replace("\\\n", " ");
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in cleaned.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            escaped = true;
            continue;
        }
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => cur.push(ch),
            None if ch == '\'' || ch == '"' => quote = Some(ch),
            None if ch.is_whitespace() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            None => cur.push(ch),
        }
    }
    if quote.is_some() {
        return Err(OxideError::InvalidInput(
            "unclosed quote in cURL command".into(),
        ));
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    Ok(out)
}

pub fn lookup_mime(ext_or_mime: &str) -> (&'static str, &'static str) {
    let key = ext_or_mime
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    match key.as_str() {
        "json" => ("application/json", "JSON structured data"),
        "jsonl" | "ndjson" => ("application/x-ndjson", "Newline-delimited JSON"),
        "yaml" | "yml" => ("application/yaml", "YAML configuration document"),
        "toml" => ("application/toml", "TOML configuration document"),
        "xml" => ("application/xml", "XML document"),
        "csv" => ("text/csv", "Comma-separated values"),
        "tsv" => ("text/tab-separated-values", "Tab-separated values"),
        "parquet" => (
            "application/vnd.apache.parquet",
            "Apache Parquet columnar dataset",
        ),
        "svg" => ("image/svg+xml", "Scalable Vector Graphics"),
        "png" => ("image/png", "PNG raster image"),
        "pdf" => ("application/pdf", "PDF document"),
        "wasm" => ("application/wasm", "WebAssembly binary"),
        "txt" | "log" => ("text/plain", "Plain UTF-8 text"),
        _ => (
            "application/octet-stream",
            "Unknown / generic binary stream",
        ),
    }
}

/// Offline structural validator for OpenAPI 3.x documents (JSON or YAML).
pub fn validate_openapi_spec(input: &str, limits: &SecurityLimits) -> Result<Vec<String>> {
    let trimmed = input.trim();
    let json_text = if trimmed.starts_with('{') {
        trimmed.to_string()
    } else {
        oxidekit_json::convert::yaml_to_json(trimmed, limits)?.output
    };
    let val = oxidekit_json::parse_json(&json_text, limits)?;
    let mut issues = Vec::new();
    if val.get("openapi").and_then(|v| v.as_str()).is_none() {
        issues.push("Missing top-level 'openapi' version string (e.g. \"3.1.0\").".into());
    }
    if val.get("info").and_then(|v| v.get("title")).is_none() {
        issues.push("Missing 'info.title'.".into());
    }
    if val.get("info").and_then(|v| v.get("version")).is_none() {
        issues.push("Missing 'info.version'.".into());
    }
    if val.get("paths").and_then(|v| v.as_object()).is_none() {
        issues.push("Missing top-level 'paths' object.".into());
    }
    Ok(issues)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_url_curl_and_openapi() {
        let u = parse_url("https://example.com:8443/api/v1?foo=bar&n=2#top").unwrap();
        assert_eq!(u.host, "example.com");
        assert_eq!(u.port, Some(8443));
        assert_eq!(u.query_params.len(), 2);

        let req = parse_curl_command(
            r#"curl -H "Authorization: Bearer tok" -d '{"ok":true}' https://api.example.com/items"#,
        )
        .unwrap();
        assert_eq!(req.method, "POST");
        assert_eq!(req.headers.get("Authorization").unwrap(), "Bearer tok");

        let spec = r#"{"openapi":"3.1.0","info":{"title":"Demo","version":"1.0"},"paths":{}}"#;
        assert!(
            validate_openapi_spec(spec, &SecurityLimits::default())
                .unwrap()
                .is_empty()
        );
    }
}
