use gpui_kit::{
    App, ClickEvent, Div, ElementId, FontWeight, Hsla, InteractiveElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window,
    component::button::{Button, ButtonVariants as _},
    div, px,
};
use oxidekit_core::ToolId;
use oxidekit_theme::OxidePalette;

pub fn tool_glyph(id: ToolId) -> &'static str {
    match id {
        ToolId::JsonFormatter => "{}",
        ToolId::FormatConverter => "<>",
        ToolId::DataExplorer => "DB",
        ToolId::JsonGraph => "GR",
        ToolId::Base64 => "64",
        ToolId::UrlEncoder => "%20",
        ToolId::EncodingSuite => "U+",
        ToolId::TextTools => "Aa",
        ToolId::NumberTools => "0x",
        ToolId::JwtInspector => "JWT",
        ToolId::HashGenerator => "#",
        ToolId::UuidGenerator => "ID",
        ToolId::TimestampConverter => "TS",
        ToolId::RegexPlayground => ".*",
        ToolId::TextDiff => "+-",
        ToolId::NetworkTools => "NET",
        ToolId::Pipelines => ">>",
        ToolId::Settings => "CFG",
    }
}

pub fn icon_tile(id: ToolId, size: f32, palette: OxidePalette) -> Div {
    let font_sz = if size >= 38.0 { 12.5 } else { 9.0 };
    div()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .rounded(px(if size >= 38.0 { 8.0 } else { 5.0 }))
        .bg(palette.accent_soft)
        .border_1()
        .border_color(palette.accent.opacity(0.28))
        .flex()
        .items_center()
        .justify_center()
        .font_family(oxidekit_theme::MONO_FONT)
        .text_size(px(font_sz))
        .font_weight(FontWeight::BOLD)
        .text_color(palette.accent)
        .child(tool_glyph(id))
}

/// DevToys 2.0 Fluent rounded configuration / content card.
pub fn card(palette: OxidePalette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(14.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(palette.border)
        .bg(palette.bg_panel)
}

pub fn section_title(text: impl Into<SharedString>, palette: OxidePalette) -> Div {
    div()
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.text_secondary)
        .child(text.into())
}

pub fn badge(label: impl Into<SharedString>, color: Hsla, bg: Hsla) -> Div {
    div()
        .px(px(8.0))
        .py(px(2.5))
        .rounded(px(99.0))
        .bg(bg)
        .border_1()
        .border_color(color.opacity(0.32))
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(label.into())
}

pub fn banner(text: impl Into<SharedString>, color: Hsla, palette: OxidePalette) -> Div {
    div()
        .px(px(12.0))
        .py(px(9.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(color.opacity(0.4))
        .bg(color.opacity(if palette.dark { 0.12 } else { 0.08 }))
        .text_size(px(11.5))
        .text_color(palette.text_primary)
        .child(text.into())
}

pub fn kv_row(
    key: impl Into<SharedString>,
    val: impl Into<SharedString>,
    palette: OxidePalette,
    mono_font: SharedString,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .py(px(5.0))
        .border_b_1()
        .border_color(palette.border.opacity(0.55))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(palette.text_secondary)
                .flex_shrink_0()
                .child(key.into()),
        )
        .child(
            div()
                .text_size(px(12.0))
                .font_family(mono_font)
                .text_color(palette.text_primary)
                .overflow_hidden()
                .text_ellipsis()
                .child(val.into()),
        )
}

pub fn primary_btn(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .primary()
        .compact()
        .label(label)
        .on_click(on_click)
}

pub fn subtle_btn(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .outline()
        .compact()
        .label(label)
        .on_click(on_click)
}

pub fn tab_chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    palette: OxidePalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui_kit::Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .px(px(11.0))
        .py(px(5.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(if active {
            palette.accent
        } else {
            palette.border
        })
        .bg(if active {
            palette.accent_soft
        } else {
            palette.bg_panel
        })
        .hover(|s| s.bg(palette.bg_hover))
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
        .on_click(on_click)
        .child(label.into())
}

/// DevToys 2.0-style prominent left-aligned tool title and muted subtitle.
pub fn tool_header(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    palette: OxidePalette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .pb(px(10.0))
        .child(
            div()
                .text_size(px(22.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .child(title.into()),
        )
        .child(
            div()
                .text_size(px(12.5))
                .text_color(palette.text_muted)
                .child(subtitle.into()),
        )
}
