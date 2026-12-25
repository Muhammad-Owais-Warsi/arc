import re
import shutil
from datetime import date, datetime, timezone
from email.utils import format_datetime
from html import escape as esc
from pathlib import Path

from md import render
from shell import SITE_URL, wrap

SOURCE = Path(__file__).parent
POSTS = SOURCE / "blog"
BLOG_URL = SITE_URL + "blog/"
NODES = '<span class="nodes" aria-hidden="true">' + "<i></i>" * 8 + "</span>"
AUTHOR = "Muhammad Owais Warsi"
AVATAR = "https://github.com/Muhammad-Owais-Warsi.png?size=96"
PROFILE = "https://github.com/Muhammad-Owais-Warsi"
SIGNPOST = '<svg viewBox="0 0 24 24" width="14" height="14" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6H5a2 2 0 0 0-2 2v3a2 2 0 0 0 2 2h13l4-3.5L18 6Z"/><path d="M12 13v8"/><path d="M12 3v3"/></svg>'
HASH = '<svg viewBox="0 0 24 24" width="10" height="10" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9h16M4 15h16M10 3 8 21M16 3l-2 18"/></svg>'
FEED = '<link rel="alternate" type="application/rss+xml" title="Arc blog" href="https://muhammad-owais-warsi.github.io/arc/blog/feed.xml">'


def front(text):
    found = re.match(r"---\n(.*?)\n---\n", text.replace("\r\n", "\n"), re.S)
    fields = dict(line.split(": ", 1) for line in found.group(1).split("\n"))
    return fields, text.replace("\r\n", "\n")[found.end():]


def long_date(day):
    return f"{day.day} {day:%B %Y}"


def read_posts():
    posts = []
    for path in POSTS.glob("*.md"):
        fields, body = front(path.read_text(encoding="utf-8"))
        _, html, toc = render(body)
        slug = path.stem
        html = re.sub(r'href="#([\w-]+)"', rf'href="blog/{slug}#\1"', html)
        html = re.sub(r'(<h[23] id="[^"]+"><a href="[^"]+">)', rf'\1<span class="hash">{HASH}</span>', html)
        posts.append(dict(slug=slug, title=fields["title"], summary=fields["summary"], picture=fields["picture"], day=date.fromisoformat(fields["date"]), body=body, html=html, toc=toc))
    return sorted(posts, key=lambda post: post["day"], reverse=True)


def byline(post):
    return (
        f'<a class="author" href="{PROFILE}"><img src="{AVATAR}" alt="" width="16" height="16">{AUTHOR}</a>'
        f'<time class="when" datetime="{post["day"].isoformat()}">{long_date(post["day"])}</time>'
    )


def toc(post):
    links = "".join(f'<a class="h{level}" href="blog/{post["slug"]}#{anchor}">{esc(text)}</a>' for level, anchor, text in post["toc"])
    return f'<p class="side-title">On this page</p><div class="side-links">{links}</div>'


def card(post, newest):
    mark = '<span class="new">Newest</span>' if newest else ""
    return (
        f'<a class="post-card" href="blog/{post["slug"]}"><img src="blog/{post["slug"]}.png" alt="" loading="lazy">'
        f'<span class="post-card-text"><b>{esc(post["title"])}</b><span>{esc(post["summary"])}</span>'
        f'<span class="post-card-foot"><img src="{AVATAR}" alt="" width="20" height="20">{AUTHOR}<time>{long_date(post["day"])}</time>{mark}</span></span></a>'
    )


def row(post):
    return f'<li><a href="blog/{post["slug"]}"><span>{esc(post["title"])}</span><time>{post["day"]:%d %b %Y}</time></a></li>'


def index_content(posts):
    shown = posts[:3]
    cards = "".join(card(post, at == 0) for at, post in enumerate(shown))
    every = ""
    if len(posts) > len(shown):
        every = f"""<section class="band">{NODES}<div class="frame"><div class="mid"><h2>Every post</h2></div><ul class="post-rows">{"".join(row(post) for post in posts)}</ul></div></section>"""
    return f"""<section class="band ruled">{NODES}<div class="frame hello"><h1>Blog</h1><p>Keep up with news about Arc.</p><div class="row"><a class="btn" href="blog/feed.xml">RSS feed</a></div></div></section>

<section class="band">{NODES}<div class="frame"><div class="post-cards" style="--n:{len(shown)}">{cards}</div></div></section>
{every}"""


def post_content(post, others):
    more = ""
    if others:
        more = f"""<section class="band">{NODES}<div class="frame"><div class="mid"><h2>More from the blog</h2></div><ul class="post-rows">{"".join(row(other) for other in others[:3])}</ul></div></section>"""
    return f"""<section class="band ruled">{NODES}<div class="frame post-head"><h1>{esc(post["title"])}</h1>{byline(post)}</div></section>

<section class="band">{NODES}<div class="frame post-body"><article class="post">{post["html"]}</article><aside class="post-side">{toc(post)}<div class="side-card"><p>{SIGNPOST}Try Arc</p><a class="lk" href="./#download">Download →</a><a class="lk" href="benchmark">Benchmarks →</a><a class="lk" href="./#roadmap">Roadmap →</a></div></aside></div></section>
{more}"""


