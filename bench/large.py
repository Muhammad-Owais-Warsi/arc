import ctypes
import json
import statistics
import subprocess
import sys
import time
from ctypes import wintypes
from pathlib import Path
from urllib.request import urlopen

import psutil
from PIL import ImageGrab
from pywinauto import keyboard

from measure import caret_still_for_every_app, cpu_seconds, family, private_memory
from walk import STEPS, act, dump, main_window

SIZES = (1, 10, 50)
SENDS = 3
LIMIT = 120
QUIET_CPU = 5.0
QUIET_SECONDS = 2.0
SAMPLE = 0.2
MEMORY_EVERY = 1.0
SERVER = "http://127.0.0.1:4200"

user32 = ctypes.WinDLL("user32", use_last_error=True)
SMTO_ABORTIFHUNG = 0x0002


def answers(hwnd):
    result = ctypes.c_size_t()
    return bool(user32.SendMessageTimeoutW(wintypes.HWND(hwnd), 0, 0, 0, SMTO_ABORTIFHUNG, 250, ctypes.byref(result)))


def megabytes(processes):
    return round(private_memory(processes) / 1024 / 1024, 1)


def arrivals(size, since):
    log = json.loads(urlopen(f"{SERVER}/log", timeout=5).read())
    return [entry for entry in log if entry["path"] == f"/json?mb={size}" and entry["arrived"] >= since]


def send(root, name, hwnd, size):
    processes = family(root, name)
    before = megabytes(processes)
    peak = before
    started = time.time()
    keyboard.send_keys("^{ENTER}")
    last_cpu, last_time = cpu_seconds(processes), time.perf_counter()
    frozen_since, frozen_longest = None, 0.0
    quiet_since, settled = None, None
    timeline = []
    next_memory = time.perf_counter() + MEMORY_EVERY
    while time.time() - started < LIMIT:
        time.sleep(SAMPLE)
        processes = family(root, name)
        now = time.perf_counter()
        cpu = cpu_seconds(processes)
        percent = (cpu - last_cpu) / max(now - last_time, 1e-6) * 100
        last_cpu, last_time = cpu, now
        timeline.append(round(percent, 1))
        if answers(hwnd):
            if frozen_since is not None:
                frozen_longest = max(frozen_longest, time.time() - frozen_since)
                frozen_since = None
        elif frozen_since is None:
            frozen_since = time.time()
        if now >= next_memory:
            peak = max(peak, megabytes(processes))
            next_memory = now + MEMORY_EVERY
        if percent < QUIET_CPU and frozen_since is None:
            quiet_since = quiet_since or time.time()
            if time.time() - quiet_since >= QUIET_SECONDS:
                settled = quiet_since - started
                break
        else:
            quiet_since = None
    if frozen_since is not None:
        frozen_longest = max(frozen_longest, time.time() - frozen_since)
    after = megabytes(family(root, name))
    got = arrivals(size, started - 1)
    return {
        "arrived": bool(got),
        "settle_s": None if settled is None else round(settled, 2),
        "frozen_s": round(frozen_longest, 2),
        "before_mb": before,
        "peak_mb": max(peak, after),
        "after_mb": after,
        "cpu_timeline": timeline,
    }


def middle(tries):
    arrived = [entry for entry in tries if entry["arrived"]]
    if not arrived:
        return {"arrived": False, "settle_s": None, "frozen_s": 0.0, "peak_mb": 0.0, "tries": tries}
    settles = sorted(LIMIT if entry["settle_s"] is None else entry["settle_s"] for entry in arrived)
    settle = statistics.median(settles)
    return {
        "arrived": True,
        "settle_s": None if settle >= LIMIT else round(settle, 2),
        "frozen_s": round(statistics.median(entry["frozen_s"] for entry in arrived), 2),
        "peak_mb": round(statistics.median(entry["peak_mb"] for entry in arrived), 1),
        "tries": tries,
    }


def run(app, out):
    tag = app["name"]
    name = Path(app["exe"]).name
    root = psutil.Process(subprocess.Popen([app["exe"]]).pid)
    result = {"notes": []}
    try:
        window = main_window(root, name)
        time.sleep(8)
        dump(window, out / f"{tag}-0.txt")
        steps = STEPS[tag]
        assert steps[-2][0] == "type" and steps[-1] == ("key", "^{ENTER}")
        for step in steps[:-2]:
            result["notes"].append(act(window, step))
            time.sleep(5)
            window = main_window(root, name)
            dump(window, out / f"{tag}-{len(result['notes'])}.txt")
        first = True
        for size in SIZES:
            tries = []
            for _ in range(SENDS):
                window = main_window(root, name)
                window.set_focus()
                if not first:
                    keyboard.send_keys("^a")
                first = False
                keyboard.send_keys(f"{SERVER}/json?mb={size}", with_spaces=True, pause=0.01)
                time.sleep(1)
                tries.append(send(root, name, window.handle, size))
                print(tag, size, tries[-1], flush=True)
                time.sleep(2)
            ImageGrab.grab().save(out / f"{tag}-{size}mb.png")
            result[str(size)] = middle(tries)
    except Exception as error:
        result["notes"].append(f"error: {error}")
    for process in family(root, name):
        try:
            process.kill()
        except psutil.Error:
            pass
    time.sleep(3)
    return result


def cell(entry):
    if not entry:
        return "–"
    if not entry["arrived"]:
        return "not sent"
    settle = "over 120 s" if entry["settle_s"] is None else f"{entry['settle_s']:.2f} s"
    return f"{settle} · frozen {entry['frozen_s']:.2f} s · {entry['peak_mb']:.0f} MB peak"


def table(results):
    lines = ["| App | " + " | ".join(f"{size} MB" for size in SIZES) + " |", "|---" * (len(SIZES) + 1) + "|"]
    for name, result in results.items():
        lines.append(f"| {name} | " + " | ".join(cell(result.get(str(size))) for size in SIZES) + " |")
    return "\n".join(lines)


def main(apps_file, out_dir):
    caret_still_for_every_app()
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    results = {}
    for app in json.loads(Path(apps_file).read_text(encoding="utf-8-sig")):
        print(f"Large responses: {app['name']}", flush=True)
        results[app["name"]] = {"version": app["version"], **run(app, out)}
    (out / "large.json").write_text(json.dumps(results, indent=2), encoding="utf-8")
    (out / "results.md").write_text(table(results) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
