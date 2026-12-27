use gpui_kit::{
    ClipboardItem, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled,
    component::{ActiveTheme as _, checkbox::Checkbox},
    div,
    prelude::FluentBuilder as _,
    px,
};
use oxidekit_core::{CancellationToken, format_duration_us};
use oxidekit_crypto::{
    HashAlgorithm, LEGACY_HASH_WARNING, constant_time_hex_eq, hash_all_bytes, hash_file_streaming,
    hmac_sha256, jwt,
};
use oxidekit_diff::{
    DiffLineKind, diff_json_structural, diff_text, diff_yaml_structural, format_structural_report,
};
use oxidekit_editor::{code_pane, labeled_input, set_editor_text};
use oxidekit_encoding::{
    Base64Variant, base64_decode_report, base64_encode, extract_url_query_params, url_decode,
    url_encode_component, url_encode_path_like,
};
use oxidekit_generators::{
    PasswordOptions, UuidOptions, UuidVersion, convert_timestamp, format_duration_breakdown,
    generate_password, generate_uuids, preview_cron,
};
use oxidekit_json::{
    NUMERIC_LIMITATION_NOTE,
    convert::{
        csv_to_json, json_to_csv, json_to_toml, json_to_xml, json_to_yaml, toml_to_json,
        xml_to_json, yaml_to_json,
    },
    format_json, minify_json, query_jsonpath,
    tree::build_visible_tree,
    validate_json, validate_json_schema,
};
use oxidekit_regex::{ENGINE_LIMITATIONS_NOTE, evaluate_regex, search_file_mmap};
use oxidekit_theme::OxidePalette;

