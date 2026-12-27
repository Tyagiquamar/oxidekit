use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder as _, px,
};
use oxidekit_core::{ToolCategory, ToolId, all_tools, rank_items};
use oxidekit_theme::OxidePalette;

use crate::{
    OxideKitApp,
    helpers::{badge, icon_tile, primary_btn, subtle_btn, tab_chip, tool_header},
};

/// DevToys 2.0-style "All tools" home dashboard with Fluent card grid and category pills.
pub fn render_all_tools_home(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let query = app.sidebar_search.read(cx).value().to_string();
    let base_tools: Vec<_> = all_tools()
        .iter()
        .filter(|t| t.id != ToolId::Settings)
        .filter(|t| match app.home_category_filter {
            Some(cat) => t.category == cat,
            None => true,
        })
        .collect();

    let tools = if query.trim().is_empty() {
        base_tools
    } else {
        rank_items(&query, &base_tools, |t| {
            let mut fields = vec![t.name, t.short_name, t.description, t.category.label()];
            fields.extend_from_slice(t.keywords);
            fields
        })
        .into_iter()
        .map(|(t, _)| *t)
        .collect()
    };

    let mut filter_bar = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .flex_wrap()
        .child(tab_chip(
            "home-cat-all",
            "All",
            app.home_category_filter.is_none(),
            palette,
            cx.listener(|this, _, _, cx| {
                this.home_category_filter = None;
                cx.notify();
            }),
        ));
    for (idx, &cat) in ToolCategory::ALL.iter().enumerate() {
        if cat == ToolCategory::System {
            continue;
        }
        filter_bar = filter_bar.child(tab_chip(
            ("home-cat", idx),
            cat.label(),
            app.home_category_filter == Some(cat),
            palette,
            cx.listener(move |this, _, _, cx| {
                this.home_category_filter = Some(cat);
                cx.notify();
            }),
        ));
    }

    let cards = tools.into_iter().enumerate().map(|(idx, meta)| {
        let id = meta.id;
        div()
            .id(("home-card", idx))
            .cursor_pointer()
            .w(px(238.0))
            .h(px(142.0))
            .p(px(14.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(palette.border)
            .bg(palette.bg_panel)
            .hover(|s| {
                s.bg(palette.bg_elevated)
                    .border_color(palette.accent.opacity(0.65))
            })
            .flex()
            .flex_col()
            .justify_between()
            .on_click(cx.listener(move |this, _, _, cx| this.open_tool(id, cx)))
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .child(icon_tile(id, 42.0, palette))
                    .when(meta.mvp, |el| {
                        el.child(badge("CORE", palette.accent, palette.accent_soft))
                    })
                    .when(
                        !meta.mvp && matches!(id, ToolId::DataExplorer | ToolId::JsonGraph),
                        |el| el.child(badge("PRO", palette.success, palette.bg_elevated)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.text_primary)
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(meta.short_name),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(palette.text_muted)
                            .max_h(px(32.0))
                            .overflow_hidden()
                            .child(meta.description),
                    ),
            )
    });

    div()
        .id("home-scroll")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .flex()
                .items_end()
                .justify_between()
                .flex_wrap()
                .gap(px(12.0))
                .child(tool_header(
                    "All tools",
                    "Offline-first native developer utilities powered by Rust + GPUI Direct3D 11.",
                    palette,
                ))
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .pb(px(10.0))
                        .child(primary_btn(
                            "home-open-data",
                            "Open Dataset...",
                            cx.listener(|this, _, window, cx| {
                                this.open_data_file_dialog(window, cx)
                            }),
                        ))
                        .child(subtle_btn(
                            "home-cmd-palette",
                            "Command Palette (Ctrl+K)",
                            cx.listener(|this, _, _, cx| {
                                this.palette_open = true;
                                this.palette_selected = 0;
                                cx.notify();
                            }),
                        )),
                ),
        )
        .child(filter_bar)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(12.0))
                .pb(px(20.0))
                .children(cards),
        )
}
