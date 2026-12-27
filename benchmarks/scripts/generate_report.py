#!/usr/bin/env python3
"""Generate CSV, Markdown tables, SVG charts, README section, and interactive HTML report."""

from __future__ import annotations

import csv
import html
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
RESULTS = ROOT / "benchmarks" / "results"
CHARTS = ROOT / "benchmarks" / "charts"
REPORTS = ROOT / "benchmarks" / "reports"

OX_COLOR = "#D95F2B"
DT_COLOR = "#4E79A7"
BG = "#14161A"
PANEL = "#1C1F26"
TEXT = "#F1EDE9"
MUTED = "#9AA0A6"
GRID = "#2C313A"


def pct_reduction(dt_val: float, ox_val: float) -> float:
    if dt_val <= 0:
        return 0.0
    return round((1.0 - ox_val / dt_val) * 100.0, 1)


def bar_chart_svg(title: str, subtitle: str, rows: list[tuple[str, float, float, str]], unit: str, out: Path) -> None:
    width = 920
    row_h = 46
    top_pad = 78
    bottom_pad = 40
    left_pad = 220
    right_pad = 110
    plot_w = width - left_pad - right_pad
    height = top_pad + len(rows) * row_h + bottom_pad
    max_v = max((max(a, b) for _, a, b, _ in rows), default=1.0) or 1.0

    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">',
        f'<rect width="100%" height="100%" rx="8" fill="{BG}"/>',
        f'<text x="24" y="34" font-family="Segoe UI,sans-serif" font-size="16" font-weight="700" fill="{TEXT}">{html.escape(title)}</text>',
        f'<text x="24" y="54" font-family="Segoe UI,sans-serif" font-size="11.5" fill="{MUTED}">{html.escape(subtitle)}</text>',
        f'<rect x="{width - 210}" y="22" width="12" height="12" rx="2" fill="{OX_COLOR}"/>',
        f'<text x="{width - 192}" y="32" font-family="Segoe UI,sans-serif" font-size="11.5" fill="{TEXT}">OxideKit</text>',
        f'<rect x="{width - 120}" y="22" width="12" height="12" rx="2" fill="{DT_COLOR}"/>',
        f'<text x="{width - 102}" y="32" font-family="Segoe UI,sans-serif" font-size="11.5" fill="{TEXT}">DevToys 2.0</text>',
    ]

    for i in range(5):
        gx = left_pad + plot_w * (i / 4)
        parts.append(f'<line x1="{gx:.1f}" y1="{top_pad - 10}" x2="{gx:.1f}" y2="{height - bottom_pad}" stroke="{GRID}" stroke-width="1"/>')
        parts.append(f'<text x="{gx:.1f}" y="{height - 16}" text-anchor="middle" font-family="Consolas,monospace" font-size="10" fill="{MUTED}">{max_v * i / 4:.1f} {html.escape(unit)}</text>')

    for idx, (label, ox_v, dt_v, note) in enumerate(rows):
        y = top_pad + idx * row_h
        ow = max(2.0, (ox_v / max_v) * plot_w) if ox_v > 0 else 0.0
        dw = max(2.0, (dt_v / max_v) * plot_w) if dt_v > 0 else 0.0
        parts.append(f'<text x="{left_pad - 12}" y="{y + 18}" text-anchor="end" font-family="Segoe UI,sans-serif" font-size="11.5" fill="{TEXT}">{html.escape(label)}</text>')
        parts.append(f'<rect x="{left_pad}" y="{y + 2}" width="{ow:.1f}" height="14" rx="3" fill="{OX_COLOR}"/>')
        parts.append(f'<text x="{left_pad + ow + 6:.1f}" y="{y + 13}" font-family="Consolas,monospace" font-size="10.5" fill="{OX_COLOR}">{ox_v:.2f} {html.escape(unit)}</text>')
        parts.append(f'<rect x="{left_pad}" y="{y + 19}" width="{dw:.1f}" height="14" rx="3" fill="{DT_COLOR}"/>')
        suffix = f" ({note})" if note else ""
        parts.append(f'<text x="{left_pad + dw + 6:.1f}" y="{y + 30}" font-family="Consolas,monospace" font-size="10.5" fill="{DT_COLOR}">{dt_v:.2f} {html.escape(unit)}{html.escape(suffix)}</text>')

    parts.append("</svg>")
    out.write_text("\n".join(parts), encoding="utf-8")


