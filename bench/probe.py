import json
import subprocess
import sys
import time
from pathlib import Path

import psutil
from PIL import ImageGrab


def shoot(app, out):
    process = subprocess.Popen([app["exe"]])
    started = time.perf_counter()
    for second in (4, 10, 20):
        time.sleep(max(0, second - (time.perf_counter() - started)))
        ImageGrab.grab(all_screens=True).save(out / f"{app['name']}-{second}s.png")
    name = Path(app["exe"]).name.lower()
    for running in psutil.process_iter(["name"]):
        if (running.info["name"] or "").lower() == name:
            try:
                running.kill()
            except psutil.Error:
                pass
    process.wait(timeout=10)
    time.sleep(3)


def main(apps_file, out_dir):
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    for app in json.loads(Path(apps_file).read_text(encoding="utf-8-sig")):
        print(f"Probing {app['name']}", flush=True)
        shoot(app, out)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