def markdown(post):
    return f"# {post['title']}\n\n{AUTHOR}, {long_date(post['day'])}\n\n> {post['summary']}\n\n{post['body'].strip()}\n"


def feed(posts):
    items = "".join(
        f"<item><title>{esc(post['title'])}</title><link>{BLOG_URL}{post['slug']}</link><guid>{BLOG_URL}{post['slug']}</guid>"
        f"<pubDate>{format_datetime(datetime(post['day'].year, post['day'].month, post['day'].day, tzinfo=timezone.utc))}</pubDate>"
        f"<description>{esc(post['summary'])}</description></item>"
        for post in posts
    )
    return f'<?xml version="1.0" encoding="utf-8"?>\n<rss version="2.0"><channel><title>Arc blog</title><link>{BLOG_URL}</link><description>Keep up with news about Arc.</description>{items}</channel></rss>\n'


STYLE = """
.post-cards{display:grid;grid-template-columns:repeat(var(--n),minmax(0,1fr));gap:1px;background:var(--line)}
.post-cards[style="--n:1"] .post-card{grid-template-columns:minmax(0,1.15fr) minmax(0,1fr);align-items:center;gap:32px;padding:28px}
.post-cards[style="--n:1"] .post-card-text b{font-size:30px}
.post-cards[style="--n:1"] .post-card-text>span:not(.post-card-foot){font-size:16px}
.post-card{display:grid;align-content:start;background:var(--bg);text-decoration:none;padding:18px;gap:14px}
.post-card:hover{background:var(--soft)}
.post-card>img{width:100%;aspect-ratio:1200/630;object-fit:cover;border:1px solid var(--line);border-radius:4px;display:block}
.post-card-text{display:grid;gap:6px}
.post-card-text b{font-family:'IBM Plex Serif',Georgia,serif;font-weight:400;font-size:19px;line-height:1.35}
.post-card-text>span:not(.post-card-foot){color:var(--dim);font-size:14px}
.post-card-foot{display:flex;align-items:center;gap:8px;margin-top:8px;font-size:13px;color:var(--dim)}
.post-card-foot img{border-radius:50%}
.post-card-foot time{margin-left:auto}
.new{font-size:11px;color:var(--link);border:1px solid var(--edge);background:var(--tint);border-radius:3px;padding:0 6px}
@media(max-width:900px){.post-cards{grid-template-columns:1fr}.post-cards .post-card{grid-template-columns:1fr!important}}
.post-rows{border-top:1px solid var(--line)}
.post-rows a{display:flex;justify-content:space-between;gap:20px;padding:16px 28px;border-bottom:1px solid var(--line);text-decoration:none}
.post-rows li:last-child a{border-bottom:0}
.post-rows a:hover{background:var(--soft)}
.post-rows span{font-family:'IBM Plex Serif',Georgia,serif;font-size:17px}
.post-rows time{color:var(--dim);font-size:14px;font-variant-numeric:tabular-nums;white-space:nowrap}
.post-head{position:relative;display:grid;justify-items:start;gap:24px;padding:64px 48px;overflow:clip}
.post-head::after{content:"";position:absolute;inset:0;z-index:-1;background:repeating-linear-gradient(-45deg,var(--line) 0 1px,transparent 1px 8px);-webkit-mask-image:linear-gradient(90deg,transparent 35%,#000);mask-image:linear-gradient(90deg,transparent 35%,#000);opacity:.35}
.post-head h1{max-width:850px;font-size:32px;line-height:1.2;font-weight:300;font-style:normal;letter-spacing:normal;color:var(--link)}
.author{display:inline-flex;align-items:center;gap:8px;font-size:16px;line-height:24px;color:var(--ink);text-decoration:underline;text-decoration-color:light-dark(#1446dc33,#50a2ff66)}
.author:hover{text-decoration-color:var(--link)}
.author img{border-radius:50%}
.when{margin-top:-14px;font-size:12px;line-height:16px;color:light-dark(#393b43,#727786)}
.post-body{display:flex;justify-content:space-between;align-items:flex-start;gap:64px;padding:48px}
.post{flex:1;min-width:0;max-width:740px;font-size:16px;line-height:26px;color:var(--dim)}
.post p{margin:0 0 16px}
.post a.lk{color:var(--link);text-decoration:underline;text-decoration-color:color-mix(in srgb,var(--link) 20%,transparent)}
.post a.lk:hover{text-decoration-color:var(--link)}
.post i.out{display:none}
.post h2{font-size:25.6px;line-height:32px;font-weight:360;color:var(--ink);margin:32px 0 16px;padding-bottom:10px;border-bottom:1px solid light-dark(#e1e2e6,#1d1f24)}
.post h3{font-size:20px;line-height:28px;font-weight:360;color:var(--ink);margin:28px 0 12px}
.post h2 a,.post h3 a{position:relative;display:flex;align-items:center;text-decoration:none;color:inherit}
.post .hash{position:absolute;left:-28px;display:grid;place-items:center;width:20px;height:20px;border:1px solid var(--line);border-radius:2px;background:var(--card);color:var(--link);box-shadow:0 1px 2px #0000000d;opacity:0}
.post h2:hover .hash,.post h3:hover .hash{opacity:1}
.post ul,.post ol{margin:0 0 16px 6px;padding:0 0 8px 16px}
.post ul{list-style:disc outside}
.post ol{list-style:decimal outside}
.post li{margin-bottom:8px;padding-left:6px;line-height:24px}
.post li::marker{color:var(--dim);font-size:14px}
.post strong{font-weight:700;color:light-dark(#23242a,#cbcdd3)}
.post code{font-family:Lilex,monospace;font-size:.875em;color:var(--ink);background:color-mix(in srgb,var(--link) 10%,transparent);border-radius:2px;padding:2px 4px;margin:0 -2px}
.post pre{margin:0 0 16px;background:var(--card);border:1px solid var(--line);border-radius:4px;padding:16px;overflow-x:auto;line-height:1.6}
.post pre code{background:none;padding:0;margin:0}
.post .scroll{margin:0 0 16px;overflow-x:auto;border:1px solid var(--line);border-radius:4px}
.post table{width:100%;border-collapse:collapse;font-size:14px;line-height:20px;font-variant-numeric:tabular-nums}
.post th,.post td{padding:10px 14px;text-align:left;border-bottom:1px solid var(--line);white-space:nowrap}
.post th{font-weight:400;color:var(--dim)}
.post td{color:var(--ink)}
.post tr:last-child td{border-bottom:0}
.post-side{position:sticky;top:96px;flex:none;width:256px;display:flex;flex-direction:column;gap:4px}
.side-title{margin-bottom:8px;font:12px/16px Lilex,monospace;color:var(--dim)}
.side-links{display:grid;gap:4px;margin-left:2px;padding-left:16px;border-left:1px solid light-dark(#cbcdd3,#1b1d22)}
.side-links a{font-size:14px;line-height:20px;color:light-dark(#000000,#cbcdd3);text-decoration:underline;text-decoration-color:color-mix(in srgb,var(--link) 20%,transparent)}
.side-links a:hover{text-decoration-color:var(--link)}
.side-links a.h3{margin-left:12px}
.side-card{display:grid;justify-items:start;gap:2px;margin-top:24px;padding:10px;border:1px solid var(--line);border-radius:4px;background:light-dark(#ffffff99,#15181d33)}
.side-card p{display:flex;align-items:center;gap:8px;margin-bottom:4px;font-size:14px;line-height:20px;color:var(--dim)}
.side-card a{margin-left:22px;font-size:14px;line-height:20px;color:var(--link);text-decoration:underline;text-decoration-color:color-mix(in srgb,var(--link) 20%,transparent)}
.side-card a:hover{text-decoration-color:var(--link)}
@media(max-width:1000px){.post-side{display:none}.post .hash{display:none}}
@media(max-width:700px){.post-head{padding:24px 16px}.post-body{padding:16px}}
"""


