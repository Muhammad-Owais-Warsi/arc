import json
from pathlib import Path
SOURCE=Path(__file__).parent; SITE=SOURCE.parent
R=lambda p:(SOURCE/p).read_text(encoding="utf-8")
def picture(n,t): return next(p for p in (SITE/f"{n}-{t}.webp",SOURCE/"hero"/f"{n}-{t}.webp") if p.exists())
import base64,io
from PIL import Image
def data(b): return "data:image/webp;base64,"+base64.b64encode(b).decode()
def pack(f,**k):
    b=io.BytesIO(); f.save(b,"WEBP",method=6,**k); return data(b.getvalue())
def img(n,t,alt,cls="",inline=False):
    i=Image.open(picture(n,t)).convert("RGB"); w,h=i.size
    if inline: src,extra=data(picture(n,t).read_bytes()),""
    else: src,extra=f"{n}-{t}.webp",f' style="background-image:url({pack(i.resize((28,max(2,28*h//w)),Image.LANCZOS),quality=50)})"'
    return f'<img class="{cls}{t[0]}" src="{src}" width="{w}" height="{h}" alt="{alt}"{extra}>'
def big(n,sn,alt,inline=False): return "".join(img(n,t,alt,"big ",inline)+(img(sn,t,alt,"small ",inline) if sn else "") for t in("light","dark"))
ALTS=dict(asks="The card Arc shows before an agent sends a POST: the address, the body, the environment and three choices, Allow once, Allow for this thread and Reject.",edits="A request tab with the body an agent just filled in. A dot shows it is not saved yet.",secrets="The environment list with api_token shown as dots and base_url shown in full.")
shots="".join(f'<figure class="pair{"" if n=="edits" else " narrow"}" data-shot{"" if n=="asks" else " hidden"}>'+"".join(img(n,t,a) for t in("light","dark"))+"</figure>" for n,a in ALTS.items())
n=len({r[0] for r in json.loads((SITE/"licenses.json").read_text(encoding="utf-8"))})
s=R("page.html")
release=json.loads(R("release.json"))
for k,v in dict(VERSION=release["version"],DATE=release["date"],STYLE=R("style.css"),SYMBOLS=R("symbols.svg"),COUNT=str(n),HOME_JS=R("home.js"),SHOTS=shots,BRAND_JS=R("brand.js"),
 BIG_ARC=big("arc",None,inline=True,alt="Arc with a bookshop workspace open. The agent has filled in a request to add a book and asks before sending it, showing the address, the body and the environment."),
 BIG_STRESS=big("stress",None,"A finished stress test of 400 requests at 40 a second. Response times rise to about 190 ms around the fifth second and a few requests fail. The agent sums it up in the side panel.")).items():
    assert k in s,k; s=s.replace(k,v,1)
import re
def coming_soon(page):
    soon='<span class="btn soon">Coming soon</span>'
    page,buttons=re.subn(r'<a class="btn blue" href="[^"]*/latest/download/[^"]*">.*?Download Now</a>',soon,page)
    page,lines=re.subn(r'<div class="line">.*?</div><p role="status" id="copied">.*?</p>',soon+'<p>Want it now? <a class="lk" href="https://github.com/Muhammad-Owais-Warsi/arc#installation">Build it yourself</a>.</p>',page,flags=re.S)
    page,heads=re.subn(r'<p><span id="released">'+re.escape(release["date"])+r'</span>.*?</p>','<p><span>Coming soon</span></p>',page)
    assert (buttons,lines,heads)==(2,1,1),(buttons,lines,heads)
    return page
if not release["released"]: s=coming_soon(s)
NODES='<span class="nodes" aria-hidden="true">'+'<i></i>'*8+'</span>'
s,marked=re.subn(r'(<section class="band[^"]*"[^>]*>|<footer class="foot">)',lambda m:m.group(1)+NODES,s)
assert marked>10,marked
(SITE/"index.html").write_text(s,encoding="utf-8",newline="\n")
from llms import build as llms
(SITE/"llms.txt").write_text(llms(s,R("home.js")),encoding="utf-8",newline="\n")
