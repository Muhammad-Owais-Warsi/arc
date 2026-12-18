import math
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ASSETS = HERE.parent.parent / "assets"

OUTER = "M236 730C330 560 392 306 512 306S694 560 788 730"
MIDDLE = "M368 730C424 590 474 462 566 462C650 462 704 556 752 660L788 731"

BACKGROUNDS = {
    "blue": ("#3b7bff", "#1440bd"),
    "dark": ("#2b3038", "#0e1014"),
    "grey": ("#9a9893", "#5f5d59"),
}


def tile(centre=512, radius=412, power=5):
    points = []
    for degree in range(361):
        angle = math.radians(degree)
        x, y = math.cos(angle), math.sin(angle)
        px = centre + radius * math.copysign(abs(x) ** (2 / power), x)
        py = centre + radius * math.copysign(abs(y) ** (2 / power), y)
        points.append(f"{px:.1f} {py:.1f}")
    return "M" + "L".join(points) + "Z"


def mark(colour):
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="206 199 612 612">
<defs><clipPath id="ground"><path d="M0 0H1024V704H0Z"/></clipPath></defs>
<g clip-path="url(#ground)" fill="none" stroke="{colour}" stroke-width="62">
<path d="{MIDDLE}"/>
<path d="{OUTER}"/>
</g>
</svg>
'''


def icon(background, width=62, faint=0.16, scale=1.0, view="90 90 844 844"):
    top, bottom = BACKGROUNDS[background]
    shape = tile()
    stroke = lambda path, paint: f'<path d="{path}" fill="none" stroke="{paint}" stroke-width="{width}"/>'
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}"><defs>'
        f'<linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient>'
        '<linearGradient id="e" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#fff" stop-opacity=".34"/><stop offset=".5" stop-color="#fff" stop-opacity=".06"/><stop offset="1" stop-color="#fff" stop-opacity=".1"/></linearGradient>'
        '<clipPath id="c"><rect x="0" y="0" width="1024" height="704"/></clipPath>'
        f'<linearGradient id="f1" gradientUnits="userSpaceOnUse" x1="360" y1="704" x2="520" y2="480"><stop stop-color="#fff" stop-opacity="{faint}"/><stop offset="1" stop-color="#fff"/></linearGradient>'
        '<linearGradient id="f2" gradientUnits="userSpaceOnUse" x1="490" y1="704" x2="650" y2="600"><stop stop-color="#fff" stop-opacity=".1"/><stop offset="1" stop-color="#fff" stop-opacity=".75"/></linearGradient>'
        f'</defs><path d="{shape}" fill="url(#b)"/><path d="{shape}" fill="none" stroke="url(#e)" stroke-width="5"/>'
        f'<g transform="translate(512 512) scale({scale}) translate(-512 -505)"><g clip-path="url(#c)">'
        f'{stroke(MIDDLE, "url(#f1)")}{stroke(OUTER, "#fff")}</g></g></svg>'
    )


def small_icon(background):
    return icon(background, width=74, faint=0.55, scale=1.22, view="96 96 832 832")


def framed(svg, background, share):
    size = 1024
    side = size * share
    offset = (size - side) / 2
    inner = svg.replace("<svg ", f'<svg x="{offset:g}" y="{offset:g}" width="{side:g}" height="{side:g}" ', 1)
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}"><rect width="{size}" height="{size}" fill="{background}"/>{inner}</svg>'


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


def main():
    build = HERE / "build"
    sources = {
        ASSETS / "icons" / "arc.svg": mark("currentColor"),
        ASSETS / "logo" / "mark-white.svg": mark("#fff"),
        ASSETS / "logo" / "mark-black.svg": mark("#14171c"),
        ASSETS / "logo" / "mark-blue.svg": mark("#2e6be6"),
        ASSETS / "logo" / "app-icon.svg": icon("blue"),
        ASSETS / "logo" / "app-icon-dark.svg": icon("dark"),
        ASSETS / "logo" / "app-icon-dev.svg": icon("grey"),
        build / "app-icon-small.svg": small_icon("blue"),
        build / "app-icon-dev-small.svg": small_icon("grey"),
        build / "mark-on-black.svg": framed(mark("#fff"), "#000", 0.62),
    }
    for path, text in sources.items():
        write(path, text)
    subprocess.run(["cargo", "run", "--quiet", "--release", "--locked", "--", str(ASSETS / "logo"), str(build)], cwd=HERE, check=True)


if __name__ == "__main__":
    main()
