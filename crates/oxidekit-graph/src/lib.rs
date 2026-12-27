use oxidekit_core::{OxideError, Result};
use resvg::usvg;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphNode {
    pub id: usize,
    pub path: String,
    pub title: String,
    pub subtitle: String,
    pub kind: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub depth: usize,
    pub collapsed: bool,
    pub hidden_children: usize,
    pub entries: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphEdge {
    pub from: usize,
    pub to: usize,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct JsonGraphModel {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub truncated: bool,
    pub bounds_width: f32,
    pub bounds_height: f32,
}

impl JsonGraphModel {
    pub fn from_json_str(
        json: &str,
        collapsed_paths: &HashSet<String>,
        max_nodes: usize,
        limits: &oxidekit_core::SecurityLimits,
    ) -> Result<Self> {
        let val = oxidekit_json::parse_json(json, limits)?;
        Ok(Self::from_value(&val, collapsed_paths, max_nodes))
    }

    pub fn from_value(root: &Value, collapsed_paths: &HashSet<String>, max_nodes: usize) -> Self {
        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        let mut truncated = false;
        let mut depth_next_y: HashMap<usize, f32> = HashMap::new();

        build_node(
            root,
            "$".into(),
            "root".into(),
            0,
            None,
            collapsed_paths,
            max_nodes,
            &mut nodes,
            &mut edges,
            &mut depth_next_y,
            &mut truncated,
        );

        let bounds_width = nodes
            .iter()
            .map(|n| n.x + n.width + 64.0)
            .fold(400.0f32, f32::max);
        let bounds_height = nodes
            .iter()
            .map(|n| n.y + n.height + 64.0)
            .fold(300.0f32, f32::max);

        Self {
            nodes,
            edges,
            truncated,
            bounds_width,
            bounds_height,
        }
    }

    /// Viewport culling for responsive pan/zoom rendering on integrated GPUs.
    pub fn visible_nodes(&self, min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> Vec<&GraphNode> {
        self.nodes
            .iter()
            .filter(|n| {
                n.x + n.width >= min_x && n.x <= max_x && n.y + n.height >= min_y && n.y <= max_y
            })
            .collect()
    }

    pub fn search(&self, query: &str) -> Vec<usize> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        self.nodes
            .iter()
            .filter(|n| {
                n.title.to_lowercase().contains(&q)
                    || n.path.to_lowercase().contains(&q)
                    || n.entries.iter().any(|(k, v)| {
                        k.to_lowercase().contains(&q) || v.to_lowercase().contains(&q)
                    })
            })
            .map(|n| n.id)
            .collect()
    }

    pub fn to_svg(&self, dark: bool) -> String {
        let (bg, node_bg, border, text, muted, accent) = if dark {
            (
                "#141517", "#1E2024", "#34373D", "#ECEFF4", "#9AA0A6", "#D95F2B",
            )
        } else {
            (
                "#F7F5F2", "#FFFFFF", "#D8D2CA", "#1E1C1A", "#68625B", "#C24B1A",
            )
        };

        let mut svg = String::new();
        svg.push_str(&format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.0}\" height=\"{:.0}\" viewBox=\"0 0 {:.0} {:.0}\">",
            self.bounds_width, self.bounds_height, self.bounds_width, self.bounds_height
        ));
        svg.push_str(&format!(
            "<rect width=\"100%\" height=\"100%\" fill=\"{bg}\"/>"
        ));

        for edge in &self.edges {
            if let (Some(a), Some(b)) = (self.nodes.get(edge.from), self.nodes.get(edge.to)) {
                let x1 = a.x + a.width;
                let y1 = a.y + a.height * 0.5;
                let x2 = b.x;
                let y2 = b.y + b.height * 0.5;
                let cx = (x1 + x2) * 0.5;
                svg.push_str(&format!(
                    "<path d=\"M {x1:.1} {y1:.1} C {cx:.1} {y1:.1}, {cx:.1} {y2:.1}, {x2:.1} {y2:.1}\" fill=\"none\" stroke=\"{accent}\" stroke-opacity=\"0.6\" stroke-width=\"1.6\"/>"
                ));
            }
        }

        for node in &self.nodes {
            svg.push_str(&format!(
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"8\" fill=\"{node_bg}\" stroke=\"{border}\" stroke-width=\"1.2\"/>",
                node.x, node.y, node.width, node.height
            ));
            svg.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"monospace\" font-size=\"12\" font-weight=\"bold\" fill=\"{accent}\">{}</text>",
                node.x + 12.0,
                node.y + 20.0,
                xml_esc(&node.title)
            ));
            svg.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"monospace\" font-size=\"10\" fill=\"{muted}\">{}</text>",
                node.x + 12.0,
                node.y + 34.0,
                xml_esc(&node.subtitle)
            ));
            for (idx, (k, v)) in node.entries.iter().enumerate() {
                let ly = node.y + 52.0 + idx as f32 * 16.0;
                svg.push_str(&format!(
                    "<text x=\"{:.1}\" y=\"{ly:.1}\" font-family=\"monospace\" font-size=\"11\" fill=\"{text}\">{}: {}</text>",
                    node.x + 12.0,
                    xml_esc(k),
                    xml_esc(v)
                ));
            }
        }
        svg.push_str("</svg>");
        svg
    }

    pub fn to_png(&self, dark: bool) -> Result<Vec<u8>> {
        let svg_str = self.to_svg(dark);
        let opt = usvg::Options::default();
        let font_resolver = usvg::FontdbResolver::new(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_system_fonts();
            db
        });
        let resolvers = usvg::Resolvers {
            font: &font_resolver,
            ..usvg::Resolvers::default()
        };
        let tree = usvg::Tree::from_str(&svg_str, &opt, &resolvers)
            .map_err(|e| OxideError::Conversion(format!("SVG parse failed: {e}")))?;
        let width = self.bounds_width.ceil().clamp(64.0, 4096.0) as u32;
        let height = self.bounds_height.ceil().clamp(64.0, 4096.0) as u32;
        let mut pixmap = tiny_skia::Pixmap::new(width, height)
            .ok_or_else(|| OxideError::Conversion("failed to allocate PNG canvas".into()))?;
        let sx = width as f32 / tree.size().width().max(1.0);
        let sy = height as f32 / tree.size().height().max(1.0);
        let transform = tiny_skia::Transform::from_scale(sx, sy);
        resvg::render(&tree, transform, &mut pixmap.as_mut());
        pixmap
            .encode_png()
            .map_err(|e| OxideError::Conversion(format!("PNG encode failed: {e}")))
    }
}

