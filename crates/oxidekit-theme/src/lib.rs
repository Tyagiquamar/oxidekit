use gpui_kit::{
    App, Hsla, Window,
    component::{Theme, ThemeMode},
    rgb,
};

/// OxideKit original visual palette tokens (warm graphite dark, paper-stone light, rust accent).
#[derive(Debug, Clone, Copy)]
pub struct OxidePalette {
    pub dark: bool,
    pub bg_canvas: Hsla,
    pub bg_sidebar: Hsla,
    pub bg_toolbar: Hsla,
    pub bg_panel: Hsla,
    pub bg_elevated: Hsla,
    pub bg_input: Hsla,
    pub bg_hover: Hsla,
    pub bg_selected: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub diff_add_bg: Hsla,
    pub diff_del_bg: Hsla,
}

impl OxidePalette {
    pub fn dark() -> Self {
        Self {
            dark: true,
            bg_canvas: rgb(0x131416).into(),
            bg_sidebar: rgb(0x181A1D).into(),
            bg_toolbar: rgb(0x1B1D21).into(),
            bg_panel: rgb(0x191B1E).into(),
            bg_elevated: rgb(0x22252A).into(),
            bg_input: rgb(0x111214).into(),
            bg_hover: rgb(0x25282E).into(),
            bg_selected: rgb(0x2C231F).into(),
            border: rgb(0x2A2D34).into(),
            border_strong: rgb(0x3A3F48).into(),
            text_primary: rgb(0xF1EDE9).into(),
            text_secondary: rgb(0xB8B2AB).into(),
            text_muted: rgb(0x7E7A74).into(),
            accent: rgb(0xD95F2B).into(),
            accent_soft: rgb(0x3B231A).into(),
            success: rgb(0x46A77A).into(),
            warning: rgb(0xD99B38).into(),
            danger: rgb(0xDF5B57).into(),
            diff_add_bg: rgb(0x183024).into(),
            diff_del_bg: rgb(0x361E1E).into(),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg_canvas: rgb(0xF5F3EF).into(),
            bg_sidebar: rgb(0xECE9E3).into(),
            bg_toolbar: rgb(0xF8F6F2).into(),
            bg_panel: rgb(0xFFFFFF).into(),
            bg_elevated: rgb(0xF0EDE7).into(),
            bg_input: rgb(0xFFFFFF).into(),
            bg_hover: rgb(0xE6E2DA).into(),
            bg_selected: rgb(0xF5E5DC).into(),
            border: rgb(0xDAD5CC).into(),
            border_strong: rgb(0xC5BEB3).into(),
            text_primary: rgb(0x1D1B18).into(),
            text_secondary: rgb(0x524D47).into(),
            text_muted: rgb(0x7B746C).into(),
            accent: rgb(0xC24B1A).into(),
            accent_soft: rgb(0xF5E2D8).into(),
            success: rgb(0x247A52).into(),
            warning: rgb(0xA66E12).into(),
            danger: rgb(0xBA322E).into(),
            diff_add_bg: rgb(0xE4F4EA).into(),
            diff_del_bg: rgb(0xFAE5E4).into(),
        }
    }

    pub fn for_mode(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }
}

pub fn apply_theme(dark: bool, window: Option<&mut Window>, cx: &mut App) {
    let mode = if dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, window, cx);
    let p = OxidePalette::for_mode(dark);
    Theme::update(cx, |theme| {
        theme.colors.background = p.bg_canvas;
        theme.colors.foreground = p.text_primary;
        theme.colors.primary = p.accent;
        theme.colors.primary_hover = p.accent;
        theme.colors.accent = p.accent_soft;
        theme.colors.accent_foreground = p.text_primary;
        theme.colors.border = p.border;
        theme.colors.input = p.border_strong;
        theme.colors.muted = p.bg_elevated;
        theme.colors.muted_foreground = p.text_muted;
        theme.colors.secondary = p.bg_elevated;
        theme.colors.secondary_foreground = p.text_primary;
        theme.colors.sidebar = p.bg_sidebar;
        theme.colors.sidebar_border = p.border;
        theme.colors.sidebar_accent = p.bg_selected;
        theme.colors.sidebar_accent_foreground = p.text_primary;
        theme.colors.sidebar_foreground = p.text_secondary;
        theme.colors.title_bar = p.bg_toolbar;
        theme.colors.title_bar_border = p.border;
        theme.colors.popover = p.bg_panel;
        theme.colors.popover_foreground = p.text_primary;
        theme.colors.ring = p.accent;
        theme.colors.danger = p.danger;
        theme.colors.warning = p.warning;
        theme.colors.success = p.success;
        theme.colors.caret = p.accent;
        theme.colors.button_primary = p.accent;
        theme.colors.button_primary_hover = p.accent;
        theme.colors.button_primary_active = p.accent;
        theme.colors.button_primary_foreground = rgb(0xFFFFFF).into();
        theme.colors.tab_bar = p.bg_toolbar;
        theme.colors.tab_active = p.bg_canvas;
        theme.colors.tab_active_foreground = p.text_primary;
        theme.colors.tab_foreground = p.text_secondary;
        theme.colors.status_bar = p.bg_toolbar;
        theme.colors.status_bar_border = p.border;
        theme.colors.sidebar_primary = p.accent;
        theme.colors.sidebar_primary_foreground = rgb(0xFFFFFF).into();
        theme.colors.selection = p.accent_soft;
        theme.colors.list = p.bg_panel;
        theme.colors.list_hover = p.bg_hover;
        theme.colors.list_active = p.bg_selected;
        theme.colors.list_active_border = p.accent;
        theme.colors.table = p.bg_panel;
        theme.colors.table_head = p.bg_elevated;
        theme.colors.table_hover = p.bg_hover;
        theme.colors.table_row_border = p.border;
        theme.colors.window_border = p.border_strong;
        theme.mono_font_family = MONO_FONT.into();
        theme.font_family = if cfg!(target_os = "windows") {
            "Segoe UI".into()
        } else if cfg!(target_os = "macos") {
            ".SystemUIFont".into()
        } else {
            "sans-serif".into()
        };
        theme.font_size = gpui_kit::px(13.0);
        theme.mono_font_size = gpui_kit::px(12.5);
        theme.radius = gpui_kit::px(5.0);
    });
}

pub const MONO_FONT: &str = if cfg!(target_os = "windows") {
    "Consolas"
} else if cfg!(target_os = "macos") {
    "Menlo"
} else {
    "DejaVu Sans Mono"
};