use crate::{
    OxideKitApp,
    helpers::{
        badge, banner, card, kv_row, primary_btn, section_title, subtle_btn, tab_chip, tool_header,
    },
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum JsonSubMode {
    Format,
    Tree,
    JsonPath,
    Schema,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DiffMode {
    Unified,
    SideBySide,
    JsonStructural,
    YamlStructural,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ConvertFormat {
    Json,
    Yaml,
    Toml,
    Xml,
    Csv,
    Sql,
}

impl ConvertFormat {
    pub const ALL: &'static [Self] = &[
        Self::Json,
        Self::Yaml,
        Self::Toml,
        Self::Xml,
        Self::Csv,
        Self::Sql,
    ];
    pub const fn label(self) -> &'static str {
        match self {
            Self::Json => "JSON",
            Self::Yaml => "YAML",
            Self::Toml => "TOML",
            Self::Xml => "XML",
            Self::Csv => "CSV",
            Self::Sql => "SQL",
        }
    }
}

pub fn render_json_tool(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let input = app.json_input.read(cx).value().to_string();
    let val_report = validate_json(&input, &app.prefs.limits);

    let sub_tabs = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .flex_wrap()
        .child(tab_chip(
            "json-mode-fmt",
            "Format / Validate",
            app.json_mode == JsonSubMode::Format,
            palette,
            cx.listener(|t, _, _, cx| {
                t.json_mode = JsonSubMode::Format;
                cx.notify();
            }),
        ))
        .child(tab_chip(
            "json-mode-tree",
            "Tree Explorer",
            app.json_mode == JsonSubMode::Tree,
            palette,
            cx.listener(|t, _, _, cx| {
                t.json_mode = JsonSubMode::Tree;
                cx.notify();
            }),
        ))
        .child(tab_chip(
            "json-mode-path",
            "JSONPath Query",
            app.json_mode == JsonSubMode::JsonPath,
            palette,
            cx.listener(|t, _, _, cx| {
                t.json_mode = JsonSubMode::JsonPath;
                cx.notify();
            }),
        ))
        .child(tab_chip(
            "json-mode-schema",
            "JSON Schema",
            app.json_mode == JsonSubMode::Schema,
            palette,
            cx.listener(|t, _, _, cx| {
                t.json_mode = JsonSubMode::Schema;
                cx.notify();
            }),
        ))
        .child(primary_btn(
            "json-fmt-2",
            "Format (2sp)",
            cx.listener(|this, _, window, cx| {
                let src = this.json_input.read(cx).value().to_string();
                match format_json(&src, 2, &this.prefs.limits) {
                    Ok(res) => {
                        this.last_elapsed_us = Some(res.elapsed_us);
                        this.last_size_bytes = Some(res.output.len() as u64);
                        set_editor_text(&this.json_output, res.output, window, cx);
                        this.status_message = format!(
                            "Formatted {} nodes in {}",
                            res.node_count,
                            format_duration_us(res.elapsed_us)
                        );
                    }
                    Err(e) => {
                        set_editor_text(&this.json_output, e.to_string(), window, cx);
                        this.status_message = e.to_string();
                    }
                }
                cx.notify();
            }),
        ))
        .child(subtle_btn(
            "json-fmt-4",
            "4sp",
            cx.listener(|this, _, window, cx| {
                let src = this.json_input.read(cx).value().to_string();
                if let Ok(res) = format_json(&src, 4, &this.prefs.limits) {
                    this.last_elapsed_us = Some(res.elapsed_us);
                    set_editor_text(&this.json_output, res.output, window, cx);
                }
                cx.notify();
            }),
        ))
        .child(subtle_btn(
            "json-minify",
            "Minify",
            cx.listener(|this, _, window, cx| {
                let src = this.json_input.read(cx).value().to_string();
                match minify_json(&src, &this.prefs.limits) {
                    Ok(res) => {
                        this.last_elapsed_us = Some(res.elapsed_us);
                        set_editor_text(&this.json_output, res.output, window, cx);
                        this.status_message = format!(
                            "Minified to {} bytes",
                            this.json_output.read(cx).value().len()
                        );
                    }
                    Err(e) => set_editor_text(&this.json_output, e.to_string(), window, cx),
                }
                cx.notify();
            }),
        ))
        .child(subtle_btn(
            "json-open-graph",
            "Open in Graph",
            cx.listener(|this, _, _, cx| {
                let src = this.json_input.read(cx).value().to_string();
                this.rebuild_graph(&src, cx);
                this.open_tool(oxidekit_core::ToolId::JsonGraph, cx);
            }),
        ));

    let status_banner = if val_report.valid {
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .flex_wrap()
            .child(badge(
                format!("Valid {}", val_report.root_type),
                palette.success,
                palette.bg_elevated,
            ))
            .child(badge(
                format!("{} nodes", val_report.node_count),
                palette.text_secondary,
                palette.bg_elevated,
            ))
            .child(badge(
                format!("depth {}", val_report.max_depth),
                palette.text_secondary,
                palette.bg_elevated,
            ))
            .when(!val_report.large_integers.is_empty(), |el| {
                el.child(badge(
                    format!(
                        "{} large int(s) > 2^53 preserved",
                        val_report.large_integers.len()
                    ),
                    palette.warning,
                    palette.bg_elevated,
                ))
            })
            .into_any_element()
    } else {
        banner(
            format!(
                "Invalid JSON{}: {}",
                val_report
                    .line
                    .map(|l| format!(" (line {}, col {})", l, val_report.column.unwrap_or(1)))
                    .unwrap_or_default(),
                val_report.error.unwrap_or_default()
            ),
            palette.danger,
            palette,
        )
        .into_any_element()
    };

    let workspace =
        match app.json_mode {
            JsonSubMode::Format => div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(10.0))
                .child(code_pane(
                    "JSON Input",
                    format!("{} bytes", input.len()),
                    &app.json_input,
                    false,
                    palette,
                    None::<&str>,
                    None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>,
                    cx,
                ))
                .child(code_pane(
                    "Formatted Output",
                    "arbitrary precision",
                    &app.json_output,
                    true,
                    palette,
                    Some("json-copy"),
                    Some(cx.listener(|this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            this.json_output.read(cx).value().to_string(),
                        ));
                        this.status_message = "Copied formatted JSON".into();
                        cx.notify();
                    })),
                    cx,
                ))
                .into_any_element(),
            JsonSubMode::Tree => {
                let tree_el = match oxidekit_json::parse_json(&input, &app.prefs.limits) {
                    Ok(val) => {
                        let (rows, truncated) = build_visible_tree(&val, &app.json_expanded, 400);
                        div()
                            .id("json-tree-scroll")
                            .flex_1()
                            .overflow_y_scroll()
                            .p(px(8.0))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(palette.border)
                            .bg(palette.bg_input)
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .children(rows.into_iter().enumerate().map(|(idx, row)| {
                                let path_clone = row.path.clone();
                                let expandable = row.child_count > 0;
                                let is_exp =
                                    row.depth == 0 || app.json_expanded.contains(&row.path);
                                div()
                                    .id(("jtree", idx))
                                    .cursor_pointer()
                                    .pl(px(8.0 + row.depth as f32 * 16.0))
                                    .pr(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(3.0))
                                    .hover(|s| s.bg(palette.bg_hover))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .font_family(mono.clone())
                                    .text_size(px(12.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if expandable && !this.json_expanded.remove(&path_clone) {
                                            this.json_expanded.insert(path_clone.clone());
                                        }
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            path_clone.clone(),
                                        ));
                                        this.status_message = format!("Copied path: {path_clone}");
                                        cx.notify();
                                    }))
                                    .child(div().w(px(14.0)).text_color(palette.accent).child(
                                        if expandable {
                                            if is_exp { "v" } else { ">" }
                                        } else {
                                            " "
                                        },
                                    ))
                                    .child(div().text_color(palette.accent).child(row.key))
                                    .child(
                                        div()
                                            .text_color(palette.text_primary)
                                            .child(row.value_preview),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(palette.text_muted)
                                            .child(row.kind),
                                    )
                            }))
                            .when(truncated, |el| {
                                el.child(banner(
                                    "Tree display capped at 400 visible rows for responsiveness.",
                                    palette.warning,
                                    palette,
                                ))
                            })
                            .into_any_element()
                    }
                    Err(e) => banner(e.to_string(), palette.danger, palette).into_any_element(),
                };
                div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(10.0))
                .child(code_pane(
                    "JSON Input",
                    "source",
                    &app.json_input,
                    false,
                    palette,
                    None::<&str>,
                    None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>,
                    cx,
                ))
                .child(tree_el)
                .into_any_element()
            }
            JsonSubMode::JsonPath => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_end()
                        .gap(px(8.0))
                        .child(div().flex_1().child(labeled_input(
                            "JSONPath Expression",
                            &app.json_path_expr,
                            palette,
                        )))
                        .child(primary_btn(
                            "jsonpath-run",
                            "Run Query",
                            cx.listener(|this, _, window, cx| {
                                let src = this.json_input.read(cx).value().to_string();
                                let expr = this.json_path_expr.read(cx).value().to_string();
                                match query_jsonpath(&src, &expr, &this.prefs.limits) {
                                    Ok(out) => set_editor_text(&this.json_output, out, window, cx),
                                    Err(e) => set_editor_text(
                                        &this.json_output,
                                        e.to_string(),
                                        window,
                                        cx,
                                    ),
                                }
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .gap(px(10.0))
                        .child(code_pane(
                            "JSON Input",
                            "source",
                            &app.json_input,
                            false,
                            palette,
                            None::<&str>,
                            None::<
                                fn(
                                    &gpui_kit::ClickEvent,
                                    &mut gpui_kit::Window,
                                    &mut gpui_kit::App,
                                ),
                            >,
                            cx,
                        ))
                        .child(code_pane(
                            "Query Matches",
                            "JSONPath",
                            &app.json_output,
                            true,
                            palette,
                            None::<&str>,
                            None::<
                                fn(
                                    &gpui_kit::ClickEvent,
                                    &mut gpui_kit::Window,
                                    &mut gpui_kit::App,
                                ),
                            >,
                            cx,
                        )),
                )
                .into_any_element(),
            JsonSubMode::Schema => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(primary_btn(
                    "schema-run",
                    "Validate Against Schema (Offline)",
                    cx.listener(|this, _, window, cx| {
                        let src = this.json_input.read(cx).value().to_string();
                        let schema = this.json_schema_input.read(cx).value().to_string();
                        match validate_json_schema(&src, &schema, &this.prefs.limits) {
                            Ok(issues) if issues.is_empty() => {
                                set_editor_text(
                                    &this.json_output,
                                    "Schema validation passed with 0 errors.",
                                    window,
                                    cx,
                                );
                                this.status_message = "JSON matches schema".into();
                            }
                            Ok(issues) => {
                                let report = issues
                                    .iter()
                                    .map(|i| format!("{}: {}", i.instance_path, i.message))
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                set_editor_text(&this.json_output, report, window, cx);
                                this.status_message = format!("{} schema error(s)", issues.len());
                            }
                            Err(e) => set_editor_text(&this.json_output, e.to_string(), window, cx),
                        }
                        cx.notify();
                    }),
                ))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .gap(px(10.0))
                        .child(code_pane(
                            "JSON Instance",
                            "document",
                            &app.json_input,
                            false,
                            palette,
                            None::<&str>,
                            None::<
                                fn(
                                    &gpui_kit::ClickEvent,
                                    &mut gpui_kit::Window,
                                    &mut gpui_kit::App,
                                ),
                            >,
                            cx,
                        ))
                        .child(code_pane(
                            "JSON Schema",
                            "no external $ref",
                            &app.json_schema_input,
                            false,
                            palette,
                            None::<&str>,
                            None::<
                                fn(
                                    &gpui_kit::ClickEvent,
                                    &mut gpui_kit::Window,
                                    &mut gpui_kit::App,
                                ),
                            >,
                            cx,
                        ))
                        .child(code_pane(
                            "Validation Report",
                            "offline",
                            &app.json_output,
                            true,
                            palette,
                            None::<&str>,
                            None::<
                                fn(
                                    &gpui_kit::ClickEvent,
                                    &mut gpui_kit::Window,
                                    &mut gpui_kit::App,
                                ),
                            >,
                            cx,
                        )),
                )
                .into_any_element(),
        };

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header(
            "JSON Formatter & Validator",
            "Format, minify, validate, explore lazy trees, query JSONPath, and validate JSON Schema offline.",
            palette,
        ))
        .child(sub_tabs)
        .child(status_banner)
        .child(workspace)
        .child(div().text_size(px(10.5)).text_color(palette.text_muted).child(NUMERIC_LIMITATION_NOTE))
}

