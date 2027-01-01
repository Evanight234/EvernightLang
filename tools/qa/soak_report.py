"""Summarize a live or completed local soak without modifying the evidence."""
import argparse
import json
from pathlib import Path
from statistics import median


def records(path):
    with path.open(encoding="utf8") as stream:
        for line in stream:
            if not line.endswith("\n"):
                break  # writer may be in the middle of flushing a record
            yield json.loads(line)


def summarize(rows):
    rows = iter(rows)
    config = next(rows)
    if config["event"] != "start":
        raise ValueError("Missing start record")
    elapsed = dict(warmup=0, load=0, cooldown=0)
    phases = list(elapsed)
    phase = "warmup"
    longest = continuous = observed = 0
    gaps, errors, samples = [], [], []
    end = failure = None
    previous = {}
    for row in rows:
        if failure is not None:
            raise ValueError("Records after exit")
        if row["event"] == "exit":
            failure = row["reason"]
            continue
        if end is not None:
            raise ValueError("Records after end")
        if row["event"] == "end":
            end = row
            continue
        if row["event"] != "sample":
            raise ValueError("Unexpected event")
        current = row["phase"]
        if current != phase and phases.index(current) != phases.index(phase) + 1:
            raise ValueError("Invalid phase order")
        phase = current
        t = row["seconds"]
        dt = t - elapsed[phase]
        if dt < 0:
            raise ValueError("Time went backwards")
        elapsed[phase] = t
        gap = dt > 3 * config["interval"]
        if gap:
            gaps.append([phase, t, round(dt, 3)])
        if phase != "load":
            continue
        counts = row["counts"]
        if any(counts.get(k, 0) < v for k, v in previous.items()):
            raise ValueError("Counter decreased")
        delta = {k: v - previous.get(k, 0) for k, v in counts.items()
                 if k != "ok" and v > previous.get(k, 0)}
        if delta:
            errors.append([t, delta])
        if gap or counts.get("ok", 0) == previous.get("ok", 0):
            continuous = 0
        else:
            observed += dt
            continuous += dt
            longest = max(longest, continuous)
        previous = counts
        samples.append(row)

    last = end or (samples[-1] if samples else {})
    counts = last.get("counts", {})
    total = sum(counts.values())
    bad = total - counts.get("ok", 0)
    issues = list(last.get("problems", []))
    if any(key.endswith(":10055") for key in counts) and "socket 10055" not in issues:
        issues.append("socket 10055")
    if gaps and "sampling gap" not in issues:
        issues.append("sampling gap")
    points = [(r["seconds"], r["private_bytes"]) for r in samples]
    slope = None
    if points and all(y is not None for _, y in points):
        center = sum(t for t, _ in points) / len(points)
        denom = sum((t-center)**2 for t, _ in points)
        if denom:
            slope = sum((t-center)*y for t, y in points) / denom * 3600 / 2**20
    if end:
        if not end["full_profile"] or config["clients"] != 32 or config["interval"] != 5:
            issues.append("not full profile")
        if elapsed["warmup"] < 600 or longest < 28800 or elapsed["cooldown"] < 60:
            issues.append("insufficient continuous coverage")
        if not total or bad * 1000 >= total or last["p95"] is None or last["p95"] >= 100:
            issues.append("response quality")
        if slope is None or slope > 1:
            issues.append("private memory")
    status = "failed" if failure is not None else "incomplete" if not end else (
        "review" if issues else "pass")
    return dict(status=status, sha256=config["sha256"], elapsed=elapsed,
                transport=config.get("transport", "close"), connections=last.get("connections"),
                observed_s=round(observed, 3), longest_s=round(longest, 3),
                gaps_phase_end_duration=gaps, errors_at_second=errors,
                counts=counts, failed_requests=bad, p95=last.get("p95"), p99=last.get("p99"),
                private_mib_hour_elapsed=slope, issues=issues, exit_reason=failure,
                medians_first_last_60_samples={
                    k: [median(r[k] for r in part) for part in (samples[:60], samples[-60:])]
                    for k in ("private_bytes", "rss_mib", "handles")
                    if samples and all(r[k] is not None for r in samples)})


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("report", type=Path)
    result = summarize(records(parser.parse_args().report))
    print(json.dumps(result, indent=2))
    raise SystemExit(0 if result["status"] == "pass" else 1)
