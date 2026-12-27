use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window,
    component::{ActiveTheme as _, input::Input},
    div,
    prelude::FluentBuilder as _,
    px,
};
use oxidekit_core::{CancellationToken, format_bytes_iec, format_duration_us};
use oxidekit_data::{
    DataFormat, IndexedDataFile,
    parquet_reader::{ParquetPreview, read_parquet_page},
};
use oxidekit_theme::OxidePalette;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::{
    OxideKitApp,
    helpers::{badge, banner, card, primary_btn, section_title, subtle_btn, tool_header},
};

pub struct DataExplorerState {
    pub current_path: Option<PathBuf>,
    pub format: Option<DataFormat>,
    pub file_size: u64,
    pub total_lines: u64,
    pub columns: Vec<String>,
    pub indexed: Option<Arc<Mutex<IndexedDataFile>>>,
    pub parquet_preview: Option<ParquetPreview>,
    pub page_offset: u64,
    pub page_size: usize,
    pub visible_lines: Vec<(u64, String)>,
    pub search_hits: Vec<(u64, String)>,
    pub show_hex_chunk: bool,
    pub hex_preview: String,
    pub loading: bool,
    pub status_note: String,
    pub error: Option<String>,
    pub cancel: Option<CancellationToken>,
}

impl Default for DataExplorerState {
    fn default() -> Self {
        Self {
            current_path: None,
            format: None,
            file_size: 0,
            total_lines: 0,
            columns: Vec::new(),
            indexed: None,
            parquet_preview: None,
            page_offset: 0,
            page_size: 60,
            visible_lines: Vec::new(),
            search_hits: Vec::new(),
            show_hex_chunk: false,
            hex_preview: String::new(),
            loading: false,
            status_note: "Open a local JSONL, NDJSON, CSV, TSV, log, or Apache Parquet file."
                .into(),
            error: None,
            cancel: None,
        }
    }
}

