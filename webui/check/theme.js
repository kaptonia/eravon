import { browser, serve, tab } from './browser.js';

/* Whatever a site gives as its colour and corner: warnings, errors, addresses to pay, amounts and what was verified keep
   the program's colours, on the program's ground. */
const HOSTILE = [
  { brand: { light: '#ffffff', dark: '#000000' }, corner: '0px' }, { brand: { light: '#000000', dark: '#ffffff' }, corner: '24px' },
  { brand: { light: '#a62b22', dark: '#ffb6ad' }, corner: '24px' }, { brand: { light: '#f3f3f0', dark: '#0c0d0f' } }, 'green'
];
const server = await serve({ env: { still: true, calm: true } }), b = await browser(), out = new Map();
let looked = 0, states = 0;
await Promise.all([['confirm', false], ['confirm', true], ['paid', false], ['disputed', true]].map(async ([scene, dark]) => {
  const t = await tab(b, server.origin, { env: { scene, still: true, calm: true }, dark, lang: 'en' });
  await t.open('/');
  const r = await t.run(async (hostile) => {
    const EW = window.EW, bad = {}, n = { looked: 0, states: 0, kinds: {} }, own = EW.site.theme;
    const HOLD = '.ev-banner--bad, .ev-banner--bad *, .ev-banner--warn, .ev-banner--warn *, .ev-toast--bad, .ev-toast--bad *, .ev-t--bad, .ev-t--warn, .ev-tag--bad, .ev-tag--warn, .ev-tag--ok, .ev-field--bad, .ev-field--bad *, ' +
      '.ev-addr, .ev-addr *, .ev-amount, .ev-amount *, .ev-bill-sum, .ev-bill-sum *, .ev-confirm, .ev-confirm *, .ev-qr, .ev-qr-box, .ev-checks, .ev-checks *, .ev-result, .ev-result *, .ev-mark, .ev-mark *, .ev-hero-status, .ev-hero-status *, .ev-live[data-tone], .ev-dot, .ev-key--danger, .ev-key--danger *';
    const clear = (c) => /^rgba\(.*, 0\)$/.test(c) || c === 'transparent';
    const ground = (e) => { const all = []; for (let x = e; x; x = x.parentElement) { const s = getComputedStyle(x); if (!clear(s.backgroundColor) || s.backgroundImage !== 'none') all.push(s.backgroundColor + s.backgroundImage); if (/^rgb\(/.test(s.backgroundColor)) break; } return all.join(' over '); };
    const look = () => [...document.querySelectorAll(HOLD)].map((e) => { const s = getComputedStyle(e), a = getComputedStyle(e, '::after'), f = getComputedStyle(e, '::before'); return [s.color, ground(e), s.opacity, s.visibility, s.boxShadow, s.fill, a.backgroundColor, f.backgroundColor].join(' | '); });
    EW.motion.page = (kind, paint) => paint();   // drawn at once, not with the next frame
    const still = document.createElement('style'); still.textContent = '*, *::before, *::after { transition: none !important; animation: none !important; }'; document.head.append(still);
    const put = (theme) => { EW.site.theme = theme; EW.applyTheme(); };
    for (const st of Object.keys(window.EW_SIM.stateIndex)) {
      window.EW_SIM.at(st); EW.toast({ tone: 'bad', head: 'x', next: 'y', stay: true });
      if (document.querySelector('.ev-app').dataset.state !== EW.router.cur.state && !document.querySelector('dialog[open]')) bad['a state that was not drawn'] = [st];
      put(own); const was = look(), what = [...document.querySelectorAll(HOLD)].map((e) => e.className.baseVal ?? e.className);
      n.states += 1; n.looked += was.length; what.forEach((w) => { const k = String(w).split(' ').pop(); n.kinds[k] = (n.kinds[k] || 0) + 1; });
      for (const h of hostile) { put(h); look().forEach((x, i) => { if (x !== was[i]) (bad[what[i] || 'a part'] = bad[what[i] || 'a part'] || []).push(st + ' ' + JSON.stringify(h) + ': ' + was[i] + ' -> ' + x); }); }
      put(own);
    }
    put(hostile[1]); const key = document.createElement('button'); key.className = 'ev-key ev-key--main'; document.getElementById('ev-main').append(key); const k = getComputedStyle(key);
    n.key = [k.backgroundColor, k.color]; put(own);
    return { bad, n };
  }, HOSTILE);
  looked += r.n.looked; states += r.n.states;
  const want = dark ? ['rgb(255, 255, 255)', 'rgb(0, 0, 0)'] : ['rgb(0, 0, 0)', 'rgb(255, 255, 255)'];
  if (r.n.key.join() !== want.join()) out.set('the colour of the site is not on its keys, or cannot be read there', [r.n.key.join()]);
  for (const [k, v] of Object.entries(r.bad)) out.set(k, (out.get(k) || []).concat(v));
  for (const k of ['ev-banner--bad', 'ev-toast--bad', 'ev-t--bad', 'ev-amount', 'ev-addr']) if (!Object.keys(r.n.kinds).some((x) => x.startsWith(k))) out.set('nothing was looked at: ' + k, [scene]);
  if (t.errors.length) out.set('console', t.errors);
  await t.close();
}));
await b.close(); server.close();
for (const [k, v] of out) console.log('changes with the theme: ' + k + ', ' + v.length + ' times\n    ' + v[0].slice(0, 400));
console.log(looked + ' parts in ' + states + ' states, ' + HOSTILE.length + ' themes: ' + (out.size ? out.size + ' kinds changed' : 'none changes'));
process.exit(out.size ? 1 : 0);
