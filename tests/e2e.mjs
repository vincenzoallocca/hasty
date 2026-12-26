// End-to-end check on the real EXE: node tests/e2e.mjs <haste-browser.exe>
// It uses its own data folder and two local ports, and never takes the keyboard or mouse.
import { spawn, execFileSync } from 'node:child_process';
import { createServer } from 'node:http';
import { mkdtempSync, readFileSync, rmSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const exe = process.argv[2], data = mkdtempSync(join(tmpdir(), 'haste-e2e-')), PORT = 9333;
const wait = ms => new Promise(r => setTimeout(r, ms));
let failed = 0;
const check = (name, ok, got = '') => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${ok ? '' : ' → ' + JSON.stringify(got)}`); failed += !ok; };

const site = createServer((q, a) => {
  const html = (t, b) => { a.setHeader('content-type', 'text/html'); a.end(`<!DOCTYPE html><title>${t}</title>${b}`); };
  if (q.url === '/bank') return html('banca', '<p>banca');
  if (q.url === '/two') return html('due', '<p>due<script>window.linked = !!window.opener</script>');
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
  const send = (method, params = {}) => new Promise(r => { calls.set(++n, r); ws.send(JSON.stringify({ id: n, method, params })); });
  return { send, close: () => ws.close(), run: async e => (await send('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true, userGesture: false })).result?.value };
}
const page = (url, ms) => until(async () => (await targets()).find(t => t.url.startsWith(url)), ms);
const start = (...args) => spawn(exe, [`--data=${data}`, ...args], { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` } });
// Closes by window message, as the cross does, so the session is written.
const stop = async p => { execFileSync('taskkill', ['/PID', String(p.pid)], { stdio: 'ignore' }); await until(() => p.exitCode !== null, 8000); };
const gone = () => until(async () => { try { await targets(); return false; } catch { return true; } }, 10000);
const ads = `(async()=>{const r={};for(const [k,u] of [['ads','https://securepubads.g.doubleclick.net/tag/js/gpt.js'],['tracker','https://www.google-analytics.com/analytics.js']])
  r[k]=await new Promise(d=>{const s=document.createElement('script');s.src=u;s.onload=()=>d('loaded');s.onerror=()=>d('refused');document.head.append(s)});return r})()`;
// Types in the address bar by message, without taking the keyboard.
const type = (p, text) => execFileSync('powershell', ['-NoProfile', '-Command', `Add-Type 'using System;using System.Runtime.InteropServices;public class M{[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,string l);[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,System.Text.StringBuilder l);}';$e=[M]::FindWindowEx((Get-Process -Id ${p.pid}).MainWindowHandle,[IntPtr]::Zero,'Edit',$null);${text === null ? '' : `[void][M]::SendMessage($e,0xC,[IntPtr]::Zero,'${text}');[void][M]::SendMessage($e,0x100,[IntPtr]13,$null);Start-Sleep -m 1500;`}$b=New-Object Text.StringBuilder 999;[void][M]::SendMessage($e,0xD,[IntPtr]999,$b);$b.ToString()`]).toString().trim();
const saved = () => JSON.parse(readFileSync(join(data, 'profili/Principale/sessione.json')));
const visits = () => { const f = join(data, 'profili/Principale/history.jsonl'); return existsSync(f) ? readFileSync(f, 'utf8').trim().split('\n').filter(Boolean).length : 0; };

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
  check('a site cannot read the browser\'s pages', await p.run(`fetch('haste://cronologia/').then(()=>'read',()=>'refused')`) === 'refused');
  await p.run(`chrome.webview.postMessage(JSON.stringify({a:'clear-history'}));chrome.webview.postMessage(JSON.stringify({a:'set',k:'restore',v:'false'}))`); await wait(400);
  check('a site cannot give the browser orders', visits() === 1 && !existsSync(join(data, 'profili/Principale/impostazioni.json')), visits());
  const at = await p.run(`(()=>{const r=document.querySelector('#w').getBoundingClientRect();return [r.x+20,r.y+20]})()`);
  for (const type of ['mousePressed', 'mouseReleased']) await p.send('Input.dispatchMouseEvent', { type, x: at[0], y: at[1], button: 'left', clickCount: 1 });
  const two = await page(`${base}/two`); check('a clicked link opens a new tab', two);
  if (two) { const q = await talk(two); check('…still tied to the page that opened it', await q.run('window.linked')); await q.send('Runtime.evaluate', { expression: 'window.close()' }); q.close(); }
  check('a page that closes itself closes its tab', await until(async () => (await targets()).length === 1));
  await p.send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: data });
  const shows = type(app, `${base}/file`);
  check('a download leaves the page\'s own address in the bar', shows.endsWith('/file') && await until(() => type(app, null) === base), type(app, null));
  const typed = readFileSync('src/engine.rs', 'utf8').match(/w!\("(\(\(\)=>\{try\{const plain.*)"\);/)[1];
  check('an untouched page has no typed text', await p.run(typed) === 0);
  await p.run(`{const a=document.createElement('textarea');a.id='c';document.body.append(a);a.value=a.defaultValue='commento'}`);
  check('typed text is seen even when the page copies it to the default', await p.run(typed) === 1);
  await p.run(`c.remove();{const h=document.createElement('div');h.id='h';document.body.append(h);h.attachShadow({mode:'open'}).innerHTML='<input value=x>'}`);
  check('…and inside a component', await p.run(typed) === 1); await p.run('h.remove()');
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
  execFileSync('taskkill', ['/F', '/PID', engine], { stdio: 'ignore' });
  await gone(); check('the page returns after the engine dies', await page(base, 20000)); check('…and the window never closed', app.exitCode === null);
  await wait(800); await stop(app); check('it closes when asked', app.exitCode === 0, app.exitCode); await gone();

  app = start(); check('the session returns', await page(base)); await wait(500); await stop(app); await gone();

  const before = visits(); app = start('--private', `${base}/`);
  const hidden = await page(base); p = await talk(hidden); await wait(500);
  r = await p.run(ads); check('a private window refuses ads too', r?.ads === 'refused' && r.tracker === 'refused', r);
  await p.run(`document.cookie='a=1;max-age=999';localStorage.a=1`); p.close(); await wait(1800); await stop(app); await gone();
  check('a private window leaves no history', visits() === before && saved().tabs.length === 1);
  app = start('--private', `${base}/`); p = await talk(await page(base)); await wait(300);
  check('…and no cookies or storage', await p.run(`document.cookie+(localStorage.a??'')`) === ''); p.close(); await stop(app); await gone();
} catch (e) { check('the run', false, String(e)); }
finally {
  if (app?.exitCode === null) app.kill();
  site.close(); await wait(1000);
  try { rmSync(data, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }); } catch (e) { console.log('left behind:', data); }
}
console.log(failed ? `${failed} failed` : 'all passed'); process.exit(failed ? 1 : 0);
