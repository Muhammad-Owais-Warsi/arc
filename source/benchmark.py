import json
import re
from html import escape as esc
from pathlib import Path

SOURCE = Path(__file__).parent
URL = "https://muhammad-owais-warsi.github.io/arc/benchmark"
RUN = "https://github.com/Muhammad-Owais-Warsi/arc/actions/runs/51613888415"
LARGE_RUN = "https://github.com/Muhammad-Owais-Warsi/arc/actions/runs/51613912797"
HOW_TO_RUN = "https://github.com/Muhammad-Owais-Warsi/arc/blob/master/bench/README.md"
TITLE = "Arc benchmark: start time, memory and size against other API clients"
DESCRIPTION = "Arc is ready in {ready:.2f} s with {memory:.0f} MB of memory. Measured against Postman, Insomnia, Bruno, Yaak and Hoppscotch on the same Windows machine."
NODES = '<span class="nodes" aria-hidden="true">' + "<i></i>" * 8 + "</span>"
DATE = "24 December 2026"
TAG = '<p class="tag"><svg viewBox="0 0 612 612" aria-hidden="true"><use href="#arc"/></svg>{}</p>'

METRICS = {
    "ready": ("Time until ready", lambda r: r["median"]["ready_ms"] / 1000, lambda v: f"{v:.2f} s"),
    "window": ("Time until the window appears", lambda r: r["median"]["window_ms"] / 1000, lambda v: f"{v:.2f} s"),
    "memory": ("Memory after launch", lambda r: r["median"]["memory_mb"], lambda v: f"{v:.0f} MB"),
    "install": ("Install size", lambda r: r["install_mb"], lambda v: f"{v / 1024:.2f} GB" if v >= 1024 else f"{v:.0f} MB"),
}


def bars(title, items):
    rows = sorted(items, key=lambda item: item["value"])
    arc = next(item["value"] for item in items if item["name"] == "Arc")
    longest = max(item["value"] for item in rows)
    marks = []
    for item in rows:
        amount = item["value"]
        mine = item["name"] == "Arc"
        times = "" if mine or item.get("capped") else f"{amount / arc:.1f}× Arc"
        marks.append(
            f'<li class="row{" arc" if mine else ""}" data-name="{esc(item["name"])} {esc(item["version"])}" data-value="{esc(item["label"])}" data-times="{times}">'
            f'<span class="name">{esc(item["name"])}</span><span class="track"><i style="--w:{max(amount / longest, 0.008):.4f}"></i><b>{esc(item["label"])}</b></span></li>'
        )
    summary = ", ".join(f"{item['name']} {item['label']}" for item in rows)
    return f'<figure class="bench-chart"><figcaption>{title}<span>Lower is better</span></figcaption><ul aria-label="{esc(title)}: {esc(summary)}">{"".join(marks)}</ul></figure>'


def chart(results, key):
    title, value, label = METRICS[key]
    return bars(title, [{"name": r["name"], "version": r["version"], "value": value(r), "label": label(value(r))} for r in results])


LARGE_SIZES = ("1", "10", "50")
LARGE_LIMIT = 120


def settle(entry):
    return LARGE_LIMIT if entry["settle_s"] is None else entry["settle_s"]


def settle_label(entry):
    return f"over {LARGE_LIMIT} s" if entry["settle_s"] is None else f"{entry['settle_s']:.2f} s"


def large_chart(large, size, measure):
    items = []
    for name, result in large.items():
        entry = result.get(size)
        if not entry or not entry["arrived"]:
            continue
        if measure == "time":
            items.append({"name": name, "version": result["version"], "value": settle(entry), "label": settle_label(entry), "capped": entry["settle_s"] is None})
        else:
            items.append({"name": name, "version": result["version"], "value": entry["peak_mb"], "label": f"{entry['peak_mb']:.0f} MB"})
    title = f"{size} MB response, " + ("time until done" if measure == "time" else "peak memory")
    return bars(title, items)


