import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { tmpdir } from 'node:os';
import { browser, root, serve, tab } from './browser.js';
import { module } from './module.js';
import { files, pack } from './pack.js';

/* Each of these is refused, and the cell is named. */
async function cells(b, origin, own) {
  const chain = own.chains[1], put = (o) => ({ ...own, ...o }), mine = (o) => put({ eravon: { ...own.eravon, ...o } }), one = (o) => put({ chains: { 1: { ...chain, ...o } } });
  const without = (o, k) => { const rest = { ...o }; delete rest[k]; return rest; };
  const list = [
    ...['v', 'name', 'logo', 'home', 'back', 'langs', 'chains', 'theme', 'eravon'].map((k) => [without(own, k), k]),
    [put({ onload: 'x' }), 'onload'], [put({ name: '' }), 'name'], [put({ name: { zh: '店', xx: 'x' } }), 'name.xx'], [put({ name: 'a\u202eb' }), 'name'],
    [put({ logo: 'https://x.example/a.svg' }), 'logo'], [put({ logo: '../a.svg' }), 'logo'], [put({ logo: 'a.js' }), 'logo'], [put({ logoDark: 'data:x.svg' }), 'logoDark'],
    [put({ home: 'http://shop.example/' }), 'home'], [put({ home: 'javascript:alert(1)' }), 'home'], [put({ support: 'mailto:x' }), 'support'], [put({ domain: 'https://shop.example' }), 'domain'], [put({ domain: 'example' }), 'domain'], [put({ domain: 'shop.example; Path=/' }), 'domain'], [put({ domain: '.shop.example' }), 'domain'], [put({ back: 'https://shop.example/' }), 'back'], [put({ back: ['https://a.example', 7] }), 'back[1]'],
    [put({ langs: [] }), 'langs'], [put({ langs: ['zh', 'xx'] }), 'langs[1]'], [put({ langs: ['zh', 'zh'] }), 'langs[1]'], [put({ defaultLang: 'xx' }), 'defaultLang'],
    [put({ chains: {} }), 'chains'], [put({ chains: { base: chain } }), 'chains.base'], [one({ rpc: [] }), 'chains.1.rpc'], [one({ rpc: ['wss://a.example'] }), 'chains.1.rpc[0]'], [one({ logs: 'x' }), 'chains.1.logs'], [one({ sells: 'no' }), 'chains.1.sells'], [one({ logIndex: '' }), 'chains.1.logIndex'],
    [put({ theme: 'other' }), 'theme'], [put({ theme: 'constructor' }), 'theme'], [put({ theme: { brand: '#fff' } }), 'theme.brand'], [put({ theme: { brand: { light: '#fff' } } }), 'theme.brand.dark'], [put({ theme: { brand: { light: 'red', dark: '#fff' } } }), 'theme.brand.light'], [put({ theme: { brand: { light: '#fff;content:"x"', dark: '#fff' } } }), 'theme.brand.light'], [put({ theme: { brand: { light: '#fff', dark: '#fff', ink: '#fff' } } }), 'theme.brand.ink'], [put({ theme: { corner: '13em' } }), 'theme.corner'], [put({ theme: { corner: '99px' } }), 'theme.corner'], [put({ theme: { 'light-ink': '#fff' } }), 'theme.light-ink'],
    [mine({ trading: 'false' }), 'eravon.trading'], [mine({ relays: ['https://a.example'] }), 'eravon.relays[0]'], [mine({ api: { receipts: '', orders: '' } }), 'eravon.api.notifyBind'], [mine({ hook: 1 }), 'eravon.hook'], [mine({ market: 'http://shop.example' }), 'eravon.market'], [mine({ market: 'https://shop.example/keys' }), 'eravon.market'], [mine({ market: 'https://shop.example/' }), 'eravon.market'], [[], 'site.json'], [null, 'site.json']
  ];
  const good = [own, put({ name: 'Shop', theme: { brand: { light: '#2c6a53', dark: '#abc' }, corner: '13px' }, defaultLang: 'en', back: [] }), one({ sells: false }), without(without(own, 'support'), 'logoDark'), put({ theme: 'green' }), mine({ market: 'https://shop.example' }), mine({ market: undefined })];
  const t = await tab(b, origin, { lang: 'en' }), out = [];
  await t.open('/');
  const got = await t.run((all) => all.map((v) => { try { window.EW.readSite(JSON.stringify(v)); return null; } catch (e) { return e.cell; } }), list.map((x) => x[0]).concat(good));
  list.forEach(([, want], i) => { if (got[i] !== want) out.push('settings: ' + want + ' was answered with ' + got[i]); });
  good.forEach((_, i) => { if (got[list.length + i] !== null) out.push('good settings ' + i + ' were refused: ' + got[list.length + i]); });
  const look = await t.run((v) => { const EW = window.EW, was = EW.site, root = getComputedStyle(document.documentElement); EW.site = EW.readSite(JSON.stringify(v)); EW.applyTheme(); const a = root.getPropertyValue('--ev-light-key'); EW.site = was; EW.applyTheme(); return [a, root.getPropertyValue('--ev-light-key')]; }, good[1]);
  if (look[0] !== '#2c6a53' || look[1] === '#2c6a53') out.push('a theme of the site is not put on or not taken off: ' + look);
  await t.close();
  return out;
}
/* The line of README.md that prints the addresses for the policy, run on this package. */
function policy(dir, own) {
  const line = /^    (node -e .*)$/m.exec(readFileSync(join(root, 'README.md'), 'utf8'))[1];
  const r = spawnSync('/bin/sh', ['-c', line], { cwd: dir, encoding: 'utf8', env: { ...process.env, PATH: dirname(process.execPath) + ':' + process.env.PATH } });
  const want = [...new Set([...Object.values(own.chains).flatMap((c) => c.rpc.concat(c.logs || [])), ...own.eravon.relays, ...own.eravon.fileHosts, ...Object.values(own.eravon.api), 'https://api.cow.fi'].filter(Boolean).map((u) => new URL(u).origin))].sort();
  const said = r.stdout.trim().split(' ').slice(2).sort();
  return r.stdout.startsWith("connect-src 'self' ") && said.join() === want.join() ? [] : ['the line of README.md for the policy prints: ' + r.stdout + r.stderr];
}

