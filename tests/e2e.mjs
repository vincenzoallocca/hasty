// End-to-end check on the real EXE: node tests/e2e.mjs <hasty.exe>
// It uses its own data folder and two local ports, and never takes the keyboard or mouse.
import { spawn, execFileSync } from 'node:child_process';
import { createServer } from 'node:http';
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, rmSync, existsSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const exe = process.argv[2], data = mkdtempSync(join(tmpdir(), 'hasty-e2e-')), PORT = +process.env.HASTY_PORT || 9333;
const wait = ms => new Promise(r => setTimeout(r, ms));
let failed = 0;
const check = (name, ok, got = '') => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${ok ? '' : ' → ' + JSON.stringify(got)}`); failed += !ok; };

let opened = 0;
const site = createServer((q, a) => {
  if (q.url === '/') opened++;
  const html = (t, b) => { a.setHeader('content-type', 'text/html'); a.end(`<!DOCTYPE html><title>${t}</title>${b}`); };
  if (q.url === '/bank') return html('banca', '<p>banca');
  if (q.url === '/two') return html('due', '<p>due<script>window.linked = !!window.opener</script>');
  if (q.url === '/form') return html('modulo', '<input id=t style="font-size:40px"><button id=n style="font-size:40px" onclick="Notification.requestPermission()">avvisi</button><script>onbeforeunload=()=>"aspetta"</script>');
  if (q.url === '/enter') return html('entra', '<a id=w href="/login" target=_blank rel=opener style="font-size:40px">accedi</a>');
  if (q.url === '/login') return html('accesso', '<p>accesso');
  if (q.url === '/file') { a.setHeader('content-disposition', 'attachment; filename=x.txt'); return a.end('x'); }
  html('uno', '<input id=t><p><a id=w href="/two" target=_blank rel=opener style="font-size:40px">apri</a>');
});
await new Promise(r => site.listen(0, '127.0.0.1', r));
const base = `http://127.0.0.1:${site.address().port}`;