def large_table(large):
    head = "<tr><th>App</th><th>Version</th>" + "".join(f"<th>{size} MB</th>" for size in LARGE_SIZES) + "</tr>"
    body = []
    for name, result in large.items():
        cells = []
        for size in LARGE_SIZES:
            entry = result.get(size)
            cells.append("<td>–</td>" if not entry else f"<td>{settle_label(entry)} · {entry['peak_mb']:.0f} MB</td>")
        body.append(f'<tr{" class=arc" if name == "Arc" else ""}><td>{esc(name)}</td><td>{esc(result["version"])}</td>{"".join(cells)}</tr>')
    return f'<div class="bench-table"><table><thead>{head}</thead><tbody>{"".join(body)}</tbody></table></div>'


def large_section(large):
    pairs = "".join(f'<div class="bench-pair">{large_chart(large, size, "time")}{large_chart(large, size, "memory")}</div>' for size in LARGE_SIZES)
    return f"""<section class="band" id="large">{NODES}<div class="frame"><div class="head"><div>{TAG.format("Large responses")}<h2>Big JSON, shown in full</h2><p>Each app sends a request to a local server that answers with 1, 10 and 50 MB of JSON, three times for each size. The time runs from Send until the app has drawn the response and gone quiet, and the chart shows the middle of the three.</p></div></div>
{pairs}
<p class="bench-note">Done is when the app's CPU stays under 5% for 2 seconds, and peak memory is the highest seen until then. Text cursor blinking is turned off in Windows first, for every app. Yaak shows responses over 2 MB only after a click, so at 10 and 50 MB its time is for a notice, not the response. Arc and the others draw the whole response, coloured.</p>
{large_table(large)}</div></section>
"""


def table(results):
    head = "<tr><th>App</th><th>Version</th><th>Window appears</th><th>Ready</th><th>Memory</th><th>Idle CPU</th><th>Processes</th><th>Install size</th></tr>"
    body = []
    for r in sorted(results, key=METRICS["ready"][1]):
        m = r["median"]
        body.append(
            f'<tr{" class=arc" if r["name"] == "Arc" else ""}><td>{esc(r["name"])}</td><td>{esc(r["version"])}</td>'
            f'<td>{m["window_ms"] / 1000:.2f} s</td><td>{m["ready_ms"] / 1000:.2f} s</td><td>{m["memory_mb"]:.0f} MB</td>'
            f'<td>{m["idle_cpu_percent"]:.1f}%</td><td>{m["processes"]:.0f}</td><td>{METRICS["install"][2](r["install_mb"])}</td></tr>'
        )
    return f'<div class="bench-table"><table><thead>{head}</thead><tbody>{"".join(body)}</tbody></table></div>'


def ready_words(seconds):
    if seconds < 0.35:
        return "a third of a second"
    if seconds < 0.5:
        return "under half a second"
    return f"{seconds:.2f} seconds"


