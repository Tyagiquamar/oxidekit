mod helpers;
mod palette;
mod views_data;
mod views_extended;
mod views_graph;
mod views_home;
mod views_mvp;

use gpui_kit::{
    App, Context, Entity, FocusHandle, Focusable, FontWeight, InteractiveElement, IntoElement,
    KeyBinding, ParentElement, Render, StatefulInteractiveElement, Styled, Window, actions,
    component::input::{EditorState, Input, InputState},
    div,
    prelude::FluentBuilder as _,
    px, svg,
};
use oxidekit_core::{
    CancellationToken, PipelineStepSpec, StepKind, StepTrace, ToolCategory, ToolId, all_tools,
    find_tool, format_bytes_iec, format_duration_us,
};
use oxidekit_editor::{new_code_editor, new_single_line_input};
use oxidekit_generators::{UuidOptions, UuidVersion, generate_password, generate_uuids};
use oxidekit_regex::RegexFlags;
use oxidekit_storage::{AppPreferences, WorkspaceStore};
use oxidekit_theme::OxidePalette;
use std::collections::HashSet;

use helpers::{badge, banner, card, icon_tile, kv_row, section_title, subtle_btn};
use palette::{PaletteCommand, filtered_palette_entries, render_command_palette};
use views_data::{DataExplorerState, render_data_explorer};
use views_extended::{
    render_encoding_suite, render_network_tools, render_number_tools, render_pipelines,
    render_settings, render_text_tools,
};
use views_graph::{GraphViewState, render_graph_view};
use views_home::render_all_tools_home;
use views_mvp::{
    ConvertFormat, DiffMode, JsonSubMode, render_base64_tool, render_diff_tool,
    render_format_converter, render_hash_tool, render_json_tool, render_jwt_tool,
    render_regex_tool, render_timestamp_tool, render_url_tool, render_uuid_tool,
};

actions!(
    oxidekit,
    [
        TogglePalette,
        CloseActiveTab,
        EscapeAction,
        PaletteNext,
        PalettePrev,
        PaletteConfirm,
        ToggleThemeAction,
    ]
);

pub fn bind_shortcuts(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-k", TogglePalette, None),
        KeyBinding::new("cmd-k", TogglePalette, None),
        KeyBinding::new("ctrl-w", CloseActiveTab, None),
        KeyBinding::new("ctrl-shift-t", ToggleThemeAction, None),
        KeyBinding::new("escape", EscapeAction, Some("OxideKitRoot")),
        KeyBinding::new("down", PaletteNext, Some("OxideKitPalette")),
        KeyBinding::new("up", PalettePrev, Some("OxideKitPalette")),
        KeyBinding::new("enter", PaletteConfirm, Some("OxideKitPalette")),
    ]);
}

pub struct OxideKitApp {
    pub focus_handle: FocusHandle,
    pub store: WorkspaceStore,
    pub prefs: AppPreferences,
    pub favorites: Vec<ToolId>,
    pub recent_tools: Vec<ToolId>,
    pub open_tabs: Vec<ToolId>,
    pub active_tool: ToolId,
    pub show_home: bool,
    pub home_category_filter: Option<ToolCategory>,
    pub collapsed_categories: HashSet<ToolCategory>,
    pub sidebar_search: Entity<InputState>,

    pub palette_open: bool,
    pub palette_query: Entity<InputState>,
    pub palette_selected: usize,

    pub status_message: String,
    pub last_elapsed_us: Option<u128>,
    pub last_size_bytes: Option<u64>,
    pub active_cancel: Option<CancellationToken>,

    // 1. JSON tool
    pub json_mode: JsonSubMode,
    pub json_input: Entity<EditorState>,
    pub json_output: Entity<EditorState>,
    pub json_path_expr: Entity<InputState>,
    pub json_schema_input: Entity<EditorState>,
    pub json_expanded: HashSet<String>,

    // 2. Base64
    pub b64_variant: oxidekit_encoding::Base64Variant,
    pub b64_input: Entity<EditorState>,
    pub b64_output: Entity<EditorState>,

    // 3. JWT
    pub jwt_input: Entity<EditorState>,
    pub jwt_secret: Entity<InputState>,
    pub jwt_verify_attempted: bool,

    // 4. Regex
    pub regex_pattern: Entity<InputState>,
    pub regex_replace: Entity<InputState>,
    pub regex_input: Entity<EditorState>,
    pub regex_flags: RegexFlags,

