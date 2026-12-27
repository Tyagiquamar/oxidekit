use gpui_kit::{
    ClipboardItem, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled,
    component::{ActiveTheme as _, switch::Switch},
    div,
    prelude::FluentBuilder as _,
    px,
};
use oxidekit_core::{
    CancellationToken, PipelineSpec, PipelineStepSpec, StepKind, format_duration_us,
    validate_pipeline,
};
use oxidekit_data::pipeline_exec::execute_pipeline;
use oxidekit_editor::{code_pane, labeled_input, set_editor_text};
use oxidekit_encoding::{
    hex_decode, hex_encode, html_decode, html_encode, inspect_unicode,
    numbers::{convert_byte_size, convert_integer_base, inspect_f64},
    text::{
        CaseStyle, LineEnding, convert_case, convert_line_endings, deduplicate_lines,
        escape_string, normalize_whitespace, sort_lines, text_stats, unescape_string,
    },
};
use oxidekit_network::{lookup_mime, parse_curl_command, parse_url, validate_openapi_spec};
use oxidekit_theme::OxidePalette;

use crate::{
    OxideKitApp,
    helpers::{
        badge, banner, card, kv_row, primary_btn, section_title, subtle_btn, tab_chip, tool_header,
    },
};

pub fn render_encoding_suite(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let input_val = app.enc_input.read(cx).value().to_string();
    let unicode_rows = inspect_unicode(&input_val, 32);

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header(
            "Encoding & Unicode Suite",
            "HTML entities, Hex encoding/decoding, UTF-8 validity, and Unicode codepoint inspection.",
            palette,
        ))
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .flex_wrap()
                .child(primary_btn("enc-html-enc", "HTML Encode", cx.listener(|this, _, window, cx| {
                    let s = this.enc_input.read(cx).value().to_string();
                    set_editor_text(&this.enc_output, html_encode(&s), window, cx);
                })))
                .child(subtle_btn("enc-html-dec", "HTML Decode", cx.listener(|this, _, window, cx| {
                    let s = this.enc_input.read(cx).value().to_string();
                    set_editor_text(&this.enc_output, html_decode(&s), window, cx);
                })))
                .child(subtle_btn("enc-hex-enc", "Hex Encode", cx.listener(|this, _, window, cx| {
                    let s = this.enc_input.read(cx).value().to_string();
                    set_editor_text(&this.enc_output, hex_encode(s.as_bytes(), true), window, cx);
                })))
                .child(subtle_btn("enc-hex-dec", "Hex Decode", cx.listener(|this, _, window, cx| {
                    let s = this.enc_input.read(cx).value().to_string();
                    match hex_decode(&s) {
                        Ok(b) => set_editor_text(&this.enc_output, String::from_utf8_lossy(&b).into_owned(), window, cx),
                        Err(e) => set_editor_text(&this.enc_output, e.to_string(), window, cx),
                    }
                }))),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(10.0))
                .child(code_pane("Input", format!("{} bytes", input_val.len()), &app.enc_input, false, palette, None::<&str>, None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>, cx))
                .child(code_pane("Output", "result", &app.enc_output, true, palette, Some("enc-copy"), Some(cx.listener(|this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(this.enc_output.read(cx).value().to_string()));
                    this.status_message = "Copied output".into();
                    cx.notify();
                })), cx)),
        )
        .child(
            card(palette)
                .max_h(px(180.0))
                .child(section_title(format!("UNICODE INSPECTOR (first {} chars)", unicode_rows.len()), palette))
                .child(
                    div()
                        .id("unicode-scroll")
                        .overflow_y_scroll()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .children(unicode_rows.into_iter().map(|info| {
                            div()
                                .px(px(7.0))
                                .py(px(4.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(palette.border)
                                .bg(palette.bg_elevated)
                                .flex()
                                .flex_col()
                                .gap(px(1.0))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_family(mono.clone())
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(palette.accent)
                                        .child(format!("'{}'  {}", info.ch.escape_debug(), info.codepoint)),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_family(mono.clone())
                                        .text_color(palette.text_muted)
                                        .child(format!("UTF-8: {}", info.utf8_hex)),
                                )
                        })),
                ),
        )
}