#[allow(clippy::too_many_arguments)]
fn build_node(
    val: &Value,
    path: String,
    title: String,
    depth: usize,
    parent: Option<(usize, String)>,
    collapsed_paths: &HashSet<String>,
    max_nodes: usize,
    nodes: &mut Vec<GraphNode>,
    edges: &mut Vec<GraphEdge>,
    depth_next_y: &mut HashMap<usize, f32>,
    truncated: &mut bool,
) -> Option<usize> {
    if nodes.len() >= max_nodes {
        *truncated = true;
        return None;
    }

    let mut entries = Vec::new();
    let mut children: Vec<(String, String, &Value)> = Vec::new();
    let (kind, subtitle) = match val {
        Value::Object(map) => {
            for (k, v) in map {
                let child_path = format!("{path}.{k}");
                match v {
                    Value::Object(_) | Value::Array(_) => children.push((child_path, k.clone(), v)),
                    _ => {
                        if entries.len() < 8 {
                            entries.push((k.clone(), truncate(&v.to_string(), 28)));
                        }
                    }
                }
            }
            ("object", format!("{} keys", map.len()))
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                let child_path = format!("{path}[{i}]");
                match v {
                    Value::Object(_) | Value::Array(_) => {
                        children.push((child_path, format!("[{i}]"), v))
                    }
                    _ => {
                        if entries.len() < 8 {
                            entries.push((format!("[{i}]"), truncate(&v.to_string(), 28)));
                        }
                    }
                }
            }
            ("array", format!("{} items", items.len()))
        }
        scalar => {
            entries.push(("value".into(), truncate(&scalar.to_string(), 32)));
            ("scalar", oxidekit_json::value_kind(scalar).into())
        }
    };

    let collapsed = collapsed_paths.contains(&path);
    let hidden_children = if collapsed { children.len() } else { 0 };
    let width = 230.0f32;
    let height = 46.0 + entries.len() as f32 * 16.0 + if hidden_children > 0 { 16.0 } else { 0.0 };
    let col_x = 32.0 + depth as f32 * 290.0;
    let y = *depth_next_y.get(&depth).unwrap_or(&32.0);
    depth_next_y.insert(depth, y + height + 24.0);

    let id = nodes.len();
    nodes.push(GraphNode {
        id,
        path: path.clone(),
        title: truncate(&title, 26),
        subtitle,
        kind: kind.into(),
        x: col_x,
        y,
        width,
        height,
        depth,
        collapsed,
        hidden_children,
        entries,
    });
    if let Some((pid, label)) = parent {
        edges.push(GraphEdge {
            from: pid,
            to: id,
            label,
        });
    }

    if !collapsed {
        for (cpath, clabel, cval) in children {
            if build_node(
                cval,
                cpath,
                clabel.clone(),
                depth + 1,
                Some((id, clabel)),
                collapsed_paths,
                max_nodes,
                nodes,
                edges,
                depth_next_y,
                truncated,
            )
            .is_none()
            {
                break;
            }
        }
    }
    Some(id)
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let p: String = s.chars().take(max_chars).collect();
        format!("{p}...")
    }
}

fn xml_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_culls_searches_and_exports_graph() {
        let json = r#"{"service":{"name":"oxidekit","ports":[8080,8443]},"ok":true}"#;
        let model =
            JsonGraphModel::from_json_str(json, &HashSet::new(), 100, &Default::default()).unwrap();
        assert_eq!(model.nodes.len(), 3);
        assert_eq!(model.edges.len(), 2);
        assert_eq!(model.search("oxidekit").len(), 1);
        assert!(!model.visible_nodes(0.0, 0.0, 400.0, 400.0).is_empty());

        let svg = model.to_svg(true);
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("oxidekit"));

        let png = model.to_png(true).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
    }
}