let bad = 0, parts = 0;
const part = (name, out) => { parts += 1; if (out.length) bad += 1; console.log((out.length ? 'NOT ' : 'ok  ') + name + out.map((x) => '\n    ' + x).join('')); };
const text = [...files(root)].filter((p) => /\.(js|css|html|svg|json|md)$/.test(p)).map((p) => [relative(root, p), readFileSync(p, 'utf8')]);

part('every script parses', text.filter(([f]) => f.endsWith('.js')).flatMap(([f]) => { const r = spawnSync(process.execPath, ['--check', join(root, f)], { encoding: 'utf8' }); return r.status ? [r.stderr.split('\n').slice(0, 4).join(' ')] : []; }));
part('files taken from elsewhere are as they came', Object.entries(JSON.parse(readFileSync(join(root, 'check/from.json'), 'utf8'))).filter(([f, x]) => createHash('sha256').update(readFileSync(join(root, f))).digest('hex') !== x.sha256).map(([f, x]) => f + ' is not that of ' + x.from));
{
  /* Names and marks of others: each only in the files named here, each picture with its licence. */
  const NAMES = { metamask: 1, okx: 1, 'trust wallet': 1, bitget: 1, tokenpocket: 1, imtoken: 1, rainbowkit: 0, lobehub: 0, grok: 2, 'xai|spacex\\w*': 2 };
  const AT = [/^LICENSES\.txt$/, /^(screens\/agent-1\.js|img\/wallets\/|check\/|core-shape\.json)/, /^(screens\/(agent-[12]|ask-1|orders-3|settings-1)\.js|js\/ew\.icons\.js|js\/ev\.product\.js|i18n\/|check\/|core-shape\.json|README\.md)/];
  const licence = readFileSync(join(root, 'LICENSES.txt'), 'utf8'), pictures = [...files(join(root, 'img/wallets'))].map((p) => relative(join(root, 'img/wallets'), p));
  const listed = /img\/wallets\/(.*)/.exec(licence)[1].split(', '), held = text.filter(([f]) => f !== 'check/run.js');
  part('names and marks of others stand only where they are listed', [
    ...Object.entries(NAMES).flatMap(([n, at]) => held.filter(([f, s]) => new RegExp(n, 'i').test(s + f) && !AT[at].test(f)).map(([f]) => f + ' has ' + n)),
    ...pictures.filter((p) => !listed.includes(p)).map((p) => 'LICENSES.txt does not name ' + p), ...listed.filter((p) => !pictures.includes(p)).map((p) => 'LICENSES.txt names ' + p + ', which is not there'),
    ...(/Copyright \(c\) 2024 Rainbow\n/.test(licence) && /Copyright \(c\) 2023 LobeHub\n/.test(licence) && licence.includes('The above copyright notice and this permission notice shall be included') ? [] : ['LICENSES.txt has lost a notice'])
  ]);
}
part('no address outside sample names', text.flatMap(([f, s]) => [...s.matchAll(/\b(?:https?|wss?):\/\/([^/\s'"`<>)$:;\\|?*]+)/g)]
  .filter((m) => !/(^|\.)example$/.test(m[1]) && !['www.w3.org', '127.0.0.1', 'x', 'base'].includes(m[1]) && !(m[1] === 'api.cow.fi' && /^(README\.md|check\/)/.test(f)) && !(f === 'check/pay.js' && ['link.metamask.io', 'web3.okx.com', 'bkcode.vip', 'go.cb-w.com'].includes(m[1]))).map((m) => f + ': ' + m[0])));

{
  const words = {};
  const EW = { i18n: { add: (lang, table) => { words[lang] = Object.assign(words[lang] || {}, table); } } };
  const own = {}, ALONE = /Grok(?![ \u00a0]Bot)/;
  new Function('window', readFileSync(join(root, 'js/ev.product.js'), 'utf8'))(own);
  const LANGS = own.EW.product.langs.map((l) => l.id);
  for (const l of LANGS) new Function('window', readFileSync(join(root, 'i18n/words.' + l + '.js'), 'utf8'))({ EW });
  const holes = (s) => (s.match(/\{\d+\}/g) || []).sort().join();
  /* The core names the words of a note; those of an order that only the samples have are in check/words.js. */
  const named = [...readFileSync(join(root, 'core-shape.json'), 'utf8').matchAll(/"words": "\[=([^"\]]+)\]"/g)].flatMap((m) => m[1].split('|')), SAMPLE = ['BhNoteOwed', 'PhoneBhNoteOwed'];
  const used = text.filter(([f]) => /^(js|screens)\//.test(f)).map(([, s]) => s).join('\n') + named.map((k) => "'" + k + "'").join();
  part('words: six languages, the same values, all in use', (ALONE.test(readFileSync(join(root, 'README.md'), 'utf8')) ? ['Grok without Bot in README.md'] : []).concat(named.filter((k) => !SAMPLE.includes(k) && !words.zh[k]).map((k) => 'named by the core, and not there: ' + k), Object.keys(Object.assign({}, ...Object.values(words))).flatMap((k) => {
    for (const l of LANGS) {
      if (!words[l][k]) return ['not in ' + l + ': ' + k];
      if (holes(words[l][k]) !== holes(words.zh[k])) return ['different values in ' + l + ': ' + k];
      /* Grok is another product. */
      if (ALONE.test(words[l][k])) return ['Grok without Bot in ' + l + ': ' + k];
    }
    /* `t(word + 'Next')` is what to do about the one it follows. */
    return used.includes("'" + k + "'") || (k.endsWith('Next') && used.includes("'" + k.slice(0, -4) + "'") && new RegExp('t\\((word|w|W) \\+ .Next.').test(used)) ? [] : ['not used: ' + k];
  })));
}

{
  const dir = mkdtempSync(join(process.env.TMPDIR || tmpdir(), 'eravon-pack-')), out = [];
  let walks = null;
  try {
    const core = module();
    pack(join(dir, 'a'), core); pack(join(dir, 'b'), core);
    const all = (d) => [...files(join(dir, d))].map((p) => [relative(join(dir, d), p), readFileSync(p)]);
    const a = all('a'), again = all('b');
    if (a.length !== again.length || a.some(([f, x], i) => f !== again[i][0] || !x.equals(again[i][1]))) out.push('two packages of the same source differ');
    const server = await serve({ dir: join(dir, 'a'), fake: false }), b = await browser();
    for (const [path, state, says] of [['/', 'start', 'Sample Shop'], ['/#/home', 'start', 'Sample Shop'], ['/?e=x', 'site-entry.bad-link', '']]) {
      const t = await tab(b, server.origin, { lang: 'en' });
      await t.open(path);
      await t.run('new Promise((r) => setTimeout(r, 100))');
      const at = await t.run('EW.router.cur.state'), said = await t.run('document.body.textContent');
      if (at !== state) out.push(path + ' came to ' + at);
      if (!said.includes(says)) out.push(path + ' does not say: ' + says);
      out.push(...t.errors.map((e) => path + ' console: ' + e), ...t.outside.map((o) => path + ' asked outside: ' + o));
      await t.close();
    }
    const own = JSON.parse(readFileSync(join(dir, 'a', 'site.json'), 'utf8')), wrote = (d, v) => writeFileSync(join(d, 'site.json'), JSON.stringify(v));
    const other = async (name, path, change, state, names) => {
      const to = join(dir, name);
      cpSync(join(dir, 'a'), to, { recursive: true });
      change(to);
      const there = await serve({ dir: to, fake: false }), t = await tab(b, there.origin, { lang: 'en' });
      await t.s('Page.navigate', { url: there.origin + path });
      let at = null;
      for (let i = 0; i < 60 && at !== state; i++) {
        at = await t.run('(() => { const w = window.frames.length ? window.frames[0] : window; return w.EW && w.EW.router && w.EW.router.cur ? w.EW.router.cur.state : null; })()').catch(() => null);
        await new Promise((ok) => setTimeout(ok, 50));
      }
      if (at !== state) out.push(name + ' came to ' + at);
      if (names && !(await t.run('document.body.textContent')).includes(names)) out.push(name + ': the page does not name ' + names);
      await t.close(); there.close();
    };
    await other('no site settings', '/', (d) => rmSync(join(d, 'site.json')), 'site-entry.config-failed');
    await other('settings that are a script', '/', (d) => writeFileSync(join(d, 'site.json'), 'window.EW_SITE = {'), 'site-entry.config-failed');
    await other('settings of another version', '/', (d) => wrote(d, { ...own, v: 'eravon.web.site/2' }), 'site-entry.config-failed');
    await other('settings with a cell nobody knows', '/', (d) => wrote(d, { ...own, script: 'x.js' }), 'site-entry.config-failed', 'script');
    await other('trading off', '/', (d) => wrote(d, { ...own, eravon: { ...own.eravon, trading: false } }), 'start');
    out.push(...await cells(b, server.origin, own));
    if (/^[0-9a-f]{64} {2}(site\.json|img\/site-logo)/m.test(readFileSync(join(dir, 'a', 'MANIFEST.txt'), 'utf8'))) out.push('MANIFEST.txt lists what a site has of its own');
    if (/<script(?! (?:defer )?src="(?:js|i18n|screens)\/)/.test(readFileSync(join(dir, 'a', 'index.html'), 'utf8'))) out.push('index.html has a script of another kind');
    out.push(...policy(join(dir, 'a'), own));
    await other('no core', '/', (d) => rmSync(join(d, 'core.wasm')), 'site-entry.core-missing');
    await other('half a core', '/', (d) => writeFileSync(join(d, 'core.wasm'), core.subarray(0, core.length / 2)), 'site-entry.core-missing');
    await other('inside another page', '/outer.html', (d) => writeFileSync(join(d, 'outer.html'), '<!doctype html><iframe src="index.html"></iframe>'), 'site-entry.framed');
    await b.close(); server.close();
    walks = ['the core in the package', 'core.js', '--dir', join(dir, 'a')];
  } catch (e) { out.push(String(e.message)); }
  part('the package: the same twice, no samples, opens; without its core it says so', out);
  if (walks) script(...walks);
  rmSync(dir, { recursive: true, force: true });
}

{
  const out = [], server = await serve({}), b = await browser();
  const b64 = (x) => Buffer.from(x).toString('base64url');
  const link = '/?e=' + b64(JSON.stringify({ v: 'eravon.link/1', chainId: 8453, hash: '0x' + '5'.repeat(64) })) + '&back=';
  for (const [name, back, want] of [
    ['a listed address', 'https://shop.example/orders/7', 'https://shop.example/orders/7'],
    ['another site', 'https://shop.example.other.example/', null],
    ['a name before the site', 'https://shop.example' + '@' + 'other.example/', null],
    ['no https', 'http://shop.example/', null],
    ['a script', 'javascript:alert(1)', null]
  ]) {
    const t = await tab(b, server.origin, { lang: 'en' });
    await t.open(link + b64(back));
    const got = await t.run('[EW.entry.back, EW.entry.backRefused, EW.host.ready()]');
    if (got[0] !== want || got[1] !== (want === null) || !got[2]) out.push('back to ' + name + ': ' + JSON.stringify(got));
    await t.close();
  }
  const t = await tab(b, server.origin, { env: { scene: 'confirm' }, lang: 'en' });
  await t.open('/#/order?o=0');
  for (const how of ['() => Promise.reject(new Error("gone"))', '() => { throw new Error("gone"); }']) {
    const said = await t.run('(async () => { EW.toast.clear(); const at = EW.router.cur.state; EW.host.call = ' + how + '; EW.host.step("refresh"); await new Promise((r) => setTimeout(r, 200)); return [EW.router.cur.state === at, document.body.textContent.includes(EW.t("WStepFailed"))]; })()');
    if (!said[0] || !said[1]) out.push('a step that fails: ' + JSON.stringify(said));
  }
  const broke = await t.run('(async () => { const was = EW.screens.order.render; EW.screens.order.render = () => { throw new Error("a sample error"); }; EW.router.redraw(); await new Promise((r) => setTimeout(r, 300)); const m = document.getElementById("ev-main"), said = [EW.t("WBroken"), EW.t("WBrokenNext"), EW.t("LeftRefresh")].map((w) => m.textContent.includes(w)); const f = m.querySelector("details"); said.push(!f.open, f.textContent.includes("a sample error")); EW.screens.order.render = was; return said; })()');
  if (broke.includes(false)) out.push('a screen that cannot be drawn: ' + JSON.stringify(broke));
  await t.close(); await b.close(); server.close();
  part('a way back that is not listed is refused; a step that fails and a screen that breaks say so', out);
}

{
  /* A key for a wallet in the page is there only when there is such a wallet and the core can ask it. */
  const out = [], server = await serve({}), b = await browser();
  for (const [width, wallet, state, want] of [
    [390, false, 'pay-address.injected', null], [390, true, 'pay-address.injected', 'WFundsPayInApp'], [390, true, 'pay-address.wait', null],
    [1280, false, 'pay-address.injected', null], [1280, true, 'pay-address.injected', 'WFundsPayInjected'], [1280, true, 'pay-address.wait', null],
    [390, false, 'fee-gate.ext', null], [390, true, 'fee-gate.ext', 'WAfterFeeExtInApp'], [1280, false, 'fee-gate.ext', null], [1280, true, 'fee-gate.ext', 'WAfterFeeExtInjected']
  ]) {
    const t = await tab(b, server.origin, { env: { scene: 'paid', wallet, still: true }, width, height: 844 });
    await t.open('/');
    await t.run((s) => { window.EW_SIM.at(s); }, state); await new Promise((ok) => setTimeout(ok, 800));
    const got = await t.run(() => { const EW = window.EW, all = [...document.querySelectorAll('button')].map((x) => x.textContent); return [['WFundsPayInApp', 'WFundsPayInjected', 'WAfterFeeExtInApp', 'WAfterFeeExtInjected'].filter((w) => all.includes(EW.t(w))), all.includes(EW.t('BoOpenInWallet')), EW.router.cur.state]; });
    const where = state + ', ' + width + ' wide, ' + (wallet ? 'with' : 'without') + ' a wallet: ';
    if (got[0].join() !== (want || '')) out.push(where + 'the keys are ' + got[0]);
    if (got[2] !== state) out.push(where + 'the page is at ' + got[2]);
    if (!got[1]) out.push(where + 'no key for a wallet elsewhere');
    await t.close();
  }
  await b.close(); server.close();
  part('a wallet in the page is offered where there is one', out);
}

function script(name, file, ...args) {
  const r = spawnSync(process.execPath, [join(root, 'check', file), ...args], { encoding: 'utf8', maxBuffer: 1 << 26 });
  if (r.status === 2) { console.log(r.stdout + r.stderr); process.exit(2); }
  const lines = (r.stdout + r.stderr).trim().split('\n');
  part(name + ': ' + lines[lines.length - 1], r.status === 0 ? [] : lines.filter((l) => !/^ok /.test(l)));
}
for (const s of [['the network', 'net.js'], ['parts and main pages that change', 'switch.js'], ['themes', 'theme.js'], ['frames and words', 'frames.js'], ['presses while the screen changes', 'tap.js'], ['drawings', 'draw.js'], ['walks', 'walk.js'], ['walks in English', 'walk.js', '--lang', 'en'], ...['ar', 'es', 'fr', 'id'].map((l) => ['walks, ' + l, 'walk.js', '--lang', l])]) script(...s);
console.log(bad ? bad + ' of ' + parts + ' parts red' : 'all ' + parts + ' parts green');
process.exit(bad ? 1 : 0);
