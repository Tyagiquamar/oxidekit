#!/usr/bin/env python3
"""Benchmark mutually supported CLI workloads between OxideKit and DevToys 2.0.9.0 CLI.

Important DevToys.CLI v2.0.9.0 finding:
When stdin is redirected to EOF (PIPE or DEVNULL), DevToys.CLI appends an empty ""
argument causing System.CommandLine to exit 1 ("Unrecognized command or argument ''").
When stdout is redirected while stdin is attached to a console, it can block.
To invoke DevToys.CLI cleanly and apples-to-apples, we launch it with a hidden console
(CREATE_NEW_CONSOLE + SW_HIDE, unredirected stdin) and `-o <temp_output_file>`, and we
likewise redirect oxidekit.exe stdout to a matching temp output file.
"""

from __future__ import annotations

import json
import math
import os
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

import psutil

ROOT = Path(__file__).resolve().parent.parent.parent
OXIDEKIT_CLI = str(ROOT / "dist" / "windows-msvc" / "target" / "release" / "oxidekit.exe")
DEVTOYS_CLI = str(ROOT / "benchmarks" / "vendor" / "devtoys-cli" / "DevToys.CLI.exe")
DATASETS = ROOT / "benchmarks" / "datasets"
OUT_JSON = ROOT / "benchmarks" / "results" / "workloads_raw.json"

CREATE_NEW_CONSOLE = 0x00000010


def hidden_si() -> subprocess.STARTUPINFO:
    si = subprocess.STARTUPINFO()
    si.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    si.wShowWindow = 0  # SW_HIDE
    return si


def summarize(vals: list[float], size_bytes: int) -> dict:
    if not vals:
        return {"n": 0}
    s = sorted(vals)
    med = statistics.median(s)
    p95_idx = min(len(s) - 1, math.ceil(0.95 * len(s)) - 1)
    throughput = (size_bytes / (1024 * 1024)) / (med / 1000.0) if med > 0 and size_bytes > 0 else 0.0
    return {
        "n": len(s),
        "mean_ms": round(statistics.fmean(s), 3),
        "median_ms": round(med, 3),
        "stddev_ms": round(statistics.stdev(s), 3) if len(s) > 1 else 0.0,
        "p95_ms": round(s[p95_idx], 3),
        "min_ms": round(s[0], 3),
        "max_ms": round(s[-1], 3),
        "throughput_mib_s": round(throughput, 2),
    }


def run_once(cmd: list[str], is_devtoys: bool, out_file: Path | None, timeout_s: float = 45.0) -> dict:
    full_cmd = list(cmd)
    stdout_handle = None
    if is_devtoys:
        if out_file is not None:
            full_cmd.extend(["-o", str(out_file)])
        stdin_arg = None
        stdout_arg = None
        stderr_arg = None
        si = hidden_si()
        flags = CREATE_NEW_CONSOLE
    else:
        stdin_arg = subprocess.DEVNULL
        if out_file is not None:
            stdout_handle = out_file.open("wb")
            stdout_arg = stdout_handle
        else:
            stdout_arg = subprocess.DEVNULL
        stderr_arg = subprocess.DEVNULL
        si = None
        flags = 0

    t0 = time.perf_counter()
    peak_rss = 0
    peak_priv = 0
    cpu_s = 0.0
    timed_out = False
    crashed = False
    rc = None

    try:
        proc = subprocess.Popen(
            full_cmd,
            stdin=stdin_arg,
            stdout=stdout_arg,
            stderr=stderr_arg,
            startupinfo=si,
            creationflags=flags,
        )
        ps = psutil.Process(proc.pid)
        while True:
            if (time.perf_counter() - t0) > timeout_s:
                timed_out = True
                try:
                    ps.kill()
                except psutil.Error:
                    pass
                break
            try:
                mi = ps.memory_info()
                peak_rss = max(peak_rss, mi.rss)
                peak_priv = max(peak_priv, getattr(mi, "private", mi.vms))
                ct = ps.cpu_times()
                cpu_s = max(cpu_s, ct.user + ct.system)
            except psutil.Error:
                pass
            if proc.poll() is not None:
                break
            time.sleep(0.005)
        rc = proc.wait(timeout=3)
    except Exception:
        crashed = True
    finally:
        if stdout_handle is not None:
            stdout_handle.close()

    dt_ms = (time.perf_counter() - t0) * 1000.0
    if rc not in (0, None):
        crashed = True
    return {
        "ms": dt_ms,
        "rc": rc,
        "peak_rss_mib": round(peak_rss / (1024 * 1024), 2),
        "peak_priv_mib": round(peak_priv / (1024 * 1024), 2),
        "cpu_ms": round(cpu_s * 1000.0, 2),
        "timed_out": timed_out,
        "crashed": crashed,
    }


