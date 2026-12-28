// What the rules may do to a page before its own scripts run. Written for Hasty; only the names and
// the meaning of the words after them are uBlock Origin's, because the lists use those.
// `S` holds what the page's rules asked for: [name, words]. A `//@` line says the names src/shield.rs
// accepts; "trusted" ones are only for uBlock Origin's own lists. None of them runs code from a list.
const W=window,D=document,own=Object.getOwnPropertyDescriptor,define=Object.defineProperty,T={},
obj=v=>v!==null&&(typeof v==='object'||typeof v==='function'),nothing=()=>{},
// "/.../" is an expression, anything else words to find; empty is always there.
find=(s='',whole)=>{const m=/^\/(.+)\/([dgimsuvy]*)$/s.exec(s);if(m)try{return new RegExp(m[1],m[2].replace(/[gy]/g,''))}catch(_){}return {test:x=>whole?x===s:String(x).includes(s)}},
unless=(s='',whole)=>{const no=s[0]==='!',f=find(no?s.slice(1):s,whole);return x=>f.test(x)!==no},
wrap=(o,k,apply)=>{const f=o&&o[k];if(typeof f==='function')o[k]=new Proxy(f,{apply})},
// Calls `then` with whatever becomes the property `k` of `o`.
watch=(o,k,then)=>{const d=own(o,k);if(d?!d.configurable:k in o)return;let v=d&&d.value;const get=d&&d.get||(()=>v),set=d&&d.set||(x=>{v=x});
  try{define(o,k,{configurable:true,enumerable:d?d.enumerable:true,get(){return get.call(this)},set(x){set.call(this,x);if(obj(x))then(x)}})}catch(_){}},
// Goes down "a.b.c", now or when each part comes to be, and calls `then(owner, 'c')`.
reach=(o,chain,then)=>{const i=chain.indexOf('.');if(i<0)return then(o,chain);const k=chain.slice(0,i),next=v=>reach(v,chain.slice(i+1),then);let v;try{v=o[k]}catch(_){}if(obj(v))next(v);watch(o,k,next)},
STOP='hasty'+Math.random().toString(36).slice(2),stop=()=>{throw new ReferenceError(STOP)},
quiet=()=>addEventListener('error',e=>{if(String(e.message).includes(STOP)){e.preventDefault();e.stopImmediatePropagation()}},true),
// The values a list may write, by name.
constant=(s,free)=>{const fixed={undefined:void 0,false:false,true:true,null:null,"''":'',emptyStr:'','':'',yes:'yes',no:'no'};if(Object.hasOwn(fixed,s))return fixed[s];
  if(s==='noopFunc')return function(){};if(s==='trueFunc')return function(){return true};if(s==='falseFunc')return function(){return false};if(s==='throwFunc')return function(){throw ''};
  if(s==='noopCallbackFunc')return function(){return function(){}};if(s==='noopPromiseResolve')return ()=>Promise.resolve(new Response);if(s==='noopPromiseReject')return ()=>Promise.reject();
  if(s==='{}'||s==='emptyObj')return {};if(s==='[]'||s==='emptyArr')return [];if(s!==''&&!isNaN(s)&&(free||Math.abs(+s)<=0x7fff))return +s;
  if(free){if(s.startsWith('json:'))return JSON.parse(s.slice(5));if(s.startsWith('{'))return JSON.parse(s).value;return s}throw 0},
// At once, when the page is built, and at each change after that.
ready=f=>{if(D.readyState!=='loading')f();else D.addEventListener('DOMContentLoaded',f,{once:true})},
always=(f,attributes)=>{f();ready(f);let wait=0;new MutationObserver(()=>{wait||=setTimeout(()=>{wait=0;f()},60)}).observe(D,{childList:true,subtree:true,attributes})},
all=(s,f)=>{try{D.querySelectorAll(s).forEach(f)}catch(_){}},
// "a.[].b": deletes what is at the end of the path, or with `act` false only says whether it is there.
cut=(o,path,act)=>{if(!obj(o))return false;const i=path.indexOf('.'),k=i<0?path:path.slice(0,i),rest=i<0?'':path.slice(i+1);let hit=false;
  if(k==='[-]'||k==='{-}'){for(const n of Object.keys(o).reverse())if(rest?cut(o[n],rest,false):true){hit=true;if(act)Array.isArray(o)?o.splice(n,1):delete o[n]}return hit}
  if(k==='[]'||k==='{}'||k==='*'){for(const n of Object.keys(o))if(rest?cut(o[n],rest,act):true){hit=true;if(!rest&&act)delete o[n]}return hit}
  if(!Object.hasOwn(o,k))return false;if(rest)return cut(o[k],rest,act);if(act)delete o[k];return true},
