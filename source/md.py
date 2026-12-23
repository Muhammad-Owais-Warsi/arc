import re
from html import escape


def slug(text):
    return re.sub(r"[^a-z0-9]+", "-", re.sub(r"<[^>]+>", "", text).lower()).strip("-")


def inline(text):
    parts = re.split(r"(`[^`]+`)", text)
    out = []
    for part in parts:
        if part.startswith("`") and part.endswith("`") and len(part) > 1:
            out.append(f"<code>{escape(part[1:-1])}</code>")
            continue
        part = escape(part, quote=False)
        part = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", lambda m: link(m.group(1), m.group(2)), part)
        part = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", part)
        part = re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?![\w*])", r"<em>\1</em>", part)
        out.append(part)
    return "".join(out)


def link(label, href):
    away = href.startswith("http")
    mark = '<i class="out">↗</i>' if away else ""
    return f'<a class="lk" href="{href}">{label}</a>{mark}'


def table(rows):
    cells = [[c.strip() for c in row.strip().strip("|").split("|")] for row in rows]
    head, body = cells[0], cells[2:]
    th = "".join(f"<th>{inline(c)}</th>" for c in head)
    tr = "".join("<tr>" + "".join(f"<td>{inline(c)}</td>" for c in row) + "</tr>" for row in body)
    return f'<div class="scroll"><table><thead><tr>{th}</tr></thead><tbody>{tr}</tbody></table></div>'


def callout(lines):
    text = " ".join(line.lstrip("> ").strip() for line in lines)
    kind = "note"
    found = re.match(r"\*\*(Note|Tip|Warning)\*\*:?\s*(.*)", text)
    if found:
        kind, text = found.group(1).lower(), found.group(2)
    return f'<aside class="callout {kind}"><b>{kind.title()}</b><p>{inline(text)}</p></aside>'


def render(source):
    lines = source.replace("\r\n", "\n").split("\n")
    html, toc, i = [], [], 0
    title = ""
    while i < len(lines):
        line = lines[i]
        if not line.strip():
            i += 1
        elif line.startswith("```"):
            body, i = [], i + 1
            while i < len(lines) and not lines[i].startswith("```"):
                body.append(lines[i])
                i += 1
            i += 1
            html.append(f"<pre><code>{escape(chr(10).join(body))}</code></pre>")
        elif m := re.match(r"(#{1,4}) (.+)", line):
            level, text = len(m.group(1)), m.group(2).strip()
            if level == 1:
                title = text
                html.append(f"<h1>{inline(text)}</h1>")
            else:
                anchor = slug(text)
                if level in (2, 3):
                    toc.append((level, anchor, re.sub(r"`", "", text)))
                html.append(f'<h{level} id="{anchor}"><a href="#{anchor}">{inline(text)}</a></h{level}>')
            i += 1
        elif line.startswith("|"):
            rows = []
            while i < len(lines) and lines[i].startswith("|"):
                rows.append(lines[i])
                i += 1
            html.append(table(rows))
        elif line.startswith(">"):
            block = []
            while i < len(lines) and lines[i].startswith(">"):
                block.append(lines[i])
                i += 1
            html.append(callout(block))
        elif re.match(r"(\s*)([-*]|\d+\.) ", line):
            ordered = bool(re.match(r"\s*\d+\. ", line))
            items = []
            while i < len(lines) and (re.match(r"\s*([-*]|\d+\.) ", lines[i]) or (lines[i].startswith("  ") and lines[i].strip())):
                item = re.sub(r"^\s*([-*]|\d+\.) ", "", lines[i])
                if re.match(r"\s*([-*]|\d+\.) ", lines[i]):
                    items.append(item)
                else:
                    items[-1] += " " + lines[i].strip()
                i += 1
            tag = "ol" if ordered else "ul"
            html.append(f"<{tag}>" + "".join(f"<li>{inline(x)}</li>" for x in items) + f"</{tag}>")
        else:
            para = []
            while i < len(lines) and lines[i].strip() and not re.match(r"(#{1,4} |```|\||>|\s*([-*]|\d+\.) )", lines[i]):
                para.append(lines[i].strip())
                i += 1
            html.append(f"<p>{inline(' '.join(para))}</p>")
    return title, "\n".join(html), toc
