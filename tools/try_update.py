import argparse
import hashlib
import json
import platform
from datetime import date
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from signing import sign, test_key

PORT = 8733
SYSTEMS = {"Windows": "windows", "Darwin": "macos", "Linux": "linux"}


def this_computer():
    is_arm = platform.machine().lower() in ("arm64", "aarch64")
    return f"{SYSTEMS[platform.system()]}-{'aarch64' if is_arm else 'x86_64'}"


def update_list(version, program):
    package = {
        "url": f"http://127.0.0.1:{PORT}/{program.name}",
        "sha256": hashlib.sha256(program.read_bytes()).hexdigest(),
    }
    release = {
        "version": version,
        "date": date.today().isoformat(),
        "new": [f"Test: this is Arc {version}, installed by the updater"],
        "downloads": {this_computer(): package},
    }
    return {"releases": [release]}


def main():
    parser = argparse.ArgumentParser(description="Offer a newer Arc to a test build on this computer.")
    parser.add_argument("version", help="the version to offer, such as 0.0.2")
    parser.add_argument("program", type=Path, help="the Arc program for that version")
    options = parser.parse_args()
    folder = options.program.resolve().parent
    updates = update_list(options.version, options.program)
    (folder / "updates.json").write_text(json.dumps(updates, indent=2), encoding="utf-8")
    private, public = test_key()
    sign(private, folder / "updates.json")
    print(f"Offering Arc {options.version}, signed with the test key {public}")
    print("Build the older Arc with ARC_UPDATE_KEY set to that key. Press Ctrl+C when you're done.", flush=True)
    handler = partial(SimpleHTTPRequestHandler, directory=folder)
    try:
        ThreadingHTTPServer(("127.0.0.1", PORT), handler).serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