    // 5. Diff
    pub diff_mode: DiffMode,
    pub diff_left: Entity<EditorState>,
    pub diff_right: Entity<EditorState>,

    // 6. UUID / Password
    pub uuid_version: UuidVersion,
    pub uuid_upper: bool,
    pub uuid_hyphens: bool,
    pub uuid_urn: bool,
    pub uuid_results: Vec<String>,
    pub generated_password: String,

    // 7. Hash
    pub hash_input: Entity<EditorState>,
    pub hmac_key: Entity<InputState>,
    pub hash_expected: Entity<InputState>,

    // 8. Timestamp / Cron
    pub ts_input: Entity<InputState>,
    pub ts_timezone: Entity<InputState>,
    pub cron_input: Entity<InputState>,

    // 9. Converter
    pub convert_from: ConvertFormat,
    pub convert_to: ConvertFormat,
    pub convert_input: Entity<EditorState>,
    pub convert_output: Entity<EditorState>,
    pub convert_warnings: Vec<String>,

    // 10. URL
    pub url_input: Entity<EditorState>,
    pub url_output: Entity<EditorState>,

    // Extended: Encoding / Text / Numbers / Network
    pub enc_input: Entity<EditorState>,
    pub enc_output: Entity<EditorState>,
    pub text_input: Entity<EditorState>,
    pub text_output: Entity<EditorState>,
    pub number_input: Entity<InputState>,
    pub number_radix: u32,
    pub net_input: Entity<EditorState>,
    pub net_output: Entity<EditorState>,

    // Flagship: Data Explorer
    pub data: DataExplorerState,
    pub data_search: Entity<InputState>,

    // Flagship: JSON Graph
    pub graph: GraphViewState,
    pub graph_search: Entity<InputState>,

    // Flagship: Pipelines
    pub pipeline_steps: Vec<PipelineStepSpec>,
    pub pipeline_param: Entity<InputState>,
    pub pipeline_input: Entity<EditorState>,
    pub pipeline_output: Entity<EditorState>,
    pub pipeline_traces: Vec<StepTrace>,
}