pub fn render_base64_tool(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mut variant_bar = div().flex().items_center().gap(px(6.0)).flex_wrap();
    for (idx, v) in Base64Variant::ALL.iter().copied().enumerate() {
        variant_bar = variant_bar.child(tab_chip(
            ("b64-var", idx),
            v.label(),
            app.b64_variant == v,
            palette,
            cx.listener(move |t, _, _, cx| {
                t.b64_variant = v;
                cx.notify();
            }),
        ));
    }
    variant_bar = variant_bar
        .child(primary_btn(
            "b64-enc",
            "Encode",
            cx.listener(|this, _, window, cx| {
                let src = this.b64_input.read(cx).value().to_string();
                let out = base64_encode(src.as_bytes(), this.b64_variant);
                set_editor_text(&this.b64_output, out, window, cx);
                this.status_message = "Encoded Base64".into();
                cx.notify();
            }),
        ))
        .child(subtle_btn(
            "b64-dec",
            "Decode",
            cx.listener(|this, _, window, cx| {
                let src = this.b64_input.read(cx).value().to_string();
                match base64_decode_report(&src, this.b64_variant) {
                    Ok(rep) => {
                        set_editor_text(&this.b64_output, rep.text, window, cx);
                        this.status_message = format!(
                            "Decoded {} bytes (UTF-8 valid: {})",
                            rep.bytes.len(),
                            rep.utf8_valid
                        );
                    }
                    Err(e) => {
                        set_editor_text(&this.b64_output, e.to_string(), window, cx);
                        this.status_message = e.to_string();
                    }
                }
                cx.notify();
            }),
        ));

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header(
            "Base64 Encoder & Decoder",
            "Standard and URL-safe Base64 encoding/decoding with UTF-8 inspection.",
            palette,
        ))
        .child(variant_bar)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(10.0))
                .child(code_pane(
                    "Input",
                    "text or Base64",
                    &app.b64_input,
                    false,
                    palette,
                    None::<&str>,
                    None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>,
                    cx,
                ))
                .child(code_pane(
                    "Output",
                    app.b64_variant.label(),
                    &app.b64_output,
                    true,
                    palette,
                    Some("b64-copy"),
                    Some(cx.listener(|this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            this.b64_output.read(cx).value().to_string(),
                        ));
                        this.status_message = "Copied Base64 output".into();
                        cx.notify();
                    })),
                    cx,
                )),
        )
}