def content(results, large):
    arc = next(r for r in results if r["name"] == "Arc")
    others = [r for r in results if r["name"] != "Arc"]
    ready = lambda r: r["median"]["ready_ms"] / 1000
    fastest_other = min(others, key=ready)
    names = ", ".join(r["name"] for r in others[:-1]) + " and " + others[-1]["name"]
    stats = [
        (f'{ready(arc):.2f} s', "Until ready"),
        (f'{arc["median"]["memory_mb"]:.0f} MB', "Memory"),
        (f'{arc["median"]["processes"]:.0f}', "Process"),
        (f'{arc["install_mb"]:.0f} MB', "Install size"),
    ]
    stat_cells = "".join(f"<div><b>{esc(b)}</b><p>{esc(p)}</p></div>" for b, p in stats)
    return f"""<section class="band ruled">{NODES}<div class="frame hello"><p class="bench-date">{DATE}</p><h1>Benchmarks</h1><p>Arc, {esc(names)}, launched on the same Windows machine and measured the same way.</p><div class="row"><a class="btn" href="{HOW_TO_RUN}">How to run it <i class="out">↗</i></a><a class="btn" href="results.json">The results</a></div></div></section>

<section class="band">{NODES}<div class="frame"><div class="head"><div>{TAG.format("Summary")}<h2>Arc is ready in {ready_words(ready(arc))}</h2><p>Next fastest is {esc(fastest_other["name"])} at {ready(fastest_other):.2f} s. Arc runs as one program. The others run 4 to 9.</p></div></div>
<div class="cells stats" style="--n:4">{stat_cells}</div></div></section>

<section class="band" id="start">{NODES}<div class="frame"><div class="head"><div>{TAG.format("Start")}<h2>Open it and start typing</h2><p>Arc draws its window on the GPU in Rust, as one program. The others are web apps in a browser shell.</p></div></div>
<div class="bench-pair">{chart(results, "ready")}{chart(results, "window")}</div></div></section>

<section class="band" id="resources">{NODES}<div class="frame"><div class="head"><div>{TAG.format("Resources")}<h2>Light on memory and disk</h2><p>Memory is counted across every process an app runs, since web-based apps start several.</p></div></div>
<div class="bench-pair">{chart(results, "memory")}{chart(results, "install")}</div>
<p class="bench-note">Yaak and Hoppscotch use the Edge WebView2 runtime that ships with Windows. Their install size leaves it out, but their memory includes it.</p></div></section>

{large_section(large)}
<section class="band" id="table">{NODES}<div class="frame"><div class="mid"><h2>Every number</h2><p>Medians of four launches, after a first launch that each app spends on setup.</p></div>{table(results)}</div></section>

<section class="band" id="method">{NODES}<div class="frame"><div class="mid"><h2>How it was measured</h2><p>Everything runs on GitHub, from public scripts, so anyone can check it or run it again.</p></div>
<div class="cells grid" style="--n:3"><div><h3>Machine</h3><p>GitHub Actions, Windows Server 2025, a fresh machine for every run.</p></div><div><h3>Installs</h3><p>Each app's latest official release, installed silently with its own installer, or its portable zip.</p></div><div><h3>Launches</h3><p>Five per app. The first is kept apart, and the numbers are the median of the other four.</p></div><div><h3>Ready</h3><p>From launch until the app's processes go quiet, after its window appears.</p></div><div><h3>Memory</h3><p>Private memory of all the app's processes, 15 seconds after launch.</p></div><div><h3>Install size</h3><p>The installed folder on disk.</p></div></div>
<p class="bench-links"><a class="lk" href="{HOW_TO_RUN}">How to run it</a><a class="lk" href="results.json">The results</a><span>Measured {DATE}</span></p></div></section>
"""


STYLE = """
.bench-date{color:var(--dim);font-size:14px;font-variant-numeric:tabular-nums;border:1px solid var(--line);border-radius:999px;padding:3px 12px;background:var(--bg)}
.bench-pair{display:grid;grid-template-columns:1fr 1fr;border-top:1px solid var(--line)}
.bench-pair>*+*{border-left:1px solid var(--line)}
@media(max-width:900px){.bench-pair{grid-template-columns:1fr}.bench-pair>*+*{border-left:0;border-top:1px solid var(--line)}}
.bench-chart{margin:0;padding:28px 32px 32px;position:relative}
.bench-chart figcaption{display:flex;justify-content:space-between;gap:16px;font-size:15px;color:var(--ink);margin-bottom:18px}
.bench-chart figcaption span{color:var(--dim);font-size:13px}
.bench-chart ul{list-style:none;padding:0;margin:0;display:flex;flex-direction:column;gap:10px;font-size:13px;font-variant-numeric:tabular-nums}
.bench-chart .row{display:grid;grid-template-columns:96px 1fr;align-items:center;cursor:default}
.bench-chart .name{color:var(--dim);text-align:right;padding-right:12px}
.bench-chart .track{display:flex;align-items:center;gap:8px;min-width:0}
.bench-chart .track i{flex:none;height:22px;width:calc((100% - 72px) * var(--w));background:var(--nd);border-radius:0 4px 4px 0}
.bench-chart .track b{font-weight:400;color:var(--ink);white-space:nowrap}
.bench-chart .arc .name,.bench-chart .arc b{color:var(--ink);font-weight:600}
.bench-chart .arc i{background:var(--link)}
.bench-chart .row:hover i{opacity:.82}
@media(max-width:600px){.bench-chart{padding:22px 18px 24px}.bench-chart .row{grid-template-columns:84px 1fr}}
.bench-tip{position:fixed;z-index:50;pointer-events:none;background:var(--card);border:1px solid var(--line);border-radius:6px;padding:8px 10px;font-size:13px;line-height:1.45;color:var(--ink);box-shadow:0 6px 24px rgb(0 0 0/.18)}
.bench-tip span{display:block;color:var(--dim)}
.bench-note{margin:0;padding:14px 32px 22px;font-size:13px;color:var(--dim);border-top:1px solid var(--line)}
.bench-table{overflow-x:auto;border-top:1px solid var(--line)}
.bench-table table{width:100%;border-collapse:collapse;font-size:14px;font-variant-numeric:tabular-nums}
.bench-table th,.bench-table td{padding:12px 20px;text-align:right;border-bottom:1px solid var(--line);white-space:nowrap}
.bench-table th:first-child,.bench-table td:first-child,.bench-table th:nth-child(2),.bench-table td:nth-child(2){text-align:left}
.bench-table th{font-weight:400;color:var(--dim)}
.bench-table tr.arc td{color:var(--ink);font-weight:600;background:var(--soft)}
.bench-table tr:last-child td{border-bottom:0}
.bench-links{display:flex;flex-wrap:wrap;gap:22px;align-items:center;margin:0;padding:20px 32px;border-top:1px solid var(--line);font-size:14px}
.bench-links span{color:var(--dim);margin-left:auto}
"""

