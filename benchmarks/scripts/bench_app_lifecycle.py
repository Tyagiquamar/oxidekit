#!/usr/bin/env python3
"""Measure OxideKit vs DevToys 2.0 desktop lifecycle, full process-tree memory, CPU, and UI responsiveness."""

from __future__ import annotations

import ctypes
import ctypes.wintypes as wt
import json
import math
import os
import platform
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

import psutil

ROOT = Path(__file__).resolve().parent.parent.parent
OXIDEKIT_APP = ROOT / "dist" / "windows-msvc" / "target" / "release" / "oxidekit-app.exe"
OXIDEKIT_CLI = ROOT / "dist" / "windows-msvc" / "target" / "release" / "oxidekit.exe"
DEVTOYS_DIR = ROOT / "benchmarks" / "vendor" / "devtoys-gui"
DEVTOYS_APP = DEVTOYS_DIR / "DevToys.exe"
DEVTOYS_CLI_DIR = ROOT / "benchmarks" / "vendor" / "devtoys-cli"
OUT_JSON = ROOT / "benchmarks" / "results" / "lifecycle_raw.json"

user32 = ctypes.WinDLL("user32", use_last_error=True)
WM_NULL = 0x0000
SMTO_ABORTIFHUNG = 0x0002
WNDENUMPROC = ctypes.WINFUNCTYPE(ctypes.c_bool, wt.HWND, wt.LPARAM)


def find_visible_windows(pids: set[int]) -> list[int]:
    hwnds: list[int] = []

    def cb(hwnd: int, _lparam: int) -> bool:
        if not user32.IsWindowVisible(hwnd) or not user32.IsWindowEnabled(hwnd):
            return True
        pid = wt.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value in pids:
            rect = wt.RECT()
            user32.GetWindowRect(hwnd, ctypes.byref(rect))
            if (rect.right - rect.left) >= 300 and (rect.bottom - rect.top) >= 200:
                hwnds.append(hwnd)
        return True

    user32.EnumWindows(WNDENUMPROC(cb), 0)
    return hwnds


def ping_window_ms(hwnd: int, timeout_ms: int = 5000) -> float | None:
    res = ctypes.c_size_t()
    t0 = time.perf_counter()
    ok = user32.SendMessageTimeoutW(hwnd, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, timeout_ms, ctypes.byref(res))
    dt = (time.perf_counter() - t0) * 1000.0
    if not ok:
        return None
    return dt


def process_tree_pids(root_pid: int) -> set[int]:
    pids = {root_pid}
    try:
        root = psutil.Process(root_pid)
        for child in root.children(recursive=True):
            pids.add(child.pid)
    except psutil.Error:
        pass
    return pids


def sample_tree_resources(root_pid: int) -> tuple[int, int, float, int]:
    """Return (rss_bytes, private_bytes, total_cpu_seconds, proc_count) across full process tree."""
    rss = 0
    priv = 0
    cpu_s = 0.0
    count = 0
    try:
        root = psutil.Process(root_pid)
        procs = [root] + root.children(recursive=True)
    except psutil.Error:
        return (0, 0, 0.0, 0)
    for p in procs:
        try:
            mi = p.memory_info()
            rss += mi.rss
            priv += getattr(mi, "private", mi.vms)
            ct = p.cpu_times()
            cpu_s += ct.user + ct.system
            count += 1
        except psutil.Error:
            continue
    return (rss, priv, cpu_s, count)


def kill_tree(root_pid: int) -> None:
    try:
        root = psutil.Process(root_pid)
        children = root.children(recursive=True)
        for c in children:
            try:
                c.terminate()
            except psutil.Error:
                pass
        try:
            root.terminate()
        except psutil.Error:
            pass
        _, alive = psutil.wait_procs(children + [root], timeout=3)
        for p in alive:
            try:
                p.kill()
            except psutil.Error:
                pass
    except psutil.Error:
        pass


def dir_size_bytes(path: Path) -> int:
    if path.is_file():
        return path.stat().st_size
    return sum(p.stat().st_size for p in path.rglob("*") if p.is_file())


def summarize(vals: list[float]) -> dict:
    if not vals:
        return {"n": 0}
    s = sorted(vals)
    p95_idx = min(len(s) - 1, math.ceil(0.95 * len(s)) - 1)
    return {
        "n": len(s),
        "mean": round(statistics.fmean(s), 3),
        "median": round(statistics.median(s), 3),
        "stddev": round(statistics.stdev(s), 3) if len(s) > 1 else 0.0,
        "p95": round(s[p95_idx], 3),
        "min": round(s[0], 3),
        "max": round(s[-1], 3),
    }