pruner=(paths='',needs='')=>{const p=paths.split(/ +/).filter(Boolean),n=needs.split(/ +/).filter(Boolean);return o=>{let hit=false;if(obj(o)&&p.length&&n.every(x=>cut(o,x,false)))for(const x of p)hit=cut(o,x,true)||hit;return hit}},
// "words method:POST": what a request must be. Without words it is none, "*" is any.
request=s=>{const t=(s||'').trim();if(!t)return ()=>false;const w=t.split(/\s+/).map(x=>{const m=/^(url|method|mode|credentials|cache|referrer|body|headers|redirect|destination):(.+)$/.exec(x);return m?[m[1],unless(m[2])]:['url',x==='*'?()=>true:unless(x)]});return r=>w.every(([k,f])=>f(String(r[k]??'')))},
asked=a=>{const r=a[0]instanceof Request?a[0]:null,o=a[1]||{},of=k=>o[k]??(r?r[k]:void 0);return {url:r?r.url:String(a[0]),method:of('method')||'GET',mode:of('mode'),credentials:of('credentials'),cache:of('cache'),referrer:of('referrer'),redirect:of('redirect'),body:typeof o.body==='string'?o.body:''}},
filler=s=>s==='true'?Math.random().toString(36).slice(2):s==='emptyObj'||s==='{}'?'{}':s==='emptyArr'||s==='[]'?'[]':/^length:\d+/.test(s||'')?' '.repeat(Math.min(+/\d+/.exec(s)[0],5e5)):'',
// Lets `edit` rewrite the text a site answers to `fetch` and to XMLHttpRequest.
onFetch=(is,edit)=>wrap(W,'fetch',(f,me,a)=>{const p=Reflect.apply(f,me,a);let q;try{q=is(asked(a))}catch(_){}return q?p.then(r=>r.clone().text().then(t=>{const n=edit(t);if(n===t)return r;const m=new Response(n,{status:r.status,statusText:r.statusText,headers:r.headers});for(const k of ['url','type','redirected'])define(m,k,{value:r[k]});return m}).catch(()=>r)):p}),
X=XMLHttpRequest.prototype,calls=new WeakMap,
onXhr=(is,edit)=>{wrap(X,'open',(f,me,a)=>{calls.set(me,{method:String(a[0]),url:String(a[1])});return Reflect.apply(f,me,a)});const done=new WeakMap;
  for(const k of ['response','responseText']){const d=own(X,k);if(d&&d.get)define(X,k,{...d,get(){const v=d.get.call(this),c=calls.get(this);if(!c||this.readyState!==4||!is(c))return v;const was=done.get(this);if(was&&was[0]===v)return was[1];let n=v;try{if(typeof v==='string')n=edit(v);else if(this.responseType==='json'&&obj(v))n=JSON.parse(edit(JSON.stringify(v)))}catch(_){}done.set(this,[v,n]);return n}})}},
inJson=prune=>t=>{let o;try{o=JSON.parse(t)}catch(_){return t}return prune(o)?JSON.stringify(o):t},
swap=(what,by='')=>{const m=/^\/(.+)\/([dgimsuvy]*)$/s.exec(what),r=m?new RegExp(m[1],m[2]):null;return t=>what==='*'?by:r?t.replace(r,by):t.split(what).join(by)},
// "propsToMatch, words" among the last words of a rule.
props=a=>{const i=a.indexOf('propsToMatch');return i<0?()=>true:request(a[i+1])},
timer=(name,what,wait)=>{if(!what&&!wait)return;const is=unless(what),no=(wait||'')[0]==='!',[from,to]=(no?wait.slice(1):wait||'').split('-').map(Number);
  wrap(W,name,(f,me,a)=>{const t=+a[1]||0,when=!wait||(to?t>=from&&t<=to:t===from)!==no;if(when&&is(String(a[0])))a[0]=nothing;return Reflect.apply(f,me,a)})},
