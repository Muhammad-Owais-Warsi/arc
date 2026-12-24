import ctypes
import json
import statistics
import subprocess
import sys
import time
from ctypes import wintypes
from pathlib import Path

import psutil

RUNS = 5
IDLE_SECONDS = 15
WINDOW_LIMIT = 60
QUIET_LIMIT = 30
QUIET_CPU = 3.0
QUIET_SAMPLES = 5
SAMPLE_SECONDS = 0.1

user32 = ctypes.WinDLL("user32", use_last_error=True)
EnumWindows = user32.EnumWindows
EnumProc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)


def caret_still_for_every_app():
    import winreg
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Control Panel\Desktop", 0, winreg.KEY_SET_VALUE) as key:
        winreg.SetValueEx(key, "CursorBlinkRate", 0, winreg.REG_SZ, "-1")
    user32.SetCaretBlinkTime(wintypes.UINT(0xFFFFFFFF))
    user32.GetCaretBlinkTime.restype = wintypes.UINT
    blink = user32.GetCaretBlinkTime()
    print(f"Text cursor blink: {'off' if blink == 0xFFFFFFFF else f'{blink} ms'}", flush=True)


def tree(root):
    try:
        return [root, *root.children(recursive=True)]
    except psutil.NoSuchProcess:
        return []


def family(root, name):
    members = {p.pid: p for p in tree(root)}
    for process in psutil.process_iter(["name"]):
        if process.info["name"] and process.info["name"].lower() == name.lower():
            members.setdefault(process.pid, process)
            for child in tree(process):
                members.setdefault(child.pid, child)
    return list(members.values())


def visible_window(pids):
    found = []

    def check(hwnd, _):
        if not user32.IsWindowVisible(hwnd):
            return True
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value not in pids:
            return True
        rect = wintypes.RECT()
        user32.GetWindowRect(hwnd, ctypes.byref(rect))
        if rect.right - rect.left > 200 and rect.bottom - rect.top > 150:
            found.append(hwnd)
            return False
        return True

    EnumWindows(EnumProc(check), 0)
    return bool(found)


def cpu_seconds(processes):
    total = 0.0
    for process in processes:
        try:
            times = process.cpu_times()
            total += times.user + times.system
        except psutil.Error:
            pass
    return total


def private_memory(processes):
    total = 0
    for process in processes:
        try:
            total += process.memory_full_info().uss
        except psutil.Error:
            pass
    return total


def stop(processes):
    for process in processes:
        try:
            process.kill()
        except psutil.Error:
            pass
    psutil.wait_procs(processes, timeout=10)


def launch_once(exe):
    name = Path(exe).name
    started = time.perf_counter()
    root = psutil.Process(subprocess.Popen([exe]).pid)
    window = None
    while time.perf_counter() - started < WINDOW_LIMIT:
        members = family(root, name)
        if visible_window({p.pid for p in members}):
            window = time.perf_counter() - started
            break
        time.sleep(SAMPLE_SECONDS)
    if window is None:
        stop(family(root, name))
        raise RuntimeError(f"{name} showed no window within {WINDOW_LIMIT} seconds")
    ready, quiet, last = None, 0, cpu_seconds(family(root, name))
    while time.perf_counter() - started < window + QUIET_LIMIT:
        time.sleep(SAMPLE_SECONDS)
        now = cpu_seconds(family(root, name))
        busy = (now - last) / SAMPLE_SECONDS * 100
        last = now
        quiet = quiet + 1 if busy < QUIET_CPU else 0
        if quiet == QUIET_SAMPLES:
            ready = time.perf_counter() - started - QUIET_SAMPLES * SAMPLE_SECONDS
            break
    members = family(root, name)
    before = cpu_seconds(members)
    time.sleep(IDLE_SECONDS)
    members = family(root, name)
    idle_cpu = (cpu_seconds(members) - before) / IDLE_SECONDS * 100
    memory = private_memory(members)
    result = {
        "window_ms": round(window * 1000),
        "ready_ms": round(ready * 1000) if ready is not None else None,
        "memory_mb": round(memory / 1048576, 1),
        "idle_cpu_percent": round(idle_cpu, 2),
        "processes": len(members),
    }
    stop(members)
    time.sleep(3)
    return result


def folder_size(path):
    return sum(f.stat().st_size for f in Path(path).rglob("*") if f.is_file())


def median(runs, key):
    values = [r[key] for r in runs if r[key] is not None]
    return round(statistics.median(values), 2) if values else None


def measure(app):
    runs = []
    for _ in range(RUNS):
        try:
            runs.append(launch_once(app["exe"]))
        except Exception as error:
            runs.append({"error": str(error)})
    good = [r for r in runs if "error" not in r]
    later = good[1:] or good
    return {
        "name": app["name"],
        "version": app["version"],
        "install_mb": round(folder_size(app["folder"]) / 1048576, 1),
        "first_launch": good[0] if good else None,
        "median": {key: median(later, key) for key in ("window_ms", "ready_ms", "memory_mb", "idle_cpu_percent", "processes")},
        "runs": runs,
    }


def table(results):
    lines = [
        "| App | Version | Window appears | Ready | Memory (private) | Idle CPU | Processes | Install size |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for r in results:
        m = r["median"]
        cell = lambda value, unit: "–" if value is None else f"{value:g} {unit}".strip()
        seconds = lambda ms: "–" if ms is None else f"{ms / 1000:.2f} s"
        lines.append(
            f"| {r['name']} | {r['version']} | {seconds(m['window_ms'])} | {seconds(m['ready_ms'])} | "
            f"{cell(m['memory_mb'], 'MB')} | {cell(m['idle_cpu_percent'], '%')} | {cell(m['processes'], '')} | {r['install_mb']:g} MB |"
        )
    return "\n".join(lines)


def main(apps_file, out_dir):
    caret_still_for_every_app()
    apps = json.loads(Path(apps_file).read_text(encoding="utf-8-sig"))
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    results = []
    for app in apps:
        print(f"Measuring {app['name']}", flush=True)
        results.append(measure(app))
        print(json.dumps(results[-1]["median"]), flush=True)
    (out / "results.json").write_text(json.dumps(results, indent=2), encoding="utf-8")
    (out / "results.md").write_text(table(results) + "\n", encoding="utf-8")
    print(table(results))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
