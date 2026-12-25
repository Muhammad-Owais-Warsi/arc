import html
import json
import re
from html.parser import HTMLParser

SITE_URL = "https://muhammad-owais-warsi.github.io/arc/"
REPO = "https://github.com/Muhammad-Owais-Warsi/arc"
PLATFORMS = {".exe": "Windows installer", ".dmg": "macOS app", ".tar.gz": "Linux package"}


class Sections(HTMLParser):
    def __init__(self):
        super().__init__()
        self.section, self.tag, self.found = None, None, {}

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if attrs.get("id") and (tag == "section" or (tag == "div" and "hidden" in attrs)):
            self.section = attrs["id"]
            self.found.setdefault(self.section, [])
        if tag in ("h2", "h3", "p") and self.section and "tag" not in (attrs.get("class") or "").split():
            self.tag = tag
            self.found[self.section].append([tag, ""])

    def handle_endtag(self, tag):
        if tag == self.tag:
            self.tag = None

    def handle_data(self, data):
        if self.tag and self.section:
            self.found[self.section][-1][1] += data


def tidy(text):
    return re.sub(r"\s+", " ", text.replace("↗", "")).strip()


def pairs(blocks):
    blocks = [(tag, tidy(text)) for tag, text in blocks if tidy(text)]
    lead = [text for tag, text in blocks if tag == "h2"][:1]
    rows, heading = [], None
    for tag, text in blocks:
        if tag == "h3":
            heading = text
        elif tag == "p" and heading:
            rows.append(f"- **{heading}**: {text}")
            heading = None
    return lead, [text for tag, text in blocks if tag == "p"][:1], rows


def js_list(script, name):
    found = re.search(rf"(?:const {name}=|\$\('{name}'\)\.innerHTML=)(\[.*?\])(?:;|\.map)", script)
    return json.loads(found.group(1).replace("'", '"')) if found else []


def platform(name):
    return next((label for ending, label in PLATFORMS.items() if name.endswith(ending)), name)


def section(title, blocks, extra=()):
    lead, intro, rows = pairs(blocks)
    lines = [f"## {title}", ""]
    if lead:
        lines.append(f"{lead[0]}. {intro[0]}" if intro else lead[0])
        lines.append("")
    return [line for line in lines + list(extra) + rows] + [""]


def docs_section(pages):
    lines = ["## Docs", "", f"Every page is also plain Markdown. All of them in one file: {SITE_URL}llms-full.txt", ""]
    for group in dict.fromkeys(entry["group"] for entry in pages):
        lines += [f"### {group}", ""]
        lines += [f"- [{entry['title']}]({SITE_URL}docs/{entry['slug']}.md): {entry['description']}" for entry in pages if entry["group"] == group]
        lines.append("")
    return lines


def full(page, pages, benchmark="", posts=()):
    summary = re.search(r'<meta name="description" content="([^"]*)"', page).group(1)
    lines = ["# Arc Docs", "", f"> {summary}", "", f"Website: {SITE_URL}", f"Source code: {REPO}", ""]
    for entry in pages:
        lines += ["---", "", f"Source: {SITE_URL}docs/{entry['slug']}.md", "", entry["markdown"].strip(), ""]
    if benchmark:
        lines += ["---", "", f"Source: {SITE_URL}benchmark.md", "", benchmark.strip(), ""]
    for post in posts:
        lines += ["---", "", f"Source: {SITE_URL}blog/{post['slug']}.md", "", post["markdown"].strip(), ""]
    return "\n".join(lines)


def build(page, script, pages=(), benchmark="", posts=()):
    found = Sections()
    found.feed(page)
    found = found.found
    title = tidy(html.unescape(re.search(r"<title>(.*?)</title>", page).group(1)))
    summary = re.search(r'<meta name="description" content="([^"]*)"', page).group(1)
    agents = js_list(script, "n")
    safety = [f"- **{name}**: {text}" for name, text in js_list(script, "parts")]
    downloads = re.findall(r'href="(https://github\.com/[^"]+/releases/latest/download/([^"]+))"', page)
    linux = re.search(r'<code id="curl">([^<]*)</code>', page)
    lines = [f"# {title.split(':')[0]}", "", f"> {summary}", ""]
    lines += [f"Website: {SITE_URL}", f"Source code: {REPO}", ""]
    lines += section("Agents", found.get("agents", []), [f"Agents it works with: {', '.join(agents)}."])
    lines += ["## Agent safety", ""] + safety + [""]
    lines += section("Stress tests", found.get("stress", []))
    lines += section("Features", found.get("features", []))
    lines += ["## Download", ""]
    lines += [f"- [{platform(name)}]({link})" for link, name in dict.fromkeys(downloads)]
    if linux:
        lines.append(f"- Linux install command: `{html.unescape(linux.group(1))}`")
    lines += [f"- [All releases and changelog]({REPO}/releases)", ""]
    if benchmark:
        summary = re.search(r"^> (.*)$", benchmark, re.M).group(1)
        lines += ["## Benchmarks", "", summary, "", f"- [Every number, in Markdown]({SITE_URL}benchmark.md)", f"- [The raw results]({SITE_URL}results.json)", f"- [How to run it]({REPO}/blob/master/bench/README.md)", ""]
    if posts:
        lines += ["## Blog", ""] + [f"- [{post['title']}]({SITE_URL}blog/{post['slug']}.md): {post['summary']}" for post in posts] + [""]
    lines += docs_section(pages)
    lines += ["## More", ""]
    lines += [f"- [README]({REPO}#readme)", f"- [Contributing]({REPO}/blob/master/CONTRIBUTING.md)"]
    lines += [f"- [Report an issue]({REPO}/issues)", f"- [License: Apache 2.0]({REPO}/blob/master/LICENSE)"]
    lines += [f"- [Docs]({SITE_URL}docs/)", f"- [Roadmap]({SITE_URL}#roadmap)", f"- [Brand kit]({SITE_URL}#brand)", ""]
    return "\n".join(lines)