pub fn render_jwt_tool(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let token = app.jwt_input.read(cx).value().to_string();
    let secret = app.jwt_secret.read(cx).value().to_string();
    let inspected = if token.trim().is_empty() {
        None
    } else if app.jwt_verify_attempted && !secret.is_empty() {
        Some(jwt::verify_jwt_signature(&token, &secret, true))
    } else {
        Some(jwt::inspect_jwt(&token))
    };

    div()
        .id("jwt-scroll")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header(
            "JWT Inspector",
            "Decode headers, claims, and timestamps locally. Tokens and verification keys are never transmitted or saved.",
            palette,
        ))
        .child(
            div()
                .flex()
                .items_end()
                .gap(px(8.0))
                .flex_wrap()
                .child(div().flex_1().min_w(px(260.0)).child(labeled_input("Optional Secret or PEM Public Key (never stored)", &app.jwt_secret, palette)))
                .child(primary_btn("jwt-decode", "Decode Only", cx.listener(|this, _, _, cx| {
                    this.jwt_verify_attempted = false;
                    this.status_message = "JWT decoded locally (NOT verified)".into();
                    cx.notify();
                })))
                .child(subtle_btn("jwt-verify", "Verify Signature", cx.listener(|this, _, _, cx| {
                    this.jwt_verify_attempted = true;
                    this.status_message = "JWT signature verification executed locally".into();
                    cx.notify();
                }))),
        )
        .child(div().h(px(110.0)).child(code_pane("JWT Token", "sensitive: not saved", &app.jwt_input, false, palette, None::<&str>, None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>, cx)))
        .when_some(inspected, |el, res| match res {
            Ok(info) => {
                let status_banner = match &info.verification {
                    jwt::VerificationStatus::NotVerified => banner(
                        "NOT VERIFIED: Header and payload were only decoded. Treat all claims as untrusted until verified with a secret or public key.",
                        palette.warning,
                        palette,
                    ),
                    jwt::VerificationStatus::Verified { algorithm } => banner(
                        format!("SIGNATURE VERIFIED ({algorithm}) locally using supplied verification material."),
                        palette.success,
                        palette,
                    ),
                    jwt::VerificationStatus::Failed { reason } => banner(
                        format!("VERIFICATION FAILED: {reason}"),
                        palette.danger,
                        palette,
                    ),
                };
                el.child(status_banner)
                    .child(
                        div()
                            .flex()
                            .gap(px(10.0))
                            .child(card(palette).flex_1().child(section_title(format!("HEADER (alg: {})", info.algorithm), palette)).child(div().font_family(mono.clone()).text_size(px(12.0)).text_color(palette.text_primary).child(info.header_json)))
                            .child(card(palette).flex_1().child(section_title("PAYLOAD CLAIMS", palette)).child(div().font_family(mono.clone()).text_size(px(12.0)).text_color(palette.text_primary).child(info.payload_json))),
                    )
                    .when(!info.timestamps.is_empty(), |e| {
                        e.child(
                            card(palette)
                                .child(section_title("CLAIM TIMESTAMPS", palette))
                                .children(info.timestamps.into_iter().map(|t| {
                                    kv_row(
                                        format!("{} ({})", t.claim, t.unix_seconds),
                                        format!("{}  [{}]", t.iso_utc, t.status),
                                        palette,
                                        mono.clone(),
                                    )
                                })),
                        )
                    })
            }
            Err(e) => el.child(banner(e.to_string(), palette.danger, palette)),
        })
}

pub fn render_regex_tool(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let pat = app.regex_pattern.read(cx).value().to_string();
    let rep = app.regex_replace.read(cx).value().to_string();
    let text = app.regex_input.read(cx).value().to_string();
    let eval = if pat.is_empty() {
        None
    } else {
        Some(evaluate_regex(
            &pat,
            &text,
            if rep.is_empty() {
                None
            } else {
                Some(rep.as_str())
            },
            &app.regex_flags,
            &app.prefs.limits,
        ))
    };

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header(
            "Regex Playground",
            "Linear-time Rust regex engine with capture groups, positions, search & replace, and mmap file search.",
            palette,
        ))
        .child(
            div()
                .flex()
                .items_end()
                .gap(px(8.0))
                .flex_wrap()
                .child(div().flex_1().min_w(px(220.0)).child(labeled_input("Pattern", &app.regex_pattern, palette)))
                .child(div().w(px(220.0)).child(labeled_input("Replace (optional)", &app.regex_replace, palette)))
                .child(Checkbox::new("rx-i").label("Case-insensitive (i)").checked(app.regex_flags.case_insensitive).on_change(cx.listener(|t, c: &bool, _, cx| { t.regex_flags.case_insensitive = *c; cx.notify(); })))
                .child(Checkbox::new("rx-m").label("Multiline (m)").checked(app.regex_flags.multi_line).on_change(cx.listener(|t, c: &bool, _, cx| { t.regex_flags.multi_line = *c; cx.notify(); })))
                .child(Checkbox::new("rx-s").label("Dotall (s)").checked(app.regex_flags.dot_matches_new_line).on_change(cx.listener(|t, c: &bool, _, cx| { t.regex_flags.dot_matches_new_line = *c; cx.notify(); })))
                .child(subtle_btn("rx-file", "Search sample.jsonl", cx.listener(|this, _, _, cx| {
                    let pat = this.regex_pattern.read(cx).value().to_string();
                    match search_file_mmap(std::path::Path::new("fixtures/sample.jsonl"), &pat, &this.regex_flags, 100, &this.prefs.limits, &CancellationToken::new()) {
                        Ok(res) => {
                            this.status_message = format!("File search: {} matches in {} lines ({})", res.matches.len(), res.lines_scanned, format_duration_us(res.elapsed_us));
                            this.last_elapsed_us = Some(res.elapsed_us);
                        }
                        Err(e) => this.status_message = e.to_string(),
                    }
                    cx.notify();
                }))),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(10.0))
                .child(code_pane("Test Input", format!("{} bytes", text.len()), &app.regex_input, false, palette, None::<&str>, None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>, cx))
                .child(
                    card(palette)
                        .flex_1()
                        .overflow_hidden()
                        .child(match eval {
                            Some(Ok(ev)) => div()
                                .id("rx-matches")
                                .flex_1()
                                .overflow_y_scroll()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(8.0))
                                        .child(badge(format!("{} match(es)", ev.total_matches_found), palette.success, palette.bg_elevated))
                                        .child(badge(format_duration_us(ev.elapsed_us), palette.accent, palette.accent_soft)),
                                )
                                .when_some(ev.replaced, |el, r| {
                                    el.child(card(palette).child(section_title("REPLACED OUTPUT", palette)).child(div().font_family(mono.clone()).text_size(px(11.5)).text_color(palette.text_primary).child(r)))
                                })
                                .children(ev.matches.into_iter().take(60).map(|m| {
                                    let grp_summary = m
                                        .groups
                                        .iter()
                                        .map(|g| format!("{}={:?}", g.name.as_deref().unwrap_or(&format!("${}", g.index)), g.text))
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    div()
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded(px(4.0))
                                        .bg(palette.bg_elevated)
                                        .font_family(mono.clone())
                                        .text_size(px(11.5))
                                        .child(format!("#{} L{}:C{} [{}..{}]  {:?}  {}", m.index + 1, m.line, m.column, m.start, m.end, m.text, grp_summary))
                                }))
                                .into_any_element(),
                            Some(Err(e)) => banner(e.to_string(), palette.danger, palette).into_any_element(),
                            None => div().text_size(px(12.0)).text_color(palette.text_muted).child("Enter a regex pattern.").into_any_element(),
                        }),
                ),
        )
        .child(div().text_size(px(10.5)).text_color(palette.text_muted).child(ENGINE_LIMITATIONS_NOTE))
}

