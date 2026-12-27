# Architecture

OxideKit separates pure computation crates from GPUI rendering so every developer utility can be tested, benchmarked, and consumed identically from the desktop app and CLI without initializing a window or GPU context.

## Workspace Layout

### Pure Computation Layer (no GPUI dependency)

- `oxidekit-core`: `OxideError`, `SecurityLimits`, `ToolId` registry, fuzzy matcher, cooperative `CancellationToken`, generation-tracked `JobCoordinator`, and typed `PipelineSpec` validation.
- `oxidekit-json`: JSON formatting/minifying/validation with `serde_json` `arbitrary_precision` and `preserve_order`, depth preflight checks, large-integer inspection, JSONPath queries, offline JSON Schema validation, NDJSON inspection, lazy tree projection, and JSON/YAML/TOML/XML/CSV conversion with explicit lossiness warnings.
- `oxidekit-encoding`: Base64/Base64URL, URL percent encoding, HTML entities, Hex, ASCII/Unicode inspection, UTF-8 validation, arbitrary-precision radix conversion, byte-size conversion, IEEE 754 binary32/binary64 bit inspection, and text transformations/statistics.
- `oxidekit-regex`: Linear-time Rust `regex` engine with size/DFA caps, capture groups (indexed and named), line/column positions, replacement, explicit engine limitation notes, and mmap line-oriented file search with cancellation.
- `oxidekit-diff`: Line, word, unified patch, side-by-side diff (`similar`), order-independent JSON/YAML structural diff, CSV row comparison, cancellable directory diff, and streaming binary diff.
- `oxidekit-crypto`: SHA-256, SHA-512, BLAKE3, HMAC, legacy MD5/SHA-1 (with explicit collision warnings), streaming file checksums, constant-time hex comparison, and offline JWT decode + optional HS/RS/ES/EdDSA verification using `Zeroizing`.
- `oxidekit-generators`: UUID v4/v7 batches, CSPRNG passwords, Unix s/ms/ns and ISO 8601/IANA timezone conversion, duration breakdown, cron explanation/preview, and HEX/RGB/HSL color conversion.
- `oxidekit-data`: Flagship large structured data engine (`memmap2`, sparse 256-line checkpoint index, bounded LRU page cache, streaming search and filtered export, SQL formatting/inspection, Arrow/Parquet metadata and paginated batch reader, and shared pipeline executor).
- `oxidekit-network`: Offline URL parser, MIME lookup, cURL command importer, HTTP request spec model, and structural OpenAPI 3.x validator.
- `oxidekit-graph`: Pure-Rust hierarchical JSON node graph layout, viewport culling, subtree collapse, key/path search, SVG export, and PNG export (`resvg` + `tiny-skia`).
- `oxidekit-storage`: Local SQLite workspace store (`rusqlite` bundled) for preferences, favorites, recent tools, recent file metadata, and saved pipelines. Never stores sensitive inputs by default.
- `oxidekit-cli`: Shared `oxidekit` command-line binary exposing the same pure crate APIs with stdin/stdout, streaming, and exit codes.

### GUI Layer (`gpui-kit` pinned at `=1.1.0`, `gpui = 0.3.0`)

- `oxidekit-theme`: Dark and light palettes with restrained rust-orange accent (`#D95F2B` dark / `#C24B1A` light) and typography/spacing tokens.
- `oxidekit-editor`: Reusable editor wrapper (`gpui-kit` Input with `syntect` highlighting) and read-only virtualized large-file line viewer.
- `oxidekit-ui`: Desktop shell (left sidebar, tab toolbar, main workspace, collapsible right inspector, bottom status bar), `Ctrl+K`/`Cmd+K` command palette, MVP tools, Large Data Explorer, interactive JSON Graph canvas, Pipeline builder, and Settings.
- `oxidekit-app`: Thin binary launching `gpui_kit::application()`, bundled icon assets, and native window setup.

## Concurrency Model

- Background worker threads handle indexing, search, hashing, diffing, and large conversions.
- `JobCoordinator` assigns monotonically increasing generation IDs and cancels the previous `CancellationToken` on rapid input changes, preventing stale results from overwriting newer UI state.
- Large-file explorers map files read-only via `memmap2`, index sparse line checkpoints (`CHECKPOINT_STRIDE = 256`), and serve window slices through a bounded LRU cache so memory stays small on multi-gigabyte datasets.

## YAML Dependency Choice

`serde_yml` is intentionally avoided due to deprecation and RUSTSEC-2025-0068. OxideKit uses pure-Rust `saphyr` / `serde-saphyr` with explicit nesting depth caps and conversion warnings.