def validate_equivalence(op: str, ox_path: Path, dt_path: Path) -> tuple[bool, str]:
    ot = ox_path.read_text(encoding="utf-8", errors="replace").strip()
    dt = dt_path.read_text(encoding="utf-8", errors="replace").strip()
    if op in ("json_format", "json_minify", "yaml_to_json", "jsonpath"):
        try:
            oj = json.loads(ot)
            dj = json.loads(dt)
            return oj == dj, "canonical JSON equal" if oj == dj else "JSON mismatch"
        except Exception as e:
            return False, f"JSON parse err: {e}"
    if op in ("base64_encode", "base64_decode"):
        ok = ot.replace("\r\n", "\n") == dt.replace("\r\n", "\n")
        return ok, "exact match" if ok else f"diff len ox={len(ot)} dt={len(dt)}"
    if op == "json_to_yaml":
        ok = ("records:" in ot) and ("records:" in dt) and len(ot) > 0 and len(dt) > 0
        return ok, f"both emitted YAML (ox={len(ot)}B, dt={len(dt)}B)"
    return len(ot) > 0 and len(dt) > 0, f"non-empty (ox={len(ot)}B, dt={len(dt)}B)"


def build_scenarios(manifest: dict) -> list[dict]:
    s: list[dict] = []
    for sz in ["1kb", "100kb", "1mb", "10mb"]:
        jf = DATASETS / f"json_{sz}.json"
        jp = DATASETS / f"json_pretty_{sz}.json"
        yf = DATASETS / f"yaml_{sz}.yaml"
        tf = DATASETS / f"text_{sz}.txt"
        bf = DATASETS / f"b64_{sz}.b64"
        expected_sha = manifest["files"][tf.name]["sha256"]

        s.extend([
            {
                "id": f"json_format_{sz}",
                "op": "json_format",
                "size_label": sz,
                "input_bytes": jf.stat().st_size,
                "ox": [OXIDEKIT_CLI, "json", "format", str(jf), "--indent", "2"],
                "dt": [DEVTOYS_CLI, "jsonf", "-i", str(jf), "--indentation", "TwoSpaces"],
                "uses_out_file": True,
                "validate": sz in ("1kb", "100kb", "1mb"),
            },
            {
                "id": f"json_minify_{sz}",
                "op": "json_minify",
                "size_label": sz,
                "input_bytes": jp.stat().st_size,
                "ox": [OXIDEKIT_CLI, "json", "minify", str(jp)],
                "dt": [DEVTOYS_CLI, "jsonf", "-i", str(jp), "--indentation", "Minified"],
                "uses_out_file": True,
                "validate": sz in ("1kb", "100kb", "1mb"),
            },
            {
                "id": f"json_to_yaml_{sz}",
                "op": "json_to_yaml",
                "size_label": sz,
                "input_bytes": jf.stat().st_size,
                "ox": [OXIDEKIT_CLI, "convert", str(jf), "--from", "json", "--to", "yaml"],
                "dt": [DEVTOYS_CLI, "jsontoyaml", "-i", str(jf), "-c", "JsonToYaml"],
                "uses_out_file": True,
                "validate": sz in ("1kb", "100kb"),
            },
            {
                "id": f"yaml_to_json_{sz}",
                "op": "yaml_to_json",
                "size_label": sz,
                "input_bytes": yf.stat().st_size,
                "ox": [OXIDEKIT_CLI, "convert", str(yf), "--from", "yaml", "--to", "json"],
                "dt": [DEVTOYS_CLI, "jsontoyaml", "-i", str(yf), "-c", "YamlToJson"],
                "uses_out_file": True,
                "validate": sz in ("1kb", "100kb"),
                "iters_override": 10 if sz == "10mb" else None,
            },
            {
                "id": f"base64_encode_{sz}",
                "op": "base64_encode",
                "size_label": sz,
                "input_bytes": tf.stat().st_size,
                "ox": [OXIDEKIT_CLI, "base64", "encode", str(tf)],
                "dt": [DEVTOYS_CLI, "b64", "-i", str(tf), "-c", "Encode"],
                "uses_out_file": True,
                "validate": sz in ("1kb", "100kb", "1mb"),
            },
            {
                "id": f"base64_decode_{sz}",
                "op": "base64_decode",
                "size_label": sz,
                "input_bytes": bf.stat().st_size,
                "ox": [OXIDEKIT_CLI, "base64", "decode", str(bf)],
                "dt": [DEVTOYS_CLI, "b64", "-i", str(bf), "-c", "Decode"],
                "uses_out_file": True,
                "validate": sz in ("1kb", "100kb", "1mb"),
            },
            {
                "id": f"sha256_{sz}",
                "op": "sha256",
                "size_label": sz,
                "input_bytes": tf.stat().st_size,
                "ox": [OXIDEKIT_CLI, "hash", "--algorithm", "sha256", str(tf)],
                # DevToys.CLI checksum verifies expected digest and returns exit 0 on match
                "dt": [DEVTOYS_CLI, "checksum", "-i", str(tf), "-a", "Sha256", "-s", "-c", expected_sha],
                "uses_out_file": False,
                "validate": False,
                "expected_sha": expected_sha,
            },
            {
                "id": f"jsonpath_{sz}",
                "op": "jsonpath",
                "size_label": sz,
                "input_bytes": jf.stat().st_size,
                "ox": [OXIDEKIT_CLI, "json", "query", "$.records[*].service", str(jf)],
                "dt": [DEVTOYS_CLI, "jpt", "-j", str(jf), "-p", "$.records[*].service"],
                "uses_out_file": True,
                "validate": sz in ("1kb", "100kb", "1mb"),
            },
        ])

    tf100 = DATASETS / "text_100mb.txt"
    sha100 = manifest["files"][tf100.name]["sha256"]
    jf100 = DATASETS / "json_100mb.json"
    s.append({
        "id": "sha256_100mb",
        "op": "sha256",
        "size_label": "100mb",
        "input_bytes": tf100.stat().st_size,
        "ox": [OXIDEKIT_CLI, "hash", "--algorithm", "sha256", str(tf100)],
        "dt": [DEVTOYS_CLI, "checksum", "-i", str(tf100), "-a", "Sha256", "-s", "-c", sha100],
        "uses_out_file": False,
        "validate": False,
        "expected_sha": sha100,
        "iters_override": 10,
        "timeout_s": 60.0,
    })
    s.append({
        "id": "json_format_100mb",
        "op": "json_format",
        "size_label": "100mb",
        "input_bytes": jf100.stat().st_size,
        "ox": [OXIDEKIT_CLI, "json", "format", str(jf100), "--indent", "2"],
        "dt": [DEVTOYS_CLI, "jsonf", "-i", str(jf100), "--indentation", "TwoSpaces"],
        "uses_out_file": True,
        "validate": False,
        "iters_override": 5,
        "timeout_s": 60.0,
    })
    return s


