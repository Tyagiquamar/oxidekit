# Benchmarks

OxideKit publishes only reproducible, actually measured observations. No synthetic or estimated comparisons are claimed.

## Debug Smoke-Test Observation (not a release benchmark)

Recorded on `2026-12-26` from the unoptimized `dev` profile build (`x86_64-pc-windows-gnu`, `rustc 1.100.0`):

- **OS:** Microsoft Windows 11 Home Single Language (`10.0.26300`)
- **Memory:** 16 GB RAM
- **GPU:** Intel(R) UHD Graphics (`Direct3D 11.1` feature level)
- **Debug binary sizes:** `oxidekit-app.exe` 514.78 MiB, `oxidekit.exe` 202.04 MiB (unoptimized debug symbols; release builds use `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`)
- **Debug idle working set (after 5s with `fixtures/sample.jsonl` preloaded):** `124.9 MiB`
- **Renderer initialization log:** window opened cleanly with DirectWrite (`Segoe UI`) and Direct3D 11.1, zero panics.

## Criterion Benchmark Suite

Reproducible Criterion harnesses are included at:

- [json_bench.rs](crates/oxidekit-json/benches/json_bench.rs): JSON validation, 2-space formatting, minification, and JSONPath querying on 500 objects with >2^53 integers.
- [data_bench.rs](crates/oxidekit-data/benches/data_bench.rs): Sparse 256-line checkpoint indexing, random-access 60-line window read at line 40,000, and substring search over 50,000 generated JSONL records.

```bash
cargo bench -p oxidekit-json --bench json_bench
cargo bench -p oxidekit-data --bench data_bench
```

## Planned Release Comparisons

- **Core microbenchmarks:** JSON formatting, validation, JSONPath querying, diff generation, Base64/Hex, BLAKE3/SHA-256, and sparse JSONL indexing/search under `--release`.
- **Application measurements:** Cold startup, warm startup, peak resident memory, time-to-first-usable-row, and scrolling responsiveness on recorded hardware and datasets.
- **Baselines:** Equivalent operations on DevToys, JSON Crack, and VS Code large-file viewing.