pub fn render_text_tools(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let txt = app.text_input.read(cx).value().to_string();
    let stats = text_stats(&txt);

    let mut actions = div().flex().gap(px(6.0)).flex_wrap();
    for (idx, style) in CaseStyle::ALL.iter().copied().enumerate() {
        actions = actions.child(subtle_btn(
            ("txt-case", idx),
            style.label(),
            cx.listener(move |this, _, window, cx| {
                let s = this.text_input.read(cx).value().to_string();
                set_editor_text(&this.text_output, convert_case(&s, style), window, cx);
            }),
        ));
    }

    let line_actions = div()
        .flex()
        .gap(px(6.0))
        .flex_wrap()
        .child(primary_btn(
            "txt-sort",
            "Sort Lines",
            cx.listener(|this, _, window, cx| {
                let s = this.text_input.read(cx).value().to_string();
                set_editor_text(&this.text_output, sort_lines(&s, false, false), window, cx);
            }),
        ))
        .child(subtle_btn(
            "txt-dedup",
            "Dedup Lines",
            cx.listener(|this, _, window, cx| {
                let s = this.text_input.read(cx).value().to_string();
                set_editor_text(&this.text_output, deduplicate_lines(&s, true), window, cx);
            }),
        ))
        .child(subtle_btn(
            "txt-ws",
            "Normalize Spaces",
            cx.listener(|this, _, window, cx| {
                let s = this.text_input.read(cx).value().to_string();
                set_editor_text(
                    &this.text_output,
                    normalize_whitespace(&s, true, true),
                    window,
                    cx,
                );
            }),
        ))
        .child(subtle_btn(
            "txt-lf",
            "To LF",
            cx.listener(|this, _, window, cx| {
                let s = this.text_input.read(cx).value().to_string();
                set_editor_text(
                    &this.text_output,
                    convert_line_endings(&s, LineEnding::Lf),
                    window,
                    cx,
                );
            }),
        ))
        .child(subtle_btn(
            "txt-crlf",
            "To CRLF",
            cx.listener(|this, _, window, cx| {
                let s = this.text_input.read(cx).value().to_string();
                set_editor_text(
                    &this.text_output,
                    convert_line_endings(&s, LineEnding::CrLf),
                    window,
                    cx,
                );
            }),
        ))
        .child(subtle_btn(
            "txt-esc",
            "Escape",
            cx.listener(|this, _, window, cx| {
                let s = this.text_input.read(cx).value().to_string();
                set_editor_text(&this.text_output, escape_string(&s), window, cx);
            }),
        ))
        .child(subtle_btn(
            "txt-unesc",
            "Unescape",
            cx.listener(|this, _, window, cx| {
                let s = this.text_input.read(cx).value().to_string();
                match unescape_string(&s) {
                    Ok(out) => set_editor_text(&this.text_output, out, window, cx),
                    Err(e) => set_editor_text(&this.text_output, e, window, cx),
                }
            }),
        ));

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header(
            "Text Utilities",
            "Case conversion, line sorting/dedup, whitespace normalization, line endings, escape/unescape, and statistics.",
            palette,
        ))
        .child(actions)
        .child(line_actions)
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .flex_wrap()
                .child(badge(format!("{} chars", stats.chars), palette.text_secondary, palette.bg_elevated))
                .child(badge(format!("{} words", stats.words), palette.text_secondary, palette.bg_elevated))
                .child(badge(format!("{} lines ({} unique)", stats.lines, stats.unique_lines), palette.text_secondary, palette.bg_elevated))
                .child(badge(format!("{} bytes", stats.bytes), palette.text_secondary, palette.bg_elevated))
                .child(badge(format!("Ending: {}", stats.detected_line_ending), palette.accent, palette.accent_soft)),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(10.0))
                .child(code_pane("Input", mono.clone(), &app.text_input, false, palette, None::<&str>, None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>, cx))
                .child(code_pane("Output", "transformed", &app.text_output, true, palette, Some("txt-copy"), Some(cx.listener(|this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(this.text_output.read(cx).value().to_string()));
                    this.status_message = "Copied text output".into();
                    cx.notify();
                })), cx)),
        )
}

