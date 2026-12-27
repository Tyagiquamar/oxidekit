#!/usr/bin/env python3
"""Generate deterministic benchmark datasets with fixed seed for OxideKit vs DevToys 2.0."""

from __future__ import annotations

import base64
import hashlib
import json
import random
import urllib.parse
from pathlib import Path

SEED = 20261227
OUT_DIR = Path(__file__).resolve().parent.parent / "datasets"

# Sizes in bytes (exact decimal targets for clear reporting).
SIZES = {
    "1kb": 1_000,
    "100kb": 100_000,
    "1mb": 1_000_000,
    "10mb": 10_000_000,
    "100mb": 100_000_000,
}

SERVICES = ["ingest", "auth", "parser", "query", "worker", "export", "cache", "billing"]
LEVELS = ["INFO", "WARN", "ERROR", "DEBUG"]


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def make_record(rng: random.Random, idx: int) -> dict:
    return {
        "id": idx,
        "service": SERVICES[idx % len(SERVICES)],
        "level": LEVELS[idx % len(LEVELS)],
        "ok": idx % 7 != 0,
        "latency_ms": round(rng.uniform(0.2, 480.0), 3),
        "user": f"dev_{idx % 500}@example.org",
        "ts": f"2026-12-27T{idx % 24:02d}:{idx % 60:02d}:{idx % 60:02d}Z",
        "tags": ["rust", "desktop", SERVICES[idx % len(SERVICES)]],
    }


def write_json_sized(rng: random.Random, target_bytes: int, path_compact: Path, path_pretty: Path | None) -> int:
    count = 0
    with path_compact.open("w", encoding="utf-8", newline="\n") as f:
        f.write('{"records":[')
        written = 12
        first = True
        while written < target_bytes:
            rec = make_record(rng, count)
            s = json.dumps(rec, separators=(",", ":"))
            prefix = "" if first else ","
            f.write(prefix)
            f.write(s)
            written += len(prefix) + len(s)
            first = False
            count += 1
        f.write("]}")
    if path_pretty is not None:
        raw = json.loads(path_compact.read_text(encoding="utf-8"))
        path_pretty.write_text(json.dumps(raw, indent=2) + "\n", encoding="utf-8", newline="\n")
    return count


def write_text_sized(rng: random.Random, target_bytes: int, path: Path) -> None:
    with path.open("w", encoding="utf-8", newline="\n") as f:
        written = 0
        idx = 0
        while written < target_bytes:
            lvl = LEVELS[idx % len(LEVELS)]
            svc = SERVICES[idx % len(SERVICES)]
            line = (
                f"2026-12-27T{idx % 24:02d}:{idx % 60:02d}:{idx % 60:02d}Z "
                f"{lvl} [{svc}] req={idx:08d} user=dev_{idx % 500}@example.org "
                f"latency_ms={rng.randint(1, 950)} status={200 if idx % 11 else 503}\n"
            )
            f.write(line)
            written += len(line)
            idx += 1


def write_diff_pair(src: Path, out_a: Path, out_b: Path, rng: random.Random) -> None:
    lines = src.read_text(encoding="utf-8").splitlines(keepends=True)
    out_a.write_text("".join(lines), encoding="utf-8", newline="\n")
    mutated: list[str] = []
    for i, line in enumerate(lines):
        r = rng.random()
        if r < 0.02:
            continue
        if r < 0.05:
            mutated.append(line.replace("INFO", "NOTICE").replace("status=200", "status=201"))
        else:
            mutated.append(line)
        if r > 0.985:
            mutated.append(f"2026-12-27T23:59:59Z INFO [audit] inserted_line={i}\n")
    out_b.write_text("".join(mutated), encoding="utf-8", newline="\n")