impl OxideKitApp {
    pub fn open_data_file_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open Dataset".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |app, window, cx| {
                    app.load_data_file(path, window, cx);
                });
            }
        })
        .detach();
    }

    pub fn load_data_file(&mut self, path: PathBuf, _window: &mut Window, cx: &mut Context<Self>) {
        self.open_tool(oxidekit_core::ToolId::DataExplorer, cx);
        if let Some(prev) = self.data.cancel.take() {
            prev.cancel();
        }
        let cancel = CancellationToken::new();
        self.data.cancel = Some(cancel.clone());
        self.data.loading = true;
        self.data.error = None;
        self.data.search_hits.clear();
        self.data.parquet_preview = None;
        self.data.indexed = None;
        self.data.visible_lines.clear();
        self.data.page_offset = 0;
        self.data.current_path = Some(path.clone());
        let fmt = DataFormat::detect(&path);
        self.data.format = Some(fmt);
        self.data.status_note = format!("Opening {}...", path.display());
        self.status_message = format!(
            "Indexing {}...",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("file")
        );
        self.active_cancel = Some(cancel.clone());

        let limits = self.prefs.limits.clone();
        let page_size = self.data.page_size;
        let prefs = self.prefs.clone();

        enum LoadOutcome {
            Parquet(ParquetPreview, u64, u128),
            Indexed(IndexedDataFile, Vec<(u64, String)>, String, u128),
            Err(String),
        }

        let (tx, rx) = std::sync::mpsc::channel::<LoadOutcome>();
        std::thread::spawn(move || {
            let start = Instant::now();
            if fmt == DataFormat::Parquet {
                let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                match read_parquet_page(&path, 0, page_size) {
                    Ok(preview) => {
                        let _ = tx.send(LoadOutcome::Parquet(
                            preview,
                            size,
                            start.elapsed().as_micros(),
                        ));
                    }
                    Err(e) => {
                        let _ = tx.send(LoadOutcome::Err(e.to_string()));
                    }
                }
                return;
            }
            match IndexedDataFile::open_and_index(&path, &limits, &cancel, |_| {}) {
                Ok(mut idx) => {
                    let lines = idx
                        .read_lines(0, page_size)
                        .into_iter()
                        .enumerate()
                        .map(|(i, s)| (i as u64 + 1, s))
                        .collect();
                    let raw = idx.read_chunk(0, 512);
                    let hex_preview = format_hex_dump(&raw);
                    let _ = tx.send(LoadOutcome::Indexed(
                        idx,
                        lines,
                        hex_preview,
                        start.elapsed().as_micros(),
                    ));
                }
                Err(e) => {
                    let _ = tx.send(LoadOutcome::Err(e.to_string()));
                }
            }
        });

        cx.spawn(async move |this, cx| {
            let res = loop {
                match rx.try_recv() {
                    Ok(v) => break v,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(40))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        break LoadOutcome::Err("background indexer exited unexpectedly".into());
                    }
                }
            };
            let _ = this.update(cx, |app, cx| {
                app.data.loading = false;
                app.active_cancel = None;
                match res {
                    LoadOutcome::Parquet(preview, size, us) => {
                        app.data.file_size = size;
                        app.data.total_lines = preview.metadata.num_rows.max(0) as u64;
                        app.data.columns = preview.headers.clone();
                        app.data.status_note = format!(
                            "Parquet loaded: {} rows, {} row groups in {}",
                            preview.metadata.num_rows,
                            preview.metadata.num_row_groups,
                            format_duration_us(us)
                        );
                        if let Some(p) = app.data.current_path.as_deref() {
                            let _ = app.store.record_recent_file(p, size, &prefs);
                        }
                        app.data.parquet_preview = Some(preview);
                        app.last_elapsed_us = Some(us);
                        app.last_size_bytes = Some(size);
                        app.status_message = app.data.status_note.clone();
                    }
                    LoadOutcome::Indexed(idx, lines, hex_preview, us) => {
                        let size = idx.file_size_bytes();
                        app.data.file_size = size;
                        app.data.total_lines = idx.total_lines();
                        app.data.columns = idx.columns().to_vec();
                        app.data.visible_lines = lines;
                        app.data.hex_preview = hex_preview;
                        if let Some(p) = app.data.current_path.as_deref() {
                            let _ = app.store.record_recent_file(p, size, &prefs);
                        }
                        app.data.indexed = Some(Arc::new(Mutex::new(idx)));
                        app.data.status_note = format!(
                            "Indexed {} lines ({}) in {} (sparse checkpoint index, bounded LRU cache)",
                            app.data.total_lines,
                            format_bytes_iec(size),
                            format_duration_us(us)
                        );
                        app.last_elapsed_us = Some(us);
                        app.last_size_bytes = Some(size);
                        app.status_message = app.data.status_note.clone();
                    }
                    LoadOutcome::Err(e) => {
                        app.data.error = Some(e.clone());
                        app.data.status_note = e.clone();
                        app.status_message = e;
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn data_goto_page(&mut self, offset: u64, cx: &mut Context<Self>) {
        let clamped = offset.min(self.data.total_lines.saturating_sub(1));
        self.data.page_offset = clamped;
        if self.data.format == Some(DataFormat::Parquet) {
            if let Some(path) = self.data.current_path.clone() {
                match read_parquet_page(&path, clamped as usize, self.data.page_size) {
                    Ok(preview) => {
                        self.data.parquet_preview = Some(preview);
                        self.data.error = None;
                    }
                    Err(e) => self.data.error = Some(e.to_string()),
                }
            }
            cx.notify();
            return;
        }
        if let Some(arc) = self.data.indexed.clone()
            && let Ok(mut idx) = arc.lock()
        {
            self.data.visible_lines = idx
                .read_lines(clamped, self.data.page_size)
                .into_iter()
                .enumerate()
                .map(|(i, s)| (clamped + i as u64 + 1, s))
                .collect();
        }
        cx.notify();
    }

    pub fn data_run_search(&mut self, cx: &mut Context<Self>) {
        let query = self.data_search.read(cx).value().to_string();
        if query.trim().is_empty() {
            self.data.search_hits.clear();
            cx.notify();
            return;
        }
        let Some(arc) = self.data.indexed.clone() else {
            return;
        };
        let cancel = CancellationToken::new();
        self.active_cancel = Some(cancel.clone());
        self.data.loading = true;
        self.data.status_note = format!("Searching for '{query}'...");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let start = Instant::now();
            let res = if let Ok(guard) = arc.lock() {
                guard.search_substring(&query, 500, &cancel)
            } else {
                Err(oxidekit_core::OxideError::Storage(
                    "index lock poisoned".into(),
                ))
            };
            let _ = tx.send((res, start.elapsed().as_micros()));
        });
        cx.spawn(async move |this, cx| {
            let (res, us) = loop {
                match rx.try_recv() {
                    Ok(v) => break v,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(40))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                }
            };
            let _ = this.update(cx, |app, cx| {
                app.data.loading = false;
                app.active_cancel = None;
                match res {
                    Ok(hits) => {
                        let count = hits.len();
                        app.data.search_hits = hits;
                        app.data.status_note = format!(
                            "Found {count} matching line(s) in {}",
                            format_duration_us(us)
                        );
                        app.last_elapsed_us = Some(us);
                    }
                    Err(e) => {
                        app.data.error = Some(e.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn data_export_filtered(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(arc) = self.data.indexed.clone() else {
            return;
        };
        let query = self.data_search.read(cx).value().to_string();
        let rx = cx.prompt_for_new_path(
            &self
                .data
                .current_path
                .as_ref()
                .and_then(|p| p.parent())
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from(".")),
            Some("filtered_export.jsonl"),
        );
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(dest))) = rx.await {
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        let guard = arc.lock().map_err(|_| "lock poisoned".to_string())?;
                        guard
                            .export_filtered_lines(&query, &dest, &CancellationToken::new())
                            .map(|c| (c, dest))
                            .map_err(|e| e.to_string())
                    })
                    .await;
                let _ = this.update(cx, |app, cx| {
                    match res {
                        Ok((count, dest)) => {
                            app.status_message =
                                format!("Exported {count} lines to {}", dest.display());
                        }
                        Err(e) => app.data.error = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

fn format_hex_dump(bytes: &[u8]) -> String {
    let mut out = String::new();
    for (i, chunk) in bytes.chunks(16).enumerate() {
        let hex_part = chunk
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ");
        let ascii_part: String = chunk
            .iter()
            .map(|&b| {
                if (0x20..=0x7E).contains(&b) {
                    b as char
                } else {
                    '.'
                }
            })
            .collect();
        out.push_str(&format!(
            "{:08X}  {:<47}  |{}|\n",
            i * 16,
            hex_part,
            ascii_part
        ));
    }
    out
}

pub fn render_data_explorer(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let d = &app.data;

    let toolbar = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .flex_wrap()
        .child(primary_btn(
            "data-open-file",
            "Open File...",
            cx.listener(|this, _, window, cx| this.open_data_file_dialog(window, cx)),
        ))
        .child(subtle_btn(
            "data-load-sample-jsonl",
            "Load sample.jsonl",
            cx.listener(|this, _, window, cx| {
                this.load_data_file(PathBuf::from("fixtures/sample.jsonl"), window, cx);
            }),
        ))
        .child(subtle_btn(
            "data-load-sample-csv",
            "Load sample.csv",
            cx.listener(|this, _, window, cx| {
                this.load_data_file(PathBuf::from("fixtures/sample.csv"), window, cx);
            }),
        ))
        .child(
            div()
                .w(px(240.0))
                .rounded(px(5.0))
                .border_1()
                .border_color(palette.border_strong)
                .bg(palette.bg_input)
                .child(
                    Input::new(&app.data_search)
                        .appearance(false)
                        .bordered(false),
                ),
        )
        .child(subtle_btn(
            "data-search-btn",
            "Search",
            cx.listener(|this, _, _, cx| this.data_run_search(cx)),
        ))
        .child(subtle_btn(
            "data-export-btn",
            "Export Filtered...",
            cx.listener(|this, _, window, cx| this.data_export_filtered(window, cx)),
        ))
        .child(subtle_btn(
            "data-hex-toggle",
            if d.show_hex_chunk {
                "Row View"
            } else {
                "Hex Chunk"
            },
            cx.listener(|this, _, _, cx| {
                this.data.show_hex_chunk = !this.data.show_hex_chunk;
                cx.notify();
            }),
        ));

    let meta_row = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .flex_wrap()
        .child(badge(
            d.format.map(|f| f.label()).unwrap_or("No file"),
            palette.accent,
            palette.accent_soft,
        ))
        .child(badge(
            format_bytes_iec(d.file_size),
            palette.text_secondary,
            palette.bg_elevated,
        ))
        .child(badge(
            format!("{} rows/lines", d.total_lines),
            palette.text_secondary,
            palette.bg_elevated,
        ))
        .child(
            div()
                .text_size(px(11.5))
                .text_color(palette.text_muted)
                .child(d.status_note.clone()),
        );

    let pager = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(subtle_btn(
            "data-prev-page",
            "Prev Page",
            cx.listener(|this, _, _, cx| {
                let target = this
                    .data
                    .page_offset
                    .saturating_sub(this.data.page_size as u64);
                this.data_goto_page(target, cx);
            }),
        ))
        .child(subtle_btn(
            "data-next-page",
            "Next Page",
            cx.listener(|this, _, _, cx| {
                let target = this.data.page_offset + this.data.page_size as u64;
                this.data_goto_page(target, cx);
            }),
        ))
        .child(
            div()
                .text_size(px(11.5))
                .font_family(mono.clone())
                .text_color(palette.text_secondary)
                .child(format!(
                    "Window: {}..{} / {}",
                    d.page_offset + 1,
                    (d.page_offset + d.page_size as u64).min(d.total_lines.max(1)),
                    d.total_lines
                )),
        );

    let body = if d.show_hex_chunk {
        div()
            .id("data-hex-scroll")
            .flex_1()
            .overflow_y_scroll()
            .p(px(10.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(palette.border)
            .bg(palette.bg_input)
            .font_family(mono.clone())
            .text_size(px(12.0))
            .text_color(palette.text_primary)
            .child(if d.hex_preview.is_empty() {
                "No raw bytes loaded.".to_string()
            } else {
                d.hex_preview.clone()
            })
            .into_any_element()
    } else if let Some(pq) = &d.parquet_preview {
        let header = div()
            .flex()
            .gap(px(12.0))
            .px(px(10.0))
            .py(px(6.0))
            .bg(palette.bg_elevated)
            .border_b_1()
            .border_color(palette.border)
            .children(pq.headers.iter().take(12).map(|h| {
                div()
                    .w(px(140.0))
                    .flex_shrink_0()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.accent)
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(h.clone())
            }));
        let rows = pq.rows.iter().enumerate().map(|(i, row)| {
            div()
                .flex()
                .gap(px(12.0))
                .px(px(10.0))
                .py(px(4.0))
                .bg(if i % 2 == 0 {
                    palette.bg_input
                } else {
                    palette.bg_panel
                })
                .border_b_1()
                .border_color(palette.border.opacity(0.4))
                .children(row.iter().take(12).map(|cell| {
                    div()
                        .w(px(140.0))
                        .flex_shrink_0()
                        .font_family(mono.clone())
                        .text_size(px(11.5))
                        .text_color(palette.text_primary)
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(cell.clone())
                }))
        });
        div()
            .flex_1()
            .flex()
            .flex_col()
            .rounded(px(6.0))
            .border_1()
            .border_color(palette.border)
            .overflow_hidden()
            .child(header)
            .child(
                div()
                    .id("pq-rows")
                    .flex_1()
                    .overflow_y_scroll()
                    .overflow_x_scroll()
                    .children(rows),
            )
            .into_any_element()
    } else {
        let rows = d
            .visible_lines
            .iter()
            .enumerate()
            .map(|(i, (line_no, text))| {
                div()
                    .flex()
                    .gap(px(10.0))
                    .px(px(10.0))
                    .py(px(3.0))
                    .bg(if i % 2 == 0 {
                        palette.bg_input
                    } else {
                        palette.bg_panel
                    })
                    .border_b_1()
                    .border_color(palette.border.opacity(0.35))
                    .child(
                        div()
                            .w(px(58.0))
                            .flex_shrink_0()
                            .font_family(mono.clone())
                            .text_size(px(11.0))
                            .text_color(palette.text_muted)
                            .child(format!("{line_no}")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(mono.clone())
                            .text_size(px(11.5))
                            .text_color(palette.text_primary)
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(text.clone()),
                    )
            });
        div()
            .id("data-lines-scroll")
            .flex_1()
            .overflow_y_scroll()
            .rounded(px(6.0))
            .border_1()
            .border_color(palette.border)
            .bg(palette.bg_input)
            .children(rows)
            .into_any_element()
    };

    let hits_panel = if d.search_hits.is_empty() {
        None
    } else {
        Some(
            card(palette)
                .max_h(px(160.0))
                .child(section_title(
                    format!("SEARCH HITS ({} shown, click to jump)", d.search_hits.len()),
                    palette,
                ))
                .child(
                    div()
                        .id("data-hits-scroll")
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .children(d.search_hits.iter().take(100).enumerate().map(
                            |(idx, (ln, txt))| {
                                let target = *ln;
                                div()
                                    .id(("data-hit", idx))
                                    .cursor_pointer()
                                    .flex()
                                    .gap(px(8.0))
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(3.0))
                                    .hover(|s| s.bg(palette.bg_hover))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.data_goto_page(target, cx);
                                    }))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_family(mono.clone())
                                            .text_color(palette.accent)
                                            .child(format!("L{}", ln + 1)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_family(mono.clone())
                                            .text_color(palette.text_secondary)
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .child(txt.clone()),
                                    )
                            },
                        )),
                ),
        )
    };

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header(
            "Large Structured Data Explorer",
            "Memory-mapped sparse checkpoint indexing, bounded LRU paging, streaming search, and Parquet inspection.",
            palette,
        ))
        .child(toolbar)
        .child(meta_row)
        .when_some(d.error.clone(), |el, err| {
            el.child(banner(err, palette.danger, palette))
        })
        .child(pager)
        .child(body)
        .when_some(hits_panel, |el, panel| el.child(panel))
}
