import re
from html import escape as esc
from pathlib import Path

SOURCE = Path(__file__).parent
SITE_URL = "https://muhammad-owais-warsi.github.io/arc/"
HOME_ONLY = (
    "$('n').innerHTML", "const parts=", "const shots=", "const pick=", "pick(0)",
    "const values={},seen=", "const show=(id,", "const INSTALLERS=", "const countDownloads=", "if(showsDownloads",
    "const fill=async", "if(info.ok)", "if(people.ok)", "if(release.ok)", "if($('stars'))",
)
LEAVE_HOME = "window.arcReach=id=>{location.href='./#'+id};"


def meta(top, name, value, attribute="property"):
    pattern = rf'(<meta {attribute}="{re.escape(name)}" content=")[^"]*'
    return re.sub(pattern, lambda m: m.group(1) + value, top, count=1)


def wrap(home, *, title, description, url, image, alt, style, content, current, script="", base="", kind="website"):
    start = home.index('<section class="band ruled">')
    foot = home.index('<footer class="foot">')
    top, bottom = home[:start], home[foot:]
    top = re.sub(r"<title>.*?</title>", f"<title>{esc(title)}</title>", top, count=1)
    top = meta(top, "description", esc(description), "name")
    top = re.sub(r'(<link rel="canonical" href=")[^"]*', lambda m: m.group(1) + url, top, count=1)
    top = meta(top, "og:url", url)
    top = meta(top, "og:type", kind)
    top = meta(top, "og:title", esc(title))
    top = meta(top, "og:description", esc(description))
    top = meta(top, "og:image", SITE_URL + image)
    top = meta(top, "og:image:width", "2400")
    top = meta(top, "og:image:height", "1260")
    top = meta(top, "og:image:alt", esc(alt))
    if base:
        top = top.replace("<head>", f'<head><base href="{base}">', 1)
    top = top.replace("</style>", style + "</style>", 1)
    page = top + content + bottom
    page = re.sub(r'(<a\b[^>]*?)href="#top"', r'\1href="./"', page)
    page = re.sub(r'(<a\b[^>]*?)href="#([a-z][\w-]*)"', r'\1href="./#\2"', page)
    page = page.replace(f'<a href="{current}">', f'<a href="{current}" aria-current="page">', 1)
    brand = (SOURCE / "brand.js").read_text(encoding="utf-8")
    assert brand in page
    page = page.replace(brand, "", 1)
    lines = [line for line in page.split("\n") if not line.startswith(HOME_ONLY)]
    return "\n".join(lines).replace("</body>", f"<script>{script}{LEAVE_HOME}</script></body>", 1)
