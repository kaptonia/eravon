import { inflateSync } from 'node:zlib';
import { browser, root, serve, sleep, tab } from './browser.js';

/* Another part, another main page: what the glass shows, picture by picture. One light ground that slides, and never a
   second; words that are there in every picture; a bar that stays where it is; a slider that goes on from where it was. */
const dir = process.argv.includes('--dir') ? process.argv[process.argv.indexOf('--dir') + 1] : root;
const server = await serve({ dir }), b = await browser(), out = [];
let seen = 0;

/* A PNG of 8 bits with three or four channels. */
function pixels(png, wide) {
  let at = 8, w = 0, h = 0, n = 0;
  const parts = [];
  while (at < png.length) {
    const len = png.readUInt32BE(at), kind = png.toString('latin1', at + 4, at + 8), body = png.subarray(at + 8, at + 8 + len);
    if (kind === 'IHDR') { w = body.readUInt32BE(0); h = body.readUInt32BE(4); n = body[9] === 6 ? 4 : 3; }
    if (kind === 'IDAT') parts.push(body);
    at += 12 + len;
  }
  const raw = inflateSync(Buffer.concat(parts)), row = w * n, px = Buffer.alloc(row * h);
  for (let y = 0; y < h; y++) {
    const how = raw[y * (row + 1)], from = y * (row + 1) + 1, to = y * row;
    for (let i = 0; i < row; i++) {
      const a = i >= n ? px[to + i - n] : 0, up = y ? px[to + i - row] : 0, c = y && i >= n ? px[to + i - row - n] : 0, p = a + up - c;
      const pa = Math.abs(p - a), pb = Math.abs(p - up), pc = Math.abs(p - c);
      px[to + i] = raw[from + i] + (how === 1 ? a : how === 2 ? up : how === 3 ? (a + up) >> 1 : how === 4 ? (pa <= pb && pa <= pc ? a : pb <= pc ? up : c) : 0);
    }
  }
  /* Places are given as on a picture twice as wide as the window; a film may be smaller. */
  const s = w / wide;
  return { w, h, at: (x, y) => { x = Math.min(w - 1, Math.round(x * s)); y = Math.min(h - 1, Math.round(y * s)); const i = (y * w + x) * n; return [px[i], px[i + 1], px[i + 2]]; } };
}
const near = (a, c) => Math.abs(a[0] - c[0]) + Math.abs(a[1] - c[1]) + Math.abs(a[2] - c[2]) < 12;
/* The pieces of this colour on one line of the picture, across or down. */
function pieces(p, line, colour) {
  const list = []; let from = -1;
  for (let i = line.from; i <= line.to; i++) {
    const on = i < line.to && near(line.down ? p.at(line.at, i) : p.at(i, line.at), colour);
    if (on && from < 0) from = i;
    if (!on && from >= 0) { if (i - from > 12) list.push([from, i]); from = -1; }
  }
  return list;
}
/* How much is written in this place: words that are moved by part of a point keep it, words that fade lose it. */
function ink(p, r) { let n = 0; for (let y = r.top; y < r.bottom; y += 2) for (let x = r.left; x < r.right; x += 2) { const c = p.at(x, y); n += Math.max(0, 690 - c[0] - c[1] - c[2]); } return Math.round(n / 690); }