def speedup_chart_svg(scenarios: list[dict], out: Path) -> None:
    valid = [s for s in scenarios if s.get("speedup_dt_over_ox") is not None]
    width = 920
    row_h = 26
    top_pad = 72
    left_pad = 210
    right_pad = 90
    plot_w = width - left_pad - right_pad
    height = top_pad + len(valid) * row_h + 36
    max_sp = max((s["speedup_dt_over_ox"] for s in valid), default=2.0)

    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">',
        f'<rect width="100%" height="100%" rx="8" fill="{BG}"/>',
        f'<text x="24" y="34" font-family="Segoe UI,sans-serif" font-size="16" font-weight="700" fill="{TEXT}">Speedup Ratio (DevToys 2.0 Median / OxideKit Median)</text>',
        f'<text x="24" y="52" font-family="Segoe UI,sans-serif" font-size="11.5" fill="{MUTED}">Values &gt; 1.0x mean OxideKit is faster; values &lt; 1.0x mean DevToys 2.0 is faster.</text>',
    ]
    one_x = left_pad + (1.0 / max_sp) * plot_w
    parts.append(f'<line x1="{one_x:.1f}" y1="{top_pad - 6}" x2="{one_x:.1f}" y2="{height - 22}" stroke="{TEXT}" stroke-dasharray="4 3" stroke-opacity="0.5"/>')

    for i, s in enumerate(valid):
        y = top_pad + i * row_h
        sp = s["speedup_dt_over_ox"]
        bw = max(2.0, (sp / max_sp) * plot_w)
        col = OX_COLOR if sp >= 1.0 else DT_COLOR
        parts.append(f'<text x="{left_pad - 10}" y="{y + 15}" text-anchor="end" font-family="Consolas,monospace" font-size="10.5" fill="{TEXT}">{html.escape(s["id"])}</text>')
        parts.append(f'<rect x="{left_pad}" y="{y + 4}" width="{bw:.1f}" height="14" rx="2" fill="{col}"/>')
        parts.append(f'<text x="{left_pad + bw + 6:.1f}" y="{y + 15}" font-family="Consolas,monospace" font-size="10.5" fill="{col}">{sp:.2f}x</text>')

    parts.append("</svg>")
    out.write_text("\n".join(parts), encoding="utf-8")