pub fn render_number_tools(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let raw = app.number_input.read(cx).value().to_string();
    let conv = convert_integer_base(&raw, app.number_radix);
    let f64_view = raw.trim().parse::<f64>().ok().map(inspect_f64);
    let bytes_view = raw
        .trim()
        .parse::<f64>()
        .ok()
        .and_then(|v| convert_byte_size(v, "MiB").ok());

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header(
            "Number Base & IEEE 754 Inspector",
            "Arbitrary-precision radix conversion (bin/oct/dec/hex), byte-size conversions, and IEEE 754 binary64 bit inspection.",
            palette,
        ))
        .child(
            div()
                .flex()
                .items_end()
                .gap(px(8.0))
                .flex_wrap()
                .child(div().w(px(360.0)).child(labeled_input("Number Input", &app.number_input, palette)))
                .child(tab_chip("num-r10", "DEC (10)", app.number_radix == 10, palette, cx.listener(|t, _, _, cx| { t.number_radix = 10; cx.notify(); })))
                .child(tab_chip("num-r16", "HEX (16)", app.number_radix == 16, palette, cx.listener(|t, _, _, cx| { t.number_radix = 16; cx.notify(); })))
                .child(tab_chip("num-r2", "BIN (2)", app.number_radix == 2, palette, cx.listener(|t, _, _, cx| { t.number_radix = 2; cx.notify(); })))
                .child(tab_chip("num-r8", "OCT (8)", app.number_radix == 8, palette, cx.listener(|t, _, _, cx| { t.number_radix = 8; cx.notify(); }))),
        )
        .child(match conv {
            Ok(c) => card(palette)
                .child(section_title(format!("ARBITRARY-PRECISION INTEGER ({} bits)", c.bit_length), palette))
                .child(kv_row("Decimal", c.decimal, palette, mono.clone()))
                .child(kv_row("Hexadecimal", c.hexadecimal, palette, mono.clone()))
                .child(kv_row("Octal", c.octal, palette, mono.clone()))
                .child(kv_row("Binary", c.binary, palette, mono.clone()))
                .into_any_element(),
            Err(e) => banner(e.to_string(), palette.warning, palette).into_any_element(),
        })
        .when_some(f64_view, |el, v| {
            el.child(
                card(palette)
                    .child(section_title(format!("{} ({})", v.bits_label, v.classification), palette))
                    .child(kv_row("Raw Hex", v.raw_hex, palette, mono.clone()))
                    .child(kv_row("Sign bit", v.sign_bit.to_string(), palette, mono.clone()))
                    .child(kv_row("Exponent (biased / unbiased)", format!("{} ({} / {})", v.exponent_bits, v.exponent_raw, v.exponent_unbiased), palette, mono.clone()))
                    .child(kv_row("Mantissa (52 bits)", v.mantissa_bits, palette, mono.clone())),
            )
        })
        .when_some(bytes_view, |el, b| {
            el.child(
                card(palette)
                    .child(section_title("IF INPUT VALUE IS MiB", palette))
                    .child(kv_row("Bytes", b.bytes.to_string(), palette, mono.clone()))
                    .child(kv_row("MB (SI decimal)", format!("{:.4} MB", b.mb), palette, mono.clone()))
                    .child(kv_row("GiB (IEC binary)", format!("{:.6} GiB", b.gib), palette, mono.clone())),
            )
        })
}

pub fn render_network_tools(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let input = app.net_input.read(cx).value().to_string();
    let url_info = parse_url(&input);
    let (mime, mime_desc) = lookup_mime(&input);

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header(
            "Offline Network & Spec Tools",
            "URL parser, MIME lookup, cURL command importer, and structural OpenAPI 3.x validator. Zero outbound requests are ever made.",
            palette,
        ))
        .child(banner("Offline mode: OxideKit never contacts external hosts automatically.", palette.success, palette))
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .child(primary_btn("net-curl", "Parse cURL Command", cx.listener(|this, _, window, cx| {
                    let s = this.net_input.read(cx).value().to_string();
                    match parse_curl_command(&s) {
                        Ok(spec) => {
                            let json = serde_json::to_string_pretty(&spec).unwrap_or_default();
                            set_editor_text(&this.net_output, json, window, cx);
                        }
                        Err(e) => set_editor_text(&this.net_output, e.to_string(), window, cx),
                    }
                })))
                .child(subtle_btn("net-openapi", "Validate OpenAPI Spec", cx.listener(|this, _, window, cx| {
                    let s = this.net_input.read(cx).value().to_string();
                    match validate_openapi_spec(&s, &this.prefs.limits) {
                        Ok(issues) if issues.is_empty() => set_editor_text(&this.net_output, "OpenAPI structural check passed.", window, cx),
                        Ok(issues) => set_editor_text(&this.net_output, issues.join("\n"), window, cx),
                        Err(e) => set_editor_text(&this.net_output, e.to_string(), window, cx),
                    }
                }))),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(10.0))
                .child(code_pane("URL / cURL / OpenAPI / Extension", "offline", &app.net_input, false, palette, None::<&str>, None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>, cx))
                .child(code_pane("Structured Output", format!("MIME: {mime} ({mime_desc})"), &app.net_output, true, palette, None::<&str>, None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>, cx)),
        )
        .when_some(url_info.ok(), |el, u| {
            el.child(
                card(palette)
                    .child(section_title("PARSED URL", palette))
                    .child(kv_row("Scheme / Host", format!("{}://{}", u.scheme, u.host), palette, mono.clone()))
                    .child(kv_row("Path", u.path, palette, mono.clone()))
                    .child(kv_row("Query params", format!("{}", u.query_params.len()), palette, mono.clone())),
            )
        })
}

