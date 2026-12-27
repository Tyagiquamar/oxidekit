use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolCategory {
    DataAndJson,
    EncodingAndText,
    SecurityAndCrypto,
    GeneratorsAndTime,
    InspectionAndDiff,
    Workflows,
    System,
}

impl ToolCategory {
    pub const ALL: &'static [ToolCategory] = &[
        ToolCategory::DataAndJson,
        ToolCategory::EncodingAndText,
        ToolCategory::SecurityAndCrypto,
        ToolCategory::GeneratorsAndTime,
        ToolCategory::InspectionAndDiff,
        ToolCategory::Workflows,
        ToolCategory::System,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::DataAndJson => "JSON & Data",
            Self::EncodingAndText => "Encoding & Text",
            Self::SecurityAndCrypto => "Crypto & Auth",
            Self::GeneratorsAndTime => "Generators & Time",
            Self::InspectionAndDiff => "Diff & Inspect",
            Self::Workflows => "Workflows",
            Self::System => "System",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolId {
    // 10 MVP utilities
    JsonFormatter,
    Base64,
    JwtInspector,
    RegexPlayground,
    TextDiff,
    UuidGenerator,
    HashGenerator,
    TimestampConverter,
    FormatConverter,
    UrlEncoder,
    // Extended core & flagship tools
    EncodingSuite,
    NumberTools,
    TextTools,
    DataExplorer,
    JsonGraph,
    Pipelines,
    NetworkTools,
    Settings,
}

#[derive(Debug, Clone)]
pub struct ToolMeta {
    pub id: ToolId,
    pub name: &'static str,
    pub short_name: &'static str,
    pub category: ToolCategory,
    pub description: &'static str,
    pub keywords: &'static [&'static str],
    pub sensitive_by_default: bool,
    pub mvp: bool,
}