def main() -> None:
    CHARTS.mkdir(parents=True, exist_ok=True)
    REPORTS.mkdir(parents=True, exist_ok=True)

    lc = json.loads((RESULTS / "lifecycle_raw.json").read_text(encoding="utf-8"))
    wl = json.loads((RESULTS / "workloads_raw.json").read_text(encoding="utf-8"))

    # CSV export
    csv_path = RESULTS / "summary.csv"
    with csv_path.open("w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow([
            "scenario_id", "op", "size_label", "input_bytes",
            "ox_median_ms", "ox_mean_ms", "ox_stddev_ms", "ox_p95_ms", "ox_min_ms", "ox_max_ms",
            "ox_throughput_mib_s", "ox_peak_rss_mib", "ox_timeouts", "ox_crashes",
            "dt_median_ms", "dt_mean_ms", "dt_stddev_ms", "dt_p95_ms", "dt_min_ms", "dt_max_ms",
            "dt_throughput_mib_s", "dt_peak_rss_mib", "dt_timeouts", "dt_crashes",
            "speedup_dt_over_ox", "equivalence_ok",
        ])
        for sc in wl["scenarios"]:
            ox, dt = sc["oxidekit"], sc["devtoys"]
            w.writerow([
                sc["id"], sc["op"], sc["size_label"], sc["input_bytes"],
                ox.get("median_ms"), ox.get("mean_ms"), ox.get("stddev_ms"), ox.get("p95_ms"), ox.get("min_ms"), ox.get("max_ms"),
                ox.get("throughput_mib_s"), ox.get("peak_rss_mib_median"), ox.get("timeouts"), ox.get("crashes"),
                dt.get("median_ms"), dt.get("mean_ms"), dt.get("stddev_ms"), dt.get("p95_ms"), dt.get("min_ms"), dt.get("max_ms"),
                dt.get("throughput_mib_s"), dt.get("peak_rss_mib_median"), dt.get("timeouts"), dt.get("crashes"),
                sc.get("speedup_dt_over_ox"), sc.get("equivalence_ok"),
            ])

    sz = lc["installed_sizes"]
    ox_w = lc["warm_summary"]["oxidekit"]
    dt_w = lc["warm_summary"]["devtoys"]

    # Charts
    bar_chart_svg(
        "Installed Size (Portable / Standalone Release)",
        "OS-shared WebView2 Runtime is excluded from DevToys folder size and listed separately.",
        [
            ("Desktop GUI", sz["oxidekit_gui_bytes"] / (1024**2), sz["devtoys_gui_bytes"] / (1024**2), f"{pct_reduction(sz['devtoys_gui_bytes'], sz['oxidekit_gui_bytes'])}% smaller"),
            ("CLI Binary", sz["oxidekit_cli_bytes"] / (1024**2), sz["devtoys_cli_bytes"] / (1024**2), f"{pct_reduction(sz['devtoys_cli_bytes'], sz['oxidekit_cli_bytes'])}% smaller"),
        ],
        "MiB",
        CHARTS / "installed_size.svg",
    )

    bar_chart_svg(
        "Desktop Startup & Full Process-Tree Memory (Warm, 30 runs)",
        "Includes all attributable child processes (msedgewebview2.exe tree for DevToys 2.0).",
        [
            ("Time to Interactive (ms)", ox_w["t_interactive_ms"]["median"], dt_w["t_interactive_ms"]["median"], f"{dt_w['t_interactive_ms']['median'] / max(ox_w['t_interactive_ms']['median'], 0.1):.2f}x"),
            ("Idle Working Set (MiB)", ox_w["idle_rss_mib"]["median"], dt_w["idle_rss_mib"]["median"], f"{pct_reduction(dt_w['idle_rss_mib']['median'], ox_w['idle_rss_mib']['median'])}% lower"),
            ("Idle Private Mem (MiB)", ox_w["idle_private_mib"]["median"], dt_w["idle_private_mib"]["median"], f"{pct_reduction(dt_w['idle_private_mib']['median'], ox_w['idle_private_mib']['median'])}% lower"),
            ("Peak Working Set (MiB)", ox_w["peak_rss_mib"]["median"], dt_w["peak_rss_mib"]["median"], f"{pct_reduction(dt_w['peak_rss_mib']['median'], ox_w['peak_rss_mib']['median'])}% lower"),
        ],
        "",
        CHARTS / "startup_and_memory.svg",
    )

    speedup_chart_svg(wl["scenarios"], CHARTS / "speedup_ratio.svg")

    one_mb = [s for s in wl["scenarios"] if s["size_label"] == "1mb" and s["oxidekit"].get("median_ms") and s["devtoys"].get("median_ms")]
    if one_mb:
        bar_chart_svg(
            "1 MB Workload Median Latency (Lower is Better)",
            "End-to-end CLI invocation including process startup, I/O, and parsing (ABBA order).",
            [(s["op"], s["oxidekit"]["median_ms"], s["devtoys"]["median_ms"], f"{s['speedup_dt_over_ox']}x") for s in one_mb],
            "ms",
            CHARTS / "workload_latency_1mb.svg",
        )
        bar_chart_svg(
            "1 MB Workload Throughput (Higher is Better)",
            "Input MiB/s computed from median end-to-end CLI latency.",
            [(s["op"], s["oxidekit"]["throughput_mib_s"], s["devtoys"]["throughput_mib_s"], "") for s in one_mb],
            "MiB/s",
            CHARTS / "throughput_1mb.svg",
        )

    # Combined summary JSON
    summary_json = {
        "system": lc["system"],
        "versions": lc["versions"],
        "installed_sizes": sz,
        "size_reduction_gui_pct": pct_reduction(sz["devtoys_gui_bytes"], sz["oxidekit_gui_bytes"]),
        "size_reduction_cli_pct": pct_reduction(sz["devtoys_cli_bytes"], sz["oxidekit_cli_bytes"]),
        "lifecycle_warm_oxidekit": ox_w,
        "lifecycle_warm_devtoys": dt_w,
        "lifecycle_cold": lc["cold_runs"],
        "workloads": wl["scenarios"],
        "unsupported_matrix": wl["unsupported_matrix"],
    }
    (RESULTS / "summary.json").write_text(json.dumps(summary_json, indent=2) + "\n", encoding="utf-8")

    # Markdown report
    sys_info = lc["system"]
    lines = [
        "# OxideKit vs DevToys 2.0 Performance Benchmark Report",
        "",
        "## Test Environment",
        "",
        f"- **OS:** `{sys_info['os']}`",
        f"- **CPU:** `{sys_info['cpu_name']}` ({sys_info['cpu_count_physical']} cores / {sys_info['cpu_count_logical']} logical threads)",
        f"- **RAM:** `{sys_info['ram_total_gib']} GiB` total (`{sys_info['ram_free_start_gib']} GiB` available at lifecycle start)",
        f"- **Power Scheme:** `{sys_info['power_scheme']}`",
        f"- **OxideKit:** `{lc['versions']['oxidekit']}` (commit `{sys_info['oxidekit_git_commit'][:12]}`)",
        f"- **DevToys:** `{lc['versions']['devtoys']}` (OS-shared WebView2 Runtime `{sz.get('shared_webview2_version')}` = `{sz.get('shared_webview2_bytes', 0) / (1024**2):.1f} MiB`, excluded from DevToys folder size)",
        "",
        "## Installed Size",
        "",
        "| Component | OxideKit | DevToys 2.0 | Size Reduction |",
        "| --- | ---: | ---: | ---: |",
        f"| Desktop GUI | {sz['oxidekit_gui_bytes'] / (1024**2):.2f} MiB | {sz['devtoys_gui_bytes'] / (1024**2):.2f} MiB | **{pct_reduction(sz['devtoys_gui_bytes'], sz['oxidekit_gui_bytes']):.1f}%** |",
        f"| CLI Binary | {sz['oxidekit_cli_bytes'] / (1024**2):.2f} MiB | {sz['devtoys_cli_bytes'] / (1024**2):.2f} MiB | **{pct_reduction(sz['devtoys_cli_bytes'], sz['oxidekit_cli_bytes']):.1f}%** |",
        "",
        "## Desktop Application Lifecycle (Full Process Tree, ABBA Alternating)",
        "",
        "| Metric (Warm median, 30 runs) | OxideKit (GPUI D3D11) | DevToys 2.0 (WebView2) | Delta |",
        "| --- | ---: | ---: | ---: |",
        f"| Window visible (ms) | {ox_w['t_window_ms']['median']:.1f} | {dt_w['t_window_ms']['median']:.1f} | {dt_w['t_window_ms']['median'] / max(ox_w['t_window_ms']['median'], 0.1):.2f}x faster |",
        f"| Interactive (ms) | {ox_w['t_interactive_ms']['median']:.1f} | {dt_w['t_interactive_ms']['median']:.1f} | {dt_w['t_interactive_ms']['median'] / max(ox_w['t_interactive_ms']['median'], 0.1):.2f}x faster |",
        f"| Idle working set (MiB) | {ox_w['idle_rss_mib']['median']:.1f} | {dt_w['idle_rss_mib']['median']:.1f} | {pct_reduction(dt_w['idle_rss_mib']['median'], ox_w['idle_rss_mib']['median']):.1f}% lower |",
        f"| Idle private memory (MiB) | {ox_w['idle_private_mib']['median']:.1f} | {dt_w['idle_private_mib']['median']:.1f} | {pct_reduction(dt_w['idle_private_mib']['median'], ox_w['idle_private_mib']['median']):.1f}% lower |",
        f"| Peak working set (MiB) | {ox_w['peak_rss_mib']['median']:.1f} | {dt_w['peak_rss_mib']['median']:.1f} | {pct_reduction(dt_w['peak_rss_mib']['median'], ox_w['peak_rss_mib']['median']):.1f}% lower |",
        f"| Idle CPU (%) | {ox_w['idle_cpu_pct']['median']:.2f}% | {dt_w['idle_cpu_pct']['median']:.2f}% | - |",
        f"| Startup CPU time (s) | {ox_w['startup_cpu_s']['median']:.3f} | {dt_w['startup_cpu_s']['median']:.3f} | {dt_w['startup_cpu_s']['median'] / max(ox_w['startup_cpu_s']['median'], 0.001):.2f}x |",
        f"| `WM_NULL` ping (ms) | {ox_w['wm_null_ping_ms']['median']:.3f} | {dt_w['wm_null_ping_ms']['median']:.3f} | - |",
        "",
        "Cold-start runs (single uncached launch before warmups; Windows NTFS standby list not flushed):",
        "",
        f"- OxideKit cold interactive: `{lc['cold_runs']['oxidekit'][0]['t_interactive_ms']}` ms, idle RSS `{lc['cold_runs']['oxidekit'][0]['idle_rss_mib']}` MiB (`{lc['cold_runs']['oxidekit'][0]['idle_proc_count']}` proc)",
        f"- DevToys 2.0 cold interactive: `{lc['cold_runs']['devtoys'][0]['t_interactive_ms']}` ms, idle RSS `{lc['cold_runs']['devtoys'][0]['idle_rss_mib']}` MiB (`{lc['cold_runs']['devtoys'][0]['idle_proc_count']}` procs)",
        "",
        "## Functional CLI Workload Benchmarks",
        "",
        "| Scenario | Input | OxideKit med (ms) | DevToys med (ms) | Speedup (DT/OX) | OxideKit p95 | DevToys p95 | OxideKit RSS | DevToys RSS | Equiv |",
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |",
    ]
    for s in wl["scenarios"]:
        ox, dt = s["oxidekit"], s["devtoys"]
        ox_m = f"{ox['median_ms']:.2f}" if ox.get("median_ms") is not None else f"FAIL(to={ox['timeouts']},err={ox['crashes']})"
        dt_m = f"{dt['median_ms']:.2f}" if dt.get("median_ms") is not None else f"FAIL(to={dt['timeouts']},err={dt['crashes']})"
        sp = f"**{s['speedup_dt_over_ox']:.2f}x**" if s.get("speedup_dt_over_ox") is not None else "n/a"
        eq = "pass" if s["equivalence_ok"] is True else ("fail" if s["equivalence_ok"] is False else "skipped")
        lines.append(
            f"| `{s['id']}` | {s['size_label']} | {ox_m} | {dt_m} | {sp} | "
            f"{ox.get('p95_ms', '-')} | {dt.get('p95_ms', '-')} | "
            f"{ox.get('peak_rss_mib_median', '-')} MiB | {dt.get('peak_rss_mib_median', '-')} MiB | {eq} |"
        )

    lines.extend([
        "",
        "## Unsupported / Asymmetric Operations (Explicitly Recorded)",
        "",
        "| Operation | OxideKit | DevToys 2.0 CLI |",
        "| --- | --- | --- |",
    ])
    for u in wl["unsupported_matrix"]:
        lines.append(f"| {u['operation']} | {u['oxidekit']} | {u['devtoys_cli']} |")

    lines.extend([
        "",
        "## Charts",
        "",
        "![Installed Size](../charts/installed_size.svg)",
        "![Startup and Memory](../charts/startup_and_memory.svg)",
        "![Speedup Ratio](../charts/speedup_ratio.svg)",
        "![1 MB Latency](../charts/workload_latency_1mb.svg)",
        "![1 MB Throughput](../charts/throughput_1mb.svg)",
        "",
        "## Limitations",
        "",
        "- GUI tool-switching latency and live heavy-paste responsiveness inside DevToys 2.0's WebView2 DOM were not automated via UI Automation in this run; only native `WM_NULL` responsiveness and process-tree lifecycle metrics were measured.",
        "- Windows Performance Recorder (WPR) trace capture requires elevation and was skipped.",
        "- DevToys 2.0 (`v2.0.9.0`) is tagged `prerelease: true` on GitHub because DevToys 2.x has not yet published a non-prerelease tag (`v1.0.13.0` from 2023 is the latest non-prerelease 1.x release).",
        "",
    ])

    md_text = "\n".join(lines)
    (REPORTS / "BENCHMARK_REPORT.md").write_text(md_text, encoding="utf-8")

    # README snippet
    readme_snip = "\n".join(lines[:34]) + "\n\nFull tables, methodology, and interactive report: [benchmarks/reports/BENCHMARK_REPORT.md](benchmarks/reports/BENCHMARK_REPORT.md).\n"
    (REPORTS / "README_SECTION.md").write_text(readme_snip, encoding="utf-8")

    # Standalone interactive HTML report
    svgs = {
        name: (CHARTS / name).read_text(encoding="utf-8")
        for name in ["installed_size.svg", "startup_and_memory.svg", "speedup_ratio.svg", "workload_latency_1mb.svg", "throughput_1mb.svg"]
        if (CHARTS / name).exists()
    }
    html_rows = json.dumps(wl["scenarios"])
    html_doc = f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<title>OxideKit vs DevToys 2.0 Benchmark Report</title>
