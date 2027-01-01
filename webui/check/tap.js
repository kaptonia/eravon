import { browser, serve, sleep, tab } from './browser.js';

/* Real presses while the screen is still changing. */
const server = await serve({ env: { scene: 'confirm' } }), b = await browser();
const out = [];
const t = await tab(b, server.origin, { env: { scene: 'confirm' }, width: 390, height: 844 });
await t.open('/#/home');
const press = async (p) => { for (const type of ['mousePressed', 'mouseReleased']) await t.s('Input.dispatchMouseEvent', { type, x: p[0], y: p[1], button: 'left', clickCount: 1 }); };
const at = () => t.run('EW.router.cur.state');
const rest = async () => { for (let i = 0; i < 100; i++) { if (await t.run('!document.documentElement.matches(":active-view-transition") && !document.getAnimations().some((a) => a.playState === "running" && a.effect.getComputedTiming().iterations !== Infinity)')) return; await sleep(30); } };
const place = (js) => t.run('(() => { const r = (' + js + ').getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()');
const TIMES = 6;

await rest();
const tabs = [];
for (const i of [0, 1, 2, 3]) tabs.push(await place('[...document.querySelectorAll(".ev-tabs .ev-nav")][' + i + ']'));
let lost = 0, late = 0;
for (let i = 0; i < TIMES; i++) {
  await press(tabs[0]); await sleep(500); await rest();
  await press(tabs[1]); await sleep(90);
  if (!await t.run('document.getAnimations().some((a) => a.playState === "running")')) late += 1;
  await press(tabs[3]); await sleep(300); await rest();
  if (!/^settings/.test(await at())) lost += 1;
}
if (lost) out.push(lost + ' of ' + TIMES + ' presses on another tab were lost');
if (late === TIMES) out.push('no press came while the screen was changing');

await t.run('EW_SIM.at("order.await-confirm")'); await sleep(500); await rest();
const main = await place('document.querySelector("#ev-main .ev-key--main")');
late = 0;
for (let i = 0; i < TIMES; i++) {
  await t.run('EW_SIM.at("home.ready")'); await sleep(500); await rest();
  await t.run('EW.go("order.await-confirm")'); await sleep(90);
  if (!await t.run('document.documentElement.matches(":active-view-transition")')) late += 1;
  await press(main); await sleep(300); await rest();
  const now = await at();
  if (now !== 'order.await-confirm') { out.push('a main key was pressed for the visitor: ' + now); break; }
}
if (late === TIMES) out.push('no press came while the order was coming');
await press(main); await sleep(500); await rest();
if (!/^confirm-hand/.test(await at())) out.push('the main key does not work once the screen has come: ' + await at());
/* A screen that changes while it is still coming lets the movement end, and then shows what it says now. */
await t.run('EW_SIM.at("home.ready")'); await sleep(500); await rest();
await t.run('window.NOW = 0; EW.go("order.await-confirm")'); await sleep(90);
const cut = await t.run('(async () => { const moving = () => document.documentElement.matches(":active-view-transition"), was = moving(); EW.motion.page("morph", () => { window.NOW = moving() ? 1 : 2; }); await new Promise((r) => setTimeout(r, 30)); return [was, moving(), window.NOW]; })()');
await sleep(500); await rest(); cut.push(await t.run('window.NOW'));
if (cut.join() !== 'true,true,0,2') out.push('a change on a screen that was coming: ' + cut.join());
out.push(...t.errors);
await b.close(); server.close();
console.log(out.length ? out.join('\n') : TIMES + ' presses during a change reached their key, and ' + TIMES + ' on a main key waited to be made again');
process.exit(out.length ? 1 : 0);
