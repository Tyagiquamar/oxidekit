use gpui_kit::{
    ClipboardItem, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Point, StatefulInteractiveElement, Styled, Window,
    component::{ActiveTheme as _, input::Input},
    div,
    prelude::FluentBuilder as _,
    px,
};
use oxidekit_graph::JsonGraphModel;
use oxidekit_theme::OxidePalette;
use std::collections::HashSet;
use std::path::PathBuf;

use crate::{
    OxideKitApp,
    helpers::{badge, banner, card, kv_row, primary_btn, section_title, subtle_btn, tool_header},
};

pub struct GraphViewState {
    pub model: Option<JsonGraphModel>,
    pub collapsed_paths: HashSet<String>,
    pub selected_node_id: Option<usize>,
    pub matched_ids: HashSet<usize>,
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
    pub dragging: bool,
    pub drag_origin: Point<gpui_kit::Pixels>,
    pub drag_pan_start: (f32, f32),
    pub error: Option<String>,
}

impl Default for GraphViewState {
    fn default() -> Self {
        Self {
            model: None,
            collapsed_paths: HashSet::new(),
            selected_node_id: None,
            matched_ids: HashSet::new(),
            pan_x: 24.0,
            pan_y: 24.0,
            zoom: 1.0,
            dragging: false,
            drag_origin: Point::default(),
            drag_pan_start: (24.0, 24.0),
            error: None,
        }
    }
}

impl OxideKitApp {
    pub fn rebuild_graph(&mut self, json: &str, cx: &mut Context<Self>) {
        match JsonGraphModel::from_json_str(
            json,
            &self.graph.collapsed_paths,
            self.prefs.limits.max_graph_nodes,
            &self.prefs.limits,
        ) {
            Ok(model) => {
                let q = self.graph_search.read(cx).value().to_string();
                self.graph.matched_ids = model.search(&q).into_iter().collect();
                self.graph.error = None;
                self.graph.model = Some(model);
                self.status_message = "JSON graph updated".into();
            }
            Err(e) => {
                self.graph.error = Some(e.to_string());
                self.graph.model = None;
            }
        }
        cx.notify();
    }

