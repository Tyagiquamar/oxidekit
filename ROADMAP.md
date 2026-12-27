# Roadmap

## Phase 1: Foundation
- Cargo workspace split into 16 modular crates (pure computation vs GPUI UI).
- GPUI Kit app shell, left sidebar, tab bar, optional right inspector, bottom status bar.
- Dark and light themes with rust-orange accent.
- Global `Ctrl+K` / `Cmd+K` command palette with fuzzy search.
- Core registry, cancellation tokens, job generation tracking, security limits, and typed pipelines.

## Phase 2: MVP Utilities
1. JSON Formatter & Validator (plus tree, JSONPath, JSON Schema, precision warning, Graph jump).
2. Base64 Encoder & Decoder (standard & URL-safe, UTF-8 report).
3. JWT Inspector (decode, claim timestamps, optional offline signature verification).
4. Regex Playground (positions, capture/named groups, replace, engine notes, mmap file search).
5. Text Diff (unified, side-by-side, word diff, JSON/YAML structural diff, CSV diff).
6. UUID & Secret Generator (v4/v7 batches, CSPRNG passwords).
7. Hash & Checksum Generator (BLAKE3, SHA-256, SHA-512, HMAC, legacy MD5/SHA-1 warnings, file checksum).
8. Timestamp & Cron Converter (Unix s/ms/ns, ISO 8601, IANA TZ, duration, cron preview).
9. Format Converter (JSON, YAML, TOML, XML, CSV, SQL formatting with lossiness notes).
10. URL Encoder & Decoder (+ query parameter breakdown).

## Phase 3: Large Structured Data Explorer
- Memory-mapped sparse line checkpoint indexer (`CHECKPOINT_STRIDE = 256`).
- Bounded LRU page cache and chunk reader.
- Virtualized row display for JSONL, NDJSON, CSV, TSV, and plain logs.
- Streaming cancellable search and filtered export.
- Apache Parquet / Arrow metadata and paginated batch inspection.

## Phase 4: Visualization, Pipelines, and CLI
- GPUI-native JSON Graph canvas with pan, zoom, collapse, search, copy path, SVG/PNG export.
- Typed transformation pipeline builder, TOML import/export, intermediate traces.
- Shared `oxidekit` CLI covering core utilities, data inspection, and pipelines.

## Phase 5: Production Release
- Cross-platform verification on Windows 11, Linux (Wayland/X11), and macOS.
- Windows installer (MSI/NSIS), Linux packages, macOS bundle.
- Reproducible Criterion and OS-level benchmark report comparing DevToys, JSON Crack, and VS Code.
- Naming conflict resolution (`github.com/oxidekit` already hosts OxidePM) prior to crates.io publish.