def measure_launch(
    app_name: str,
    exe: Path,
    cwd: Path,
    wait_webview2: bool,
    idle_settle_s: float = 2.5,
    timeout_s: float = 30.0,
) -> dict:
    t_start = time.perf_counter()
    proc = subprocess.Popen(
        [str(exe)],
        cwd=str(cwd),
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    t_window_ms: float | None = None
    t_interactive_ms: float | None = None
    peak_rss = 0
    peak_priv = 0
    max_procs = 1
    hwnd = 0
    crashed = False
    timed_out = False

    try:
        while True:
            elapsed = time.perf_counter() - t_start
            if proc.poll() is not None:
                crashed = True
                break
            if elapsed > timeout_s:
                timed_out = True
                break
            pids = process_tree_pids(proc.pid)
            rss, priv, _cpu, cnt = sample_tree_resources(proc.pid)
            peak_rss = max(peak_rss, rss)
            peak_priv = max(peak_priv, priv)
            max_procs = max(max_procs, cnt)

            if t_window_ms is None:
                hwnds = find_visible_windows(pids)
                if hwnds:
                    hwnd = hwnds[0]
                    t_window_ms = elapsed * 1000.0
            if t_window_ms is not None and t_interactive_ms is None:
                # For WebView2 apps (DevToys 2.0), wait until at least one msedgewebview2 child exists too.
                ready = True
                if wait_webview2:
                    has_wv = False
                    for pid in pids:
                        try:
                            if "msedgewebview2" in psutil.Process(pid).name().lower():
                                has_wv = True
                                break
                        except psutil.Error:
                            pass
                    ready = has_wv
                if ready:
                    resp = ping_window_ms(hwnd, timeout_ms=2000)
                    if resp is not None:
                        t_interactive_ms = (time.perf_counter() - t_start) * 1000.0
                        break
            time.sleep(0.02)

        idle_rss = 0
        idle_priv = 0
        idle_cpu_pct = 0.0
        total_cpu_s = 0.0
        ping_ms = None
        proc_count_idle = 0

        if not crashed and not timed_out and hwnd:
            time.sleep(idle_settle_s)
            r0, p0, c0, cnt0 = sample_tree_resources(proc.pid)
            t_cpu0 = time.perf_counter()
            time.sleep(1.0)
            r1, p1, c1, cnt1 = sample_tree_resources(proc.pid)
            dt_cpu = time.perf_counter() - t_cpu0
            idle_rss = r1
            idle_priv = p1
            peak_rss = max(peak_rss, r0, r1)
            peak_priv = max(peak_priv, p0, p1)
            idle_cpu_pct = max(0.0, (c1 - c0) / max(dt_cpu, 0.001) * 100.0)
            total_cpu_s = c1
            proc_count_idle = cnt1
            ping_ms = ping_window_ms(hwnd, timeout_ms=5000)
    finally:
        kill_tree(proc.pid)
        time.sleep(0.4)

    return {
        "app": app_name,
        "crashed": crashed,
        "timed_out": timed_out,
        "t_window_ms": round(t_window_ms, 2) if t_window_ms is not None else None,
        "t_interactive_ms": round(t_interactive_ms, 2) if t_interactive_ms is not None else None,
        "idle_rss_mib": round(idle_rss / (1024 * 1024), 2),
        "idle_private_mib": round(idle_priv / (1024 * 1024), 2),
        "peak_rss_mib": round(peak_rss / (1024 * 1024), 2),
        "peak_private_mib": round(peak_priv / (1024 * 1024), 2),
        "idle_cpu_pct": round(idle_cpu_pct, 3),
        "startup_cpu_s": round(total_cpu_s, 3),
        "idle_proc_count": proc_count_idle,
        "max_proc_count": max_procs,
        "wm_null_ping_ms": round(ping_ms, 3) if ping_ms is not None else None,
    }


def collect_system_info() -> dict:
    info: dict = {
        "os": platform.platform(),
        "python": sys.version.split()[0],
        "psutil": psutil.__version__,
        "cpu_count_physical": psutil.cpu_count(logical=False),
        "cpu_count_logical": psutil.cpu_count(logical=True),
        "ram_total_gib": round(psutil.virtual_memory().total / (1024**3), 2),
        "ram_free_start_gib": round(psutil.virtual_memory().available / (1024**3), 2),
    }
    try:
        info["oxidekit_git_commit"] = subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=str(ROOT), text=True
        ).strip()
    except Exception:
        info["oxidekit_git_commit"] = "unknown"
    try:
        info["power_scheme"] = subprocess.check_output(
            ["powercfg", "/getactivescheme"], text=True
        ).strip()
    except Exception:
        info["power_scheme"] = "unknown"
    try:
        info["cpu_name"] = subprocess.check_output(
            [
                "powershell",
                "-NoProfile",
                "-Command",
                "(Get-CimInstance Win32_Processor | Select-Object -First 1 -ExpandProperty Name)",
            ],
            text=True,
        ).strip()
    except Exception:
        info["cpu_name"] = platform.processor()
    return info


