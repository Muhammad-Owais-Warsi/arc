import json, re, subprocess, sys
from collections import Counter
from pathlib import Path
from urllib.parse import quote
arc, out = Path(sys.argv[1]), Path(sys.argv[2])
meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--offline"], cwd=arc, check=True, capture_output=True, encoding="utf-8").stdout)
tree = subprocess.run(["cargo", "tree", "--offline", "-e", "normal", "--target", "all", "--prefix", "none", "--format", "{p}"], cwd=arc, check=True, capture_output=True, encoding="utf-8").stdout
used = {tuple(l.split()[:2]) for l in tree.splitlines() if l.strip()}
hints = {"MIT": "mit", "Apache-2.0": "apache", "Unlicense": "unlicense", "Zlib": "zlib", "BSL-1.0": "bsl|boost", "ISC": "isc", "BSD-3-Clause": "bsd", "BSD-2-Clause": "bsd", "0BSD": "0bsd", "CC0-1.0": "cc0", "Unicode-3.0": "unicode", "MPL-2.0": "mpl"}
kinds = Counter(); rows = []
for p in meta["packages"]:
    if (p["name"], "v" + p["version"]) not in used or p["name"] == "arc": continue
    root = Path(p["manifest_path"]).parent
    files = sorted((f.name for f in root.iterdir() if f.is_file() and re.match(r"(?i)(un)?licen[sc]e|copying|[\w.-]*licen[sc]e", f.name)), key=len)
    plain = [f for f in files if re.fullmatch(r"(?i)(licen[sc]e|copying)(\.(md|txt))?", f)]
    links = []
    for t in re.findall(r"\(|\)|/|[\w.+-]+", p["license"] or "See license file"):
        href = None
        if re.match(r"[A-Z0-9]", t) and t not in ("OR", "AND", "WITH") and p["license"]:
            named = [f for f in files if re.search(hints.get(t, re.escape(t)), f, re.I)]
            f = next(iter(named or plain), None)
            href = f"https://docs.rs/crate/{p['name']}/{p['version']}/source/{quote(f)}" if f else f"https://spdx.org/licenses/{t}.html"
            kinds["file" if f else "spdx"] += 1
        links.append([{"OR": "or", "AND": "and", "WITH": "with", "/": "or"}.get(t, t), href] if href else [{"OR": "or", "AND": "and", "WITH": "with", "/": "or"}.get(t, t)])
    if not p["license"]: kinds["none"] += 1; print("no license:", p["name"], files)
    rows.append([p["name"], p["version"], links])
rows.sort(key=lambda r: (r[0].lower(), r[1]))
out.write_text("[\n" + ",\n".join(json.dumps(r, separators=(",", ":")) for r in rows) + "\n]\n", encoding="utf-8", newline="\n")
print(len(rows), "rows", len({r[0] for r in rows}), "names", dict(kinds), out.stat().st_size, {p["source"] for p in meta["packages"]})