pub fn render_pipelines(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let spec = PipelineSpec {
        name: "Active Pipeline".into(),
        description: String::new(),
        steps: app.pipeline_steps.clone(),
    };
    let compat = validate_pipeline(&spec);

    let step_rows = app.pipeline_steps.iter().enumerate().map(|(idx, step)| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .px(px(8.0))
            .py(px(5.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(palette.border)
            .bg(palette.bg_elevated)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(badge(
                        format!("{}", idx + 1),
                        palette.accent,
                        palette.accent_soft,
                    ))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(palette.text_primary)
                            .child(step.kind.label()),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_family(mono.clone())
                            .text_color(palette.text_muted)
                            .child(format!(
                                "{} -> {}",
                                step.kind.input_kind().label(),
                                step.kind.output_kind().label()
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(4.0))
                    .child(subtle_btn(
                        ("pipe-up", idx),
                        "Up",
                        cx.listener(move |this, _, _, cx| {
                            if idx > 0 {
                                this.pipeline_steps.swap(idx, idx - 1);
                                cx.notify();
                            }
                        }),
                    ))
                    .child(subtle_btn(
                        ("pipe-del", idx),
                        "Remove",
                        cx.listener(move |this, _, _, cx| {
                            this.pipeline_steps.remove(idx);
                            cx.notify();
                        }),
                    )),
            )
    });

    let add_bar = div().flex().gap(px(5.0)).flex_wrap().children(
        [
            StepKind::Base64Decode,
            StepKind::Base64Encode,
            StepKind::UrlDecode,
            StepKind::JsonFormat,
            StepKind::JsonMinify,
            StepKind::JsonPathQuery,
            StepKind::JsonToYaml,
            StepKind::JsonToCsv,
            StepKind::SortLines,
            StepKind::DedupLines,
            StepKind::HashBlake3,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, kind)| {
            subtle_btn(
                ("pipe-add", i),
                format!("+ {}", kind.label()),
                cx.listener(move |this, _, _, cx| {
                    let mut s = PipelineStepSpec::new(kind);
                    if kind == StepKind::JsonPathQuery {
                        s = s.with_param("query", this.pipeline_param.read(cx).value().to_string());
                    }
                    this.pipeline_steps.push(s);
                    cx.notify();
                }),
            )
        }),
    );

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header(
            "Transformation Pipelines",
            "Typed offline step chains sharing the exact executor as `oxidekit pipeline run`.",
            palette,
        ))
        .child(
            div()
                .flex()
                .items_end()
                .gap(px(8.0))
                .flex_wrap()
                .child(div().w(px(260.0)).child(labeled_input(
                    "JSONPath param (for new JSONPath steps)",
                    &app.pipeline_param,
                    palette,
                )))
                .child(primary_btn(
                    "pipe-run",
                    "Run Pipeline",
                    cx.listener(|this, _, window, cx| {
                        let input = this.pipeline_input.read(cx).value().to_string();
                        let spec = PipelineSpec {
                            name: "Active Pipeline".into(),
                            description: String::new(),
                            steps: this.pipeline_steps.clone(),
                        };
                        match execute_pipeline(
                            &spec,
                            &input,
                            &this.prefs.limits,
                            &CancellationToken::new(),
                        ) {
                            Ok(exec) => {
                                this.last_elapsed_us = Some(exec.total_elapsed_us);
                                this.pipeline_traces = exec.traces;
                                set_editor_text(
                                    &this.pipeline_output,
                                    exec.final_output,
                                    window,
                                    cx,
                                );
                                this.status_message = format!(
                                    "Pipeline completed in {}",
                                    format_duration_us(exec.total_elapsed_us)
                                );
                            }
                            Err(e) => {
                                this.pipeline_traces.clear();
                                set_editor_text(
                                    &this.pipeline_output,
                                    format!("Error: {e}"),
                                    window,
                                    cx,
                                );
                                this.status_message = e.to_string();
                            }
                        }
                        cx.notify();
                    }),
                ))
                .child(subtle_btn(
                    "pipe-toml",
                    "Export TOML",
                    cx.listener(|this, _, window, cx| {
                        let spec = PipelineSpec {
                            name: "Custom OxideKit Pipeline".into(),
                            description: "Exported from OxideKit desktop".into(),
                            steps: this.pipeline_steps.clone(),
                        };
                        if let Ok(t) = spec.to_toml() {
                            set_editor_text(&this.pipeline_output, t, window, cx);
                        }
                    }),
                ))
                .child(subtle_btn(
                    "pipe-save",
                    "Save Preset",
                    cx.listener(|this, _, _, cx| {
                        let spec = PipelineSpec {
                            name: format!("Saved ({} steps)", this.pipeline_steps.len()),
                            description: String::new(),
                            steps: this.pipeline_steps.clone(),
                        };
                        match this.store.save_pipeline(&spec) {
                            Ok(()) => {
                                this.status_message = "Saved pipeline to local SQLite store".into()
                            }
                            Err(e) => this.status_message = e.to_string(),
                        }
                        cx.notify();
                    }),
                )),
        )
        .child(add_bar)
        .child(match compat {
            Ok(()) => banner(
                "Step input/output types are compatible.",
                palette.success,
                palette,
            ),
            Err(e) => banner(e.to_string(), palette.danger, palette),
        })
        .child(div().flex().flex_col().gap(px(4.0)).children(step_rows))
        .child(
            div()
                .flex_1()
                .min_h(px(160.0))
                .flex()
                .gap(px(10.0))
                .child(code_pane(
                    "Pipeline Input",
                    "source",
                    &app.pipeline_input,
                    false,
                    palette,
                    None::<&str>,
                    None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>,
                    cx,
                ))
                .child(code_pane(
                    "Pipeline Output",
                    format!("{} traces", app.pipeline_traces.len()),
                    &app.pipeline_output,
                    true,
                    palette,
                    None::<&str>,
                    None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>,
                    cx,
                )),
        )
}

