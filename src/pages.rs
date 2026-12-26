//! The browser's own pages (haste://…), written here and drawn by the engine.

use crate::store::{escape, Page, Settings, SEARCH};
use std::hash::{BuildHasher, Hasher};

pub struct Usage {
    pub shell: u64,
    pub engine: Vec<(&'static str, usize, u64)>,
    pub tabs: Vec<(u32, String, &'static str)>,
    pub free: u64,
    pub total: u64,
}

const CSS: &str = "
:root{color-scheme:light dark;--bg:#f2f0eb;--ink:#0a0a0a;--soft:#57534c;--line:#c9c4b8;--field:#fff;--red:#b81c08;--on:#fff}
@media(prefers-color-scheme:dark){:root{--bg:#1c1b1a;--ink:#f2f0eb;--soft:#a8a399;--line:#35332f;--field:#0a0a0a;--red:#ff5a3d;--on:#0a0a0a}}
*{box-sizing:border-box}::selection{background:var(--red);color:var(--on)}
body{margin:0;background:var(--bg);color:var(--ink);font:14px/1.5 'Segoe UI Variable Text','Segoe UI',sans-serif;display:grid;grid-template-columns:200px minmax(0,720px);gap:48px;padding:40px 32px;scrollbar-color:var(--line) transparent}
nav{position:sticky;top:40px;align-self:start;display:grid;gap:2px}
nav a{padding:7px 12px;color:var(--soft);text-decoration:none}nav a:hover{color:var(--ink)}
nav a[aria-current]{background:var(--ink);color:var(--bg)}
h1{font-size:28px;line-height:1.15;font-weight:650;letter-spacing:-.02em;margin:0 0 28px}
h2{font-size:16px;font-weight:650;margin:36px 0 8px}p{margin:0 0 12px;max-width:65ch}.soft{color:var(--soft)}
a{color:inherit;text-underline-offset:3px;text-decoration-color:var(--line)}
:focus-visible{outline:2px solid var(--red);outline-offset:2px}
.row{display:grid;grid-template-columns:minmax(0,1fr) auto;gap:4px 24px;align-items:center;padding:12px 0;border-top:1px solid var(--line)}
.row p{margin:0;font-size:13px}label b{font-weight:600;display:block}
button,select,input[type=search]{font:inherit;color:inherit;background:var(--field);border:1px solid var(--line);border-radius:0;padding:6px 12px;min-height:34px}
button:hover,select:hover{border-color:var(--ink)}button:active{background:var(--line)}input[type=search]{width:100%;margin-bottom:12px}
input[type=checkbox]{width:18px;height:18px;accent-color:var(--red)}
ul{list-style:none;margin:0;padding:0}li{display:grid;grid-template-columns:minmax(0,1fr) auto auto;gap:16px;align-items:center;padding:6px 0;border-top:1px solid var(--line)}
li a{text-decoration:none;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}li a:hover{text-decoration:underline}
li span{color:var(--soft);font-size:13px;font-variant-numeric:tabular-nums}li button{min-height:28px;padding:2px 10px;font-size:13px}
table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}td,th{padding:8px 0;border-top:1px solid var(--line);text-align:right;font-weight:400}
td:first-child,th:first-child{text-align:left}th{color:var(--soft);font-size:13px;border:0}tfoot td{font-weight:650}
.acts{display:flex;flex-wrap:wrap;gap:8px;margin:12px 0}
@media(max-width:720px){body{grid-template-columns:minmax(0,1fr);gap:24px;padding:24px 20px}nav{position:static;display:flex;flex-wrap:wrap}}";

const JS: &str = "
const say=(a,v,k)=>chrome.webview.postMessage(JSON.stringify({a,v:String(v??''),k:k??''}));
document.addEventListener('click',e=>{const b=e.target.closest('[data-a]');if(!b)return;
 if(b.dataset.sure&&b.dataset.armed!=='1'){b.dataset.armed='1';b.dataset.was=b.textContent;b.textContent=b.dataset.sure;setTimeout(()=>{b.dataset.armed='';b.textContent=b.dataset.was},4000);return}
 say(b.dataset.a,b.dataset.v);if(b.dataset.gone!==undefined)b.closest('li').remove()});
document.addEventListener('change',e=>{const k=e.target.dataset.k;if(k)say('set',e.target.type==='checkbox'?e.target.checked:e.target.value,k)});
const q=document.querySelector('input[type=search]');q&&q.addEventListener('input',()=>{const w=q.value.toLowerCase().split(/\\s+/);let n=0;
 for(const li of document.querySelectorAll('li')){const t=(li.textContent+li.querySelector('a').href).toLowerCase();li.hidden=!w.every(x=>t.includes(x));li.style.display=li.hidden?'none':'';n+=!li.hidden}
 document.querySelector('#none').hidden=n>0});";

/// The page and its content policy: only this very script runs, whatever a title contains.
fn wrap(current: &str, title: &str, body: &str) -> (String, String) {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(crate::store::now());
    let nonce = format!("{:016x}", h.finish());
    let nav: String = [("impostazioni", "Impostazioni"), ("cronologia", "Cronologia"), ("preferiti", "Preferiti"), ("memoria", "Memoria")]
        .iter()
        .map(|(k, t)| format!("<a href=\"haste://{k}/\"{}>{t}</a>", if *k == current { " aria-current=\"page\"" } else { "" }))
        .collect();
    (
        format!("<!DOCTYPE html><html lang=\"it\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{title}</title><style>{CSS}</style><nav aria-label=\"Pagine del browser\">{nav}</nav><main><h1>{title}</h1>{body}</main><script nonce=\"{nonce}\">{JS}</script></html>"),
        format!("default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-{nonce}'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"),
    )
}

fn row(id: &str, name: &str, why: &str, control: String) -> String {
    format!("<div class=\"row\"><label for=\"{id}\"><b>{name}</b></label>{control}<p class=\"soft\">{why}</p></div>")
}

fn check(k: &str, on: bool) -> String {
    format!("<input type=\"checkbox\" id=\"{k}\" data-k=\"{k}\"{}>", if on { " checked" } else { "" })
}

fn choice(k: &str, now: &str, all: &[(&str, &str)]) -> String {
    let list: String = all.iter().map(|(name, v)| format!("<option value=\"{}\"{}>{name}</option>", escape(v), if *v == now { " selected" } else { "" })).collect();
    format!("<select id=\"{k}\" data-k=\"{k}\">{list}</select>")
}

pub fn settings(s: &Settings, private: bool) -> (String, String) {
    let mut b = String::new();
    if private {
        b += "<p>Questa è una finestra privata: le modifiche valgono solo finché resta aperta.</p>";
    }
    b += &row("search", "Motore di ricerca", "Usato quando nella barra scrivi parole e non un indirizzo.", choice("search", &s.search, &SEARCH));
    b += &row("restore", "Riapri le schede all'avvio", "Le schede tornano al loro posto ma si caricano solo quando le apri.", check("restore", s.restore));
    b += &row("history", "Ricorda la cronologia", "Serve anche ai suggerimenti nella barra.", check("history", s.history));
    b += &row("look", "Aspetto", "Vale per il browser e per i siti che hanno due versioni.", choice("look", &s.look.to_string(), &[("Come Windows", "0"), ("Chiaro", "1"), ("Scuro", "2")]));
    b += "<h2>Memoria</h2>";
    b += &row("sleep_after", "Sospendi le schede ferme", "Una scheda sospesa smette di lavorare; più tardi viene scaricata e libera la memoria, ma non se ci hai scritto qualcosa. Quelle che riproducono audio restano attive. Le chat aperte in una scheda sospesa non ricevono notifiche.",
        choice("sleep_after", &s.sleep_after.to_string(), &[("Dopo 1 minuto", "1"), ("Dopo 5 minuti", "5"), ("Dopo 15 minuti", "15"), ("Dopo 1 ora", "60"), ("Mai", "0")]));
    b += "<h2>Riservatezza</h2>";
    b += &row("block_ads", "Blocca pubblicità e tracciatori", "Ferma le richieste alle principali reti pubblicitarie. Se un sito non funziona, prova a disattivarlo e ricarica.", check("block_ads", s.block_ads));
    b += &row("tracking", "Protezione dal tracciamento", "Quella del motore, che si aggiunge al blocco qui sopra. “Rigorosa” può rompere alcuni siti.",
        choice("tracking", &s.tracking.to_string(), &[("Spenta", "0"), ("Di base", "1"), ("Bilanciata", "2"), ("Rigorosa", "3")]));
    b += &row("passwords", "Proponi di salvare le password", "Le conserva il motore nel tuo profilo Windows. Non esiste ancora una pagina per rivederle.", check("passwords", s.passwords));
    b += "<div class=\"acts\"><button data-a=\"clear-data\" data-sure=\"Conferma: esci da tutti i siti\">Cancella cookie e dati dei siti</button></div>";
    wrap("impostazioni", "Impostazioni", &b)
}

fn link(p: &Page) -> String {
    let title = if p.title.trim().is_empty() { crate::rules::pretty(&p.url) } else { &p.title };
    format!("<a href=\"{u}\" title=\"{u}\">{}</a>", escape(title), u = escape(&p.url))
}

pub fn history(list: &[Page]) -> (String, String) {
    let now = crate::store::now();
    let items: String = list.iter().take(1000).map(|p| format!("<li>{}<span>{}</span><button data-a=\"forget\" data-v=\"{}\" data-gone aria-label=\"Togli dalla cronologia\">Togli</button></li>", link(p), ago(now, p.at), escape(&p.url))).collect();
    let body = if items.is_empty() {
        "<p class=\"soft\">Le pagine che visiti compariranno qui. Le finestre private non lasciano traccia.</p>".into()
    } else {
        format!("<input type=\"search\" placeholder=\"Cerca nella cronologia\" aria-label=\"Cerca nella cronologia\"><div class=\"acts\"><button data-a=\"clear-history\" data-sure=\"Conferma: cancella tutto\">Cancella la cronologia</button></div><p id=\"none\" class=\"soft\" hidden>Nessuna pagina con queste parole.</p><ul>{items}</ul>")
    };
    wrap("cronologia", "Cronologia", &body)
}

pub fn bookmarks(list: &[Page]) -> (String, String) {
    let items: String = list.iter().map(|p| format!("<li>{}<span>{}</span><button data-a=\"unstar\" data-v=\"{}\" data-gone aria-label=\"Togli dai preferiti\">Togli</button></li>", link(p), escape(crate::rules::host(&p.url)), escape(&p.url))).collect();
    let acts = "<div class=\"acts\"><button data-a=\"import\">Importa da file</button><button data-a=\"export\">Esporta</button></div>";
    let body = if items.is_empty() {
        format!("<p class=\"soft\">Premi Ctrl+D su una pagina per salvarla qui, oppure importa il file dei preferiti di un altro browser.</p>{acts}")
    } else {
        format!("<input type=\"search\" placeholder=\"Cerca nei preferiti\" aria-label=\"Cerca nei preferiti\">{acts}<p id=\"none\" class=\"soft\" hidden>Nessun preferito con queste parole.</p><ul>{items}</ul>")
    };
    wrap("preferiti", "Preferiti", &body)
}

pub fn memory(u: &Usage) -> (String, String) {
    let mb = |b: u64| format!("{:.0} MB", b as f64 / 1048576.0);
    let engine: u64 = u.engine.iter().map(|e| e.2).sum();
    let count: usize = u.engine.iter().map(|e| e.1).sum();
    let mut b = format!("<p>Il browser usa <b>{}</b> di memoria privata; nel computer ne restano libere {} su {}.</p><table><thead><tr><th>Parte</th><th>Processi</th><th>Memoria privata</th></tr></thead><tbody><tr><td>HASTE Browser (finestra, schede, archivio)</td><td>1</td><td>{}</td></tr>", mb(u.shell + engine), mb(u.free), mb(u.total), mb(u.shell));
    for (name, n, bytes) in &u.engine {
        b += &format!("<tr><td>Motore web: {name}</td><td>{n}</td><td>{}</td></tr>", mb(*bytes));
    }
    b += &format!("</tbody><tfoot><tr><td>Totale</td><td>{}</td><td>{}</td></tr></tfoot></table>", count + 1, mb(u.shell + engine));
    b += "<p class=\"soft\">I processi del motore sono condivisi da tutte le finestre di HASTE Browser.</p><div class=\"acts\"><button data-a=\"sleep-others\">Sospendi le altre schede</button><button data-a=\"refresh\">Aggiorna</button></div><h2>Schede</h2><ul>";
    for (id, title, state) in &u.tabs {
        b += &format!("<li><span>{}</span><span>{state}</span><button data-a=\"go\" data-v=\"{id}\">Apri</button></li>", escape(title));
    }
    wrap("memoria", "Memoria", &(b + "</ul>"))
}

fn ago(now: u64, at: u64) -> String {
    let s = now.saturating_sub(at);
    match s {
        _ if at == 0 => String::new(),
        0..=59 => "adesso".into(),
        60..=3599 => format!("{} min fa", s / 60),
        3600..=86399 => format!("{} h fa", s / 3600),
        86400..=172799 => "ieri".into(),
        _ => format!("{} giorni fa", s / 86400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hostile_title_stays_text() {
        let p = Page { url: "https://x/\"><script>alert(1)</script>".into(), title: "</a><img src=x onerror=alert(1)>".into(), at: 1 };
        for (html, policy) in [history(std::slice::from_ref(&p)), bookmarks(&[p])] {
            assert!(!html.contains("<img") && !html.contains("<script>alert"));
            let nonce = policy.split("nonce-").nth(1).unwrap().split('\'').next().unwrap();
            assert_eq!(html.matches("<script").count(), 1);
            assert!(html.contains(&format!("<script nonce=\"{nonce}\">")));
        }
    }

    #[test]
    fn times() {
        assert_eq!(ago(100, 90), "adesso");
        assert_eq!(ago(100, 0), "");
        assert_eq!(ago(90_000, 1), "ieri");
        assert_eq!(ago(5, 9), "adesso", "a clock set back");
    }
}
