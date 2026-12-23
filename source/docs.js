{const $=i=>document.getElementById(i);
const box=$('search'),q=$('q'),hits=$('hits'),said=$('said');let shown=[],at=0;
const words=s=>s.toLowerCase().split(/\s+/).filter(Boolean);
const safe=s=>s.replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const teaser=(text,w)=>{const low=text.toLowerCase();let start=Math.max(0,Math.min(...w.map(x=>{const i=low.indexOf(x);return i<0?Infinity:i}))-40);if(!isFinite(start))start=0;let bit=(start?'…':'')+text.slice(start,start+170)+(text.length>start+170?'…':'');let out=safe(bit);w.forEach(x=>{out=out.replace(new RegExp(x.replace(/[.*+?^${}()|[\]\\]/g,'\\$&'),'gi'),m=>`<em>${m}</em>`)});return out};
const find=text=>{const w=words(text);if(!w.length)return[];return INDEX.map(e=>{const hay=(e.page+' '+e.title+' '+e.text).toLowerCase();if(!w.every(x=>hay.includes(x)))return null;const head=(e.page+' '+e.title).toLowerCase();return{e,score:w.filter(x=>head.includes(x)).length*3+(e.title===e.page?1:0)}}).filter(Boolean).sort((a,b)=>b.score-a.score).slice(0,30).map(x=>x.e)};
const draw=()=>{const w=words(q.value);hits.innerHTML='';if(!w.length){said.textContent='';return}said.textContent=shown.length?`${shown.length} result${shown.length===1?'':'s'} for '${q.value.trim()}':`:`No search results for '${q.value.trim()}'.`;shown.forEach((e,i)=>{const li=document.createElement('li');li.className=i===at?'focus':'';li.setAttribute('role','option');li.innerHTML=`<a href="${e.href}">${safe(e.page)}${e.title!==e.page?' » '+safe(e.title):''}</a><span class="teaser">${teaser(e.text,w)}</span>`;hits.append(li)});hits.children[at]?.scrollIntoView({block:'nearest'})};
const open=()=>{box.hidden=false;q.focus();q.select()};const shut=()=>{box.hidden=true};
$('search-open').onclick=open;box.onclick=e=>{if(e.target===box)shut()};
q.oninput=()=>{shown=find(q.value);at=0;draw()};
q.onkeydown=e=>{if(e.key==='ArrowDown'&&shown.length){e.preventDefault();at=(at+1)%shown.length;draw()}else if(e.key==='ArrowUp'&&shown.length){e.preventDefault();at=(at-1+shown.length)%shown.length;draw()}else if(e.key==='Enter'&&shown[at]){location.href=shown[at].href;shut()}};
addEventListener('keydown',e=>{if(e.key==='Escape'&&!box.hidden){shut();return}const typing=/input|textarea/i.test(document.activeElement.tagName);if(!typing&&(e.key==='/'||e.key==='s')&&!e.ctrlKey&&!e.metaKey&&!e.altKey){e.preventDefault();open()}else if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='k'){e.preventDefault();open()}});
const root=document.documentElement,mq=matchMedia('(prefers-color-scheme: dark)');
const shade=()=>root.dataset.theme||(mq.matches?'dark':'light');
const paint=()=>{const now=shade();root.dataset.shade=now;const label=`Switch to ${now==='dark'?'light':'dark'} theme`;$('mode').title=label;$('mode').setAttribute('aria-label',label)};
paint();mq.addEventListener('change',paint);
$('mode').onclick=()=>{const next=shade()==='dark'?'light':'dark';root.dataset.theme=next;try{localStorage.setItem('arc-mode',next)}catch{}paint()};
const toggle=$('sidebar-toggle');toggle.onclick=()=>toggle.setAttribute('aria-expanded',document.body.classList.toggle('sidebar-open'));
document.addEventListener('click',e=>{if(document.body.classList.contains('sidebar-open')&&!e.target.closest('#sidebar,#sidebar-toggle')){document.body.classList.remove('sidebar-open');toggle.setAttribute('aria-expanded','false')}});
document.querySelectorAll('.part>.title,.toggle').forEach(b=>b.onclick=()=>b.setAttribute('aria-expanded',b.getAttribute('aria-expanded')!=='true'));
const marks=[...document.querySelectorAll('.pagetoc a')],heads=marks.map(a=>document.getElementById(a.hash.slice(1))).filter(Boolean);
if(heads.length){const spy=()=>{let on=heads[0];for(const h of heads)if(h.getBoundingClientRect().top<110)on=h;marks.forEach(a=>a.classList.toggle('on',a.hash==='#'+on.id))};addEventListener('scroll',spy,{passive:true});spy()}
const here=document.querySelector('.sidebar a.active');if(here)$('sidebar').scrollTop=here.offsetTop-$('sidebar').clientHeight/2}
