// Everyday use on the real EXE: node tests/use.mjs <hasty.exe> [part…]
// Parts: tabs back memory fast press handy leave zoom links media access print download rest keeps returns passwords imports lists limits. All of them take a few minutes, with a local
// site, one debug port and data folders of its own; no network, and the real keyboard and mouse stay free.
import { createServer } from 'node:http';
import { createServer as secure } from 'node:https';
import { createCipheriv, createHash, randomBytes } from 'node:crypto';
import { DatabaseSync } from 'node:sqlite';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { Browser, check, failed, until, wait } from './live.mjs';

const [exe, ...only] = process.argv.slice(2), b = new Browser(exe, 9334, 'uso');
const big = randomBytes(3 << 20), sum = f => createHash('sha256').update(f).digest('hex');
let longest = 0, drip;
// Pages for a link that is fetched as it is pressed: what was asked for, and whether ahead of the click.
const asked = [];
const press = (q, a) => {
  const [path, how = ''] = q.url.split('?'); asked.push([path.slice(6) + (how && '?' + how), !!q.headers['sec-purpose'], Date.now()]);
  a.setHeader('content-type', 'text/html; charset=utf-8');
  if (how === 'severo') a.setHeader('content-security-policy', "script-src 'self'"); if (how === 'nonce') a.setHeader('content-security-policy', "script-src 'nonce-abc'");
  if (path === '/premi/no' && q.headers['sec-purpose']) { a.statusCode = 503; return a.end('dopo'); }
  if (path === '/premi/file') { a.setHeader('content-disposition', 'attachment; filename=premuto.bin'); return a.end('dati'); }
  const l = (id, to, more = '') => `<p><a id=${id} href="${to}" ${more} style="font-size:20px">${id}</a>`;
  a.end(`<!DOCTYPE html><title>${path.slice(7)}</title><script nonce=abc>window.x=1</script>${l('via', '/premi/arrivo')}${l('esci', '/premi/logout')}${l('salva', '/premi/arrivo', 'download')}${l('nuova', '/premi/arrivo', 'target=_blank')}${l('qui', '#fondo')}${l('no', '/premi/no')}${l('file', '/premi/file')}${l('altrove', other + '/premi/altrove')}<p id=fuori>testo`);
};
const pdf = () => { const o = ['<</Type/Catalog/Pages 2 0 R>>', '<</Type/Pages/Kids[3 0 R]/Count 1>>', '<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 300]>>'], at = []; let s = '%PDF-1.4\n'; o.forEach((x, i) => { at.push(s.length); s += `${i + 1} 0 obj\n${x}\nendobj\n`; }); return `${s}xref\n0 4\n0000000000 65535 f \n${at.map(n => String(n).padStart(10, '0') + ' 00000 n \n').join('')}trailer<</Size 4/Root 1 0 R>>\nstartxref\n${s.length}\n%%EOF`; };
// Pages for what helps with a site that is gone, that forbids copying, or that has films.
const silence = Buffer.alloc(44 + 80000); silence.write('RIFF'); silence.writeUInt32LE(36 + 80000, 4); silence.write('WAVEfmt ', 8); [[16, 16, 4], [20, 1, 2], [22, 1, 2], [24, 8000, 4], [28, 16000, 4], [32, 2, 2], [34, 16, 2]].forEach(([at, n, size]) => silence.writeUIntLE(n, at, size)); silence.write('data', 36); silence.writeUInt32LE(80000, 40);
const handy = (q, a) => {
  const name = q.url.slice(8).split(/[?#]/)[0];
  if (name === 'suono') { a.setHeader('content-type', 'audio/wav'); a.setHeader('content-length', silence.length); return a.end(silence); }
  a.setHeader('content-type', 'text/html; charset=utf-8'); if (name === 'sparita') a.statusCode = 404;
  const film = '<video id=v src="/comodo/suono" muted loop autoplay controls></video>';
  a.end(`<!DOCTYPE html><title>${name}</title>` + (name === 'chiusa' ? `<style>*{user-select:none}</style><body oncontextmenu="return false" oncopy="return false"><p id=p>da copiare<p><input id=t><script>window.heard=[];for(const k of ['contextmenu','copy','paste','selectstart'])window.addEventListener(k,e=>{e.preventDefault();heard.push(k)},true)</script>`
    : name === 'film' ? `${film}<iframe id=f src="${other}/comodo/dentro"></iframe>` : name === 'dentro' ? film : `<a id=l href="/comodo/arrivo?utm_source=n&id=3&fbclid=Z#p" style="font-size:30px">vai</a><p>${name}`));
};
const site = createServer({ maxHeaderSize: 200000 }, (q, a) => {
  longest = Math.max(longest, q.url.length);
  if (q.url === '/big') { a.setHeader('content-disposition', 'attachment; filename=grande.bin'); a.setHeader('content-length', big.length); return a.end(big); }
  if (q.url === '/slow') {
    // Half now, the rest when the test says so.
    a.setHeader('content-disposition', 'attachment; filename=lento.bin'); a.setHeader('content-length', big.length);
    a.write(big.subarray(0, big.length / 2)); drip = () => a.end(big.subarray(big.length / 2)); return;
  }
  if (q.url === '/chiave' && q.headers.authorization !== 'Basic ' + Buffer.from('anna:segreta').toString('base64')) { a.statusCode = 401; a.setHeader('www-authenticate', 'Basic realm="prova"'); return a.end('chiuso'); }
  if (q.url.startsWith('/premi')) return press(q, a);
  if (q.url.startsWith('/comodo/')) return handy(q, a);
  const name = decodeURIComponent(q.url.slice(1).split(/[?#]/)[0]) || 'casa';
  a.setHeader('content-type', 'text/html; charset=utf-8');
  if (name === 'modulo') a.write('<!DOCTYPE html><script>onbeforeunload=()=>"aspetta"</script>');
  a.end(`<!DOCTYPE html><title>${name}</title><p>${name}<p><a id=l href="/arrivo" style="font-size:40px">vai</a><p><input id=t>`);
});
await new Promise(r => site.listen(0, '127.0.0.1', r));
const port = site.address().port, base = `http://127.0.0.1:${port}`, other = `http://localhost:${port}`;

const parts = {
  async offers() {
    const past = [['https://www.google.com/search?q=zuppa+di+zqxw&sca=1', 'zuppa di zqxw - Cerca con Google'], [`${base}/zqxpagina`, 'zqxpagina'], ['https://www.wqxsito.example/uno', 'uno'], ['https://www.wqxsito.example/due', 'due'], ['https://wqxaltro.example/', 'altro'], ['https://www.google.com/search?q=wqypacchetto.json', 'wqypacchetto.json - Cerca con Google']], keep = on => {
      mkdirSync(join(b.data, 'profili/Principale'), { recursive: true }); writeFileSync(b.file('impostazioni.json'), JSON.stringify({ import_seen: true, welcome: false, suggest: on }));
      writeFileSync(b.file('history.jsonl'), past.map(([url, title]) => JSON.stringify({ url, title, at: 1 }) + '\n').join('')); };
    const list = (want, ms) => until(async () => { const l = await b.offered(); return want(l) && l; }, ms);
    keep(false); await b.start([`${base}/a`]); await b.tabsAre('*a');
    await b.letters('zuppa'); check('a past search comes back as its words', (await list(l => l.length, 4000))?.join() === 'zuppa di zqxw', await b.offered());
    await b.letters('zqx'); check('…beside the pages seen', (await list(l => l.length === 2, 4000))?.some(l => l.endsWith('/zqxpagina')), await b.offered());
    const bar = await b.edit(), sel = () => b.ps(`$v=[long][H]::SendMessage([IntPtr]${bar},0xB0,[IntPtr]::Zero,[IntPtr]::Zero); "$($v -band 0xffff)-$($v -shr 16)"`);
    await b.letters('wqx'); check('a known site is finished in the bar, the one seen most', await until(async () => await b.bar() === 'wqxsito.example', 3000), await b.bar()); check('…with the added part selected', await sel() === '3-15', await sel());
    await b.post(0x102, 'a'.charCodeAt(0), 1, bar); check('another letter changes it', await until(async () => await b.bar() === 'wqxaltro.example', 3000), await b.bar());
    await b.post(0x102, 8, 1, bar); check('Backspace takes the added part away, for good', await until(async () => await b.bar() === 'wqxa', 3000) && (await wait(500), await b.bar()) === 'wqxa', await b.bar());
    const full = () => until(async () => await b.bar() === 'wqxsito.example', 3000), stays = async want => await until(async () => await b.bar() === want, 3000) && (await wait(400), await b.bar()) === want;
    await b.letters('wqx'); await full(); await b.post(0x100, 0x23, 1, bar); await b.post(0x102, 8, 1, bar); check('…and one letter of a name accepted with End', await stays('wqxsito.exampl'), await b.bar());
    await b.letters('wqx'); await full(); await b.post(0x100, 0x23, 1, bar); await b.post(0x100, 0x25, 1, bar); await b.post(0x100, 0x2e, 1, bar); check('…as Canc does', await stays('wqxsito.exampl'), await b.bar());
    await b.letters(''); await b.ps(`[void][H]::SendMessage([IntPtr]${bar},0xC2,[IntPtr]1,'wqx')`); check('text put there without writing is not finished', await stays('wqx'), await b.bar());
    await b.letters('wqy'); check('a past search that looks like a site is not finished', await stays('wqy'), await b.bar()); check('…but is still offered', (await list(l => l.length, 4000))?.join() === 'wqypacchetto.json', await b.offered());
    for (const [how, undo] of [['Ctrl+Z', () => b.post(0x102, 26, 1, bar)], ['"Annulla"', () => b.ps(`if ([H]::SendMessage([IntPtr]${bar},0xC6,[IntPtr]::Zero,[IntPtr]::Zero) -ne [IntPtr]::Zero) { [void][H]::SendMessage([IntPtr]${bar},0xC7,[IntPtr]::Zero,[IntPtr]::Zero) }`)]]) {
      await b.letters(''); await b.ps(`[void][H]::SendMessage([IntPtr]${bar},0xC,[IntPtr]::Zero,'${base}/a')`); await b.post(0xB1, 0, -1, bar);
      for (const c of 'wqxs') { await b.post(0x102, c.charCodeAt(0), 1, bar); await wait(40); }
      const done = await full(); await undo(); check(`${how} after a finished name brings back the address`, done && await stays(`${base}/a`), await b.bar());
    }
    await b.letters('wqxs'); await wait(300); await b.key(13, 0, bar); check('Enter goes to the site as it was visited', await until(async () => (await b.bar()).startsWith('www.wqxsito.example'), 6000), await b.bar());
    await b.letters('meteo nap'); await wait(1500); check('with the setting off nothing is offered from outside', !(await b.offered()).length, await b.offered()); await b.stop();
    if (!await fetch('https://www.google.com/complete/search?client=firefox&q=meteo').then(r => r.ok, () => false)) return console.log('--   the engine\'s offers not tried: no network');
    b.fresh('offers-rete'); keep(true); await b.start([`${base}/a`]); await b.tabsAre('*a');
    await b.letters('meteo nap'); const got = await list(l => l.length > 2, 6000); check('the engine offers how to go on', got?.some(l => l.startsWith('meteo napoli')), await b.offered());
    const theirs = (await fetch('https://www.google.com/complete/search?client=firefox&ie=utf-8&oe=utf-8&q=meteo%20nap').then(r => r.json()))[1].slice(0, 8);
    check('…in the engine\'s order', got?.filter(l => theirs.includes(l)).join() === theirs.filter(l => got.includes(l)).join(), [got, theirs]);
    check('…and what was typed is untouched', await b.bar() === 'meteo nap', await b.bar());
    await b.letters('zuppa'); check('what is known here comes first', (await list(l => l.length > 2, 6000))?.[0] === 'zuppa di zqxw', await b.offered());
    await b.letters('haste.it'); await wait(1500); check('an address asks nothing', !(await b.offered()).length, await b.offered());
    await b.letters('meteo nap'); await list(l => l.length > 2, 6000); const e = await b.edit(); await b.key(0x28, 0, e); await wait(600);
    check('the arrow takes the engine\'s first and the list stays', await b.bar() === theirs[0] && await b.top('Auto-Suggest Dropdown') !== '0', [await b.bar(), theirs[0]]);
    await b.key(0x1b, 0, e); await wait(200); check('Esc closes the list', await b.top('Auto-Suggest Dropdown') === '0'); await b.key(0x1b, 0, e); check('…and once more leaves the page\'s address', await until(async () => (await b.bar()).endsWith('/a'), 3000), await b.bar()); await b.stop();
    b.fresh('offers-privata'); keep(true); await b.start(['--private', `${base}/a`]); await b.tabsAre('*a');
    await b.letters('meteo nap'); await wait(1500); check('a private window asks nothing', !(await b.offered()).length, await b.offered()); await b.stop();
  },
  async tabs() {
    await b.start([`${base}/a`, `${base}/b`, `${base}/c`, `${base}/d`]);
    check('the last address opens, the others wait', await b.tabsAre(`127.0.0.1:${port}/a, sospesa|127.0.0.1:${port}/b, sospesa|127.0.0.1:${port}/c, sospesa|*d`) || await until(async () => (await b.tabs())[3] === '*d'), await b.tabs());
    for (const i of [0, 1, 2]) { await b.select(i); await until(async () => (await b.tabs())[i] === '*' + 'abc'[i]); }
    check('four tabs with their titles', await b.tabsAre('a|b|*c|d'), await b.tabs());

    let menu = await b.tabMenu(0, 'Duplica');
    check('the tab menu has its lines, and nothing to reopen yet', menu.join('|') === ' Ricarica| Duplica| Togli l\'audio|-| Chiudi| Chiudi le altre| Chiudi quelle a destra|-Riapri scheda chiusa', menu);
    check('"Duplica" opens the same page beside it', await b.tabsAre('a|*a|b|c|d'), await b.tabs());
    await b.tabMenu(1, 'Chiudi'); check('"Chiudi" closes that tab', await b.tabsAre('a|*b|c|d'), await b.tabs());
    await b.tabMenu(3, 'Riapri scheda chiusa'); check('"Riapri scheda chiusa" brings it back and shows it', await b.tabsAre('a|b|*a|c|d'), await b.tabs());
    await b.tabMenu(2, 'Chiudi'); await b.tabsAre('a|b|*c|d');
    await b.on(`${base}/a`, 'window.mark=1'); await b.tabMenu(0, 'Ricarica');
    check('"Ricarica" loads that tab again and shows it', await until(async () => await b.on(`${base}/a`, 'window.mark===undefined')) && await b.tabsAre('*a|b|c|d'), await b.tabs());
    await b.tabMenu(1, "Togli l'audio"); check('"Togli l\'audio" marks the tab', await b.tabsAre('*a|b, muta|c|d'), await b.tabs());
    menu = await b.tabMenu(1, "Riattiva l'audio"); check('…and "Riattiva l\'audio" takes the mark away', await b.tabsAre('*a|b|c|d'), menu);

    // Dragged with one long jump, as a quick hand does: the others keep their order.
    const from = await b.spot(0), to = await b.spot(3);
    await b.post(0x201, 1, from); await b.post(0x200, 1, to); await b.post(0x202, 0, to);
    check('a tab dragged far leaves the others in order', await b.tabsAre('b|c|d|*a'), await b.tabs());
    check('…and the new order is saved', await until(() => b.json('sessione.json').tabs.map(t => t.title).join('') === 'bcda', 8000), b.json('sessione.json').tabs);
    await b.post(0x201, 1, await b.spot(3)); for (const i of [2, 1, 0]) await b.post(0x200, 1, await b.spot(i)); await b.post(0x202, 0, await b.spot(0));
    check('…and back, one place at a time', await b.tabsAre('*a|b|c|d'), await b.tabs());

    await b.key('A', 3); menu = await b.menu();
    check('Ctrl+Maiusc+A lists the tabs with the open one ticked', menu.join('|') === '*a| b| c| d', menu);
    await b.pick(2); check('…and the one picked opens', await b.tabsAre('a|b|*c|d'), await b.tabs());

    await b.tabMenu(1, 'Chiudi quelle a destra'); check('"Chiudi quelle a destra"', await b.tabsAre('a|*b'), await b.tabs());
    check('…says how to have them back', await b.says('2 schede chiuse'));
    await b.key('T', 3); await b.tabsAre('a|b|*c'); await b.key('T', 3); check('Ctrl+Maiusc+T reopens them in their order', await b.tabsAre('a|b|c|*d'), await b.tabs());
    await b.tabMenu(1, 'Chiudi le altre'); check('"Chiudi le altre" leaves one', await b.tabsAre('*b'), await b.tabs());
    menu = await b.tabMenu(0, ''); check('a single tab has no others to close', menu[5] === '-Chiudi le altre' && menu[6] === '-Chiudi quelle a destra', menu);
    await b.key('T', 3); await b.tabsAre('b|*a'); await b.post(0x208, 0, await b.spot(0));
    check('the wheel button closes a tab', await b.tabsAre('*a'), await b.tabs());
    check('it closes', await b.stop() === 0, b.app.exitCode);
  },

  /// How it works with memory, and with an engine that is missing or shared with a window in another mode.
  async memory() {
    const folder = (name, mode) => { const d = join(b.data, 'profili', name); mkdirSync(d, { recursive: true }); writeFileSync(join(d, 'impostazioni.json'), JSON.stringify({ import_seen: true, welcome: false, mode })); };
    const names = ['uno', 'due', 'tre', 'quattro'], open = names.map(n => `${base}/${n}`), asleep = async () => (await b.targets()).filter(t => t.url.startsWith(base)).length;
    // Balanced and short of memory: one tab at a time, the longest unseen first, and what was written stays.
    folder('Principale', 0); await b.start(['--minute=2', '--free=15', ...open]); await b.tabsAre('*quattro') || await until(async () => (await b.tabs())[3] === '*quattro');
    for (const i of [2, 0, 1]) { await b.select(i); await b.page(open[i]); await wait(700); }
    await b.write(open[1], 'a mano'); await wait(300); await b.select(3); await wait(300);
    const gone = [], left = new Set(names); await until(async () => { const here = (await b.targets()).map(t => t.url); for (const n of left) if (!here.includes(`${base}/${n}`)) { left.delete(n); gone.push(n); } return gone.length === 2; }, 70000);
    check('short of memory, the tab unseen the longest goes first', gone.join() === 'tre,uno', gone); await wait(11000);
    check('…never the one written in, nor the one on screen', await asleep() === 2, await asleep()); await b.select(1); check('…whose words are still there', await until(() => b.on(open[1], `document.querySelector('#t').value==='a mano'`), 5000));
    await b.select(2); check('…and one that went comes back', await b.page(open[2], 8000)); await b.stop();
  },
  async fast() {
    const folder = (name, mode) => { const d = join(b.data, 'profili', name); mkdirSync(d, { recursive: true }); writeFileSync(join(d, 'impostazioni.json'), JSON.stringify({ import_seen: true, welcome: false, mode })); };
    const names = ['uno', 'due', 'tre', 'quattro'], open = names.map(n => `${base}/${n}`), asleep = async () => (await b.targets()).filter(t => t.url.startsWith(base)).length;
    // The fast mode keeps them all while there is room.
    folder('Principale', 2); await b.start(['--minute=1', '--free=50', open[0], open[1]]); await b.page(open[1]); await b.select(0); await b.page(open[0]); await wait(32000); check('the fast mode lets nothing go while there is room', await asleep() === 2, await asleep());
    // Another profile, in the balanced mode, while that one is open: the engine is one for both.
    folder('Altro', 0); const first = b.app, h = b.h; await b.start(['--profile=Altro', `${base}/insieme`]);
    check('a window in another mode shares the engine already open', await b.page(`${base}/insieme`, 8000), await b.ps(`Kind ${b.h} Text | % { $_.Current.Name }`)); await b.close(); await until(() => b.app.exitCode !== null, 10000); b.app = first; b.h = h; await b.stop();
    // Without the engine it offers to bring it, and does nothing when told no.
    const none = join(b.root, 'senza-motore'); mkdirSync(none, { recursive: true }); process.env.WEBVIEW2_BROWSER_EXECUTABLE_FOLDER = none;
    try { const started = b.start().catch(() => {}); const words = await b.box(7); check('without WebView2 it offers to install it', words.includes('Vuoi scaricarla da Microsoft'), words); check('…and told no, ends', await until(() => b.app.exitCode === 0, 5000), b.app.exitCode); await started; } finally { delete process.env.WEBVIEW2_BROWSER_EXECUTABLE_FOLDER; }
  },
  /// A link is fetched as it is pressed, once, and only when that is safe.
  async press() {
    await b.start([`${base}/premi/uno`]); const p = await b.talk(await b.page(`${base}/premi/uno`));
    const go = async to => { await p.send('Page.navigate', { url: `${base}/premi/${to}` }); await until(() => p.run(`location.href==='${base}/premi/${to}'&&document.readyState==='complete'`), 5000); await wait(250); asked.length = 0; };
    const mouse = async (type, css, more = {}) => { const [x, y] = await p.run(`(()=>{const r=document.querySelector('${css}').getBoundingClientRect();return [r.x+8,r.y+8]})()`); await p.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1, ...more }); };
    const down = async (css, more) => { await mouse('mousePressed', css, more); await wait(400); return asked.map(a => a[0] + (a[1] ? ' prima' : '')).join(); }, up = (css, more) => mouse('mouseReleased', css, more), at = to => until(() => p.run(`location.href==='${to}'&&document.readyState==='complete'`), 5000);
    await go('uno'); check('a link is fetched as it is pressed', await down('#via') === '/arrivo prima', asked); await up('#via'); check('…and opens, asked for once', await at(`${base}/premi/arrivo`) && asked.length === 1, asked);
    await go('uno?nonce'); check('…on a site that allows only its own scripts too', await down('#via') === '/arrivo prima', asked); await up('#via'); await at(`${base}/premi/arrivo`);
    await go('uno?severo'); await down('#via'); await up('#via'); check('…and where the site refuses, it opens all the same', await at(`${base}/premi/arrivo`) && asked.filter(a => !a[1]).length <= 1, asked);
    for (const [id, why, more] of [['esci', 'one that signs out waits for the click'], ['salva', 'so does a file to save'], ['nuova', 'and one for a new tab'], ['qui', 'and a place in the same page'], ['via', 'and one pressed with Ctrl', { modifiers: 2 }]]) { await go('uno'); check(why, await down(`#${id}`, more) === '', asked); await up('#fuori', more); }
    await go('uno'); await down('#via'); await up('#fuori'); await wait(200); check('let go elsewhere, nothing opens', await p.run('location.pathname') === '/premi/uno'); asked.length = 0; await down('#via'); await up('#via'); check('…and the next click has a page asked for again', await at(`${base}/premi/arrivo`) && asked.length === 1, asked);
    await go('uno'); await down('#no'); await up('#no'); check('a server that answers only to clicks is asked again', await at(`${base}/premi/no`) && await until(() => p.run(`document.querySelector('#via')!==null`)), asked);
    await go('uno'); await down('#altrove'); await up('#altrove'); check('a link to another site opens', await at(`${other}/premi/altrove`) && asked.length === 1, asked);
    await go('uno'); await p.run(`document.addEventListener('click',e=>e.preventDefault())`); await down('#via'); await up('#via'); await wait(100); asked.length = 0; await down('#via'); await up('#via'); check('a site that changes its pages by itself is left alone after the first', !asked.length, asked);
    await go('uno'); await down('#file'); await up('#file'); check('a link that turns out to be a file is saved', await until(() => asked.some(a => a[0] === '/file' && !a[1]) || asked.length === 1, 5000), asked); await wait(500);
    check('…once', asked.filter(a => !a[1]).length <= 1, asked); p.close(); await b.stop();
  },
  /// Clean addresses, a page already open, one that is gone, one that forbids copying, films faster and slower.
  async handy() {
    const at = `${base}/comodo`; await b.start([`${at}/uno`, `${at}/due`]); await b.tabsAre('uno|*due') || await until(async () => (await b.tabs())[1] === '*due');
    let p = await b.talk(await b.page(`${at}/due`)); await wait(300);
    await p.click('#l'); check('a link in a page loses what follows you, and nothing else', await until(() => p.run(`location.href==='${at}/arrivo?id=3#p'`), 5000), await p.run('location.href')); p.close();
    await b.type(`${at}/tre?utm_campaign=x&n=1`); check('…and so does an address written in the bar', await b.page(`${at}/tre?n=1`, 5000), await b.bar());
    // Held open by the test, the clipboard keeps what the user has in it: only what the bar gives up is seen.
    const bar = await b.edit(); await b.letters(''); await b.ps(`[void][H]::SendMessage([IntPtr]${bar},0xC,[IntPtr]::Zero,'giornale.example/x?utm_source=n&id=3')`); await b.post(0xB1, 0, -1, bar);
    await b.ps(`Add-Type -Name Clip -Namespace T -MemberDefinition '[DllImport("user32.dll")]public static extern bool OpenClipboard(IntPtr h);[DllImport("user32.dll")]public static extern bool CloseClipboard();'; if([T.Clip]::OpenClipboard([IntPtr]::Zero)){ [void][H]::SendMessage([IntPtr]${bar},0x301,[IntPtr]::Zero,[IntPtr]::Zero); [void][T.Clip]::CloseClipboard() }`);
    check('…and one copied whole from it', await b.bar() === 'giornale.example/x?id=3', await b.bar()); await b.key(0x1b, 0, bar);
    // Already open in the first tab.
    const tre = `${at}/tre?n=1`, ask = async line => { await b.type(`${at}/uno#fondo`); const m = await b.menu(); await b.pick(line); await wait(500); return m.map(l => l.trim()); };
    const m = await ask(); check('an address open in another tab: it asks which one', m.join('|') === 'Vai alla scheda già aperta|Apri qui lo stesso', m); check('…and Esc changes nothing', (await b.tabs())[1].startsWith('*') && !!await b.page(tre), await b.tabs()); await b.key(0x1b, 0, bar);
    await ask(0); check('…the first goes to that tab', await b.tabsAre('*uno|tre'), await b.tabs()); await b.select(1); await wait(300);
    await ask(1); check('…the second opens it here too', await b.tabsAre('uno|*uno'), await b.tabs());
    await b.key('T', 1); await until(async () => (await b.tabs()).length === 3); await ask(0); check('…and an empty tab left behind is closed', await b.tabsAre('*uno|uno'), await b.tabs());
    // Its right click and its copying are its own to forbid, until asked for.
    await b.type(`${at}/chiusa`); p = await b.talk(await b.page(`${at}/chiusa`)); await wait(400);
    const free = () => p.run(`(()=>{const go=(k,e)=>document.querySelector('#p').dispatchEvent(e??new Event(k,{bubbles:true,cancelable:true}));return [go('contextmenu'),go('copy'),go('paste'),getComputedStyle(document.querySelector('#p')).userSelect]})()`);
    const before = await free(); await b.post(0x111, 123); await wait(500); const after = await free();
    check('a page that forbids the right click and copying is freed when asked', JSON.stringify([before, after]) === '[[false,false,false,"none"],[true,true,true,"text"]]', [before, after]);
    check('…and what else it hears, it can still refuse', await p.run(`(()=>{addEventListener('submit',e=>e.preventDefault());return dispatchEvent(new Event('submit',{cancelable:true}))})()`) === false); p.close();
    // One film in the page, one in a frame of another site.
    await b.type(`${at}/film`); p = await b.talk(await b.page(`${at}/film`)); const inner = await b.talk(await until(async () => (await b.targets('iframe')).find(t => t.url.includes('/comodo/dentro'))));
    await until(async () => await p.run('!v.paused&&v.readyState>1') && await inner.run('!v.paused&&v.readyState>1')); const pace = async () => [await p.run('v.playbackRate'), await inner.run('v.playbackRate')].join();
    await b.key(0xbe, 3); check('Ctrl+Maiusc+. plays faster, in a frame of another site too', await until(async () => await pace() === '1.25,1.25', 3000), await pace()); check('…and says how much', await p.run(`document.querySelector('[role=status]')?.textContent`) === '1,25×');
    await b.key(0xbc, 3); await b.key(0xbc, 3); check('Ctrl+Maiusc+, slower', await until(async () => await pace() === '0.75,0.75', 3000), await pace()); for (let i = 0; i < 12; i++) await b.key(0xbe, 3); check('…never past 4', await until(async () => await pace() === '4,4', 3000), await pace());
    await wait(1200); check('…and nothing is left on the page', await p.run(`document.querySelector('[role=status]')`) === null); inner.close(); p.close(); await b.stop();
    // Gone: nothing leaves before the press. The archive leads nowhere here.
    b.fresh('sparita'); const far = `http://giornale.example:${port}/comodo`; await b.start([`${base}/a`], { flags: '--host-resolver-rules="MAP giornale.example 127.0.0.1, MAP web.archive.org ~NOTFOUND"' }); await b.tabsAre('*a'); await wait(500);
    await b.type(`${at}/sparita`); await b.page(`${at}/sparita`); await wait(700); check('a page missing on this computer offers nothing', !await b.has('Cerca una copia salvata'));
    await b.type(`${far}/sparita`); check('a page that is gone says so, with where a copy may be', await b.says('Questa pagina non c') && await b.has('Cerca una copia salvata')); check('…and stays where it is', (await b.bar()).startsWith('http://giornale.example'), await b.bar());
    await b.invoke('Cerca una copia salvata'); check('…the button asks the archive', await until(async () => (await b.bar()).startsWith(`web.archive.org/web/2/${far}/sparita`), 6000), await b.bar());
    await b.type(`${far}/uno`); await b.page(`${far}/uno`); await wait(500); check('…and the next page takes the line away', !await b.has('Cerca una copia salvata')); await b.stop();
  },
  async leave() {
    await b.start([`${base}/a`, `${base}/modulo`, `${base}/c`]); await b.select(1); await until(async () => (await b.tabs())[1] === '*modulo');
    const p = await b.talk(await b.page(`${base}/modulo`)); await p.click('#t'); await p.send('Input.insertText', { text: 'a mano' });
    await b.tabMenu(0, 'Chiudi le altre'); let asks = await b.box(7); await wait(500);
    check('"Chiudi le altre" asks when one has unsaved work', asks.includes('modifiche non salvate'), asks);
    check('…and "No" keeps every tab, on the one that asked', (await b.tabs()).length === 3 && (await b.tabs())[1] === '*modulo' && await p.run(`document.querySelector('#t').value`) === 'a mano', await b.tabs());
    await b.tabMenu(0, 'Chiudi le altre'); asks = await b.box(6); check('…while "Sì" closes them', asks && await b.tabsAre('*a'), await b.tabs());
    p.close(); check('the window then closes without asking', await b.stop() === 0, b.app.exitCode);
  },

  async zoom() {
    const ratio = u => b.on(u, 'Math.round(devicePixelRatio*100)');
    await b.start([`${base}/a`]); await b.page(`${base}/a`); await wait(500); const plain = await ratio(`${base}/a`);
    const at = async (u, z) => until(async () => Math.abs(await ratio(u) - plain * z) < 3, 6000);
    await b.key(0xbb, 1); await b.key(0xbb, 1); check('Ctrl++ twice makes it 125%', await at(`${base}/a`, 1.25) && b.json('zoom.json')['127.0.0.1'] === 125, await ratio(`${base}/a`));
    await b.type(`${base}/b`, 4); check('another tab of the same site has it too', await at(`${base}/b`, 1.25), await ratio(`${base}/b`));
    await b.type(`${other}/c`, 4); check('another site does not', await at(`${other}/c`, 1), await ratio(`${other}/c`));
    await b.key(0xbd, 1); check('Ctrl+- on that one is its own', await at(`${other}/c`, 0.9), b.json('zoom.json'));
    await b.select(1); await until(async () => (await b.tabs())[1] === '*b'); await b.key('0', 1);
    check('Ctrl+0 brings the site back', await at(`${base}/b`, 1) && !('127.0.0.1' in b.json('zoom.json')), b.json('zoom.json'));
    await b.select(0); check('…in its other tab as well, once seen', await at(`${base}/a`, 1), await ratio(`${base}/a`));
    await b.key(0xbb, 1); await at(`${base}/a`, 1.1); await wait(1800); await b.stop();
    await b.start(); check('after a restart the site has its zoom', await at(`${base}/a`, 1.1), await ratio(`${base}/a`));
    check('…and the bar says so', await b.has('Ingrandimento di questo sito 110%: torna al 100%'));
    await b.select(2); check('…and so does the other site', await at(`${other}/c`, 0.9), await ratio(`${other}/c`));
    await b.on(`${other}/c`, `location='${base}/d'`); check('the same tab takes the zoom of the site it goes to', await at(`${base}/d`, 1.1), await ratio(`${base}/d`));
    await b.stop();
  },

  async links() {
    mkdirSync(join(b.data, 'profili/Principale'), { recursive: true }); writeFileSync(b.file('impostazioni.json'), '{"import_seen":true}'); writeFileSync(b.file('history.jsonl'), JSON.stringify({ url: 'https://wqxsito.example/', title: 'uno', at: 1 }) + '\n');
    await b.start([`${base}/a`]); await b.page(`${base}/a`); await until(async () => (await b.tabs())[0] === '*a');
    await b.type(`${base}/b`, 4); check('Alt+Invio opens beside, and shows it', await b.tabsAre('a|*b'), await b.tabs());
    const p = await b.talk(await b.page(`${base}/b`)), count = n => until(async () => (await b.tabs()).filter(t => t.replace('*', '') === 'arrivo').length === n);
    await p.click('#l', 'left', 2); check('Ctrl+click opens the link in a tab', await count(1) && await b.page(`${base}/b`), await b.tabs());
    await b.select(1); await p.click('#l', 'middle'); check('the wheel button too', await count(2) && await b.page(`${base}/b`), await b.tabs());
    check('…after the one opened before, beside their page', (await b.tabs()).join('|').replace('*', '') === 'a|b|arrivo|arrivo', await b.tabs());
    p.close();

    const room = Number(await b.ps(`[string][H]::SendMessage([IntPtr]${await b.edit()}, 0xD5, [IntPtr]::Zero, [IntPtr]::Zero)`)); check('a long address is not cut when it is pasted', room > 1e6, room);
    // The clipboard is the user's own: touched only when plain text is all there is to put back.
    const was = await b.ps(`$f = @([Windows.Forms.Clipboard]::GetDataObject().GetFormats($false)); if ($f | ? { $_ -notin 'UnicodeText','Text','OEMText','Locale','System.String' }) { 'NO' } else { 'T' + [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes([Windows.Forms.Clipboard]::GetText())) }`);
    if (!/^T/.test(was)) return console.log('--   "Incolla e vai" not tried: the clipboard holds more than text'), void await b.stop();
    // Kept out of Windows' clipboard history.
    const put = text => b.ps(`$t = [Text.Encoding]::Unicode.GetString([Convert]::FromBase64String('${text}')); if ($t) { $d = New-Object Windows.Forms.DataObject; $d.SetText($t); $d.SetData('ExcludeClipboardContentFromMonitorProcessing', (New-Object IO.MemoryStream (,[byte[]](0,0,0,0)))); [Windows.Forms.Clipboard]::SetDataObject($d, $true) } else { [Windows.Forms.Clipboard]::Clear() }`);
    const go = async url => { await put(Buffer.from(url, 'utf16le').toString('base64')); await b.post(0x7b, 0, -1, await b.edit()); const m = await b.menu(); await b.pick(m.indexOf(' Incolla e vai')); return m; };
    try {
      await b.select(0); const m = await go(`${base}/incollata`);
      check('"Incolla e vai" goes to the copied address', await until(async () => (await b.tabs())[0] === '*incollata'), [m, await b.tabs()]);
      longest = 0; await go(`${base}/l?${'x'.repeat(50000)}`); await until(() => longest);
      check('…whole, even with 50000 letters', longest === 50003, longest);
      await b.letters(''); await go('wqx'); const led = await until(async () => { const t = await b.bar(); return /^(www\.google|consent\.google|wqxsito|https?:)/.test(t) && t; }, 8000);
      check('…and a word as it is, not as the site it begins', led && led.includes('google.') && !led.includes('wqxsito'), led || await b.bar());
    } finally { await put(was.slice(1)); }
    await b.stop();
  },

  async media() {
    await b.start([`${base}/a`]); await b.page(`${base}/a`);
    for (const n of 'bcd') { await b.type(`${base}/${n}`); await until(async () => (await b.tabs())[0] === `*${n}`); }
    const now = t => until(async () => (await b.tabs())[0] === `*${t}`, 6000), app = n => b.post(0x319, 0, n << 16);
    await app(1); check('the mouse\'s back button', await now('c'), await b.tabs()); await app(2); check('…and forward', await now('d'), await b.tabs());
    await b.post(0x100, 0xa6, 1); await b.post(0x101, 0xa6, 1); await now('c'); await wait(700); check('the keyboard\'s back key goes back once', await now('c'), await b.tabs());
    await b.post(0x100, 0xa7, 1); await b.post(0x101, 0xa7, 1); check('…and its forward key', await now('d'), await b.tabs());
    await b.on(`${base}/d`, 'window.mark=1'); await app(3); check('reload', await until(() => b.on(`${base}/d`, 'window.mark===undefined')));
    await app(6); check('favourites', await b.page('hasty://preferiti/'));
    await b.stop();
  },

  async access() {
    // The engine draws this dialog, in the language of Windows: its fields and buttons are taken by place.
    const fields = () => until(async () => await b.ps(`@(Kind ${b.h} Edit | ? { $_.Current.ClassName -eq 'Textfield' }).Count`) === '2');
    const fill = async (...words) => { for (const [i, w] of words.entries()) await b.ps(`@(Kind ${b.h} Edit | ? { $_.Current.ClassName -eq 'Textfield' })[${i}].GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue('${w}')`); await press(0); };
    const press = i => b.ps(`@(Kind ${b.h} Button | ? { $_.Current.ClassName -eq 'MdTextButton' })[${i}].GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()`);
    await b.start([`${base}/a`]); await b.tabsAre('*a'); await wait(500); await b.type(`${base}/chiave`);
    check('a site with a password asks for it', await fields()); await press(1);
    check('"Annulla" shows what the site says without it', await until(() => b.on(`${base}/chiave`, `document.body.innerText==='chiuso'`)));
    await b.key(0x74); await fields(); await fill('anna', 'sbagliata'); await wait(700); check('a wrong password asks again', await fields());
    await fill('anna', 'segreta'); check('the right one opens the page', await b.tabsAre('*chiave'), await b.tabs());
    await b.type(`${base}/chiave?2`); check('…and the next page does not ask', await b.page(`${base}/chiave?2`) && await b.tabsAre('*chiave'), await b.tabs());
    await b.stop();
  },

  async print() {
    await b.start([`${base}/stampa`]); await b.page(`${base}/stampa`); await wait(500);
    const p = await b.talk(await b.page(`${base}/stampa`)), pdf = Buffer.from((await p.send('Page.printToPDF')).data ?? '', 'base64'); p.close();
    check('the page becomes a PDF', pdf.subarray(0, 5).toString() === '%PDF-' && pdf.length > 1000, pdf.length);
    // The menu's own line. Printing or saving from here goes through dialogs of Windows, so it stops at the preview.
    await b.post(0x111, 116); check('"Stampa…" opens the preview with the page in it', await b.page('edge://print') && await until(async () => (await b.targets('iframe')).some(t => t.url.endsWith('/print.pdf'))));
    check('…and closing it gives the page back', await until(async () => { await b.invoke('Annulla'); await wait(500); return (await b.targets()).length === 1; }) && await b.tabsAre('*stampa'), await b.tabs()); await b.stop();
  },

  async download() {
    const out = join(b.data, 'scaricati'); mkdirSync(out, { recursive: true });
    // The folder is set in the engine's own file: set through the debug port, the engine would take the
    // downloads away from the program that holds it, and Hasty would hear of none.
    await b.start([`${base}/a`]); await b.page(`${base}/a`); await wait(1500); await b.stop();
    const kept = join(b.data, 'motore/EBWebView/WV2Profile_principale/Preferences'), prefs = JSON.parse(readFileSync(kept));
    writeFileSync(kept, JSON.stringify({ ...prefs, download: { ...prefs.download, default_directory: out } }));
    await b.start(); await b.page(`${base}/a`); await wait(500);
    await b.type(`${base}/big`); const got = await until(() => readFileSync(join(out, 'grande.bin')).length === big.length);
    check('the file on disk is the one on the site', got && sum(readFileSync(join(out, 'grande.bin'))) === sum(big), readdirSync(out));
    // With RustExplorer on the PC folders open there: here one that only writes down what it is asked.
    check('without RustExplorer nothing is offered', !await b.says('Scaricato: grande', 800));
    const place = join(b.root, 'altri/Programs/RustExplorer'), asked = join(place, 'asked.txt'), told = want => until(() => readFileSync(asked, 'utf8').trim() === want, 8000), heard = () => existsSync(asked) ? readFileSync(asked, 'utf8') : '';
    mkdirSync(place, { recursive: true }); await b.ps(`Add-Type -OutputType WindowsApplication -OutputAssembly '${join(place, 'rust-explorer.exe')}' -TypeDefinition 'class R { static void Main(string[] a) { System.IO.File.WriteAllText(System.AppDomain.CurrentDomain.BaseDirectory + "asked.txt", string.Join("|", a)); } }'`);
    await b.type(`${base}/big`); const twin = await until(() => readdirSync(out).find(f => f.startsWith('grande (') && f.endsWith('.bin')));
    check('a file saved is offered in RustExplorer', twin && await b.says(`Scaricato: ${twin}`) && await b.has('Apri in RustExplorer'), twin);
    await b.invoke('Apri in RustExplorer'); check('…which shows it picked in its folder', await told(`--select|${join(out, twin)}`), heard()); check('…and the line goes away', !await b.has('Apri in RustExplorer'));
    await b.key('T', 1); await wait(500); await b.key('J', 1); check('with no page open Ctrl+J opens the folder there too', await until(() => heard() && !heard().includes('--select'), 8000), heard()); await b.key('W', 1); await wait(500);
    await b.type(`${base}/slow`); await until(() => drip); await wait(700);
    await b.close(); let asks = await b.box(7); await wait(700);
    check('closing during a download asks first', asks.startsWith('C\'è un download in corso'), asks); check('…and "No" keeps the window', b.app.exitCode === null);
    drip(); drip = null; await until(() => readFileSync(join(out, 'lento.bin')).length === big.length);
    check('…and the download ends whole', sum(readFileSync(join(out, 'lento.bin'))) === sum(big), readdirSync(out));
    await b.type(`${base}/slow`); await until(() => drip); await wait(700); await b.close(); asks = await b.box(6);
    check('"Sì" closes it', asks && await until(() => b.app.exitCode === 0, 10000), asks); drip(); await b.gone();
    await b.start(); check('the browser starts again with its page', await b.page(`${base}/a`) && await b.tabsAre('*a'), await b.tabs());
    await wait(500); await b.close(); check('…and a download cut short does not hold it any more', await until(() => b.app.exitCode === 0, 8000)); await b.gone();
  },

  // Back and Forward show the page as it was left, not one loaded again.
  async back() {
    b.fresh('indietro'); const fast = () => { mkdirSync(join(b.data, 'profili/Principale'), { recursive: true }); writeFileSync(b.file('impostazioni.json'), '{"import_seen":true,"mode":2}'); }; fast(); const at = async () => { const p = await b.talk(await b.page('http')); const r = await p.run(`[location.pathname,window.mark??0,Math.round(devicePixelRatio*100),Math.round(scrollY),document.querySelector('#t').value]`); p.close(); return JSON.stringify(r); };
    await b.start([`${base}/uno`]); let p = await b.talk(await b.page(`${base}/uno`)); await wait(500); const plain = Math.round(await p.run('devicePixelRatio') * 100), big = Math.round(plain * 1.1);
    await b.key(0xbb, 1); await until(async () => await p.run('devicePixelRatio') * 100 > plain);
    await p.click('#t'); await p.send('Input.insertText', { text: 'a mano' }); await p.run(`window.mark=7;document.body.style.height='4000px';scrollTo(0,900)`); p.close();
    await b.type(`${other}/due`); await b.tabsAre('*due'); await wait(500); check('another site has its own size', await at() === JSON.stringify(['/due', 0, plain, 0, '']), await at());
    const step = async (n, name) => { const q = await b.talk(await b.page('http')); q.run(`history.go(${n})`); await b.tabsAre(`*${name}`); await wait(400); q.close(); };
    await step(-1, 'uno'); check('going back brings the page as it was left, with its size', await at() === JSON.stringify(['/uno', 7, big, 900, 'a mano']), await at());
    check('…and its address', await b.bar() === `${base}/uno`, await b.bar());
    await step(1, 'due'); check('…and forward the other', await at() === JSON.stringify(['/due', 0, plain, 0, '']), await at());
    await step(-1, 'uno'); p = await b.talk(await b.page(base)); await p.run('scrollTo(0,0)'); await wait(200); await p.click('#l'); check('a page brought back still works', await b.tabsAre('*arrivo'), await b.tabs()); p.close();
    // Hasty's own pages are always made anew.
    await b.type('hasty://cronologia/'); await b.tabsAre('*Cronologia'); await b.type(`${base}/nuova`); await b.tabsAre('*nuova'); await wait(500);
    p = await b.talk(await b.page(base)); p.run('history.back()'); await b.tabsAre('*Cronologia'); p.close(); check('the history gone back to knows the last page', await until(() => b.on('hasty://', `document.body.innerText.includes('nuova')`), 4000)); await b.stop();
  },
  async rest() {
    // Two seconds stand for a minute: asleep after 5, unloaded after 15 (5 if the memory is nearly full).
    await b.start(['--minute=2', `${base}/ferma`, `${base}/scritta`, `${base}/suona`, `${base}/davanti`]);
    for (const i of [0, 1, 2]) { await b.select(i); await until(async () => (await b.tabs())[i][0] === '*' && !(await b.tabs())[i].includes(':')); }
    await b.write(`${base}/scritta`, 'a mano');
    // 20 Hz and very low: the engine hears it, people do not.
    await b.on(`${base}/suona`, `{const c=new AudioContext,o=c.createOscillator(),g=c.createGain();o.frequency.value=20;g.gain.value=.05;o.connect(g).connect(c.destination);o.start();c.resume()}`, true);
    const heard = await until(async () => (await b.tabs())[2].includes('audio attivo')); check('a tab that plays says so', heard, await b.tabs());
    await b.select(3); await until(async () => (await b.tabs())[3][0] === '*');
    const seen = new Set(), t0 = Date.now(); let slept, unloaded;
    while (Date.now() - t0 < 75000 && !unloaded) {
      await b.post(0x113, 2); const [still] = await b.tabs(), open = (await b.targets()).some(t => t.url === `${base}/ferma`);
      if (still.endsWith(', sospesa') && open) slept ??= Date.now() - t0;
      if (!open) unloaded = Date.now() - t0;
      await wait(500);
    }
    check('a tab left alone is suspended first', slept, slept); check('…and then unloaded', unloaded > slept, [slept, unloaded]); console.log(`     suspended after ${slept} ms, unloaded after ${unloaded} ms`);
    await wait(15000); await b.post(0x113, 2); await wait(500); const left = (await b.targets()).map(t => t.url.split('/').pop());
    check('the tab with typed text is still loaded', left.includes('scritta'), left); check('the tab that plays is too, and awake', left.includes('suona') && (await b.tabs())[2] === 'suona, audio attivo', await b.tabs());
    check('the tab in front never rests', (await b.tabs())[3] === '*davanti' && left.includes('davanti'), await b.tabs());
    await b.select(1); await wait(500); check('the typed text is there on coming back', await b.on(`${base}/scritta`, `document.querySelector('#t').value`) === 'a mano');
    await b.select(0); check('the unloaded tab loads again when opened', await b.page(`${base}/ferma`) && (await until(async () => (await b.tabs())[0] === '*ferma')), await b.tabs());
    await b.stop();
  },

  async keeps() {
    // One second stands for a minute. The engine itself would suspend every one of these.
    const page = {
      riempita: `<input type=radio name=r id=r1><input type=radio name=r checked><select id=s><option>a<option>b</select><input value="" id=q><iframe src="${other}/cornice" width=300 height=100></iframe><button id=l style="font-size:40px">tocca</button><script>r1.checked=true;s.selectedIndex=1;q.value='messo dalla pagina'</script>`,
      dentro: `<iframe src="${other}/cornice" width=300 height=100></iframe>`, fondo: `<iframe srcdoc='<iframe src="${other}/cornice" width=250 height=90></iframe>' width=300 height=150></iframe>`,
      cornice: '<body style="margin:0"><input id=t style="width:200px;height:60px">', avvisa: '<button id=l style="font-size:40px">disegna</button><script>addEventListener("beforeunload",e=>e.preventDefault())</script>', video: '<canvas id=c></canvas><video id=v muted></video>',
    };
    const say = site.listeners('request')[0]; site.removeAllListeners('request');
    site.on('request', (q, a) => { const n = q.url.slice(1);
      if (n === 'foglio') { a.setHeader('content-type', 'application/pdf'); return a.end(pdf()); }
      if (!page[n]) return say(q, a); a.setHeader('content-type', 'text/html'); a.end(`<!DOCTYPE html><title>${n}</title>${page[n]}`); });
    const get = (what, how) => `navigator.mediaDevices.${what}(${how}).then(s=>{window.s=s;return s.getTracks().length})`;
    const media = {
      microfono: get('getUserMedia', '{audio:true}'), camera: get('getUserMedia', '{video:true}'), schermo: get('getDisplayMedia', '{video:true}'),
      chiamata: `(async()=>{const a=new RTCPeerConnection,b=new RTCPeerConnection;a.onicecandidate=e=>e.candidate&&b.addIceCandidate(e.candidate);b.onicecandidate=e=>e.candidate&&a.addIceCandidate(e.candidate);window.d=a.createDataChannel('x');await a.setLocalDescription(await a.createOffer());await b.setRemoteDescription(a.localDescription);await b.setLocalDescription(await b.createAnswer());await a.setRemoteDescription(b.localDescription);window.k=[a,b];await new Promise(r=>setTimeout(r,800));return a.connectionState})()`,
    };
    const names = ['vuota', 'riempita', 'dentro', 'fondo', 'avvisa', 'tornata', 'foglio', ...Object.keys(media), 'video', 'davanti'];
    await b.start([], { flags: '--use-fake-device-for-media-stream --use-fake-ui-for-media-stream --auto-select-desktop-capture-source=Hasty' }); await wait(1500);
    // On localhost, where a page may ask for a microphone; the frames are then the other site's.
    const local = n => `${other}/${n}`, far = n => n === 'dentro' || n === 'fondo' || n === 'riempita' ? `${base}/${n}` : local(n);
    for (const [i, n] of names.entries()) {
      if (i) { await b.key('T', 1); await wait(250); }
      await b.type(far(n)); await b.page(far(n)); await wait(500);
      if (n === 'riempita' || n === 'avvisa') { const p = await b.talk(await b.page(far(n))); await p.click('#l'); p.close(); }
      if (n === 'dentro' || n === 'fondo') { const p = await b.talk(await b.page(far(n))); for (const type of ['mousePressed', 'mouseReleased']) await p.send('Input.dispatchMouseEvent', { type, x: 60, y: 50, button: 'left', clickCount: 1 }); await wait(200); for (const k of 'ciao') await p.send('Input.dispatchKeyEvent', { type: 'char', text: k }); p.close(); }
      if (n === 'tornata') { await b.write(local(n), 'resta'); await b.on(local(n), `location.href='/altrove'`, true); await b.page(local('altrove')); await wait(300); await b.key(0x25, 4); await b.page(local(n)); await wait(500); console.log('     after going away and back the field holds:', await b.on(local(n), `document.querySelector('#t').value`)); }
      if (media[n]) { const got = await b.on(local(n), media[n], true); check(`(${n} is in use)`, got === 1 || got === 'connected', got); }
      if (n === 'video') check('(video is in its own window)', await b.on(local(n), `(async()=>{const x=c.getContext('2d');setInterval(()=>x.fillRect(Math.random()*99,0,9,9),100);v.srcObject=c.captureStream(10);await v.play();await v.requestPictureInPicture();return 1})()`, true) === 1);
    }
    await b.post(0x111, 118); await wait(3000);
    const now = await b.tabs(), rests = n => now[names.indexOf(n)].endsWith(', sospesa');
    for (const n of ['vuota', 'riempita', 'dentro', 'avvisa', 'tornata']) check(`${n}: suspended when asked`, rests(n), now);
    for (const n of [...Object.keys(media), 'video']) check(`${n}: never suspended while in use`, !rests(n), now);
    await b.close(); await b.box(6); await until(() => b.app.exitCode !== null, 10000); await b.gone();
    // The same tabs would take a quarter of an hour: here the minutes are seconds.
    await b.start(['--minute=1'], { data: join(b.root, 'svelti') }); await wait(1500);
    const quick = ['vuota', 'riempita', 'dentro', 'fondo', 'avvisa', 'tornata', 'foglio', 'davanti'];
    for (const [i, n] of quick.entries()) {
      if (i) { await b.key('T', 1); await wait(250); }
      await b.type(far(n)); await b.page(far(n)); await wait(400);
      if (n === 'riempita' || n === 'avvisa') { const p = await b.talk(await b.page(far(n))); await p.click('#l'); p.close(); }
      if (n === 'dentro' || n === 'fondo') { const p = await b.talk(await b.page(far(n))); for (const type of ['mousePressed', 'mouseReleased']) await p.send('Input.dispatchMouseEvent', { type, x: 60, y: 50, button: 'left', clickCount: 1 }); await wait(200); for (const k of 'ciao') await p.send('Input.dispatchKeyEvent', { type: 'char', text: k }); p.close(); }
      if (n === 'tornata') { await b.write(local(n), 'resta'); await b.on(local(n), `location.href='/altrove'`, true); await b.page(local('altrove')); await wait(300); await b.key(0x25, 4); await b.page(local(n)); await wait(500); console.log('     after going away and back the field holds:', await b.on(local(n), `document.querySelector('#t').value`)); }
    }
    for (let i = 0; i < 24; i++) { await b.post(0x113, 2); await wait(1000); }
    const left = (await b.targets()).map(t => t.url.split('/').pop());
    check('a page nobody touched is unloaded', !left.includes('vuota'), left);
    check('one that fills its own fields is unloaded too, even after a click', !left.includes('riempita'), left);
    for (const [n, why] of [['dentro', "text written in another site's frame"], ['fondo', 'text written in a frame inside a frame'], ['avvisa', 'a page that would warn before being left'], ['tornata', 'text written, left and come back to'], ['foglio', 'a PDF']]) check(`${why} is kept`, left.includes(n), left);
    await b.close(); await b.box(6); await until(() => b.app.exitCode !== null, 10000); await b.gone(); site.removeAllListeners('request'); site.on('request', say);
  },

  async returns() {
    const say = site.listeners('request')[0]; site.removeAllListeners('request');
    site.on('request', (q, a) => { if (!q.url.startsWith('/passo')) return say(q, a); const n = Number(q.url[6]); a.setHeader('content-type', 'text/html');
      a.end(`<!DOCTYPE html><title>passo${n}</title><a id=l href="/passo${n + 1}" style="font-size:40px">avanti</a><script>setTimeout(()=>{for(let i=0;i<300;i++)document.body.append(Object.assign(document.createElement('p'),{textContent:'riga '+i}))},300)</script>`); });
    const all = async () => (await b.targets()).map(t => t.url).join(' ') + ' / ' + (await b.tabs()).join(' ');
    const at = n => `${base}/passo${n}`, where = async () => (await b.targets()).map(t => t.url).find(u => u.includes('/passo'));
    const goes = async n => await until(async () => await where() === at(n), 5000);
    await b.start(['--minute=1']); await wait(1500); await b.type(at(1)); await b.page(at(1)); await wait(500);
    for (const n of [1, 2, 3]) { const p = await b.talk(await b.page(at(n))); await p.click('#l'); p.close(); await goes(n + 1); await wait(500); }
    await b.key(0x25, 4); check('Alt+Left goes back a step', await goes(3), await where()); await wait(700);
    await b.on(at(3), 'scrollTo(0,2345)');
    await b.key('T', 1); await wait(250); await b.type(`${base}/davanti`);
    const out = await until(async () => { await b.post(0x113, 2); return !await where(); }, 40000); check('the tab is unloaded', out, await where());
    const t0 = Date.now(); await b.select(0); check('it comes back to the same page', await goes(3), await where());
    const y = await until(async () => { const y = await b.on(at(3), 'scrollY'); return y > 2300 && y; }, 8000); check('…to the same point of it', y === 2345, y); console.log(`     back at its place after ${Date.now() - t0} ms`);
    await b.key(0x27, 4); check('forward still leads where it did', await goes(4), await where()); await wait(700);
    for (const n of [3, 2, 1]) { await b.key(0x25, 4); check(`…and back again to page ${n}`, await goes(n), await where()); await wait(700); }
    const start = async () => (await b.targets()).some(t => t.url === 'hasty://benvenuto/');
    await b.key(0x25, 4); check('…and to the first of all, one of our own', await until(start, 5000), await all()); await wait(700);
    await b.key(0x25, 4); await wait(700); check('…and no further than that', await start(), await all());
    for (const n of [1, 2]) { await b.key(0x27, 4); check(`forward again to page ${n}`, await goes(n), await all()); await wait(700); }
    { const p = await b.talk(await b.page(at(2))); await p.run(`document.querySelector('#l').href='/passo7'`); await p.click('#l'); p.close(); } await goes(7); await wait(700);
    await b.key(0x27, 4); await wait(900); check('a new page has nothing ahead of it', await where() === at(7), await where());
    await b.key(0x25, 4); check('…and the old one behind', await goes(2), await where());
    await b.stop(); site.removeAllListeners('request'); site.on('request', say);
  },

  async passwords() {
    b.fresh('chiavi');
    const say = site.listeners('request')[0], form = (extra = '') => `<form action="/dentro"><input name=email type=email id=u><input type=password id=p>${extra}<button id=go>Entra</button></form>`; site.removeAllListeners('request');
    const page = {
      entra: form(), dentro: 'benvenuto', sbagliata: form().replace('/dentro', '/sbagliata'), iscriviti: '<form action="/dentro"><input id=u type=text autocomplete=username><input type=password id=p autocomplete=new-password><input type=password id=p2 autocomplete=new-password><button id=go>Crea</button></form>',
      nome: '<form action="/chiave2"><input id=u name=identifier><button id=go>Avanti</button></form>', chiave2: '<form action="/dentro"><input type=password id=p><button id=go>Entra</button></form>',
      app: '<div id=box><input id=u type=text><input type=password id=p><button id=go type=button onclick="setTimeout(()=>box.remove(),200)">Entra</button></div>', cornice: `<iframe src="${other}/entra" width=600 height=200></iframe>`, notizie: '<input type=email name=email id=u placeholder="iscriviti">',
    };
    site.on('request', (q, a) => { const n = q.url.slice(1).split('?')[0]; if (!page[n]) return say(q, a); a.setHeader('content-type', 'text/html'); a.end(`<!DOCTYPE html><title>${n}</title>${page[n]}`); });
    const at = n => `${base}/${n}`, file = () => existsSync(b.file('password.dat')) ? readFileSync(b.file('password.dat')) : Buffer.alloc(0);
    // The page of last time puts its own address in a field nobody has clicked: nothing is typed before it has.
    const again = async () => { await b.start(); await until(async () => (await b.targets()).some(t => /^h/.test(t.url))); await wait(700); };
    const go = async (n, where = base) => { await b.type(`${where}/${n}`); const p = await b.talk(await b.page(`${where}/${n}`)); await wait(700); return p; };
    const write = async (p, css, words) => { await p.click(css); await wait(100); await p.run(`document.querySelector('${css}').select()`); await p.send('Input.insertText', { text: words }); };
    const enter = async (p, u, w) => { if (u) await write(p, '#u', u); if (w) await write(p, '#p', w); await p.click('#go'); await wait(200); };
    const has = p => p.run(`[document.querySelector('#u')?.value??null,document.querySelector('#p')?.value??null]`), none = async () => await b.asks(-1, 2500) === '';
    await b.start(); await wait(2500);

    let p = await go('entra'); check('an empty login stays empty', String(await has(p)) === ',', await has(p));
    await enter(p, 'anna@prova.it', 'prima-segreta'); p.close(); let said = await b.asks(0);
    check('a login that went through is offered for saving', said.includes('Salvare la password di http://127.0.0.1') && said.includes('anna@prova.it') && !said.includes('segreta'), said);
    check('…and is closed on disk', await until(() => file().length > 50) && !file().includes('prima-segreta') && !file().includes('anna@prova.it'), file().length);
    p = await go('entra'); check('…then written by itself', String(await has(p)) === 'anna@prova.it,prima-segreta', await has(p));
    await p.click('#go'); p.close(); check('the same password is not offered again', await none());
    p = await go('sbagliata'); await enter(p, 'bruno@prova.it', 'errata'); p.close(); check('a refused one is not offered', await none());
    p = await go('entra'); await enter(p, 'anna@prova.it', 'seconda-segreta'); p.close(); said = await b.asks(0); check('a changed one is offered as such', said.includes('Aggiornare'), said); await wait(500);
    p = await go('entra'); check('…and takes the place of the old', String(await has(p)) === 'anna@prova.it,seconda-segreta', await has(p)); p.close();
    p = await go('app'); await wait(300); await enter(p, 'bruno', 'di-bruno'); p.close(); said = await b.asks(0); check('a page that never reloads is seen too', said.includes('bruno'), said); await wait(500);
    p = await go('entra'); check('of two, the last used goes in', String(await has(p)) === 'bruno,di-bruno', await has(p));
    await p.click('#u'); let names = await b.menu(); check('a click lets one choose', names.map(n => n.trim()).join() === 'bruno,anna@prova.it', names); await b.pick(1); await wait(500);
    check('…and the other goes in', String(await has(p)) === 'anna@prova.it,seconda-segreta', await has(p)); p.close();
    p = await go('iscriviti'); check('a new account is not filled', !(await has(p))[1], await has(p)); p.close();
    p = await go('notizie'); check('nor a newsletter', (await has(p))[0] === '', await has(p)); p.close();
    p = await go('nome'); await enter(p, 'carla'); p.close(); p = await b.talk(await b.page(at('chiave2'))); await wait(700); await write(p, '#p', 'di-carla'); await p.click('#go'); p.close(); said = await b.asks(0);
    check('a login in two pages keeps its name', said.includes('carla'), said); await wait(400);
    p = await go('entra', other); check('another site gets nothing', String(await has(p)) === ',', await has(p)); await enter(p, 'dario@prova.it', 'x-dario'); p.close(); said = await b.asks(2); check('a site can be left out for good', said.includes('Mai per questo sito'), said); await wait(400);
    p = await go('entra', other); await enter(p, 'dario@prova.it', 'x-dario'); p.close(); check('…and it is', await none());
    await go('dentro').then(p => p.close()); p = await b.talk(await b.page(at('dentro'))); await p.run(`window.got=[];chrome.webview.addEventListener('message',e=>got.push(e.data));for(const m of ['hasty:chiede {"u":""}','hasty:sceglie','{"a":"pw-open","v":"${base}\\nbruno"}','{"a":"pw-delete","v":"${base}\\nbruno"}'])chrome.webview.postMessage(m)`); await wait(900);
    if ((await b.top('#32768')) !== '0') await b.pick(); check('a page cannot ask for the list or change it', String(await p.run('got.length')) === '0', await p.run('got')); p.close();

    await b.type('hasty://password/'); p = await b.talk(await b.page('hasty://password/')); await wait(600); const click = css => p.run(`document.querySelector('${css}').click()`), list = () => p.run(`[...document.querySelectorAll('li')].filter(l=>!l.hidden).map(l=>l.querySelector('span').textContent).join()`);
    check('the list has them all and no password', await list() === 'anna@prova.it,bruno,carla' && !(await p.run('document.documentElement.outerHTML')).includes('segreta'), await list());
    await p.run(`{const q=document.querySelector('input[type=search]');q.value='bru';q.dispatchEvent(new Event('input'))}`); check('it can be searched', await list() === 'bruno', await list());
    await click('li:not([hidden]) button'); await wait(500); check('one opens, covered', await p.run(`[document.querySelector('dialog').open,document.querySelector('#pw-pass').type,document.querySelector('#pw-pass').value].join()`) === 'true,password,di-bruno');
    await click('#pw-show'); check('…and shows', await p.run(`document.querySelector('#pw-pass').type`) === 'text');
    await p.run(`document.querySelector('#pw-user').value='anna@prova.it'`); await click('dialog .main'); await wait(500); check('two with one name are refused', (await p.run(`document.querySelector('#pw-wrong').textContent`)).includes('già'), await p.run(`document.querySelector('#pw-wrong').textContent`));
    await p.run(`document.querySelector('#pw-user').value='bruna';document.querySelector('#pw-pass').value='cambiata'`); await click('dialog .main'); await wait(600); check('it can be changed', !(await p.run(`document.querySelector('dialog').open`)) && await p.run(`document.querySelector('#pw-pass').value`) === '', await list());
    await p.run(`{const q=document.querySelector('input[type=search]');q.value='';q.dispatchEvent(new Event('input'))}`); check('…in the list too', (await list()).includes('bruna'), await list());
    await p.run(`[...document.querySelectorAll('li')].find(l=>l.textContent.includes('carla')).querySelector('button').click()`); await wait(500); await click('#pw-out'); await wait(300); const still = await list(); await click('#pw-out'); await wait(600); check('it is deleted only when confirmed', still.includes('carla') && !(await list()).includes('carla'), [still, await list()]);
    await click('[data-a=pw-ask]'); await wait(700); check('a site left out can come back', !(await p.run(`document.querySelector('[data-a=pw-ask]')`)));
    p.close(); await b.stop(); await again(); p = await go('entra'); check('all of it is there after a restart', String(await has(p)) === 'bruna,cambiata', await has(p)); p.close(); await b.stop();
    await b.start(['--private']); p = await go('entra'); check('a private window fills…', String(await has(p)) === 'bruna,cambiata', await has(p)); await enter(p, 'zeta@prova.it', 'z-z-z'); p.close(); check('…but saves nothing', await none()); await b.stop();
    writeFileSync(b.file('password.dat'), 'rovinato'); await again(); await b.type('hasty://password/'); p = await b.talk(await b.page('hasty://password/')); await wait(600);
    check('a ruined file is said, and left alone', (await p.run('document.body.innerText')).includes('non si aprono') && file().toString() === 'rovinato'); p.close(); await b.stop();
    check('no password in any file of the profile', !readdirSync(join(b.data, 'profili/Principale')).some(f => /segreta|di-bruno|cambiata|di-carla/.test(readFileSync(b.file(f), 'latin1'))));
    site.removeAllListeners('request'); site.on('request', say);
  },

  async imports() {
    b.fresh('porta'); const others = join(b.root, 'altri');
    // A Chromium profile as those browsers write it: the key closed by Windows, each password by the key.
    const chromium = (path, logins, sealed = []) => { const key = randomBytes(32), dir = join(others, path, 'Default'); mkdirSync(dir, { recursive: true });
      const shut = execFileSync('powershell', ['-NoProfile', '-Command', `Add-Type -AssemblyName System.Security;[Convert]::ToBase64String([Security.Cryptography.ProtectedData]::Protect([Convert]::FromBase64String('${key.toString('base64')}'),$null,'CurrentUser'))`]).toString().trim();
      writeFileSync(join(others, path, 'Local State'), JSON.stringify({ os_crypt: { encrypted_key: Buffer.concat([Buffer.from('DPAPI'), Buffer.from(shut, 'base64')]).toString('base64') } }));
      const db = new DatabaseSync(join(dir, 'Login Data')); db.exec('CREATE TABLE logins(origin_url TEXT,username_value TEXT,password_value BLOB,date_created INTEGER,date_last_used INTEGER,blacklisted_by_user INTEGER,scheme INTEGER)'); const put = db.prepare('INSERT INTO logins VALUES(?,?,?,?,?,?,0)');
      for (const [url, user, pass, at] of logins) { const iv = randomBytes(12), c = createCipheriv('aes-256-gcm', key, iv); put.run(url, user, Buffer.concat([Buffer.from('v10'), iv, c.update(pass, 'utf8'), c.final(), c.getAuthTag()]), (11644473600 + at) * 1e6, 0, 0); }
      for (const url of sealed) put.run(url, 'x', Buffer.concat([Buffer.from('v20'), randomBytes(40)]), 1, 0, 0); put.run('https://mai.example/', '', Buffer.alloc(0), 1, 0, 1); db.close(); };
    chromium('Google/Chrome/User Data', [], ['https://uno.example/', 'https://due.example/']);
    chromium('Opera Software/Opera Stable', [['https://uno.example/login', 'àнна', 'p"à, ss€1', 5], ['https://www.due.example/', 'luca', 'vecchia', 1], ['https://due.example/', 'luca', 'nuova', 9], ['android://k@app/', 'x', 'y', 1]], ['https://tre.example/']);
    await b.start(); let p = await b.talk(await b.page('hasty://benvenuto/')); await wait(600);
    check('the first start has the button', await p.run(`document.querySelector('a[href="hasty://importa/"]').textContent`) === 'Importa password'); await p.run(`document.querySelector('a[href="hasty://importa/"]').click()`); await wait(900);
    const click = css => p.run(`document.querySelector('${css}').click()`), from = n => click(`.row [data-a=pw-import][data-v="${n}"]`), result = () => p.run(`document.querySelector('#result').hidden?'':document.querySelector('#result p').textContent`);
    const found = await p.run(`[...document.querySelectorAll('.row [data-a=pw-import]')].map(b=>(b.disabled?'-':'')+b.textContent)`); check('the browsers that are here can be pressed', String(found) === 'Importa da Google Chrome,Importa da Opera,-Importa da Mozilla Firefox,-Importa da Microsoft Edge,-Importa da Brave,Importa da CSV', found);
    await from('Google Chrome'); await wait(900); check('a browser that keeps them to itself: the three steps, and no password', await p.run(`document.querySelector('[data-guide="Google Chrome"]').hidden===false`) && !existsSync(b.file('password.dat')));
    await from('Opera'); let r = await until(result); check('one click brings the others', r?.startsWith('2 password importate su 3. 1 c\'era già.') && r.includes('1 è protetta da Opera'), r);
    const csv = join(b.root, 'esportate.csv'); writeFileSync(csv, 'name,url,username,password\r\nuno,https://uno.example/,àнна,"p""à, ss€1"\r\ndue,https://due.example/,luca,dal-csv\r\nquattro,https://quattro.example/a,marta,"con, virgola"\r\n');
    await p.run(`document.querySelector('#result').hidden=true`); await from(''); await b.file_for(csv); r = await b.box(6); check('a different password is asked about', r.includes('1 password importata è diversa'), r); await wait(600); r = await b.box(6); check('…then the file in the clear', r.includes('Eliminare il file CSV'), r);
    r = await until(result); check('a CSV comes in, without doubles', r?.startsWith('1 password importata su 3. 1 c\'era già. 1 sostituita.') && r.includes('File eliminato') && !existsSync(csv), r);
    await click('#skip'); await wait(900); check('the way on goes back to the welcome', !!(await b.page('hasty://benvenuto/', 3000))); p.close();
    await b.type('hasty://password/'); p = await b.talk(await b.page('hasty://password/')); await until(() => p.run(`document.querySelectorAll('li').length>=3`)); await wait(300); const rows = await p.run(`[...document.querySelectorAll('li')].map(l=>l.innerText.replace(/\\s+/g,' ').trim()).join('|')`); check('they are all in the list', rows === 'due.example luca Apri|quattro.example marta Apri|uno.example àнна Apri', rows);
    for (const [n, want] of [[0, 'dal-csv'], [1, 'con, virgola'], [2, 'p"à, ss€1']]) { await p.run(`document.querySelectorAll('li button')[${n}].click()`); let got; await until(async () => (got = await p.run(`document.querySelector('#pw-pass').value`)) === want, 5000); check(`…whole: ${n + 1}`, got === want, got); await click('[data-a=pw-close]'); }
    p.close(); await b.stop();
    // A profile already in use is offered it once.
    writeFileSync(b.file('history.jsonl'), '{"url":"https://a.it/","title":"a","at":1}\n'); const s = b.json('impostazioni.json'); s.import_seen = false; writeFileSync(b.file('impostazioni.json'), JSON.stringify(s)); writeFileSync(b.file('sessione.json'), '{"tabs":[]}');
    await b.start(); check('a profile in use is offered it once', !!(await b.page('hasty://importa/'))); await b.key('W', 1); await wait(600); await b.stop(); writeFileSync(b.file('sessione.json'), '{"tabs":[]}');
    await b.start(); check('…and only once', !(await b.page('hasty://importa/', 3000))); await b.stop();
  },

  async lists() {
    const stars = () => existsSync(b.file('preferiti.json')) ? b.json('preferiti.json').map(p => p.title).join('') : '';
    const visits = () => readFileSync(b.file('history.jsonl'), 'utf8').trim().split('\n').filter(Boolean).map(l => JSON.parse(l).title).join('');
    await b.start([`${base}/a`]); await b.page(`${base}/a`); await until(async () => (await b.tabs())[0] === '*a');
    await b.key('D', 1); check('Ctrl+D saves the page', await until(() => stars() === 'a') && await until(() => b.has('Togli dai preferiti')), stars());
    await b.key('D', 1); check('…and takes it out', await until(() => stars() === ''), stars()); await b.invoke('Salva nei preferiti'); check('the star saves it too', await until(() => stars() === 'a'), stars());
    await b.type(`${base}/${encodeURIComponent('Città & «b»')}`); await until(async () => (await b.tabs())[0] === '*Città & «b»'); await b.key('D', 1); await until(() => stars() === 'aCittà & «b»');
    check('the visits are written', visits() === 'aCittà & «b»', visits());

    await b.key('O', 3); let p = await b.talk(await b.page('hasty://preferiti/')); await wait(400);
    const file = join(b.data, 'fuori.html'), click = s => p.run(`document.querySelector('${s}').click()`), before = b.json('preferiti.json');
    // The dialogs are Windows' own: the name goes in their field, then their first button.
    const choose = async () => { const w = await until(async () => { const w = await b.top('#32770'); return w !== '0' && w; }); await wait(1500);
      await b.ps(`$e = $AE::FromHandle([IntPtr]${w}).FindAll('Descendants', $All) | ? { $_.Current.AutomationId -in '1001','1148' -and $_.Current.ClassName -eq 'Edit' } | select -First 1; [void][H]::SendMessage([IntPtr]$e.Current.NativeWindowHandle, 0xC, [IntPtr]::Zero, '${file}'); Start-Sleep -m 400; [void][H]::PostMessage([IntPtr]${w}, 0x111, [IntPtr]1, [IntPtr]::Zero)`); };
    await click('[data-a=export]'); await choose(); check('"Esporta" writes the file', await until(() => existsSync(file)) && await b.says('Preferiti salvati in'), readdirSync(b.data));
    for (const _ of before) { await click('[data-a=unstar]'); await wait(300); }
    check('taken out one by one', await until(() => stars() === ''), stars()); await click('#done button'); check('"Annulla" puts the last one back', await until(() => stars() === 'a'), stars());
    await click('[data-a=import]'); await choose(); check('"Importa" brings back the one missing', await b.says('Preferiti aggiunti: 1.') && b.json('preferiti.json').length === 2, stars());
    check('…with title, address and date unchanged', JSON.stringify([...b.json('preferiti.json')].sort((x, y) => x.title < y.title ? 1 : -1)) === JSON.stringify([...before].sort((x, y) => x.title < y.title ? 1 : -1)), [before, b.json('preferiti.json')]);
    p.close();

    await b.key('H', 1); p = await b.talk(await b.page('hasty://cronologia/')); await wait(400);
    check('the history lists them, newest first', await p.run(`[...document.querySelectorAll('li a')].map(a=>a.textContent).join('')`) === 'Città & «b»a', await p.run('document.body.innerText'));
    await click('[data-a=forget]'); check('one can be taken out', await until(() => visits() === 'a'), visits()); await click('#done button'); check('…and put back', await until(() => visits() === 'aCittà & «b»'), visits());
    await click('[data-a=clear-history]'); await wait(300); check('clearing asks first', visits() !== ''); await wait(300); await click('[data-a=clear-history]'); check('…then clears', await until(() => visits() === ''), visits());

    const set = (k, v) => p.run(`{const c=document.querySelector('#${k}');c[c.type==='checkbox'?'checked':'value']=${JSON.stringify(v)};c.dispatchEvent(new Event('change',{bubbles:true}))}`);
    const all = { search: 'https://www.ecosia.org/search?q={q}', restore: false, look: '2', sleep_after: '15', mode: '1', history: false, block_ads: false, allow: 'meteo.it', tracking: '3', save_passwords: false, suggest: false, clean: false };
    await p.send('Page.navigate', { url: 'hasty://impostazioni/' }); await wait(700); for (const [k, v] of Object.entries(all)) { await set(k, v); await wait(150); }
    p.close(); await wait(500); await b.stop(); await b.start(); await b.page(''); await wait(700); await b.key(0xbc, 1); p = await b.talk(await b.page('hasty://impostazioni/')); await wait(500);
    const kept = await p.run(`Object.fromEntries([...document.querySelectorAll('[data-k]')].map(c=>[c.id,c.type==='checkbox'?c.checked:c.value]))`);
    check('every setting is there after a restart', JSON.stringify(kept) === JSON.stringify(Object.fromEntries(Object.keys(kept).map(k => [k, all[k]]))) && Object.keys(kept).length === 12, kept);
    check('…the tabs are not brought back, and pages are dark', (await b.tabs()).length === 1 && await p.run(`matchMedia('(prefers-color-scheme:dark)').matches`), await b.tabs());
    await p.send('Page.navigate', { url: `${base}/zitta` }); await wait(900); check('…and nothing is written in the history', visits() === '', visits());
    p.close(); await b.stop();
  },

  async limits() {
    const profile = join(b.data, 'profili/Principale'); mkdirSync(profile, { recursive: true });
    const names = ['impostazioni', 'preferiti', 'sessione', 'zoom'];
    for (const n of names) writeFileSync(join(profile, `${n}.json`), Buffer.from([0x7b, 0xff, 0x00, 0x22])); writeFileSync(join(profile, 'history.jsonl'), '{"url":"ht\n\0\0\n');
    await b.start([`${base}/a`]); check('it starts with every file ruined', await b.page(`${base}/a`) && await b.tabsAre('*a'), await b.tabs());
    check('…and sets them aside', names.every(n => existsSync(join(profile, `${n}.bad`))), readdirSync(profile)); await b.stop();
    writeFileSync(join(profile, 'sessione.json'), JSON.stringify({ tabs: [{ url: `${base}/b` }, { url: 'http://[' }], active: 99, window: [2147483647, -2147483648, -5, 3, 7] })); writeFileSync(join(profile, 'zoom.json'), '{"127.0.0.1":-50}');
    writeFileSync(join(profile, 'impostazioni.json'), '{"import_seen":true}'); await b.start(); check('numbers that make no sense do not stop it', (await b.tabs()).length === 2, await b.tabs()); await b.select(0); check('…and the good tab opens', await b.page(`${base}/b`), await b.tabs()); await b.stop();

    // Forty tabs from a session: only the open one is loaded.
    writeFileSync(join(profile, 'zoom.json'), '{}');
    writeFileSync(join(profile, 'sessione.json'), JSON.stringify({ tabs: Array.from({ length: 40 }, (_, i) => ({ url: `${base}/n${i}`, title: `n${i}` })), active: 39 }));
    await b.start(); await b.page(`${base}/n39`); check('forty tabs, one page loaded', (await b.tabs()).length === 40 && (await b.targets()).length === 1, [(await b.tabs()).length, (await b.targets()).length]);
    await b.key('A', 3); check('all forty are in the list', (await b.menu()).length === 40); await b.pick(17); check('…and one picked there opens', await b.page(`${base}/n17`) && await until(async () => (await b.tabs())[17] === '*n17'), await b.tabs());
    for (const i of [0, 20, 38]) { await b.select(i); await b.page(`${base}/n${i}`); } await b.key('T', 1); check('and one more', await until(async () => (await b.tabs()).length === 41)); await b.key('W', 1); await until(async () => (await b.tabs()).length === 40);

    longest = 0; await b.type(`${base}/l?${'x'.repeat(15000)}`); check('an address of 15000 letters arrives whole', await until(() => longest === 15003), longest);
    const words = 'parole '.repeat(4000).trim(); await b.type(words); await wait(1500); check('a search of 28000 letters does not stop it', b.app.exitCode === null && (await b.tabs()).length === 40);
    await wait(1800); await b.stop(); check('the forty are saved', b.json('sessione.json').tabs.length === 40);

    // No network: nothing answers at this port, then something does.
    const later = createServer((_, a) => { a.setHeader('content-type', 'text/html'); a.end('<!DOCTYPE html><title>tornata</title>'); });
    await new Promise(r => later.listen(0, '127.0.0.1', r)); const dead = later.address().port; await new Promise(r => later.close(r));
    b.fresh('rete'); await b.start([`http://127.0.0.1:${dead}/`]); await wait(3000); check('without an answer the address stays in the bar', (await b.bar()).includes(`:${dead}`), await b.bar());
    check('…and the page is not in the history', !existsSync(b.file('history.jsonl')));
    await new Promise(r => later.listen(dead, '127.0.0.1', r)); await b.key(0x74); check('F5 brings the page once the network is back', await b.tabsAre('*tornata'), await b.tabs()); later.close(); later.closeAllConnections();

    const ssl = 'C:/Program Files/Git/usr/bin/openssl.exe';
    if (existsSync(ssl)) {
      const [k, c] = ['k.pem', 'c.pem'].map(f => join(b.data, f)); execFileSync(ssl, ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '1', '-subj', '/CN=altro.example', '-keyout', k, '-out', c], { stdio: 'ignore', env: { ...process.env, MSYS_NO_PATHCONV: '1' } });
      let served = 0; const bad = secure({ key: readFileSync(k), cert: readFileSync(c) }, (_, a) => { served++; a.end('no'); }); await new Promise(r => bad.listen(0, '127.0.0.1', r));
      const wrong = `https://127.0.0.1:${bad.address().port}/`, lock = () => b.ps(`Kind ${b.h} Image | % { $_.Current.Name }`);
      await b.type(wrong); check('a false certificate stops before the site', await until(() => b.on(wrong, `!!document.querySelector('#proceed-link')`)) && served === 0, served);
      await b.on(wrong, `document.querySelector('#details-button').click();document.querySelector('#proceed-link').click()`, true);
      check('…and whoever goes on is warned in the bar', await until(() => served) && await until(async () => (await lock()).includes('il sito non riesce a dimostrare chi è')), [served, await lock()]);
      bad.close(); bad.closeAllConnections();
    } else console.log('--   certificate not tried: no openssl');
    await b.stop();

    // A folder that cannot be written, by this test's own folder permissions.
    const me = `${process.env.USERDOMAIN}\\${process.env.USERNAME}`, dir = join(b.data, 'profili/Principale');
    execFileSync('icacls', [dir, '/deny', `${me}:(OI)(CI)(WD,AD,WEA,WA,D,DC)`], { stdio: 'ignore' });
    try {
      await b.start([`${base}/a`]); check('with a folder it cannot write, pages still open', await b.page(`${base}/a`)); check('…and it says so', await b.says('Non riesco a salvare.', 10000), await b.ps(`Kind ${b.h} Text | % { $_.Current.Name }`));
      await b.key('D', 1); await b.key(0xbb, 1); await wait(500); check('…and goes on', b.app.exitCode === null && await b.page(`${base}/a`)); await b.stop();
    } finally { execFileSync('icacls', [dir, '/remove:d', me], { stdio: 'ignore' }); }
    const notDir = join(b.root, 'file'); writeFileSync(notDir, 'x'); b.start([], { data: notDir }).catch(() => {}); await wait(500);
    const words2 = await b.box(2); check('a data folder that cannot be made: it says so and ends', words2.includes('La cartella dei dati non si apre') && await until(() => b.app.exitCode !== null), words2);
  },
};

try {
  for (const [name, part] of Object.entries(parts)) if (!only.length || only.includes(name)) {
    const t0 = Date.now(); console.log(`— ${name}`); b.fresh(name);
    try { await part(); } catch (e) { check(`the part "${name}"`, false, String(e.stack)); }
    if (b.app?.exitCode === null) { b.app.kill(); await b.gone(); }
    console.log(`     ${Math.round((Date.now() - t0) / 1000)} s`);
  }
} finally { site.close(); site.closeAllConnections(); await b.end(); }
console.log(failed ? `${failed} failed` : 'all passed'); process.exit(failed ? 1 : 0);
