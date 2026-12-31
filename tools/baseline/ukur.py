"""Bandingkan dua CLI dan satu proses VM persisten. Python 3 + psutil."""
import argparse
import hashlib
import json
import platform
import statistics
import subprocess
import time
from pathlib import Path

import psutil

parser = argparse.ArgumentParser()
for key in ("acuan", "kandidat", "probe"):
    parser.add_argument(key, type=Path)
parser.add_argument("--detik", type=int, default=120)
parser.add_argument("--pasang", type=int, default=30)
args = parser.parse_args()
if min(args.detik, args.pasang) < 1:
    parser.error("durasi dan jumlah pasangan harus positif")
bins = [args.acuan.resolve(), args.kandidat.resolve()]
report = {"platform": platform.platform(), "cli": [], "memori": []}
for path in bins:
    report["cli"].append({
        "versi": subprocess.check_output([path, "--versi"], text=True).strip(),
        "bytes": path.stat().st_size,
        "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
    })
for name, target in [("rek", b"75025"), ("list", b"600000")]:
    src = Path(__file__).with_name(name + ".eve")
    times = [[], []]
    for i in range(args.pasang + 2):
        for j in (i % 2, 1 - i % 2):
            t = time.perf_counter()
            result = subprocess.check_output([bins[j], src], timeout=30)
            ms = (time.perf_counter() - t) * 1000
            if result.strip() != target:
                raise RuntimeError(name + ": hasil berbeda")
            if i >= 2:
                times[j].append(ms)
    a, b = map(statistics.median, times)
    report[name] = {"ms": times, "median": [a, b], "delta_persen": (b/a-1)*100}

start = time.monotonic()
with subprocess.Popen([args.probe.resolve(), str(args.detik)], stdout=subprocess.PIPE) as child:
    try:
        proc = psutil.Process(child.pid)
        while child.poll() is None:
            try:
                mem = proc.memory_info()
            except psutil.NoSuchProcess:
                break
            elapsed = time.monotonic() - start
            report["memori"].append({"s": elapsed, "rss": mem.rss, "private": getattr(mem, "private", None)})
            if elapsed > args.detik + 30 or mem.rss > 384 * 1024**2:
                raise RuntimeError("Batas probe terlampaui")
            time.sleep(1)
        out = child.communicate(timeout=10)[0].decode().splitlines()
        if child.returncode or not out or not out[-1].startswith("DONE "):
            raise RuntimeError("Probe gagal")
        report["probe"] = out[-1]
    finally:
        if child.poll() is None:
            child.kill()
print(json.dumps(report, indent=2))
