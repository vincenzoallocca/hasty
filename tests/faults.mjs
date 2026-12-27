// The page area made ahead, and what happens when the engine falls or stands still: node tests/faults.mjs <hasty.exe>
// It suspends and kills only the engine processes of the browser it started. Takes about a minute.
import { createServer } from 'node:http';
import { mkdirSync, writeFileSync } from 'node:fs';
import { Browser, check, failed, until, wait } from './live.mjs';

const site = createServer((q, a) => { a.setHeader('content-type', 'text/html'); a.end(`<!DOCTYPE html><title>${q.url.slice(1)}</title><p>${q.url}`); });
await new Promise(r => site.listen(0, '127.0.0.1', r));
const base = `http://127.0.0.1:${site.address().port}/`, b = new Browser(process.argv[2], 9337, 'guasti');
const urls = async () => (await b.targets()).map(t => t.url).sort().join(' ');
const are = (want, ms = 15000) => until(async () => await urls() === want.sort().join(' '), ms);
/// The engine's processes under our window, by kind: '' is the one all the others hang from.
const pids = kind => b.ps(`$all = Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'"; $top = @($all | ? { $_.ParentProcessId -eq ${b.app.pid} }); ` +
  (kind ? `@($all | ? { $_.ParentProcessId -eq $top[0].ProcessId -and $_.CommandLine -match '--type=${kind}' }).ProcessId -join ' '` : `$top.ProcessId -join ' '`)).then(s => s.trim().split(' ').filter(Boolean).map(Number));
const kill = list => list.forEach(p => process.kill(p));
const still = (pid, on) => b.ps(`$p = Get-Process -Id ${pid}; [void]$p.Handle; [void][F]::Nt${on ? 'Suspend' : 'Resume'}Process($p.Handle)`);

try {
  mkdirSync(b.file('.'), { recursive: true }); writeFileSync(b.file('impostazioni.json'), '{"welcome":false}');
  await b.start();
  await b.ps(`Add-Type 'using System;using System.Runtime.InteropServices;public class F{[DllImport("ntdll.dll")]public static extern int NtSuspendProcess(IntPtr h);[DllImport("ntdll.dll")]public static extern int NtResumeProcess(IntPtr h);}'`);
  check('an empty window has its page area ready', await are(['about:blank']), await urls());
  check('…and still shows the start page, with the address empty', await b.bar() === '', await b.bar());
  await b.type(base + 'uno'); check('the address opens in it, with no second one', await are([base + 'uno']), await urls());

  await b.key('T', 1); check('a new tab has its own ready', await are([base + 'uno', 'about:blank']), await urls());
  await b.key('W', 1); check('…which goes with the tab', await are([base + 'uno']), await urls());
  await b.key('T', 1); await b.type(base + 'due'); check('an address entered before it is ready opens once', await are([base + 'uno', base + 'due']), await urls());
  await wait(1500); check('…and nothing is left over', await are([base + 'uno', base + 'due'], 2000), await urls());

  kill(await pids('renderer')); await wait(500);
  check('the page on screen returns after its process dies', await until(async () => (await urls()).includes(base + 'due')), await urls());
  check('…and the window never closed', b.app.exitCode === null);

  await b.key('T', 1); await until(async () => (await urls()).includes('about:blank')); kill(await pids('renderer')); await wait(800);
  await b.type(base + 'tre'); check('a page area that died while waiting is replaced', await until(async () => (await urls()).includes(base + 'tre')), await urls());

  const [engine] = await pids(''); await still(engine, true); await b.key('T', 1);
  // As a keyboard does it: letters wait in the queue behind the shortcut, where setting the text would overtake it.
  const field = await b.edit(); await b.ps(`foreach ($c in '${base}quattro'.ToCharArray()) { [void][H]::PostMessage([IntPtr]${field},0x102,[IntPtr][int]$c,[IntPtr]1) }`); await b.key(13, 0, field); await wait(2500);
  check('the window answers while the engine stands still', await b.top('Hasty') !== '0' && b.app.exitCode === null);
  await still(engine, false);
  check('…and the page comes when it goes on', await until(async () => (await urls()).includes(base + 'quattro'), 20000), await urls()); await wait(1500);
  const all = (await urls()).split(' '); check('…once', all.filter(u => u === base + 'quattro').length === 1 && !all.includes('about:blank'), all);

  await b.key('T', 1); await wait(1000); kill(await pids('')); await wait(1500);
  await b.type(base + 'cinque'); check('an empty tab opens an address after the whole engine dies', await until(async () => (await urls()).includes(base + 'cinque'), 25000), await urls());
  await b.type('due parole'); check('words are looked for on Google', await until(async () => /google\.[^/]+\//.test(decodeURIComponent(await urls()))), await urls());
  check('it closes when asked', await b.stop() === 0, b.app.exitCode);
} catch (e) { check('the run', false, String(e.stack)); }
finally { await b.end(); site.close(); }
console.log(failed ? `${failed} failed` : 'all passed'); process.exit(failed ? 1 : 0);