const TOOLS: &[ToolMeta] = &[
    ToolMeta {
        id: ToolId::JsonFormatter,
        name: "JSON Formatter & Validator",
        short_name: "JSON Formatter",
        category: ToolCategory::DataAndJson,
        description: "Format, minify, validate, explore tree, query JSONPath, and validate JSON Schema.",
        keywords: &[
            "json", "format", "pretty", "minify", "validate", "jsonpath", "schema", "tree",
        ],
        sensitive_by_default: false,
        mvp: true,
    },
    ToolMeta {
        id: ToolId::FormatConverter,
        name: "YAML / JSON / TOML Converter",
        short_name: "Format Converter",
        category: ToolCategory::DataAndJson,
        description: "Convert between JSON, YAML, TOML, XML, CSV, and format SQL with explicit lossiness notes.",
        keywords: &["yaml", "toml", "xml", "csv", "sql", "convert", "json"],
        sensitive_by_default: false,
        mvp: true,
    },
    ToolMeta {
        id: ToolId::DataExplorer,
        name: "Large Data Explorer",
        short_name: "Data Explorer",
        category: ToolCategory::DataAndJson,
        description: "Inspect multi-gigabyte JSONL, NDJSON, CSV, TSV, logs, and Parquet with streaming search.",
        keywords: &[
            "data", "parquet", "jsonl", "ndjson", "csv", "tsv", "log", "large", "mmap", "table",
        ],
        sensitive_by_default: false,
        mvp: false,
    },
    ToolMeta {
        id: ToolId::JsonGraph,
        name: "JSON Graph Visualizer",
        short_name: "JSON Graph",
        category: ToolCategory::DataAndJson,
        description: "Interactive pan/zoom node graph with subtree collapse, search, and SVG/PNG export.",
        keywords: &[
            "graph", "visual", "crack", "nodes", "diagram", "svg", "png", "json",
        ],
        sensitive_by_default: false,
        mvp: false,
    },
    ToolMeta {
        id: ToolId::Base64,
        name: "Base64 Encoder & Decoder",
        short_name: "Base64",
        category: ToolCategory::EncodingAndText,
        description: "Encode and decode standard and URL-safe Base64 with UTF-8 validation.",
        keywords: &["base64", "b64", "base64url", "encode", "decode"],
        sensitive_by_default: false,
        mvp: true,
    },
    ToolMeta {
        id: ToolId::UrlEncoder,
        name: "URL Encoder & Decoder",
        short_name: "URL Encoder",
        category: ToolCategory::EncodingAndText,
        description: "Percent-encode/decode URLs and inspect query parameters.",
        keywords: &["url", "uri", "percent", "query", "encode", "decode"],
        sensitive_by_default: false,
        mvp: true,
    },
    ToolMeta {
        id: ToolId::EncodingSuite,
        name: "Encoding & Unicode Suite",
        short_name: "Encoding Suite",
        category: ToolCategory::EncodingAndText,
        description: "HTML entities, hex, binary, ASCII/Unicode codepoint inspector, and UTF-8 validator.",
        keywords: &[
            "html", "hex", "unicode", "ascii", "utf8", "escape", "binary",
        ],
        sensitive_by_default: false,
        mvp: false,
    },
    ToolMeta {
        id: ToolId::TextTools,
        name: "Text Utilities",
        short_name: "Text Tools",
        category: ToolCategory::EncodingAndText,
        description: "Case conversion, sort, dedup, whitespace normalization, line endings, and statistics.",
        keywords: &[
            "text", "case", "sort", "dedup", "trim", "crlf", "stats", "escape",
        ],
        sensitive_by_default: false,
        mvp: false,
    },
    ToolMeta {
        id: ToolId::NumberTools,
        name: "Number Base & IEEE 754",
        short_name: "Number Tools",
        category: ToolCategory::EncodingAndText,
        description: "Arbitrary-precision radix conversion, byte sizes, and IEEE 754 bit inspection.",
        keywords: &[
            "number", "binary", "hex", "octal", "decimal", "float", "ieee754", "bytes",
        ],
        sensitive_by_default: false,
        mvp: false,
    },
    ToolMeta {
        id: ToolId::JwtInspector,
        name: "JWT Inspector",
        short_name: "JWT Inspector",
        category: ToolCategory::SecurityAndCrypto,
        description: "Decode JWT headers/claims, inspect timestamps, and optionally verify signatures offline.",
        keywords: &["jwt", "token", "bearer", "jws", "verify", "claims", "auth"],
        sensitive_by_default: true,
        mvp: true,
    },
    ToolMeta {
        id: ToolId::HashGenerator,
        name: "Hash & Checksum Generator",
        short_name: "Hash Generator",
        category: ToolCategory::SecurityAndCrypto,
        description: "SHA-256, SHA-512, BLAKE3, HMAC, file verification, and legacy MD5/SHA-1 warnings.",
        keywords: &[
            "hash", "sha256", "sha512", "blake3", "hmac", "md5", "sha1", "checksum",
        ],
        sensitive_by_default: true,
        mvp: true,
    },
    ToolMeta {
        id: ToolId::UuidGenerator,
        name: "UUID & Secret Generator",
        short_name: "UUID Generator",
        category: ToolCategory::GeneratorsAndTime,
        description: "Generate UUID v4/v7 batches and cryptographically secure passwords offline.",
        keywords: &[
            "uuid", "guid", "v4", "v7", "password", "secret", "random", "csprng",
        ],
        sensitive_by_default: true,
        mvp: true,
    },
    ToolMeta {
        id: ToolId::TimestampConverter,
        name: "Timestamp & Cron Converter",
        short_name: "Timestamps & Cron",
        category: ToolCategory::GeneratorsAndTime,
        description: "Convert Unix s/ms/ns, ISO 8601, timezones, durations, and preview cron schedules.",
        keywords: &[
            "time",
            "timestamp",
            "unix",
            "epoch",
            "iso",
            "timezone",
            "cron",
            "duration",
        ],
        sensitive_by_default: false,
        mvp: true,
    },
    ToolMeta {
        id: ToolId::RegexPlayground,
        name: "Regex Playground",
        short_name: "Regex Playground",
        category: ToolCategory::InspectionAndDiff,
        description: "Interactive Rust regex matching, capture groups, positions, replace, and large-file search.",
        keywords: &[
            "regex", "regexp", "match", "capture", "replace", "grep", "pattern",
        ],
        sensitive_by_default: false,
        mvp: true,
    },
    ToolMeta {
        id: ToolId::TextDiff,
        name: "Text & Structural Diff",
        short_name: "Text Diff",
        category: ToolCategory::InspectionAndDiff,
        description: "Unified/side-by-side line and word diff, JSON/YAML structural diff, and CSV row diff.",
        keywords: &[
            "diff",
            "compare",
            "patch",
            "unified",
            "json diff",
            "csv diff",
        ],
        sensitive_by_default: false,
        mvp: true,
    },
    ToolMeta {
        id: ToolId::NetworkTools,
        name: "URL, cURL & OpenAPI Tools",
        short_name: "Network Specs",
        category: ToolCategory::InspectionAndDiff,
        description: "Offline URL parser, MIME lookup, cURL command parser, and OpenAPI spec validator.",
        keywords: &["http", "curl", "openapi", "mime", "url", "color"],
        sensitive_by_default: false,
        mvp: false,
    },
    ToolMeta {
        id: ToolId::Pipelines,
        name: "Transformation Pipelines",
        short_name: "Pipelines",
        category: ToolCategory::Workflows,
        description: "Compose typed offline transformation steps with intermediate previews and TOML export.",
        keywords: &[
            "pipeline",
            "workflow",
            "chain",
            "transform",
            "batch",
            "toml",
        ],
        sensitive_by_default: false,
        mvp: false,
    },
    ToolMeta {
        id: ToolId::Settings,
        name: "Settings & Privacy",
        short_name: "Settings",
        category: ToolCategory::System,
        description: "Theme, typography, security limits, privacy/history controls, and workspace data.",
        keywords: &[
            "settings",
            "preferences",
            "theme",
            "dark",
            "light",
            "privacy",
            "history",
        ],
        sensitive_by_default: false,
        mvp: false,
    },
];

pub fn all_tools() -> &'static [ToolMeta] {
    TOOLS
}

pub fn find_tool(id: ToolId) -> &'static ToolMeta {
    TOOLS
        .iter()
        .find(|t| t.id == id)
        .expect("every ToolId variant must be registered in TOOLS")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mvp_contains_ten_unique_tools() {
        let mvp: Vec<_> = all_tools().iter().filter(|t| t.mvp).collect();
        assert_eq!(mvp.len(), 10);
        let ids: std::collections::HashSet<_> = all_tools().iter().map(|t| t.id).collect();
        assert_eq!(ids.len(), all_tools().len());
    }
}
