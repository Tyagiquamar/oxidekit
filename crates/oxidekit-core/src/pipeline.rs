use crate::{OxideError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Logical data type flowing between pipeline transformation steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataKind {
    Text,
    Bytes,
    Json,
    Yaml,
    Toml,
    Xml,
    Csv,
}

impl DataKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Bytes => "Bytes",
            Self::Json => "JSON",
            Self::Yaml => "YAML",
            Self::Toml => "TOML",
            Self::Xml => "XML",
            Self::Csv => "CSV",
        }
    }

    /// True if `self` can flow safely into a step expecting `expected`.
    pub fn is_compatible_with(self, expected: DataKind) -> bool {
        self == expected
            || expected == DataKind::Text
            || (self == DataKind::Text
                && matches!(
                    expected,
                    DataKind::Json
                        | DataKind::Yaml
                        | DataKind::Toml
                        | DataKind::Xml
                        | DataKind::Csv
                ))
    }
}

/// Supported built-in deterministic transformation step identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Base64Encode,
    Base64Decode,
    Base64UrlEncode,
    Base64UrlDecode,
    UrlEncode,
    UrlDecode,
    HexEncode,
    HexDecode,
    TrimWhitespace,
    JsonFormat,
    JsonMinify,
    JsonPathQuery,
    JsonToYaml,
    YamlToJson,
    JsonToToml,
    TomlToJson,
    JsonToCsv,
    CsvToJson,
    JsonToXml,
    XmlToJson,
    RegexReplace,
    SortLines,
    DedupLines,
    Uppercase,
    Lowercase,
    HashSha256,
    HashBlake3,
}

impl StepKind {
    pub const ALL: &'static [StepKind] = &[
        Self::Base64Decode,
        Self::Base64Encode,
        Self::Base64UrlDecode,
        Self::Base64UrlEncode,
        Self::UrlDecode,
        Self::UrlEncode,
        Self::HexDecode,
        Self::HexEncode,
        Self::TrimWhitespace,
        Self::JsonFormat,
        Self::JsonMinify,
        Self::JsonPathQuery,
        Self::JsonToYaml,
        Self::YamlToJson,
        Self::JsonToToml,
        Self::TomlToJson,
        Self::JsonToCsv,
        Self::CsvToJson,
        Self::JsonToXml,
        Self::XmlToJson,
        Self::RegexReplace,
        Self::SortLines,
        Self::DedupLines,
        Self::Uppercase,
        Self::Lowercase,
        Self::HashSha256,
        Self::HashBlake3,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Base64Encode => "Base64 Encode",
            Self::Base64Decode => "Base64 Decode",
            Self::Base64UrlEncode => "Base64URL Encode",
            Self::Base64UrlDecode => "Base64URL Decode",
            Self::UrlEncode => "URL Encode",
            Self::UrlDecode => "URL Decode",
            Self::HexEncode => "Hex Encode",
            Self::HexDecode => "Hex Decode",
            Self::TrimWhitespace => "Trim Whitespace",
            Self::JsonFormat => "JSON Format",
            Self::JsonMinify => "JSON Minify",
            Self::JsonPathQuery => "JSONPath Filter",
            Self::JsonToYaml => "JSON to YAML",
            Self::YamlToJson => "YAML to JSON",
            Self::JsonToToml => "JSON to TOML",
            Self::TomlToJson => "TOML to JSON",
            Self::JsonToCsv => "JSON to CSV",
            Self::CsvToJson => "CSV to JSON",
            Self::JsonToXml => "JSON to XML",
            Self::XmlToJson => "XML to JSON",
            Self::RegexReplace => "Regex Replace",
            Self::SortLines => "Sort Lines",
            Self::DedupLines => "Deduplicate Lines",
            Self::Uppercase => "Uppercase",
            Self::Lowercase => "Lowercase",
            Self::HashSha256 => "SHA-256 Digest",
            Self::HashBlake3 => "BLAKE3 Digest",
        }
    }

    pub const fn input_kind(self) -> DataKind {
        match self {
            Self::JsonFormat
            | Self::JsonMinify
            | Self::JsonPathQuery
            | Self::JsonToYaml
            | Self::JsonToToml
            | Self::JsonToCsv
            | Self::JsonToXml => DataKind::Json,
            Self::YamlToJson => DataKind::Yaml,
            Self::TomlToJson => DataKind::Toml,
            Self::CsvToJson => DataKind::Csv,
            Self::XmlToJson => DataKind::Xml,
            Self::Base64Encode | Self::Base64UrlEncode | Self::HexEncode => DataKind::Bytes,
            Self::Base64Decode
            | Self::Base64UrlDecode
            | Self::UrlEncode
            | Self::UrlDecode
            | Self::HexDecode
            | Self::TrimWhitespace
            | Self::RegexReplace
            | Self::SortLines
            | Self::DedupLines
            | Self::Uppercase
            | Self::Lowercase
            | Self::HashSha256
            | Self::HashBlake3 => DataKind::Text,
        }
    }

    pub const fn output_kind(self) -> DataKind {
        match self {
            Self::JsonFormat
            | Self::JsonMinify
            | Self::JsonPathQuery
            | Self::YamlToJson
            | Self::TomlToJson
            | Self::CsvToJson
            | Self::XmlToJson => DataKind::Json,
            Self::JsonToYaml => DataKind::Yaml,
            Self::JsonToToml => DataKind::Toml,
            Self::JsonToCsv => DataKind::Csv,
            Self::JsonToXml => DataKind::Xml,
            Self::Base64Decode | Self::Base64UrlDecode | Self::HexDecode => DataKind::Bytes,
            Self::Base64Encode
            | Self::Base64UrlEncode
            | Self::UrlEncode
            | Self::UrlDecode
            | Self::HexEncode
            | Self::TrimWhitespace
            | Self::RegexReplace
            | Self::SortLines
            | Self::DedupLines
            | Self::Uppercase
            | Self::Lowercase
            | Self::HashSha256
            | Self::HashBlake3 => DataKind::Text,
        }
    }
}

