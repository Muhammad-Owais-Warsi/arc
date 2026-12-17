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
$('copy').onclick=async e=>{const b=e.currentTarget;try{await navigator.clipboard.writeText($('cmd').textContent);b.firstChild.data='Copied'}catch{b.firstChild.data='Select the text to copy'}setTimeout(()=>b.firstChild.data='Copy commands',1800)};
const mark=()=>document.querySelectorAll('nav a[href="#brand"]').forEach(a=>location.hash===a.hash?a.setAttribute('aria-current','page'):a.removeAttribute('aria-current'));
addEventListener('hashchange',mark);mark();
const menu=$('menu'),isDark=()=>document.documentElement.classList.contains('dark'),name=()=>$('flip').textContent=`Turn Dark Mode ${isDark()?'Off':'On'}`;
$('more').onclick=()=>{name();menu.showModal()};$('shut').onclick=()=>menu.close();
menu.onclick=e=>{if(e.target===menu||e.target.closest('a'))menu.close()};
$('flip').onclick=async()=>{document.querySelector(`.sw [data-mode=${isDark()?'light':'dark'}]`).click();await null;name()};
matchMedia('(min-width:801px)').addEventListener('change',e=>e.matches&&menu.close());
}
