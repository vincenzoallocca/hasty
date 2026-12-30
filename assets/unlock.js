// Gives back the right click, selecting, copying and pasting where the site takes them away. Until it is loaded again.
(() => {
  const key = Symbol.for('hasty.unlocked');
  if (window[key]) return;
  window[key] = true;
  const kinds = ['contextmenu', 'selectstart', 'copy', 'cut', 'paste', 'beforecopy', 'beforecut', 'beforepaste', 'dragstart'];
  const keys = e => e.type === 'keydown' && (e.ctrlKey || e.metaKey) && !e.altKey && /^[acvx]$/i.test(e.key), ours = e => kinds.includes(e.type) || keys(e);
  // The site's own listeners never hear of them; one that came first on the window cannot forbid them.
  for (const k of [...kinds, 'keydown']) addEventListener(k, e => { if (ours(e)) e.stopImmediatePropagation(); }, true);
  const no = Event.prototype.preventDefault, value = Object.getOwnPropertyDescriptor(Event.prototype, 'returnValue');
  Event.prototype.preventDefault = function () { if (!ours(this)) no.call(this); };
  Object.defineProperty(Event.prototype, 'returnValue', { ...value, set(v) { if (v || !ours(this)) value.set.call(this, v); } });
  const css = new CSSStyleSheet();
  css.replaceSync('*{user-select:text!important;-webkit-user-select:text!important}');
  const dress = r => { r.adoptedStyleSheets = [...r.adoptedStyleSheets, css]; for (const e of r.querySelectorAll('*')) if (e.shadowRoot) dress(e.shadowRoot); };
  dress(document);
})()