SCRIPT = """
{const tip=document.createElement('div');tip.className='bench-tip';tip.hidden=true;document.body.append(tip);
document.querySelectorAll('.bench-chart .row').forEach(row=>{
row.addEventListener('pointermove',e=>{const d=row.dataset;tip.innerHTML=`<b>${d.name}</b><span>${d.value}${d.times?' · '+d.times:''}</span>`;tip.hidden=false;
const x=Math.min(e.clientX+14,innerWidth-tip.offsetWidth-8),y=e.clientY+16;tip.style.left=x+'px';tip.style.top=y+'px'});
row.addEventListener('pointerleave',()=>{tip.hidden=true})})}
window.arcReach=id=>{location.href='./#'+id};
"""

HOME_ONLY = ("$('n').innerHTML", "const parts=", "const shots=", "const pick=", "pick(0)")


def markdown(results, large):
    arc = next(r for r in results if r["name"] == "Arc")
    lines = ["# Arc benchmarks", "", f"> {DESCRIPTION.format(ready=arc['median']['ready_ms'] / 1000, memory=arc['median']['memory_mb'])}", ""]
    lines += [f"Measured {DATE} on GitHub Actions, Windows Server 2025, a fresh machine for every run. Lower is better everywhere.", ""]
    lines += ["## Start", "", "Medians of four launches, after a first launch that each app spends on setup. Text cursor blinking is turned off in Windows first, for every app.", ""]
    lines += ["| App | Version | Window appears | Ready | Memory | Idle CPU | Processes | Install size |", "|---|---|---|---|---|---|---|---|"]
    for r in sorted(results, key=METRICS["ready"][1]):
        m = r["median"]
        lines.append(f"| {r['name']} | {r['version']} | {m['window_ms'] / 1000:.2f} s | {m['ready_ms'] / 1000:.2f} s | {m['memory_mb']:.0f} MB | {m['idle_cpu_percent']:.1f}% | {m['processes']:.0f} | {METRICS['install'][2](r['install_mb'])} |")
    lines += ["", "## Large responses", "", "Each app sends a request to a local server that answers with 1, 10 and 50 MB of JSON, three times for each size. Time runs from Send until the app's CPU stays under 5% for 2 seconds, and the table shows the middle of the three, with peak memory. Yaak shows responses over 2 MB only after a click, so at 10 and 50 MB its time is for a notice, not the response.", ""]
    lines += ["| App | Version | " + " | ".join(f"{size} MB" for size in LARGE_SIZES) + " |", "|---|---|" + "---|" * len(LARGE_SIZES)]
    for name, result in large.items():
        cells = [("–" if not result.get(size) else f"{settle_label(result[size])}, {result[size]['peak_mb']:.0f} MB") for size in LARGE_SIZES]
        lines.append(f"| {name} | {result['version']} | " + " | ".join(cells) + " |")
    lines += ["", "## Check it", "", f"- [How to run it]({HOW_TO_RUN})", f"- [The results]({URL.rsplit('/', 1)[0]}/results.json)", f"- [Start run on GitHub]({RUN})", f"- [Large-response run on GitHub]({LARGE_RUN})", ""]
    return "\n".join(lines)


