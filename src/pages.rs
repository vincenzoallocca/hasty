//! The browser's own pages (hasty://…), written here and drawn by the engine.

use crate::{
    rules::Cmd,
    store::{escape, Page, Settings, SEARCH},
    vault::Vault,
};
use std::hash::{BuildHasher, Hasher};

/// The page of the first start.
pub const WELCOME: &str = "hasty://benvenuto/";
/// The page that brings passwords from other browsers.
pub const IMPORT: &str = "hasty://importa/";
/// The name of what the web engine saved before Hasty kept passwords.
pub const OLD: &str = "Hasty, versione precedente";

/// Another browser found here, and how many of its bookmarks are not in ours yet.
pub type Offer = (&'static str, usize);

pub struct Usage {
    pub shell: u64,
    pub engine: Vec<(&'static str, usize, u64)>,
    pub tabs: Vec<(u32, String, &'static str)>,
    pub free: u64,
    pub total: u64,
}

const CSS: &str = "
@media(prefers-contrast:more){:root{--soft:var(--ink);--line:var(--ink);--rim:var(--ink)}}
:root.private{color-scheme:dark;--board:#2a0703;--panel:#430c06;--pill:#4f1109;--hover:#641609;--press:#7a2a20;--line:#5e2019;--rim:#7d3f37;--ink:#f7f0ee;--soft:#dcb6af;--accent:#ff9a85;--on:#2a0703;--warn:#ffc857}
@media(forced-colors:active){:root:root{--board:Canvas;--panel:Canvas;--pill:Canvas;--hover:Canvas;--press:GrayText;--line:CanvasText;--rim:CanvasText;--ink:CanvasText;--soft:CanvasText;--accent:Highlight;--on:HighlightText;--warn:CanvasText}}
*{box-sizing:border-box}[hidden],ul:empty{display:none!important}::selection{background:var(--accent);color:var(--on)}
html{scrollbar-color:var(--soft) var(--board)}
body{margin:0;background:var(--board);color:var(--ink);font:14px/1.5 'Segoe UI Variable Text','Segoe UI',sans-serif;display:grid;grid-template-columns:184px minmax(0,720px);justify-content:center;gap:20px;padding:28px 24px 96px;}
nav,main>section,dialog,#done{border:1px solid #0000;border-radius:18px;background:linear-gradient(var(--panel),var(--panel)) padding-box,linear-gradient(var(--rim),var(--line) 64px) border-box}
nav{position:sticky;top:28px;align-self:start;display:grid;gap:2px;padding:5px}
nav a{position:relative;padding:8px 14px;border-radius:12px;color:var(--soft);text-decoration:none}nav a:hover{background:var(--pill);color:var(--ink)}
nav a[aria-current]{background:color-mix(in srgb,var(--accent) 17%,var(--panel));color:var(--ink);font-weight:600}
nav a[aria-current]::after{content:'';position:absolute;left:4px;top:calc(50% - 8px);width:3px;height:16px;border-radius:2px;background:var(--accent)}
h1,h2,.total b{font-family:'Segoe UI Variable Display','Segoe UI',sans-serif;font-weight:600}
h1{font-size:28px;line-height:36px;letter-spacing:-.02em;margin:0 0 14px;padding:0 21px}
main>section{padding:18px 20px;margin:0 0 8px}main>section>:last-child:not(dialog){margin-bottom:0}
h1+section:not(:has(>:not(p))){border:0;background:none;padding:0 21px;margin:0 0 20px}h1+section:empty{margin:0}
h2{font-size:16px;line-height:22px;margin:0 0 6px;text-wrap:balance}h3{font-size:12px;font-weight:600;color:var(--soft);margin:20px 0 4px}p{margin:0 0 10px;max-width:68ch}.soft{color:var(--soft);font-size:13px}
a{color:inherit;text-underline-offset:3px;text-decoration-color:var(--accent)}a:hover{text-decoration-thickness:2px}
:focus-visible{outline:2px solid var(--accent);outline-offset:2px}li :focus-visible{outline-offset:-2px}
.row{display:grid;grid-template-columns:minmax(0,1fr) auto;gap:2px 28px;align-items:center;padding:14px 0;border-top:1px solid var(--line)}
.row:first-child,h2+.row{border:0;padding-top:0}h2+.row{padding-top:6px}p+.row{margin-top:16px}.row:last-child{padding-bottom:0}.row p{margin:0}.row:has(>p)>:nth-child(2){grid-area:1/2/3}
label{display:block}.row b{font-weight:400}.row select,.row>input:not([type=checkbox]){width:200px}
button,select,input:not([type=checkbox]),.button{font:inherit;color:inherit;background:var(--pill);border:1px solid var(--line);border-radius:10px;padding:6px 14px;min-height:36px}select{appearance:none;padding-right:32px;background:linear-gradient(45deg,#0000 42%,var(--soft) 46% 56%,#0000 60%) right 17px top 55%/6px 6px no-repeat,linear-gradient(-45deg,#0000 42%,var(--soft) 46% 56%,#0000 60%) right 12px top 55%/6px 6px no-repeat,var(--pill)}
button:hover,select:hover,.button:hover{background-color:var(--hover)}button:active,.button:active{background:var(--press)}::placeholder{color:var(--soft);opacity:1}
.button{display:inline-block;text-decoration:none}.main{background:var(--accent);color:var(--on);border-color:#0000;font-weight:600}.main:hover,.main:active{background:color-mix(in srgb,var(--accent) 86%,var(--ink))}
button:disabled{color:var(--soft);background:none;border-color:#0000}[data-was]{color:var(--warn);border-color:currentColor}
input[type=search]{width:100%;min-height:40px;border-radius:20px;padding:6px 16px 6px 42px;background:radial-gradient(circle,#0000 4px,var(--soft) 4.6px 5.4px,#0000 6px) 15px calc(50% - 1px)/14px 14px no-repeat,linear-gradient(45deg,#0000 43%,var(--soft) 46% 54%,#0000 57%) 25px calc(50% + 5.5px)/6px 6px no-repeat,var(--pill)}
input[type=checkbox]{appearance:none;width:42px;height:24px;margin:0;border:1px solid var(--soft);border-radius:12px;background:var(--pill)}
input[type=checkbox]::before{content:'';display:block;width:14px;height:14px;margin:4px;border-radius:7px;background:var(--soft)}
input[type=checkbox]:hover{background:var(--hover)}input[type=checkbox]:checked{background:var(--accent);border-color:var(--accent)}input[type=checkbox]:checked::before{background:var(--on);transform:translateX(18px)}
ul{list-style:none;margin:0;padding:0}li{display:flex;gap:14px;align-items:center;padding:5px 0;border-top:1px solid var(--line);content-visibility:auto;contain-intrinsic-height:auto 41px}li:first-child,.day+li{border:0}
li a,li b{flex:1;min-width:0;font-weight:400;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;text-decoration:none}li a:hover{text-decoration:underline}
li span{max-width:38%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;color:var(--soft);font-size:12px;font-variant-numeric:tabular-nums}
li button{min-height:30px;padding:3px 12px;background:none;border-color:#0000;color:var(--soft)}li:hover button,li button:focus-visible{background:var(--pill);color:var(--ink)}li button:hover{background:var(--hover)}
.day{border:0;padding:18px 0 2px}.day h2{margin:0;font-size:13px;color:var(--soft)}.day h2::first-letter{text-transform:uppercase}
.total{color:var(--soft);margin:0 0 14px}.total b{display:block;font-size:44px;line-height:52px;letter-spacing:-.03em;color:var(--ink)}.total i{font-size:0}
table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}td,th{padding:9px 0 9px 20px;border-top:1px solid var(--line);text-align:right;font-weight:400;white-space:nowrap}
td:first-child,th:first-child{text-align:left;padding-left:0;width:100%;white-space:normal}th{color:var(--soft);font-size:12px;border:0;padding-top:0}tfoot td{font-weight:600}
td[style]::after{content:'';display:block;height:4px;margin-top:6px;border-radius:2px;background:linear-gradient(var(--accent),var(--accent)) 0/var(--p) no-repeat var(--hover)}
dl{display:grid;grid-template-columns:minmax(150px,auto) minmax(0,1fr);margin:0}dt,dd{margin:0;padding:7px 0;border-top:1px solid var(--line)}dt{padding-right:20px}
kbd{font:12px/18px 'Segoe UI Variable Text','Segoe UI',sans-serif;display:inline-block;background:var(--pill);border:1px solid var(--line);border-bottom-width:2px;border-radius:6px;padding:0 7px;overflow-wrap:anywhere}
.boxed{background:var(--board);border-radius:12px;padding:16px;margin:14px 0}.boxed>:last-child{margin-bottom:0}
dialog{width:min(460px,calc(100vw - 32px));color:var(--ink);padding:22px}dialog::backdrop{background:#0009}dialog h2{font-size:18px;margin:0 0 14px}dialog label{margin:0 0 12px;color:var(--soft);font-size:13px}dialog input[id]{display:block;width:100%;margin-top:4px;font-size:14px;color:var(--ink)}dialog .acts{margin:16px 0 0}
#pw-wrong{color:var(--warn)}#pw-wrong:empty{display:none}#pw-out{margin-left:auto}
.acts{display:flex;flex-wrap:wrap;gap:8px;margin:14px 0;align-items:center}.found{float:right;margin:14px 0 0 16px;line-height:36px}.found:empty{margin:0}.found+p{margin-top:12px}p+input[type=search]{margin-top:6px}
#done{position:fixed;inset:auto 16px 16px;width:fit-content;max-width:min(560px,calc(100vw - 32px));margin:auto;display:flex;gap:14px;align-items:center;font-weight:600;--line:var(--soft);--rim:var(--soft)}#done:empty{border:0}
#done:not(:empty){padding:8px 18px;min-height:46px;outline:4px solid var(--board)}#done button{min-height:30px;padding:3px 12px;margin-right:-10px;background:var(--accent);color:var(--on);border-color:#0000}
@media(max-width:720px){body{grid-template-columns:minmax(0,1fr);gap:16px;padding:12px 12px 96px}nav{position:static;grid-template-columns:repeat(auto-fit,minmax(104px,1fr))}nav a{text-align:center;padding:7px 4px 9px}nav a[aria-current]::after{left:calc(50% - 8px);top:auto;bottom:3px;width:16px;height:3px}h1{padding:0 17px}main>section{padding:16px}h1+section:not(:has(>:not(p))){padding:0 17px}}
@media(max-width:560px){.row:has(>p)>:nth-child(2):not([type=checkbox]){grid-area:auto/1/auto/3;width:100%;margin:8px 0 4px}.row:has(>div,>b){grid-template-columns:1fr;gap:8px}dl{grid-template-columns:1fr}dt{padding-bottom:0}dd{border:0;padding-top:3px}}
@media(prefers-reduced-motion:no-preference){a,button,.button,select,input,input::before{transition:color .12s,background-color .12s,border-color .12s,transform .16s}dialog[open],#done:not(:empty){animation:rise .16s ease-out}dialog::backdrop{animation:show .16s}@keyframes rise{from{opacity:0;transform:translateY(8px)}}@keyframes show{from{opacity:0}}}
@media(forced-colors:active){nav a[aria-current],.main{forced-color-adjust:none;background:Highlight;color:HighlightText}button:disabled{color:GrayText}select{appearance:auto}input[type=search]{padding-left:16px}td[style]::after{forced-color-adjust:none}input[type=checkbox]{appearance:auto;width:20px;height:20px}input[type=checkbox]::before{content:none}}";

/// The desktop's own colours, for a light and a dark Windows.
fn colours() -> String {
    let set = |dark: bool| {
        let c = crate::tone::now().colours(dark);
        [("board", c.board), ("panel", c.panel), ("pill", c.pill), ("hover", c.hover), ("press", c.press), ("line", c.line), ("rim", c.rim), ("ink", c.ink), ("soft", c.soft), ("accent", c.accent), ("on", c.on_accent), ("warn", c.warn)]
            .iter().map(|(k, v)| format!("--{k}:#{v:06x};")).collect::<String>()
    };
    format!(":root{{color-scheme:light dark;{}}}@media(prefers-color-scheme:dark){{:root{{{}}}}}", set(false), set(true))
}

/// Gives an open page the colours of now, without loading it again: something may be half written in it.
pub fn recolour() -> String {
    format!("document.getElementById('tone').textContent='{}'", colours())
}

const JS: &str = "
const say=(a,v,k)=>chrome.webview.postMessage(JSON.stringify({a,v:String(v??''),k:k??''}));
const $=s=>document.querySelector(s),rows=()=>document.querySelectorAll('li'),flat=s=>s.toLowerCase().normalize('NFD').replace(/\\p{M}/gu,'');
const q=$('input[type=search]'),found=$('#found'),done=$('#done');let timer,back;
const tell=(text,undo)=>{clearTimeout(timer);done.textContent=text;back=undo;
 if(undo){const b=document.createElement('button');b.textContent='Annulla (Ctrl+Z)';b.dataset.a='undo';done.append(b)}else if(text)timer=setTimeout(tell,6000,'')};
chrome.webview.addEventListener('message',e=>typeof e.data==='string'?tell(e.data):heard(e.data));
const card=$('dialog'),byKey=k=>[...rows()].find(li=>li.dataset.key===k);
const open=(key,site,user,pass)=>{card.dataset.key=key;$('#pw-site').value=site;$('#pw-user').value=user;$('#pw-pass').value=pass;$('#pw-pass').type=key?'password':'text';$('#pw-show').textContent=key?'Mostra':'Nascondi';$('#pw-wrong').textContent='';$('#pw-out').hidden=!key;$('dialog h2').textContent=key?'Modifica la password':'Nuova password';calm($('#pw-out'));card.showModal()};
const heard=d=>{if(d.open)open(d.open.key,d.open.site,d.open.user,d.open.pass);
 if(d.wrong)$('#pw-wrong').textContent=d.wrong;
 if(d.saved){const li=byKey(card.dataset.key);card.close();tell('Password salvata.');if(!li||!card.dataset.key)return location.reload();
  li.dataset.key=li.querySelector('button').dataset.v=d.saved.key;li.querySelector('b').textContent=d.saved.name;li.querySelector('span').textContent=d.saved.user;delete li.words;li.querySelector('button').focus()}
 if(d.gone){card.close();byKey(d.gone)?.remove();if(!rows().length)return location.reload();search();q.focus();tell('Password eliminata.')}
 if(d.guide){for(const g of document.querySelectorAll('[data-guide]'))g.hidden=g.dataset.guide!==d.guide;const g=document.querySelector('[data-guide]:not([hidden])');tell('');g?.scrollIntoView({block:'nearest'});g?.querySelector('button').focus()}
 if(d.imported){tell('');for(const g of document.querySelectorAll('[data-guide]'))g.hidden=true;$('#result').hidden=false;$('#result p').textContent=d.imported;$('#result').scrollIntoView({block:'nearest'});$('#skip').textContent='Continua'}};
if(card){card.addEventListener('close',()=>{for(const i of card.querySelectorAll('input'))i.value=''});
 card.querySelector('form').addEventListener('submit',e=>{e.preventDefault();say('pw-save',JSON.stringify({key:card.dataset.key,site:$('#pw-site').value,user:$('#pw-user').value,pass:$('#pw-pass').value}))})}
const local={'pw-new':()=>open('','','',''),'pw-close':()=>card.close(),'pw-show':b=>{const p=$('#pw-pass'),on=p.type==='password';p.type=on?'text':'password';b.textContent=on?'Nascondi':'Mostra'},skip:()=>history.length>1?history.back():say('welcome-done')};
const calm=b=>{if(b.dataset.was){b.textContent=b.dataset.was;delete b.dataset.was}};
const search=()=>{const words=flat(q.value).split(/\\s+/).filter(Boolean);let n=0,day;
 for(const li of rows()){if(li.className){day=li;day.hidden=true;continue}
  const a=li.querySelector('a,b');li.words??=flat(a.textContent+' '+(a.href??li.dataset.key??''));li.hidden=!words.every(w=>li.words.includes(w));
  if(!li.hidden){n++;if(day)day.hidden=false}}
 found.textContent=words.length?n?n===1?'1 risultato':n+' risultati':found.dataset.none:n?'':'Qui non c\u{2019}è più niente.'};
document.addEventListener('click',e=>{const b=e.target.closest('[data-a]');if(!b)return;const d=b.dataset;
 if(d.sure&&!d.was){d.was=b.textContent;b.textContent=d.sure;tell('Premi di nuovo per confermare.');setTimeout(calm,6000,b);return}
 if(d.was&&e.detail>1)return;
 calm(b);if(local[d.a])return local[d.a](b);
 say(d.a,d.a==='pw-delete'?card.dataset.key:d.v);
 if(d.a==='undo'){const undo=back;tell('');undo()}
 if(d.a==='sleep-others')setTimeout(say,1500,'refresh');
 if(d.gone){const li=b.closest('li'),list=li.parentNode,next=li.nextSibling,near=[...rows()].filter(r=>!r.hidden&&!r.className);
  const to=near[near.indexOf(li)+1]??near[near.indexOf(li)-1];li.remove();search();(to?.querySelector('button')??q).focus();
  tell(d.gone,()=>{list.insertBefore(li,next);search();li.querySelector('button').focus()})}});
document.addEventListener('change',e=>{const c=e.target,k=c.dataset.k;if(k)say('set',c.type==='checkbox'?c.checked:c.value,k)});
if(q)q.addEventListener('input',search);
document.addEventListener('keydown',e=>{if(back&&e.ctrlKey&&e.key==='z'&&!(e.target===q&&q.value)){e.preventDefault();$('#done button').click()}});
const time=new Intl.DateTimeFormat('it',{hour:'2-digit',minute:'2-digit'}),date=new Intl.DateTimeFormat('it',{weekday:'long',day:'numeric',month:'long',year:'numeric'});
const eve=new Date;eve.setDate(eve.getDate()-1);let last;
for(const s of document.querySelectorAll('[data-t]')){const t=new Date(s.dataset.t*1000),day=t.toDateString();s.textContent=time.format(t);
 if(day!==last){last=day;const li=document.createElement('li'),h=document.createElement('h2');li.className='day';
  h.textContent=day===new Date().toDateString()?'Oggi':day===eve.toDateString()?'Ieri':date.format(t);li.append(h);s.closest('li').before(li)}}";

/// The page and its content policy: only this very script runs, whatever a title contains.
fn wrap(current: &str, title: &str, body: &str) -> (String, String) {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(crate::store::now());
    let nonce = format!("{:016x}", h.finish());
    let nav: String = [("impostazioni", "Impostazioni"), ("cronologia", "Cronologia"), ("preferiti", "Preferiti"), ("password", "Password"), ("memoria", "Memoria"), ("aiuto", "Aiuto")]
        .iter()
        .map(|(k, t)| format!("<a href=\"hasty://{k}/\"{}>{t}</a>", if *k == current { " aria-current=\"page\"" } else { "" }))
        .collect();
    // A bare h2 opens a card; what a site or a page is called comes escaped and cannot.
    let (colours, body) = (colours(), body.replace("<h2>", "</section><section><h2>"));
    (
        format!("<!DOCTYPE html><html lang=\"it\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{title}</title><style id=\"tone\">{colours}</style><style>{CSS}</style><nav aria-label=\"Pagine del browser\">{nav}</nav><main><h1>{title}</h1><section>{body}</section></main><div id=\"done\" role=\"status\"></div><script nonce=\"{nonce}\">{JS}</script></html>"),
        format!("default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-{nonce}'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"),
    )
}

fn row(id: &str, name: &str, why: &str, control: String) -> String {
    format!("<div class=\"row\"><label for=\"{id}\"><b>{name}</b></label>{control}<p class=\"soft\" id=\"{id}-why\">{why}</p></div>")
}

fn check(k: &str, on: bool) -> String {
    format!("<input type=\"checkbox\" id=\"{k}\" data-k=\"{k}\" aria-describedby=\"{k}-why\"{}>", if on { " checked" } else { "" })
}

fn choice(k: &str, now: &str, all: &[(&str, &str)]) -> String {
    let list: String = all.iter().map(|(name, v)| format!("<option value=\"{}\"{}>{name}</option>", escape(v), if *v == now { " selected" } else { "" })).collect();
    format!("<select id=\"{k}\" data-k=\"{k}\" aria-describedby=\"{k}-why\">{list}</select>")
}

fn engines(s: &Settings) -> String {
    row("search", "Motore di ricerca", "Dove vengono cercate le parole che scrivi nella barra in alto.", choice("search", &s.search, &SEARCH))
}

pub fn settings(s: &Settings, private: bool, registered: bool) -> (String, String) {
    let mut b = String::new();
    if private {
        b += "<p>Questa è una finestra privata: le modifiche valgono solo finché resta aperta.</p>";
    }
    b += &engines(s);
    b += &row("restore", "Riapri le schede all'avvio", "Ritrovi le schede che avevi lasciato aperte. Ognuna si carica solo quando la apri.", check("restore", s.restore));
    b += &row("look", "Aspetto", "Colori chiari o scuri, per il browser e per i siti che hanno due versioni.", choice("look", &s.look.to_string(), &[("Come Windows", "0"), ("Chiaro", "1"), ("Scuro", "2")]));
    b += "<h2>Browser predefinito</h2><p class=\"soft\">I link delle altre app si aprono nel browser predefinito. Il pulsante mette Hasty fra quelli che Windows ti fa scegliere e apre la pagina delle app predefinite: lì scegli tu.</p><div class=\"acts\"><button data-a=\"browser\" data-v=\"true\">Scegli il browser predefinito</button>";
    if registered {
        b += "<button data-a=\"browser\" data-v=\"false\" data-sure=\"Conferma: togli Hasty\">Togli Hasty dai browser di Windows</button></div><p class=\"soft\">Hasty è fra i browser di Windows. Se sposti il suo file, premi di nuovo il primo pulsante; prima di eliminarlo, premi il secondo.</p>";
    } else {
        b += "</div>";
    }
    b += "<h2>Memoria</h2>";
    b += &row("mode", "Uso della memoria", "“Risparmio” libera le schede ferme molto prima: tornandoci si ricaricano. “Prestazioni” le tiene pronte finché la memoria non sta per finire, e con Indietro la pagina torna subito: usa una funzione del motore ancora sperimentale e occupa di più. “Equilibrato” sta nel mezzo.",
        choice("mode", &s.mode.to_string(), &[("Equilibrato", "0"), ("Risparmio", "1"), ("Prestazioni", "2")]));
    b += &row("sleep_after", "Sospendi le schede ferme", "Quando non la guardi da questo tempo, una scheda smette di lavorare: le chat lì dentro non avvisano più. Dopo un altro po' libera la memoria e si ricarica quando ci torni, ma non se ci hai scritto qualcosa. Le schede che suonano restano attive.",
        choice("sleep_after", &s.sleep_after.to_string(), &[("Dopo 1 minuto", "1"), ("Dopo 5 minuti", "5"), ("Dopo 15 minuti", "15"), ("Dopo 1 ora", "60"), ("Mai", "0")]));
    b += "<h2>Riservatezza</h2>";
    b += &row("history", "Ricorda la cronologia", "Ti suggerisce le pagine già viste e le ricerche già fatte mentre scrivi nella barra. Se la spegni, quelle nuove non vengono annotate; quelle vecchie restano nella <a href=\"hasty://cronologia/\">Cronologia</a> finché non le cancelli.", check("history", s.history));
    b += &row("suggest", "Suggerimenti di ricerca", "Mentre scrivi nella barra, le parole vanno al motore di ricerca, che propone come completarle. Gli indirizzi completi non vengono inviati, e da una finestra privata non parte niente. Se la spegni restano le pagine e le ricerche già fatte.", check("suggest", s.suggest));
    b += &row("clean", "Link puliti", "Toglie dagli indirizzi i codici che servono solo a seguirti, come utm_source e fbclid: quando li copi dalla barra, li scrivi o premi un link in una pagina.", check("clean", s.clean));
    b += &row("block_ads", "Blocca pubblicità e tracciatori", "Ferma annunci, tracciatori e finestre pubblicitarie, e toglie i riquadri vuoti. Le liste si aggiornano da sole una volta al giorno. Spento, non scarica e non controlla niente.", check("block_ads", s.block_ads));
    b += &row("allow", "Siti senza blocco", "Se un sito non funziona bene, scrivilo qui e ricaricalo, oppure spegni il blocco dallo scudo nella barra. Per più siti usa la virgola.",
        format!("<input id=\"allow\" data-k=\"allow\" aria-describedby=\"allow-why\" placeholder=\"esempio.it\" spellcheck=\"false\" autocomplete=\"off\" value=\"{}\">", escape(&s.allow.join(", "))));
    b += &row("tracking", "Protezione dal tracciamento", "Limita chi ti segue da un sito all'altro. “Rigorosa” ferma di più, ma alcuni siti possono non funzionare.",
        choice("tracking", &s.tracking.to_string(), &[("Spenta", "0"), ("Di base", "1"), ("Bilanciata", "2"), ("Rigorosa", "3")]));
    b += "<h2>Password</h2>";
    b += &row("save_passwords", "Proponi di salvare le password", "Restano su questo PC, chiuse con il tuo account di Windows, e vengono scritte da sole nei siti.", check("save_passwords", s.save_passwords));
    b += "<div class=\"acts\"><a class=\"button\" href=\"hasty://importa/\">Importa password</a><a class=\"button\" href=\"hasty://password/\">Vedi e modifica</a></div><h2>Permessi</h2>";
    b += "<p class=\"soft\">Fotocamera, microfono, posizione, notifiche: <a href=\"hasty://permessi/\">che cosa hai permesso a ogni sito</a>.</p>";
    b += "<h2>Ricominciare da zero</h2><p class=\"soft\">Esci da tutti i siti e perdi ciò che hanno tenuto su questo PC. Restano preferiti, cronologia e le password della pagina <a href=\"hasty://password/\">Password</a>.</p><div class=\"acts\"><button data-a=\"clear-data\" data-sure=\"Conferma: esci da tutti i siti\">Cancella cookie e dati dei siti</button></div>";
    wrap("impostazioni", "Impostazioni", &b)
}

/// The list, without a single password in it: one comes only when its line is opened.
pub fn passwords(vault: Option<&Vault>, private: bool) -> (String, String) {
    let mut b = String::new();
    let Some(v) = vault else {
        b += "<p>Le password salvate non si aprono: sono legate a un altro account di Windows, o il file è rovinato. Non le ho toccate.</p><div class=\"acts\"><button data-a=\"pw-reset\" data-sure=\"Conferma: mettile da parte\">Ricomincia da un archivio vuoto</button></div><p class=\"soft\">Il vecchio file resta nella cartella del profilo, con un altro nome.</p>";
        return wrap("password", "Password", &b);
    };
    if private {
        return wrap("password", "Password", "<p>Questa è una finestra privata: le password salvate vengono scritte nei siti, ma qui non si aggiungono e non si cambiano. Usa una finestra normale.</p>");
    }
    if v.logins.is_empty() {
        b += "<p>Qui troverai le password che salvi. Quando entri in un sito Hasty ti chiede se tenerla, e la volta dopo la scrive da solo.</p><p class=\"soft\">Restano su questo PC, chiuse con il tuo account di Windows.</p>";
    } else {
        b += &finder("Cerca un sito o un utente", "Nessuna password con queste parole.");
    }
    b += &format!("<div class=\"acts\"><a class=\"button{}\" href=\"hasty://importa/\">Importa password</a><button data-a=\"pw-new\">Aggiungi a mano</button></div><ul>", if v.logins.is_empty() { " main" } else { "" });
    let mut all: Vec<_> = v.logins.iter().map(|l| (crate::rules::pretty(&l.site), l)).collect();
    all.sort_by(|a, b| (a.0, &a.1.user).cmp(&(b.0, &b.1.user)));
    for (name, l) in all {
        let (key, name, user) = (escape(&format!("{}\n{}", l.site, l.user)), escape(name), escape(&l.user));
        b += &format!("<li data-key=\"{key}\"><b>{name}</b><span>{user}</span><button data-a=\"pw-open\" data-v=\"{key}\" aria-label=\"Apri {name}, {user}\">Apri</button></li>");
    }
    b += "</ul>";
    if !v.never.is_empty() {
        b += "<h2>Siti per cui non chiedo</h2>";
        for s in &v.never {
            let s = escape(s);
            b += &format!("<div class=\"row\"><b>{s}</b><button data-a=\"pw-ask\" data-v=\"{s}\">Chiedi di nuovo</button></div>");
        }
    }
    b += "<dialog aria-labelledby=\"pw-title\"><form autocomplete=\"off\"><h2 id=\"pw-title\"></h2><label>Sito<input id=\"pw-site\" spellcheck=\"false\" autocomplete=\"off\"></label><label>Nome utente o email<input id=\"pw-user\" spellcheck=\"false\" autocomplete=\"off\"></label><label>Password<input id=\"pw-pass\" type=\"password\" spellcheck=\"false\" autocomplete=\"off\"></label><p id=\"pw-wrong\" role=\"alert\"></p><div class=\"acts\"><button class=\"main\">Salva</button><button type=\"button\" id=\"pw-show\" data-a=\"pw-show\">Mostra</button><button type=\"button\" data-a=\"pw-close\">Annulla</button><button type=\"button\" id=\"pw-out\" data-a=\"pw-delete\" data-sure=\"Conferma: elimina\">Elimina</button></div></form></dialog>";
    wrap("password", "Password", &b)
}

/// How each browser gives its passwords to a file: its page for them, and what to press there.
const GUIDE: [(&str, &str, &str); 5] = [
    ("Google Chrome", "chrome://password-manager/settings", "Premi “Scarica file” accanto a “Esporta password”"),
    ("Mozilla Firefox", "about:logins", "Apri il menu “…” in alto a destra e scegli “Esporta le password”"),
    ("Microsoft Edge", "edge://settings/passwords", "Cerca “Esporta password” nel menu “…” dell'elenco"),
    ("Opera", "opera://settings/passwords", "Cerca “Esporta password” accanto all'elenco"),
    ("Brave", "brave://password-manager/settings", "Premi “Scarica file” accanto a “Esporta password”"),
];

/// One button for each browser: the found ones first, the others said to be missing.
pub fn import(found: &[(&str, bool)], old: usize, private: bool) -> (String, String) {
    if private {
        return wrap("password", "Importa password", "<p>Da una finestra privata non si importa. Usa una finestra normale.</p>");
    }
    let mut b = String::from("<p>Scegli il browser che usavi: copio qui le sue password. In quel browser non cambia niente.</p>");
    let mut list = found.to_vec();
    list.sort_by_key(|f| !f.1);
    if old > 0 {
        list.insert(0, (OLD, true));
    }
    for (name, here) in list {
        let why = if name == OLD { plural(old, "password salvata", "password salvate") } else if here { "Trovato su questo PC".into() } else { "Non c'è su questo PC".into() };
        b += &format!("<div class=\"row\"><div><b>{name}</b><p class=\"soft\">{why}</p></div><button{} data-a=\"pw-import\" data-v=\"{name}\">Importa da {name}</button></div>", if here { "" } else { " disabled" });
    }
    b += "<div class=\"row\"><div><b>File CSV</b><p class=\"soft\">Quello che ogni browser sa esportare</p></div><button data-a=\"pw-import\" data-v=\"\">Importa da CSV</button></div>";
    for (name, page, press) in GUIDE {
        b += &format!("<section class=\"boxed\" data-guide=\"{name}\" hidden><h2 style=\"margin-top:0\">Con {name} servono tre passaggi</h2><p>Le sue password sono protette in modo che solo {name} possa aprirle. Te le dà in un file:</p><p>1. Apri {name}, scrivi <kbd>{page}</kbd> nella barra e premi Invio.</p><p>2. {press}, e salva il file.</p><p>3. Torna qui e scegli quel file.</p><div class=\"acts\"><button data-a=\"pw-browser\" data-v=\"{name}\">Apri {name}</button><button class=\"main\" data-a=\"pw-import\" data-v=\"\">Importa da CSV</button></div></section>");
    }
    b += "<section class=\"boxed\" id=\"result\" role=\"status\" hidden><p></p><a class=\"button\" href=\"hasty://password/\">Vedi le password</a></section><div class=\"acts\" style=\"margin-top:24px\"><button id=\"skip\" data-a=\"skip\">Salta</button></div><p class=\"soft\">Le password restano su questo PC, chiuse con il tuo account di Windows. Puoi importarle anche più avanti dalle Impostazioni.</p>";
    wrap("password", "Importa password", &b)
}

/// The answers given to the sites, each one still to be changed.
pub fn permits(list: &[crate::engine::Permit]) -> (String, String) {
    let mut b = String::from("<p>Quando un sito chiede la fotocamera, il microfono, la posizione o di mandarti notifiche, decidi tu. La risposta vale anche le volte dopo, e qui la puoi cambiare.</p>");
    if list.is_empty() {
        b += "<p class=\"soft\">Per ora nessun sito ha una risposta.</p>";
    }
    for (i, (name, kind, site, on)) in list.iter().enumerate() {
        let options: String = [("Chiedi ogni volta", 0, false), ("Consenti", 1, *on), ("Blocca", 2, !on)].iter().map(|(t, v, now)| format!("<option value=\"{v}\"{}>{t}</option>", if *now { " selected" } else { "" })).collect();
        b += &row(&format!("p{i}"), &escape(site), name, format!("<select id=\"p{i}\" data-k=\"permit {kind} {}\" aria-describedby=\"p{i}-why\">{options}</select>", escape(site)));
    }
    wrap("impostazioni", "Permessi dei siti", &b)
}

pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// One button for each browser that still has something to bring here.
fn offers(found: &[Offer], class: &str) -> String {
    found.iter().filter(|o| o.1 > 0).map(|(name, n)| format!("<button{class} data-a=\"import-from\" data-v=\"{name}\">Porta qui {} da {name}</button>", plural(*n, "preferito", "preferiti"))).collect()
}

pub fn welcome(s: &Settings, found: &[Offer]) -> (String, String) {
    let mut b = String::from("<p>Si usa come il browser che conosci: scrivi nella barra in alto un indirizzo o quello che cerchi.</p><h2>I tuoi preferiti</h2>");
    let names: Vec<&str> = found.iter().map(|o| o.0).collect();
    let names = names.join(" e ");
    let buttons = offers(found, " class=\"main\"");
    b += &if found.is_empty() {
        "<p>Su questo PC non ho trovato preferiti di Chrome o di Edge. Se li hai in un file, si importano dalla pagina <a href=\"hasty://preferiti/\">Preferiti</a>.</p>".into()
    } else if buttons.is_empty() {
        format!("<p>I preferiti di {names} sono qui: li ritrovi in ogni nuova scheda e nella pagina <a href=\"hasty://preferiti/\">Preferiti</a>.</p>")
    } else {
        format!("<div class=\"acts\">{buttons}</div><p class=\"soft\">Vengono solo copiati: in {names} non cambia niente.</p>")
    };
    b += "<h2>Le tue password</h2><p>Hasty le copia dal browser che usavi, e poi le scrive da solo nei siti.</p><div class=\"acts\"><a class=\"button main\" href=\"hasty://importa/\">Importa password</a></div><p class=\"soft\">Puoi saltare questo passo e farlo dopo, dalle Impostazioni.</p></section><section>";
    b += &engines(s);
    b += "<div class=\"acts\"><button data-a=\"welcome-done\">Inizia a navigare</button><a href=\"hasty://aiuto/\">Aiuto e scorciatoie</a></div>";
    b += "<h2>Che cosa cambia rispetto a prima</h2><p><b>Il numero nella barra</b> è la memoria che il browser sta usando. Un clic mostra da dove viene.</p><p><b>Le schede che non guardi</b> si fermano da sole e si ricaricano quando ci torni.</p><p><b>La pubblicità</b> e i tracciatori sono bloccati. Se un sito non va, lo escludi con un clic sullo scudo nella barra.</p>";
    wrap("benvenuto", "Benvenuto", &b)
}

/// Shortcuts by task, each with the command it runs; `None` belongs to the engine.
type Keys = (&'static str, &'static [(&'static str, &'static str, Option<Cmd>)]);
const KEYS: &[Keys] = &[
    ("Schede", &[
        ("Ctrl+T", "Nuova scheda", Some(Cmd::NewTab)), ("Ctrl+W", "Chiudi la scheda", Some(Cmd::CloseTab)),
        ("Ctrl+Maiusc+T", "Riapri l'ultima scheda chiusa", Some(Cmd::ReopenTab)),
        ("Ctrl+Tab", "Scheda successiva", Some(Cmd::NextTab)), ("Ctrl+Maiusc+Tab", "Scheda precedente", Some(Cmd::PrevTab)),
        ("Ctrl+1", "Prima scheda, e così via fino a Ctrl+8", Some(Cmd::GoTab(0))), ("Ctrl+9", "Ultima scheda", Some(Cmd::LastTab)),
        ("Ctrl+Maiusc+A", "Elenco delle schede aperte", Some(Cmd::TabList)), ("Ctrl+Maiusc+M", "Togli o ridai l'audio alla scheda", Some(Cmd::Mute)),
    ]),
    ("Navigare", &[
        ("Ctrl+L", "Scrivi nella barra degli indirizzi", Some(Cmd::Address)),
        ("Alt+Invio", "Nella barra: apri in una scheda nuova quello che hai scritto", None),
        ("Alt+←", "Indietro", Some(Cmd::Back)), ("Alt+→", "Avanti", Some(Cmd::Forward)),
        ("F5", "Ricarica la pagina", Some(Cmd::Reload)), ("Ctrl+F5", "Ricarica tutto da capo, senza usare le copie già salvate", Some(Cmd::HardReload)),
    ]),
    ("Leggere una pagina", &[
        ("Ctrl+F", "Cerca una parola nella pagina", Some(Cmd::Find)),
        ("Ctrl++", "Ingrandisci il sito, anche per le prossime visite", Some(Cmd::Zoom(1))), ("Ctrl+-", "Rimpicciolisci il sito", Some(Cmd::Zoom(-1))), ("Ctrl+0", "Torna alla grandezza normale", Some(Cmd::Zoom(0))),
        ("Ctrl+Maiusc+.", "Accelera i video della pagina, fino a 4×", Some(Cmd::Speed(1))), ("Ctrl+Maiusc+,", "Rallentali, fino a 0,25×", Some(Cmd::Speed(-1))),
        ("F11", "Schermo intero", Some(Cmd::FullScreen)), ("Ctrl+P", "Stampa", None),
    ]),
    ("Salvare e ritrovare", &[
        ("Ctrl+D", "Aggiungi la pagina ai preferiti, o toglila", Some(Cmd::Star)), ("Ctrl+Maiusc+O", "Preferiti", Some(Cmd::Bookmarks)),
        ("Ctrl+H", "Cronologia", Some(Cmd::History)), ("Ctrl+J", "File scaricati", Some(Cmd::Downloads)), ("Ctrl+Maiusc+B", "Spegni o riaccendi il blocco della pubblicità", Some(Cmd::Shield)),
    ]),
    ("Finestre e browser", &[
        ("F6", "Passa dalla pagina alle schede e poi alla barra", Some(Cmd::Area(false))), ("Maiusc+F6", "Lo stesso giro al contrario", Some(Cmd::Area(true))), ("F10", "Menu", Some(Cmd::Menu)),
        ("Ctrl+N", "Nuova finestra", Some(Cmd::NewWindow)), ("Ctrl+Maiusc+N", "Nuova finestra privata", Some(Cmd::PrivateWindow)),
        ("Ctrl+Maiusc+Q", "Chiudi la finestra", Some(Cmd::Quit)), ("Maiusc+Esc", "Memoria usata", Some(Cmd::Memory)),
        ("Ctrl+,", "Impostazioni", Some(Cmd::Settings)), ("F12", "Strumenti di sviluppo, per chi fa siti", Some(Cmd::DevTools)), ("F1", "Questa pagina", Some(Cmd::Help)),
    ]),
];

pub fn help() -> (String, String) {
    let mut b = String::from("<h2>Dove sono i file che scarico?</h2><p>Nella cartella Download di Windows. L'elenco si apre con <kbd>Ctrl+J</kbd>: da lì apri il file o la sua cartella. Se su questo PC c'è RustExplorer, a fine download un pulsante sotto la barra apre la cartella lì.</p><div class=\"acts\"><button data-a=\"downloads\">Apri l'elenco</button></div>\
        <h2>Come risparmio memoria?</h2><p>Di solito non serve fare niente: le schede che non guardi si fermano dopo qualche minuto e più tardi liberano la memoria, prima se il PC è quasi pieno. Il tempo lo scegli nelle <a href=\"hasty://impostazioni/\">Impostazioni</a>.</p><p>Per fermarle subito, menu “…” e poi “Sospendi le altre schede”. Il numero nella barra dice quanta memoria usa il browser: un clic apre la pagina <a href=\"hasty://memoria/\">Memoria</a>, che la spiega. Chiudere le schede che non servono resta il modo più sicuro.</p>\
        <h2>Che cosa viene bloccato, e come permetto un sito?</h2><p>Annunci, tracciatori, finestre pubblicitarie e quelle che un sito apre senza un tuo clic. Lo scudo nella barra dice quante richieste ha fermato: premilo per spegnere il blocco su quel sito o ovunque. I siti esclusi sono nelle <a href=\"hasty://impostazioni/\">Impostazioni</a>. Le finestre senza clic restano chiuse per tutti. Qualche annuncio può passare, soprattutto quelli messi dentro i video.</p>\
        <h2>Che cosa fa una finestra privata?</h2><p>Si apre con <kbd>Ctrl+Maiusc+N</kbd> ed è rosso scuro. Quando la chiudi spariscono cronologia, cookie e dati dei siti; restano i file scaricati e i preferiti che aggiungi. Non ti nasconde ai siti, a chi gestisce la rete o al tuo operatore.</p>\
        <h2>Dove sono le mie password?</h2><p>Nella pagina <a href=\"hasty://password/\">Password</a>: lì le cerchi, le cambi, le elimini e le <a href=\"hasty://importa/\">importi da un altro browser</a>. Sono su questo PC, chiuse con il tuo account di Windows. Se per un sito ne hai più d'una, fai clic sul campo del nome per scegliere.</p>\
        <h2>Un sito non mi lascia copiare o usare il tasto destro</h2><p>Menu “…” e poi “Sblocca tasto destro e copia”. Vale per quella pagina, finché non la ricarichi.</p>\
        <h2>Che cosa non fa ancora questo browser?</h2><p>Non ha estensioni, né un account che porti i preferiti su altri dispositivi. All'avvio riapre solo le schede della prima finestra, non quelle delle finestre aperte dopo.</p><h2>Scorciatoie</h2>");
    for (group, keys) in KEYS {
        b += &format!("<h3>{group}</h3><dl>");
        for (keys, what, _) in *keys {
            b += &format!("<dt><kbd>{keys}</kbd></dt><dd>{what}</dd>");
        }
        b += "</dl>";
    }
    wrap("aiuto", "Aiuto", &b)
}

fn link(p: &Page) -> String {
    format!("<a href=\"{u}\" title=\"{u}\">{}</a><span>{}</span>", escape(name(p)), escape(crate::rules::host(&p.url)), u = escape(&p.url))
}

fn name(p: &Page) -> &str {
    if p.title.trim().is_empty() { crate::rules::pretty(&p.url) } else { &p.title }
}

fn take_out(p: &Page, order: &str, from: &str, said: &str) -> String {
    format!("<button data-a=\"{order}\" data-v=\"{}\" data-gone=\"{said}\" aria-label=\"Togli {from}: {}\">Togli</button>", escape(&p.url), escape(name(p)))
}

/// A search field and what it finds, read aloud as it changes.
fn finder(label: &str, none: &str) -> String {
    format!("<input type=\"search\" placeholder=\"{label}\" aria-label=\"{label}\" autofocus><p id=\"found\" class=\"soft found\" role=\"status\" data-none=\"{none}\"></p>")
}

/// Rows the history shows at first: five times as many cost the page 17 MB more.
pub const RECENT: usize = 1000;

pub fn history(list: &[Page], most: usize, on: bool, private: bool) -> (String, String) {
    let mut b = String::new();
    if private {
        b += "<p>Questa è una finestra privata: le pagine che apri qui non vengono annotate.</p>";
    } else if !on {
        b += "<p>La cronologia è spenta: le pagine che apri adesso non vengono annotate. Si riaccende nelle <a href=\"hasty://impostazioni/\">Impostazioni</a>.</p>";
    } else if list.is_empty() {
        b += "<p>Qui troverai le pagine che visiti, giorno per giorno, per tornarci quando non ricordi l'indirizzo.</p><p class=\"soft\">Restano su questo PC. Quelle aperte in una finestra privata non vengono annotate.</p>";
    }
    if !list.is_empty() {
        b += &finder("Cerca nella cronologia", "Nessuna pagina con queste parole.");
        if list.len() > most {
            b += &format!("<p class=\"soft\">Qui ci sono le ultime {most} pagine, e la ricerca guarda solo tra queste. <a href=\"hasty://cronologia/?tutte\">Mostra anche le {} più vecchie</a></p>", list.len() - most);
        }
        b += "<div class=\"acts\"><button data-a=\"clear-history\" data-sure=\"Conferma: cancella tutta la cronologia\">Cancella tutta la cronologia</button></div><ul>";
        for p in list.iter().take(most) {
            b += &format!("<li><span{}></span>{}{}</li>", if p.at > 0 { format!(" data-t=\"{}\"", p.at) } else { String::new() }, link(p), take_out(p, "forget", "dalla cronologia", "Tolta dalla cronologia."));
        }
        b += "</ul>";
    }
    wrap("cronologia", "Cronologia", &b)
}

pub fn bookmarks(list: &[Page], found: &[Offer]) -> (String, String) {
    let acts = format!("<div class=\"acts\">{}<button data-a=\"import\">Importa da file</button>", offers(found, ""));
    let body = if list.is_empty() {
        let from = if found.is_empty() { "Se ne hai in un altro browser, esportali lì in un file HTML e importalo qui." } else { "Quelli degli altri browser li copi da qui: password, cookie e cronologia non vengono letti." };
        format!("<p>Qui troverai le pagine che salvi. Per salvarne una, aprila e premi la stella nella barra, oppure <kbd>Ctrl+D</kbd>. Le prime otto compaiono in ogni nuova scheda.</p><p class=\"soft\">{from}</p>{acts}</div>")
    } else {
        let items: String = list.iter().map(|p| format!("<li>{}{}</li>", link(p), take_out(p, "unstar", "dai preferiti", "Tolto dai preferiti."))).collect();
        format!("{}{acts}<button data-a=\"export\">Esporta in un file</button></div><ul>{items}</ul>", finder("Cerca nei preferiti", "Nessun preferito con queste parole."))
    };
    wrap("preferiti", "Preferiti", &body)
}

/// Megabytes, then gigabytes with the comma Italian uses.
fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb < 1000.0 { format!("{mb:.0} MB") } else { format!("{:.1} GB", mb / 1024.0).replace('.', ",") }
}

pub fn memory(u: &Usage) -> (String, String) {
    let engine: u64 = u.engine.iter().map(|e| e.2).sum();
    let count: usize = u.engine.iter().map(|e| e.1).sum();
    let part = |name: &str, bytes: u64| format!("<td style=\"--p:{}%\">{name}</td>", bytes * 100 / (u.shell + engine).max(1));
    let mut b = format!("<p class=\"total\">Il browser usa <b>{}</b><i>. </i>Nel computer restano liberi {} su {}.</p><table><thead><tr><th scope=\"col\">Parte</th><th scope=\"col\">Processi</th><th scope=\"col\">Memoria privata</th></tr></thead><tbody><tr>{}<td>1</td><td>{}</td></tr>", size(u.shell + engine), size(u.free), size(u.total), part("Finestra, schede e archivio", u.shell), size(u.shell));
    for (name, n, bytes) in &u.engine {
        b += &format!("<tr>{}<td>{n}</td><td>{}</td></tr>", part(&format!("Motore web: {name}"), *bytes), size(*bytes));
    }
    b += &format!("</tbody><tfoot><tr><td>Totale</td><td>{}</td><td>{}</td></tr></tfoot></table>", count + 1, size(u.shell + engine));
    b += "<p class=\"soft\" style=\"margin-top:12px\">La memoria privata è quella che usa solo il browser, anche quando Windows ne sposta una parte sul disco. I processi del motore servono tutte le finestre di Hasty.</p><div class=\"acts\"><button data-a=\"refresh\">Aggiorna i numeri</button></div>\
        <h2>Schede</h2><p class=\"soft\">Una scheda sospesa è ferma ma pronta. Una non caricata non occupa memoria e si carica quando la apri.</p>";
    if u.tabs.len() > 10 {
        b += &finder("Cerca tra le schede aperte", "Nessuna scheda con queste parole.");
    }
    b += "<div class=\"acts\"><button data-a=\"sleep-others\">Sospendi le altre schede</button></div><ul>";
    for (id, title, state) in &u.tabs {
        let title = escape(title);
        b += &format!("<li><b>{title}</b><span>{state}</span><button data-a=\"go\" data-v=\"{id}\" aria-label=\"Vai alla scheda {title}\">Vai</button></li>");
    }
    wrap("memoria", "Memoria", &(b + "</ul>"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::shortcut;

    #[test]
    fn a_hostile_title_stays_text() {
        let p = Page { url: "https://x/\"><script>alert(1)</script>".into(), title: "</a><img src=x onerror=alert(1)>\"' onfocus=alert(1) x=\"".into(), at: 1 };
        let hostile = Settings { allow: vec!["\"><img src=x onerror=alert(1)>".into()], ..Settings::default() };
        let list = std::slice::from_ref(&p);
        let secret = Vault { logins: vec![crate::vault::Login { site: p.url.clone(), user: p.title.clone(), pass: "segretissima".into(), at: 1 }], never: vec![p.title.clone()] };
        assert!(!passwords(Some(&secret), false).0.contains("segretissima"), "the list holds a password");
        let usage = Usage { shell: 1, engine: Vec::new(), tabs: vec![(1, p.title.clone(), "In uso")], free: 1, total: 2 };
        for (html, policy) in [history(list, 9, true, false), bookmarks(list, &[("Chrome", 2)]), settings(&hostile, false, true), permits(&[("Posizione", 3, p.url.clone(), true)]), memory(&usage), passwords(Some(&secret), false), import(&[("Opera", true)], 1, false), welcome(&hostile, &[("Edge", 1)]), help()] {
            assert!(!html.contains("<img") && !html.contains("<script>alert") && !html.contains("\" onfocus="));
            let nonce = policy.split("nonce-").nth(1).unwrap().split('\'').next().unwrap();
            assert_eq!(html.matches("<script").count(), 1);
            assert!(html.contains(&format!("<script nonce=\"{nonce}\">")));
        }
    }

    /// What a written shortcut presses: "Ctrl+Maiusc+T" is T with Ctrl and Shift.
    fn press(keys: &str) -> Option<Cmd> {
        let (mut ctrl, mut shift, mut alt, mut rest) = (false, false, false, keys);
        while let Some((held, more)) = rest.split_once('+').filter(|(_, more)| !more.is_empty()) {
            match held { "Ctrl" => ctrl = true, "Maiusc" => shift = true, "Alt" => alt = true, _ => panic!("{held}?") }
            rest = more;
        }
        let vk = match rest {
            "Tab" => 0x09, "Esc" => 0x1b, "←" => 0x25, "→" => 0x27, "," => 0xbc, "." => 0xbe, "+" => 0xbb, "-" => 0xbd,
            f if f.starts_with('F') && f.len() > 1 => 0x6f + f[1..].parse::<u32>().unwrap(),
            c => c.chars().next().unwrap() as u32,
        };
        shortcut(vk, ctrl, shift, alt)
    }

    #[test]
    fn the_help_page_tells_the_truth_about_every_shortcut() {
        let all: Vec<_> = KEYS.iter().flat_map(|g| g.1).collect();
        for (keys, _, cmd) in &all {
            assert_eq!(press(keys), *cmd, "{keys} does something else");
        }
        // Whatever the keyboard can do is written here…
        for vk in 0..256 {
            for held in 0..8 {
                let cmd = shortcut(vk, held & 1 != 0, held & 2 != 0, held & 4 != 0).map(|c| if let Cmd::GoTab(_) = c { Cmd::GoTab(0) } else { c });
                assert!(cmd.is_none() || all.iter().any(|k| k.2 == cmd), "{cmd:?} is missing from the help page");
            }
        }
        // …and so is every shortcut the menu shows, spelt the same way.
        let page = help().0;
        for (cmd, label) in crate::app::MENU {
            let Some((_, keys)) = label.split_once('\t') else { continue };
            assert!(page.contains(&format!("<kbd>{keys}</kbd></dt>")), "{label} is missing from the help page");
            assert!(press(keys).is_none_or(|does| does == *cmd), "{label} does something else");
        }
    }

    #[test]
    fn an_offer_says_how_many() {
        assert!(welcome(&Settings::default(), &[("Chrome", 1)]).0.contains("Porta qui 1 preferito da Chrome"));
        let done = welcome(&Settings::default(), &[("Chrome", 0), ("Edge", 0)]).0;
        assert!(done.contains("Chrome e Edge") && !done.contains("import-from"));
        assert!(!bookmarks(&[], &[("Edge", 0)]).0.contains("import-from") && bookmarks(&[], &[("Edge", 12)]).0.contains("12 preferiti da Edge"));
    }

    #[test]
    fn a_long_history_says_what_it_leaves_out() {
        let list: Vec<Page> = (0..5).map(|i| Page { url: format!("https://a.it/{i}"), title: String::new(), at: 9 - i }).collect();
        let (short, all) = (history(&list, 3, true, false).0, history(&list, 5, true, false).0);
        assert!(short.matches("<li>").count() == 3 && short.contains("Mostra anche le 2 più vecchie"));
        assert!(all.matches("<li>").count() == 5 && !all.contains("?tutte"));
        assert!(history(&[], 3, false, false).0.contains("è spenta") && history(&[], 3, true, true).0.contains("finestra privata"));
    }

    #[test]
    fn sizes() {
        assert_eq!(size(210 << 20), "210 MB");
        assert_eq!(size(1_946 << 20), "1,9 GB");
    }
}