def build(site, home):
    posts = read_posts()
    out = site / "blog"
    if out.exists():
        shutil.rmtree(out)
    out.mkdir()
    for post in posts:
        if (SOURCE / "blog" / f"{post['slug']}.png").exists():
            shutil.copy(SOURCE / "blog" / f"{post['slug']}.png", out / f"{post['slug']}.png")
    newest = posts[0]
    index = wrap(
        home,
        title="Arc blog",
        description=f"Keep up with news about Arc, the open source API client your agent can drive. Latest: {newest['title']}.",
        url=BLOG_URL,
        image=f"blog/{newest['slug']}.png",
        alt=newest["title"],
        style=STYLE,
        content=index_content(posts),
        current="blog/",
        base="../",
    ).replace("</head>", FEED + "</head>", 1)
    (out / "index.html").write_text(index, encoding="utf-8", newline="\n")
    for post in posts:
        page = wrap(
            home,
            title=f"{post['title']} | Arc blog",
            description=post["summary"],
            url=BLOG_URL + post["slug"],
            image=f"blog/{post['slug']}.png",
            alt=post["title"],
            style=STYLE,
            content=post_content(post, [other for other in posts if other is not post]),
            current="blog/",
            base="../",
            kind="article",
        ).replace("</head>", FEED + "</head>", 1)
        (out / f"{post['slug']}.html").write_text(page, encoding="utf-8", newline="\n")
        (out / f"{post['slug']}.md").write_text(markdown(post), encoding="utf-8", newline="\n")
    (out / "feed.xml").write_text(feed(posts), encoding="utf-8", newline="\n")
    return [dict(slug=post["slug"], title=post["title"], summary=post["summary"], markdown=markdown(post)) for post in posts]
