import { browser, serve, tab } from './browser.js';

/* No frame touches the words in it. Every key and box of every state is looked at as it lies, under the pointer and with
   the focus; a frame is an edge, a ring, an outline or a ground of its own. */
const server = await serve({ env: { still: true, calm: true } }), b = await browser(), out = new Map();
let looked = 0;
const jobs = ['first', 'confirm', 'paid', 'disputed'].flatMap((scene) => [390, 1280].map((width) => [scene, width]));
await Promise.all([1, 2, 3, 4].map(async () => {
  while (jobs.length) {
    const [scene, width] = jobs.shift();
    const t = await tab(b, server.origin, { env: { scene, still: true, calm: true }, width, height: width === 390 ? 844 : 800, lang: scene === 'paid' ? 'en' : 'zh' });
    await t.open('/');
    const r = await t.run(async () => {
      const EW = window.EW, bad = {}, NEAR = { inside: 6, outside: 3 };
      let n = 0;
      EW.motion.page = (kind, paint) => paint();
      const still = document.createElement('style'); still.textContent = '*, *::before, *::after { transition: none !important; animation: none !important; }'; document.head.append(still);
      /* The rules for the pointer and the focus once more, each right behind its own, for classes that can be put on. */
      const twice = (list) => { for (let i = list.cssRules.length - 1; i >= 0; i--) { const x = list.cssRules[i]; if (x.cssRules && !x.selectorText) twice(x); else if (/:(hover|focus)/.test(x.selectorText || '')) list.insertRule(x.cssText.replace(/:focus-within/g, '.T-within').replace(/:focus-visible|:focus/g, '.T-focus').replace(/:hover/g, '.T-hover'), i + 1); } };
      for (const x of document.styleSheets) twice(x);
      const none = (c) => c === 'transparent' || /, 0\)$/.test(c);
      const words = (e) => {
        const all = [];
        if (/^(INPUT|TEXTAREA|SELECT)$/.test(e.tagName)) { if (/^(checkbox|file)$/.test(e.type)) return []; const r = e.getBoundingClientRect(), s = getComputedStyle(e), rtl = s.direction === 'rtl', a = parseFloat(s.paddingLeft), z = parseFloat(s.paddingRight); return [rtl ? { left: r.right - z - 1, right: r.right - z } : { left: r.left + a, right: r.left + a + 1 }]; }
        const w = document.createTreeWalker(e, NodeFilter.SHOW_TEXT), g = document.createRange();
        while (w.nextNode()) { if (!w.currentNode.nodeValue.trim() || w.currentNode.parentElement.closest('.ev-badge, [hidden]')) continue; g.selectNodeContents(w.currentNode); let [a, z] = [-Infinity, Infinity]; for (let x = w.currentNode.parentElement; x && x !== e; x = x.parentElement) if (getComputedStyle(x).overflowX !== 'visible') { const c = x.getBoundingClientRect(); a = Math.max(a, c.left); z = Math.min(z, c.right); } all.push(...[...g.getClientRects()].filter((r) => r.width > 1).map((r) => ({ left: Math.max(a, r.left), right: Math.min(z, r.right) }))); }
        return all;
      };
      const frames = (e) => {
        const s = getComputedStyle(e), r = e.getBoundingClientRect(), f = [];
        if (parseFloat(s.borderLeftWidth) > 0 && s.borderLeftStyle !== 'none' && !none(s.borderLeftColor)) f.push(['an edge', r.left + parseFloat(s.borderLeftWidth), r.right - parseFloat(s.borderRightWidth), NEAR.inside]);
        for (const x of s.boxShadow.split(/,(?![^(]*\))/)) { const m = /^\s*(rgba?\(.*?\)|color\(.*?\)|oklab\(.*?\)) 0px 0px 0px ([\d.]+)px( inset)?/.exec(x); if (m && !none(m[1]) && Number(m[2]) > 0) f.push([m[3] ? 'a ring inside' : 'a ring', r.left + (m[3] ? Number(m[2]) : 0), r.right - (m[3] ? Number(m[2]) : 0), NEAR.inside, m[1], Number(m[2]), !m[3], s.backgroundColor]); }
        if (s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) > 0) { const o = parseFloat(s.outlineOffset); f.push(['an outline', r.left - o, r.right + o, NEAR.outside]); }
        /* What is drawn behind or over it: a row lights up a little wider than its words. */
        for (const p of ['::before', '::after']) {
          const q = getComputedStyle(e, p);
          if (q.content === 'none' || q.position !== 'absolute' || q.opacity === '0' || !/px$/.test(q.left) || !/px$/.test(q.right)) continue;
          const l = r.left + parseFloat(q.left), z = r.right - parseFloat(q.right), m = /^(rgba?\(.*?\)|color\(.*?\)) 0px 0px 0px ([\d.]+)px inset/.exec(q.boxShadow), k = m && !none(m[1]) ? Number(m[2]) : 0;
          if (z - l > 60 && (k || (!none(q.backgroundColor) && q.zIndex === '-1'))) f.push([k ? 'a ring behind' : 'a ground behind', l + k, z - k, NEAR.inside]);
        }
        /* A ring of the same colour as the ground is one piece with it. */
        return f.map((x) => (x[6] && x[4] === x[7] ? ['a ground', r.left - x[5], r.right + x[5], NEAR.inside] : x));
      };
      const measure = (e, how, st) => {
        const box = [e, e.closest('.ev-field-box'), e.closest('.ev-file'), e.closest('.ev-word'), e.closest('.ev-composer'), e.closest('.ev-lang'), e.closest('.ev-opt')].filter((x, i, a) => x && a.indexOf(x) === i), w = words(e);
        for (const x of box) for (const [what, left, right, near] of frames(x)) {
          n += 1;
          const gap = Math.min(...w.map((r) => Math.min(r.left - left, right - r.right)));
          if (w.length && gap < near - .5) { const k = what + ' ' + how + ': ' + (typeof x.className === 'string' ? x.className : x.tagName); (bad[k] = bad[k] || []).push(st + ', ' + gap.toFixed(1) + ' px, "' + (e.textContent || e.value || e.placeholder || '').trim().slice(0, 24) + '"'); }
        }
      };
      for (const st of Object.keys(window.EW_SIM.stateIndex)) {
        window.EW_SIM.at(st);
        for (const e of document.querySelectorAll('button, summary, input, textarea, select, a[href], [tabindex="0"], label.ev-file')) {
          if (!e.getClientRects().length || e.classList.contains('ev-skip') || getComputedStyle(e).opacity === '0') continue;
          measure(e, 'as it lies', st);
          if (e.disabled) continue;
          e.classList.add('T-hover'); measure(e, 'under the pointer', st); e.classList.remove('T-hover');
          const up = []; for (let x = e; x; x = x.parentElement) up.push(x);
          e.classList.add('T-focus'); up.forEach((x) => x.classList.add('T-within')); measure(e, 'with the focus', st); e.classList.remove('T-focus'); up.forEach((x) => x.classList.remove('T-within'));
        }
      }
      return { bad, n };
    });
    looked += r.n;
    for (const [k, v] of Object.entries(r.bad)) out.set(k, (out.get(k) || []).concat(v));
    if (t.errors.length) out.set('console', t.errors);
    await t.close();
  }
}));
await b.close(); server.close();
for (const [k, v] of out) console.log(k + ', ' + v.length + ' times\n    ' + v[0]);
console.log(looked + ' frames looked at: ' + (out.size ? out.size + ' kinds touch the words' : 'none touches the words'));
process.exit(out.size ? 1 : 0);
