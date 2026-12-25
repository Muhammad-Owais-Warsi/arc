import json
import subprocess
import sys
import tempfile
from html import escape as esc
from pathlib import Path

from blog import AUTHOR, AVATAR, long_date, read_posts

SOURCE = Path(__file__).parent
SITE = SOURCE.parent
EDGE = Path(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")
WIDTH, HEIGHT, SCALE = 1200, 630, 2
MARK = '<svg viewBox="206 199 612 612"><g fill="none" stroke-width="62" stroke="currentColor"><path d="M236 730C330 560 392 306 512 306S694 560 788 730"/><path d="M368 730C424 590 474 462 566 462C650 462 704 556 752 660L788 731"/></g></svg>'


METRICS = [
    ("Time until ready", lambda r: r["median"]["ready_ms"]),
    ("Memory", lambda r: r["median"]["memory_mb"]),
    ("Window appears", lambda r: r["median"]["window_ms"]),
    ("Install size", lambda r: r["install_mb"]),
]


def panel(results, title, value):
    rows = sorted(results, key=value)
    longest = value(rows[-1])
    bars = "".join(
        f'<div class="bar{" arc" if r["name"] == "Arc" else ""}"><span>{esc(r["name"])}</span><i style="--w:{max(value(r) / longest, 0.02):.3f}"></i></div>'
        for r in rows
    )
    return f'<div class="panel"><p>{title}</p>{bars}</div>'


def page(results):
    names = [r["name"] for r in results if r["name"] != "Arc"]
    panels = "".join(panel(results, t, v) for t, v in METRICS)
    return f"""<!DOCTYPE html><html><head><meta charset="utf-8">
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=IBM+Plex+Serif:ital,wght@0,400;1,300&family=Lilex:wght@400;600&display=block">
<style>
@font-face{{font-family:writer;src:url(https://cdn.jsdelivr.net/npm/@fontsource/ia-writer-quattro@5.3.1/files/ia-writer-quattro-latin-400-normal.woff2) format("woff2");font-display:block}}
*{{box-sizing:border-box;margin:0}}
html,body{{width:{WIDTH}px;height:{HEIGHT}px;overflow:hidden}}
body{{background:#101216;color:#eceef2;font-family:writer,sans-serif;position:relative}}
.grid{{position:absolute;inset:0;background-image:radial-gradient(#2a2f38 1px,transparent 1.2px);background-size:24px 24px;-webkit-mask-image:radial-gradient(120% 90% at 78% 50%,#000 30%,transparent 80%)}}
.charts{{position:absolute;top:70px;right:-110px;width:680px;display:grid;grid-template-columns:1fr 1fr;gap:22px;transform:rotate(-4deg);-webkit-mask-image:linear-gradient(90deg,transparent 0,#000 38%,#000 100%),linear-gradient(180deg,#000 70%,transparent 100%);-webkit-mask-composite:source-in;opacity:.9}}
.panel{{background:#15181d;border:1px solid #23272e;border-radius:10px;padding:18px 20px 20px;display:flex;flex-direction:column;gap:9px}}
.panel p{{font-size:14px;color:#a4aab6;margin-bottom:6px}}
.bar{{display:grid;grid-template-columns:86px 1fr;align-items:center;font-family:Lilex,monospace;font-size:12px;color:#6b717d}}
.bar span{{text-align:right;padding-right:10px}}
.bar i{{display:block;height:16px;width:calc(100% * var(--w));background:#323843;border-radius:0 3px 3px 0}}
.bar.arc{{color:#eceef2}}
.bar.arc i{{background:#8dbcf2;box-shadow:0 0 18px rgb(141 188 242/.45)}}
.frame{{position:absolute;inset:34px 44px;border:1px solid #23272e}}
.dot{{position:absolute;width:7px;height:7px;border:1px solid #4a505c;background:#101216;transform:rotate(45deg)}}
.text{{position:absolute;left:96px;top:0;bottom:0;width:560px;display:flex;flex-direction:column;justify-content:center}}
.text::before{{content:"";position:absolute;inset:-40px -140px -40px -120px;background:radial-gradient(closest-side,#101216 55%,transparent);z-index:-1}}
.brand{{display:flex;align-items:center;gap:12px;font-family:Lilex,monospace;font-weight:600;font-size:26px}}
.brand svg{{width:32px;height:32px;color:#8dbcf2}}
h1{{font-family:"IBM Plex Serif",serif;font-style:italic;font-weight:300;font-size:100px;line-height:1;margin-top:26px;letter-spacing:-.02em}}
.sub{{margin-top:26px;color:#a4aab6;font-size:23px;line-height:1.5;max-width:520px}}
</style></head><body>
<div class="grid"></div>
<div class="charts">{panels}</div>
<div class="frame"></div>
<i class="dot" style="left:40px;top:30px"></i><i class="dot" style="right:40px;top:30px"></i><i class="dot" style="left:40px;bottom:30px"></i><i class="dot" style="right:40px;bottom:30px"></i>
<div class="text">
<div class="brand">{MARK}Arc</div>
<h1>Benchmarks</h1>
<p class="sub">Arc against {esc(", ".join(names[:-1]))} and {esc(names[-1])}.</p>
</div></body></html>"""


def post_page(post):
    picture = (SOURCE / "hero" / f"{post['picture']}-dark.webp").as_uri()
    return f"""<!DOCTYPE html><html><head><meta charset="utf-8">
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=IBM+Plex+Serif:ital,wght@0,400;1,300&family=Lilex:wght@400;600&display=block">
<style>
@font-face{{font-family:writer;src:url(https://cdn.jsdelivr.net/npm/@fontsource/ia-writer-quattro@5.3.1/files/ia-writer-quattro-latin-400-normal.woff2) format("woff2");font-display:block}}
*{{box-sizing:border-box;margin:0}}
html,body{{width:{WIDTH}px;height:{HEIGHT}px;overflow:hidden}}
body{{background:#101216;color:#eceef2;font-family:writer,sans-serif;position:relative}}
.grid{{position:absolute;inset:0;background-image:radial-gradient(#2a2f38 1px,transparent 1.2px);background-size:24px 24px;-webkit-mask-image:radial-gradient(120% 90% at 78% 50%,#000 30%,transparent 80%)}}
.shot{{position:absolute;top:96px;right:-170px;width:720px;transform:rotate(-4deg);border:1px solid #2c313a;border-radius:10px;box-shadow:0 30px 80px #0009;-webkit-mask-image:linear-gradient(90deg,transparent 0,#000 34%,#000 100%),linear-gradient(180deg,#000 72%,transparent 100%);-webkit-mask-composite:source-in;opacity:.92}}
.frame{{position:absolute;inset:34px 44px;border:1px solid #23272e}}
.dot{{position:absolute;width:7px;height:7px;border:1px solid #4a505c;background:#101216;transform:rotate(45deg)}}
.text{{position:absolute;left:96px;top:0;bottom:0;width:600px;display:flex;flex-direction:column;justify-content:center}}
.text::before{{content:"";position:absolute;inset:-40px -140px -40px -120px;background:radial-gradient(closest-side,#101216 55%,transparent);z-index:-1}}
.brand{{display:flex;align-items:center;gap:12px;font-family:Lilex,monospace;font-weight:600;font-size:26px}}
.brand svg{{width:32px;height:32px;color:#8dbcf2}}
.brand span{{color:#6b717d;font-weight:400}}
h1{{font-family:"IBM Plex Serif",serif;font-style:italic;font-weight:300;font-size:{86 if len(post["title"]) < 18 else 64}px;line-height:1.05;margin-top:26px;letter-spacing:-.02em}}
.by{{margin-top:30px;color:#a4aab6;font-size:21px;display:flex;align-items:center;gap:14px}}
.by img{{width:34px;height:34px;border-radius:50%}}
</style></head><body>
<div class="grid"></div>
<img class="shot" src="{picture}">
<div class="frame"></div>
<i class="dot" style="left:40px;top:30px"></i><i class="dot" style="right:40px;top:30px"></i><i class="dot" style="left:40px;bottom:30px"></i><i class="dot" style="right:40px;bottom:30px"></i>
<div class="text">
<div class="brand">{MARK}Arc <span>/ blog</span></div>
<h1>{esc(post["title"])}</h1>
<p class="by"><img src="{AVATAR}">{esc(AUTHOR)} · {long_date(post["day"])}</p>
</div></body></html>"""


def shoot(html_text, out):
    with tempfile.TemporaryDirectory() as folder:
        html = Path(folder) / "share.html"
        html.write_text(html_text, encoding="utf-8")
        subprocess.run([str(EDGE), "--headless=new", "--disable-gpu", "--hide-scrollbars", "--allow-file-access-from-files", f"--force-device-scale-factor={SCALE}",
                        f"--window-size={WIDTH},{HEIGHT}", "--virtual-time-budget=8000", f"--user-data-dir={Path(folder) / 'profile'}",
                        f"--screenshot={out}", html.as_uri()], check=True, capture_output=True, timeout=120)
    print(out)


def main():
    results = json.loads((SOURCE / "benchmark.json").read_text(encoding="utf-8"))
    shoot(page(results), SITE / "benchmark.png")
    for post in read_posts():
        shoot(post_page(post), SOURCE / "blog" / f"{post['slug']}.png")


if __name__ == "__main__":
    sys.exit(main())
