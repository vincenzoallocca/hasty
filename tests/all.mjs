// Every check on the real EXE, several at a time: node tests/all.mjs <hasty.exe> [folder for what they say]
// Each runs on a hidden desktop of its own (desk.ps1): no window in front of anyone, and none takes the keyboard
// from another test. bench.mjs and memory.ps1 stay out: they measure, and want the computer for themselves.
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync } from 'node:fs';
import { freemem, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const exe = resolve(process.argv[2]), out = resolve(process.argv[3] ?? mkdtempSync(join(tmpdir(), 'hasty-prove-'))), LANES = 8, t0 = Date.now();
mkdirSync(out, { recursive: true });
const parts = [...readFileSync('tests/use.mjs', 'utf8').split('const parts = {')[1].matchAll(/^  async (\w+)\(\) \{/gm)].map(m => m[1]);
// The longest first, so that none is left running alone at the end.
const long = ['e2e', 'web1', 'web3', 'sites1', 'sites2', 'sites3', 'web2', 'memory', 'keeps', 'shield', 'rest', 'fast', 'passwords', 'faults', 'returns', 'lists', 'offers', 'handy'], place = n => (long.indexOf(n) + 1) || 99;
const jobs = [...parts.map(p => [p, `tests/use.mjs "${exe}" ${p}`]), ['e2e', `tests/e2e.mjs "${exe}"`], ['faults', `tests/faults.mjs "${exe}"`], ['shield', `tests/shield.mjs "${exe}"`], ['web1', `tests/shield.mjs "${exe}" web1`], ['web2', `tests/shield.mjs "${exe}" web2`], ['web3', `tests/shield.mjs "${exe}" web3`], ...[1, 2, 3].map(n => [`sites${n}`, `tests/sites.mjs "${exe}" ${n}/3`])].sort((a, b) => place(a[0]) - place(b[0]));
const run = (port, args) => new Promise(r => spawn('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', ...args], { stdio: ['ignore', 'ignore', 'inherit'], env: { ...process.env, HASTY_PORT: String(port) } }).on('exit', r));
let ok = 0, bad = 0, port = 9500, busy = 0;
const tell = (name, code, text, from) => {
  const lines = text.split(/\r?\n/), good = lines.filter(l => l.startsWith('ok')).length, wrong = lines.filter(l => l.startsWith('FAIL')), whole = lines.includes('all passed');
  ok += good; bad += wrong.length || +(code !== 0 || !whole);
  console.log(`${name.padEnd(10)} ${String(good).padStart(3)} ok ${String(Math.round((Date.now() - from) / 1000)).padStart(4)} s`); for (const l of [...wrong, ...lines.filter(l => l.startsWith('--'))]) console.log('   ' + l.slice(0, 300));
  if (!wrong.length && (code !== 0 || !whole)) console.log(`   FAIL it ended with ${code}: ${lines.slice(-6).join(' / ')}`);
};
const lane = async n => {
  for (let job; (job = jobs.shift());) {
    // With little memory left the browser unloads tabs by itself, and the checks would see that.
    while (busy && freemem() < 1.5 * 2 ** 30) await new Promise(r => setTimeout(r, 500));
    const [name, line] = job, file = join(out, name + '.txt'), from = Date.now(); busy++;
    const code = await run(port++, ['-File', 'tests/desk.ps1', '-Name', `hasty-prova-${process.pid}-${n}`, '-Command', `node ${line}`, '-Out', file]); busy--;
    tell(name, code, readFileSync(file, 'utf8'), from);
  }
};
// What is under a point of the screen can only be asked on the desktop in use.
const seen = (async () => { const from = Date.now(); let text = ''; const p = spawn('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'tests/a11y.ps1', '-Exe', exe], { stdio: ['ignore', 'pipe', 'inherit'] }); p.stdout.on('data', d => text += d); const code = await new Promise(r => p.on('close', r)); tell('a11y', code, text, from); })();
await Promise.all([seen, ...[...Array(LANES).keys()].map(async n => { await new Promise(r => setTimeout(r, n * 1500)); await lane(n); })]);
console.log(`\n${ok} ok, ${bad} failed, ${Math.round((Date.now() - t0) / 1000)} s. ${out}`); process.exit(bad ? 1 : 0);