/// Serializable pipeline step configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PipelineStepSpec {
    pub kind: StepKind,
    #[serde(default)]
    pub params: BTreeMap<String, String>,
}

impl PipelineStepSpec {
    pub fn new(kind: StepKind) -> Self {
        Self {
            kind,
            params: BTreeMap::new(),
        }
    }

    pub fn with_param(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.params.insert(key.into(), value.into());
        self
    }
}

/// Serializable multi-step transformation pipeline definition (TOML or JSON).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PipelineSpec {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub steps: Vec<PipelineStepSpec>,
}

impl PipelineSpec {
    pub fn from_toml(toml_text: &str) -> Result<Self> {
        toml::from_str(toml_text).map_err(|e| OxideError::Pipeline(format!("invalid TOML: {e}")))
    }

    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(|e| OxideError::Pipeline(e.to_string()))
    }
}

/// Output value of a single step (bytes kept strictly for binary transitions).
#[derive(Debug, Clone)]
pub enum StepOutput {
    Text(String),
    Bytes(Vec<u8>),
}

impl StepOutput {
    pub fn as_text_lossy(&self) -> String {
        match self {
            Self::Text(s) => s.clone(),
            Self::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
        }
    }

    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Text(s) => s.as_bytes(),
            Self::Bytes(b) => b.as_slice(),
        }
    }
}

/// Diagnostic trace for one executed pipeline step.
#[derive(Debug, Clone)]
pub struct StepTrace {
    pub index: usize,
    pub kind: StepKind,
    pub elapsed_us: u128,
    pub input_bytes: usize,
    pub output_bytes: usize,
    pub preview: String,
    pub warning: Option<String>,
}

/// Result of executing an entire pipeline.
#[derive(Debug, Clone)]
pub struct PipelineExecution {
    pub final_output: String,
    pub traces: Vec<StepTrace>,
    pub total_elapsed_us: u128,
}

/// Validates step type compatibility before execution.
pub fn validate_pipeline(spec: &PipelineSpec) -> Result<()> {
    if spec.steps.is_empty() {
        return Err(OxideError::Pipeline(
            "Pipeline must contain at least one step".into(),
        ));
    }
    for pair in spec.steps.windows(2).enumerate() {
        let (idx, win) = pair;
        let out_kind = win[0].kind.output_kind();
        let in_kind = win[1].kind.input_kind();
        let bytes_to_text_ok = out_kind == DataKind::Bytes
            && matches!(
                in_kind,
                DataKind::Text
                    | DataKind::Json
                    | DataKind::Yaml
                    | DataKind::Toml
                    | DataKind::Xml
                    | DataKind::Csv
            );
        if !bytes_to_text_ok && !out_kind.is_compatible_with(in_kind) && in_kind != DataKind::Bytes
        {
            return Err(OxideError::Pipeline(format!(
                "Step {} ({}) outputs {} which is incompatible with step {} ({}) expecting {}",
                idx + 1,
                win[0].kind.label(),
                out_kind.label(),
                idx + 2,
                win[1].kind.label(),
                in_kind.label()
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_compatible_and_incompatible_pipelines() {
        let ok = PipelineSpec {
            name: "Decode and export".into(),
            description: String::new(),
            steps: vec![
                PipelineStepSpec::new(StepKind::Base64Decode),
                PipelineStepSpec::new(StepKind::JsonFormat),
                PipelineStepSpec::new(StepKind::JsonPathQuery).with_param("query", "$.items[*]"),
                PipelineStepSpec::new(StepKind::JsonToCsv),
            ],
        };
        assert!(validate_pipeline(&ok).is_ok());

        let bad = PipelineSpec {
            name: "Bad chain".into(),
            description: String::new(),
            steps: vec![
                PipelineStepSpec::new(StepKind::JsonToYaml),
                PipelineStepSpec::new(StepKind::JsonToCsv),
            ],
        };
        assert!(validate_pipeline(&bad).is_err());

        let roundtrip = PipelineSpec::from_toml(&ok.to_toml().unwrap()).unwrap();
        assert_eq!(roundtrip, ok);
    }
}
