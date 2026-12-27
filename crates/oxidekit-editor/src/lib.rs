use gpui_kit::{
    App, AppContext, ClickEvent, Div, ElementId, Entity, ParentElement, SharedString, Styled,
    Window,
    component::{
        ActiveTheme as _,
        button::{Button, ButtonVariants as _},
        input::{Editor, EditorState, Input, InputState, Textarea, TextareaState},
    },
    div, px,
};
use oxidekit_theme::OxidePalette;

pub fn new_single_line_input(
    window: &mut Window,
    cx: &mut App,
    placeholder: impl Into<SharedString>,
    initial: impl Into<SharedString>,
) -> Entity<InputState> {
    let ph = placeholder.into();
    let val = initial.into();
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(ph)
            .default_value(val)
    })
}

pub fn new_textarea(
    window: &mut Window,
    cx: &mut App,
    placeholder: impl Into<SharedString>,
    initial: impl Into<SharedString>,
) -> Entity<TextareaState> {
    let ph = placeholder.into();
    let val = initial.into();
    cx.new(|cx| {
        TextareaState::new(window, cx)
            .placeholder(ph)
            .soft_wrap(true)
            .default_value(val)
    })
}

pub fn new_code_editor(
    window: &mut Window,
    cx: &mut App,
    language: impl Into<SharedString>,
    placeholder: impl Into<SharedString>,
    initial: impl Into<SharedString>,
    soft_wrap: bool,
) -> Entity<EditorState> {
    let lang = language.into();
    let ph = placeholder.into();
    let val = initial.into();
    cx.new(|cx| {
        EditorState::new(window, cx)
            .language(lang)
            .line_number(true)
            .soft_wrap(soft_wrap)
            .placeholder(ph)
            .default_value(val)
    })
}

pub fn set_editor_text(
    state: &Entity<EditorState>,
    text: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) {
    let s = text.into();
    state.update(cx, |ed, cx| ed.set_value(s, window, cx));
}

pub fn set_input_text(
    state: &Entity<InputState>,
    text: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) {
    let s = text.into();
    state.update(cx, |inp, cx| inp.set_value(s, window, cx));
}

pub fn code_pane(
    title: impl Into<SharedString>,
    meta: impl Into<SharedString>,
    editor: &Entity<EditorState>,
    readonly: bool,
    palette: OxidePalette,
    copy_id: Option<impl Into<ElementId>>,
    on_copy: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
    cx: &App,
) -> Div {
    let mut header = div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(10.0))
        .py(px(6.0))
        .bg(palette.bg_elevated)
        .border_b_1()
        .border_color(palette.border)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(palette.text_secondary)
                        .child(title.into()),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(palette.text_muted)
                        .font_family(cx.theme().mono_font_family.clone())
                        .child(meta.into()),
                ),
        );

    if let (Some(cid), Some(cb)) = (copy_id, on_copy) {
        header = header.child(
            Button::new(cid)
                .ghost()
                .compact()
                .label("Copy")
                .on_click(cb),
        );
    }

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(140.0))
        .min_w_0()
        .overflow_hidden()
        .rounded(px(6.0))
        .border_1()
        .border_color(palette.border)
        .bg(palette.bg_input)
        .child(header)
        .child(
            div().flex_1().min_h_0().w_full().child(
                Editor::new(editor)
                    .appearance(false)
                    .bordered(false)
                    .readonly(readonly),
            ),
        )
}

pub fn labeled_input(
    label: impl Into<SharedString>,
    state: &Entity<InputState>,
    palette: OxidePalette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .min_w_0()
        .child(
            div()
                .text_size(px(11.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(palette.text_muted)
                .child(label.into()),
        )
        .child(
            div()
                .rounded(px(5.0))
                .border_1()
                .border_color(palette.border_strong)
                .bg(palette.bg_input)
                .child(Input::new(state).appearance(false).bordered(false)),
        )
}

pub fn labeled_textarea(
    label: impl Into<SharedString>,
    state: &Entity<TextareaState>,
    palette: OxidePalette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .min_w_0()
        .child(
            div()
                .text_size(px(11.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(palette.text_muted)
                .child(label.into()),
        )
        .child(
            div()
                .rounded(px(5.0))
                .border_1()
                .border_color(palette.border_strong)
                .bg(palette.bg_input)
                .child(Textarea::new(state).appearance(false).bordered(false)),
        )
}