def main() -> None:
    warm_iters = int(os.environ.get("OXIDE_LIFECYCLE_ITERS", "30"))
    cold_iters = int(os.environ.get("OXIDE_COLD_ITERS", "1"))
    print(f"Lifecycle benchmark: {cold_iters} cold + {warm_iters} warm iterations (ABBA alternating)")

    # Installed sizes
    oxide_gui_bytes = dir_size_bytes(OXIDEKIT_APP)
    oxide_cli_bytes = dir_size_bytes(OXIDEKIT_CLI)
    dt_gui_bytes = dir_size_bytes(DEVTOYS_DIR)
    dt_cli_bytes = dir_size_bytes(DEVTOYS_CLI_DIR)

    wv2_root = Path(r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application")
    wv2_versions = [p.name for p in wv2_root.iterdir() if p.is_dir() and p.name[0].isdigit()] if wv2_root.exists() else []
    wv2_bytes = dir_size_bytes(wv2_root / wv2_versions[-1]) if wv2_versions else 0

    sizes = {
        "oxidekit_gui_bytes": oxide_gui_bytes,
        "oxidekit_cli_bytes": oxide_cli_bytes,
        "devtoys_gui_bytes": dt_gui_bytes,
        "devtoys_cli_bytes": dt_cli_bytes,
        "shared_webview2_version": wv2_versions[-1] if wv2_versions else None,
        "shared_webview2_bytes": wv2_bytes,
        "note": "WebView2 Runtime is OS-shared and reported separately; not added to DevToys portable folder size.",
    }

    # Cold launch (first invocation before any warmup; Windows NTFS standby cache cannot be dropped without admin RAMMap).
    cold_runs = {"oxidekit": [], "devtoys": []}
    for i in range(cold_iters):
        print(f"  [cold {i + 1}/{cold_iters}] OxideKit...")
        cold_runs["oxidekit"].append(measure_launch("oxidekit", OXIDEKIT_APP, ROOT, False))
        print(f"  [cold {i + 1}/{cold_iters}] DevToys 2.0...")
        cold_runs["devtoys"].append(measure_launch("devtoys", DEVTOYS_APP, DEVTOYS_DIR, True))

    # Warmup (2 runs each, discarded)
    print("  [warmup] 2 iterations per app (discarded)...")
    for _ in range(2):
        measure_launch("oxidekit", OXIDEKIT_APP, ROOT, False, idle_settle_s=0.5)
        measure_launch("devtoys", DEVTOYS_APP, DEVTOYS_DIR, True, idle_settle_s=0.5)

    # Measured warm runs using ABBA alternation to cancel thermal/ordering bias
    warm_runs: dict[str, list[dict]] = {"oxidekit": [], "devtoys": []}
    order_pairs = [("oxidekit", "devtoys"), ("devtoys", "oxidekit")]
    for i in range(warm_iters):
        pair = order_pairs[i % 2]
        for app in pair:
            if app == "oxidekit":
                rec = measure_launch("oxidekit", OXIDEKIT_APP, ROOT, False, idle_settle_s=1.5)
            else:
                rec = measure_launch("devtoys", DEVTOYS_APP, DEVTOYS_DIR, True, idle_settle_s=2.0)
            warm_runs[app].append(rec)
        print(
            f"  [warm {i + 1}/{warm_iters}] "
            f"OxideKit={warm_runs['oxidekit'][-1]['t_interactive_ms']}ms ({warm_runs['oxidekit'][-1]['idle_rss_mib']}MiB) | "
            f"DevToys={warm_runs['devtoys'][-1]['t_interactive_ms']}ms ({warm_runs['devtoys'][-1]['idle_rss_mib']}MiB, {warm_runs['devtoys'][-1]['idle_proc_count']} procs)"
        )

    def agg(records: list[dict]) -> dict:
        keys = [
            "t_window_ms",
            "t_interactive_ms",
            "idle_rss_mib",
            "idle_private_mib",
            "peak_rss_mib",
            "peak_private_mib",
            "idle_cpu_pct",
            "startup_cpu_s",
            "wm_null_ping_ms",
        ]
        out = {
            "crashes": sum(1 for r in records if r["crashed"]),
            "timeouts": sum(1 for r in records if r["timed_out"]),
        }
        for k in keys:
            vals = [r[k] for r in records if r[k] is not None and not r["crashed"] and not r["timed_out"]]
            out[k] = summarize(vals)
        return out

    result = {
        "system": collect_system_info(),
        "versions": {
            "oxidekit": "0.1.0 (MSVC release)",
            "devtoys": "v2.0.9.0 (2.0-preview.9, official GitHub portable zip)",
        },
        "methodology_notes": {
            "cold_cache_caveat": "Cold start runs once before warmup. Windows NTFS standby cache is NOT flushed because no elevated RAMMap/admin privilege is assumed.",
            "child_processes": "All descendant processes (including msedgewebview2.exe tree for DevToys 2.0) are summed for RSS, Private Memory, CPU %, and CPU time.",
            "interactive_criterion": "First visible enabled window >= 300x200 that answers SendMessageTimeoutW(WM_NULL, SMTO_ABORTIFHUNG) plus, for DevToys 2.0, at least one running msedgewebview2 child process.",
            "alternation": "ABBA order per iteration (OxideKit, DevToys then DevToys, OxideKit).",
        },
        "installed_sizes": sizes,
        "cold_runs": cold_runs,
        "warm_runs": warm_runs,
        "warm_summary": {
            "oxidekit": agg(warm_runs["oxidekit"]),
            "devtoys": agg(warm_runs["devtoys"]),
        },
    }
    OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
    OUT_JSON.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(f"Saved lifecycle results to {OUT_JSON}")


if __name__ == "__main__":
    main()