    pub fn export_graph_svg(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self.graph.model.clone() else {
            return;
        };
        let dark = self.prefs.dark_mode;
        let rx = cx.prompt_for_new_path(&PathBuf::from("."), Some("oxidekit-graph.svg"));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(dest))) = rx.await {
                let svg = model.to_svg(dark);
                let write_res = std::fs::write(&dest, svg);
                let _ = this.update(cx, |app, cx| {
                    match write_res {
                        Ok(()) => {
                            app.status_message = format!("Exported SVG to {}", dest.display())
                        }
                        Err(e) => app.graph.error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn export_graph_png(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self.graph.model.clone() else {
            return;
        };
        let dark = self.prefs.dark_mode;
        let rx = cx.prompt_for_new_path(&PathBuf::from("."), Some("oxidekit-graph.png"));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(dest))) = rx.await {
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        let bytes = model.to_png(dark).map_err(|e| e.to_string())?;
                        std::fs::write(&dest, bytes).map_err(|e| e.to_string())?;
                        Ok::<_, String>(dest)
                    })
                    .await;
                let _ = this.update(cx, |app, cx| {
                    match res {
                        Ok(p) => app.status_message = format!("Exported PNG to {}", p.display()),
                        Err(e) => app.graph.error = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

pub fn render_graph_view(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let g = &app.graph;

    let toolbar = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .flex_wrap()
        .child(primary_btn(
            "graph-refresh",
            "Build from JSON Editor",
            cx.listener(|this, _, _, cx| {
                let json = this.json_input.read(cx).value().to_string();
                this.rebuild_graph(&json, cx);
            }),
        ))
        .child(
            div()
                .w(px(210.0))
                .rounded(px(5.0))
                .border_1()
                .border_color(palette.border_strong)
                .bg(palette.bg_input)
                .child(
                    Input::new(&app.graph_search)
                        .appearance(false)
                        .bordered(false),
                ),
        )
        .child(subtle_btn(
            "graph-search-btn",
            "Highlight",
            cx.listener(|this, _, _, cx| {
                if let Some(m) = &this.graph.model {
                    let q = this.graph_search.read(cx).value().to_string();
                    this.graph.matched_ids = m.search(&q).into_iter().collect();
                    this.status_message =
                        format!("{} node(s) matched", this.graph.matched_ids.len());
                }
                cx.notify();
            }),
        ))
        .child(subtle_btn(
            "graph-zoom-out",
            "-",
            cx.listener(|this, _, _, cx| {
                this.graph.zoom = (this.graph.zoom - 0.15).max(0.3);
                cx.notify();
            }),
        ))
        .child(badge(
            format!("{:.0}%", g.zoom * 100.0),
            palette.text_secondary,
            palette.bg_elevated,
        ))
        .child(subtle_btn(
            "graph-zoom-in",
            "+",
            cx.listener(|this, _, _, cx| {
                this.graph.zoom = (this.graph.zoom + 0.15).min(2.2);
                cx.notify();
            }),
        ))
        .child(subtle_btn(
            "graph-reset",
            "Reset View",
            cx.listener(|this, _, _, cx| {
                this.graph.pan_x = 24.0;
                this.graph.pan_y = 24.0;
                this.graph.zoom = 1.0;
                cx.notify();
            }),
        ))
        .child(subtle_btn(
            "graph-export-svg",
            "Export SVG",
            cx.listener(|this, _, window, cx| this.export_graph_svg(window, cx)),
        ))
        .child(subtle_btn(
            "graph-export-png",
            "Export PNG",
            cx.listener(|this, _, window, cx| this.export_graph_png(window, cx)),
        ));

    let z = g.zoom;
    let pan_x = g.pan_x;
    let pan_y = g.pan_y;

    let mut canvas_children = Vec::new();
    let mut selected_node_detail = None;

    if let Some(model) = &g.model {
        // Simple viewport cull bounds (generous window estimate for integrated GPU speed).
        let min_x = (-pan_x - 300.0) / z;
        let min_y = (-pan_y - 300.0) / z;
        let max_x = (-pan_x + 1800.0) / z;
        let max_y = (-pan_y + 1200.0) / z;

        for edge in &model.edges {
            if let (Some(a), Some(b)) = (model.nodes.get(edge.from), model.nodes.get(edge.to)) {
                let x1 = (a.x + a.width) * z + pan_x;
                let y1 = (a.y + a.height * 0.5) * z + pan_y;
                let x2 = b.x * z + pan_x;
                let y2 = (b.y + b.height * 0.5) * z + pan_y;
                let mid_x = (x1 + x2) * 0.5;
                let top = y1.min(y2);
                let span = (y2 - y1).abs().max(1.5);
                // Crisp orthogonal stepped connector (GPU-cheap quads, zero tessellation overhead).
                canvas_children.push(
                    div()
                        .absolute()
                        .left(px(x1))
                        .top(px(y1))
                        .w(px((mid_x - x1).max(1.0)))
                        .h(px(1.5))
                        .bg(palette.accent.opacity(0.65))
                        .into_any_element(),
                );
                canvas_children.push(
                    div()
                        .absolute()
                        .left(px(mid_x))
                        .top(px(top))
                        .w(px(1.5))
                        .h(px(span))
                        .bg(palette.accent.opacity(0.55))
                        .into_any_element(),
                );
                canvas_children.push(
                    div()
                        .absolute()
                        .left(px(mid_x))
                        .top(px(y2))
                        .w(px((x2 - mid_x).max(1.0)))
                        .h(px(1.5))
                        .bg(palette.accent.opacity(0.65))
                        .into_any_element(),
                );
            }
        }

        for node in model.visible_nodes(min_x, min_y, max_x, max_y) {
            let is_selected = g.selected_node_id == Some(node.id);
            let is_match = g.matched_ids.contains(&node.id);
            let nid = node.id;
            let border_color = if is_selected {
                palette.accent
            } else if is_match {
                palette.warning
            } else {
                palette.border_strong
            };
            let compact_lod = z < 0.55;
            let mut card_el = div()
                .id(("graph-node", nid))
                .cursor_pointer()
                .absolute()
                .left(px(node.x * z + pan_x))
                .top(px(node.y * z + pan_y))
                .w(px(node.width * z))
                .h(px(node.height * z))
                .rounded(px((7.0 * z).max(3.0)))
                .border_1()
                .border_color(border_color)
                .bg(if is_selected {
                    palette.bg_selected
                } else {
                    palette.bg_panel
                })
                .overflow_hidden()
                .p(px((8.0 * z).max(3.0)))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.graph.selected_node_id = Some(nid);
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px((11.5 * z).max(8.0)))
                                .font_weight(FontWeight::BOLD)
                                .text_color(palette.accent)
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(node.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px((9.5 * z).max(7.0)))
                                .text_color(palette.text_muted)
                                .child(node.subtitle.clone()),
                        ),
                );
            if !compact_lod {
                for (k, v) in &node.entries {
                    card_el = card_el.child(
                        div()
                            .flex()
                            .justify_between()
                            .gap(px(6.0))
                            .font_family(mono.clone())
                            .text_size(px((10.5 * z).max(7.5)))
                            .overflow_hidden()
                            .child(
                                div()
                                    .text_color(palette.text_secondary)
                                    .child(format!("{k}:")),
                            )
                            .child(
                                div()
                                    .text_color(palette.text_primary)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(v.clone()),
                            ),
                    );
                }
                if node.hidden_children > 0 {
                    card_el = card_el.child(
                        div()
                            .text_size(px((10.0 * z).max(7.0)))
                            .text_color(palette.warning)
                            .child(format!("+{} collapsed children", node.hidden_children)),
                    );
                }
            }
            canvas_children.push(card_el.into_any_element());
        }

        if let Some(sel) = g.selected_node_id.and_then(|id| model.nodes.get(id)) {
            let path = sel.path.clone();
            let path_for_toggle = path.clone();
            let is_collapsed = g.collapsed_paths.contains(&path);
            selected_node_detail = Some(
                card(palette)
                    .w(px(270.0))
                    .flex_shrink_0()
                    .child(section_title("SELECTED NODE", palette))
                    .child(kv_row("Path", sel.path.clone(), palette, mono.clone()))
                    .child(kv_row("Kind", sel.kind.clone(), palette, mono.clone()))
                    .child(kv_row(
                        "Summary",
                        sel.subtitle.clone(),
                        palette,
                        mono.clone(),
                    ))
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(subtle_btn(
                                "graph-copy-path",
                                "Copy Path",
                                cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(path.clone()));
                                    this.status_message = format!("Copied {path}");
                                    cx.notify();
                                }),
                            ))
                            .child(subtle_btn(
                                "graph-toggle-collapse",
                                if is_collapsed { "Expand" } else { "Collapse" },
                                cx.listener(move |this, _, _, cx| {
                                    if !this.graph.collapsed_paths.remove(&path_for_toggle) {
                                        this.graph.collapsed_paths.insert(path_for_toggle.clone());
                                    }
                                    let json = this.json_input.read(cx).value().to_string();
                                    this.rebuild_graph(&json, cx);
                                }),
                            )),
                    ),
            );
        }
    }

    let canvas = div()
        .id("graph-canvas")
        .relative()
        .flex_1()
        .min_h(px(300.0))
        .overflow_hidden()
        .rounded(px(6.0))
        .border_1()
        .border_color(palette.border)
        .bg(palette.bg_input)
        .cursor_grab()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, ev: &gpui_kit::MouseDownEvent, _, _| {
                this.graph.dragging = true;
                this.graph.drag_origin = ev.position;
                this.graph.drag_pan_start = (this.graph.pan_x, this.graph.pan_y);
            }),
        )
        .on_mouse_move(cx.listener(|this, ev: &gpui_kit::MouseMoveEvent, _, cx| {
            if this.graph.dragging {
                let dx: f32 = (ev.position.x - this.graph.drag_origin.x).into();
                let dy: f32 = (ev.position.y - this.graph.drag_origin.y).into();
                this.graph.pan_x = this.graph.drag_pan_start.0 + dx;
                this.graph.pan_y = this.graph.drag_pan_start.1 + dy;
                cx.notify();
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _, _, _| {
                this.graph.dragging = false;
            }),
        )
        .on_scroll(cx.listener(|this, ev: &gpui_kit::ScrollEvent, _, cx| {
            let delta_y: f32 = ev.delta.pixel_delta(px(16.0)).y.into();
            if delta_y > 0.0 {
                this.graph.zoom = (this.graph.zoom + 0.08).min(2.2);
            } else if delta_y < 0.0 {
                this.graph.zoom = (this.graph.zoom - 0.08).max(0.3);
            }
            cx.notify();
        }))
        .children(canvas_children);

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header(
            "JSON Graph Visualizer",
            "GPUI-native pan/zoom node graph with viewport culling, subtree collapse, LOD rendering, SVG & PNG export.",
            palette,
        ))
        .child(toolbar)
        .when_some(g.error.clone(), |el, err| {
            el.child(banner(err, palette.danger, palette))
        })
        .when(
            g.model.as_ref().is_some_and(|m| m.truncated),
            |el| {
                el.child(banner(
                    format!(
                        "Graph capped at {} nodes for responsiveness. Collapse subtrees or filter JSON with JSONPath first.",
                        app.prefs.limits.max_graph_nodes
                    ),
                    palette.warning,
                    palette,
                ))
            },
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(10.0))
                .child(canvas)
                .when_some(selected_node_detail, |el, panel| el.child(panel)),
        )
}
