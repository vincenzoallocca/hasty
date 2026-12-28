// Hides what the rules point at. From src/shield.rs: `C` the selectors of this page, `P` the rules
// that need more than a selector, `G` whether the names of the page are to be asked about.
const say=chrome.webview.postMessage.bind(chrome.webview),sheet=new CSSStyleSheet(),NO='{display:none!important}',
add=r=>{try{sheet.insertRule(r,sheet.cssRules.length)}catch(_){}},
on=()=>{try{if(!document.adoptedStyleSheets.includes(sheet))document.adoptedStyleSheets=[...document.adoptedStyleSheets,sheet]}catch(_){}};
// Each selector on its own: one that the engine does not know would take the others with it.
sheet.replaceSync(C.map(s=>s+NO).join('\n'));on();
const words=s=>{const m=/^\/(.+)\/([a-z]*)$/s.exec(s);if(m)try{return new RegExp(m[1],m[2].replace(/[gy]/g,''))}catch(_){}return {test:x=>x.includes(s)}},
pair=s=>{const m=/^\s*("(?:[^"\\]|\\.)*"|[^=:]+?)\s*[=:]\s*(.*)$/s.exec(s)||[,s,''],bare=x=>x.replace(/^"(.*)"$/s,'$1');return [bare(m[1]),bare(m[2])]},
css=(a,part)=>{const [k,v]=pair(a),f=/^\/.*\/[a-z]*$/s.test(v)?words(v):{test:x=>x===v};return e=>f.test(getComputedStyle(e,part).getPropertyValue(k))},
keep=f=>l=>l.filter(f),
STEP={'css-selector':a=>(l,first)=>{if(first)return [...document.querySelectorAll(a)];const out=[];for(const e of l){if(!/^\s*[ >+~]/.test(a)){if(e.matches(a))out.push(e);continue}
  const p=e.parentElement;if(p)out.push(...p.querySelectorAll(`:scope>:nth-child(${[...p.children].indexOf(e)+1})${a}`))}return out},
'has-text':a=>{const f=words(a);return keep(e=>f.test(e.textContent))},'matches-css':a=>keep(css(a)),'matches-css-before':a=>keep(css(a,'::before')),'matches-css-after':a=>keep(css(a,'::after')),
'matches-attr':a=>{const [k,v]=pair(a),n=words(k),f=words(v),whole=n instanceof RegExp?n:{test:x=>x===k};return keep(e=>e.getAttributeNames().some(x=>whole.test(x)&&f.test(e.getAttribute(x))))},
'matches-path':a=>{const f=words(a);return l=>f.test(location.pathname+location.search)?l:[]},'min-text-length':a=>keep(e=>e.textContent.length>=+a),
upward:a=>l=>l.map(e=>{if(isNaN(a))return e.parentElement&&e.parentElement.closest(a);for(let n=+a;n-->0&&e;)e=e.parentElement;return e}).filter(Boolean),
xpath:a=>(l,first)=>{const out=[];for(const e of first?[document]:l){const r=document.evaluate(a,e,null,7,null);for(let i=0;i<r.snapshotLength;i++)if(r.snapshotItem(i).nodeType===1)out.push(r.snapshotItem(i))}return out}},
ACT={remove:e=>e.remove(),style:(e,a)=>{for(const d of a.split(';')){const [k,v]=d.split(/:(.*)/s);if(v)e.style.setProperty(k.trim(),v.replace(/!\s*important/i,'').trim(),'important')}},'remove-attr':(e,a)=>e.removeAttribute(a),'remove-class':(e,a)=>e.classList.remove(a)},
rules=[];
for(const {selector:s,action:a} of P){
  if(s.length===1&&s[0].type==='css-selector'&&(!a||a.type==='style')){add(s[0].arg+(a?`{${a.arg}}`:NO));continue}
  try{rules.push([s.map(o=>STEP[o.type](o.arg)),a?e=>ACT[a.type](e,a.arg):e=>e.style.setProperty('display','none','important')])}catch(_){}
}
const run=()=>{for(const [steps,act] of rules)try{let l=[];steps.forEach((f,i)=>{if(i===0||l.length)l=f(l,i===0)});new Set(l).forEach(act)}catch(_){}};
// The names seen in the page, each asked about once, and the frames and pictures that may be ads.
const seen=[new Set,new Set],texts=new Set,ask=[[],[]],put=[],places=new Set;let wait=0,cost=0;
const note=(k,n)=>{if(n&&n.length<200&&!seen[k].has(n)){seen[k].add(n);ask[k].push(n)}},
place=(e,k)=>{const raw=e.getAttribute('src');if(raw&&/^https?:/.test(e.src)&&!places.has(k+raw)){places.add(k+raw);put.push([k,raw,e.src])}},
look=e=>{if(G){const c=e.getAttribute('class');if(c&&!texts.has(c)){texts.add(c);for(const n of c.split(/\s+/))note(0,n)}note(1,e.getAttribute('id'))}if(e.localName==='iframe')place(e,'iframe')},
flush=()=>{wait=0;on();if(rules.length){const t=performance.now();run();cost=performance.now()-t}
  if(ask[0].length||ask[1].length||put.length)say('hasty:nomi '+JSON.stringify([ask[0].splice(0,4000),ask[1].splice(0,4000),put.splice(0,500)]))},
// Rules that take long to run wait longer: never more than a tenth of the time.
soon=ms=>{wait||=setTimeout(flush,Math.max(ms,cost*10))};
new MutationObserver(l=>{for(const m of l){if(m.type==='attributes'){look(m.target);continue}for(const e of m.addedNodes)if(e.nodeType===1){look(e);if(e.firstElementChild)e.querySelectorAll('[class],[id],iframe').forEach(look)}}if(ask[0].length||ask[1].length||put.length||rules.length)soon(document.readyState==='loading'?20:100)}).observe(document,{childList:true,subtree:true,attributes:true,attributeFilter:['class','id','src']});
addEventListener('error',e=>{if(e.target.localName==='img'){place(e.target,'img');if(put.length)soon(20)}},true);
document.addEventListener('DOMContentLoaded',()=>{on();run()});
chrome.webview.addEventListener('message',e=>{const d=e.data;if(!d||!d.hasty)return;e.stopImmediatePropagation();for(const s of d.hasty)add(s+NO);for(const [k,raw] of d.places)add(`${k}[src="${CSS.escape(raw)}"]${NO}`)});