def build(site, home):
    results = json.loads((SOURCE / "benchmark.json").read_text(encoding="utf-8"))
    large = {name: {key: value for key, value in result.items() if key != "notes"} for name, result in json.loads((SOURCE / "large.json").read_text(encoding="utf-8")).items()}
    for result in large.values():
        if result["version"].startswith("build "):
            result["version"] = "master"
        for size in LARGE_SIZES:
            if size in result:
                result[size].pop("cpu_timeline", None)
                for attempt in result[size].get("tries", []):
                    attempt.pop("cpu_timeline", None)
    arc = next(r for r in results if r["name"] == "Arc")
    description = DESCRIPTION.format(ready=arc["median"]["ready_ms"] / 1000, memory=arc["median"]["memory_mb"])
    start = home.index('<section class="band ruled">')
    foot = home.index('<footer class="foot">')
    top, bottom = home[:start], home[foot:]
    top = re.sub(r"<title>.*?</title>", f"<title>{esc(TITLE)}</title>", top, count=1)
    top = re.sub(r'(<meta name="description" content=")[^"]*', lambda m: m.group(1) + esc(description), top, count=1)
    top = re.sub(r'(<link rel="canonical" href=")[^"]*', lambda m: m.group(1) + URL, top, count=1)
    top = re.sub(r'(<meta property="og:url" content=")[^"]*', lambda m: m.group(1) + URL, top, count=1)
    top = re.sub(r'(<meta property="og:title" content=")[^"]*', lambda m: m.group(1) + esc(TITLE), top, count=1)
    top = re.sub(r'(<meta property="og:description" content=")[^"]*', lambda m: m.group(1) + esc(description), top, count=1)
    top = re.sub(r'(<meta property="og:image" content=")[^"]*', lambda m: m.group(1) + "https://muhammad-owais-warsi.github.io/arc/benchmark.png", top, count=1)
    top = re.sub(r'(<meta property="og:image:width" content=")[^"]*', r"\g<1>2400", top, count=1)
    top = re.sub(r'(<meta property="og:image:height" content=")[^"]*', r"\g<1>1260", top, count=1)
    top = re.sub(r'(<meta property="og:image:alt" content=")[^"]*', lambda m: m.group(1) + "Arc benchmarks: start time, memory, install size and large responses against Postman, Insomnia, Bruno, Yaak and Hoppscotch.", top, count=1)
    top = top.replace("</style>", STYLE + "</style>", 1)
    page = top + content(results, large) + bottom
    page = re.sub(r'(<a\b[^>]*?)href="#top"', r'\1href="./"', page)
    page = re.sub(r'(<a\b[^>]*?)href="#([a-z][\w-]*)"', r'\1href="./#\2"', page)
    page = page.replace('<a href="benchmark">Benchmarks</a><a href="./#roadmap">Roadmap</a><button class="find"', '<a href="benchmark" aria-current="page">Benchmarks</a><a href="./#roadmap">Roadmap</a><button class="find"', 1)
    brand = (SOURCE / "brand.js").read_text(encoding="utf-8")
    assert brand in page
    page = page.replace(brand, "", 1)
    lines = [line for line in page.split("\n") if not line.startswith(HOME_ONLY)]
    page = "\n".join(lines).replace("</body>", f"<script>{SCRIPT}</script></body>", 1)
    (site / "benchmark.html").write_text(page, encoding="utf-8", newline="\n")
    everything = {"start": {"run": RUN, "apps": results}, "large_responses": {"run": LARGE_RUN, "apps": large}}
    (site / "results.json").write_text(json.dumps(everything, indent=2), encoding="utf-8", newline="\n")
    text = markdown(results, large)
    (site / "benchmark.md").write_text(text, encoding="utf-8", newline="\n")
    return text