faster=(name,what,wait='1000',by='0.05')=>{const is=unless(what),k=Math.min(Math.max(+by||.05,.001),50);wrap(W,name,(f,me,a)=>{if((wait==='*'||+a[1]===(+wait||1000))&&is(String(a[0])))a[1]*=k;return Reflect.apply(f,me,a)})},
store=(where,k,v)=>{if(v==='$remove$'){const f=find(k,true);for(const n of Object.keys(where))if(f.test(n))where.removeItem(n);return}
  if(/^(|undefined|false|true|null|''|""|\{\}|\[\]|yes|no|on|off|accept|accepted|reject|rejected|allow|allowed|deny|denied|disallow|enable|enabled|disable|disabled|done|closed|ok|hide|hidden|essential|necessary|\$now\$|\$currentDate\$|\$currentISODate\$|-?\d{1,5})$/i.test(v))where.setItem(k,v==="''"?'':v==='$now$'?Date.now():v==='$currentDate$'?Date():v==='$currentISODate$'?new Date().toISOString():v)};
//@ any set-constant set
T['set-constant']=(chain,value,free)=>{const v=constant(value,free);reach(W,chain,(o,k)=>{const d=own(o,k);let now;try{now=o[k]}catch(_){}const other=x=>x!=null&&v!=null&&typeof x!==typeof v;if(other(now))return;
  if(d&&!d.configurable){if(d.writable)o[k]=v;return}let held=v;define(o,k,{configurable:true,enumerable:d?d.enumerable:true,get:()=>held,set:x=>{if(other(x))held=x}})})};
//@ trusted trusted-set-constant trusted-set
T['trusted-set-constant']=(chain,value)=>T['set-constant'](chain,value,true);
//@ any abort-on-property-read aopr
T['abort-on-property-read']=chain=>{quiet();reach(W,chain,(o,k)=>{const d=own(o,k);if(!d||d.configurable)define(o,k,{configurable:false,get:stop,set:nothing})})};
//@ any abort-on-property-write aopw
T['abort-on-property-write']=chain=>{quiet();reach(W,chain,(o,k)=>{const v=o[k];delete o[k];define(o,k,{get:()=>v,set:stop})})};
//@ any abort-current-script acs abort-current-inline-script acis
T['abort-current-script']=(chain,what='',src='')=>{quiet();const is=unless(what),from=find(src);reach(W,chain,(o,k)=>{const d=own(o,k);if(d&&!d.configurable)return;let v=o[k];const get=d&&d.get,set=d&&d.set,
  look=()=>{const e=D.currentScript;if(!(e instanceof HTMLScriptElement)||src&&!from.test(e.src))return;let t=e.textContent;if(!t.trim()&&/^data:/.test(e.src)){const [h,b]=e.src.split(/,(.*)/s);try{t=/base64/.test(h)?atob(b):decodeURIComponent(b)}catch(_){}}if(is(t))stop()};
  define(o,k,{configurable:true,enumerable:d?d.enumerable:true,get(){look();return get?get.call(this):v},set(x){look();if(set)set.call(this,x);else v=x}})})};