pub fn render_diff_tool(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let left = app.diff_left.read(cx).value().to_string();
    let right = app.diff_right.read(cx).value().to_string();

    let modes = div()
        .flex()
        .gap(px(6.0))
        .flex_wrap()
        .child(tab_chip(
            "diff-u",
            "Unified",
            app.diff_mode == DiffMode::Unified,
            palette,
            cx.listener(|t, _, _, cx| {
                t.diff_mode = DiffMode::Unified;
                cx.notify();
            }),
        ))
        .child(tab_chip(
            "diff-sbs",
            "Side-by-Side",
            app.diff_mode == DiffMode::SideBySide,
            palette,
            cx.listener(|t, _, _, cx| {
                t.diff_mode = DiffMode::SideBySide;
                cx.notify();
            }),
        ))
        .child(tab_chip(
            "diff-json",
            "JSON Structural",
            app.diff_mode == DiffMode::JsonStructural,
            palette,
            cx.listener(|t, _, _, cx| {
                t.diff_mode = DiffMode::JsonStructural;
                cx.notify();
            }),
        ))
        .child(tab_chip(
            "diff-yaml",
            "YAML Structural",
            app.diff_mode == DiffMode::YamlStructural,
            palette,
            cx.listener(|t, _, _, cx| {
                t.diff_mode = DiffMode::YamlStructural;
                cx.notify();
            }),
        ));

    let result_el = match app.diff_mode {
        DiffMode::JsonStructural => match diff_json_structural(&left, &right, &app.prefs.limits) {
            Ok(ch) => card(palette)
                .child(section_title(
                    format!("JSON STRUCTURAL DIFF ({} changes)", ch.len()),
                    palette,
                ))
                .child(
                    div()
                        .id("diff-struct-scroll")
                        .overflow_y_scroll()
                        .max_h(px(260.0))
                        .font_family(mono.clone())
                        .text_size(px(12.0))
                        .child(format_structural_report(&ch)),
                )
                .into_any_element(),
            Err(e) => banner(e.to_string(), palette.danger, palette).into_any_element(),
        },
        DiffMode::YamlStructural => match diff_yaml_structural(&left, &right, &app.prefs.limits) {
            Ok(ch) => card(palette)
                .child(section_title(
                    format!("YAML STRUCTURAL DIFF ({} changes)", ch.len()),
                    palette,
                ))
                .child(
                    div()
                        .id("diff-yaml-scroll")
                        .overflow_y_scroll()
                        .max_h(px(260.0))
                        .font_family(mono.clone())
                        .text_size(px(12.0))
                        .child(format_structural_report(&ch)),
                )
                .into_any_element(),
            Err(e) => banner(e.to_string(), palette.danger, palette).into_any_element(),
        },
        DiffMode::Unified => {
            let res = diff_text(&left, &right, 3);
            card(palette)
                .max_h(px(280.0))
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(badge(
                            format!("+{}", res.added),
                            palette.success,
                            palette.bg_elevated,
                        ))
                        .child(badge(
                            format!("-{}", res.removed),
                            palette.danger,
                            palette.bg_elevated,
                        ))
                        .child(badge(
                            format!("={} unchanged", res.unchanged),
                            palette.text_muted,
                            palette.bg_elevated,
                        ))
                        .child(badge(
                            format_duration_us(res.elapsed_us),
                            palette.accent,
                            palette.accent_soft,
                        )),
                )
                .child(
                    div()
                        .id("diff-u-scroll")
                        .flex_1()
                        .overflow_y_scroll()
                        .font_family(mono.clone())
                        .text_size(px(11.5))
                        .children(res.lines.into_iter().take(250).map(|l| {
                            let (bg, prefix, color) = match l.kind {
                                DiffLineKind::Insert => (palette.diff_add_bg, "+", palette.success),
                                DiffLineKind::Delete => (palette.diff_del_bg, "-", palette.danger),
                                DiffLineKind::Equal => {
                                    (palette.bg_input, " ", palette.text_secondary)
                                }
                            };
                            div()
                                .px(px(6.0))
                                .py(px(1.5))
                                .bg(bg)
                                .text_color(color)
                                .child(format!("{prefix} {}", l.content))
                        })),
                )
                .into_any_element()
        }
        DiffMode::SideBySide => {
            let res = diff_text(&left, &right, 3);
            card(palette)
                .max_h(px(280.0))
                .child(
                    div()
                        .id("diff-sbs-scroll")
                        .flex_1()
                        .overflow_y_scroll()
                        .font_family(mono.clone())
                        .text_size(px(11.5))
                        .children(res.side_by_side.into_iter().take(200).map(|row| {
                            div()
                                .flex()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .px(px(6.0))
                                        .py(px(1.5))
                                        .bg(if row.left_kind == DiffLineKind::Delete {
                                            palette.diff_del_bg
                                        } else {
                                            palette.bg_input
                                        })
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .child(row.left_text),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .px(px(6.0))
                                        .py(px(1.5))
                                        .bg(if row.right_kind == DiffLineKind::Insert {
                                            palette.diff_add_bg
                                        } else {
                                            palette.bg_input
                                        })
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .child(row.right_text),
                                )
                        })),
                )
                .into_any_element()
        }
    };

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header("Text & Structural Diff", "Line, unified patch, side-by-side, and order-independent JSON/YAML structural comparison.", palette))
        .child(modes)
        .child(
            div()
                .flex_1()
                .min_h(px(150.0))
                .flex()
                .gap(px(10.0))
                .child(code_pane("Before (Left)", format!("{} bytes", left.len()), &app.diff_left, false, palette, None::<&str>, None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>, cx))
                .child(code_pane("After (Right)", format!("{} bytes", right.len()), &app.diff_right, false, palette, None::<&str>, None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>, cx)),
        )
        .child(result_el)
}