UNSUPPORTED = [
    {"operation": "GZIP compress / decompress", "oxidekit": "Not implemented", "devtoys_cli": "Supported (gzip)"},
    {"operation": "XML pretty formatting", "oxidekit": "Conversion only (no standalone formatter)", "devtoys_cli": "Supported (xmlf)"},
    {"operation": "SQL formatting (CLI)", "oxidekit": "Library/GUI only (not wired in CLI)", "devtoys_cli": "Supported (sqlf)"},
    {"operation": "Image conversion", "oxidekit": "Not implemented", "devtoys_cli": "Supported (imageconverter)"},
    {"operation": "URL encode/decode (stdout-only CLI)", "oxidekit": "Supported (url encode/decode)", "devtoys_cli": "DevToys.CLI url has no -o flag and appends empty arg when stdout/stdin redirected (v2.0.9.0 bug)"},
    {"operation": "UUID generation (stdout-only CLI)", "oxidekit": "Supported (uuid)", "devtoys_cli": "DevToys.CLI uuid has no -o flag and fails under redirected stdin/stdout (v2.0.9.0 bug)"},
    {"operation": "Regex file search", "oxidekit": "Supported (regex search)", "devtoys_cli": "Not in DevToys 2.0 CLI (GUI-only)"},
    {"operation": "Text / JSON structural diff", "oxidekit": "Supported (diff)", "devtoys_cli": "Not in DevToys 2.0 CLI (listcompare only)"},
    {"operation": "Large JSONL / Parquet inspection", "oxidekit": "Supported (data inspect)", "devtoys_cli": "Not in DevToys 2.0"},
]


