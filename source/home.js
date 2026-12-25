{const $=i=>document.getElementById(i);
const probe=document.createElement('i');probe.hidden=true;probe.style.color='light-dark(rgb(1,1,1),rgb(2,2,2))';document.body.append(probe);
const follow=()=>document.documentElement.classList.toggle('dark',getComputedStyle(probe).color==='rgb(2, 2, 2)');
follow();matchMedia('(prefers-color-scheme:dark)').addEventListener('change',follow);new MutationObserver(follow).observe(document.documentElement,{attributes:true,attributeFilter:['style','data-theme']});
$('n').innerHTML=['Claude Agent','Codex','GitHub Copilot','Gemini CLI','OpenCode','Cursor','goose','Qwen Code','Cline','Mistral Vibe'].map(x=>`<li>${x}</li>`).join('');
const parts=[['It asks before it acts','Sending anything that can change data, reaching a new host, saving and deleting all wait for your yes.'],['You can watch it work','Edits appear live in your tabs and stay unsaved until you save them.'],['Secrets stay hidden','Agents see variable names like {{token}}, and Arc masks the passwords and tokens it recognises.']];
const shots=[...document.querySelectorAll('.stage .pair[data-shot]')];
const pick=(k,focus)=>{$('list').innerHTML=parts.map(([h,p],i)=>`<div class="${i===k?'on':''}"><button aria-expanded="${i===k}" data-i="${i}">${h}</button>${i===k?`<p>${p}</p>`:''}</div>`).join('');shots.forEach((s,i)=>s.hidden=i!==k);if(focus)$('list').querySelector(`[data-i="${k}"]`).focus()};
pick(0);$('list').onclick=e=>{const b=e.target.closest('button');if(b)pick(+b.dataset.i,true)};
addEventListener('keydown',e=>{if(!e.ctrlKey&&!e.metaKey&&!e.altKey&&!e.repeat&&!e.target.closest('input'))[...document.querySelectorAll(`[data-key="${CSS.escape(e.key.toUpperCase())}"]`)].find(b=>b.checkVisibility())?.click()});
const os=/Windows/.test(navigator.userAgent)?'windows':/Mac OS/.test(navigator.userAgent)?'mac':/Linux/.test(navigator.userAgent)&&!/Android/.test(navigator.userAgent)?'linux':'';
const mine=document.querySelector(`[data-os="${os}"]`);if(mine)document.querySelector('.ver').after(mine);
if($('copyline'))$('copyline').onclick=async()=>{const was=$('copied').innerHTML;try{await navigator.clipboard.writeText($('curl').textContent);$('copied').textContent='Copied. Paste it into a terminal.'}catch{getSelection().selectAllChildren($('curl'));$('copied').textContent='Selected. Copy it from here.'}setTimeout(()=>$('copied').innerHTML=was,2400)};
const showRelease=async()=>{const reply=await fetch('https://api.github.com/repos/Muhammad-Owais-Warsi/arc/releases/latest');if(!reply.ok)return;const {tag_name,published_at}=await reply.json();$('version').textContent=tag_name.replace(/^v/,'');$('released').textContent=new Date(published_at).toLocaleDateString('en-US',{year:'numeric',month:'long',day:'numeric'})};
if($('released'))showRelease().catch(()=>{});
const mark=()=>document.querySelectorAll('nav a[href="#brand"],nav a[href="#roadmap"]').forEach(a=>location.hash===a.hash?a.setAttribute('aria-current','page'):a.removeAttribute('aria-current'));
addEventListener('hashchange',mark);mark();
const menu=$('menu'),isDark=()=>document.documentElement.classList.contains('dark'),name=()=>$('flip').textContent=`Turn Dark Mode ${isDark()?'Off':'On'}`;
const fold=(d,ms)=>{if(!d.open||d.classList.contains('out'))return;d.classList.add('out');d.timer=setTimeout(()=>d.close(),ms)};
const unfold=d=>{clearTimeout(d.timer);d.classList.remove('out');d.showModal()};
const settle=d=>d.addEventListener('close',()=>{clearTimeout(d.timer);d.classList.remove('out')});
const sheets=[...menu.querySelectorAll('.sheet')],base=sheets[0],opener=s=>base.querySelector(`[data-open=${s.dataset.sheet}]`);
const lift=s=>{s.inert=false;s.classList.add('up');if(s!==base)s.querySelector('a,button').focus({preventScroll:true})};
const drop=s=>{s.inert=s!==base;s.classList.remove('up');s.style.removeProperty('--drag')};
const front=()=>sheets.filter(s=>s.classList.contains('up')).pop();
const back=s=>{drop(s);opener(s).focus({preventScroll:true})};
const rise=()=>{clearTimeout(menu.timer);name();sheets.forEach(drop);menu.style.removeProperty('--fade');menu.showModal();document.body.style.overflow='hidden';menu.offsetWidth;menu.classList.add('shown');lift(base)};
const shut=()=>{if(!menu.classList.contains('shown'))return;document.body.style.removeProperty('overflow');menu.classList.remove('shown');sheets.forEach(drop);menu.timer=setTimeout(()=>menu.close(),400)};
menu.addEventListener('close',()=>{clearTimeout(menu.timer);document.body.style.removeProperty('overflow');menu.classList.remove('shown');sheets.forEach(drop)});
menu.querySelectorAll('[data-open]').forEach(b=>b.onclick=()=>lift(sheets.find(s=>s.dataset.sheet===b.dataset.open)));
menu.querySelectorAll('.back').forEach(b=>b.onclick=()=>back(b.closest('.sheet')));
$('more').onclick=rise;$('shut').onclick=shut;
menu.oncancel=e=>{e.preventDefault();const s=front();s&&s!==base?back(s):shut()};
menu.onclick=e=>{if(e.target===menu||e.target.closest('a'))shut()};
let drag=null;
menu.addEventListener('pointerdown',e=>{const s=e.target.closest('.sheet');if(e.button||!s||s!==front())return;drag={s,y:e.clientY,t:e.timeStamp,id:e.pointerId,moved:false}});
menu.addEventListener('pointermove',e=>{if(!drag||e.pointerId!==drag.id)return;const dy=e.clientY-drag.y;if(!drag.moved){if(Math.abs(dy)<6)return;if(dy<0||drag.s.scrollTop>0){drag=null;return}drag.moved=true;try{drag.s.setPointerCapture(e.pointerId)}catch{}drag.s.classList.add('dragging');menu.classList.add('dragging')}const by=Math.max(0,dy);drag.s.style.setProperty('--drag',by+'px');if(drag.s===base)menu.style.setProperty('--fade',Math.max(0,1-by/drag.s.offsetHeight))});
const release=e=>{if(!drag||e.pointerId!==drag.id)return;const{s,y,t,moved}=drag;drag=null;if(!moved)return;menu.dragged=true;setTimeout(()=>menu.dragged=false);s.classList.remove('dragging');menu.classList.remove('dragging');menu.style.removeProperty('--fade');const dy=e.clientY-y,quick=dy/Math.max(1,e.timeStamp-t)>.5;if(dy>s.offsetHeight*.3||quick)s===base?shut():back(s);else s.style.removeProperty('--drag')};
menu.addEventListener('pointerup',release);menu.addEventListener('pointercancel',release);
menu.addEventListener('click',e=>{if(menu.dragged){e.preventDefault();e.stopPropagation()}},true);
$('flip').onclick=async()=>{document.querySelector(`.sw [data-mode=${isDark()?'light':'dark'}]`).click();await null;name()};
matchMedia('(min-width:961px)').addEventListener('change',e=>e.matches&&menu.close());
const pal=$('pal'),q=$('palq'),ls=$('palls'),mac=/Mac OS/.test(navigator.userAgent);
$('askkeys').textContent=mac?'⌘ + Shift + P':'Ctrl + Shift + P';
const mode=m=>()=>document.querySelector(`.sw [data-mode=${m}]`).click();
const go=h=>()=>arcReach(h.replace(/^#/,''));
const away=u=>()=>{location.href=u};
const copyMark=async()=>{try{const t=await(await fetch('brand/arc-mark-blue.svg')).text();await navigator.clipboard.writeText(t);return 'Copied the mark'}catch{return 'Copy failed'}};
const groups=()=>[['Switch theme',[[`Turn ${isDark()?'light':'dark'} mode on`,mode(isDark()?'light':'dark')],["Follow the system's settings",mode('auto')]]],
['Arc brand',[['Copy mark as SVG',copyMark],['View brand kit',go('#brand')]]],
['Navigation',[['Home',go('#top')],['Download',go('#download')],['Features',go('#features')],['Stress tests',go('#stress')],['Agents',go('#agents')],['Docs',away('docs/')],['Benchmarks',away('benchmark')],['Blog',away('blog/')],['Roadmap',go('#roadmap')],['Credits',go('#credits')],['Dependency licenses',go('#licenses')],['GitHub',away('https://github.com/Muhammad-Owais-Warsi/arc'),1],['Report an issue',away('https://github.com/Muhammad-Owais-Warsi/arc/issues'),1]]]];
let shown=[],at=0;
const hide=()=>fold(pal,120);settle(pal);
pal.oncancel=e=>{e.preventDefault();hide()};
const draw=()=>{const f=q.value.trim().toLowerCase();shown=[];ls.textContent='';
for(const[h,rows]of groups()){const hit=rows.filter(([t])=>t.toLowerCase().includes(f));if(!hit.length)continue;const li=document.createElement('li');li.className='h';li.textContent=h;li.setAttribute('role','presentation');ls.append(li);
for(const[t,run,out]of hit){const o=document.createElement('li');o.setAttribute('role','option');o.id='po'+shown.length;o.textContent=t;if(out){const i=document.createElement('i');i.textContent='↗';o.append(i)}o.dataset.n=shown.length;ls.append(o);shown.push(run)}}
if(!shown.length){const li=document.createElement('li');li.className='none';li.textContent='Nothing matches';ls.append(li)}at=0;sel()};
const sel=()=>{ls.querySelectorAll('[role=option]').forEach(o=>o.setAttribute('aria-selected',o.dataset.n==at));const o=$('po'+at);if(o){o.scrollIntoView({block:'nearest'});q.setAttribute('aria-activedescendant',o.id)}};
const run=async n=>{const r=shown[n];if(!r)return;const said=await r();if(said){$('palsay').textContent=said;setTimeout(()=>{$('palsay').textContent='';hide()},900)}else hide()};
const open=()=>{if(pal.open)return hide();q.value='';$('palsay').textContent='';draw();unfold(pal);q.focus()};
$('ask').onclick=open;
addEventListener('keydown',e=>{if((e.ctrlKey||e.metaKey)&&e.shiftKey&&e.key.toLowerCase()==='p'){e.preventDefault();if(menu.open)menu.close();open()}},true);
q.oninput=draw;
q.onkeydown=e=>{const n=shown.length;if(e.key==='ArrowDown'){e.preventDefault();at=(at+1)%n;sel()}else if(e.key==='ArrowUp'){e.preventDefault();at=(at-1+n)%n;sel()}else if(e.key==='Enter'){e.preventDefault();run(at)}};
ls.onmousemove=e=>{const o=e.target.closest('[role=option]');if(o&&o.dataset.n!=at){at=+o.dataset.n;sel()}};
ls.onclick=e=>{const o=e.target.closest('[role=option]');if(o)run(+o.dataset.n)};
pal.onclick=e=>{if(e.target===pal)hide()};
}
{const $=i=>document.getElementById(i),repo='https://api.github.com/repos/Muhammad-Owais-Warsi/arc';
const ease=t=>1-Math.pow(1-t,3),spell=n=>Math.round(n).toLocaleString('en-US');
const roll=(el,to,last=0)=>{const start=performance.now(),length=1400;const step=now=>{const t=Math.min((now-start)/length,1);el.textContent=typeof to==='number'?spell(to*ease(t)):to.replace(/\d+$/,d=>Math.round(+d*ease(t)));if(t<1)requestAnimationFrame(step)};requestAnimationFrame(step)};
const values={},seen=new Promise(go=>new IntersectionObserver((e,o)=>{if(e.some(x=>x.isIntersecting)){o.disconnect();go()}},{threshold:.4}).observe(document.querySelector('.stats')));
const show=(id,value)=>seen.then(()=>roll($(id),value));
const INSTALLERS=['Arc-windows-x64-setup.exe','Arc-macos.dmg','Arc-linux-x64.tar.gz'],showsDownloads='downloads' in document.querySelector('.stats').dataset;
const countDownloads=async()=>{const reply=await fetch(repo+'/releases?per_page=100');if(!reply.ok)return;show('downloads',(await reply.json()).flatMap(r=>r.assets).filter(a=>INSTALLERS.includes(a.name)).reduce((n,a)=>n+a.download_count,0))};
if(showsDownloads&&$('downloads-tile')){$('downloads-tile').hidden=false;$('latest-tile').hidden=true;$('downloads').textContent='0';countDownloads().catch(()=>{})}
const fill=async()=>{const [info,people,release]=await Promise.all([fetch(repo),fetch(repo+'/contributors?per_page=1&anon=1'),fetch(repo+'/releases/latest')]);
if(info.ok){const r=await info.json();show('stars',r.stargazers_count);show('forks',r.forks_count)}
if(people.ok){const last=/page=(\d+)>; rel="last"/.exec(people.headers.get('link')||'');show('people',last?+last[1]:(await people.json()).length)}
if(release.ok)show('latest',(await release.json()).tag_name.replace(/^v/,''))};
if($('stars')){for(const id of ['stars','forks','people'])$(id).textContent='0';$('latest').textContent='0.0.0';fill().catch(()=>{})}
{const bar=$('dropdown'),pop=bar.firstElementChild,triggers=[...document.querySelectorAll('nav .drop')],panels=[...bar.querySelectorAll('.panel')];let current=null,timer,hovered=0;
const panelOf=t=>bar.querySelector(`[data-panel="${t.dataset.menu}"]`);
const place=(t,p)=>{const r=t.getBoundingClientRect(),w=p.offsetWidth+2,left=Math.max(8,Math.min(r.left,innerWidth-w-8));bar.style.left=left+'px';bar.style.top=r.bottom+2+'px';pop.style.transformOrigin=`${r.left+r.width/2-left}px -2px`;pop.style.width=p.offsetWidth+'px';pop.style.height=p.offsetHeight+'px'};
const show=t=>{clearTimeout(timer);if(current===t)return;const next=panelOf(t),first=!current;current=t;
triggers.forEach(x=>x.setAttribute('aria-expanded',x===t));
panels.forEach(p=>{if(p!==next&&p.classList.contains('on')){p.classList.remove('on');setTimeout(()=>{if(!p.classList.contains('on'))p.hidden=true},160)}});
next.hidden=false;if(first){bar.classList.add('instant');bar.hidden=false}
place(t,next);
if(first){next.classList.add('on');bar.offsetWidth;bar.classList.remove('instant');requestAnimationFrame(()=>bar.classList.add('open'))}else next.classList.add('on')};
const hide=()=>{if(!current)return;current=null;triggers.forEach(x=>x.setAttribute('aria-expanded','false'));bar.classList.remove('open');setTimeout(()=>{if(current)return;bar.hidden=true;panels.forEach(p=>{p.classList.remove('on');p.hidden=true})},250)};
const later=()=>{clearTimeout(timer);timer=setTimeout(hide,150)};
triggers.forEach(t=>{t.onpointerenter=e=>{if(e.pointerType!=='mouse')return;if(current!==t)hovered=Date.now();show(t)};t.onpointerleave=e=>{if(e.pointerType==='mouse')later()};t.onclick=()=>{if(current===t&&Date.now()-hovered>500)hide();else show(t)}});
bar.onpointerenter=()=>clearTimeout(timer);bar.onpointerleave=e=>{if(e.pointerType==='mouse')later()};
bar.addEventListener('click',e=>{if(e.target.closest('a'))hide()});
document.addEventListener('pointerdown',e=>{if(current&&!e.target.closest?.('#dropdown,nav .drop'))hide()});
addEventListener('keydown',e=>{if(e.key==='Escape'&&current){const t=current;hide();t.focus()}});
addEventListener('scroll',()=>{if(current)place(current,panelOf(current))},{passive:true});addEventListener('resize',hide)}
}
