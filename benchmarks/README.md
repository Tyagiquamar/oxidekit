# OxideKit vs DevToys 2.0 Benchmark Suite

Reproducible comparison harness pitting **OxideKit** (Rust + GPUI native MSVC release) against official **DevToys 2.0** (`v2.0.9.0` Windows x64 portable).

## Directory Layout

- `scripts/generate_datasets.py`: Fixed-seed (`20261227`) dataset generator (`1 KB`, `100 KB`, `1 MB`, `10 MB`, `100 MB`) with SHA-256 `manifest.json`.
- `scripts/bench_app_lifecycle.py`: Cold/warm desktop startup, full process-tree RSS/private/peak RAM (including `msedgewebview2.exe`), idle CPU %, startup CPU time, and `WM_NULL` responsiveness using `psutil` + Win32.
- `scripts/bench_workloads.py`: Output equivalence check + 30-iteration ABBA alternating CLI workload benchmarks with peak memory and throughput.
- `scripts/generate_report.py`: Outputs CSV, JSON, Markdown report, SVG charts, README snippet, and standalone interactive HTML report.
- `scripts/run_all.ps1`: Single-command runner.
- `datasets/`, `results/`, `charts/`, `reports/`: Generated artifacts (large datasets and third-party vendor binaries are gitignored).

## Single Command

```powershell
powershell -ExecutionPolicy Bypass -File benchmarks\scripts\run_all.ps1
```

Optional overrides: `-LifecycleIters 30 -WorkloadIters 30 -WarmupIters 3`.

## Methodology Rules

- Release builds only (`oxidekit-app.exe` and `oxidekit.exe` built via GitHub Actions `windows-latest` MSVC `--release`).
- Alternating ABBA execution order per iteration to reduce thermal and ordering bias.
- Full process-tree attribution (sums all child processes, including DevToys 2.0's `msedgewebview2.exe` tree).
- OS-shared WebView2 Runtime size is reported separately and excluded from DevToys' portable directory size.
- Unsupported operations, crashes, and timeouts are recorded explicitly without fabrication.
- Cold start caveat: Windows NTFS standby cache is not flushed without elevated RAMMap access.
