// The ad blocker on the real EXE: node tests/shield.mjs <hasty.exe> [web]; web1, web2 and web3 are only the real sites, a third each.
// It downloads the real lists once. The scriptlets and the hiding are tried on a local site; with "web" real sites
// are opened too, with the blocker and without: how many requests are stopped, and how long the pages take.
import { execFileSync } from 'node:child_process';
import { createServer } from 'node:http';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { Browser, check, failed, until, wait } from './live.mjs';

const [exe, web] = process.argv.slice(2), b = new Browser(exe, 9336, 'scudo');
const gif = Buffer.from('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7', 'base64');
// Names that EasyList hides on every site today: it changes, and names written here would grow old.
const list = execFileSync('curl.exe', ['-sSL', '--compressed', '--retry', '3', 'https://easylist.to/easylist/easylist.txt'], { encoding: 'utf8', maxBuffer: 2 ** 26 }), spared = new Set([...list.matchAll(/#@#\.([\w-]+)$/gm)].map(m => m[1]));
const [AD, BANNER, LATE, SOON] = [...list.matchAll(/^##\.([\w-]+)$/gm)].map(m => m[1]).filter(n => !spared.has(n));
// A site that has rules of its own.
const own = execFileSync('curl.exe', ['-sSL', '--compressed', '--retry', '3', 'https://ublockorigin.github.io/uAssets/filters/filters.min.txt'], { encoding: 'utf8', maxBuffer: 2 ** 26 }).match(/^([a-z]+\.(?:org|net|to))##\+js\(nowoif\)$/m)[1];
let ahead = 0;
const site = createServer((q, a) => {
  if (q.url === '/altra' && q.headers['sec-purpose']) ahead++;
  if (q.url.startsWith('/p.gif')) { a.setHeader('content-type', 'image/gif'); a.setHeader('cache-control', 'no-store'); return a.end(gif); }
  if (q.url === '/dati') { a.setHeader('content-type', 'application/json'); return a.end('{"ads":[1],"film":"ok"}'); }
  if (q.url === '/righe') return a.end('{"ads":1,"a":1}\n{"b":2}');
  if (q.url === '/a.m3u8') return a.end('#EXTM3U\n#EXTINF:4\nfilm1.ts\n#EXT-X-DISCONTINUITY\n#EXTINF:4\nhttps://spot.example/1.ts\n#EXTINF:4\nfilm2.ts');
  a.setHeader('content-type', 'text/html; charset=utf-8');
  if (q.url === '/dentro') return a.end(`<!DOCTYPE html><script>window.primo=document.adoptedStyleSheets.length</script><div class="${AD}" style="height:50px">annuncio</div>`);
  a.end(`<!DOCTYPE html><script>window.primo=document.adoptedStyleSheets.length</script><title>prova</title><div id=buono>testo</div><div class="${AD}" style="height:90px">annuncio</div><div class="${BANNER}" style="height:90px">annuncio</div>
    <img id=foto src="/p.gif"><img id=rotta src="/non-c-e.png" style="width:50px;height:50px"><iframe id=dentro src="/dentro"></iframe>
    <iframe id=rete src="https://ad.doubleclick.net/ddm/x" style="width:300px;height:250px"></iframe><img id=conta src="https://www.google-analytics.com/collect?v=1" style="width:40px;height:40px">`);
});
await new Promise(r => site.listen(0, '127.0.0.1', r));
// By a name of its own: EasyList spares the pages of 127.0.0.1.
const base = `http://giornale.example:${site.address().port}`, flags = { flags: `--host-resolver-rules="MAP *.example 127.0.0.1, MAP ${own} 127.0.0.1"` };
const load = src => `new Promise(d=>{const s=document.createElement('script');s.src='${src}';s.onload=()=>d('loaded');s.onerror=()=>d('refused');document.head.append(s)})`;
const shown = id => `document.querySelector('${id}').getClientRects().length>0`;
const shield = n => b.has(`Blocco della pubblicità ${n}`);

// Each scriptlet on a page with nothing else in it: what was asked for, what the page does, what must come of it.
const lib = readFileSync('assets/scriptlets.js', 'utf8');
const tries = [
  ['set-constant', ['a.b.c', 'true'], `window.a={b:{c:false}};a.b.c`, true],
  ['set-constant', ['later.on', 'noopFunc'], `window.later={on:()=>1};later.on()===undefined`, true],
  ['trusted-set-constant', ['cfg', 'json:{"x":[1]}'], `cfg.x[0]`, 1],
  ['abort-on-property-read', ['ab.x'], `window.ab={x:1};let r='no';try{ab.x}catch(e){r=e.name};r`, 'ReferenceError'],
  ['abort-on-property-write', ['aw'], `let r='no';try{window.aw=1}catch(e){r=e.name};r`, 'ReferenceError'],
  ['abort-current-script', ['acs', 'spia'], `window.acs=1;const go=t=>{const s=document.createElement('script');s.textContent=t;document.head.append(s)};go('acs;window.r1=1/*spia*/');go('acs;window.r2=1');[window.r1,window.r2]`, [null, 1]],
  ['remove-node-text', ['script', 'cattivo'], `new Promise(d=>{const i=document.createElement('div');document.body.append(i);i.textContent='x';const s=document.createElement('script');s.type='text/plain';s.textContent='cattivo';document.body.append(s);setTimeout(()=>d(s.textContent),50)})`, ''],
  ['no-window-open-if', ['ads'], `window.open('https://ads.example/')`, null],
  ['no-setTimeout-if', ['bersaglio', '10'], `new Promise(d=>{let n=0;setTimeout(()=>{n+=1/*bersaglio*/},10);setTimeout(()=>{n+=10},10);setTimeout(()=>d(n),60)})`, 10],
  ['nano-setTimeout-booster', ['attesa', '3000'], `new Promise(d=>{const t=Date.now();setTimeout(()=>d(Date.now()-t<1500/*attesa*/),3000)})`, true],
  ['addEventListener-defuser', ['click', 'pop'], `let n=0;const e=new EventTarget;e.addEventListener('click',()=>{n++/*pop*/});e.addEventListener('click',()=>{n+=10});e.dispatchEvent(new Event('click'));n`, 10],
  ['no-fetch-if', ['adserver'], `fetch('https://adserver.example/x').then(r=>r.status)`, 200],
  ['no-xhr-if', ['adserver method:GET'], `new Promise(d=>{const x=new XMLHttpRequest;x.open('GET','https://adserver.example/');x.onload=()=>d([x.status,x.responseText]);x.send()})`, [200, '']],
  ['noeval-if', ['cattivo'], `[typeof window.eval('"cattivo"'),window.eval('2+2')]`, ['undefined', 4]],
  ['json-prune', ['ads list.[].ad list.[-].spot'], `JSON.stringify(JSON.parse('{"ads":1,"list":[{"ad":1,"v":2},{"spot":1}],"ok":3}'))`, '{"list":[{"v":2}],"ok":3}'],
  ['json-prune', ['ads', 'manca'], `JSON.stringify(JSON.parse('{"ads":1}'))`, '{"ads":1}'],
  ['json-prune-fetch-response', ['ads', '', 'propsToMatch', '/dati'], `fetch('/dati').then(r=>r.text())`, '{"film":"ok"}'],
  ['json-prune-xhr-response', ['ads', '', 'propsToMatch', '/dati'], `new Promise(d=>{const x=new XMLHttpRequest;x.open('GET','/dati');x.responseType='json';x.onload=()=>d(x.response);x.send()})`, { film: 'ok' }],
  ['trusted-replace-fetch-response', ['"ads"', '"no_ads"', '/dati'], `fetch('/dati').then(r=>r.json()).then(o=>'no_ads' in o)`, true],
  ['trusted-replace-xhr-response', ['/"ads".*?,/', '', '/dati'], `new Promise(d=>{const x=new XMLHttpRequest;x.open('GET','/dati');x.onload=()=>d(x.responseText);x.send()})`, '{"film":"ok"}'],
  ['remove-attr', ['onclick', '#z'], `document.body.innerHTML='<b id=z onclick="1">x</b>';new Promise(d=>setTimeout(()=>d(z.hasAttribute('onclick')),150))`, false],
  ['remove-class', ['muro'], `document.body.className='muro ok';new Promise(d=>setTimeout(()=>d(document.body.className),150))`, 'ok'],
  ['set-local-storage-item', ['banner', 'closed'], `localStorage.banner`, 'closed'],
  ['set-local-storage-item', ['banner', 'qualsiasi cosa'], `localStorage.banner??'vuoto'`, 'vuoto'],
  ['set-cookie', ['visto', 'true'], `document.cookie.includes('visto=true')`, true],
  ['href-sanitizer', ['a', '?u'], `document.body.innerHTML='<a href="https://giro.example/?u=https%3A%2F%2Fmeta.example%2F">x</a>';new Promise(d=>setTimeout(()=>d(document.querySelector('a').href),150))`, 'https://meta.example/'],
  ['trusted-replace-argument', ['document.getElementById', '0', 'json:"buono"', 'condition', '/ad-/'], `document.body.innerHTML='<i id=buono></i><i id=altro></i>';[document.getElementById('ad-top').id,document.getElementById('altro').id]`, ['buono', 'altro']],
  ['trusted-replace-argument', ['JSON.parse', '0', 'repl:/"muro":true/"muro":false/'], `JSON.parse('{"muro":true}').muro`, false],
  ['trusted-replace-argument', ['Promise', '0', 'noopFunc', 'condition', 'spia'], `let n=0;new Promise(()=>{n=1/*spia*/});new Promise(()=>{n+=10});n`, 10],
  ['trusted-replace-argument', ['Element.prototype.setAttribute', '1', '', 'condition', 'rotto'], `const e=document.createElement('i');e.setAttribute('onclick','rotto');e.setAttribute('title','bene');[e.getAttribute('onclick'),e.title]`, ['', 'bene']],
  ['trusted-replace-argument', ['eval', '0', 'json:"6*7"'], `window.eval('1+1')`, 2],
  ['trusted-prevent-dom-bypass', ['Node.prototype.appendChild', 'JSON.parse'], `const f=document.createElement('iframe');document.body.appendChild(f);f.contentWindow.JSON.parse===JSON.parse`, true],
  ['trusted-prevent-dom-bypass', ['Node.prototype.appendChild'], `const f=document.createElement('iframe');document.body.appendChild(f);f.contentWindow===window`, true],
  ['trusted-set-cookie', ['prova', 'una frase'], `document.cookie.includes('prova=una frase')`, true],
  ['trusted-set-cookie', ['prova', '', '0'], `document.cookie.includes('prova=')`, false],
  ['trusted-set-local-storage-item', ['visto', '{"quando":$now$}'], `Math.abs(JSON.parse(localStorage.visto).quando-Date.now())<60000`, true],
  ['trusted-set-session-storage-item', ['visto', 'una frase'], `sessionStorage.visto`, 'una frase'],
  ['trusted-set-attr', ['body', 'data-stato', 'fatto'], `document.body.dataset.stato`, 'fatto'],
  ['trusted-set-attr', ['body', 'onclick', 'alert(1)'], `document.body.hasAttribute('onclick')`, false],
  ['prevent-innerHTML', ['.muro', 'avviso'], `const e=document.createElement('p');e.className='muro';e.innerHTML='avviso';const a=e.textContent;e.innerHTML='testo';[a,e.textContent]`, ['', 'testo']],
  ['json-edit', ['..items.*[?.kind=="ad"]'], `JSON.stringify(JSON.parse('{"a":{"items":[{"kind":"ad"},{"kind":"x"},{"kind":"ad"}]}}'))`, '{"a":{"items":[{"kind":"x"}]}}'],
  ['json-edit', ['..spot', 'matches', 'tipo1'], `[JSON.parse('{"spot":1,"t":"tipo1"}').spot,JSON.parse('{"spot":1,"t":"tipo2"}').spot]`, [null, 1]],
  ['json-edit', ['.a=1'], `JSON.parse('{"a":0}').a`, 0],
  ['trusted-json-edit', ['.features.*[?.slug^="adb"].on=false'], `JSON.parse('{"features":[{"slug":"adb-x","on":true},{"slug":"y","on":true}]}').features.map(f=>f.on)`, [false, true]],
  ['trusted-json-edit', ['[?!.pro][?.u.agent=/uno|due/]+={"libero":true}'], `[JSON.parse('{"u":{"agent":"due"}}').libero,JSON.parse('{"u":{"agent":"due"},"pro":1}').libero]`, [true, null]],
  ['trusted-json-edit', ['v2:$.s.*./^inter_/.v=false'], `JSON.stringify(JSON.parse('{"s":[{"inter_a":{"v":1},"b":{"v":1}}]}'))`, '{"s":[{"inter_a":{"v":false},"b":{"v":1}}]}'],
  ['json-edit-fetch-response', ['.ads', 'propsToMatch', '/dati'], `fetch('/dati').then(r=>r.text())`, '{"film":"ok"}'],
  ['trusted-json-edit-xhr-response', ['.ads=[]', 'propsToMatch', '/dati'], `new Promise(d=>{const x=new XMLHttpRequest;x.open('GET','/dati');x.onload=()=>d(x.responseText);x.send()})`, '{"ads":[],"film":"ok"}'],
  ['jsonl-edit-xhr-response', ['.ads', 'propsToMatch', '/righe'], `new Promise(d=>{const x=new XMLHttpRequest;x.open('GET','/righe');x.onload=()=>d(x.responseText);x.send()})`, '{"a":1}\n{"b":2}'],
  ['edit-object-on-setter', ['conf.player', '.pubblicita'], `window.conf={};conf.player={pubblicita:1,film:2};JSON.stringify(conf.player)`, '{"film":2}'],
  ['trusted-edit-inbound-object', ['JSON.stringify', '0', '.ref=repl({"regex":"$","replacement":"#x"})'], `JSON.stringify({ref:"a"})`, '{"ref":"a#x"}'],
  ['trusted-suppress-native-method', ['Element.prototype.getAttribute', '"data-adblock"', 'prevent'], `const e=document.createElement('i');e.title='t';e.setAttribute('data-adblock','1');[e.getAttribute('data-adblock'),e.getAttribute('title')]`, [null, 't']],
  ['trusted-suppress-native-method', ['Node.prototype.appendChild', '/^https:\\/\\/spot\\.example\\//', 'abort'], `const s=document.createElement('script');s.src='https://spot.example/a.js';let r='no';try{document.head.appendChild(s)}catch(e){r=e.name};r`, 'ReferenceError'],
  ['trusted-override-element-method', ['HTMLAnchorElement.prototype.click', 'a[target="_blank"]'], `const n=[0,0];['_blank','_self'].forEach((t,i)=>{const a=document.createElement('a');a.target=t;a.onclick=()=>{n[i]++};a.click()});n`, [0, 1]],
  ['trusted-replace-outbound-text', ['String.prototype.trim', '/^STOP$/', 'VAI'], `[' STOP '.trim(),' x '.trim()]`, ['VAI', 'x']],
  ['trusted-replace-outbound-text', ['atob', '/.+/', 'alert(1)'], `atob('YQ==')`, 'a'],
  ['m3u-prune', ['spot.example', '.m3u8'], `fetch('/a.m3u8').then(r=>r.text())`, '#EXTM3U\n#EXTINF:4\nfilm1.ts\n#EXTINF:4\nfilm2.ts'],
  ['prevent-canvas', ['2d'], `[document.createElement('canvas').getContext('2d'),!!document.createElement('canvas').getContext('webgl')]`, [null, true]],
  ['prevent-clipboard-write', ['/^powershell /'], `document.body.innerHTML='<textarea id=t>powershell -enc x</textarea>';t.select();document.execCommand('copy')`, false],
  ['hasty-youtube', [], `new Promise(d=>{const e=document.createElement('div');e.id='movie_player';const b={context:{},playbackContext:{contentPlaybackContext:{}}},s=[JSON.stringify(b)];let n=0;Object.assign(e,{getPlayerResponse:()=>({videoDetails:n++?{videoId:'x'}:{},playerConfig:{playbackStartConfig:{startSeconds:60}}}),getProgressState:()=>({current:60,loaded:0}),getPlayerStateObject:()=>({isBuffering:true}),loadVideoById(...a){s.push(a.join(),JSON.stringify(b).includes('NoAd":true'));setTimeout(()=>d(s.slice(1)),200)}});document.body.append(e)})`, ['x,60', true]],
  ['hasty-youtube', [], `new Promise(d=>{let n=0;const e=document.createElement('div');e.id='movie_player';Object.assign(e,{getPlayerResponse:()=>({videoDetails:{videoId:'x',isLive:true}}),getProgressState:()=>({current:0,loaded:0}),getPlayerStateObject:()=>({isBuffering:true}),loadVideoById(){n++}});document.body.append(e);setTimeout(()=>d(n),200)})`, 0],
  ['hasty-youtube', [], `new Promise(d=>{let n=0;const e=document.createElement('div');e.id='movie_player';Object.assign(e,{getPlayerResponse:()=>({videoDetails:{videoId:'x'}}),getProgressState:()=>({current:0,loaded:0}),getPlayerStateObject:()=>({isBuffering:true}),loadVideoById(){n++}});document.body.append(e);setTimeout(()=>d(n),3000)})`, 2],
  ['nofab', [], `let r='no';new FuckAdBlock().onNotDetected(()=>{r='libero'});r`, 'libero'],
];

try {
  await b.start([`${base}/`], flags); let p = await b.talk(await b.page(base));
  const dat = join(b.data, 'filtri/blocco.dat'), t0 = Date.now();
  check('the lists arrive by themselves', await until(() => existsSync(dat), 90000)); console.log(`     ${Date.now() - t0} ms after the page, ${(statSync(dat).size / 1048576).toFixed(1)} MB on disk`);
  if (/\d/.test(web)) { p.close(); await wait(500); await b.stop(); } else {
  await wait(500); await p.send('Page.reload'); await wait(2500);
  const see = await p.run(`({plain:${shown('#buono')},photo:${shown('#foto')},broken:${shown('#rotta')},google:${shown('.' + AD)},banner:${shown('.' + BANNER)},frame:${shown('#rete')},pixel:${shown('#conta')},inner:${shown('#dentro')}})`);
  check('ads are hidden, the holes of refused ones too, and nothing else', JSON.stringify(see) === JSON.stringify({ plain: true, photo: true, broken: true, google: false, banner: false, frame: false, pixel: false, inner: true }), see);
  check('the blocker is there before the first script of the page, and of a frame', String(await p.run(`[window.primo,dentro.contentWindow.primo]`)) === '1,1', await p.run(`[window.primo,dentro.contentWindow.primo]`));
  check('…and inside a frame', await p.run(`dentro.contentDocument.querySelector('.${AD}').getClientRects().length`) === 0);
  await p.run(`{const d=document.createElement('div');d.className='${LATE}';d.id='tardi';d.textContent='x';document.body.append(d)}`); await wait(500);
  check('…and when they come later', await p.run(shown('#tardi')) === false);
  check('a script the site needs is replaced, not refused', await p.run(load('https://www.googletagservices.com/tag/js/gpt.js')) === 'loaded' && await p.run(`typeof googletag.pubads().refresh`) === 'function');
  check('an ad script is refused', await p.run(load('https://c.amazon-adsystem.com/altro/x.js')) === 'refused');
  // Fetched as the link is pressed, a page is there almost at once: the blocker must still be there first.
  const near = `http://giornale.localhost:${site.address().port}`; await p.send('Page.navigate', { url: `${near}/` }); await until(() => p.run(`location.href==='${near}/'&&document.readyState==='complete'`)); await wait(500);
  await p.run(`document.body.insertAdjacentHTML('afterbegin','<a id=va href="/altra" style="font-size:40px">vai</a>')`);
  { const [x, y] = await p.run(`(()=>{const r=va.getBoundingClientRect();return [r.x+9,r.y+9]})()`), m = { x, y, button: 'left', clickCount: 1 }; await p.send('Input.dispatchMouseEvent', { type: 'mousePressed', ...m }); await wait(400); await p.send('Input.dispatchMouseEvent', { type: 'mouseReleased', ...m }); }
  await until(() => p.run(`location.pathname==='/altra'&&document.readyState==='complete'`)); await wait(300); const early = [ahead, await p.run('window.primo'), await p.run(shown('.' + AD))];
  check('…before a page fetched as its link was pressed, too', JSON.stringify(early) === '[1,1,false]', early);
  // A site that answers at once can outrun the script: one new site in eight had none.
  { const bare = []; for (let i = 0; i < 16; i++) { const u = `http://s${i}.example:${site.address().port}`; await b.type(`${u}/dentro`); const q = await b.talk(await b.page(u)); await until(() => q.run(`document.readyState==='complete'`)); if (!await q.run('window.primo')) bare.push(i); q.close(); } check('…and on sixteen new sites in a row', !bare.length, bare); }
  // The whole script of a site with rules of its own: both halves together, as no check above has them.
  await b.type(`http://${own}:${site.address().port}/`); const q = await b.talk(await b.page(`http://${own}`)); await wait(1500);
  check(`a site with its own rules (${own}) gets the scriptlets and the hiding`, JSON.stringify(await q.run(`[window.primo,${shown('.' + AD)},window.open('https://ads.example/')]`)) === '[1,false,null]', await q.run(`[window.primo,${shown('.' + AD)}]`));
  q.close(); await b.type(`${base}/`); p = await b.talk(await b.page(base)); await wait(1000);
  check('the page sees no trace of the messages', await p.run(`new Promise(d=>{let n=0;chrome.webview.addEventListener('message',()=>n++);const e=document.createElement('div');e.className='${SOON}';document.body.append(e);setTimeout(()=>d(n),400)})`) === 0);
  p.close();

  const press = async i => { await b.key('B', 3); const lines = await b.menu(); await b.pick(i); await wait(2500); return lines; };
  const state = async () => { const p = await b.talk(await b.page(base)); const r = [await p.run(shown('.' + AD)), await p.run(load('https://www.google-analytics.com/analytics.js?' + Math.random()))]; p.close(); return r.join(); };
  let lines = await press(2); check('the shield turns it off on this site', lines[0]?.startsWith('-Richieste fermate in questa pagina: ') && lines[2] === ' Spegni su giornale.example' && (await state()).startsWith('true,loaded') && b.json('impostazioni.json').allow.join() === 'giornale.example', [lines, await state()]);
  check('…says so', await shield('spento qui')); lines = await press(2); check('…and on again', lines[2] === ' Riaccendi su giornale.example' && (await state()).startsWith('false,') && !b.json('impostazioni.json').allow.length, [lines, await state()]);
  lines = await press(3); check('…or off everywhere', lines[3] === ' Spegni su tutti i siti' && await state() === 'true,loaded' && b.json('impostazioni.json').block_ads === false, [lines, await state()]);
  lines = await press(3); check('…and on everywhere', lines[3] === ' Accendi il blocco della pubblicità' && (await state()).startsWith('false,'), [lines, await state()]);

  // The cost of asking about each request: 300 small pictures from this PC, with the blocker and without.
  const race = `(async()=>{const t=[];for(let k=0;k<7;k++){const t0=performance.now();await Promise.all(Array.from({length:300},(_,i)=>new Promise(d=>{const e=new Image;e.onload=e.onerror=d;e.src='/p.gif?'+k+'-'+i+Math.random()})));t.push(performance.now()-t0)}return t.sort((a,b)=>a-b)[3]})()`;
  const time = async () => b.on(base, race); const on = await time(); await press(3); const off = await time(); await press(3);
  console.log(`     300 pictures: ${on.toFixed(0)} ms with the blocker, ${off.toFixed(0)} ms without: ${((on - off) / 300).toFixed(2)} ms each`);
  check('a request waits less than a millisecond for it', on - off < 300, [on, off]);

  p = await b.talk(await b.page(base));
  for (const [name, words, does, want] of tries) {
    await p.run(`localStorage.clear()`); await p.send('Page.navigate', { url: `${base}/dati?${Math.random()}` }); await wait(120);
    await p.send('Page.navigate', { url: `${base}/vuota#${name}` }); await until(() => p.run(`document.readyState==='complete'`), 3000);
    await p.run(`{const S=[${JSON.stringify([name, words])}];${lib}\n}`); const got = (await p.send('Runtime.evaluate', { expression: does, awaitPromise: true, returnByValue: true })).result?.value;
    check(`${name}(${words})`, JSON.stringify(got ?? null) === JSON.stringify(want), got);
  }
  p.close(); check('the window lived through it', await b.stop() === 0);
  }

  if (web) for (const url of ['https://www.corriere.it/', 'https://www.repubblica.it/', 'https://www.ilmeteo.it/', 'https://www.giallozafferano.it/', 'https://www.speedtest.net/it'].filter((_, i) => !/\d/.test(web) || i % 3 === web.at(-1) - 1)) {
    const run = [];
    for (const on of [true, false]) {
      // What is put in the bar while the page of last time still comes would be written over.
      await b.start(); await b.page(''); await wait(1000); if (b.json('impostazioni.json').block_ads === on ? false : true) { await b.key('B', 3); await b.menu(); await b.pick(3); await wait(600); }
      const p = await b.talk(await b.page('')); await p.send('Network.enable'); const t0 = Date.now(); await b.type(url);
      await until(() => p.run(`location.protocol==='https:'&&document.readyState==='complete'`), 25000); const ms = Date.now() - t0; await wait(4000);
      const sent = p.heard.filter(e => e.method === 'Network.requestWillBeSent').length, bytes = p.heard.filter(e => e.method === 'Network.loadingFinished').reduce((n, e) => n + e.params.encodedDataLength, 0);
      run.push({ ms, sent, mb: (bytes / 1048576).toFixed(1), text: await p.run('document.body.innerText.length') }); p.close(); await b.stop();
    }
    check(`${url} still has its text`, run[0].text > 200, run); console.log(`     with: ${JSON.stringify(run[0])}\n     without: ${JSON.stringify(run[1])}`);
  }
} catch (e) { check('the run', false, String(e.stack)); }
finally { site.close(); await b.end(); }
console.log(failed ? `${failed} failed` : 'all passed'); process.exit(failed ? 1 : 0);
