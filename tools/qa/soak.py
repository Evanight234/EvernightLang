"""Bounded loopback exercise. Run from workspace root, never against production."""
from argparse import ArgumentParser
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from http.client import HTTPConnection, HTTPException
import json
from math import ceil
from pathlib import Path
import platform
from threading import Event, Lock
from time import monotonic
from urllib.parse import urlsplit

import psutil

from catatan import fixture
from session import renew_idle


def percentile(hist, q):
    n = ceil(sum(hist.values()) * q)
    for ms in sorted(hist):
        n -= hist[ms]
        if n <= 0:
            return ms
    return None


def run(args, record):
    exe = args.exe.resolve(strict=True)
    record(event="start", transport=args.transport, sha256=sha256(exe.read_bytes()).hexdigest(),
           host=platform.platform(), clients=args.clients, warmup=args.warmup,
           duration=args.duration, interval=args.interval, cooldown=args.cooldown)
    stop = Event()
    lock = Lock()
    counts = Counter()
    hist = Counter()
    trends = []
    gaps = []
    sockets = Counter()
    ready = Event()
    examples = []

    def traffic():
        conn = HTTPConnection("127.0.0.1", port, timeout=4)
        persistent = args.transport == "keep-alive"
        last_started = 0.0
        ready.wait()
        try:
            while not stop.is_set():
                t = monotonic()
                retired = persistent and renew_idle(conn, last_started, t)
                age_ms = round((t - last_started) * 1000) if last_started else None
                last_started = t
                fresh = conn.sock is None
                stage = "connect"
                try:
                    if fresh:
                        conn.connect()
                    stage = "send"
                    conn.request("GET", "/qa", headers={"Connection": args.transport})
                    stage = "headers"
                    response = conn.getresponse()
                    stage = "body"
                    body = response.read(2048)
                    if response.status == 200 and json.loads(body) == expected:
                        result = "ok"
                    else:
                        result = str(response.status) if response.status != 200 else "invalid"
                except (HTTPException, OSError, ValueError) as exc:
                    result = stage + ":" + type(exc).__name__
                    code = getattr(exc, "winerror", None) or getattr(exc, "errno", None)
                    if code is not None:
                        result += ":" + str(code)
                if not persistent or result != "ok":
                    conn.close()
                ms = ceil((monotonic() - t) * 1000)
                with lock:
                    sockets["new" if fresh else "reused"] += 1
                    if retired:
                        sockets["retired_before_send"] += 1
                    if result != "ok" and len(examples) < 5:
                        examples.append(dict(error=result, fresh=fresh, previous_start_ms=age_ms, elapsed_ms=ms))
                    counts[result] += 1
                    if result == "ok":
                        hist[min(ms, 10000)] += 1
        finally:
            conn.close()

    def watch(phase, duration):
        start = monotonic()
        last = 0
        previous = 0
        while True:
            for job in jobs:
                if job.done():
                    job.result()
                    raise RuntimeError("Unexpected worker exit")
            memory = server.memory_info()
            rss = memory.rss / 2**20
            private = getattr(memory, "private", None)
            handles = server.num_handles() if hasattr(server, "num_handles") else server.num_fds()
            with lock:
                current = counts.copy()
                latency = hist.copy()
                connections = sockets.copy()
                errors = examples.copy()
            elapsed = monotonic() - start
            if elapsed - previous > 3 * args.interval:
                gaps.append((phase, elapsed, elapsed - previous))
            previous = elapsed
            record(event="sample", phase=phase, seconds=round(elapsed, 3), rss_mib=rss,
                   private_bytes=private, handles=handles, counts=current, connections=connections, error_examples=errors,
                   p95=percentile(latency, .95), p99=percentile(latency, .99))
            if max(memory.rss, private or 0) > args.max_mib * 2**20 or handles > 512:
                raise RuntimeError("Server resource ceiling exceeded")
            if phase == "load" and private is not None:
                trends.append((elapsed, private))
            if jobs and elapsed >= 10 and current["ok"] == last:
                raise RuntimeError("No successful requests in sample")
            last = current["ok"]
            if elapsed >= duration:
                break
            stop.wait(min(args.interval, duration - elapsed)) if jobs else sleep_for(duration - elapsed)

    def sleep_for(remaining):
        Event().wait(min(args.interval, remaining))

    expected = {"data": "x" * 1013}
    with fixture(exe, load=True) as url:
        port = urlsplit(url).port
        server, = [p for p in psutil.Process().children() if Path(p.exe()).samefile(exe)]
        with ThreadPoolExecutor(args.clients) as pool:
            jobs = []
            try:
                for _ in range(args.clients):
                    jobs.append(pool.submit(traffic))
            except BaseException:
                stop.set()
                raise
            finally:
                ready.set()
            try:
                watch("warmup", args.warmup)
                with lock:
                    counts.clear()
                    hist.clear()
                    sockets.clear()
                    examples.clear()
                watch("load", args.duration)
            finally:
                stop.set()
            for job in jobs:
                job.result()
            jobs = []
        watch("cooldown", args.cooldown)
    slope = None
    if len(trends) >= 2:
        avg = sum(x for x, _ in trends) / len(trends)
        slope = sum((x - avg)*y for x, y in trends) / sum((x - avg)**2 for x, _ in trends)
        slope *= 3600 / 2**20
    ok = counts["ok"]
    p95 = percentile(hist, .95)
    problems = ["sampling gap"] if gaps else []
    if any(key.endswith(":10055") for key in counts):
        problems.append("socket 10055")
    if args.transport == "keep-alive" and not sockets["reused"]:
        problems.append("no socket reuse")
    if not ok or ok / sum(counts.values()) <= .999:
        problems.append("error rate")
    if args.clients == 32 and (not ok or p95 >= 100):
        problems.append("p95")
    if args.duration >= 3600 and (slope is None or slope > 1):
        problems.append("private memory trend requires review")
    record(event="end", counts=counts, connections=sockets, p95=p95, p99=percentile(hist, .99),
           private_mib_hour=slope if args.duration >= 3600 else None, problems=problems, gaps=gaps,
           full_profile=args.duration >= 28800 and args.warmup >= 600 and args.cooldown >= 60
           and args.interval == 5 and args.clients == 32)
    if problems:
        raise SystemExit(", ".join(problems))


if __name__ == "__main__":
    parser = ArgumentParser()
    parser.add_argument("--transport", choices=["keep-alive", "close"], default="close")
    parser.add_argument("exe", type=Path)
    parser.add_argument("report", type=Path)
    for field, default in [("clients", 32), ("warmup", 600), ("duration", 28800),
                           ("interval", 5), ("cooldown", 60), ("max-mib", 384)]:
        parser.add_argument("--" + field, type=int, default=default)
    options = parser.parse_args()
    if (not 1 <= options.clients <= 64 or not 1 <= options.interval <= 10 or
            min(options.duration, options.warmup, options.cooldown, options.max_mib) < 1):
        parser.error("Invalid duration, sample interval, memory limit or worker count")
    with options.report.open("x", encoding="utf8") as report:
        def write(**fields):
            print(json.dumps(fields), file=report, flush=True)
        try:
            run(options, write)
        except BaseException as err:
            write(event="exit", reason=str(err))
            raise
