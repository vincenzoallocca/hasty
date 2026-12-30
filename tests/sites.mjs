// Real, heavy sites on the real EXE: node tests/sites.mjs <hasty.exe> [address… | 1/3: the first third of them]
// Needs the network, so a failure may be the site's. It opens and scrolls: no account, no form, no consent given.
// Each site is opened as the browser comes, then with every block off: what goes wrong only the first time is ours.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { Browser, check, failed, until, wait } from './live.mjs';

const [exe, ...asked] = process.argv.slice(2), b = new Browser(exe, 9335, 'siti');
const [part, of] = asked[0]?.match(/^(\d)\/(\d)$/)?.slice(1).map(Number) ?? [];
const sites = asked.length && !of ? asked : ['https://it.wikipedia.org/wiki/Napoli', 'https://www.youtube.com/', 'https://github.com/microsoft/vscode', 'https://www.google.com/maps/@40.85,14.27,13z',
  'https://www.corriere.it/', 'https://www.repubblica.it/', 'https://haste.it/', 'https://www.openstreetmap.org/#map=13/40.85/14.27', 'https://www.bbc.com/news', 'https://developer.mozilla.org/it/docs/Web/CSS', 'https://www.amazon.it/', 'https://www.reddit.com/'].filter((_, i) => !of || i % of === part - 1);

async function visit(url) {
  const p = await b.talk((await b.targets())[0]);
  for (const d of ['Page', 'Runtime', 'Network', 'Log']) await p.send(`${d}.enable`);
  p.heard.length = 0; const t0 = Date.now(); await b.type(url);
  const host = new URL(url).hostname.replace('www.', '');
  const ready = await until(() => p.run(`document.readyState==='complete'&&location.protocol==='https:'&&(document.body?.innerText.length??0)>40`), 30000), ms = Date.now() - t0;
  await wait(3000);
  const where = `[scrollY,...[...document.querySelectorAll('*')].map(e=>e.scrollTop)].reduce((a,b)=>a+b,0)+location.href`;
  const from = await p.run(where); for (let i = 0; i < 3; i++) { await p.send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: 500, y: 400, deltaX: 0, deltaY: 600 }); await wait(1000); }
  const r = await p.run(`({title:document.title,at:location.href,text:document.body.innerText.length,images:[...document.images].filter(i=>i.complete&&i.naturalWidth).length})`), moved = from !== await p.run(where);
  const said = new Set(p.heard.filter(e => e.method === 'Runtime.exceptionThrown').map(e => (e.params.exceptionDetails.exception?.description ?? e.params.exceptionDetails.text).split('\n')[0].slice(0, 160)));
  const lost = p.heard.filter(e => e.method === 'Inspector.targetCrashed').length; p.close();
  return { host, ready, ms, moved, said, lost, ...r };
}

try {
  const runs = [];
  for (const free of [false, true]) {
    b.fresh(free ? 'senza' : 'com-e');
    if (free) { mkdirSync(dirname(b.file('x')), { recursive: true }); writeFileSync(b.file('impostazioni.json'), JSON.stringify({ block_ads: false, tracking: 0 })); }
    await b.start(); await b.page('hasty://benvenuto/'); await wait(500);
    const seen = []; for (const url of sites) seen.push(await visit(url).catch(e => ({ said: new Set([String(e)]) })));
    check(free ? 'the window lived through them again, with no blocks' : 'the window lived through all of them', b.app.exitCode === null); runs.push(seen); await b.stop();
  }
  sites.forEach((url, i) => {
    const [ours, free] = [runs[0][i], runs[1][i]], only = [...ours.said].filter(s => !free.said.has(s));
    check(`${url} opens`, ours.ready && ours.title && !ours.lost, ours); console.log(`     ${ours.ms} ms, ${ours.text} letters, ${ours.images} images, "${ours.title}"${ours.at === url ? '' : `, at ${ours.at?.slice(0, 90)}`}`);
    // A page that waits for consent does not scroll in any browser.
    if (ours.moved) check('…and scrolls', true); else if (free.moved) check('…and scrolls', false, ours.at); else console.log('--   …does not scroll, with the blocks or without');
    for (const s of only) console.log(`     only with the blocks: ${s}`);
  });
} catch (e) { check('the run', false, String(e.stack)); }
finally { await b.end(); }
console.log(failed ? `${failed} failed` : 'all passed'); process.exit(failed ? 1 : 0);
