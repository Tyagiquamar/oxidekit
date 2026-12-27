use serde::{Deserialize, Serialize};

/// Configurable safety caps applied when parsing untrusted local files or pasted text.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecurityLimits {
    pub max_editor_bytes: usize,
    pub max_parse_bytes: usize,
    pub max_json_depth: usize,
    pub max_xml_depth: usize,
    pub max_decompressed_bytes: u64,
    pub max_regex_pattern_bytes: usize,
    pub max_regex_size_bytes: usize,
    pub max_regex_dfa_bytes: usize,
    pub max_regex_matches: usize,
    pub max_graph_nodes: usize,
    pub max_data_cache_pages: usize,
    pub max_csv_fields: usize,
}

impl Default for SecurityLimits {
    fn default() -> Self {
        Self {
            max_editor_bytes: 16 * 1024 * 1024,
            max_parse_bytes: 256 * 1024 * 1024,
            max_json_depth: 128,
            max_xml_depth: 128,
            max_decompressed_bytes: 256 * 1024 * 1024,
            max_regex_pattern_bytes: 64 * 1024,
            max_regex_size_bytes: 10 * 1024 * 1024,
            max_regex_dfa_bytes: 10 * 1024 * 1024,
            max_regex_matches: 10_000,
            max_graph_nodes: 2_000,
            max_data_cache_pages: 64,
            max_csv_fields: 4_096,
        }
    }
}
