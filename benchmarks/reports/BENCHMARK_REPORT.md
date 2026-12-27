# OxideKit vs DevToys 2.0 Performance Benchmark Report

## Test Environment

- **OS:** `Windows-11-10.0.26300-SP0`
- **CPU:** `13th Gen Intel(R) Core(TM) i3-1315U` (6 cores / 8 logical threads)
- **RAM:** `15.64 GiB` total (`6.64 GiB` available at lifecycle start)
- **Power Scheme:** `Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)`
- **OxideKit:** `0.1.0 (MSVC release)` (commit `9df8fba571f6`)
- **DevToys:** `v2.0.9.0 (2.0-preview.9, official GitHub portable zip)` (OS-shared WebView2 Runtime `159.0.4402.78` = `1143.0 MiB`, excluded from DevToys folder size)

## Installed Size

| Component | OxideKit | DevToys 2.0 | Size Reduction |
| --- | ---: | ---: | ---: |
| Desktop GUI | 47.17 MiB | 193.62 MiB | **75.6%** |
| CLI Binary | 13.27 MiB | 77.54 MiB | **82.9%** |

## Desktop Application Lifecycle (Full Process Tree, ABBA Alternating)

| Metric (Warm median, 30 runs) | OxideKit (GPUI D3D11) | DevToys 2.0 (WebView2) | Delta |
| --- | ---: | ---: | ---: |
| Window visible (ms) | 159.7 | 533.5 | 3.34x faster |
| Interactive (ms) | 183.4 | 601.8 | 3.28x faster |
| Idle working set (MiB) | 91.0 | 794.7 | 88.5% lower |
| Idle private memory (MiB) | 79.4 | 556.3 | 85.7% lower |
| Peak working set (MiB) | 91.1 | 794.7 | 88.5% lower |
| Idle CPU (%) | 1.55% | 6.22% | - |
| Startup CPU time (s) | 0.250 | 3.883 | 15.53x |
| `WM_NULL` ping (ms) | 0.198 | 0.158 | - |

Cold-start runs (single uncached launch before warmups; Windows NTFS standby list not flushed):

- OxideKit cold interactive: `255.24` ms, idle RSS `102.55` MiB (`1` proc)
- DevToys 2.0 cold interactive: `1214.55` ms, idle RSS `824.78` MiB (`7` procs)

## Functional CLI Workload Benchmarks

