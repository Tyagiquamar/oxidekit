#[cfg(feature = "parquet")]
pub mod parquet_reader;
pub mod pipeline_exec;
pub mod sql;

use memmap2::Mmap;
use oxidekit_core::{CancellationToken, OxideError, ProgressUpdate, Result, SecurityLimits};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Lines per sparse checkpoint entry (e.g. 256 -> 10M lines uses ~320 KB index RAM).
pub const CHECKPOINT_STRIDE: usize = 256;
pub const DEFAULT_PAGE_LINES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataFormat {
    Json,
    Jsonl,
    Csv,
    Tsv,
    Parquet,
    PlainLog,
}

impl DataFormat {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Json => "JSON",
            Self::Jsonl => "JSONL / NDJSON",
            Self::Csv => "CSV",
            Self::Tsv => "TSV",
            Self::Parquet => "Apache Parquet",
            Self::PlainLog => "Plain Log / Text",
        }
    }

    pub fn detect(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("json") => Self::Json,
            Some("jsonl" | "ndjson") => Self::Jsonl,
            Some("csv") => Self::Csv,
            Some("tsv") => Self::Tsv,
            Some("parquet" | "parq") => Self::Parquet,
            _ => Self::PlainLog,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FileIndexSummary {
    pub path: PathBuf,
    pub format: DataFormat,
    pub file_size_bytes: u64,
    pub total_lines: u64,
    pub columns: Vec<String>,
    pub elapsed_us: u128,
}

/// Memory-mapped line-indexed reader with sparse checkpoints and bounded LRU page cache.
pub struct IndexedDataFile {
    path: PathBuf,
    format: DataFormat,
    file_size_bytes: u64,
    mmap: Option<Mmap>,
    /// Byte offset of line `i * CHECKPOINT_STRIDE` (0-indexed).
    checkpoints: Vec<u64>,
    total_lines: u64,
    columns: Vec<String>,
    cache: HashMap<u64, Vec<String>>,
    cache_order: VecDeque<u64>,
    max_cache_pages: usize,
}

impl IndexedDataFile {
    pub fn open_and_index<F>(
        path: &Path,
        limits: &SecurityLimits,
        cancel: &CancellationToken,
        mut on_progress: F,
    ) -> Result<Self>
    where
        F: FnMut(ProgressUpdate),
    {
        let format = DataFormat::detect(path);
        let file = File::open(path)?;
        let file_size_bytes = file.metadata()?.len();

        if file_size_bytes == 0 {
            return Ok(Self {
                path: path.to_path_buf(),
                format,
                file_size_bytes: 0,
                mmap: None,
                checkpoints: vec![0],
                total_lines: 0,
                columns: Vec::new(),
                cache: HashMap::new(),
                cache_order: VecDeque::new(),
                max_cache_pages: limits.max_data_cache_pages.max(4),
            });
        }

        // SAFETY: Opened read-only; caller must not truncate/mutate backing file concurrently.
        let mmap = unsafe { Mmap::map(&file)? };
        let data = &mmap[..];

        let mut checkpoints = vec![0u64];
        let mut total_lines = 0u64;
        let mut pos = 0usize;
        let mut last_report = Instant::now();

        while pos < data.len() {
            if total_lines & 0xFFFF == 0 && cancel.is_cancelled() {
                return Err(OxideError::Cancelled);
            }
            if let Some(rel) = data[pos..].iter().position(|&b| b == b'\n') {
                pos += rel + 1;
                total_lines += 1;
                if total_lines.is_multiple_of(CHECKPOINT_STRIDE as u64) && pos < data.len() {
                    checkpoints.push(pos as u64);
                }
            } else {
                total_lines += 1;
                pos = data.len();
            }

            if last_report.elapsed().as_millis() >= 120 {
                on_progress(ProgressUpdate {
                    job_id: 0,
                    message: format!("Indexing {} ({} lines)...", format.label(), total_lines),
                    completed: pos as u64,
                    total: Some(file_size_bytes),
                });
                last_report = Instant::now();
            }
        }

        let mut reader = Self {
            path: path.to_path_buf(),
            format,
            file_size_bytes,
            mmap: Some(mmap),
            checkpoints,
            total_lines,
            columns: Vec::new(),
            cache: HashMap::new(),
            cache_order: VecDeque::new(),
            max_cache_pages: limits.max_data_cache_pages.max(4),
        };
        reader.columns = reader.detect_columns();
        Ok(reader)
    }

    pub fn summary(&self, elapsed_us: u128) -> FileIndexSummary {
        FileIndexSummary {
            path: self.path.clone(),
            format: self.format,
            file_size_bytes: self.file_size_bytes,
            total_lines: self.total_lines,
            columns: self.columns.clone(),
            elapsed_us,
        }
    }

    pub fn total_lines(&self) -> u64 {
        self.total_lines
    }

    pub fn file_size_bytes(&self) -> u64 {
        self.file_size_bytes
    }

    pub fn format(&self) -> DataFormat {
        self.format
    }

    pub fn columns(&self) -> &[String] {
        &self.columns
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn detect_columns(&mut self) -> Vec<String> {
        let first_lines = self.read_lines(0, 1);
        let Some(first) = first_lines.first() else {
            return Vec::new();
        };
        match self.format {
            DataFormat::Csv => parse_delimited_row(first, b','),
            DataFormat::Tsv => parse_delimited_row(first, b'\t'),
            DataFormat::Jsonl => serde_json::from_str::<serde_json::Value>(first)
                .ok()
                .and_then(|v| {
                    v.as_object()
                        .map(|m| m.keys().take(32).cloned().collect::<Vec<_>>())
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// Reads an arbitrary window `[start_line, start_line + count)` via sparse checkpoints + LRU cache.
    pub fn read_lines(&mut self, start_line: u64, count: usize) -> Vec<String> {
        if count == 0 || start_line >= self.total_lines {
            return Vec::new();
        }
        let end_line = (start_line + count as u64).min(self.total_lines);
        let mut out = Vec::with_capacity((end_line - start_line) as usize);
        let mut line = start_line;
        while line < end_line {
            let page_idx = line / DEFAULT_PAGE_LINES as u64;
            let page_start = page_idx * DEFAULT_PAGE_LINES as u64;
            let offset_in_page = (line - page_start) as usize;
            self.ensure_page_loaded(page_idx);
            let Some(page) = self.cache.get(&page_idx) else {
                break;
            };
            if offset_in_page >= page.len() {
                break;
            }
            let take = ((end_line - line) as usize).min(page.len() - offset_in_page);
            out.extend_from_slice(&page[offset_in_page..offset_in_page + take]);
            line += take as u64;
        }
        out
    }

    fn ensure_page_loaded(&mut self, page_idx: u64) {
        if self.cache.contains_key(&page_idx) {
            return;
        }
        let Some(mmap) = self.mmap.as_ref() else {
            return;
        };
        let data = &mmap[..];
        let start_byte = self
            .checkpoints
            .get(page_idx as usize)
            .copied()
            .unwrap_or(data.len() as u64) as usize;
        if start_byte >= data.len() {
            self.insert_cache(page_idx, Vec::new());
            return;
        }
        let mut lines = Vec::with_capacity(DEFAULT_PAGE_LINES);
        let mut pos = start_byte;
        while pos < data.len() && lines.len() < DEFAULT_PAGE_LINES {
            let end = data[pos..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(data.len(), |r| pos + r);
            let raw = &data[pos..end];
            let trimmed = raw.strip_suffix(b"\r").unwrap_or(raw);
            lines.push(String::from_utf8_lossy(trimmed).into_owned());
            pos = if end < data.len() {
                end + 1
            } else {
                data.len()
            };
        }
        self.insert_cache(page_idx, lines);
    }

    fn insert_cache(&mut self, page_idx: u64, lines: Vec<String>) {
        if self.cache.len() >= self.max_cache_pages
            && let Some(evict) = self.cache_order.pop_front()
        {
            self.cache.remove(&evict);
        }
        self.cache.insert(page_idx, lines);
        self.cache_order.push_back(page_idx);
    }

    /// Reads raw byte chunk for hex/chunk-based inspection of giant files.
    pub fn read_chunk(&self, offset: u64, len: usize) -> Vec<u8> {
        let Some(mmap) = self.mmap.as_ref() else {
            return Vec::new();
        };
        let start = (offset as usize).min(mmap.len());
        let end = start.saturating_add(len).min(mmap.len());
        mmap[start..end].to_vec()
    }

    /// Streaming case-insensitive substring search with cancellation and match cap.
    pub fn search_substring(
        &self,
        needle: &str,
        max_hits: usize,
        cancel: &CancellationToken,
    ) -> Result<Vec<(u64, String)>> {
        let q = needle.to_lowercase();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let Some(mmap) = self.mmap.as_ref() else {
            return Ok(Vec::new());
        };
        let data = &mmap[..];
        let mut hits = Vec::new();
        let mut line_no = 0u64;
        let mut pos = 0usize;
        while pos < data.len() {
            if line_no & 0x3FFF == 0 && cancel.is_cancelled() {
                return Err(OxideError::Cancelled);
            }
            let end = data[pos..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(data.len(), |r| pos + r);
            let raw = &data[pos..end];
            let trimmed = raw.strip_suffix(b"\r").unwrap_or(raw);
            let line = String::from_utf8_lossy(trimmed);
            if line.to_lowercase().contains(&q) {
                hits.push((line_no, truncate_line(&line, 240)));
                if hits.len() >= max_hits {
                    break;
                }
            }
            line_no += 1;
            pos = if end < data.len() {
                end + 1
            } else {
                data.len()
            };
        }
        Ok(hits)
    }

    /// Streams lines matching `needle` directly to an output file with bounded RAM.
    pub fn export_filtered_lines(
        &self,
        needle: &str,
        output_path: &Path,
        cancel: &CancellationToken,
    ) -> Result<u64> {
        let q = needle.to_lowercase();
        let Some(mmap) = self.mmap.as_ref() else {
            File::create(output_path)?;
            return Ok(0);
        };
        let data = &mmap[..];
        let mut wtr = BufWriter::new(File::create(output_path)?);
        let mut written = 0u64;
        let mut line_no = 0u64;
        let mut pos = 0usize;
        while pos < data.len() {
            if line_no & 0x3FFF == 0 && cancel.is_cancelled() {
                return Err(OxideError::Cancelled);
            }
            let end = data[pos..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(data.len(), |r| pos + r);
            let raw = &data[pos..end];
            let trimmed = raw.strip_suffix(b"\r").unwrap_or(raw);
            if q.is_empty() || String::from_utf8_lossy(trimmed).to_lowercase().contains(&q) {
                wtr.write_all(trimmed)?;
                wtr.write_all(b"\n")?;
                written += 1;
            }
            line_no += 1;
            pos = if end < data.len() {
                end + 1
            } else {
                data.len()
            };
        }
        wtr.flush()?;
        Ok(written)
    }
}

pub fn parse_delimited_row(line: &str, delimiter: u8) -> Vec<String> {
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(false)
        .delimiter(delimiter)
        .from_reader(line.as_bytes());
    rdr.records()
        .next()
        .and_then(|r| r.ok())
        .map(|rec| rec.iter().map(str::to_string).collect())
        .unwrap_or_else(|| vec![line.to_string()])
}

fn truncate_line(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let p: String = s.chars().take(max_chars).collect();
        format!("{p}...")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn indexes_pages_searches_and_exports_jsonl() {
        let mut tmp = tempfile::Builder::new()
            .suffix(".jsonl")
            .tempfile()
            .unwrap();
        for i in 0..700 {
            writeln!(
                tmp,
                r#"{{"id":{i},"kind":"{}"}}"#,
                if i % 100 == 0 { "spike" } else { "ok" }
            )
            .unwrap();
        }
        let mut idx = IndexedDataFile::open_and_index(
            tmp.path(),
            &SecurityLimits::default(),
            &CancellationToken::new(),
            |_| {},
        )
        .unwrap();
        assert_eq!(idx.total_lines(), 700);
        assert_eq!(idx.columns(), vec!["id", "kind"]);
        let slice = idx.read_lines(254, 5);
        assert_eq!(slice.len(), 5);
        assert!(slice[0].contains("\"id\":254"));
        assert!(slice[4].contains("\"id\":258"));

        let hits = idx
            .search_substring("spike", 20, &CancellationToken::new())
            .unwrap();
        assert_eq!(hits.len(), 7);

        let out = tempfile::NamedTempFile::new().unwrap();
        let count = idx
            .export_filtered_lines("spike", out.path(), &CancellationToken::new())
            .unwrap();
        assert_eq!(count, 7);
    }
}
