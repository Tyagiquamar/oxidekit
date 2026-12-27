use oxidekit_core::{CancellationToken, OxideError, Result, SecurityLimits};
use serde_json::Value;
use similar::{ChangeTag, TextDiff};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    Equal,
    Insert,
    Delete,
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct SideBySideRow {
    pub left_line: Option<usize>,
    pub left_text: String,
    pub left_kind: DiffLineKind,
    pub right_line: Option<usize>,
    pub right_text: String,
    pub right_kind: DiffLineKind,
}

#[derive(Debug, Clone)]
pub struct TextDiffResult {
    pub lines: Vec<DiffLine>,
    pub side_by_side: Vec<SideBySideRow>,
    pub unified_patch: String,
    pub added: usize,
    pub removed: usize,
    pub unchanged: usize,
    pub elapsed_us: u128,
}

pub fn diff_text(old: &str, new: &str, context_lines: usize) -> TextDiffResult {
    let start = Instant::now();
    let diff = TextDiff::from_lines(old, new);
    let unified_patch = diff
        .unified_diff()
        .context_radius(context_lines)
        .header("a/input", "b/input")
        .to_string();

    let mut lines = Vec::new();
    let mut added = 0usize;
    let mut removed = 0usize;
    let mut unchanged = 0usize;

    let mut side_by_side = Vec::new();
    let mut pending_deletes: Vec<(Option<usize>, String)> = Vec::new();
    let mut pending_inserts: Vec<(Option<usize>, String)> = Vec::new();

    let flush_pending = |sbs: &mut Vec<SideBySideRow>,
                         dels: &mut Vec<(Option<usize>, String)>,
                         ins: &mut Vec<(Option<usize>, String)>| {
        let count = dels.len().max(ins.len());
        for i in 0..count {
            let (ll, lt, lk) = match dels.get(i) {
                Some((n, t)) => (*n, t.clone(), DiffLineKind::Delete),
                None => (None, String::new(), DiffLineKind::Equal),
            };
            let (rl, rt, rk) = match ins.get(i) {
                Some((n, t)) => (*n, t.clone(), DiffLineKind::Insert),
                None => (None, String::new(), DiffLineKind::Equal),
            };
            sbs.push(SideBySideRow {
                left_line: ll,
                left_text: lt,
                left_kind: lk,
                right_line: rl,
                right_text: rt,
                right_kind: rk,
            });
        }
        dels.clear();
        ins.clear();
    };

    for change in diff.iter_all_changes() {
        let text = change.value().trim_end_matches(['\r', '\n']).to_string();
        match change.tag() {
            ChangeTag::Equal => {
                flush_pending(
                    &mut side_by_side,
                    &mut pending_deletes,
                    &mut pending_inserts,
                );
                unchanged += 1;
                lines.push(DiffLine {
                    kind: DiffLineKind::Equal,
                    old_line: change.old_index().map(|i| i + 1),
                    new_line: change.new_index().map(|i| i + 1),
                    content: text.clone(),
                });
                side_by_side.push(SideBySideRow {
                    left_line: change.old_index().map(|i| i + 1),
                    left_text: text.clone(),
                    left_kind: DiffLineKind::Equal,
                    right_line: change.new_index().map(|i| i + 1),
                    right_text: text,
                    right_kind: DiffLineKind::Equal,
                });
            }
            ChangeTag::Delete => {
                removed += 1;
                let line_no = change.old_index().map(|i| i + 1);
                lines.push(DiffLine {
                    kind: DiffLineKind::Delete,
                    old_line: line_no,
                    new_line: None,
                    content: text.clone(),
                });
                pending_deletes.push((line_no, text));
            }
            ChangeTag::Insert => {
                added += 1;
                let line_no = change.new_index().map(|i| i + 1);
                lines.push(DiffLine {
                    kind: DiffLineKind::Insert,
                    old_line: None,
                    new_line: line_no,
                    content: text.clone(),
                });
                pending_inserts.push((line_no, text));
            }
        }
    }
    flush_pending(
        &mut side_by_side,
        &mut pending_deletes,
        &mut pending_inserts,
    );

    TextDiffResult {
        lines,
        side_by_side,
        unified_patch,
        added,
        removed,
        unchanged,
        elapsed_us: start.elapsed().as_micros(),
    }
}