const targets = async () => (await (await fetch(`http://127.0.0.1:${PORT}/json`)).json()).filter(t => t.type === 'page');
async function until(what, ms = 15000) {
  for (const end = Date.now() + ms; Date.now() < end; await wait(150)) { try { const r = await what(); if (r) return r; } catch {} }
}
async function talk(t) {
  const ws = new WebSocket(t.webSocketDebuggerUrl); let n = 0; const calls = new Map();
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  ws.onmessage = m => { const d = JSON.parse(m.data); calls.get(d.id)?.(d.result ?? d); };
  // A page that closes takes its last answer with it.
  ws.onclose = () => calls.forEach(r => r({}));
  const send = (method, params = {}) => new Promise(r => { calls.set(++n, r); ws.send(JSON.stringify({ id: n, method, params })); });
  return { send, close: () => ws.close(), run: async e => (await send('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true, userGesture: false })).result?.value };
}
const page = (url, ms) => until(async () => (await targets()).find(t => t.url.startsWith(url)), ms);
const start = (...args) => spawn(exe, [`--data=${data}`, ...args], { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` } });
// Finds the window by its process, on whatever desktop this runs.
const HAND = `Add-Type 'using System;using System.Runtime.InteropServices;public class M{[DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);public static IntPtr Top(uint pid){var h=IntPtr.Zero;while((h=FindWindowEx(IntPtr.Zero,h,"Hasty",null))!=IntPtr.Zero){uint p;GetWindowThreadProcessId(h,out p);if(p==pid)break;}return h;}[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,string l);[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,System.Text.StringBuilder l);}';`;
const ask = p => execFileSync('powershell', ['-NoProfile', '-Command', `${HAND}[void][M]::PostMessage([M]::Top(${p.pid}),0x10,[IntPtr]::Zero,[IntPtr]::Zero)`], { stdio: 'ignore' });
// Closes by window message, as the cross does, so the session is written.
const stop = async p => { ask(p); await until(() => p.exitCode !== null, 8000); };
const gone = () => until(async () => { try { await targets(); return false; } catch { return true; } }, 10000);
const ads = `(async()=>{const r={};for(const [k,u] of [['ads','https://static.criteo.net/js/ld/publishertag.js'],['tracker','https://static.hotjar.com/c/hotjar-1.js']])
  r[k]=await new Promise(d=>{const s=document.createElement('script');s.src=u;s.onload=()=>d('loaded');s.onerror=()=>d('refused');document.head.append(s)});return r})()`;
// Types in the address bar by message, without taking the keyboard.
const type = (p, text) => execFileSync('powershell', ['-NoProfile', '-Command', `${HAND}$e=[M]::FindWindowEx([M]::Top(${p.pid}),[IntPtr]::Zero,'Edit',$null);${text === null ? '' : `[void][M]::SendMessage($e,0xC,[IntPtr]::Zero,'${text}');[void][M]::SendMessage($e,0x100,[IntPtr]13,$null);Start-Sleep -m 1500;`}$b=New-Object Text.StringBuilder 999;[void][M]::SendMessage($e,0xD,[IntPtr]999,$b);$b.ToString()`]).toString().trim();
const saved = () => JSON.parse(readFileSync(join(data, 'profili/Principale/sessione.json')));
const visits = () => { const f = join(data, 'profili/Principale/history.jsonl'); return existsSync(f) ? readFileSync(f, 'utf8').trim().split('\n').filter(Boolean).length : 0; };

// A made-up Chrome beside the browser under test, so the real one's bookmarks are never read.
process.env.LOCALAPPDATA = process.env.APPDATA = join(data, 'altri');
// Used profiles are offered other browsers' passwords once; tests/use.mjs checks that.
for (const d of ['', 'giorno']) { const f = join(data, d, 'profili/Principale'); mkdirSync(f, { recursive: true }); writeFileSync(join(f, 'impostazioni.json'), '{"import_seen":true}'); }
const chrome = join(process.env.LOCALAPPDATA, 'Google/Chrome/User Data/Profile 1'), url = (name, url) => ({ type: 'url', name, url });
mkdirSync(chrome, { recursive: true });
writeFileSync(join(chrome, 'Bookmarks'), JSON.stringify({ roots: { bookmark_bar: { children: [url('Uno', `${base}/`),
  url('<img src=x onerror="document.title=1">', 'https://ostile.example/"><script>document.title=1</script>'), { children: [url('copia', `${base}/`), url('no', 'javascript:alert(1)')] }] } } }));
// Presses a key by message, without taking the keyboard.
const press = (p, vk) => execFileSync('powershell', ['-NoProfile', '-Command', `${HAND}[void][M]::PostMessage([M]::Top(${p.pid}),0x100,[IntPtr]${vk},[IntPtr]1)`]);

// Answers the question the window is asking, and gives its words; nothing when it asks none.
const answer = (p, yes) => execFileSync('powershell', ['-NoProfile', '-Command', `Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class Q{[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);[DllImport("user32.dll")]public static extern int GetWindowThreadProcessId(IntPtr h,out int p);[DllImport("user32.dll")]public static extern int GetDlgItem(IntPtr h,int i);[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int GetWindowText(IntPtr h,StringBuilder s,int n);[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
public static string Say(int pid,int w){for(int i=0;i<60;i++){IntPtr h=IntPtr.Zero;while((h=FindWindowEx(IntPtr.Zero,h,"#32770",null))!=IntPtr.Zero){int p;GetWindowThreadProcessId(h,out p);if(p==pid){var s=new StringBuilder(500);GetWindowText((IntPtr)GetDlgItem(h,0xffff),s,500);if(s.Length==0)break;PostMessage(h,0x111,(IntPtr)w,IntPtr.Zero);return s.ToString();}}System.Threading.Thread.Sleep(100);}return "";}}';[Q]::Say(${p.pid},${yes ? 6 : 7})`]).toString().trim();

let app;
try {
  const t0 = Date.now(); app = start(`${base}/`);
  const first = await page(base); check('a page opens', first); console.log(`     from launch to page: ${Date.now() - t0} ms`);
  let p = await talk(first); await wait(500);
  const web = await p.run(`(async()=>({wasm:typeof WebAssembly,gl:!!document.createElement('canvas').getContext('webgl2'),gpu:!!(navigator.gpu&&await navigator.gpu.requestAdapter())}))()`);
  check('WebAssembly, WebGL 2 and WebGPU', web?.wasm === 'object' && web.gl && web.gpu, web);
  let r = await p.run(ads); check('ads and trackers are refused', r?.ads === 'refused' && r.tracker === 'refused', r);
  // A frame from another site runs apart from the page, so it is listed only if it was let in.
  const frame = async url => {
    await p.run(`new Promise(d=>{const f=document.createElement('iframe');f.src='${url}';f.onload=()=>d();document.body.append(f);setTimeout(d,4000)})`); await wait(300);
    const at = (await (await fetch(`http://127.0.0.1:${PORT}/json`)).json()).filter(t => t.type === 'iframe').map(t => t.url);
    await p.run(`document.querySelector('iframe').remove()`); return at;
  };
  const ad = await frame('https://securepubads.g.doubleclick.net/static/topics/topics_frame.html'), plain = await frame('https://example.com/');
  check('…and in frames, while other frames open', ad.length === 0 && plain[0] === 'https://example.com/', [ad, plain]);
  check('a script cannot open a window by itself', await p.run(`window.open('/two')===null`));
  check('a site cannot read the browser\'s pages', await p.run(`fetch('hasty://cronologia/').then(()=>'read',()=>'refused')`) === 'refused');
  // The browser itself writes there the desktop's colour: what the site asks for is what must not be there.
  const untouched = () => { const { restore = true, allow = [], welcome = true, block_ads = true, tracking = 2, clean = true, history = true, save_passwords = true } = JSON.parse(readFileSync(join(data, 'profili/Principale/impostazioni.json'))); return restore && !allow.length && welcome && block_ads && tracking === 2 && clean && history && save_passwords; };
  await p.run(`chrome.webview.postMessage(JSON.stringify({a:'clear-history'}));chrome.webview.postMessage(JSON.stringify({a:'set',k:'restore',v:'false'}))`); await wait(400);
  check('a site cannot give the browser orders', visits() === 1 && untouched(), visits());
  await p.run(`for(const m of [{a:'import-from',v:'Chrome'},{a:'set',k:'allow',v:'127.0.0.1'},{a:'welcome-done'},{a:'undo'},{a:'downloads'}])chrome.webview.postMessage(JSON.stringify(m))`); await wait(400);
  check('…nor bring in bookmarks or lift the blocks', !existsSync(join(data, 'profili/Principale/preferiti.json')) && untouched() && await until(async () => (await targets()).length === 1, 3000), [readdirSync(join(data, 'profili/Principale')), (await targets()).map(t => t.url)]);
  const at = await p.run(`(()=>{const r=document.querySelector('#w').getBoundingClientRect();return [r.x+20,r.y+20]})()`);
  for (const type of ['mousePressed', 'mouseReleased']) await p.send('Input.dispatchMouseEvent', { type, x: at[0], y: at[1], button: 'left', clickCount: 1 });
  const two = await page(`${base}/two`); check('a clicked link opens a new tab', two);
  if (two) { const q = await talk(two); check('…still tied to the page that opened it', await q.run('window.linked')); await q.send('Runtime.evaluate', { expression: 'window.close()' }); q.close(); }
  check('a page that closes itself closes its tab', await until(async () => (await targets()).length === 1));
  await p.send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: data });
  const shows = type(app, `${base}/file`);
  check('a download leaves the page\'s own address in the bar', shows.endsWith('/file') && await until(() => type(app, null) === base), type(app, null));
  const typed = readFileSync('src/engine.rs', 'utf8').match(/const LOOK: &str = concat!\("(.*?WROTE&&typed\(document\))/)[1].replace('WROTE', 'true') + ']}catch(_){return [2]}})()[0]';
  check('an untouched page has no typed text', await p.run(typed) === false, await p.run(typed));
  await p.run(`{const a=document.createElement('textarea');a.id='c';document.body.append(a);a.value=a.defaultValue='commento'}`);
  check('typed text is seen even when the page copies it to the default', await p.run(typed) === true);
  await p.run(`c.remove();{const h=document.createElement('div');h.id='h';document.body.append(h);h.attachShadow({mode:'open'}).innerHTML='<input value=x>'}`);
  check('…and inside a component', await p.run(typed) === true); await p.run('h.remove()');
  await p.run(`document.querySelector('#w').onclick=e=>{e.preventDefault();const w=open('/bank');setTimeout(()=>{w.location='about:blank';setTimeout(()=>{w.document.body.innerHTML='<h1>falso</h1>';w.document.title='falso'},500)},900)}`);
  for (const type of ['mousePressed', 'mouseReleased']) await p.send('Input.dispatchMouseEvent', { type, x: at[0], y: at[1], button: 'left', clickCount: 1 });
  await wait(4000); const fake = type(app, null);
  check('a page cannot write under another address', fake === 'about:blank' && !saved().tabs.some(t => t.url.endsWith('/bank')), [fake, saved().tabs]);
  await p.run(`0`); for (const t of await targets()) if (t.url === 'about:blank') { const q = await talk(t); await q.send('Runtime.evaluate', { expression: 'window.close()' }); q.close(); }
  await until(async () => (await targets()).length === 1);
  const slow = type(app, 'http://[');
  check('an invalid address goes away', slow === base, slow);
  p.close(); await wait(1800);
  check('the session is saved', saved().tabs.length === 1 && saved().tabs[0].title === 'uno', saved());

  // The engine dies: the tab must come back without the user doing anything.
  const engine = execFileSync('powershell', ['-NoProfile', '-Command', `(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe' and ParentProcessId=${app.pid}").ProcessId`]).toString().trim();
  const were = opened; execFileSync('taskkill', ['/F', '/PID', engine], { stdio: 'ignore' });
  // Asked of the site: now and then the port these checks look through does not open again with the new engine.
  check('the page returns after the engine dies', await until(() => opened > were, 20000)); check('…and the window never closed', app.exitCode === null);
  await wait(800); await stop(app); check('it closes when asked', app.exitCode === 0, app.exitCode); await gone();

  app = start(); check('the session returns', await page(base)); await wait(500); await stop(app); await gone();

  const before = visits(); app = start('--private', `${base}/`);
  const hidden = await page(base); p = await talk(hidden); await wait(500);
  r = await p.run(ads); check('a private window refuses ads too', r?.ads === 'refused' && r.tracker === 'refused', r);
  await p.run(`document.cookie='a=1;max-age=999';localStorage.a=1`); p.close(); await wait(1800); await stop(app); await gone();
  check('a private window leaves no history', visits() === before && saved().tabs.length === 1);
  app = start('--private', `${base}/`); p = await talk(await page(base)); await wait(300);
  await until(() => p.run(`document.readyState==='complete'&&location.href==='${base}/'`)); r = await p.send('Runtime.evaluate', { expression: `document.cookie+(localStorage.a??'')`, returnByValue: true }); check('…and no cookies or storage', r.result?.value === '', r); p.close(); await stop(app); await gone();

  // A new profile: the welcome, another browser's bookmarks, undo, settings, help.
  const fresh = join(data, 'nuovo'), mine = f => JSON.parse(readFileSync(join(fresh, 'profili/Principale', f)));
  const click = what => p.run(`document.querySelector('${what}').click()`), go = async u => { await p.send('Page.navigate', { url: u }); await wait(700); };
  app = start(`--data=${fresh}`); p = await talk(await page('hasty://benvenuto/')); await wait(500);
  const offer = await p.run(`document.querySelector('[data-a=import-from]').textContent`);
  check('the first start offers another browser\'s bookmarks', offer === 'Porta qui 2 preferiti da Chrome', offer);
  await click('[data-a=import-from]'); await until(() => mine('preferiti.json').length);
  check('…and one click copies the web ones, once each', mine('preferiti.json').length === 2, mine('preferiti.json'));
  await go('hasty://preferiti/'); r = await p.run(`({title:document.title,images:document.images.length,name:document.querySelectorAll('li a')[1].textContent})`);
  check('a hostile title stays text', r?.title === 'Preferiti' && r.images === 0 && r.name.startsWith('<img'), r);
  await click('[data-a=unstar]'); const without = await until(() => mine('preferiti.json').length === 1); await click('#done button');
  check('a bookmark taken out comes back in its place', without && await until(() => mine('preferiti.json')[0].title === 'Uno'), mine('preferiti.json'));
  const set = async (k, v) => { await p.run(`{document.querySelector('#done').textContent='';const c=document.querySelector('#${k}');c.value='${v}';c.dispatchEvent(new Event('change',{bubbles:true}))}`); return (await until(() => p.run(`document.querySelector('#done').textContent`))) ?? ''; };
  await go('hasty://impostazioni/'); r = [await set('allow', 'parola'), await set('tracking', '0'), await set('allow', 'http://127.0.0.1/x, meteo.it')];
  check('a setting answers when it is kept', r[0].startsWith('Qui non riconosco') && r[1].startsWith('Salvato') && r[2].includes('127.0.0.1, meteo.it') && mine('impostazioni.json').allow.length === 2, r);
  await go(`${base}/`); r = await p.run(ads); check('an allowed site gets its ads', r?.ads === 'loaded', r);
  await go('hasty://benvenuto/'); press(app, 0x70);
  check('F1 opens the help', await page('hasty://aiuto/')); await click('[data-a=welcome-done]');
  check('the welcome leaves when dismissed', await until(async () => !(await targets()).some(t => t.url === 'hasty://benvenuto/'))); p.close(); await stop(app); await gone();
  for (const f of ['preferiti.json', 'history.jsonl', 'sessione.json']) rmSync(join(fresh, 'profili/Principale', f), { force: true });
  app = start(`--data=${fresh}`); check('…and does not come back', !(await page('hasty://benvenuto/', 4000)) && app.exitCode === null); await stop(app); await gone();

  // Unsaved work, sites that ask, and addresses from other programs.
  const day = join(data, 'giorno'), urls = async () => (await targets()).map(t => t.url);
  const tap = async what => { const c = await p.run(`(()=>{const r=document.querySelector('${what}').getBoundingClientRect();return [r.x+9,r.y+9]})()`); for (const type of ['mousePressed', 'mouseReleased']) await p.send('Input.dispatchMouseEvent', { type, x: c[0], y: c[1], button: 'left', clickCount: 1 }); await wait(400); };
  app = start(`--data=${day}`, `${base}/form`); await page(`${base}/form`); await wait(800); await stop(app);
  check('a page nobody touched cannot hold the window', app.exitCode === 0, app.exitCode); if (app.exitCode === null) app.kill(); await gone();
  rmSync(join(day, 'profili/Principale/sessione.json'), { force: true });
  app = start(`--data=${day}`, `${base}/form`); p = await talk(await page(`${base}/form`)); await wait(500);
  await tap('#n'); r = answer(app, false); check('a site asks before sending notifications', r.startsWith(base) && await until(() => p.run(`Notification.permission==='denied'`)), r);
  await p.run(`chrome.webview.postMessage(JSON.stringify({a:'set',k:'permit 4 ${base}',v:'1'}));chrome.webview.postMessage('{"a":"browser","v":"true"}')`); await wait(500);
  check('…and cannot change the answer', await p.run(`Notification.permission`) === 'denied');
  const other = async (...a) => { const o = start(`--data=${day}`, ...a); await until(() => o.exitCode !== null); if (o.exitCode === null) o.kill(); return o.exitCode; };
  r = [await other(`${base}/two`), await other('hasty://impostazioni/'), await other('--link', 'hasty://memoria/', '--private')]; await page(`${base}/two`); await wait(500);
  check('an address from another program opens in the same window', r.every(c => c === 0) && type(app, null) === `${base}/two`, [r, type(app, null)]);
  check('…but never one of the browser\'s own pages', !(await urls()).some(u => u.startsWith('hasty:')), await urls());
  await tap('#t');
  ask(app); r = answer(app, false); await wait(500);
  check('unsaved work: the window asks, and stays', r.includes('modifiche non salvate') && app.exitCode === null && (await urls()).length === 2, [r, app.exitCode]);
  check('…with every page as it was', await p.run(`document.title`) === 'modulo'); await p.run('onbeforeunload=null');
  type(app, 'hasty://permessi/'); p.close(); p = await talk(await page('hasty://permessi/')); await wait(500);
  r = await p.run(`({site:document.querySelector('main label').textContent,now:document.querySelector('select').value})`);
  check('the answers given to the sites are listed', r?.site.startsWith(base) && r.now === '2', r);
  await p.run(`{const c=document.querySelector('select');c.value='1';c.dispatchEvent(new Event('change',{bubbles:true}))}`); await wait(500);
  await go(`${base}/form`); check('…and can be changed', await p.run(`Notification.permission`) === 'granted');
  await tap('#t'); ask(app); r = answer(app, true); check('…and whoever wants to leave, leaves', r !== '' && await until(() => app.exitCode === 0), [r, app.exitCode]); p.close(); await gone();
  rmSync(join(day, 'profili/Principale/sessione.json'), { force: true });
  app = start(`--data=${day}`, `${base}/enter`); p = await talk(await page(`${base}/enter`)); await wait(500); await other(`${base}/two`); await page(`${base}/two`);
  await tap('#w'); const login = await talk(await page(`${base}/login`)); await wait(500); await login.send('Runtime.evaluate', { expression: 'window.close()' }); login.close(); await wait(800);
  check('a sign-in that closes goes back to its page', type(app, null) === `${base}/enter`, type(app, null)); p.close(); await stop(app); await gone();
} catch (e) { check('the run', false, String(e)); }
finally {
  if (app?.exitCode === null) app.kill();
  site.close(); await wait(1000);
  try { rmSync(data, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }); } catch (e) { console.log('left behind:', data); }
}
console.log(failed ? `${failed} failed` : 'all passed'); process.exit(failed ? 1 : 0);