pub fn render_uuid_tool(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header(
            "UUID & Secret Generator",
            "Generate UUID v4/v7 batches and CSPRNG passwords offline (never saved to history).",
            palette,
        ))
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .flex_wrap()
                .child(tab_chip(
                    "uuid-v4",
                    "UUID v4",
                    app.uuid_version == UuidVersion::V4,
                    palette,
                    cx.listener(|t, _, _, cx| {
                        t.uuid_version = UuidVersion::V4;
                        cx.notify();
                    }),
                ))
                .child(tab_chip(
                    "uuid-v7",
                    "UUID v7 (sortable)",
                    app.uuid_version == UuidVersion::V7,
                    palette,
                    cx.listener(|t, _, _, cx| {
                        t.uuid_version = UuidVersion::V7;
                        cx.notify();
                    }),
                ))
                .child(
                    Checkbox::new("uuid-upper")
                        .label("Uppercase")
                        .checked(app.uuid_upper)
                        .on_change(cx.listener(|t, c: &bool, _, cx| {
                            t.uuid_upper = *c;
                            cx.notify();
                        })),
                )
                .child(
                    Checkbox::new("uuid-hyphens")
                        .label("Hyphens")
                        .checked(app.uuid_hyphens)
                        .on_change(cx.listener(|t, c: &bool, _, cx| {
                            t.uuid_hyphens = *c;
                            cx.notify();
                        })),
                )
                .child(
                    Checkbox::new("uuid-urn")
                        .label("URN")
                        .checked(app.uuid_urn)
                        .on_change(cx.listener(|t, c: &bool, _, cx| {
                            t.uuid_urn = *c;
                            cx.notify();
                        })),
                )
                .child(primary_btn(
                    "uuid-gen-5",
                    "Generate 5 UUIDs",
                    cx.listener(|this, _, _, cx| {
                        this.uuid_results = generate_uuids(UuidOptions {
                            version: this.uuid_version,
                            count: 5,
                            uppercase: this.uuid_upper,
                            hyphens: this.uuid_hyphens,
                            urn: this.uuid_urn,
                        });
                        cx.notify();
                    }),
                ))
                .child(subtle_btn(
                    "uuid-gen-20",
                    "Generate 20",
                    cx.listener(|this, _, _, cx| {
                        this.uuid_results = generate_uuids(UuidOptions {
                            version: this.uuid_version,
                            count: 20,
                            uppercase: this.uuid_upper,
                            hyphens: this.uuid_hyphens,
                            urn: this.uuid_urn,
                        });
                        cx.notify();
                    }),
                ))
                .child(subtle_btn(
                    "pw-gen",
                    "Generate Password (28ch)",
                    cx.listener(|this, _, _, cx| {
                        if let Ok(pw) = generate_password(PasswordOptions {
                            length: 28,
                            ..Default::default()
                        }) {
                            this.generated_password = pw;
                        }
                        cx.notify();
                    }),
                )),
        )
        .child(
            card(palette)
                .child(section_title("GENERATED UUIDS", palette))
                .children(app.uuid_results.iter().enumerate().map(|(i, id)| {
                    let s = id.clone();
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .py(px(3.0))
                        .border_b_1()
                        .border_color(palette.border.opacity(0.4))
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(12.5))
                                .text_color(palette.text_primary)
                                .child(id.clone()),
                        )
                        .child(subtle_btn(
                            ("uuid-cp", i),
                            "Copy",
                            cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(s.clone()));
                                this.status_message = "Copied UUID".into();
                                cx.notify();
                            }),
                        ))
                })),
        )
        .child(
            card(palette)
                .child(section_title("CSPRNG PASSWORD (NEVER STORED)", palette))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .font_family(mono)
                                .text_size(px(13.0))
                                .text_color(palette.accent)
                                .child(app.generated_password.clone()),
                        )
                        .child(subtle_btn(
                            "pw-cp",
                            "Copy Password",
                            cx.listener(|this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    this.generated_password.clone(),
                                ));
                                this.status_message = "Copied password".into();
                                cx.notify();
                            }),
                        )),
                ),
        )
}

pub fn render_hash_tool(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let input = app.hash_input.read(cx).value().to_string();
    let hmac_key = app.hmac_key.read(cx).value().to_string();
    let expected = app.hash_expected.read(cx).value().to_string();
    let report = hash_all_bytes(input.as_bytes());
    let hmac_out = if hmac_key.is_empty() {
        None
    } else {
        hmac_sha256(hmac_key.as_bytes(), input.as_bytes()).ok()
    };
    let matches_any = if expected.trim().is_empty() {
        None
    } else {
        Some(
            constant_time_hex_eq(&expected, &report.blake3)
                || constant_time_hex_eq(&expected, &report.sha256)
                || constant_time_hex_eq(&expected, &report.sha512)
                || constant_time_hex_eq(&expected, &report.sha1)
                || constant_time_hex_eq(&expected, &report.md5),
        )
    };

    div()
        .id("hash-scroll")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header("Hash & Checksum Generator", "BLAKE3, SHA-256, SHA-512, HMAC, constant-time verification, and streaming file checksums.", palette))
        .child(
            div()
                .flex()
                .items_end()
                .gap(px(8.0))
                .flex_wrap()
                .child(div().flex_1().min_w(px(220.0)).child(labeled_input("HMAC-SHA256 Key (optional, never saved)", &app.hmac_key, palette)))
                .child(div().flex_1().min_w(px(220.0)).child(labeled_input("Expected Checksum (constant-time compare)", &app.hash_expected, palette)))
                .child(subtle_btn("hash-sample-file", "Hash sample.json", cx.listener(|this, _, _, cx| {
                    match hash_file_streaming(std::path::Path::new("fixtures/sample.json"), HashAlgorithm::Blake3, &CancellationToken::new()) {
                        Ok(d) => this.status_message = format!("BLAKE3(fixtures/sample.json) = {d}"),
                        Err(e) => this.status_message = e.to_string(),
                    }
                    cx.notify();
                }))),
        )
        .child(div().h(px(120.0)).child(code_pane("Input Text", format!("{} bytes", input.len()), &app.hash_input, false, palette, None::<&str>, None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>, cx)))
        .when_some(matches_any, |el, ok| {
            el.child(banner(
                if ok { "CHECKSUM MATCHED (constant-time comparison)" } else { "CHECKSUM MISMATCH" },
                if ok { palette.success } else { palette.danger },
                palette,
            ))
        })
        .child(
            card(palette)
                .child(section_title("MODERN CRYPTOGRAPHIC DIGESTS", palette))
                .child(kv_row("BLAKE3", report.blake3, palette, mono.clone()))
                .child(kv_row("SHA-256", report.sha256, palette, mono.clone()))
                .child(kv_row("SHA-512", report.sha512, palette, mono.clone()))
                .when_some(hmac_out, |el, mac| el.child(kv_row("HMAC-SHA256", mac, palette, mono.clone()))),
        )
        .child(
            card(palette)
                .child(section_title("LEGACY CHECKSUMS (NON-SECURITY COMPATIBILITY ONLY)", palette))
                .child(banner(LEGACY_HASH_WARNING, palette.warning, palette))
                .child(kv_row("SHA-1 (legacy)", report.sha1, palette, mono.clone()))
                .child(kv_row("MD5 (legacy)", report.md5, palette, mono)),
        )
}

