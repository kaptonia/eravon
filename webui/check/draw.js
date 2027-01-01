import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { browser, serve, tab } from './browser.js';
import { pageTrouble, shape, stepArgs } from './shape.js';

const flag = (n, d) => { const i = process.argv.indexOf('--' + n); return i > 0 ? process.argv[i + 1] : d; };
const WIDTHS = { phone: [390, 844], tablet: [768, 1024], desktop: [1280, 800] };
const SCENES = ['first', 'ready', 'signed', 'paid', 'opened', 'confirm', 'disputed', 'ruled', 'closed'];
const NETS = ['ok', 'partial', 'down'];
const shots = flag('shots');

const server = await serve({}), b = await browser();
const all = new Map();
let drawn = 0, screens = 0, states = 0;
const say = (where, what) => { if (!all.has(what)) all.set(what, new Set()); all.get(what).add(where); };

if (shots) {
  /* Pictures: --shots <folder> --only home.ready,pay.ready --as 390-zh,1280-en-dark --scene confirm */
  mkdirSync(shots, { recursive: true });
  for (const as of flag('as', '390-zh').split(',')) {
    const [w, lang, dark] = as.split('-');
    const size = Object.values(WIDTHS).find((x) => x[0] === Number(w)) || [Number(w), 780];
    const t = await tab(b, server.origin, { env: { scene: flag('scene', 'confirm'), calm: true }, width: size[0], height: size[1], lang, dark: dark === 'dark' });
    await t.open('/');
    for (const s of flag('only', 'home.ready').split(',')) {
      await t.run((x) => { window.EW_SIM.env.still = true; window.EW_SIM.at(x); }, s);
      await t.run('new Promise((r) => setTimeout(r, 250))');
      await t.shot(join(shots, s + '-' + as + '.png'));
      drawn += 1;
    }
    await t.close();
  }
  await b.close(); server.close();
  console.log(drawn + ' pictures in ' + shots);
  process.exit(0);
}

const jobs = [];
for (const scene of SCENES) for (const net of NETS) for (const band of Object.keys(WIDTHS)) jobs.push({ scene, net, band, press: net === 'ok' && ((band === 'phone' && ['first', 'ready', 'confirm', 'disputed'].includes(scene)) || (band === 'desktop' && ['signed', 'ruled'].includes(scene))) });
for (const scene of ['first', 'confirm', 'disputed']) for (const band of Object.keys(WIDTHS)) jobs.push({ scene, net: 'ok', band, langs: ['es', 'fr', 'ar', 'id'] });
jobs.sort((x, y) => !!y.press - !!x.press);
await Promise.all([1, 2, 3, 4, 5, 6].map(async () => {
  while (jobs.length) {
    const { scene, net, band, press, langs = ['zh', 'en'] } = jobs.shift();
    const t = await tab(b, server.origin, { env: { scene, net, still: true, press }, width: WIDTHS[band][0], height: WIDTHS[band][1] });
    await t.open('/?still');
    const r = await t.run('EW_SIM.draw(' + JSON.stringify(langs) + ', true)');
    const where = scene + ' ' + net + ' ' + band;
    for (const i of r.items) say(i.at + ' ' + i.lang + ', ' + where, i.kind + ': ' + i.detail);
    if (r.pages) {
      drawn += r.states * langs.length; screens = r.screens; states = r.states;
      for (const [k, list] of Object.entries(r.pages)) for (const p of list) for (const w of pageTrouble(k, p)) say(where, 'sample: ' + w);
      for (const [screen, steps] of Object.entries(r.used.steps)) for (const [name, u] of Object.entries(steps)) for (const w of stepArgs(screen, name, u)) say(where, 'step: ' + w);
    }
    for (const e of t.errors) say(where, 'console: ' + e);
    for (const o of t.outside) say(where, 'asked outside: ' + o);
    await t.close();
  }
}));
await b.close(); server.close();
for (const [k, p] of Object.entries(shape.pages)) if (p.states && !p.states.length) say(k, 'no states');
let bad = 0;
for (const [what, where] of all) {
  bad += 1;
  console.log(what + '\n    ' + where.size + ' times, first at ' + [...where][0]);
}
console.log(screens + ' screens, ' + states + ' sample states, ' + drawn + ' drawings: ' + (bad ? bad + ' troubles' : 'all right'));
process.exit(bad ? 1 : 0);
