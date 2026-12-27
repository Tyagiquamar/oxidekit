use serde_json::Value;

#[derive(Debug, Clone)]
pub struct TreeRow {
    pub path: String,
    pub key: String,
    pub value_preview: String,
    pub kind: &'static str,
    pub depth: usize,
    pub child_count: usize,
}

/// Flattens a JSON value into bounded lazy tree rows respecting expanded paths.
pub fn build_visible_tree(
    root: &Value,
    expanded_paths: &std::collections::HashSet<String>,
    max_rows: usize,
) -> (Vec<TreeRow>, bool) {
    let mut rows = Vec::new();
    let mut truncated = false;
    let mut stack: Vec<(String, String, &Value, usize)> = vec![("$".into(), "$".into(), root, 0)];

    while let Some((path, key, val, depth)) = stack.pop() {
        if rows.len() >= max_rows {
            truncated = true;
            break;
        }
        let (kind, child_count, preview) = match val {
            Value::Null => ("null", 0, "null".into()),
            Value::Bool(b) => ("bool", 0, b.to_string()),
            Value::Number(n) => ("number", 0, n.to_string()),
            Value::String(s) => ("string", 0, truncate_preview(&format!("\"{s}\""), 80)),
            Value::Array(a) => ("array", a.len(), format!("[{} items]", a.len())),
            Value::Object(m) => ("object", m.len(), format!("{{{} keys}}", m.len())),
        };
        let is_expanded = child_count > 0 && (depth == 0 || expanded_paths.contains(&path));
        rows.push(TreeRow {
            path: path.clone(),
            key,
            value_preview: preview,
            kind,
            depth,
            child_count,
        });
        if is_expanded {
            match val {
                Value::Array(items) => {
                    for (idx, item) in items.iter().enumerate().rev() {
                        stack.push((
                            format!("{path}[{idx}]"),
                            format!("[{idx}]"),
                            item,
                            depth + 1,
                        ));
                    }
                }
                Value::Object(map) => {
                    for (k, v) in map.iter().rev() {
                        let next_path = if k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                        {
                            format!("{path}.{k}")
                        } else {
                            format!("{path}[\"{}\"]", k.replace('"', "\\\""))
                        };
                        stack.push((next_path, k.clone(), v, depth + 1));
                    }
                }
                _ => {}
            }
        }
    }
    (rows, truncated)
}

fn truncate_preview(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let prefix: String = s.chars().take(max_chars).collect();
        format!("{prefix}...")
    }
}
