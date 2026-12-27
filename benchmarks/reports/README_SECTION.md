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

Full tables, methodology, and interactive report: [benchmarks/reports/BENCHMARK_REPORT.md](benchmarks/reports/BENCHMARK_REPORT.md).