| Scenario | Input | OxideKit med (ms) | DevToys med (ms) | Speedup (DT/OX) | OxideKit p95 | DevToys p95 | OxideKit RSS | DevToys RSS | Equiv |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `json_format_1kb` | 1kb | 7.46 | 340.06 | **45.56x** | 8.077 | 373.729 | 1.89 MiB | 50.0 MiB | pass |
| `json_minify_1kb` | 1kb | 7.61 | 340.16 | **44.72x** | 14.185 | 390.412 | 1.88 MiB | 49.58 MiB | pass |
| `json_to_yaml_1kb` | 1kb | 7.38 | 338.70 | **45.88x** | 12.788 | 351.393 | 1.88 MiB | 50.25 MiB | pass |
| `yaml_to_json_1kb` | 1kb | 7.39 | 378.07 | **51.18x** | 12.936 | 390.37 | 1.89 MiB | 54.16 MiB | pass |
| `base64_encode_1kb` | 1kb | 7.51 | 305.21 | **40.63x** | 8.729 | 313.285 | 1.88 MiB | 47.71 MiB | pass |
| `base64_decode_1kb` | 1kb | 7.43 | 308.04 | **41.46x** | 12.921 | 315.476 | 1.89 MiB | 48.16 MiB | pass |
| `sha256_1kb` | 1kb | 7.46 | 311.73 | **41.78x** | 13.085 | 325.656 | 1.9 MiB | 48.92 MiB | pass |
| `jsonpath_1kb` | 1kb | 7.43 | 368.69 | **49.59x** | 13.338 | 387.208 | 1.89 MiB | 51.81 MiB | pass |
| `json_format_100kb` | 100kb | 13.08 | 380.73 | **29.10x** | 13.531 | 408.518 | 5.5 MiB | 56.11 MiB | pass |
| `json_minify_100kb` | 100kb | 12.88 | 377.33 | **29.28x** | 13.653 | 404.046 | 5.33 MiB | 55.28 MiB | pass |
| `json_to_yaml_100kb` | 100kb | 13.01 | 414.32 | **31.85x** | 14.308 | 486.114 | 6.3 MiB | 55.39 MiB | pass |
| `yaml_to_json_100kb` | 100kb | 18.39 | 477.84 | **25.99x** | 23.871 | 523.92 | 6.33 MiB | 57.99 MiB | pass |
| `base64_encode_100kb` | 100kb | 8.04 | 337.01 | **41.93x** | 13.917 | 365.63 | 1.9 MiB | 48.36 MiB | pass |
| `base64_decode_100kb` | 100kb | 7.53 | 338.95 | **45.00x** | 13.377 | 358.321 | 1.9 MiB | 49.12 MiB | pass |
| `sha256_100kb` | 100kb | 7.74 | 335.20 | **43.34x** | 13.501 | 365.155 | 1.9 MiB | 49.0 MiB | pass |
| `jsonpath_100kb` | 100kb | 12.96 | 400.49 | **30.90x** | 13.904 | 439.689 | 5.22 MiB | 57.18 MiB | pass |
| `json_format_1mb` | 1mb | 30.09 | 506.16 | **16.82x** | 36.396 | 541.571 | 19.79 MiB | 80.48 MiB | pass |
| `json_minify_1mb` | 1mb | 29.46 | 515.92 | **17.51x** | 35.07 | 539.793 | 19.44 MiB | 82.57 MiB | pass |
| `json_to_yaml_1mb` | 1mb | 35.02 | 870.77 | **24.86x** | 40.051 | 933.513 | 21.27 MiB | 82.5 MiB | skipped |
| `yaml_to_json_1mb` | 1mb | 93.11 | 1077.65 | **11.57x** | 98.841 | 1122.956 | 38.45 MiB | 75.93 MiB | skipped |
| `base64_encode_1mb` | 1mb | 13.12 | 342.40 | **26.10x** | 18.325 | 358.848 | 4.93 MiB | 54.11 MiB | pass |
| `base64_decode_1mb` | 1mb | 13.02 | 355.83 | **27.34x** | 13.948 | 369.568 | 7.94 MiB | 60.92 MiB | pass |
| `sha256_1mb` | 1mb | 7.95 | 339.39 | **42.68x** | 13.388 | 366.594 | 1.91 MiB | 49.5 MiB | pass |
| `jsonpath_1mb` | 1mb | 29.02 | 490.19 | **16.89x** | 30.115 | 505.294 | 19.46 MiB | 75.78 MiB | pass |
| `json_format_10mb` | 10mb | 221.10 | 1635.04 | **7.39x** | 227.379 | 1737.361 | 165.33 MiB | 373.58 MiB | skipped |
| `json_minify_10mb` | 10mb | 223.84 | 1605.01 | **7.17x** | 235.069 | 1830.605 | 165.91 MiB | 356.31 MiB | skipped |
| `json_to_yaml_10mb` | 10mb | 270.02 | 2728.16 | **10.10x** | 280.626 | 2767.2 | 161.42 MiB | 323.26 MiB | skipped |
| `yaml_to_json_10mb` | 10mb | 844.27 | 2849.52 | **3.38x** | 999.934 | 3044.618 | 334.65 MiB | 236.8 MiB | skipped |
| `base64_encode_10mb` | 10mb | 23.69 | 466.34 | **19.69x** | 29.118 | 491.826 | 26.71 MiB | 116.06 MiB | skipped |
| `base64_decode_10mb` | 10mb | 45.52 | 515.96 | **11.33x** | 50.8 | 539.722 | 37.84 MiB | 152.81 MiB | skipped |
| `sha256_10mb` | 10mb | 18.18 | 342.02 | **18.81x** | 18.943 | 354.306 | 4.78 MiB | 48.95 MiB | pass |
| `jsonpath_10mb` | 10mb | 184.22 | 1394.62 | **7.57x** | 194.552 | 1438.785 | 150.82 MiB | 306.8 MiB | skipped |
| `sha256_100mb` | 100mb | 77.77 | 399.58 | **5.14x** | 78.932 | 419.313 | 4.69 MiB | 49.17 MiB | pass |
| `json_format_100mb` | 100mb | 2493.23 | 9577.71 | **3.84x** | 2534.452 | 9940.571 | 1680.55 MiB | 3238.31 MiB | skipped |

## Unsupported / Asymmetric Operations (Explicitly Recorded)

