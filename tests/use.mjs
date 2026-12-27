// Everyday use on the real EXE: node tests/use.mjs <hasty.exe> [part…]
// Parts: tabs leave zoom links media access print download rest keeps returns lists limits. All of them take a few minutes, with a local
// site, one debug port and data folders of its own; no network, and the real keyboard and mouse stay free.
import { createServer } from 'node:http';
import { createServer as secure } from 'node:https';
import { createHash, randomBytes } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { Browser, check, failed, until, wait } from './live.mjs';

const [exe, ...only] = process.argv.slice(2), b = new Browser(exe, 9334, 'uso');
const big = randomBytes(3 << 20), sum = f => createHash('sha256').update(f).digest('hex');
let longest = 0, drip;
const pdf = () => { const o = ['<</Type/Catalog/Pages 2 0 R>>', '<</Type/Pages/Kids[3 0 R]/Count 1>>', '<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 300]>>'], at = []; let s = '%PDF-1.4\n'; o.forEach((x, i) => { at.push(s.length); s += `${i + 1} 0 obj\n${x}\nendobj\n`; }); return `${s}xref\n0 4\n0000000000 65535 f \n${at.map(n => String(n).padStart(10, '0') + ' 00000 n \n').join('')}trailer<</Size 4/Root 1 0 R>>\nstartxref\n${s.length}\n%%EOF`; };
const site = createServer({ maxHeaderSize: 200000 }, (q, a) => {
  longest = Math.max(longest, q.url.length);
  if (q.url === '/big') { a.setHeader('content-disposition', 'attachment; filename=grande.bin'); a.setHeader('content-length', big.length); return a.end(big); }
  if (q.url === '/slow') {
    // Half now, the rest when the test says so.
    a.setHeader('content-disposition', 'attachment; filename=lento.bin'); a.setHeader('content-length', big.length);
    a.write(big.subarray(0, big.length / 2)); drip = () => a.end(big.subarray(big.length / 2)); return;
  }
  if (q.url === '/chiave' && q.headers.authorization !== 'Basic ' + Buffer.from('anna:segreta').toString('base64')) { a.statusCode = 401; a.setHeader('www-authenticate', 'Basic realm="prova"'); return a.end('chiuso'); }
  const name = decodeURIComponent(q.url.slice(1).split(/[?#]/)[0]) || 'casa';
  a.setHeader('content-type', 'text/html; charset=utf-8');
  if (name === 'modulo') a.write('<!DOCTYPE html><script>onbeforeunload=()=>"aspetta"</script>');
  a.end(`<!DOCTYPE html><title>${name}</title><p>${name}<p><a id=l href="/arrivo" style="font-size:40px">vai</a><p><input id=t>`);
});
await new Promise(r => site.listen(0, '127.0.0.1', r));
const port = site.address().port, base = `http://127.0.0.1:${port}`, other = `http://localhost:${port}`;

const parts = {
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
    await wait(1800); check('…and the new order is saved', b.json('sessione.json').tabs.map(t => t.title).join('') === 'bcda', b.json('sessione.json').tabs);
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
    await b.start([`${base}/a`]); await b.page(`${base}/a`); await b.type(`${base}/chiave`);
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
    await b.post(0x111, 115); check('"Stampa…" opens the preview with the page in it', await b.page('edge://print') && await until(async () => (await b.targets('iframe')).some(t => t.url.endsWith('/print.pdf'))));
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
    await b.post(0x111, 117); await wait(3000);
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
    const all = { search: 'https://www.ecosia.org/search?q={q}', restore: false, look: '2', sleep_after: '15', history: false, block_ads: false, allow: 'meteo.it', tracking: '3', passwords: true };
    await p.send('Page.navigate', { url: 'hasty://impostazioni/' }); await wait(700); for (const [k, v] of Object.entries(all)) { await set(k, v); await wait(150); }
    p.close(); await wait(500); await b.stop(); await b.start(); await b.key(0xbc, 1); p = await b.talk(await b.page('hasty://impostazioni/')); await wait(500);
    const kept = await p.run(`Object.fromEntries([...document.querySelectorAll('[data-k]')].map(c=>[c.id,c.type==='checkbox'?c.checked:c.value]))`);
    check('every setting is there after a restart', JSON.stringify(kept) === JSON.stringify(Object.fromEntries(Object.keys(kept).map(k => [k, all[k]]))) && Object.keys(kept).length === 9, kept);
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
    await b.start(); check('numbers that make no sense do not stop it', (await b.tabs()).length === 2, await b.tabs()); await b.select(0); check('…and the good tab opens', await b.page(`${base}/b`), await b.tabs()); await b.stop();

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
