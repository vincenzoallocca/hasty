// Plays the films of the page faster (STEP 1) or slower (-1): those that are playing, or all when none is.
(() => {
  const paces = [.25, .5, .75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3, 4], all = [];
  const look = r => { for (const e of r.querySelectorAll('*')) { if (e.shadowRoot) look(e.shadowRoot); if (e instanceof HTMLMediaElement && e.readyState) all.push(e); } };
  look(document);
  const on = all.filter(m => !m.paused && !m.ended), films = on.length ? on : all;
  if (!films.length) return;
  const now = films[0].playbackRate, next = STEP > 0 ? paces.find(p => p > now + .001) ?? 4 : paces.findLast(p => p < now - .001) ?? .25;
  for (const m of films) m.playbackRate = next;
  // A popover is over a film in full screen too. The style is set by hand: a site may refuse style sheets.
  const key = Symbol.for('hasty.speed'), say = document.createElement('div');
  window[key]?.remove(); window[key] = say;
  say.popover = 'manual'; say.role = 'status'; say.textContent = String(next).replace('.', ',') + '×';
  Object.assign(say.style, { position: 'fixed', inset: '24px auto auto 50%', transform: 'translateX(-50%)', margin: 0, border: 0, padding: '8px 18px', borderRadius: '8px', background: '#000c', color: '#fff', font: '600 22px "Segoe UI",sans-serif', pointerEvents: 'none' });
  (document.body ?? document.documentElement).append(say); say.showPopover(); setTimeout(() => say.remove(), 1000);
})()