| Operation | OxideKit | DevToys 2.0 CLI |
| --- | --- | --- |
| GZIP compress / decompress | Not implemented | Supported (gzip) |
| XML pretty formatting | Conversion only (no standalone formatter) | Supported (xmlf) |
| SQL formatting (CLI) | Library/GUI only (not wired in CLI) | Supported (sqlf) |
| Image conversion | Not implemented | Supported (imageconverter) |
| URL encode/decode (stdout-only CLI) | Supported (url encode/decode) | DevToys.CLI url has no -o flag and appends empty arg when stdout/stdin redirected (v2.0.9.0 bug) |
| UUID generation (stdout-only CLI) | Supported (uuid) | DevToys.CLI uuid has no -o flag and fails under redirected stdin/stdout (v2.0.9.0 bug) |
| Regex file search | Supported (regex search) | Not in DevToys 2.0 CLI (GUI-only) |
| Text / JSON structural diff | Supported (diff) | Not in DevToys 2.0 CLI (listcompare only) |
| Large JSONL / Parquet inspection | Supported (data inspect) | Not in DevToys 2.0 |

## Charts

![Installed Size](../charts/installed_size.svg)
![Startup and Memory](../charts/startup_and_memory.svg)
![Speedup Ratio](../charts/speedup_ratio.svg)
![1 MB Latency](../charts/workload_latency_1mb.svg)
![1 MB Throughput](../charts/throughput_1mb.svg)

## Limitations

- GUI tool-switching latency and live heavy-paste responsiveness inside DevToys 2.0's WebView2 DOM were not automated via UI Automation in this run; only native `WM_NULL` responsiveness and process-tree lifecycle metrics were measured.
- Windows Performance Recorder (WPR) trace capture requires elevation and was skipped.
- DevToys 2.0 (`v2.0.9.0`) is tagged `prerelease: true` on GitHub because DevToys 2.x has not yet published a non-prerelease tag (`v1.0.13.0` from 2023 is the latest non-prerelease 1.x release).

## Phase 7: Before-and-After Optimizations (Commit `fcb67ff`)

Targeted fixes applied after analyzing the baseline profile:

1. Eliminated a **double JSON parse + double pretty-print** in `oxidekit convert --from yaml --to json` (returned `yaml_to_json` output directly instead of re-parsing it through `format_json`).
2. Converted `yaml_owned_to_json` to consume `saphyr::YamlOwned` **by value**, moving strings instead of cloning and freeing YAML DOM nodes as JSON is built.
3. Added a **zero-copy fast path** in `oxidekit_encoding::base64_decode` when input has no ASCII whitespace (avoids allocating a full extra `String`).
4. Switched CLI `base64 decode` from `base64_decode_report` (`bytes.clone()`) to `base64_decode` + `BufWriter` stdout writes (also applied `BufWriter` to `json format`, `json minify`, and `convert`).

Re-benchmark on the downloaded CI release binary (`52119082805`, paired ABBA runs):

| Scenario | Baseline OX RSS | Optimized OX RSS | RSS Delta | Baseline Speedup (DT/OX) | Optimized Speedup (DT/OX) | Note |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `base64_decode_10mb` | `37.84 MiB` | **`26.75 MiB`** | **-29.3%** | `11.33x` | **`20.27x`** | Eliminated duplicate 13 MiB clean-string + 10 MiB Vec clone |
| `yaml_to_json_1mb` | `38.45 MiB` | **`23.61 MiB`** | **-38.6%** | `11.57x` | **`17.07x`** | Eliminated double JSON parse + YAML DOM clone |
| `yaml_to_json_10mb` | `334.65 MiB` | **`189.75 MiB`** | **-43.3%** | `3.38x` | **`4.75x`** | Flipped from losing to DevToys (`236.8 MiB`) to beating DevToys (`231.1 MiB`, `-17.9%`) |
| `json_format_10mb` | `165.33 MiB` | `165.92 MiB` | +0.4% | `7.39x` | `7.17x` | Unchanged (DOM dominates) |
| `json_format_100mb` | `1680.55 MiB` | `1682.89 MiB` | +0.1% | `3.84x` | `3.83x` | Unchanged (DOM dominates) |

*Note:* The re-benchmark pass ran with higher laptop thermal throttling (both DevToys and OxideKit wall-clock latencies increased proportionally on the same pass), so RSS and paired `DT/OX` speedup ratios reflect the isolated algorithmic gains; raw numbers are preserved in `benchmarks/results/optimization_after.json`.

## Where DevToys 2.0 Outperformed OxideKit (No Cherry-Picking)

- **`WM_NULL` ping median:** DevToys `0.158 ms` vs OxideKit `0.198 ms` (though DevToys had a `9.685 ms` max spike vs OxideKit `0.354 ms`).
- **Baseline `yaml_to_json_10mb` peak RSS (pre-fix):** DevToys `236.8 MiB` vs OxideKit `334.65 MiB` (resolved in Phase 7 to `189.75 MiB`).
- **Feature breadth:** DevToys 2.0 CLI ships `gzip`, `xmlf`, `sqlf` (CLI), and `imageconverter`, which are not yet implemented or CLI-wired in OxideKit.
