import json
import re
import subprocess
import sys
from pathlib import Path

PROJECT = Path(__file__).resolve().parent.parent
OUTPUT = PROJECT / "dist" / "LIBRARY-LICENSES.txt"
LICENSE_FILE = re.compile(r"^(un)?(licen[sc]e|copying|copyright|notice)", re.IGNORECASE)
RULE = "=" * 72


def packages(targets):
    command = ["cargo", "metadata", "--format-version", "1", "--locked"]
    for target in targets:
        command += ["--filter-platform", target]
    metadata = json.loads(subprocess.run(command, cwd=PROJECT, check=True, capture_output=True).stdout)
    used = {node["id"] for node in metadata["resolve"]["nodes"]}
    ours = set(metadata["workspace_members"])
    return [package for package in metadata["packages"] if package["id"] in used - ours]


def license_texts(package):
    folder = Path(package["manifest_path"]).parent
    files = sorted(file for file in folder.iterdir() if file.is_file() and LICENSE_FILE.match(file.name))
    return [file.read_text(encoding="utf-8", errors="replace").strip() for file in files]


def main(targets):
    names_by_text = {}
    without_text = []
    for package in packages(targets):
        name = f"{package['name']} {package['version']}"
        texts = license_texts(package)
        for text in texts:
            names_by_text.setdefault(text, []).append(name)
        if not texts:
            license_name = package["license"] or "license not stated"
            without_text.append(f"{name}: {license_name}, {package['repository'] or 'no link'}")

    sections = ["Arc uses these open source libraries. Their licenses follow."]
    for text, names in sorted(names_by_text.items(), key=lambda each: each[1][0].lower()):
        sections.append("\n".join([RULE, *sorted(set(names)), RULE, "", text]))
    if without_text:
        sections.append("\n".join([RULE, "Libraries that ship without a license file", RULE, "", *sorted(without_text)]))

    OUTPUT.parent.mkdir(exist_ok=True)
    OUTPUT.write_text("\n\n".join(sections) + "\n", encoding="utf-8")
    print(f"{len(names_by_text)} license texts, {len(without_text)} libraries without one")


if __name__ == "__main__":
    main(sys.argv[1:])