def write_yaml_from_json(json_path: Path, yaml_path: Path) -> None:
    data = json.loads(json_path.read_text(encoding="utf-8"))
    with yaml_path.open("w", encoding="utf-8", newline="\n") as f:
        f.write("records:\n")
        for rec in data["records"]:
            f.write(f"  - id: {rec['id']}\n")
            f.write(f"    service: {rec['service']}\n")
            f.write(f"    level: {rec['level']}\n")
            f.write(f"    ok: {'true' if rec['ok'] else 'false'}\n")
            f.write(f"    latency_ms: {rec['latency_ms']}\n")
            f.write(f"    user: \"{rec['user']}\"\n")
            f.write(f"    ts: \"{rec['ts']}\"\n")
            f.write(f"    tags:\n")
            for t in rec["tags"]:
                f.write(f"      - {t}\n")


def write_xml_sized(target_bytes: int, path: Path) -> None:
    with path.open("w", encoding="utf-8", newline="\n") as f:
        f.write("<events>")
        written = 8
        idx = 0
        while written < target_bytes:
            chunk = (
                f"<event id=\"{idx}\" level=\"{LEVELS[idx % len(LEVELS)]}\">"
                f"<service>{SERVICES[idx % len(SERVICES)]}</service>"
                f"<latency>{(idx * 13) % 500}</latency></event>"
            )
            f.write(chunk)
            written += len(chunk)
            idx += 1
        f.write("</events>")


def write_sql_sized(target_bytes: int, path: Path) -> None:
    with path.open("w", encoding="utf-8", newline="\n") as f:
        written = 0
        idx = 0
        while written < target_bytes:
            q = (
                f"select u.id,u.email,count(o.id) as order_count,sum(o.total_cents) as revenue "
                f"from users u inner join orders o on o.user_id=u.id "
                f"where o.created_at>='2026-01-01' and u.tier='tier_{idx % 4}' "
                f"group by u.id,u.email order by revenue desc limit 50;\n"
            )
            f.write(q)
            written += len(q)
            idx += 1


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    rng = random.Random(SEED)
    manifest: dict = {"seed": SEED, "files": {}}

    def record(p: Path) -> None:
        manifest["files"][p.name] = {"bytes": p.stat().st_size, "sha256": sha256_file(p)}

    for label, target in SIZES.items():
        text_p = OUT_DIR / f"text_{label}.txt"
        write_text_sized(rng, target, text_p)
        record(text_p)

        json_c = OUT_DIR / f"json_{label}.json"
        json_p = OUT_DIR / f"json_pretty_{label}.json" if target <= 10_000_000 else None
        write_json_sized(rng, target, json_c, json_p)
        record(json_c)
        if json_p is not None:
            record(json_p)

        if target <= 10_000_000:
            yaml_p = OUT_DIR / f"yaml_{label}.yaml"
            write_yaml_from_json(json_c, yaml_p)
            record(yaml_p)

            da = OUT_DIR / f"diff_a_{label}.txt"
            db = OUT_DIR / f"diff_b_{label}.txt"
            write_diff_pair(text_p, da, db, rng)
            record(da)
            record(db)

            xml_p = OUT_DIR / f"xml_{label}.xml"
            write_xml_sized(target, xml_p)
            record(xml_p)

            sql_p = OUT_DIR / f"sql_{label}.sql"
            write_sql_sized(target, sql_p)
            record(sql_p)

        if target <= 10_000_000:
            raw_bytes = text_p.read_bytes()
            b64_p = OUT_DIR / f"b64_{label}.b64"
            b64_p.write_bytes(base64.b64encode(raw_bytes))
            record(b64_p)

            url_p = OUT_DIR / f"url_{label}.url"
            url_p.write_text(urllib.parse.quote_plus(raw_bytes.decode("utf-8")), encoding="utf-8")
            record(url_p)

    # Also generate a compact 100 MB Base64 file for large-input decode test? Keep 10 MB to stay gentle on disk.
    manifest_path = OUT_DIR / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    print(f"Generated {len(manifest['files'])} deterministic files in {OUT_DIR} (seed={SEED})")


if __name__ == "__main__":
    main()
