use gpui_kit::{
    App, Hsla, Window,
    component::{Theme, ThemeMode},
    rgb,
};

/// OxideKit Fluent 2 palette mirroring DevToys 2.0's calm Windows 11 dark and light aesthetic.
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
    pub accent_fill: Hsla,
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
            bg_canvas: rgb(0x202020).into(),
            bg_sidebar: rgb(0x181818).into(),
            bg_toolbar: rgb(0x1C1C1C).into(),
            bg_panel: rgb(0x2B2B2B).into(),
            bg_elevated: rgb(0x323232).into(),
            bg_input: rgb(0x1E1E1E).into(),
            bg_hover: rgb(0x383838).into(),
            bg_selected: rgb(0x2C2C2C).into(),
            border: rgb(0x353535).into(),
            border_strong: rgb(0x454545).into(),
            text_primary: rgb(0xFFFFFF).into(),
            text_secondary: rgb(0xC5C5C5).into(),
            text_muted: rgb(0x8F8F8F).into(),
            accent: rgb(0x4CC2FF).into(),
            accent_fill: rgb(0x0078D4).into(),
            accent_soft: rgb(0x1D3547).into(),
            success: rgb(0x6CCB5F).into(),
            warning: rgb(0xFCE100).into(),
            danger: rgb(0xFF99A4).into(),
            diff_add_bg: rgb(0x1E3A24).into(),
            diff_del_bg: rgb(0x442726).into(),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg_canvas: rgb(0xF3F3F3).into(),
            bg_sidebar: rgb(0xEEEEEE).into(),
            bg_toolbar: rgb(0xF8F8F8).into(),
            bg_panel: rgb(0xFFFFFF).into(),
            bg_elevated: rgb(0xF9F9F9).into(),
            bg_input: rgb(0xFFFFFF).into(),
            bg_hover: rgb(0xEAEAEA).into(),
            bg_selected: rgb(0xE5EFF8).into(),
            border: rgb(0xE5E5E5).into(),
            border_strong: rgb(0xD1D1D1).into(),
            text_primary: rgb(0x1B1B1B).into(),
            text_secondary: rgb(0x5C5C5C).into(),
            text_muted: rgb(0x767676).into(),
            accent: rgb(0x0067C0).into(),
            accent_fill: rgb(0x0078D4).into(),
            accent_soft: rgb(0xE3F0FB).into(),
            success: rgb(0x0F7B0F).into(),
            warning: rgb(0x9D5D00).into(),
            danger: rgb(0xC42B1C).into(),
            diff_add_bg: rgb(0xDFF6DD).into(),
            diff_del_bg: rgb(0xFDE7E9).into(),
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
        theme.colors.primary = p.accent_fill;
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
        theme.colors.button_primary = p.accent_fill;
        theme.colors.button_primary_hover = p.accent;
        theme.colors.button_primary_active = p.accent_fill;
        theme.colors.button_primary_foreground = rgb(0xFFFFFF).into();
        theme.colors.tab_bar = p.bg_toolbar;
        theme.colors.tab_active = p.bg_canvas;
        theme.colors.tab_active_foreground = p.text_primary;
        theme.colors.tab_foreground = p.text_secondary;
        theme.colors.status_bar = p.bg_toolbar;
        theme.colors.status_bar_border = p.border;
        theme.colors.sidebar_primary = p.accent_fill;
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
        theme.radius = gpui_kit::px(8.0);
    });
}

pub const MONO_FONT: &str = if cfg!(target_os = "windows") {
    "Consolas"
} else if cfg!(target_os = "macos") {
    "Menlo"
} else {
    "DejaVu Sans Mono"
};