pub fn render_settings(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let lim = &app.prefs.limits;
    div()
        .id("settings-scroll")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(tool_header(
            "Settings & Privacy",
            "Appearance, local storage privacy controls, and untrusted-input safety limits.",
            palette,
        ))
        .child(
            card(palette)
                .child(section_title("APPEARANCE & WORKSPACE", palette))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child("Dark Theme (Fluent 2 / DevToys 2.0 charcoal)")
                        .child(
                            Switch::new("set-dark-mode")
                                .checked(app.prefs.dark_mode)
                                .on_change(cx.listener(|this, checked: &bool, window, cx| {
                                    this.prefs.dark_mode = *checked;
                                    oxidekit_theme::apply_theme(*checked, Some(window), cx);
                                    let _ = this.store.save_preferences(&this.prefs);
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child("Show right inspector panel")
                        .child(
                            Switch::new("set-inspector")
                                .checked(app.prefs.show_inspector)
                                .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                    this.prefs.show_inspector = *checked;
                                    let _ = this.store.save_preferences(&this.prefs);
                                    cx.notify();
                                })),
                        ),
                ),
        )
        .child(
            card(palette)
                .child(section_title("PRIVACY & HISTORY", palette))
                .child(banner(
                    "Offline-first: zero telemetry, zero ads, zero mandatory accounts. Sensitive inputs (JWTs, secrets, passwords) are never persisted in history.",
                    palette.success,
                    palette,
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child("Disable all recent tool & file metadata history")
                        .child(
                            Switch::new("set-disable-history")
                                .checked(app.prefs.disable_history)
                                .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                    this.prefs.disable_history = *checked;
                                    let _ = this.store.save_preferences(&this.prefs);
                                    if *checked {
                                        this.recent_tools.clear();
                                        this.status_message = "History disabled and cleared".into();
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .child(subtle_btn(
                    "set-clear-history",
                    "Purge Recent History Now",
                    cx.listener(|this, _, _, cx| {
                        let _ = this.store.clear_history();
                        this.recent_tools.clear();
                        this.status_message = "Cleared local history".into();
                        cx.notify();
                    }),
                )),
        )
        .child(
            card(palette)
                .child(section_title("SECURITY LIMITS", palette))
                .child(kv_row("Max JSON/XML nesting depth", lim.max_json_depth.to_string(), palette, mono.clone()))
                .child(kv_row("Max parse bytes", format!("{} MiB", lim.max_parse_bytes / (1024 * 1024)), palette, mono.clone()))
                .child(kv_row("Max regex size / DFA", format!("{} MiB", lim.max_regex_size_bytes / (1024 * 1024)), palette, mono.clone()))
                .child(kv_row("Max graph nodes", lim.max_graph_nodes.to_string(), palette, mono.clone()))
                .child(kv_row("Max LRU data cache pages", lim.max_data_cache_pages.to_string(), palette, mono)),
        )
}