pub fn diff_words(old: &str, new: &str) -> Vec<(DiffLineKind, String)> {
    let diff = TextDiff::from_words(old, new);
    diff.iter_all_changes()
        .map(|c| {
            let k = match c.tag() {
                ChangeTag::Equal => DiffLineKind::Equal,
                ChangeTag::Insert => DiffLineKind::Insert,
                ChangeTag::Delete => DiffLineKind::Delete,
            };
            (k, c.value().to_string())
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StructuralKind {
    Added,
    Removed,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuralChange {
    pub path: String,
    pub kind: StructuralKind,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// Structural JSON diff ignoring formatting and object key ordering.
pub fn diff_json_structural(
    old_json: &str,
    new_json: &str,
    limits: &SecurityLimits,
) -> Result<Vec<StructuralChange>> {
    let left = oxidekit_json::parse_json(old_json, limits)?;
    let right = oxidekit_json::parse_json(new_json, limits)?;
    let mut changes = Vec::new();
    diff_values("$", &left, &right, &mut changes);
    Ok(changes)
}

pub fn diff_yaml_structural(
    old_yaml: &str,
    new_yaml: &str,
    limits: &SecurityLimits,
) -> Result<Vec<StructuralChange>> {
    let left = oxidekit_json::convert::yaml_to_json(old_yaml, limits)?;
    let right = oxidekit_json::convert::yaml_to_json(new_yaml, limits)?;
    diff_json_structural(&left.output, &right.output, limits)
}

fn diff_values(path: &str, left: &Value, right: &Value, out: &mut Vec<StructuralChange>) {
    if out.len() >= 5_000 {
        return;
    }
    match (left, right) {
        (Value::Object(lmap), Value::Object(rmap)) => {
            let mut keys = BTreeSet::new();
            keys.extend(lmap.keys().map(String::as_str));
            keys.extend(rmap.keys().map(String::as_str));
            for key in keys {
                let child = format!("{path}.{key}");
                match (lmap.get(key), rmap.get(key)) {
                    (Some(lv), Some(rv)) => diff_values(&child, lv, rv, out),
                    (Some(lv), None) => out.push(StructuralChange {
                        path: child,
                        kind: StructuralKind::Removed,
                        before: Some(compact(lv)),
                        after: None,
                    }),
                    (None, Some(rv)) => out.push(StructuralChange {
                        path: child,
                        kind: StructuralKind::Added,
                        before: None,
                        after: Some(compact(rv)),
                    }),
                    (None, None) => {}
                }
            }
        }
        (Value::Array(la), Value::Array(ra)) => {
            let max_len = la.len().max(ra.len());
            for i in 0..max_len {
                let child = format!("{path}[{i}]");
                match (la.get(i), ra.get(i)) {
                    (Some(lv), Some(rv)) => diff_values(&child, lv, rv, out),
                    (Some(lv), None) => out.push(StructuralChange {
                        path: child,
                        kind: StructuralKind::Removed,
                        before: Some(compact(lv)),
                        after: None,
                    }),
                    (None, Some(rv)) => out.push(StructuralChange {
                        path: child,
                        kind: StructuralKind::Added,
                        before: None,
                        after: Some(compact(rv)),
                    }),
                    (None, None) => {}
                }
            }
        }
        _ => {
            let ls = compact(left);
            let rs = compact(right);
            if ls != rs {
                out.push(StructuralChange {
                    path: path.to_string(),
                    kind: StructuralKind::Changed,
                    before: Some(ls),
                    after: Some(rs),
                });
            }
        }
    }
}

fn compact(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

pub fn format_structural_report(changes: &[StructuralChange]) -> String {
    if changes.is_empty() {
        return "No structural differences found (key order and formatting ignored).".into();
    }
    let mut out = String::new();
    for ch in changes {
        match ch.kind {
            StructuralKind::Added => {
                out.push_str(&format!(
                    "+ {} = {}\n",
                    ch.path,
                    ch.after.as_deref().unwrap_or("")
                ));
            }
            StructuralKind::Removed => {
                out.push_str(&format!(
                    "- {} = {}\n",
                    ch.path,
                    ch.before.as_deref().unwrap_or("")
                ));
            }
            StructuralKind::Changed => {
                out.push_str(&format!(
                    "~ {}: {} -> {}\n",
                    ch.path,
                    ch.before.as_deref().unwrap_or(""),
                    ch.after.as_deref().unwrap_or("")
                ));
            }
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct CsvDiffResult {
    pub added_rows: usize,
    pub removed_rows: usize,
    pub modified_rows: Vec<(usize, String, String)>,
}

pub fn diff_csv_rows(left_csv: &str, right_csv: &str) -> Result<CsvDiffResult> {
    let mut lr = csv::Reader::from_reader(left_csv.as_bytes());
    let mut rr = csv::Reader::from_reader(right_csv.as_bytes());
    let lrows: Vec<String> = lr
        .records()
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| OxideError::Parse(e.to_string()))?
        .into_iter()
        .map(|r| r.iter().collect::<Vec<_>>().join(","))
        .collect();
    let rrows: Vec<String> = rr
        .records()
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| OxideError::Parse(e.to_string()))?
        .into_iter()
        .map(|r| r.iter().collect::<Vec<_>>().join(","))
        .collect();
    let max_len = lrows.len().max(rrows.len());
    let mut added = 0;
    let mut removed = 0;
    let mut modified = Vec::new();
    for i in 0..max_len {
        match (lrows.get(i), rrows.get(i)) {
            (Some(a), Some(b)) if a != b => modified.push((i + 1, a.clone(), b.clone())),
            (Some(_), None) => removed += 1,
            (None, Some(_)) => added += 1,
            _ => {}
        }
    }
    Ok(CsvDiffResult {
        added_rows: added,
        removed_rows: removed,
        modified_rows: modified,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirEntryDiff {
    OnlyLeft(u64),
    OnlyRight(u64),
    SizeChanged { left: u64, right: u64 },
}

pub fn diff_directories(
    left: &Path,
    right: &Path,
    cancel: &CancellationToken,
) -> Result<BTreeMap<String, DirEntryDiff>> {
    let mut lm = BTreeMap::new();
    let mut rm = BTreeMap::new();
    collect_dir_sizes(left, left, &mut lm, cancel)?;
    collect_dir_sizes(right, right, &mut rm, cancel)?;
    let mut out = BTreeMap::new();
    let keys: BTreeSet<String> = lm.keys().chain(rm.keys()).cloned().collect();
    for k in keys {
        match (lm.get(&k), rm.get(&k)) {
            (Some(&a), None) => {
                out.insert(k, DirEntryDiff::OnlyLeft(a));
            }
            (None, Some(&b)) => {
                out.insert(k, DirEntryDiff::OnlyRight(b));
            }
            (Some(&a), Some(&b)) if a != b => {
                out.insert(k, DirEntryDiff::SizeChanged { left: a, right: b });
            }
            _ => {}
        }
    }
    Ok(out)
}

fn collect_dir_sizes(
    root: &Path,
    cur: &Path,
    map: &mut BTreeMap<String, u64>,
    cancel: &CancellationToken,
) -> Result<()> {
    for entry in std::fs::read_dir(cur)? {
        if cancel.is_cancelled() {
            return Err(OxideError::Cancelled);
        }
        let entry = entry?;
        let p = entry.path();
        let meta = entry.metadata()?;
        if meta.is_dir() {
            collect_dir_sizes(root, &p, map, cancel)?;
        } else {
            let rel = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            map.insert(rel, meta.len());
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct BinaryDiffSummary {
    pub equal: bool,
    pub left_size: u64,
    pub right_size: u64,
    pub first_diff_offset: Option<u64>,
    pub differing_bytes_sampled: usize,
}

pub fn diff_binary_files(
    left: &Path,
    right: &Path,
    cancel: &CancellationToken,
) -> Result<BinaryDiffSummary> {
    let mut fl = File::open(left)?;
    let mut fr = File::open(right)?;
    let left_size = fl.metadata()?.len();
    let right_size = fr.metadata()?.len();
    let mut bl = vec![0u8; 64 * 1024];
    let mut br = vec![0u8; 64 * 1024];
    let mut offset = 0u64;
    let mut first_diff = None;
    let mut diff_count = 0usize;

    loop {
        if cancel.is_cancelled() {
            return Err(OxideError::Cancelled);
        }
        let nl = fl.read(&mut bl)?;
        let nr = fr.read(&mut br)?;
        if nl == 0 && nr == 0 {
            break;
        }
        let min_n = nl.min(nr);
        for i in 0..min_n {
            if bl[i] != br[i] {
                if first_diff.is_none() {
                    first_diff = Some(offset + i as u64);
                }
                diff_count += 1;
            }
        }
        if nl != nr && first_diff.is_none() {
            first_diff = Some(offset + min_n as u64);
        }
        diff_count += nl.abs_diff(nr);
        offset += min_n as u64;
    }

    Ok(BinaryDiffSummary {
        equal: left_size == right_size && first_diff.is_none(),
        left_size,
        right_size,
        first_diff_offset: first_diff,
        differing_bytes_sampled: diff_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structural_json_diff_ignores_key_order() {
        let a = r#"{"b":2,"a":1,"nested":{"x":true}}"#;
        let b = r#"{"a":1,"b":2,"nested":{"x":true}}"#;
        let diff = diff_json_structural(a, b, &SecurityLimits::default()).unwrap();
        assert!(diff.is_empty());

        let c = r#"{"a":1,"b":3,"c":9}"#;
        let diff2 = diff_json_structural(a, c, &SecurityLimits::default()).unwrap();
        assert_eq!(diff2.len(), 3);
    }

    #[test]
    fn text_diff_unified_and_sbs() {
        let res = diff_text("line1\nline2\nline3\n", "line1\nlineTWO\nline3\nline4\n", 2);
        assert_eq!(res.added, 2);
        assert_eq!(res.removed, 1);
        assert!(res.unified_patch.contains("-line2"));
        assert!(res.unified_patch.contains("+lineTWO"));
    }
}
