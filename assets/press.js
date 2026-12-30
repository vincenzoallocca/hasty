// A link is fetched as the button goes down on it, not as it comes up: the page is there sooner by as long as a
// press lasts. The engine does it by its own rules: cookies, redirects, and another site only if it has none here.
(() => {
  if (!/^https?:$/.test(location.protocol)) return;
  const link = e => e.composedPath().find(n => n.localName === 'a' && typeof n.href === 'string' && n.href);
  // What an address carries only to follow who opens it goes before the link does, or is copied: `rules::clean`.
  const names = TRACKERS;
  const clean = url => {
    const at = url.indexOf('#'), rest = at < 0 ? url : url.slice(0, at), q = rest.indexOf('?');
    if (q < 0 || !/^https?:/.test(url)) return url;
    const all = rest.slice(q + 1).split('&'), name = p => p.split('=')[0].toLowerCase(), shares = /(^|\.)(youtube\.com|youtu\.be|spotify\.com)$/.test(new URL(url).hostname);
    if (all.some(p => /signature$|^sig$|^hmac$/.test(name(p)))) return url;
    const kept = all.filter(p => !(name(p).startsWith('utm_') || names.includes(name(p)) || shares && name(p) === 'si'));
    return kept.length === all.length ? url : rest.slice(0, q) + (kept.length ? '?' + kept.join('&') : '') + (at < 0 ? '' : url.slice(at));
  };
  if (names) addEventListener('pointerdown', e => {
    const a = e.isTrusted && link(e);
    if (a) try { const to = clean(a.href); if (to !== a.href) a.href = to; } catch {}
  }, { capture: true, passive: true });
  if (window !== top || !HTMLScriptElement.supports?.('speculationrules')) return;
  // Asking for these does something: they wait for the click.
  const acts = /(log|sign)[-_]?(out|off)|disconne|esci\b|delete|remove|elimina|rimuovi|unsubscribe|add[-_]to/i, bare = u => u.href.split('#')[0];
  let rule, off = false;
  const drop = () => { rule?.remove(); rule = null; };
  addEventListener('pointerdown', e => {
    drop();
    const a = !off && e.isTrusted && e.button === 0 && !(e.ctrlKey || e.shiftKey || e.altKey || e.metaKey) && link(e);
    if (!a || a.hasAttribute('download') || !/^(_self)?$/i.test(a.target)) return;
    try {
      const to = new URL(a.href), here = to.origin === location.origin;
      if (!/^https?:$/.test(to.protocol) || bare(to) === bare(location) || acts.test(to.pathname + to.search) || here && /\bnofollow\b/i.test(a.rel)) return;
      rule = document.createElement('script');
      rule.type = 'speculationrules';
      rule.nonce = document.querySelector('script[nonce]')?.nonce ?? '';
      rule.textContent = JSON.stringify({ prefetch: [{ urls: [to.href], eagerness: 'immediate' }] });
      document.documentElement.append(rule);
    } catch { drop(); } // a site may refuse scripts it did not write: the click works as ever
  }, { capture: true, passive: true });
  // Let go elsewhere, or dragged: it was not a click, and what came would be old by the next one.
  addEventListener('pointerup', e => { if (!link(e)) drop(); }, { capture: true, passive: true });
  addEventListener('pointercancel', drop, true);
  // A site that changes its pages by itself needs none of this.
  addEventListener('click', e => { if (link(e)) setTimeout(() => { if (e.defaultPrevented) { off = true; drop(); } }); }, true);
})();