def main() -> None:
    manifest = json.loads((DATASETS / "manifest.json").read_text(encoding="utf-8"))
    default_iters = int(os.environ.get("OXIDE_WORKLOAD_ITERS", "30"))
    warmup_iters = int(os.environ.get("OXIDE_WARMUP_ITERS", "3"))
    scenarios = build_scenarios(manifest)
    results = []

    with tempfile.TemporaryDirectory(prefix="oxidekit_bench_") as tmpdir:
        ox_out = Path(tmpdir) / "ox_out.tmp"
        dt_out = Path(tmpdir) / "dt_out.tmp"

        print(f"Running {len(scenarios)} mutually supported CLI scenarios (default {default_iters} iters, {warmup_iters} warmup, ABBA alternating)", flush=True)
        for idx, sc in enumerate(scenarios, 1):
            iters = sc.get("iters_override") or default_iters
            timeout_s = sc.get("timeout_s", 45.0)
            uses_out = sc["uses_out_file"]
            print(f"[{idx}/{len(scenarios)}] {sc['id']} (iters={iters})...", flush=True)

            equiv_ok = None
            equiv_note = "skipped"
            if sc.get("expected_sha"):
                # Verify OxideKit output matches manifest SHA-256 and DevToys checksum returns exit 0
                r_ox = run_once(sc["ox"], False, ox_out, timeout_s=timeout_s)
                r_dt = run_once(sc["dt"], True, None, timeout_s=timeout_s)
                ox_sha = ox_out.read_text(encoding="utf-8", errors="replace").strip().lower()
                equiv_ok = (r_ox["rc"] == 0) and (r_dt["rc"] == 0) and (ox_sha == sc["expected_sha"].lower())
                equiv_note = f"SHA-256 verified by both (ox_rc={r_ox['rc']}, dt_rc={r_dt['rc']})"
            elif sc.get("validate"):
                r_ox = run_once(sc["ox"], False, ox_out, timeout_s=timeout_s)
                r_dt = run_once(sc["dt"], True, dt_out, timeout_s=timeout_s)
                if r_ox["timed_out"] or r_dt["timed_out"]:
                    equiv_ok = False
                    equiv_note = f"timeout during validation (ox={r_ox['timed_out']}, dt={r_dt['timed_out']})"
                elif r_ox["rc"] != 0 or r_dt["rc"] != 0:
                    equiv_ok = False
                    equiv_note = f"exit error (ox={r_ox['rc']}, dt={r_dt['rc']})"
                else:
                    equiv_ok, equiv_note = validate_equivalence(sc["op"], ox_out, dt_out)

            # Warmup
            for _ in range(min(warmup_iters, 2 if iters <= 10 else warmup_iters)):
                run_once(sc["ox"], False, ox_out if uses_out else None, timeout_s=timeout_s)
                run_once(sc["dt"], True, dt_out if uses_out else None, timeout_s=timeout_s)

            ox_times, dt_times = [], []
            ox_rss, dt_rss = [], []
            ox_priv, dt_priv = [], []
            ox_cpu, dt_cpu = [], []
            ox_fail, dt_fail = 0, 0
            ox_to, dt_to = 0, 0

            pairs = [("ox", "dt"), ("dt", "ox")]
            for i in range(iters):
                for who in pairs[i % 2]:
                    is_dt = who == "dt"
                    out_p = (dt_out if is_dt else ox_out) if uses_out else None
                    r = run_once(sc[who], is_dt, out_p, timeout_s=timeout_s)
                    if is_dt:
                        if r["timed_out"]:
                            dt_to += 1
                        elif r["crashed"]:
                            dt_fail += 1
                        else:
                            dt_times.append(r["ms"])
                            dt_rss.append(r["peak_rss_mib"])
                            dt_priv.append(r["peak_priv_mib"])
                            dt_cpu.append(r["cpu_ms"])
                    else:
                        if r["timed_out"]:
                            ox_to += 1
                        elif r["crashed"]:
                            ox_fail += 1
                        else:
                            ox_times.append(r["ms"])
                            ox_rss.append(r["peak_rss_mib"])
                            ox_priv.append(r["peak_priv_mib"])
                            ox_cpu.append(r["cpu_ms"])
                if i == 1 and ((ox_to == 2 and not ox_times) or (dt_to == 2 and not dt_times)):
                    print("    early stop after 2 consecutive timeouts", flush=True)
                    break

            ox_s = summarize(ox_times, sc["input_bytes"])
            dt_s = summarize(dt_times, sc["input_bytes"])
            speedup = None
            if ox_s.get("median_ms") and dt_s.get("median_ms") and ox_s["median_ms"] > 0:
                speedup = round(dt_s["median_ms"] / ox_s["median_ms"], 2)

            row = {
                "id": sc["id"],
                "op": sc["op"],
                "size_label": sc["size_label"],
                "input_bytes": sc["input_bytes"],
                "equivalence_ok": equiv_ok,
                "equivalence_note": equiv_note,
                "oxidekit": {
                    **ox_s,
                    "peak_rss_mib_median": round(statistics.median(ox_rss), 2) if ox_rss else None,
                    "peak_priv_mib_median": round(statistics.median(ox_priv), 2) if ox_priv else None,
                    "cpu_ms_median": round(statistics.median(ox_cpu), 2) if ox_cpu else None,
                    "crashes": ox_fail,
                    "timeouts": ox_to,
                },
                "devtoys": {
                    **dt_s,
                    "peak_rss_mib_median": round(statistics.median(dt_rss), 2) if dt_rss else None,
                    "peak_priv_mib_median": round(statistics.median(dt_priv), 2) if dt_priv else None,
                    "cpu_ms_median": round(statistics.median(dt_cpu), 2) if dt_cpu else None,
                    "crashes": dt_fail,
                    "timeouts": dt_to,
                },
                "speedup_dt_over_ox": speedup,
            }
            results.append(row)
            print(
                f"    ox={ox_s.get('median_ms', 'FAIL')}ms  dt={dt_s.get('median_ms', 'FAIL')}ms  "
                f"speedup={speedup}x  equiv={equiv_ok} ({equiv_note})",
                flush=True,
            )

    payload = {
        "versions": {
            "oxidekit_cli": "0.1.0 (MSVC release)",
            "devtoys_cli": "v2.0.9.0 (2.0-preview.9)",
        },
        "iterations_default": default_iters,
        "warmup_iterations": warmup_iters,
        "alternation": "ABBA per iteration",
        "invocation_note": "DevToys.CLI v2.0.9.0 invoked with hidden console (CREATE_NEW_CONSOLE + SW_HIDE, stdin=None) and -o <file> to work around its upstream redirected-stdin parsing bug. OxideKit stdout redirected to a matching temp file.",
        "scenarios": results,
        "unsupported_matrix": UNSUPPORTED,
    }
    OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
    OUT_JSON.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    print(f"Saved workload results to {OUT_JSON}", flush=True)


if __name__ == "__main__":
    main()