pub fn render_timestamp_tool(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let ts_raw = app.ts_input.read(cx).value().to_string();
    let tz_raw = app.ts_timezone.read(cx).value().to_string();
    let cron_raw = app.cron_input.read(cx).value().to_string();
    let ts_res = convert_timestamp(&ts_raw, &tz_raw);
    let cron_res = preview_cron(&cron_raw, 5);
    let dur_res = ts_raw
        .trim()
        .parse::<f64>()
        .ok()
        .and_then(|s| format_duration_breakdown(s.abs().min(1e12)).ok());

    div()
        .id("ts-scroll")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header("Timestamp & Cron Converter", "Unix s/ms/ns, ISO 8601, IANA timezones, duration breakdown, and upcoming cron executions.", palette))
        .child(
            div()
                .flex()
                .items_end()
                .gap(px(8.0))
                .flex_wrap()
                .child(div().w(px(280.0)).child(labeled_input("Timestamp / ISO 8601 / 'now'", &app.ts_input, palette)))
                .child(div().w(px(200.0)).child(labeled_input("IANA Timezone", &app.ts_timezone, palette)))
                .child(primary_btn("ts-now", "Use Now", cx.listener(|this, _, window, cx| {
                    let now = chrono::Utc::now().timestamp().to_string();
                    oxidekit_editor::set_input_text(&this.ts_input, now, window, cx);
                    cx.notify();
                }))),
        )
        .child(match ts_res {
            Ok(t) => card(palette)
                .child(section_title("CONVERTED TIMESTAMP", palette))
                .child(kv_row("ISO 8601 (UTC)", t.iso_utc, palette, mono.clone()))
                .child(kv_row(format!("Local ({})", t.target_tz), t.target_tz_formatted, palette, mono.clone()))
                .child(kv_row("RFC 2822", t.rfc2822_utc, palette, mono.clone()))
                .child(kv_row("Unix seconds", t.unix_seconds.to_string(), palette, mono.clone()))
                .child(kv_row("Unix millis", t.unix_millis.to_string(), palette, mono.clone()))
                .child(kv_row("Unix nanos", t.unix_nanos.to_string(), palette, mono.clone()))
                .when_some(dur_res, |el, d| el.child(kv_row("As duration", d, palette, mono.clone())))
                .into_any_element(),
            Err(e) => banner(e.to_string(), palette.danger, palette).into_any_element(),
        })
        .child(
            card(palette)
                .child(section_title("CRON EXPRESSION PREVIEW", palette))
                .child(div().w(px(280.0)).child(labeled_input("5-, 6-, or 7-field Cron", &app.cron_input, palette)))
                .child(match cron_res {
                    Ok(c) => div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().text_size(px(11.5)).text_color(palette.text_secondary).child(c.explanation))
                        .children(c.upcoming_utc.into_iter().enumerate().map(|(i, dt)| {
                            kv_row(format!("Next #{}", i + 1), dt, palette, mono.clone())
                        }))
                        .into_any_element(),
                    Err(e) => banner(e.to_string(), palette.warning, palette).into_any_element(),
                }),
        )
}

