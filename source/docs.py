import json
import re
from html import escape, unescape
from pathlib import Path

from md import render

SOURCE = Path(__file__).parent
SITE_URL = "https://muhammad-owais-warsi.github.io/arc/"
DOCS_URL = SITE_URL + "docs/"
PAGES = SOURCE / "docs"
CHEVRON = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="m6 4 4 4-4 4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>'


def href(slug):
    return "./" if slug == "index" else f"{slug}.html"


def markdown_name(slug):
    return f"{slug}.md"


def standalone(text):
    text = re.sub(r"\]\(([a-z0-9-]+)\.html(#[^)]*)?\)", lambda m: f"]({DOCS_URL}{markdown_name(m.group(1))}{m.group(2) or ''})", text)
    return re.sub(r"\]\(\.\./([^)]*)\)", lambda m: f"]({SITE_URL}{m.group(1)})", text)


def plain(html):
    text = re.sub(r"<i class=\"out\"[^>]*>.*?</i>", "", html)
    text = re.sub(r"\s+", " ", re.sub(r"<[^>]+>", " ", text)).strip()
    return unescape(re.sub(r"\s+([.,;:!?)])", r"\1", re.sub(r"([(])\s+", r"\1", text)))


def flatten(items):
    for slug, title, *children in items:
        yield slug, title
        if children:
            yield from flatten(children[0])


def sections(html):
    found, current = [], ("", "")
    for part in re.split(r'(<h[23] id="[^"]+">.*?</h[23]>)', html):
        head = re.match(r'<h[23] id="([^"]+)">(.*?)</h[23]>', part)
        if head:
            current = (head.group(1), plain(head.group(2)))
        else:
            found.append((current, plain(part)))
    return found


def entries(items, here):
    out = []
    for slug, title, *children in items:
        current = ' class="active" aria-current="page"' if slug == here else ""
        link = f'<a href="{href(slug)}"{current}>{escape(title)}</a>'
        if children:
            toggle = f'<button class="toggle" aria-label="Show or hide pages under {escape(title)}" aria-expanded="true">{CHEVRON}</button>'
            out.append(f'<li class="item expanded">{link}{toggle}<ol>{entries(children[0], here)}</ol></li>')
        else:
            out.append(f'<li class="item">{link}</li>')
    return "".join(out)


def sidebar(groups, here):
    parts = []
    for group, items in groups:
        parts.append(f'<li class="part"><button class="title" aria-expanded="true">{escape(group)}{CHEVRON}</button><ol>{entries(items, here)}</ol></li>')
    return f'<ol class="chapter">{"".join(parts)}</ol>'


def toc(found):
    if not found:
        return ""
    links = "".join(f'<a class="h{level}" href="#{anchor}">{escape(text)}</a>' for level, anchor, text in found)
    return f'<p class="toc-title">On This Page</p>{links}'


def pager(order, here):
    at = [slug for slug, _ in order].index(here)
    parts = []
    if at > 0:
        slug, title = order[at - 1]
        parts.append(f'<a class="footer-button" href="{href(slug)}" rel="prev" title="{escape(title)}"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10 3.5 5.5 8l4.5 4.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>{escape(title)}</a>')
    if at + 1 < len(order):
        slug, title = order[at + 1]
        parts.append(f'<a class="footer-button" href="{href(slug)}" rel="next" title="{escape(title)}">{escape(title)}<svg viewBox="0 0 16 16" aria-hidden="true"><path d="m6 3.5 4.5 4.5L6 12.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg></a>')
    return "".join(parts)


def build(site, style):
    groups = json.loads((PAGES / "nav.json").read_text(encoding="utf-8"))
    order = [page for _, items in groups for page in flatten(items)]
    sources = {slug: (PAGES / f"{slug}.md").read_text(encoding="utf-8") for slug, _ in order}
    rendered = {slug: render(sources[slug]) for slug, _ in order}
    index = []
    for slug, title in order:
        _, body, _ = rendered[slug]
        for (anchor, head), text in sections(body):
            link = href(slug) + (f"#{anchor}" if anchor else "")
            index.append({"page": title, "title": head or title, "href": link, "text": text[:900]})
    template = (SOURCE / "docs.html").read_text(encoding="utf-8")
    script = (SOURCE / "docs.js").read_text(encoding="utf-8")
    css = "\n".join(re.findall(r"@font-face\{[^}]*\}", style)) + "\n" + (SOURCE / "docs.css").read_text(encoding="utf-8")
    out = site / "docs"
    out.mkdir(exist_ok=True)
    for old in [*out.glob("*.html"), *out.glob("*.md")]:
        old.unlink()
    pages = []
    for slug, title in order:
        heading, body, found = rendered[slug]
        first = re.search(r"<p>(.*?)</p>", body)
        description = plain(first.group(1))[:160] if first else title
        values = dict(
            TITLE=escape(heading or title),
            DESCRIPTION=escape(description, quote=True),
            FILE="" if slug == "index" else f"{slug}.html",
            MARKDOWN=markdown_name(slug),
            DOCS_STYLE=css,
            SIDEBAR=sidebar(groups, slug),
            CONTENT=body,
            PAGER=pager(order, slug),
            TOC=toc(found),
            SEARCH_INDEX="const INDEX=" + json.dumps(index, ensure_ascii=False).replace("</", "<\\/") + ";",
            DOCS_JS=script,
        )
        missing = [key for key in values if not re.search(rf"\b{key}\b", template)]
        assert not missing, missing
        page = re.sub(r"\b(" + "|".join(values) + r")\b", lambda m: values[m.group(1)], template)
        (out / f"{slug}.html").write_text(page, encoding="utf-8", newline="\n")
        (out / markdown_name(slug)).write_text(standalone(sources[slug]), encoding="utf-8", newline="\n")
        group = next(name for name, items in groups if slug in dict(flatten(items)))
        pages.append(dict(slug=slug, title=title, group=group, description=description, markdown=standalone(sources[slug])))
    return pages
