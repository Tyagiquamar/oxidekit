use gpui_kit::{
    App, ClickEvent, Div, ElementId, FontWeight, Hsla, InteractiveElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window,
    component::button::{Button, ButtonVariants as _},
    div, px,
};
use oxidekit_theme::OxidePalette;

pub fn card(palette: OxidePalette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .p(px(12.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(palette.border)
        .bg(palette.bg_panel)
}

pub fn section_title(text: impl Into<SharedString>, palette: OxidePalette) -> Div {
    div()
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.text_muted)
        .child(text.into())
}

pub fn badge(label: impl Into<SharedString>, color: Hsla, bg: Hsla) -> Div {
    div()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(4.0))
        .bg(bg)
        .border_1()
        .border_color(color.opacity(0.35))
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(label.into())
}

pub fn banner(text: impl Into<SharedString>, color: Hsla, palette: OxidePalette) -> Div {
    div()
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(5.0))
        .border_1()
        .border_color(color.opacity(0.45))
        .bg(color.opacity(if palette.dark { 0.14 } else { 0.09 }))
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
        .py(px(4.0))
        .border_b_1()
        .border_color(palette.border.opacity(0.6))
        .child(
            div()
                .text_size(px(11.5))
                .text_color(palette.text_muted)
                .flex_shrink_0()
                .child(key.into()),
        )
        .child(
            div()
                .text_size(px(11.5))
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
        .px(px(9.0))
        .py(px(4.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(if active {
            palette.accent
        } else {
            palette.border
        })
        .bg(if active {
            palette.accent_soft
        } else {
            palette.bg_elevated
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
        .on_click(on_click)
        .child(label.into())
}

pub fn tool_header(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    palette: OxidePalette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .pb(px(8.0))
        .border_b_1()
        .border_color(palette.border)
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text_primary)
                .child(title.into()),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(palette.text_muted)
                .child(subtitle.into()),
        )
}
