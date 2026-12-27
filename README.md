# OxideKit

**The native developer toolbox, built for speed.**

OxideKit is an offline-first desktop developer toolbox and large structured data explorer written entirely in Rust with [GPUI](https://gpui.rs) and [GPUI Kit](https://gpui-kit.com).

> **Naming Notice:** The GitHub organization `github.com/oxidekit` already exists for **OxidePM** (a Rust process manager). Resolve any brand or crates.io naming overlap before public crate publication.

## Design Principles

- **Native GPU rendering:** Pure Rust + GPUI (Direct3D 11 on Windows, Metal on macOS, Vulkan on Linux). No Electron, no Tauri, no embedded browser/WebView, no JavaScript runtime.
- **Offline & private by default:** No accounts, no cloud services, no ads, no telemetry, no silent outbound requests, and no secret/sensitive input history retention by default.
- **Low-resource friendly:** Built to stay responsive on ordinary laptops with integrated graphics and 8 to 16 GB RAM.
- **Shared pure core:** Every utility lives in a GPUI-free crate consumed identically by the desktop app (`oxidekit-app`) and CLI (`oxidekit`).
- **Dual licensed:** `MIT OR Apache-2.0`.

## Implemented Utilities

### 10 MVP Tools

1. **JSON Formatter & Validator:** Pretty-print, minify, validate, depth guard, large-integer precision detection (`arbitrary_precision` + `preserve_order`), JSONPath queries, offline JSON Schema validation, lazy tree preview, and jump to JSON Graph.
2. **Base64 Encoder & Decoder:** Standard and URL-safe Base64 (padded and unpadded) with UTF-8 validity inspection.
3. **JWT Inspector:** Decode headers/payloads, inspect `iat`/`nbf`/`exp` timestamps, and optionally verify HS/RS/ES/EdDSA signatures locally with clear distinction between decoded and verified states.
4. **Regex Playground:** Linear-time Rust `regex` engine with match positions, indexed and named capture groups, search/replace, multiline/case flags, execution time, explicit engine limitations note, and mmap large-file regex search.
5. **Text & Structural Diff:** Unified patch, side-by-side diff, word diff, order-independent JSON/YAML structural diff, CSV row comparison, directory comparison, and streaming binary diff.
6. **UUID & Secret Generator:** UUID v4 and v7 batches (case/hyphen/URN formatting) and CSPRNG password generation.
7. **Hash & Checksum Generator:** BLAKE3, SHA-256, SHA-512, HMAC, streaming file checksums, constant-time comparison, plus legacy MD5/SHA-1 with explicit collision warnings.
8. **Timestamp & Cron Converter:** Unix seconds/milliseconds/nanoseconds, ISO 8601/RFC 2822, IANA timezone conversion, duration breakdown, and cron schedule preview.
9. **Format Converter:** JSON, YAML (pure-Rust `saphyr`), TOML, XML (safe `quick-xml`), CSV conversions with explicit lossiness notices, plus SQL formatting and inspection.
10. **URL Encoder & Decoder:** Percent-encoding/decoding and query parameter breakdown.

### Flagship & Extended Tools

- **Large Structured Data Explorer:** Memory-mapped file reader (`memmap2`), sparse 256-line checkpoint index, bounded LRU page cache, streaming cancellable search, filtered export, chunk viewer, and Apache Parquet / Arrow metadata and paginated batch inspection.
- **JSON Graph Visualizer:** GPUI-native pan/zoom node canvas with subtree collapse, viewport culling, search by key/path, JSONPath copy, SVG export, and PNG export (`resvg` + `tiny-skia`).
- **Transformation Pipelines:** Composable typed offline steps (`Base64 Decode -> JSONPath Filter -> CSV Convert`) with intermediate previews, TOML serialization, and CLI parity.
- **Encoding, Number & Text Suite:** HTML entities, hex, ASCII/Unicode codepoint inspector, UTF-8 validation, arbitrary-precision radix conversion, byte sizes, IEEE 754 bit visualization, case conversions, sort/dedup, whitespace normalization, line endings, and text statistics.
- **Network Specs (offline):** URL parser, MIME lookup, cURL command importer, and structural OpenAPI 3.x validator.

## Workspace Layout

```text
oxidekit/
├── Cargo.toml
├── crates/
│   ├── oxidekit-app/
│   ├── oxidekit-ui/
│   ├── oxidekit-core/
│   ├── oxidekit-theme/
│   ├── oxidekit-editor/
│   ├── oxidekit-json/
│   ├── oxidekit-encoding/
│   ├── oxidekit-regex/
│   ├── oxidekit-diff/
│   ├── oxidekit-data/
│   ├── oxidekit-crypto/
│   ├── oxidekit-generators/
│   ├── oxidekit-network/
│   ├── oxidekit-graph/
│   ├── oxidekit-storage/
│   └── oxidekit-cli/
├── assets/
├── benchmarks/
├── fixtures/
├── docs/
└── .github/workflows/
```

## Build & Run

### Windows Prerequisites

- Official upstream GPUI recommendation: Visual Studio Build Tools (Desktop development with C++) + `x86_64-pc-windows-msvc` + Windows 10/11 SDK.
- GNU alternative (MSYS2 UCRT64 + Windows SDK): ensure `C:\msys64\ucrt64\bin` is on `PATH` and set `GPUI_FXC_PATH` to `fxc.exe` from the Windows SDK when building `oxidekit-app` with `x86_64-pc-windows-gnu`.

### Common Commands

```bash
# Run pure-crate unit tests (no GPU or window required)
cargo test -p oxidekit-core -p oxidekit-json -p oxidekit-encoding -p oxidekit-regex -p oxidekit-diff -p oxidekit-crypto -p oxidekit-generators -p oxidekit-data -p oxidekit-network -p oxidekit-graph -p oxidekit-storage

# Run CLI examples
cargo run -p oxidekit-cli -- json format fixtures/sample.json
cargo run -p oxidekit-cli -- convert fixtures/sample.yaml --to json
cargo run -p oxidekit-cli -- hash --algorithm blake3 fixtures/sample.json
cargo run -p oxidekit-cli -- data inspect fixtures/sample.jsonl --rows 5
cargo run -p oxidekit-cli -- pipeline run fixtures/pipeline_decode_filter.toml --input payload.b64

# Launch desktop application
cargo run -p oxidekit-app
```

## Benchmarks

See [BENCHMARKS.md](BENCHMARKS.md). OxideKit only publishes verified, reproducible measurements.

## Security & Privacy

See [SECURITY.md](SECURITY.md). All core tools run offline with strict input, depth, regex, and cache bounds.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT License](LICENSE-MIT) at your option.