<style>
  :root {{ --bg:#111317; --panel:#1a1d24; --border:#2b303a; --text:#f1ede9; --muted:#9aa0a6; --accent:#d95f2b; --dt:#4e79a7; }}
  body {{ margin:0; font-family:Segoe UI,system-ui,sans-serif; background:var(--bg); color:var(--text); }}
  main {{ max-width:1160px; margin:0 auto; padding:28px 20px 60px; }}
  h1 {{ margin:0 0 6px; font-size:24px; }}
  .sub {{ color:var(--muted); margin-bottom:20px; font-size:13px; }}
  .cards {{ display:grid; grid-template-columns:repeat(auto-fit,minmax(210px,1fr)); gap:12px; margin-bottom:24px; }}
  .card {{ background:var(--panel); border:1px solid var(--border); border-radius:8px; padding:14px; }}
  .k {{ color:var(--muted); font-size:11px; text-transform:uppercase; letter-spacing:.04em; }}
  .v {{ font-size:22px; font-weight:700; color:var(--accent); margin-top:4px; font-family:Consolas,monospace; }}
  .chart {{ background:var(--panel); border:1px solid var(--border); border-radius:8px; padding:12px; margin-bottom:16px; overflow:auto; }}
  .controls {{ display:flex; gap:10px; margin:16px 0; flex-wrap:wrap; }}
  input, select {{ background:var(--panel); color:var(--text); border:1px solid var(--border); border-radius:6px; padding:7px 10px; font-size:13px; }}
  table {{ width:100%; border-collapse:collapse; background:var(--panel); border:1px solid var(--border); border-radius:8px; overflow:hidden; font-size:12.5px; }}
  th, td {{ padding:8px 10px; border-bottom:1px solid var(--border); text-align:right; font-family:Consolas,monospace; }}
  th:first-child, td:first-child {{ text-align:left; }}
  th {{ background:#222630; cursor:pointer; font-family:Segoe UI,sans-serif; font-size:11.5px; }}
  .win-ox {{ color:#57c288; font-weight:700; }}
  .win-dt {{ color:#6fa6dc; font-weight:700; }}
</style>
</head>
<body>
<main>
  <h1>OxideKit vs DevToys 2.0: Performance Benchmark</h1>
  <div class="sub">{html.escape(sys_info['cpu_name'])} | {sys_info['ram_total_gib']} GiB RAM | {html.escape(sys_info['os'])} | OxideKit {html.escape(sys_info['oxidekit_git_commit'][:12])} vs DevToys v2.0.9.0</div>
  <div class="cards">
    <div class="card"><div class="k">GUI Size Reduction</div><div class="v">{pct_reduction(sz['devtoys_gui_bytes'], sz['oxidekit_gui_bytes']):.1f}%</div></div>
    <div class="card"><div class="k">CLI Size Reduction</div><div class="v">{pct_reduction(sz['devtoys_cli_bytes'], sz['oxidekit_cli_bytes']):.1f}%</div></div>
    <div class="card"><div class="k">Warm Startup Speedup</div><div class="v">{dt_w['t_interactive_ms']['median'] / max(ox_w['t_interactive_ms']['median'], 0.1):.2f}x</div></div>
    <div class="card"><div class="k">Idle RAM Reduction</div><div class="v">{pct_reduction(dt_w['idle_rss_mib']['median'], ox_w['idle_rss_mib']['median']):.1f}%</div></div>
  </div>
  {''.join(f'<div class="chart">{svg}</div>' for svg in svgs.values())}
  <h2>Functional Workloads</h2>
  <div class="controls">
    <input id="filter" placeholder="Filter scenario (e.g. sha256, json, 10mb)..."/>
    <select id="szFilter"><option value="">All sizes</option><option>1kb</option><option>100kb</option><option>1mb</option><option>10mb</option><option>100mb</option></select>
  </div>
  <table id="tbl"><thead><tr><th>Scenario</th><th>Size</th><th>OxideKit med (ms)</th><th>DevToys med (ms)</th><th>Speedup (DT/OX)</th><th>OxideKit MiB/s</th><th>DevToys MiB/s</th><th>OxideKit RSS</th><th>DevToys RSS</th><th>Equiv</th></tr></thead><tbody></tbody></table>
</main>
<script>
const data = {html_rows};
const tbody = document.querySelector('#tbl tbody');
function render() {{
  const q = document.getElementById('filter').value.toLowerCase();
  const sf = document.getElementById('szFilter').value;
  const rows = data.filter(r => (!q || r.id.toLowerCase().includes(q)) && (!sf || r.size_label === sf));
  tbody.innerHTML = rows.map(r => {{
    const oxm = r.oxidekit.median_ms ?? 'FAIL';
    const dtm = r.devtoys.median_ms ?? 'FAIL';
    const sp = r.speedup_dt_over_ox;
    const cls = sp == null ? '' : (sp >= 1 ? 'win-ox' : 'win-dt');
    return `<tr><td>${{r.id}}</td><td>${{r.size_label}}</td><td>${{oxm}}</td><td>${{dtm}}</td><td class="${{cls}}">${{sp != null ? sp.toFixed(2)+'x' : 'n/a'}}</td><td>${{r.oxidekit.throughput_mib_s ?? '-'}}</td><td>${{r.devtoys.throughput_mib_s ?? '-'}}</td><td>${{r.oxidekit.peak_rss_mib_median ?? '-'}} MiB</td><td>${{r.devtoys.peak_rss_mib_median ?? '-'}} MiB</td><td>${{r.equivalence_ok === true ? 'pass' : (r.equivalence_ok === false ? 'fail' : 'skip')}}</td></tr>`;
  }}).join('');
}}
document.getElementById('filter').addEventListener('input', render);
document.getElementById('szFilter').addEventListener('change', render);
render();
</script>
</body>
</html>"""
    (REPORTS / "index.html").write_text(html_doc, encoding="utf-8")
    print(f"Generated CSV, Markdown, SVG charts, and HTML report in {REPORTS}")


if __name__ == "__main__":
    main()