for (const [width, height] of [[390, 844], [1280, 800]]) {
  const t = await tab(b, server.origin, { env: { scene: 'disputed', wallet: false }, width, height });
  const film = [];
  b.on((d) => { if (d.method === 'Page.screencastFrame' && film.on) { film.push(d.params.data); } if (d.method === 'Page.screencastFrame') t.s('Page.screencastFrameAck', { sessionId: d.params.sessionId }).catch(() => {}); });
  await t.open('/');
  const press = async (js) => { const p = await t.run('(() => { const r = (' + js + ').getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()'); for (const type of ['mousePressed', 'mouseReleased']) await t.s('Input.dispatchMouseEvent', { type, x: p[0], y: p[1], button: 'left', clickCount: 1 }); };
  const rest = async () => { await sleep(120); for (let i = 0; i < 200; i++) { if (await t.run('!document.documentElement.matches(":active-view-transition") && !document.getAnimations().some((a) => a.playState === "running" && a.effect.getComputedTiming().iterations !== Infinity)')) break; await sleep(25); } await sleep(60); };
  const still = async () => pixels(Buffer.from((await t.s('Page.captureScreenshot', { format: 'png' })).data, 'base64'), width * 2);
  const record = async (go) => { film.length = 0; film.on = true; await t.s('Page.startScreencast', { format: 'png', everyNthFrame: 1 }); await go(); await rest(); await t.s('Page.stopScreencast'); film.on = false; seen += film.length; return film.map((x) => pixels(Buffer.from(x, 'base64'), width * 2)); };
  const box = (js) => t.run('(() => { const e = ' + js + '; if (!e) return null; const r = e.getBoundingClientRect(); return { left: Math.round(r.left * 2), right: Math.round(r.right * 2), top: Math.round(r.top * 2), bottom: Math.round(r.bottom * 2) }; })()');
  const say = (what) => out.push(width + ' wide, ' + what);

  const BAR = 'document.querySelector("#ev-main .ev-sticky .ev-seg")', cell = (i) => '[...document.querySelectorAll("#ev-main .ev-sticky .ev-seg-opt")][' + i + ']';
  await t.run('EW_SIM.at("order.disputed")'); await rest();
  const many = await t.run('document.querySelectorAll("#ev-main .ev-sticky .ev-seg-opt").length');
  /* What one press shows, from one part to the next. */
  const one = async (what, i) => {
    const before = await still(), bar = await box(BAR), thumb = await box(BAR + '.querySelector(".ev-seg-thumb")');
    const line = { at: bar.top + 12, from: bar.left + 2, to: bar.right - 2 }, lift = before.at((thumb.left + thumb.right) >> 1, line.at);
    const frames = await record(() => press(cell(i))), after = await still(), dock = await box('document.querySelector("#ev-main .ev-dock")');
    const body = { left: bar.left, right: bar.right, top: bar.bottom + 12, bottom: Math.min(height * 2, dock ? dock.top : 1e9) - 60 };
    if (frames.length < 5) say(what + ': only ' + frames.length + ' pictures');
    const least = Math.min(ink(before, body), ink(after, body)) * .7;
    frames.forEach((p, k) => {
      const n = pieces(p, line, lift).length, has = ink(p, body);
      if (n !== 1) say(what + ', picture ' + k + ' of ' + frames.length + ': ' + n + ' light grounds in the bar');
      if (has < least) say(what + ', picture ' + k + ' of ' + frames.length + ': the words are pale or gone, ' + has + ' of ' + Math.round(least / .7));
    });
    return { bar, dock, now: await box(BAR) };
  };
  const docks = [];
  for (const i of [1, 2, 3, 4, 0].filter((x) => x < many)) { const r = await one('part ' + i, i); if (r.dock) docks.push(r.dock.top + '-' + r.dock.bottom); else docks.push('none'); }
  if (new Set(docks).size > 1) say('the keys at the foot move from part to part: ' + docks.join(', '));

  /* The bar lies under the top, and the part that is pressed is shorter than what was scrolled. */
  await t.run('window.scrollTo(0, ' + BAR + '.getBoundingClientRect().top + window.scrollY + 160)'); await rest();
  const r = await one('scrolled, the part of the dispute', 2);
  if (Math.abs(r.bar.top - r.now.top) > 2) say('scrolled, the bar moved from ' + r.bar.top / 2 + ' to ' + r.now.top / 2);
  await t.run('window.scrollTo(0, 0)');

  /* Pressed again before it has come: everything takes four times as long, so that a leap shows. */
  await press(cell(0)); await rest();
  await t.run('EW.env.slow = 4; EW.applyLook();');
  const leaps = await t.run(async (n) => {
    const at = () => { const x = document.querySelector('#ev-main .ev-seg-thumb'); return x ? x.getBoundingClientRect().left : null; }, path = [];
    let on = true; (function look() { path.push(at()); if (on) requestAnimationFrame(look); })();
    for (let i = 1; i < n; i++) { document.querySelectorAll('#ev-main .ev-sticky .ev-seg-opt')[i].click(); await new Promise((ok) => setTimeout(ok, 160)); }
    await new Promise((ok) => setTimeout(ok, 2500)); on = false;
    const cellWide = document.querySelector('#ev-main .ev-seg-opt').offsetWidth;
    return path.slice(1).map((x, i) => x - path[i]).filter((d) => d < -2 || d > cellWide * .3).map((d) => Math.round(d));
  }, many);
  if (leaps.length) say('pressed again and again, the slider leaps: ' + leaps.join(', ') + ' px');
  await t.run('EW.env.slow = 1; EW.applyLook();');

  /* The main navigation. */
  await t.run('EW_SIM.at("home.ready")'); await rest();
  const phone = width < 720, NAV = phone ? '.ev-tabs' : '.ev-side-nav';
  for (const i of [1, 2, 3, 0]) {
    const before = await still(), nav = await box('document.querySelector("' + NAV + '")'), pill = await box('document.querySelector("' + NAV + ' .ev-nav-pill")');
    const line = phone ? { at: pill.bottom - 6, from: nav.left + 4, to: nav.right - 4 } : { at: pill.right - 16, from: nav.top, to: nav.bottom, down: true };
    const lift = phone ? before.at((pill.left + pill.right) >> 1, line.at) : before.at(line.at, (pill.top + pill.bottom) >> 1);
    const frames = await record(() => press('[...document.querySelectorAll("' + NAV + ' .ev-nav")][' + i + ']')), after = await still();
    const body = { left: phone ? 20 : nav.right + 40, right: width * 2 - 20, top: 150, bottom: phone ? nav.top - 40 : height * 2 - 60 }, least = Math.min(ink(before, body), ink(after, body)) * .7;
    if (frames.length < 5) say('main page ' + i + ': only ' + frames.length + ' pictures');
    frames.forEach((p, k) => {
      const n = pieces(p, line, lift).length, has = ink(p, body);
      if (n !== 1) say('main page ' + i + ', picture ' + k + ' of ' + frames.length + ': ' + n + ' grounds in the navigation');
      if (has < least) say('main page ' + i + ', picture ' + k + ' of ' + frames.length + ': the words are pale or gone, ' + has + ' of ' + Math.round(least / .7));
    });
  }
  out.push(...t.errors.map((e) => 'console: ' + e));
  await t.close();
}
await b.close(); server.close();
console.log(out.length ? out.join('\n') : seen + ' pictures of parts and main pages that change, at 2 widths: one ground, words in every one, nothing leaps');
process.exit(out.length ? 1 : 0);
