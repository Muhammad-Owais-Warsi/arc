import json
import re
import subprocess
import sys
import time
from pathlib import Path

import psutil
from PIL import ImageGrab
from pywinauto import Desktop, keyboard

from measure import family

FIRST_STEPS = {
    "Arc": [("key", "^{ENTER}")],
    "Postman": [("click", "Continue without an account")],
    "Insomnia": [("click", "^Continue$")],
    "Bruno": [("click", "Start with a Request")],
    "Yaak": [("click", "Start fresh")],
    "Hoppscotch": [("click", "^Continue$")],
}


def main_window(root, name):
    deadline = time.time() + 60
    while time.time() < deadline:
        pids = {p.pid for p in family(root, name)}
        for window in Desktop(backend="uia").windows():
            if window.process_id() in pids and window.is_visible() and window.rectangle().width() > 200:
                return window
        time.sleep(0.5)
    raise RuntimeError(f"No window for {name}")


def dump(window, path):
    lines = []
    for control in window.descendants():
        try:
            info = control.element_info
            if info.name and info.control_type in ("Button", "Hyperlink", "Edit", "Document", "MenuItem", "TabItem", "ListItem", "Text", "ComboBox"):
                lines.append(f"{info.control_type}\t{info.name[:120]}")
        except Exception:
            pass
        if len(lines) > 400:
            break
    path.write_text("\n".join(lines), encoding="utf-8")


def find(window, pattern):
    wanted = re.compile(pattern, re.I)
    for control in window.descendants():
        try:
            if control.element_info.name and wanted.search(control.element_info.name):
                return control
        except Exception:
            pass
    return None


def act(window, step):
    kind, value = step
    window.set_focus()
    if kind == "key":
        keyboard.send_keys(value)
        return "sent " + value
    control = find(window, value)
    if control is None:
        return f"not found: {value}"
    try:
        control.invoke()
    except Exception:
        control.click_input()
    return f"clicked {control.element_info.control_type} {control.element_info.name!r}"


def walk(app, out):
    name = Path(app["exe"]).name
    root = psutil.Process(subprocess.Popen([app["exe"]]).pid)
    notes = []
    try:
        window = main_window(root, name)
        time.sleep(8)
        tag = app["name"]
        ImageGrab.grab().save(out / f"{tag}-0.png")
        dump(window, out / f"{tag}-0.txt")
        for number, step in enumerate(FIRST_STEPS[tag], start=1):
            notes.append(act(window, step))
            time.sleep(5)
            window = main_window(root, name)
            ImageGrab.grab().save(out / f"{tag}-{number}.png")
            dump(window, out / f"{tag}-{number}.txt")
    except Exception as error:
        notes.append(f"error: {error}")
    for process in family(root, name):
        try:
            process.kill()
        except psutil.Error:
            pass
    time.sleep(3)
    return notes


def main(apps_file, out_dir):
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    report = {}
    for app in json.loads(Path(apps_file).read_text(encoding="utf-8-sig")):
        print(f"Walking {app['name']}", flush=True)
        report[app["name"]] = walk(app, out)
        print(report[app["name"]], flush=True)
    (out / "walk.json").write_text(json.dumps(report, indent=2), encoding="utf-8")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