impl Focusable for OxideKitApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl OxideKitApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = WorkspaceStore::open_default()
            .unwrap_or_else(|_| WorkspaceStore::open_in_memory().expect("in-memory sqlite"));
        let mut prefs = store.load_preferences();
        // Keep the DevToys 2.0 spacious Fluent layout unless user explicitly opens Inspector.
        prefs.show_inspector = false;
        oxidekit_theme::apply_theme(prefs.dark_mode, Some(window), cx);

        let favorites = store.list_favorites();
        let recent_tools = if prefs.disable_history {
            Vec::new()
        } else {
            store.list_recent_tools(5)
        };

        let sample_json = include_str!("../../../fixtures/sample.json");
        let sample_yaml = include_str!("../../../fixtures/sample.yaml");
        let sample_schema = r#"{
  "type": "object",
  "required": ["project", "offline"],
  "properties": {
    "project": { "type": "string" },
    "offline": { "type": "boolean" }
  }
}"#;
        let sample_jwt = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiJveGlkZWtpdCIsInJvbGUiOiJkZXZlbG9wZXIiLCJpYXQiOjE3MzUxOTUyMDAsImV4cCI6MTg5MzQ1NjAwMH0.signature-placeholder";

        let mut graph = GraphViewState::default();
        if let Ok(model) = oxidekit_graph::JsonGraphModel::from_json_str(
            sample_json,
            &graph.collapsed_paths,
            prefs.limits.max_graph_nodes,
            &prefs.limits,
        ) {
            graph.model = Some(model);
        }

        let mut app = Self {
            focus_handle: cx.focus_handle(),
            store,
            prefs,
            favorites,
            recent_tools,
            open_tabs: vec![
                ToolId::JsonFormatter,
                ToolId::DataExplorer,
                ToolId::JsonGraph,
            ],
            active_tool: ToolId::JsonFormatter,
            show_home: true,
            home_category_filter: None,
            collapsed_categories: HashSet::new(),
            sidebar_search: new_single_line_input(window, cx, "Type to search for tools...", ""),

            palette_open: false,
            palette_query: new_single_line_input(
                window,
                cx,
                "Search utilities, tabs, actions...",
                "",
            ),
            palette_selected: 0,

            status_message: "Ready (offline mode)".into(),
            last_elapsed_us: None,
            last_size_bytes: None,
            active_cancel: None,

            json_mode: JsonSubMode::Format,
            json_input: new_code_editor(
                window,
                cx,
                "json",
                "Paste JSON here...",
                sample_json,
                false,
            ),
            json_output: new_code_editor(
                window,
                cx,
                "json",
                "Formatted output...",
                sample_json,
                false,
            ),
            json_path_expr: new_single_line_input(
                window,
                cx,
                "$.features[*].name",
                "$.features[*].name",
            ),
            json_schema_input: new_code_editor(
                window,
                cx,
                "json",
                "Paste JSON Schema...",
                sample_schema,
                false,
            ),
            json_expanded: HashSet::from(["$".into(), "$.engine".into(), "$.features".into()]),

            b64_variant: oxidekit_encoding::Base64Variant::Standard,
            b64_input: new_code_editor(
                window,
                cx,
                "text",
                "Text or Base64...",
                "OxideKit: native Rust + GPUI developer toolbox.",
                true,
            ),
            b64_output: new_code_editor(window, cx, "text", "Output...", "", true),

            jwt_input: new_code_editor(
                window,
                cx,
                "text",
                "Paste JWT here (never saved)...",
                sample_jwt,
                true,
            ),
            jwt_secret: new_single_line_input(window, cx, "HMAC secret or PEM public key...", ""),
            jwt_verify_attempted: false,

            regex_pattern: new_single_line_input(
                window,
                cx,
                "e.g. (?P<level>info|warn|error)",
                r"(?P<year>\d{4})-(?P<month>\d{2})-(?P<day>\d{2})",
            ),
            regex_replace: new_single_line_input(
                window,
                cx,
                "Optional replacement...",
                "${day}/${month}/${year}",
            ),
            regex_input: new_code_editor(
                window,
                cx,
                "text",
                "Test text...",
                "2026-12-26 release\n2025-07-04 milestone\n2027-01-15 target",
                true,
            ),
            regex_flags: RegexFlags::default_interactive(),

            diff_mode: DiffMode::Unified,
            diff_left: new_code_editor(
                window,
                cx,
                "json",
                "Before text/JSON...",
                "{\"b\": 2, \"a\": 1, \"mode\": \"old\"}",
                false,
            ),
            diff_right: new_code_editor(
                window,
                cx,
                "json",
                "After text/JSON...",
                "{\"a\": 1, \"b\": 2, \"mode\": \"fast\", \"offline\": true}",
                false,
            ),

            uuid_version: UuidVersion::V4,
            uuid_upper: false,
            uuid_hyphens: true,
            uuid_urn: false,
            uuid_results: generate_uuids(UuidOptions::default()),
            generated_password: generate_password(Default::default()).unwrap_or_default(),

            hash_input: new_code_editor(
                window,
                cx,
                "text",
                "Input text to hash...",
                "OxideKit offline checksum check",
                true,
            ),
            hmac_key: new_single_line_input(window, cx, "Optional HMAC secret key...", ""),
            hash_expected: new_single_line_input(window, cx, "Paste expected hex digest...", ""),

            ts_input: new_single_line_input(window, cx, "Unix s/ms/ns, ISO 8601, or 'now'", "now"),
            ts_timezone: new_single_line_input(
                window,
                cx,
                "IANA timezone (e.g. Asia/Kolkata)",
                "UTC",
            ),
            cron_input: new_single_line_input(window, cx, "*/15 * * * *", "*/15 * * * *"),

            convert_from: ConvertFormat::Yaml,
            convert_to: ConvertFormat::Json,
            convert_input: new_code_editor(
                window,
                cx,
                "yaml",
                "Source document...",
                sample_yaml,
                false,
            ),
            convert_output: new_code_editor(window, cx, "json", "Converted output...", "", false),
            convert_warnings: Vec::new(),

            url_input: new_code_editor(
                window,
                cx,
                "text",
                "URL or query text...",
                "https://example.org/search?q=oxide+kit&lang=rust&offline=true",
                true,
            ),
            url_output: new_code_editor(window, cx, "text", "Result...", "", true),

            enc_input: new_code_editor(
                window,
                cx,
                "text",
                "Input text...",
                "Hello <OxideKit> 🦀",
                true,
            ),
            enc_output: new_code_editor(window, cx, "text", "Output...", "", true),
            text_input: new_code_editor(
                window,
                cx,
                "text",
                "Input text...",
                "oxide kit fast\noxide_kit_fast\nalpha\nbeta\nalpha",
                true,
            ),
            text_output: new_code_editor(window, cx, "text", "Output...", "", true),
            number_input: new_single_line_input(
                window,
                cx,
                "Integer or float...",
                "9007199254740993",
            ),
            number_radix: 10,
            net_input: new_code_editor(
                window,
                cx,
                "text",
                "URL, cURL, OpenAPI JSON/YAML, or extension...",
                "curl -H \"Accept: application/json\" https://api.example.org/v1/status",
                true,
            ),
            net_output: new_code_editor(window, cx, "json", "Output...", "", false),

            data: DataExplorerState::default(),
            data_search: new_single_line_input(window, cx, "Search lines in dataset...", "error"),

            graph,
            graph_search: new_single_line_input(window, cx, "Search node key or value...", ""),

            pipeline_steps: vec![
                PipelineStepSpec::new(StepKind::Base64Decode),
                PipelineStepSpec::new(StepKind::JsonPathQuery).with_param("query", "$.items[*]"),
                PipelineStepSpec::new(StepKind::JsonToCsv),
            ],
            pipeline_param: new_single_line_input(window, cx, "$.items[*]", "$.items[*]"),
            pipeline_input: new_code_editor(
                window,
                cx,
                "text",
                "Pipeline input...",
                oxidekit_encoding::base64_encode(
                    br#"{"items":[{"id":1,"name":"Ada"},{"id":2,"name":"Grace"}]}"#,
                    oxidekit_encoding::Base64Variant::Standard,
                ),
                true,
            ),
            pipeline_output: new_code_editor(window, cx, "text", "Pipeline output...", "", false),
            pipeline_traces: Vec::new(),
        };

        // Pre-populate sample.jsonl inside Data Explorer on startup so flagship view is immediately rich.
        let sample_path = std::path::PathBuf::from("fixtures/sample.jsonl");
        if sample_path.is_file() {
            app.load_data_file(sample_path, window, cx);
            app.active_tool = ToolId::JsonFormatter;
            app.show_home = true;
        }
        app
    }

    pub fn open_tool(&mut self, tool: ToolId, cx: &mut Context<Self>) {
        self.show_home = false;
        if !self.open_tabs.contains(&tool) {
            self.open_tabs.push(tool);
        }
        self.active_tool = tool;
        let _ = self.store.record_tool_used(tool, &self.prefs);
        if !self.prefs.disable_history {
            self.recent_tools = self.store.list_recent_tools(5);
        }
        cx.notify();
    }

    pub fn close_tab(&mut self, tool: ToolId, cx: &mut Context<Self>) {
        if self.open_tabs.len() <= 1 {
            return;
        }
        if let Some(pos) = self.open_tabs.iter().position(|t| *t == tool) {
            self.open_tabs.remove(pos);
            if self.active_tool == tool {
                self.active_tool = self.open_tabs[pos.min(self.open_tabs.len() - 1)];
            }
        }
        cx.notify();
    }

    pub fn execute_palette_command(
        &mut self,
        cmd: PaletteCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.palette_open = false;
        self.palette_selected = 0;
        oxidekit_editor::set_input_text(&self.palette_query, "", window, cx);
        match cmd {
            PaletteCommand::OpenTool(t) | PaletteCommand::NewTab(t) => self.open_tool(t, cx),
            PaletteCommand::ToggleTheme => {
                self.prefs.dark_mode = !self.prefs.dark_mode;
                oxidekit_theme::apply_theme(self.prefs.dark_mode, Some(window), cx);
                let _ = self.store.save_preferences(&self.prefs);
            }
            PaletteCommand::ToggleInspector => {
                self.prefs.show_inspector = !self.prefs.show_inspector;
                let _ = self.store.save_preferences(&self.prefs);
            }
            PaletteCommand::OpenDataFile => self.open_data_file_dialog(window, cx),
            PaletteCommand::ClearHistory => {
                let _ = self.store.clear_history();
                self.recent_tools.clear();
                self.status_message = "Cleared local history".into();
            }
        }
        cx.notify();
    }

    fn render_sidebar(&self, palette: OxidePalette, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.sidebar_search.read(cx).value().to_string();
        let q_lower = query.trim().to_lowercase();

        let brand = div()
            .px(px(14.0))
            .pt(px(14.0))
            .pb(px(10.0))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .child(svg().path("oxidekit-logo.svg").size(px(22.0)))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.text_primary)
                            .child("OxideKit"),
                    ),
            )
            .child(badge("NATIVE", palette.accent, palette.accent_soft));

        let search_box = div().px(px(10.0)).pb(px(10.0)).child(
            div()
                .px(px(8.0))
                .py(px(2.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(palette.border_strong)
                .bg(palette.bg_input)
                .child(
                    Input::new(&self.sidebar_search)
                        .appearance(false)
                        .bordered(false),
                ),
        );

        let all_tools_btn = div().px(px(8.0)).pb(px(6.0)).child(
            div()
                .id("sb-all-tools")
                .cursor_pointer()
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(6.0))
                .bg(if self.show_home {
                    palette.bg_selected
                } else {
                    palette.bg_sidebar
                })
                .hover(|s| s.bg(palette.bg_hover))
                .flex()
                .items_center()
                .gap(px(10.0))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.show_home = true;
                    cx.notify();
                }))
                .child(
                    div()
                        .w(px(3.0))
                        .h(px(16.0))
                        .rounded(px(99.0))
                        .bg(if self.show_home {
                            palette.accent
                        } else {
                            gpui_kit::rgba(0x00000000).into()
                        }),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(if self.show_home {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if self.show_home {
                            palette.text_primary
                        } else {
                            palette.text_secondary
                        })
                        .child("All tools"),
                ),
        );

        let mut list = div()
            .id("sidebar-scroll")
            .flex_1()
            .overflow_y_scroll()
            .py(px(4.0))
            .flex()
            .flex_col()
            .gap(px(8.0));

        if q_lower.is_empty() && !self.favorites.is_empty() {
            list = list.child(self.render_sidebar_group(
                "Favorites",
                None,
                &self.favorites,
                palette,
                cx,
            ));
        }
        if q_lower.is_empty() && !self.recent_tools.is_empty() && !self.prefs.disable_history {
            list = list.child(self.render_sidebar_group(
                "Recent",
                None,
                &self.recent_tools,
                palette,
                cx,
            ));
        }

        for cat in ToolCategory::ALL {
            if *cat == ToolCategory::System {
                continue;
            }
            let ids: Vec<ToolId> = all_tools()
                .iter()
                .filter(|t| t.category == *cat)
                .filter(|t| {
                    q_lower.is_empty()
                        || t.name.to_lowercase().contains(&q_lower)
                        || t.short_name.to_lowercase().contains(&q_lower)
                        || t.keywords.iter().any(|k| k.contains(&q_lower))
                })
                .map(|t| t.id)
                .collect();
            if !ids.is_empty() {
                list = list.child(self.render_sidebar_group(
                    cat.label(),
                    Some(*cat),
                    &ids,
                    palette,
                    cx,
                ));
            }
        }

        let settings_active = !self.show_home && self.active_tool == ToolId::Settings;
        let footer =
            div()
                .border_t_1()
                .border_color(palette.border)
                .p(px(8.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .id("sb-settings")
                        .cursor_pointer()
                        .flex_1()
                        .px(px(10.0))
                        .py(px(7.0))
                        .rounded(px(6.0))
                        .bg(if settings_active {
                            palette.bg_selected
                        } else {
                            palette.bg_sidebar
                        })
                        .hover(|s| s.bg(palette.bg_hover))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_tool(ToolId::Settings, cx);
                        }))
                        .child(div().w(px(3.0)).h(px(16.0)).rounded(px(99.0)).bg(
                            if settings_active {
                                palette.accent
                            } else {
                                gpui_kit::rgba(0x00000000).into()
                            },
                        ))
                        .child(icon_tile(ToolId::Settings, 20.0, palette))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(if settings_active {
                                    palette.text_primary
                                } else {
                                    palette.text_secondary
                                })
                                .child("Settings"),
                        ),
                )
                .child(subtle_btn(
                    "sb-theme-quick",
                    if self.prefs.dark_mode {
                        "Light"
                    } else {
                        "Dark"
                    },
                    cx.listener(|this, _, window, cx| {
                        this.prefs.dark_mode = !this.prefs.dark_mode;
                        oxidekit_theme::apply_theme(this.prefs.dark_mode, Some(window), cx);
                        let _ = this.store.save_preferences(&this.prefs);
                        cx.notify();
                    }),
                ));

        div()
            .w(px(256.0))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(palette.bg_sidebar)
            .border_r_1()
            .border_color(palette.border)
            .child(brand)
            .child(search_box)
            .child(all_tools_btn)
            .child(list)
            .child(footer)
    }

    fn render_sidebar_group(
        &self,
        title: &'static str,
        category: Option<ToolCategory>,
        ids: &[ToolId],
        palette: OxidePalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let collapsed = category.is_some_and(|c| self.collapsed_categories.contains(&c));
        let hdr_key = category
            .map(|c| c as usize)
            .unwrap_or_else(|| if title == "Favorites" { 100 } else { 101 });
        let mut group = div().flex().flex_col().gap(px(2.0)).px(px(8.0)).child(
            div()
                .id(("sg-hdr", hdr_key))
                .cursor_pointer()
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(4.0))
                .hover(|s| s.bg(palette.bg_hover))
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text_muted)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(c) = category
                        && !this.collapsed_categories.remove(&c)
                    {
                        this.collapsed_categories.insert(c);
                    }
                    cx.notify();
                }))
                .child(title)
                .when(category.is_some(), |el| {
                    el.child(if collapsed { "+" } else { "-" })
                }),
        );
        if collapsed {
            return group;
        }
        for (idx, &id) in ids.iter().enumerate() {
            let meta = find_tool(id);
            let active = !self.show_home && self.active_tool == id;
            group = group.child(
                div()
                    .id((title, idx))
                    .cursor_pointer()
                    .px(px(8.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(if active {
                        palette.bg_selected
                    } else {
                        palette.bg_sidebar
                    })
                    .hover(|s| s.bg(palette.bg_hover))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_tool(id, cx)))
                    .child(
                        div()
                            .w(px(3.0))
                            .h(px(16.0))
                            .rounded(px(99.0))
                            .bg(if active {
                                palette.accent
                            } else {
                                gpui_kit::rgba(0x00000000).into()
                            }),
                    )
                    .child(icon_tile(id, 20.0, palette))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if active {
                                palette.text_primary
                            } else {
                                palette.text_secondary
                            })
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(meta.short_name),
                    ),
            );
        }
        group
    }

    fn render_toolbar(&self, palette: OxidePalette, cx: &mut Context<Self>) -> impl IntoElement {
        let is_fav = self.favorites.contains(&self.active_tool);
        let tabs = div()
            .id("tab-strip")
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .flex()
            .items_center()
            .gap(px(2.0))
            .children(self.open_tabs.iter().enumerate().map(|(i, &id)| {
                let meta = find_tool(id);
                let active = id == self.active_tool;
                div()
                    .id(("tab", i))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(4.0))
                    .bg(if active {
                        palette.bg_canvas
                    } else {
                        palette.bg_toolbar
                    })
                    .border_1()
                    .border_color(if active {
                        palette.border_strong
                    } else {
                        palette.bg_toolbar
                    })
                    .text_size(px(11.5))
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if active {
                        palette.text_primary
                    } else {
                        palette.text_secondary
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.open_tool(id, cx)))
                    .child(meta.short_name)
                    .when(self.open_tabs.len() > 1, |el| {
                        el.child(
                            div()
                                .id(("tab-close", i))
                                .px(px(3.0))
                                .rounded(px(3.0))
                                .text_size(px(10.5))
                                .text_color(palette.text_muted)
                                .hover(|s| s.bg(palette.bg_hover).text_color(palette.text_primary))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.close_tab(id, cx);
                                }))
                                .child("x"),
                        )
                    })
            }));

        div()
            .h(px(40.0))
            .flex_shrink_0()
            .px(px(10.0))
            .bg(palette.bg_toolbar)
            .border_b_1()
            .border_color(palette.border)
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(tabs)
            .child(subtle_btn(
                "tb-palette",
                "Command Palette  Ctrl+K",
                cx.listener(|this, _, _, cx| {
                    this.palette_open = true;
                    this.palette_selected = 0;
                    cx.notify();
                }),
            ))
            .child(subtle_btn(
                "tb-fav",
                if is_fav { "Unstar" } else { "Star" },
                cx.listener(|this, _, _, cx| {
                    let _ = this.store.toggle_favorite(this.active_tool);
                    this.favorites = this.store.list_favorites();
                    cx.notify();
                }),
            ))
            .child(subtle_btn(
                "tb-theme",
                if self.prefs.dark_mode {
                    "Light"
                } else {
                    "Dark"
                },
                cx.listener(|this, _, window, cx| {
                    this.prefs.dark_mode = !this.prefs.dark_mode;
                    oxidekit_theme::apply_theme(this.prefs.dark_mode, Some(window), cx);
                    let _ = this.store.save_preferences(&this.prefs);
                    cx.notify();
                }),
            ))
            .child(subtle_btn(
                "tb-inspector",
                if self.prefs.show_inspector {
                    "Hide Panel"
                } else {
                    "Inspector"
                },
                cx.listener(|this, _, _, cx| {
                    this.prefs.show_inspector = !this.prefs.show_inspector;
                    let _ = this.store.save_preferences(&this.prefs);
                    cx.notify();
                }),
            ))
    }

    fn render_inspector(&self, palette: OxidePalette, _cx: &Context<Self>) -> impl IntoElement {
        let meta = find_tool(self.active_tool);
        let mono: gpui_kit::SharedString = oxidekit_theme::MONO_FONT.into();
        div()
            .w(px(252.0))
            .flex_shrink_0()
            .h_full()
            .p(px(12.0))
            .bg(palette.bg_sidebar)
            .border_l_1()
            .border_color(palette.border)
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                card(palette)
                    .child(section_title("ACTIVE TOOL", palette))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.text_primary)
                            .child(meta.name),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(palette.text_secondary)
                            .child(meta.description),
                    )
                    .child(kv_row(
                        "Category",
                        meta.category.label(),
                        palette,
                        mono.clone(),
                    ))
                    .child(kv_row(
                        "MVP",
                        if meta.mvp { "Yes" } else { "Extended" },
                        palette,
                        mono.clone(),
                    )),
            )
            .child(
                card(palette)
                    .child(section_title("PRIVACY & SAFETY", palette))
                    .child(if meta.sensitive_by_default {
                        banner(
                            "Sensitive input tool: payloads and keys are never stored in history.",
                            palette.warning,
                            palette,
                        )
                    } else {
                        banner(
                            "All processing runs locally and offline. Zero telemetry.",
                            palette.success,
                            palette,
                        )
                    }),
            )
            .child(
                card(palette)
                    .child(section_title("SHORTCUTS", palette))
                    .child(kv_row(
                        "Command Palette",
                        "Ctrl+K / Cmd+K",
                        palette,
                        mono.clone(),
                    ))
                    .child(kv_row("Close Tab", "Ctrl+W", palette, mono.clone()))
                    .child(kv_row(
                        "Toggle Theme",
                        "Ctrl+Shift+T",
                        palette,
                        mono.clone(),
                    ))
                    .child(kv_row("Close Overlay", "Esc", palette, mono)),
            )
    }

    fn render_status_bar(&self, palette: OxidePalette, cx: &mut Context<Self>) -> impl IntoElement {
        let mono: gpui_kit::SharedString = oxidekit_theme::MONO_FONT.into();
        let has_cancel = self.active_cancel.is_some();
        div()
            .h(px(26.0))
            .flex_shrink_0()
            .px(px(12.0))
            .bg(palette.bg_toolbar)
            .border_t_1()
            .border_color(palette.border)
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(11.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .min_w_0()
                    .child(div().size(px(6.0)).rounded(px(99.0)).bg(if has_cancel {
                        palette.warning
                    } else {
                        palette.success
                    }))
                    .child(
                        div()
                            .text_color(palette.text_secondary)
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(self.status_message.clone()),
                    )
                    .when(has_cancel, |el| {
                        el.child(subtle_btn(
                            "status-cancel",
                            "Cancel",
                            cx.listener(|this, _, _, cx| {
                                if let Some(tok) = this.active_cancel.take() {
                                    tok.cancel();
                                    this.status_message = "Cancellation requested".into();
                                }
                                cx.notify();
                            }),
                        ))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .font_family(mono)
                    .text_color(palette.text_muted)
                    .when_some(self.last_elapsed_us, |el, us| {
                        el.child(format_duration_us(us))
                    })
                    .when_some(self.last_size_bytes, |el, sz| {
                        el.child(format_bytes_iec(sz))
                    })
                    .child("UTF-8")
                    .child("Offline")
                    .child("OxideKit 0.1.0"),
            )
    }

    fn render_workspace(
        &mut self,
        palette: OxidePalette,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        if self.show_home {
            return render_all_tools_home(self, palette, cx).into_any_element();
        }
        match self.active_tool {
            ToolId::JsonFormatter => render_json_tool(self, palette, cx).into_any_element(),
            ToolId::Base64 => render_base64_tool(self, palette, cx).into_any_element(),
            ToolId::JwtInspector => render_jwt_tool(self, palette, cx).into_any_element(),
            ToolId::RegexPlayground => render_regex_tool(self, palette, cx).into_any_element(),
            ToolId::TextDiff => render_diff_tool(self, palette, cx).into_any_element(),
            ToolId::UuidGenerator => render_uuid_tool(self, palette, cx).into_any_element(),
            ToolId::HashGenerator => render_hash_tool(self, palette, cx).into_any_element(),
            ToolId::TimestampConverter => {
                render_timestamp_tool(self, palette, cx).into_any_element()
            }
            ToolId::FormatConverter => {
                render_format_converter(self, palette, cx).into_any_element()
            }
            ToolId::UrlEncoder => render_url_tool(self, palette, cx).into_any_element(),
            ToolId::EncodingSuite => render_encoding_suite(self, palette, cx).into_any_element(),
            ToolId::TextTools => render_text_tools(self, palette, cx).into_any_element(),
            ToolId::NumberTools => render_number_tools(self, palette, cx).into_any_element(),
            ToolId::NetworkTools => render_network_tools(self, palette, cx).into_any_element(),
            ToolId::DataExplorer => render_data_explorer(self, palette, cx).into_any_element(),
            ToolId::JsonGraph => render_graph_view(self, palette, cx).into_any_element(),
            ToolId::Pipelines => render_pipelines(self, palette, cx).into_any_element(),
            ToolId::Settings => render_settings(self, palette, cx).into_any_element(),
        }
    }
}

impl Render for OxideKitApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = OxidePalette::for_mode(self.prefs.dark_mode);
        let workspace = self.render_workspace(palette, cx);
        let key_ctx = if self.palette_open {
            "OxideKitPalette"
        } else {
            "OxideKitRoot"
        };

        div()
            .id("oxidekit-root")
            .key_context(key_ctx)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &TogglePalette, _, cx| {
                this.palette_open = !this.palette_open;
                this.palette_selected = 0;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &CloseActiveTab, _, cx| {
                this.close_tab(this.active_tool, cx);
            }))
            .on_action(cx.listener(|this, _: &EscapeAction, _, cx| {
                if this.palette_open {
                    this.palette_open = false;
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &PaletteNext, _, cx| {
                let q = this.palette_query.read(cx).value().to_string();
                let count = filtered_palette_entries(&q, &this.open_tabs).len().min(14);
                if count > 0 {
                    this.palette_selected = (this.palette_selected + 1) % count;
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &PalettePrev, _, cx| {
                let q = this.palette_query.read(cx).value().to_string();
                let count = filtered_palette_entries(&q, &this.open_tabs).len().min(14);
                if count > 0 {
                    this.palette_selected =
                        this.palette_selected.checked_sub(1).unwrap_or(count - 1);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &PaletteConfirm, window, cx| {
                let q = this.palette_query.read(cx).value().to_string();
                let entries = filtered_palette_entries(&q, &this.open_tabs);
                if let Some(entry) = entries.get(this.palette_selected) {
                    this.execute_palette_command(entry.command.clone(), window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleThemeAction, window, cx| {
                this.prefs.dark_mode = !this.prefs.dark_mode;
                oxidekit_theme::apply_theme(this.prefs.dark_mode, Some(window), cx);
                let _ = this.store.save_preferences(&this.prefs);
                cx.notify();
            }))
            .relative()
            .size_full()
            .flex()
            .bg(palette.bg_canvas)
            .text_color(palette.text_primary)
            .font_family(if cfg!(target_os = "windows") {
                "Segoe UI"
            } else {
                "sans-serif"
            })
            .child(self.render_sidebar(palette, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(self.render_toolbar(palette, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .p(px(14.0))
                                    .overflow_hidden()
                                    .child(workspace),
                            )
                            .when(self.prefs.show_inspector, |el| {
                                el.child(self.render_inspector(palette, cx))
                            }),
                    )
                    .child(self.render_status_bar(palette, cx)),
            )
            .when(self.palette_open, |el| {
                el.child(render_command_palette(self, palette, window, cx))
            })
    }
}
