import argparse
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

from signing import PUBLIC_KEY, sign, verify

DEFAULT_KEY = Path.home() / ".arc-release-key"


def gh(*words):
    return subprocess.run(["gh", *words], capture_output=True, text=True, check=True).stdout


def assets(tag):
    release = json.loads(gh("release", "view", tag, "--json", "assets,isDraft"))
    if not release["isDraft"]:
        raise SystemExit(f"{tag} is already public. Sign a release while it is still a draft.")
    return {asset["name"]: asset["digest"].removeprefix("sha256:") for asset in release["assets"]}


def check(folder, digests):
    listed = folder / "updates.json"
    if hashlib.sha256(listed.read_bytes()).hexdigest() != digests.get("updates.json"):
        raise SystemExit("updates.json changed while it was downloading. Try again.")
    for package in json.loads(listed.read_text(encoding="utf-8"))["releases"][0]["downloads"].values():
        name = package["url"].rsplit("/", 1)[-1]
        if digests.get(name) != package["sha256"]:
            raise SystemExit(f"{name} on GitHub doesn't match updates.json, so nothing was signed.")


def main():
    parser = argparse.ArgumentParser(description="Sign a draft release so Arc will accept it as an update.")
    parser.add_argument("version", help="the draft's version, such as 0.1.0")
    parser.add_argument("--key", type=Path, default=DEFAULT_KEY, help=f"the signing key, {DEFAULT_KEY} by default")
    options = parser.parse_args()
    if not options.key.exists():
        raise SystemExit(f"No signing key at {options.key}.")
    tag = f"v{options.version}"
    digests = assets(tag)
    with tempfile.TemporaryDirectory() as folder:
        folder = Path(folder)
        gh("release", "download", tag, "--pattern", "updates.json", "--dir", str(folder))
        check(folder, digests)
        signature = sign(options.key, folder / "updates.json")
        verify(PUBLIC_KEY, folder / "updates.json")
        gh("release", "upload", tag, str(signature), "--clobber")
    print(f"Signed {tag}. Arc will accept it once the release is public.")


if __name__ == "__main__":
    main()
