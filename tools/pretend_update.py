import argparse
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from signing import sign, test_key

PROJECT = Path(__file__).resolve().parent.parent
FOLDER = PROJECT / "target" / "pretend-update"
SUFFIX = ".exe" if os.name == "nt" else ""
BUILT = PROJECT / "target" / "debug" / f"arc{SUFFIX}"
NEWER = FOLDER / f"newer{SUFFIX}"
OLDER = FOLDER / f"older{SUFFIX}"
INSTALLED = FOLDER / "installed" / f"arc{SUFFIX}"
NEW_VERSION = "0.3.0"
PORT = 8733
DOWNLOAD_SECONDS = 40
PIECE = 256 * 1024

STORIES = {
    "update": "Arc finds 0.3.0, downloads it and offers to restart",
    "latest": "Arc is already up to date",
    "damaged": "the download doesn't match its checksum",
    "offline": "the update server can't be reached",
    "unsigned": "the update list has no signature",
    "forged": "the update list is signed by someone else",
}

RELEASES = [
    {
        "version": "0.3.0",
        "date": "2026-12-20",
        "new": [
            "Pretend: pick your own app icon in Settings",
            "Pretend: run a stress test from the agent panel",
        ],
        "better": ["Pretend: large responses open twice as fast"],
        "fixed": ["Pretend: the sidebar no longer forgets its width"],
    },
    {
        "version": "0.2.0",
        "date": "2026-12-12",
        "new": ["Pretend: response times show on every saved request"],
        "fixed": [
            "Pretend: pasting a cURL command keeps its headers",
            "Pretend: closing a tab no longer moves the one beside it",
        ],
    },
    {
        "version": "0.1.0",
        "date": "2026-12-01",
        "new": ["Pretend: the first release of Arc"],
    },
]


def build(version, target):
    print(f"Building Arc {version or 'as it is now'}. This can take a few minutes.", flush=True)
    env = dict(os.environ)
    env.pop("ARC_VERSION", None)
    if version:
        env["ARC_VERSION"] = version
    if BUILT.exists():
        os.replace(BUILT, FOLDER / f"replaced-{time.time_ns()}{SUFFIX}")
    subprocess.run(["cargo", "build"], cwd=PROJECT, env=env, check=True)
    shutil.copy2(BUILT, target)


def prepare(rebuild):
    FOLDER.mkdir(parents=True, exist_ok=True)
    if rebuild or not (NEWER.exists() and OLDER.exists()):
        build(NEW_VERSION, NEWER)
        build(None, OLDER)
    for leftover in FOLDER.glob("replaced-*"):
        try:
            leftover.unlink()
        except OSError:
            pass
    INSTALLED.parent.mkdir(exist_ok=True)
    try:
        shutil.copy2(OLDER, INSTALLED)
    except PermissionError:
        sys.exit("The pretend Arc is still open. Close it, then run this again.")


def this_computer():
    system = {"Windows": "windows", "Darwin": "macos"}.get(platform.system(), "linux")
    is_arm = platform.machine().lower() in ("arm64", "aarch64")
    return f"{system}-{'aarch64' if is_arm else 'x86_64'}"


def make_feed(story):
    releases = [dict(release) for release in RELEASES]
    if story == "latest":
        releases = releases[-1:]
    else:
        checksum = hashlib.sha256(NEWER.read_bytes()).hexdigest()
        if story == "damaged":
            checksum = "0" * 64
        package = {"url": f"http://127.0.0.1:{PORT}/arc", "sha256": checksum}
        releases[0]["downloads"] = {this_computer(): package}
    return json.dumps({"releases": releases}).encode()


def signature_for(feed, story):
    if story == "unsigned":
        return None
    private, _ = test_key("someone-else" if story == "forged" else "test")
    listed = FOLDER / "updates.json"
    listed.write_bytes(feed)
    return sign(private, listed).read_bytes()


def make_handler(feed, signature):
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path == "/updates.json":
                self.reply(len(feed), "application/json")
                self.wfile.write(feed)
            elif self.path == "/updates.json.sig" and signature:
                self.reply(len(signature), "text/plain")
                self.wfile.write(signature)
            elif self.path == "/arc":
                self.send_slowly()
            else:
                self.send_error(404)

        def reply(self, size, kind):
            self.send_response(200)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(size))
            self.end_headers()

        def send_slowly(self):
            size = NEWER.stat().st_size
            pause = DOWNLOAD_SECONDS / max(1, size / PIECE)
            self.reply(size, "application/octet-stream")
            started = time.monotonic()
            with NEWER.open("rb") as program:
                for sent, piece in enumerate(iter(lambda: program.read(PIECE), b""), 1):
                    self.wfile.write(piece)
                    time.sleep(max(0, started + sent * pause - time.monotonic()))

        def log_message(self, *_):
            pass

    return Handler


def main():
    parser = argparse.ArgumentParser(description="Try Arc's updater with a pretend release.")
    parser.add_argument("story", nargs="?", choices=STORIES, default="update")
    parser.add_argument("--rebuild", action="store_true", help="build both versions again")
    options = parser.parse_args()
    prepare(options.rebuild)
    if options.story != "offline":
        feed = make_feed(options.story)
        handler = make_handler(feed, signature_for(feed, options.story))
        server = ThreadingHTTPServer(("127.0.0.1", PORT), handler)
        threading.Thread(target=server.serve_forever, daemon=True).start()
    _, public_key = test_key()
    env = dict(os.environ, ARC_UPDATE_FEED=f"http://127.0.0.1:{PORT}/updates.json", ARC_UPDATE_KEY=public_key)
    subprocess.Popen([str(INSTALLED)], env=env, cwd=INSTALLED.parent)
    print(f"\nPretend story: {STORIES[options.story]}.")
    print("Press Ctrl+C here when you're done.", flush=True)
    try:
        while True:
            time.sleep(1)
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
