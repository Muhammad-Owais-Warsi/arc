{const $=i=>document.getElementById(i);
const kit=[['Mark, for dark pages','arc-mark-white','#1d2026'],['Mark, for light pages','arc-mark-black','#fff'],['Mark, blue','arc-mark-blue','var(--soft)'],['App icon','arc-icon','var(--soft)'],['App icon, dark','arc-icon-dark','var(--soft)']];
$('kit').innerHTML=kit.map(([h,f,c])=>`<div><div class="pic" style="background:${c}"><img src="brand/${f}.svg" alt="${h}"></div><h3>${h}</h3><div class="get"><button data-f="${f}.svg" aria-label="${h}, download SVG">SVG</button><button data-f="${f}.png" aria-label="${h}, download PNG">PNG</button></div></div>`).join('');
$('cols').innerHTML=[['Arc blue','#1D56D8','#fff'],['Mark blue','#2E6BE6','#fff'],['Sky','#3B7BFF','#08142f'],['Deep blue','#1440BD','#fff'],['Night','#1D2026','#fff'],['Paper','#FFFFFF','#14171c']].map(([n,c,t])=>`<button data-c="${c}" style="background:${c};color:${t}"><b>${n}</b><span>${c}</span></button>`).join('');
const mk='<svg viewBox="0 0 612 612" aria-hidden="true"><use href="#arc"/></svg>';
$('rules').innerHTML=[["Don't stretch it",'transform:scale(1.35,.7)'],["Don't tilt it",'transform:rotate(-18deg)'],["Don't recolour it",'color:#d8481d'],["Don't add a shadow",'filter:drop-shadow(5px 7px 2px #0008)'],["Don't crop it",'width:130%;transform:translate(26%,12%)']].map(([h,s])=>`<div class="no"><div class="pic">${mk.replace('<svg',`<svg style="${s}"`)}</div><h3>${h}</h3></div>`).join('');
$('cols').onclick=async e=>{const b=e.target.closest('button');if(!b)return;const s=b.querySelector('span');try{await navigator.clipboard.writeText(b.dataset.c);s.textContent='Copied'}catch{s.textContent='Copy failed'}setTimeout(()=>s.textContent=b.dataset.c,1400)};
$('kit').onclick=e=>{const f=e.target.closest('button')?.dataset.f;if(!f)return;const a=document.createElement('a');a.href=`brand/${f}`;a.download=f;a.click();$('saved').textContent=`Downloading ${f}`};
const pages=['download','roadmap','brand','licenses'];
const show=()=>{const on=pages.find(p=>location.hash==='#'+p);pages.forEach(p=>$(p).hidden=p!==on);$('home').hidden=!!on;if(on)scrollTo(0,0);else if(location.hash.length>1)document.getElementById(location.hash.slice(1))?.scrollIntoView()};
const loose=()=>{const id=location.hash.slice(1);if(!id||pages.includes(id))return show();history.replaceState(null,'',location.pathname+location.search);reach(id)};
addEventListener('hashchange',loose);if(pages.includes(location.hash.slice(1)))show();
const reach=id=>{if(pages.includes(id)){location.hash=id;return}if(location.hash)history.pushState(null,'',location.pathname+location.search);show();const to=id==='top'?null:$(id);to?to.scrollIntoView():scrollTo(0,0);dispatchEvent(new Event('hashchange'))};
window.arcReach=reach;addEventListener('popstate',show);
document.addEventListener('click',e=>{const a=e.target.closest('a[href^="#"]');if(!a||e.button||e.ctrlKey||e.metaKey||e.shiftKey||e.altKey)return;e.preventDefault();reach(a.getAttribute('href').slice(1))});
if(location.hash&&!pages.includes(location.hash.slice(1)))addEventListener('load',loose)
const el=(t,s)=>{const e=document.createElement(t);e.textContent=s;return e};
const row=([name,version,parts])=>{const li=document.createElement('li'),of=document.createElement('span');parts.forEach(([t,href],i)=>{const e=href?el('a',t):document.createTextNode(t);if(href){e.href=href;e.className='lk'}const p=parts[i-1]?.[0];if(i&&t!==')'&&p!=='(')of.append(' ');of.append(e)});li.append(el('b',name),el('span',version),of);return{li,name:name.toLowerCase(),license:parts.map(p=>p[0]).join(' ').toLowerCase()}};
fetch('licenses.json').then(r=>{if(!r.ok)throw r;return r.json()}).then(d=>{const rows=d.map(row);$('libs').append(...rows.map(r=>r.li));
const find=()=>{const q=$('find').value.trim().toLowerCase();let n=0;for(const r of rows){const on=r.name.includes(q)||r.license.includes(q);r.li.hidden=!on;n+=on}$('found').textContent=!n?'No library matches that.':q?`${n} of ${rows.length} shown`:`${rows.length} entries, as some libraries are used in more than one version`};
$('find').oninput=find;find()}).catch(()=>{$('found').textContent="The list didn't load. Refresh the page to try again."});
const modes=[...document.querySelectorAll('[data-mode]')];
const paint=m=>{document.documentElement.style.colorScheme=m==='auto'?'':m;modes.forEach(b=>b.setAttribute('aria-pressed',b.dataset.mode===m))};
let mode='auto';try{mode=localStorage.getItem('arc-mode')||mode}catch{}
paint(mode);
modes.forEach(b=>b.onclick=()=>{paint(b.dataset.mode);try{localStorage.setItem('arc-mode',b.dataset.mode)}catch{}});
}
