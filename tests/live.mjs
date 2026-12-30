// What the checks on the real EXE share (use.mjs, sites.mjs): the browser, its engine's debug port, and
// its window, driven by messages and UI Automation. The real keyboard and mouse are never touched.
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

export const wait = ms => new Promise(r => setTimeout(r, ms));
export async function until(what, ms = 15000) {
  for (const end = Date.now() + ms; Date.now() < end; await wait(60)) { try { const r = await what(); if (r) return r; } catch {} }
}
export let failed = 0;
export const check = (name, ok, got = '') => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${ok ? '' : ' → ' + JSON.stringify(got)}`); failed += !ok; return !!ok; };

export class Browser {
  constructor(exe, port, name) {
    const root = mkdtempSync(join(tmpdir(), `hasty-${name}-`));
    Object.assign(this, { exe, port: +process.env.HASTY_PORT || port, root, data: root, app: null, answers: [] });
    // One PowerShell for the whole run: starting one for each message would take a second each.
    this.hand = spawn('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(import.meta.dirname, 'live.ps1')], { stdio: ['pipe', 'pipe', 'inherit'] });
    createInterface({ input: this.hand.stdout }).on('line', l => this.answers.shift()?.(JSON.parse(l)));
  }
  ps(code) { return new Promise((r, no) => { this.answers.push(r); setTimeout(no, 30000, Error('no answer from the window: ' + code)).unref(); this.hand.stdin.write(code + '\n'); }); }
  /// From here on, a profile where nothing has happened yet.
  fresh(name) { this.data = join(this.root, name); }
  file(name) { return join(this.data, 'profili/Principale', name); }
  json(name) { return JSON.parse(readFileSync(this.file(name))); }

  /// Starts it and waits for its window. `flags` go to the engine, `data` is another data folder.
  async start(args = [], { flags = '', data = this.data } = {}) {
    // A profile already in use is offered other browsers' passwords once: only the check for that wants to see it.
    const profile = join(data, 'profili/Principale'), settings = join(profile, 'impostazioni.json');
    try { mkdirSync(profile, { recursive: true }); if (!existsSync(settings)) writeFileSync(settings, '{"import_seen":true}'); } catch {} // some checks use a folder that cannot be written
    // The blocker's lists are the same for all: once downloaded, every new profile of this run finds them.
    const lists = join(data, 'filtri'), kept = join(this.root, 'filtri-gia-scaricati');
    try { if (!existsSync(kept) && existsSync(join(this.lists ?? '', 'blocco.dat'))) cpSync(this.lists, kept, { recursive: true }); if (!existsSync(lists) && existsSync(kept)) cpSync(kept, lists, { recursive: true, preserveTimestamps: true }); } catch {}
    this.lists = lists;
    this.app = spawn(this.exe, [`--data=${data}`, ...args], { env: { ...process.env, LOCALAPPDATA: join(this.root, 'altri'), APPDATA: join(this.root, 'altri'), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${this.port} ${flags}` } });
    this.h = Number(await until(async () => { const h = await this.top('Hasty'); return h !== '0' && h; }));
  }
  top(cls) { return this.ps(`[string][H]::Top(${this.app.pid},'${cls}')`); }
  post(m, w = 0, l = 0, h = this.h) { return this.ps(`[void][H]::PostMessage([IntPtr]${h},${m},[IntPtr]${w},[IntPtr]${l})`); }
  close() { return this.post(0x10); }
  async stop() { await this.close(); await until(() => this.app.exitCode !== null, 10000); await this.gone(); return this.app.exitCode; }
  gone() { return until(async () => { try { await this.targets(); return false; } catch { return true; } }, 15000); }

  // ---- The engine ----
  async targets(type = 'page') { return (await (await fetch(`http://127.0.0.1:${this.port}/json`)).json()).filter(t => t.type === type); }
  page(url, ms) { return until(async () => (await this.targets().catch(() => [])).find(t => t.url.startsWith(url)), ms); }
  async talk(t) {
    const ws = new WebSocket(t.webSocketDebuggerUrl), calls = new Map(), heard = []; let n = 0;
    await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
    ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id) calls.get(d.id)?.(d.result ?? d); else heard.push(d); };
    const send = (method, params = {}) => new Promise(r => { calls.set(++n, r); ws.send(JSON.stringify({ id: n, method, params })); setTimeout(r, 30000, {}); });
    const run = async (expression, userGesture = false) => (await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, userGesture })).result?.value;
    const click = async (css, button = 'left', modifiers = 0) => {
      const [x, y] = await run(`(()=>{const r=document.querySelector('${css}').getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`);
      for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x, y, button, modifiers, clickCount: 1 });
    };
    return { send, run, click, heard, close: () => ws.close() };
  }
  /// Runs one thing in the page at `url` and lets go of it: a page being debugged cannot be suspended.
  async on(url, expression, gesture) { const p = await this.talk(await this.page(url)); const r = await p.run(expression, gesture); p.close(); return r; }

  /// Writes in the field #t as a hand would: what a script puts there does not count.
  async write(url, words) { const p = await this.talk(await this.page(url)); await p.run(`document.querySelector('#t').focus()`); await p.send('Input.insertText', { text: words }); p.close(); }

  // ---- The window ----
  key(vk, mods = 0, h = this.h) { return this.ps(`[H]::Key([IntPtr]${h},${typeof vk === 'string' ? vk.charCodeAt(0) : vk},${mods})`); }
  async edit() { return this.ps(`[string][H]::FindWindowEx([IntPtr]${this.h},[IntPtr]::Zero,'Edit',$null)`); }
  async bar() { return this.ps(`[H]::Text([H]::FindWindowEx([IntPtr]${this.h},[IntPtr]::Zero,'Edit',$null))`); }
  async type(text, mods = 0) { const e = await this.edit(); await this.ps(`[void][H]::SendMessage([IntPtr]${e},0xC,[IntPtr]::Zero,'${text.replaceAll("'", "''")}')`); await this.key(13, mods, e); }
  /// Letters one by one in the bar, emptied first, as a hand writes them: the list under it opens only so.
  async letters(text) {
    await this.key('L', 1); const e = await this.edit(); await this.ps(`[void][H]::SendMessage([IntPtr]${e},0xC,[IntPtr]::Zero,'')`);
    for (const c of text) { await this.post(0x102, c.charCodeAt(0), 1, e); await wait(40); }
  }
  /// The lines of that list, while it is open: the down arrow goes through them and comes back to what was typed.
  async offered() {
    if (await this.top('Auto-Suggest Dropdown') === '0') return [];
    const typed = await this.bar(), e = await this.edit(), lines = [];
    while (lines.length < 9) { await this.post(0x100, 0x28, 1, e); await wait(60); const l = await this.bar(); if (l === typed) break; lines.push(l); }
    return lines;
  }
  /// The tabs as a screen reader hears them; the open one has a star before its name.
  async tabs() { return (await this.ps(`Kind ${this.h} TabItem | % { $(if ($_.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected) { '*' } else { '' }) + $_.Current.Name }`)).split('\n').filter(Boolean); }
  tabsAre(want, ms = 8000) { return until(async () => (await this.tabs()).join('|') === want, ms); }
  async says(text, ms = 8000) { return until(async () => (await this.ps(`Kind ${this.h} Text | % { $_.Current.Name }`)).includes(text), ms); }
  async has(name) { return await this.ps(`[string]($null -ne (Named ${this.h} '${name.replaceAll("'", "''")}'))`) === 'True'; }
  invoke(name) { return this.ps(`(Named ${this.h} '${name.replaceAll("'", "''")}').GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()`); }
  /// A point on tab `i`, for the messages of the mouse.
  async spot(i) { const [x, y] = (await this.ps(`Place ${this.h} (Kind ${this.h} TabItem)[${i}]`)).split(',').map(Number); return y << 16 | x; }
  select(i) { return this.ps(`(Kind ${this.h} TabItem)[${i}].GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select()`); }
  /// The menu that is open: '-' before what is off, '*' before what is ticked.
  async menu() { const w = await until(async () => { const w = await this.top('#32768'); return w !== '0' && w; }, 5000); return w ? (await this.ps(`[H]::Menu([IntPtr]${w})`)).split('\n') : []; }
  /// Picks a line of the open menu by its place, or closes the menu with nothing.
  async pick(i) {
    if (i === undefined) return this.post(0x100, 27);
    const w = await this.top('#32768'); await this.ps(`[void][H]::SendMessage([IntPtr]${w},0x1E5,[IntPtr]${i},[IntPtr]::Zero)`); await this.post(0x100, 13);
  }
  /// Right click on tab `i`, then the line that begins with `name`.
  async tabMenu(i, name) {
    await this.post(0x205, 0, await this.spot(i)); const lines = await this.menu();
    const at = lines.findIndex(l => l.slice(1) === name); await this.pick(at < 0 ? undefined : at); await wait(300); return lines;
  }
  /// The words of a message box, once it is there; `answer` is the button's number (6 yes, 7 no, 2 close).
  async box(answer) {
    const w = await until(async () => { const w = await this.top('#32770'); return w !== '0' && w; }, 8000); if (!w) return '';
    const text = await this.ps(`[H]::Text([H]::GetDlgItem([IntPtr]${w},0xFFFF))`); if (answer) await this.post(0x111, answer, 0, w); return text;
  }
  /// The words of a question with buttons of its own; `press` is the place of one, -1 closes it.
  async asks(press, ms = 8000) {
    const w = await until(async () => { const w = await this.top('#32770'); return w !== '0' && w; }, ms); if (!w) return '';
    await wait(200); const text = await this.ps(`$AE::FromHandle([IntPtr]${w}).FindAll('Descendants',$All) | % { $_.Current.Name }`);
    if (press !== undefined) await this.post(0x466, press < 0 ? 2 : 100 + press, 0, w); await until(async () => await this.top('#32770') === '0', 4000); return text;
  }
  /// Chooses a file in the window that asks for one.
  async file_for(path) {
    const w = await until(async () => { const w = await this.top('#32770'); return w !== '0' && w; }, 8000); await wait(700);
    await this.ps(`$e=[IntPtr]${w}; foreach($c in 'ComboBoxEx32','ComboBox','Edit'){$e=[H]::FindWindowEx($e,[IntPtr]::Zero,$c,$null)}; [void][H]::SendMessage($e,0xC,[IntPtr]::Zero,'${path}')`);
    await this.post(0x111, 1, 0, w); await until(async () => await this.top('#32770') !== w, 5000);
  }
  async end() {
    if (this.app?.exitCode === null) this.app.kill();
    await this.gone(); this.hand.stdin.end(); await wait(500);
    try { rmSync(this.root, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }); } catch { console.log('left behind:', this.root); }
  }
}
