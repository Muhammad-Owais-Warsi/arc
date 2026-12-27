import hashlib
import json
import sys
from datetime import date
from pathlib import Path

PROJECT = Path(__file__).resolve().parent.parent
DOWNLOADS = "https://github.com/Muhammad-Owais-Warsi/arc/releases/download"
PROGRAMS = {
    "windows-x86_64": "arc-windows-x86_64.exe",
    "macos-aarch64": "Arc-macos.dmg",
    "macos-x86_64": "Arc-macos.dmg",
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
    if release.get("thanks"):
        people = ", ".join(f"[@{login}](https://github.com/{login})" for login in release["thanks"])
        sections.append(f"Thanks to {people}")
    return "\n\n".join(sections) + "\n"


def test_release(version):
    return {
        "version": version,
        "date": date.today().isoformat(),
        "new": [f"Arc {version} is a test version, made to try installing and updating"],
    }


def releases_for(version, is_test):
    if is_test:
        return [test_release(version)]
    releases = json.loads((PROJECT / "releases.json").read_text(encoding="utf-8"))
    if releases[0]["version"] != version:
        sys.exit(f"releases.json starts with {releases[0]['version']}, but Arc is {version}")
    return releases


def main(version, folder, is_test):
    releases = releases_for(version, is_test)
    newest = releases[0]
    newest["downloads"] = {key: package(folder, version, name) for key, name in PROGRAMS.items()}
    (folder / "updates.json").write_text(json.dumps({"releases": releases}, indent=2) + "\n", encoding="utf-8")
    (folder / "notes.md").write_text(notes(newest), encoding="utf-8")


if __name__ == "__main__":
    main(sys.argv[1], Path(sys.argv[2]), "--test" in sys.argv)
