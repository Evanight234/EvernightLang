"""Run isolated Windows soak attempts. Never combine interrupted evidence."""
import ctypes
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

import psutil
from soak_report import records, summarize


def save(path, data):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(data, indent=2), encoding="utf8")
    tmp.replace(path)


def sleep_seconds():
    kernel = ctypes.windll.kernel32
    awake = ctypes.c_ulonglong()
    kernel.GetTickCount64.restype = ctypes.c_ulonglong
    if not kernel.QueryUnbiasedInterruptTime(ctypes.byref(awake)):
        raise ctypes.WinError()
    return kernel.GetTickCount64() / 1000 - awake.value / 10**7


def reserve_power():
    battery = psutil.sensors_battery()
    return battery is not None and not battery.power_plugged and battery.percent <= 25


def stop(child, exe):
    if child.poll() is not None:
        return
    try:
        workers = psutil.Process(child.pid).children()
    except psutil.NoSuchProcess:
        return
    child.terminate()
    child.wait(timeout=15)
    for proc in workers:
        try:
            if Path(proc.exe()).samefile(exe):
                proc.terminate()
                proc.wait(timeout=10)
        except psutil.NoSuchProcess:
            pass


def run(exe, expected, folder):
    folder.mkdir(exist_ok=False)
    state = ctypes.windll.kernel32.SetThreadExecutionState
    state.argtypes = [ctypes.c_uint32]
    state.restype = ctypes.c_uint32
    script = Path(__file__).with_name("soak.py")
    for attempt in range(1, 4):
        while reserve_power():
            save(folder / "status.json", {"status": "waiting for AC", "attempt": attempt})
            time.sleep(30)
        if hashlib.sha256(exe.read_bytes()).hexdigest() != expected:
            raise RuntimeError("Binary changed")
        log = folder / f"attempt-{attempt}.jsonl"
        previous = state(0x80000001)  # ES_CONTINUOUS | ES_SYSTEM_REQUIRED
        if not previous:
            raise ctypes.WinError()
        reason = None
        child = None
        try:
            start = sleep_seconds()
            if not state(0x80000001) & 1:
                raise RuntimeError("System-required request not retained")
            child = subprocess.Popen([sys.executable, "-B", "-u", script,
                                      exe, log, "--transport", "keep-alive"])
            print(time.ctime(), attempt, child.pid, "ES_SYSTEM_REQUIRED verified", flush=True)
            while True:
                try:
                    child.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    pass
                if sleep_seconds() - start > 1:
                    reason = "sleep detected"
                elif reserve_power():
                    reason = "battery reserve"
                elif not state(0x80000001) & 1:
                    raise RuntimeError("Wake request lost")
                if reason:
                    break
                if log.exists() and log.stat().st_size:
                    try:
                        report = summarize(records(log))
                    except json.JSONDecodeError:
                        if child.poll() is None:
                            continue
                        raise
                    report.update(attempt=attempt, pid=child.pid, updated=time.time())
                    save(folder / "status.json", report)
                if child.poll() is not None:
                    if not log.exists() or not log.stat().st_size:
                        raise RuntimeError("No evidence")
                    final = summarize(records(log))
                    final.update(attempt=attempt, exit_code=child.returncode, updated=time.time())
                    save(folder / "status.json", final)
                    return int(child.returncode != 0 or final["status"] != "pass")
        finally:
            state(0x80000000)
            if child is not None:
                stop(child, exe)
        event = dict(status="interrupted", reason=reason, attempt=attempt, updated=time.time())
        save(folder / f"interrupted-{attempt}.json", event)
        save(folder / "status.json", event)
        print(event, flush=True)
    return 1


if __name__ == "__main__":
    if os.name != "nt":
        raise SystemExit("Windows only")
    sys.exit(run(Path(sys.argv[1]).resolve(strict=True), sys.argv[2], Path(sys.argv[3]).resolve()))
