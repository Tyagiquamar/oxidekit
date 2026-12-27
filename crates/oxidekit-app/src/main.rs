use gpui_kit::{
    AppContext as _, AssetSource, Bounds, SharedString, TitlebarOptions, WindowBounds,
    WindowOptions, px, size,
};
use std::borrow::Cow;

/// Wraps `gpui_kit::assets::Assets` and adds OxideKit's original SVG logo mark.
struct OxideAssets;

impl AssetSource for OxideAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        if path == "oxidekit-logo.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../../../assets/oxidekit-logo.svg"
            ))));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut items = gpui_kit::assets::Assets.list(path)?;
        if path.is_empty() || path == "." {
            items.push(SharedString::from("oxidekit-logo.svg"));
        }
        Ok(items)
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    gpui_kit::application().with_assets(OxideAssets).run(|cx| {
        gpui_kit::init(cx);
        oxidekit_ui::bind_shortcuts(cx);

        let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(900.0), px(600.0))),
            titlebar: Some(TitlebarOptions {
                title: Some(SharedString::from("OxideKit: Native Developer Toolbox")),
                appears_transparent: false,
                ..Default::default()
            }),
            is_resizable: true,
            is_minimizable: true,
            ..Default::default()
        };

        let task = gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| oxidekit_ui::OxideKitApp::new(window, cx))
        });
        cx.spawn(async move |_| {
            if let Err(err) = task.await {
                tracing::error!("Failed to open OxideKit window: {err:#}");
            }
        })
        .detach();
    });
}