pub fn render_format_converter(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mut from_bar = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(section_title("FROM:", palette));
    for (i, fmt) in ConvertFormat::ALL.iter().copied().enumerate() {
        from_bar = from_bar.child(tab_chip(
            ("cv-f", i),
            fmt.label(),
            app.convert_from == fmt,
            palette,
            cx.listener(move |t, _, _, cx| {
                t.convert_from = fmt;
                cx.notify();
            }),
        ));
    }
    let mut to_bar = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(section_title("TO:", palette));
    for (i, fmt) in ConvertFormat::ALL.iter().copied().enumerate() {
        to_bar = to_bar.child(tab_chip(
            ("cv-t", i),
            fmt.label(),
            app.convert_to == fmt,
            palette,
            cx.listener(move |t, _, _, cx| {
                t.convert_to = fmt;
                cx.notify();
            }),
        ));
    }

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header(
            "YAML / JSON / TOML / XML / CSV / SQL Converter",
            "Pure-Rust conversions with explicit lossiness and precision warnings.",
            palette,
        ))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .flex_wrap()
                .child(from_bar)
                .child(to_bar)
                .child(primary_btn(
                    "cv-run",
                    "Convert",
                    cx.listener(|this, _, window, cx| {
                        let src = this.convert_input.read(cx).value().to_string();
                        if this.convert_from == ConvertFormat::Sql
                            || this.convert_to == ConvertFormat::Sql
                        {
                            let formatted = oxidekit_data::sql::format_sql(&src, 2, true);
                            let inspect = oxidekit_data::sql::inspect_sql(&src);
                            this.convert_warnings = inspect.warnings;
                            set_editor_text(&this.convert_output, formatted, window, cx);
                            this.status_message =
                                format!("SQL formatted ({})", inspect.statement_kind);
                            cx.notify();
                            return;
                        }
                        let mid = match this.convert_from {
                            ConvertFormat::Json => Ok(oxidekit_json::convert::ConversionResult {
                                output: src,
                                warnings: Vec::new(),
                            }),
                            ConvertFormat::Yaml => yaml_to_json(&src, &this.prefs.limits),
                            ConvertFormat::Toml => toml_to_json(&src, &this.prefs.limits),
                            ConvertFormat::Xml => xml_to_json(&src, &this.prefs.limits),
                            ConvertFormat::Csv => csv_to_json(&src, &this.prefs.limits),
                            ConvertFormat::Sql => unreachable!(),
                        };
                        match mid {
                            Ok(m) => {
                                let res = match this.convert_to {
                                    ConvertFormat::Json => {
                                        format_json(&m.output, 2, &this.prefs.limits).map(|f| {
                                            oxidekit_json::convert::ConversionResult {
                                                output: f.output,
                                                warnings: Vec::new(),
                                            }
                                        })
                                    }
                                    ConvertFormat::Yaml => {
                                        json_to_yaml(&m.output, &this.prefs.limits)
                                    }
                                    ConvertFormat::Toml => {
                                        json_to_toml(&m.output, &this.prefs.limits)
                                    }
                                    ConvertFormat::Xml => {
                                        json_to_xml(&m.output, &this.prefs.limits)
                                    }
                                    ConvertFormat::Csv => {
                                        json_to_csv(&m.output, &this.prefs.limits)
                                    }
                                    ConvertFormat::Sql => unreachable!(),
                                };
                                match res {
                                    Ok(final_r) => {
                                        let mut warns = m.warnings;
                                        warns.extend(final_r.warnings);
                                        this.convert_warnings = warns;
                                        set_editor_text(
                                            &this.convert_output,
                                            final_r.output,
                                            window,
                                            cx,
                                        );
                                        this.status_message = format!(
                                            "Converted {} -> {}",
                                            this.convert_from.label(),
                                            this.convert_to.label()
                                        );
                                    }
                                    Err(e) => {
                                        this.convert_warnings.clear();
                                        set_editor_text(
                                            &this.convert_output,
                                            e.to_string(),
                                            window,
                                            cx,
                                        );
                                    }
                                }
                            }
                            Err(e) => {
                                this.convert_warnings.clear();
                                set_editor_text(&this.convert_output, e.to_string(), window, cx);
                            }
                        }
                        cx.notify();
                    }),
                )),
        )
        .when(!app.convert_warnings.is_empty(), |el| {
            el.child(banner(
                format!("Lossiness notes: {}", app.convert_warnings.join(" | ")),
                palette.warning,
                palette,
            ))
        })
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(10.0))
                .child(code_pane(
                    "Source",
                    app.convert_from.label(),
                    &app.convert_input,
                    false,
                    palette,
                    None::<&str>,
                    None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>,
                    cx,
                ))
                .child(code_pane(
                    "Converted Output",
                    app.convert_to.label(),
                    &app.convert_output,
                    true,
                    palette,
                    Some("cv-copy"),
                    Some(cx.listener(|this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            this.convert_output.read(cx).value().to_string(),
                        ));
                        this.status_message = "Copied converted output".into();
                        cx.notify();
                    })),
                    cx,
                )),
        )
}

pub fn render_url_tool(
    app: &OxideKitApp,
    palette: OxidePalette,
    cx: &mut Context<OxideKitApp>,
) -> impl IntoElement {
    let mono = cx.theme().mono_font_family.clone();
    let src = app.url_input.read(cx).value().to_string();
    let params = extract_url_query_params(&src);

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(tool_header(
            "URL Encoder & Decoder",
            "Percent-encode/decode query components or paths and inspect query parameters.",
            palette,
        ))
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .flex_wrap()
                .child(primary_btn(
                    "url-enc-comp",
                    "Encode Component",
                    cx.listener(|this, _, window, cx| {
                        let s = this.url_input.read(cx).value().to_string();
                        set_editor_text(&this.url_output, url_encode_component(&s), window, cx);
                    }),
                ))
                .child(subtle_btn(
                    "url-enc-path",
                    "Encode (RFC 3986)",
                    cx.listener(|this, _, window, cx| {
                        let s = this.url_input.read(cx).value().to_string();
                        set_editor_text(&this.url_output, url_encode_path_like(&s), window, cx);
                    }),
                ))
                .child(subtle_btn(
                    "url-dec",
                    "Decode",
                    cx.listener(|this, _, window, cx| {
                        let s = this.url_input.read(cx).value().to_string();
                        match url_decode(&s, true) {
                            Ok(out) => set_editor_text(&this.url_output, out, window, cx),
                            Err(e) => set_editor_text(&this.url_output, e.to_string(), window, cx),
                        }
                    }),
                )),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(10.0))
                .child(code_pane(
                    "URL / Text Input",
                    "source",
                    &app.url_input,
                    false,
                    palette,
                    None::<&str>,
                    None::<fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App)>,
                    cx,
                ))
                .child(code_pane(
                    "Result",
                    "percent-encoded / decoded",
                    &app.url_output,
                    true,
                    palette,
                    Some("url-copy"),
                    Some(cx.listener(|this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            this.url_output.read(cx).value().to_string(),
                        ));
                        this.status_message = "Copied URL output".into();
                        cx.notify();
                    })),
                    cx,
                )),
        )
        .when(!params.is_empty(), |el| {
            el.child(
                card(palette)
                    .max_h(px(180.0))
                    .child(section_title(
                        format!("QUERY PARAMETERS ({})", params.len()),
                        palette,
                    ))
                    .child(
                        div().id("url-params-scroll").overflow_y_scroll().children(
                            params
                                .into_iter()
                                .map(|(k, v)| kv_row(k, v, palette, mono.clone())),
                        ),
                    ),
            )
        })
}
