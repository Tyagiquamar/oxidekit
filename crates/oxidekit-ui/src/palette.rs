use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, component::input::Input, div, px,
};
use oxidekit_core::{ToolId, all_tools, rank_items};
use oxidekit_theme::OxidePalette;

use crate::OxideKitApp;

#[derive(Clone, Debug)]
pub enum PaletteCommand {
    OpenTool(ToolId),
    ToggleTheme,
    ToggleInspector,
    OpenDataFile,
    NewTab(ToolId),
    ClearHistory,
}

#[derive(Clone, Debug)]
pub struct PaletteEntry {
    pub title: String,
    pub subtitle: String,
    pub badge: &'static str,
    pub command: PaletteCommand,
    pub search_keywords: String,
}

pub fn build_palette_entries(open_tabs: &[ToolId]) -> Vec<PaletteEntry> {
    let mut entries = Vec::new();
    for tool in all_tools() {
        entries.push(PaletteEntry {
            title: tool.name.to_string(),
            subtitle: tool.description.to_string(),
            badge: if open_tabs.contains(&tool.id) {
                "Open"
            } else if tool.mvp {
                "MVP"
            } else {
                "Tool"
            },
            command: PaletteCommand::OpenTool(tool.id),
            search_keywords: format!(
                "{} {} {}",
                tool.category.label(),
                tool.short_name,
                tool.keywords.join(" ")
            ),
        });
    }
    entries.push(PaletteEntry {
        title: "Toggle Dark / Light Theme".into(),
        subtitle: "Switch between warm graphite dark and paper-stone light theme".into(),
        badge: "Action",
        command: PaletteCommand::ToggleTheme,
        search_keywords: "theme dark light appearance color".into(),
    });
    entries.push(PaletteEntry {
        title: "Toggle Inspector Panel".into(),
        subtitle: "Show or hide the right metadata and validation panel".into(),
        badge: "View",
        command: PaletteCommand::ToggleInspector,
        search_keywords: "inspector panel sidebar layout".into(),
    });
    entries.push(PaletteEntry {
        title: "Open Local File in Data Explorer...".into(),
        subtitle: "Open JSONL, NDJSON, CSV, TSV, log, or Apache Parquet dataset".into(),
        badge: "File",
        command: PaletteCommand::OpenDataFile,
        search_keywords: "open file dataset parquet jsonl csv mmap".into(),
    });
    entries.push(PaletteEntry {
        title: "Clear Local Recent History".into(),
        subtitle: "Purge recent tool and recent file metadata from SQLite store".into(),
        badge: "Privacy",
        command: PaletteCommand::ClearHistory,
        search_keywords: "clear purge history privacy reset".into(),
    });
    entries
}

pub fn filtered_palette_entries(query: &str, open_tabs: &[ToolId]) -> Vec<PaletteEntry> {
    let entries = build_palette_entries(open_tabs);
    if query.trim().is_empty() {
        return entries;
    }
    rank_items(query, &entries, |e| {
        vec![
            e.title.as_str(),
            e.search_keywords.as_str(),
            e.subtitle.as_str(),
        ]
    })
    .into_iter()
    .map(|(e, _)| e.clone())
    .collect()
}

pub fn render_command_palette(
    app: &OxideKitApp,
    palette: OxidePalette,
    _window: &mut Window,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let query = app.palette_query.read(cx).value().to_string();
    let entries = filtered_palette_entries(&query, &app.open_tabs);
    let selected = app.palette_selected.min(entries.len().saturating_sub(1));

    let list_rows = if entries.is_empty() {
        vec![
            div()
                .px(px(14.0))
                .py(px(18.0))
                .text_size(px(12.5))
                .text_color(palette.text_muted)
                .child("No matching utilities or commands.")
                .into_any_element(),
        ]
    } else {
        entries
            .into_iter()
            .take(14)
            .enumerate()
            .map(|(idx, entry)| {
                let is_sel = idx == selected;
                let cmd = entry.command.clone();
                div()
                    .id(("pal-row", idx))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .px(px(12.0))
                    .py(px(8.0))
                    .bg(if is_sel {
                        palette.bg_selected
                    } else {
                        palette.bg_panel
                    })
                    .border_l_2()
                    .border_color(if is_sel {
                        palette.accent
                    } else {
                        palette.bg_panel
                    })
                    .hover(|s| s.bg(palette.bg_hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.execute_palette_command(cmd.clone(), window, cx);
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(palette.text_primary)
                                    .child(entry.title),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(palette.text_muted)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(entry.subtitle),
                            ),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(palette.bg_elevated)
                            .text_size(px(10.0))
                            .text_color(if is_sel {
                                palette.accent
                            } else {
                                palette.text_muted
                            })
                            .child(entry.badge),
                    )
                    .into_any_element()
            })
            .collect()
    };

    div()
        .id("palette-backdrop")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(gpui_kit::rgba(0x00000088))
        .flex()
        .justify_center()
        .pt(px(72.0))
        .on_click(cx.listener(|this, _, _, cx| {
            this.palette_open = false;
            cx.notify();
        }))
        .child(
            div()
                .id("palette-dialog")
                .w(px(580.0))
                .max_h(px(460.0))
                .flex()
                .flex_col()
                .rounded(px(8.0))
                .border_1()
                .border_color(palette.border_strong)
                .bg(palette.bg_panel)
                .shadow_lg()
                .overflow_hidden()
                .on_click(|_, _, _| {})
                .child(
                    div()
                        .px(px(12.0))
                        .py(px(10.0))
                        .border_b_1()
                        .border_color(palette.border)
                        .bg(palette.bg_toolbar)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div().flex_1().child(
                                Input::new(&app.palette_query)
                                    .appearance(false)
                                    .bordered(false),
                            ),
                        )
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(3.0))
                                .border_1()
                                .border_color(palette.border)
                                .text_size(px(10.0))
                                .text_color(palette.text_muted)
                                .child("ESC"),
                        ),
                )
                .child(
                    div()
                        .id("palette-list")
                        .flex_1()
                        .overflow_y_scroll()
                        .children(list_rows),
                )
                .child(
                    div()
                        .px(px(12.0))
                        .py(px(6.0))
                        .border_t_1()
                        .border_color(palette.border)
                        .bg(palette.bg_toolbar)
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(10.5))
                        .text_color(palette.text_muted)
                        .child("Arrows to navigate  |  Enter to run  |  Esc to close")
                        .child("OxideKit Command Palette"),
                ),
        )
}
