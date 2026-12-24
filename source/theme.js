{const modes=[...document.querySelectorAll('[data-mode]')];
const paint=m=>{document.documentElement.style.colorScheme=m==='auto'?'':m;modes.forEach(b=>b.setAttribute('aria-pressed',b.dataset.mode===m))};
let mode='auto';try{mode=localStorage.getItem('arc-mode')||mode}catch{}
paint(mode);
modes.forEach(b=>b.onclick=()=>{paint(b.dataset.mode);try{localStorage.setItem('arc-mode',b.dataset.mode)}catch{}});
}
