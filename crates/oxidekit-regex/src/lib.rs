use memmap2::Mmap;
use oxidekit_core::{CancellationToken, OxideError, Result, SecurityLimits};
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::Path;
use std::time::Instant;

pub const ENGINE_LIMITATIONS_NOTE: &str = "OxideKit uses the Rust `regex` engine (finite automata, guaranteed linear time against ReDoS). \
Lookaround assertions ((?=...), (?!...), (?<=...), (?<!...)) and backreferences (\\1, \\k<name>) are intentionally unsupported in the default engine.";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RegexFlags {
    pub case_insensitive: bool,
    pub multi_line: bool,
    pub dot_matches_new_line: bool,
    pub ignore_whitespace: bool,
    pub unicode: bool,
}

impl RegexFlags {
    pub fn default_interactive() -> Self {
        Self {
            unicode: true,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureGroup {
    pub index: usize,
    pub name: Option<String>,
    pub text: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchRecord {
    pub index: usize,
    pub line: usize,
    pub column: usize,
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub groups: Vec<CaptureGroup>,
}

#[derive(Debug, Clone)]
pub struct RegexEvaluation {
    pub matches: Vec<MatchRecord>,
    pub total_matches_found: usize,
    pub truncated: bool,
    pub replaced: Option<String>,
    pub elapsed_us: u128,
}

pub fn build_regex(
    pattern: &str,
    flags: &RegexFlags,
    limits: &SecurityLimits,
) -> Result<regex::Regex> {
    if pattern.is_empty() {
        return Err(OxideError::InvalidInput(
            "regex pattern cannot be empty".into(),
        ));
    }
    if pattern.len() > limits.max_regex_pattern_bytes {
        return Err(OxideError::LimitExceeded(format!(
            "regex pattern exceeds {} bytes",
            limits.max_regex_pattern_bytes
        )));
    }
    RegexBuilder::new(pattern)
        .case_insensitive(flags.case_insensitive)
        .multi_line(flags.multi_line)
        .dot_matches_new_line(flags.dot_matches_new_line)
        .ignore_whitespace(flags.ignore_whitespace)
        .unicode(flags.unicode)
        .size_limit(limits.max_regex_size_bytes)
        .dfa_size_limit(limits.max_regex_dfa_bytes)
        .build()
        .map_err(|e| OxideError::InvalidInput(format!("invalid regex pattern: {e}")))
}

pub fn evaluate_regex(
    pattern: &str,
    text: &str,
    replacement: Option<&str>,
    flags: &RegexFlags,
    limits: &SecurityLimits,
) -> Result<RegexEvaluation> {
    let start = Instant::now();
    let re = build_regex(pattern, flags, limits)?;
    let capture_names: Vec<Option<String>> =
        re.capture_names().map(|n| n.map(str::to_string)).collect();

    let mut line_starts = vec![0usize];
    for (idx, b) in text.bytes().enumerate() {
        if b == b'\n' {
            line_starts.push(idx + 1);
        }
    }
    let offset_to_lc = |offset: usize| -> (usize, usize) {
        let line_idx = match line_starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let line_start = line_starts[line_idx];
        let col = text[line_start..offset].chars().count() + 1;
        (line_idx + 1, col)
    };

    let mut matches = Vec::new();
    let mut total_matches_found = 0usize;
    let mut truncated = false;

    for (m_idx, caps) in re.captures_iter(text).enumerate() {
        total_matches_found += 1;
        if matches.len() >= limits.max_regex_matches {
            truncated = true;
            continue;
        }
        let whole = caps.get(0).unwrap();
        let (line, column) = offset_to_lc(whole.start());
        let mut groups = Vec::new();
        for g_idx in 1..caps.len() {
            if let Some(g) = caps.get(g_idx) {
                groups.push(CaptureGroup {
                    index: g_idx,
                    name: capture_names.get(g_idx).cloned().flatten(),
                    text: g.as_str().to_string(),
                    start: g.start(),
                    end: g.end(),
                });
            }
        }
        matches.push(MatchRecord {
            index: m_idx,
            line,
            column,
            start: whole.start(),
            end: whole.end(),
            text: whole.as_str().to_string(),
            groups,
        });
    }

    let replaced = replacement.map(|rep| re.replace_all(text, rep).into_owned());
    Ok(RegexEvaluation {
        matches,
        total_matches_found,
        truncated,
        replaced,
        elapsed_us: start.elapsed().as_micros(),
    })
}

#[derive(Debug, Clone)]
pub struct FileMatchLine {
    pub line_number: u64,
    pub byte_offset: u64,
    pub line_preview: String,
}

#[derive(Debug, Clone)]
pub struct FileSearchResult {
    pub matches: Vec<FileMatchLine>,
    pub lines_scanned: u64,
    pub bytes_scanned: u64,
    pub truncated: bool,
    pub elapsed_us: u128,
}

/// Memory-mapped line-oriented regex search with cooperative cancellation.
pub fn search_file_mmap(
    path: &Path,
    pattern: &str,
    flags: &RegexFlags,
    max_matches: usize,
    limits: &SecurityLimits,
    cancel: &CancellationToken,
) -> Result<FileSearchResult> {
    let start = Instant::now();
    let re = build_regex(pattern, flags, limits)?;
    let file = File::open(path)?;
    let len = file.metadata()?.len();
    if len == 0 {
        return Ok(FileSearchResult {
            matches: Vec::new(),
            lines_scanned: 0,
            bytes_scanned: 0,
            truncated: false,
            elapsed_us: start.elapsed().as_micros(),
        });
    }

    // SAFETY: Caller opens a local read-only file; we never mutate it while mapped.
    let mmap = unsafe { Mmap::map(&file)? };
    let data = &mmap[..];

    let mut matches = Vec::new();
    let mut lines_scanned = 0u64;
    let mut offset = 0usize;
    let mut truncated = false;

    while offset < data.len() {
        if lines_scanned & 0x3FFF == 0 && cancel.is_cancelled() {
            return Err(OxideError::Cancelled);
        }
        let end = data[offset..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(data.len(), |p| offset + p);
        let raw_line = &data[offset..end];
        let trimmed = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        lines_scanned += 1;

        if let Ok(line_str) = std::str::from_utf8(trimmed)
            && re.is_match(line_str)
        {
            if matches.len() >= max_matches {
                truncated = true;
                break;
            }
            let preview = if line_str.len() > 240 {
                let mut end_idx = 240;
                while !line_str.is_char_boundary(end_idx) {
                    end_idx -= 1;
                }
                format!("{}...", &line_str[..end_idx])
            } else {
                line_str.to_string()
            };
            matches.push(FileMatchLine {
                line_number: lines_scanned,
                byte_offset: offset as u64,
                line_preview: preview,
            });
        }
        offset = if end < data.len() {
            end + 1
        } else {
            data.len()
        };
    }

    Ok(FileSearchResult {
        matches,
        lines_scanned,
        bytes_scanned: offset as u64,
        truncated,
        elapsed_us: start.elapsed().as_micros(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn matches_named_groups_and_replaces() {
        let res = evaluate_regex(
            r"(?P<year>\d{4})-(?P<month>\d{2})-(?P<day>\d{2})",
            "dates: 2026-12-26 and 2025-01-09",
            Some("${day}/${month}/${year}"),
            &RegexFlags::default_interactive(),
            &SecurityLimits::default(),
        )
        .unwrap();
        assert_eq!(res.matches.len(), 2);
        assert_eq!(res.matches[0].line, 1);
        assert_eq!(res.matches[0].column, 8);
        assert_eq!(res.matches[0].groups[0].name.as_deref(), Some("year"));
        assert_eq!(res.matches[0].groups[0].text, "2026");
        assert_eq!(
            res.replaced.as_deref(),
            Some("dates: 26/12/2026 and 09/01/2025")
        );
    }

    #[test]
    fn rejects_unsupported_lookaround() {
        assert!(
            evaluate_regex(
                "(?=abc)a",
                "abc",
                None,
                &RegexFlags::default_interactive(),
                &SecurityLimits::default(),
            )
            .is_err()
        );
    }

    #[test]
    fn searches_file_and_respects_cancel() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        writeln!(
            tmp,
            "info ok\nerror disk full\nwarn slow query\nerror timeout"
        )
        .unwrap();
        let cancel = CancellationToken::new();
        let res = search_file_mmap(
            tmp.path(),
            r"^error\s+",
            &RegexFlags::default_interactive(),
            100,
            &SecurityLimits::default(),
            &cancel,
        )
        .unwrap();
        assert_eq!(res.matches.len(), 2);
        assert_eq!(res.matches[0].line_number, 2);
        assert_eq!(res.matches[1].line_number, 4);

        cancel.cancel();
        let cancelled = search_file_mmap(
            tmp.path(),
            "error",
            &RegexFlags::default_interactive(),
            10,
            &SecurityLimits::default(),
            &cancel,
        );
        assert!(matches!(cancelled, Err(OxideError::Cancelled)));
    }
}
