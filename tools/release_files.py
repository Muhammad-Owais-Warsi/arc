import hashlib
import json
import sys
from pathlib import Path

PROJECT = Path(__file__).resolve().parent.parent
DOWNLOADS = "https://github.com/Muhammad-Owais-Warsi/arc/releases/download"
PROGRAMS = {
    "windows-x86_64": "arc-windows-x86_64.exe",
    "macos-aarch64": "arc-macos-universal",
    "macos-x86_64": "arc-macos-universal",
    "linux-x86_64": "arc-linux-x86_64",
}
HEADINGS = {"new": "New", "better": "Better", "fixed": "Fixed"}


def package(folder, version, name):
    checksum = hashlib.sha256((folder / name).read_bytes()).hexdigest()
    return {"url": f"{DOWNLOADS}/v{version}/{name}", "sha256": checksum}


def notes(release):
    sections = []
    for key, heading in HEADINGS.items():
        if key in release:
            sections.append("\n".join([f"### {heading}", "", *(f"- {note}" for note in release[key])]))
    return "\n\n".join(sections) + "\n"


def main(version, folder):
    releases = json.loads((PROJECT / "releases.json").read_text(encoding="utf-8"))
    newest = releases[0]
    if newest["version"] != version:
        sys.exit(f"releases.json starts with {newest['version']}, but Arc is {version}")
    newest["downloads"] = {key: package(folder, version, name) for key, name in PROGRAMS.items()}
    (folder / "updates.json").write_text(json.dumps({"releases": releases}, indent=2) + "\n", encoding="utf-8")
    (folder / "notes.md").write_text(notes(newest), encoding="utf-8")


if __name__ == "__main__":
    main(sys.argv[1], Path(sys.argv[2]))
