# Benchmarks

OxideKit publishes only reproducible, actually measured observations. No synthetic or estimated comparisons are claimed.

## Criterion Benchmarks (Release Profile, GitHub Actions `windows-latest`)

Executed in GitHub Actions run [52111373891](https://github.com/Tyagiquamar/oxidekit/actions/runs/52111373891) on `2026-12-27`:

- **OS:** Microsoft Windows Server 2025 (`windows-latest`)
- **Toolchain:** `rustc 1.101.0 (4fe83d837 2026-12-22)`, `x86_64-pc-windows-msvc`
- **Command:** `cargo bench -- --warm-up-time 1 --measurement-time 3` (100 samples, `criterion-windows-report` artifact)

| Benchmark | Lower bound | Estimate | Upper bound |
| --- | ---: | ---: | ---: |
| `json_validate_500_items` | `775.36 µs` | **`780.60 µs`** | `786.57 µs` |
| `json_format_2sp_500_items` | `829.82 µs` | **`833.83 µs`** | `839.41 µs` |
| `json_minify_500_items` | `792.14 µs` | **`795.43 µs`** | `799.59 µs` |
| `jsonpath_query_500_items` | `698.76 µs` | **`702.83 µs`** | `708.06 µs` |
| `jsonl_index_50k_lines` | `4.3945 ms` | **`4.4373 ms`** | `4.4888 ms` |
| `jsonl_random_read_60_lines_at_40k` | `2.2523 µs` | **`2.2711 µs`** | `2.2933 µs` |
| `jsonl_search_substring_50k_lines` | `2.6847 ms` | **`2.7079 ms`** | `2.7370 ms` |

Harnesses:

- [json_bench.rs](crates/oxidekit-json/benches/json_bench.rs): JSON validation, 2-space formatting, minification, and JSONPath query over 500 objects containing integers exceeding `2^53`.
- [data_bench.rs](crates/oxidekit-data/benches/data_bench.rs): Memory-mapped sparse 256-line checkpoint indexing, random-access 60-line window read at line 40,000, and case-insensitive substring search over 50,000 generated JSONL records.

```bash
cargo bench -p oxidekit-json --bench json_bench
cargo bench -p oxidekit-data --bench data_bench
```

## Windows Release Binary & Idle Memory (Verified)

Built in GitHub Actions run [52111373891](https://github.com/Tyagiquamar/oxidekit/actions/runs/52111373891) (`x86_64-pc-windows-msvc`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, zipped artifact `22.48 MiB`):

- **`oxidekit-app.exe`:** `47.17 MiB` (vs. `514.78 MiB` unoptimized GNU debug build)
- **`oxidekit.exe`:** `13.27 MiB` (vs. `202.04 MiB` unoptimized GNU debug build)
- **Local Windows 11 smoke test (`Intel(R) UHD Graphics`, `Direct3D 11.1`, 16 GB RAM, 3s after launch with `fixtures/sample.jsonl` preloaded):** `111.1 MiB` working set (vs. `124.9 MiB` debug build)

## Local Debug Smoke-Test Observation (not a release benchmark)

Recorded on `2026-12-26` from the unoptimized `dev` profile build (`x86_64-pc-windows-gnu`, `rustc 1.100.0`):

- **OS:** Microsoft Windows 11 Home Single Language (`10.0.26300`)
- **Memory:** 16 GB RAM
- **GPU:** Intel(R) UHD Graphics (`Direct3D 11.1` feature level)
- **Renderer initialization log:** window opened cleanly with DirectWrite (`Segoe UI`) and Direct3D 11.1, zero panics.

## Planned Release Comparisons

- Cold/warm startup latency, peak resident memory on 1 GiB+ fixtures, time-to-first-usable-row, and scrolling frame times under `--release`.
- Baselines: equivalent operations on DevToys, JSON Crack, and VS Code large-file viewing.