//@ any abort-on-stack-trace aost
T['abort-on-stack-trace']=(chain,what='')=>{quiet();const here=location.href.split(/[?#]/)[0],is=what==='inlineScript'?s=>s.includes(here):unless(what);reach(W,chain,(o,k)=>{const d=own(o,k);if(d&&!d.configurable)return;let v=o[k];const look=()=>{if(is(new Error().stack.split('\n').slice(2).join('\n')))stop()};define(o,k,{configurable:true,get(){look();return d&&d.get?d.get.call(this):v},set(x){look();if(d&&d.set)d.set.call(this,x);else v=x}})})};
//@ any remove-node-text rmnt
T['remove-node-text']=(name,what,...a)=>{const n=find(name.toLowerCase(),true),t=find(what),clean=e=>{if(n.test(e.nodeName.toLowerCase())&&t.test(e.textContent))e.textContent=''};
  const o=new MutationObserver(l=>{for(const m of l)for(const e of m.addedNodes)clean(e)});o.observe(D,{childList:true,subtree:true});if(D.documentElement){const w=D.createTreeWalker(D.documentElement);while(w.nextNode())clean(w.currentNode)}if(!a.includes('stay'))addEventListener('load',()=>setTimeout(()=>o.disconnect(),500))};
//@ any no-window-open-if nowoif window.open-defuser prevent-window-open
T['no-window-open-if']=(what='',wait='')=>{let is=unless(what);if(what==='0'||what==='1'){const f=find(wait);is=x=>f.test(x)===(what==='1');wait=''}
  wrap(W,'open',(f,me,a)=>{if(!is(a.join(' ')))return Reflect.apply(f,me,a);if(!wait)return null;let shut=false;return new Proxy({},{get:(_,k)=>k==='closed'?shut:k==='close'?()=>{shut=true}:k==='location'?{href:'about:blank'}:nothing,set:()=>true})})};
//@ any no-setTimeout-if nostif setTimeout-defuser prevent-setTimeout
T['no-setTimeout-if']=(w,t)=>timer('setTimeout',w,t);
//@ any no-setInterval-if nosiif setInterval-defuser prevent-setInterval
T['no-setInterval-if']=(w,t)=>timer('setInterval',w,t);
//@ any no-requestAnimationFrame-if norafif prevent-requestAnimationFrame
T['no-requestAnimationFrame-if']=w=>timer('requestAnimationFrame',w);
//@ any nano-setTimeout-booster nano-stb adjust-setTimeout
T['nano-setTimeout-booster']=(...a)=>faster('setTimeout',...a);
//@ any nano-setInterval-booster nano-sib adjust-setInterval
T['nano-setInterval-booster']=(...a)=>faster('setInterval',...a);
//@ any addEventListener-defuser aeld prevent-addEventListener
T['addEventListener-defuser']=(type='',what='')=>{if(!type&&!what)return;const t=type?unless(type,true):()=>true,h=unless(what);wrap(EventTarget.prototype,'addEventListener',(f,me,a)=>{let s='';try{s=typeof a[1]==='function'?String(a[1]):String(a[1]&&a[1].handleEvent||'')}catch(_){}if(t(String(a[0]))&&h(s))return;return Reflect.apply(f,me,a)})};
//@ any no-fetch-if prevent-fetch
T['no-fetch-if']=(q,body)=>{const is=request(q);wrap(W,'fetch',(f,me,a)=>{let r;try{r=asked(a)}catch(_){}if(!r||!is(r))return Reflect.apply(f,me,a);const m=new Response(filler(body),{status:200,statusText:'OK'});define(m,'url',{value:r.url});define(m,'type',{value:r.mode==='no-cors'?'opaque':'basic'});return Promise.resolve(m)})};
//@ trusted trusted-prevent-fetch
T['trusted-prevent-fetch']=(q,body)=>T['no-fetch-if'](q,body);
//@ any no-xhr-if prevent-xhr
T['no-xhr-if']=(q,body)=>{const is=request(q),mine=new WeakMap;wrap(X,'open',(f,me,a)=>{const r={method:String(a[0]),url:String(a[1])};if(is(r))mine.set(me,r);else mine.delete(me);return Reflect.apply(f,me,a)});
  wrap(X,'send',(f,me,a)=>{const r=mine.get(me);if(!r)return Reflect.apply(f,me,a);const t=filler(body);let v=t;if(me.responseType==='json')try{v=JSON.parse(t)}catch(_){v=null}else if(me.responseType==='arraybuffer')v=new ArrayBuffer(0);else if(me.responseType==='blob')v=new Blob([t]);else if(me.responseType==='document')v=null;
  const g={readyState:4,status:200,statusText:'OK',response:v,responseURL:r.url};if(!me.responseType||me.responseType==='text')g.responseText=t;for(const k in g)define(me,k,{configurable:true,value:g[k]});setTimeout(()=>{for(const e of ['readystatechange','load','loadend'])me.dispatchEvent(e==='readystatechange'?new Event(e):new ProgressEvent(e))},1)})};
//@ trusted trusted-prevent-xhr
T['trusted-prevent-xhr']=(q,body)=>T['no-xhr-if'](q,body);
//@ any noeval-if prevent-eval-if
T['noeval-if']=what=>{const is=unless(what);wrap(W,'eval',(f,me,a)=>is(String(a[0]))?void 0:Reflect.apply(f,me,a))};
//@ any noeval silent-noeval
T['noeval']=()=>{W.eval=nothing};
//@ any json-prune
T['json-prune']=(paths,needs)=>{const p=pruner(paths,needs);wrap(JSON,'parse',(f,me,a)=>{const o=Reflect.apply(f,me,a);try{p(o)}catch(_){}return o});wrap(Response.prototype,'json',(f,me,a)=>Reflect.apply(f,me,a).then(o=>{try{p(o)}catch(_){}return o}))};
//@ any json-prune-fetch-response
T['json-prune-fetch-response']=(paths,needs,...a)=>onFetch(props(a),inJson(pruner(paths,needs)));
//@ any json-prune-xhr-response
T['json-prune-xhr-response']=(paths,needs,...a)=>onXhr(props(a),inJson(pruner(paths,needs)));
//@ any xml-prune
T['xml-prune']=(what,needs,q)=>{const is=q?request(q):()=>true,edit=t=>{if(!/^\s*</.test(t))return t;const x=new DOMParser().parseFromString(t,'text/xml');if(x.querySelector('parsererror')||needs&&!x.querySelector(needs))return t;const l=x.querySelectorAll(what);if(!l.length)return t;l.forEach(e=>e.remove());return new XMLSerializer().serializeToString(x)};onFetch(is,edit);onXhr(is,edit)};
//@ trusted trusted-replace-fetch-response trusted-rpfr
T['trusted-replace-fetch-response']=(what,by,q)=>onFetch(q?request(q):()=>true,swap(what,by));
//@ trusted trusted-replace-xhr-response
T['trusted-replace-xhr-response']=(what,by,q)=>onXhr(q?request(q):()=>true,swap(what,by));
//@ any remove-attr ra
T['remove-attr']=(names,sel,how='')=>{const n=names.split(/\s*\|\s*/),s=sel||n.map(x=>`[${x}]`).join(),f=()=>all(s,e=>n.forEach(x=>e.removeAttribute(x)));/stay/.test(how)||!how?always(f,true):(f(),ready(f),addEventListener('load',f))};
//@ any remove-class rc
T['remove-class']=(names,sel,how='')=>{const n=names.split(/\s*\|\s*/),s=sel||n.map(x=>'.'+CSS.escape(x)).join(),f=()=>all(s,e=>{if(n.some(x=>e.classList.contains(x)))e.classList.remove(...n)});/stay/.test(how)||!how?always(f,true):(f(),ready(f),addEventListener('load',f))};
//@ any set-attr
T['set-attr']=(sel,name,v='')=>{if(/^on/i.test(name))return;const from=/^\[(.+)\]$/.exec(v);if(!from&&!/^(|true|false|\d{1,5})$/.test(v))return;always(()=>all(sel,e=>{const x=from?e.getAttribute(from[1]):v;if(x!==null&&!/^\s*javascript:/i.test(x)&&e.getAttribute(name)!==x)e.setAttribute(name,x)}))};
//@ any set-local-storage-item
T['set-local-storage-item']=(k,v)=>store(localStorage,k,v);
//@ any set-session-storage-item
T['set-session-storage-item']=(k,v)=>store(sessionStorage,k,v);
//@ any set-cookie
T['set-cookie']=(k,v,path='/')=>{if(/^(true|false|yes|y|no|n|ok|on|off|accept|accepted|reject|rejected|allow|allowed|deny|denied|dismiss|dismissed|enable|enabled|disable|disabled|necessary|required|essential|hide|hidden|done|closed|\d{1,5})$/i.test(v)&&!D.cookie.split(/;\s*/).includes(`${k}=${v}`))D.cookie=`${encodeURIComponent(k)}=${v}; path=${path==='none'?'':'/'}`};
//@ any remove-cookie cookie-remover
T['remove-cookie']=what=>{const f=find(what),go=()=>{for(const c of D.cookie.split(';')){const n=c.split('=')[0].trim();if(!n||!f.test(n))continue;const h=location.hostname.split('.');for(const d of ['',...h.map((_,i)=>'; domain=.'+h.slice(i).join('.'))])for(const p of ['','; path=/'])D.cookie=`${n}=; expires=Thu, 01 Jan 1970 00:00:00 GMT${p}${d}`}};go();addEventListener('beforeunload',go)};
//@ any href-sanitizer
T['href-sanitizer']=(sel,from='text')=>always(()=>all(sel,e=>{if(e.localName!=='a')return;let u=e.href;try{if(from==='text')u=e.textContent.trim();else if(from[0]==='[')u=e.getAttribute(from.slice(1,-1));else if(from[0]==='?')for(const p of from.slice(1).split('?'))u=new URL(u).searchParams.get(p.split(' ')[0]);else return;u=new URL(u);if(/^https?:$/.test(u.protocol)&&u.href!==e.href)e.href=u.href}catch(_){}}));
//@ any nowebrtc
T['nowebrtc']=()=>{const C=W.RTCPeerConnection;if(!C)return;const f=function(){};f.prototype={close:nothing,createDataChannel:nothing,createOffer:nothing,setRemoteDescription:nothing,addEventListener:nothing};W.RTCPeerConnection=f;if(W.webkitRTCPeerConnection)W.webkitRTCPeerConnection=f};
//@ any refresh-defuser prevent-refresh
T['refresh-defuser']=wait=>ready(()=>{const m=D.querySelector('meta[http-equiv="refresh" i][content]');if(m)setTimeout(()=>stop_(),(wait===void 0||wait===''?parseFloat(m.content)||0:+wait||0)*1000-50);function stop_(){W.stop()}});
//@ any disable-newtab-links
T['disable-newtab-links']=()=>D.addEventListener('click',e=>{const a=e.target.closest&&e.target.closest('a[target="_blank"]');if(a)e.preventDefault()},true);
//@ any spoof-css
T['spoof-css']=(sel,...a)=>{const p=new Map;for(let i=0;i<a.length;i+=2)p.set(a[i].replace(/-./g,x=>x[1].toUpperCase()),a[i+1]);const camel=k=>typeof k==='string'?k.replace(/-./g,x=>x[1].toUpperCase()):k;wrap(W,'getComputedStyle',(f,me,b)=>{const s=Reflect.apply(f,me,b);let is;try{is=b[0].matches(sel)}catch(_){}return is?new Proxy(s,{get(t,k){if(k==='getPropertyValue')return n=>p.get(camel(n))??t.getPropertyValue(n);const v=p.get(camel(k))??t[k];return typeof v==='function'?v.bind(t):v}}):s})};
//@ any popads-dummy
T['popads-dummy']=()=>{for(const k of ['PopAds','popns']){delete W[k];define(W,k,{value:{}})}};
//@ any nofab fuckadblock.js-3.2.0
T['nofab']=()=>{const F=function(){};for(const k of ['check','clearEvent','emitEvent','on','onDetected','onNotDetected','setOption','options'])F.prototype[k]=function(a,b){const f=k==='onNotDetected'?a:k==='on'&&!a?b:null;if(typeof f==='function')f();return this};const i=new F;for(const [k,v] of [['FuckAdBlock',F],['BlockAdBlock',F],['SniffAdBlock',F],['fuckAdBlock',i],['blockAdBlock',i],['sniffAdBlock',i]])try{define(W,k,{get:()=>v,set:nothing})}catch(_){}};
//@ any nobab
T['nobab']=()=>{const is=/\.bab_elementid|blockadblock|babasbm|getItem\('babn'\)/;wrap(W,'setTimeout',(f,me,a)=>typeof a[0]==='string'&&is.test(a[0])?0:Reflect.apply(f,me,a));wrap(W,'eval',(f,me,a)=>is.test(String(a[0]))?void 0:Reflect.apply(f,me,a))};
for(const [name,words] of S)try{T[name](...words)}catch(_){}
