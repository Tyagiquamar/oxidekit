# Changelog

All notable changes to OxideKit are documented here.

## [0.1.0] - 2026-12-26

### Added
- 16-crate Rust workspace separating pure computation from GPUI UI.
- Pure-Rust crates: `oxidekit-core`, `oxidekit-json`, `oxidekit-encoding`, `oxidekit-regex`, `oxidekit-diff`, `oxidekit-crypto`, `oxidekit-generators`, `oxidekit-data` (with Parquet/Arrow), `oxidekit-network`, `oxidekit-graph` (SVG/PNG export), `oxidekit-storage` (SQLite), and `oxidekit-cli`.
- GPUI desktop layers: `oxidekit-theme`, `oxidekit-editor`, `oxidekit-ui`, and `oxidekit-app` using `gpui-kit = 1.1.0` (`gpui = 0.3.0`).
- Offline-first privacy defaults, security limits, legacy hash warnings, JWT decoded-vs-verified separation, and pure-Rust YAML parsing (`saphyr` / `serde-saphyr`).
- Sample fixtures, documentation, and GitHub Actions CI/release workflows.
