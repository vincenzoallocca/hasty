// How fast and how heavy it is: node tests/bench.mjs <hasty.exe> [part…] [--mode=0|1|2]
// Parts: start tabs idle modes long cycles. About eight minutes for all. The pages come from this script, each from a site
// of its own, so the numbers can be had again; memory is private memory, which counts nothing twice.
// `start` is warm. For a cold one restart Windows and run `start` first: its first line is the cold start.
import { createServer } from 'node:http';
import { mkdirSync, readFileSync, rmSync, writeFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { Browser, until, wait } from './live.mjs';

const args = process.argv.slice(2), exe = args.shift(), mode = args.find(a => a.startsWith('--mode='))?.slice(7), only = args.filter(a => !a.startsWith('--'));
const now = () => performance.timeOrigin + performance.now(), hits = [];
const site = createServer((q, a) => {
  if (q.url.startsWith('/b/')) { hits.push([q.url.slice(3), now()]); return a.end(); }
  a.setHeader('content-type', 'text/html'); a.setHeader('cache-control', 'max-age=600');
  // Some text and 8 MB of its own, as a small site has.
  a.end(`<!DOCTYPE html><title>${q.url.slice(1)}</title>${'<p>Parole di prova, una riga dopo l\'altra.'.repeat(1500)}<script>window.own=new Float64Array(1<<20).fill(1.5);const n=location.pathname.slice(1),two=f=>requestAnimationFrame(()=>requestAnimationFrame(f)),say=w=>fetch('/b/'+w+'-'+n);two(()=>say('new'));document.addEventListener('visibilitychange',()=>document.hidden||two(()=>say('back')))</script>`);
});
await new Promise(r => site.listen(0, '127.0.0.1', r));
const url = n => `http://s${n}.localhost:${site.address().port}/p${n}`, b = new Browser(exe, 9355, 'misura');
const seen = async (what, from, ms = 15000) => (await until2(() => hits.find(h => h[0] === what && h[1] >= from), ms))?.[1];
async function until2(f, ms) { for (const end = now() + ms; now() < end; await wait(2)) { const r = f(); if (r) return r; } }
const mid = l => { const s = l.filter(Number.isFinite).sort((x, y) => x - y); return s.length ? s[s.length >> 1] : NaN; };
const row = (name, l, unit = 'ms') => console.log(`${name.padEnd(34)} ${mid(l).toFixed(unit === 'ms' ? 0 : 1).padStart(7)} ${unit}   (${Math.min(...l).toFixed(0)}–${Math.max(...l).toFixed(0)}, ${l.length})`);

await b.ps(`Add-Type 'using System;using System.Runtime.InteropServices;public class N{[DllImport("kernel32.dll")]static extern void GetSystemTimePreciseAsFileTime(out long t);[DllImport("user32.dll")]static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);[DllImport("user32.dll")]static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,IntPtr l);[DllImport("user32.dll")]static extern uint GetGuiResources(IntPtr p,uint f);public static double Now(){long t;GetSystemTimePreciseAsFileTime(out t);return (t-116444736000000000L)/1e4;}public static string Click(IntPtr h,int at){var t=Now();PostMessage(h,0x201,(IntPtr)1,(IntPtr)at);PostMessage(h,0x202,IntPtr.Zero,(IntPtr)at);return t.ToString("F2",System.Globalization.CultureInfo.InvariantCulture);}public static string Busy(IntPtr h,uint m,int w){var t=Now();SendMessage(h,m,(IntPtr)w,IntPtr.Zero);return (Now()-t).ToString("F2",System.Globalization.CultureInfo.InvariantCulture);}public static uint Gui(IntPtr p){return GetGuiResources(p,0)+GetGuiResources(p,1);}}'`);
/// Every process with this run's data folder in its command line: the window and its engine.
const tree = async () => JSON.parse(await b.ps(`$l=@(Get-CimInstance Win32_Process | ? { $_.CommandLine -and $_.CommandLine.Contains('${b.data.split(/[\\/]/).slice(-2).join('\\')}') -and $_.Name -match 'hasty|webview' }); $w=0;$e=0;$c=0;$r=0;$g=0;$k=0; foreach($x in $l){ $p=Get-Process -Id $x.ProcessId -ea 0; if(!$p){continue}; $c+=$p.TotalProcessorTime.TotalMilliseconds; $r+=(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($x.ProcessId)").WorkingSetPrivate; if($x.Name -like 'msedge*'){$e+=$p.PrivateMemorySize64}else{$w+=$p.PrivateMemorySize64;$g=[N]::Gui($p.Handle);$k=$p.HandleCount} }; '{"n":'+$l.Count+',"window":'+[int]($w/1MB*10)+',"engine":'+[int]($e/1MB*10)+',"ram":'+[int]($r/1MB*10)+',"cpu":'+[int]$c+',"gui":'+$g+',"handles":'+$k+'}'`));
const weigh = async name => { const t = await tree(); console.log(`${name.padEnd(34)} ${((t.window + t.engine) / 10).toFixed(0).padStart(7)} MB   window ${(t.window / 10).toFixed(1)}, in RAM ${(t.ram / 10).toFixed(0)}, ${t.n} processes`); return t; };
const click = async i => { const at = await b.spot(i); return Number(await b.ps(`[N]::Click([IntPtr]${b.h},${at})`)); };
const fresh = (name, extra = {}, tabs) => {
  b.fresh(name); mkdirSync(join(b.data, 'profili/Principale'), { recursive: true });
  writeFileSync(b.file('impostazioni.json'), JSON.stringify({ import_seen: true, welcome: false, ...(mode && { mode: +mode }), ...extra }));
  if (tabs) writeFileSync(b.file('sessione.json'), JSON.stringify({ tabs: tabs.map(n => ({ url: url(n), title: `p${n}`, at: 1 })), active: 0 }));
};
/// Goes once through every tab, so that each has its page.
const wake = async n => { for (let i = 1; i < n; i++) { const t = await click(i); await seen(`new-p${i}`, t - 5); await wait(150); } await click(0); await wait(4000); };

const parts = {
  async start() {
    fresh('avvio'); const file = join(b.root, 'tempi.txt'), all = {};
    for (let i = 0; i < 9; i++) {
      rmSync(file, { force: true }); const t = now(); await b.start([`--times=${file}`, url(0)]); const page = await seen('new-p0', t); await wait(300);
      const marks = Object.fromEntries(readFileSync(file, 'utf8').trim().split('\n').map(l => l.split(' ').reverse()).reverse());
      if (!i) console.log(`first: page seen after ${(page - t).toFixed(0)} ms`); else for (const [k, v] of Object.entries({ ...marks, 'page seen': page - t })) (all[k] ??= []).push(+v);
      const c = now(); await b.close(); await until2(() => b.app.exitCode !== null, 10000); if (i) (all['closing the window'] ??= []).push(now() - c); await b.gone(); if (i) (all['closing, engine too'] ??= []).push(now() - c);
    }
    for (const k of ['process', 'environment', 'window', 'usable', 'controller', 'page', 'page seen', 'closing the window', 'closing, engine too']) row(k, all[k] ?? []);
  },
  async tabs() {
    for (const n of [1, 5, 10, 20]) {
      fresh(`schede${n}`, { sleep_after: 60 }, [...Array(n).keys()]); const t = now(); await b.start(['--minute=60']); await seen('new-p0', t); await wait(1500);
      if (n === 20) await weigh('20 tabs, only the first loaded');
      await wake(n); await weigh(`${n} tabs, all loaded`);
      if (n === 10) {
        const l = []; for (let k = 0; k < 12; k++) { const i = [3, 7, 1, 5][k % 4], t = await click(i); l.push(await seen(`back-p${i}`, t - 5) - t); await wait(400); } row('switch to a tab', l); await click(0); await wait(500);
        await b.post(0x111, 118); await until(async () => (await b.tabs()).filter(t => t.endsWith(', sospesa')).length === 9); await wait(3000); await weigh('10 tabs, 9 suspended');
        const r = []; for (const i of [2, 4, 6, 8, 9]) { const t = await click(i); r.push(await seen(`back-p${i}`, t - 5) - t); await wait(400); } row('back to a suspended tab', r);
      }
      await b.stop();
    }
  },
  async idle() {
    fresh('ferma', { sleep_after: 60 }, [0, 1, 2, 3, 4]); await b.start(); await wake(5);
    const a = await tree(); await wait(30000); const z = await tree(); console.log(`${'CPU at rest, 5 tabs'.padEnd(34)} ${((z.cpu - a.cpu) / 30).toFixed(1).padStart(7)} ms each second`); await b.stop();
  },
  /// Ten tabs left alone for eight minutes, of four seconds each, in each of the modes; then back to one of them.
  async modes() {
    for (const [name, mode, free] of [['balanced', 0, 50], ['saver', 1, 50], ['fast', 2, 50], ['balanced, memory low', 0, 15], ['fast, memory ending', 2, 5]]) {
      fresh(`modo${name}`.replace(/\W/g, ''), { mode }, [...Array(10).keys()]); await b.start(['--minute=4', `--free=${free}`]); await wake(10); await wait(32000);
      await weigh(`${name}: after 8 minutes`); const l = []; for (const i of [3, 5, 7]) { const t = await click(i); l.push(await Promise.any([seen(`back-p${i}`, t - 5), seen(`new-p${i}`, t - 5)].map(p => p.then(x => x ?? Promise.reject()))) - t); await wait(500); } row('   back to a tab', l); await b.stop();
    }
  },
  /// A profile used for a long time: 5,000 pages in the history.
  async long() {
    fresh('lunga'); writeFileSync(b.file('history.jsonl'), Array.from({ length: 5000 }, (_, i) => JSON.stringify({ url: `https://www.sito${i % 700}.example/una/pagina/qualsiasi/${i}`, title: `Una pagina con un titolo normale, numero ${i}`, at: 1766000000 + i }) + '\n').join(''));
    const file = join(b.root, 'tempi2.txt'), l = [], w = []; for (let i = 0; i < 4; i++) { rmSync(file, { force: true }); await b.start([`--times=${file}`]); await wait(1200); if (i) w.push(+readFileSync(file, 'utf8').match(/(\S+) window/)[1]); if (i < 3) await b.stop(); }
    row('window, long history', w); for (let i = 0; i < 12; i++) { l.push(Number(await b.ps(`[N]::Busy([IntPtr]${b.h},0x111,100)`))); await wait(300); } row('new tab, window held for', l); await weigh('window with a long history'); await b.stop();
  },
  async cycles() {
    fresh('cicli', {}, [0]); await b.start(); await wait(3000); const l = [];
    for (let i = 1; i <= 60; i++) {
      await b.post(0x111, 100); await wait(120); const t = now(); await b.type(url(i % 6 + 1)); await seen(`new-p${i % 6 + 1}`, t); await b.key('W', 1);
      if (i % 20 === 0) { await wait(5000); l.push(await weigh(`after ${i} tabs opened and closed`)); console.log(`${''.padEnd(34)}         window's own: ${l.at(-1).handles} handles, ${l.at(-1).gui} drawing objects`); }
    }
    await b.stop();
  },
};
try { for (const [name, part] of Object.entries(parts)) if (!only.length || only.includes(name)) { console.log(`— ${name}`); await part(); if (b.app?.exitCode === null) { b.app.kill(); await b.gone(); } } }
finally { site.close(); site.closeAllConnections(); await b.end(); }
process.exit(0);
