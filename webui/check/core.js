import { copyFileSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { browser, root, serve, sleep, tab } from './browser.js';
import { identityOf } from './identity.js';
import { module } from './module.js';
import { pageTrouble } from './shape.js';
import { stand } from './stand.js';
import { hands, visitor } from './visitor.js';

/* The core itself in the page: an identity made, kept, opened and brought back, by real clicks, files and downloads. */
const only = process.argv.slice(2).filter((a, i, all) => !a.startsWith('--') && !(all[i - 1] || '').startsWith('--'));
const flag = (n, d) => { const i = process.argv.indexOf('--' + n); return i > 0 ? process.argv[i + 1] : d; };
const PIN = '7k2m9q4x', NEXT = 'q8Wn3Tz5', PATH = "m/44'/60'/2'/1/0", LONGEST = 240000;
const LINK = '/?e=' + Buffer.from(JSON.stringify({ chainId: 8453, hash: '0x' + 'c'.repeat(64), tx: '0x' + 'a'.repeat(64), v: 'eravon.link/1' })).toString('base64url');
const files = mkdtempSync(join(process.env.TMPDIR || tmpdir(), 'eravon-core-'));

/* A way to reach what the page keeps to itself, and to break it. */
const REACH = `(function () {
  var make = WebAssembly.instantiate, compile = WebAssembly.compile;
  if (sessionStorage.getItem('small')) WebAssembly.compileStreaming = undefined;
  /* With "small" set, the memory may grow to 100 MB and no further. */
  WebAssembly.compile = function (b) {
    if (!sessionStorage.getItem('small')) return compile.call(WebAssembly, b);
    var from = new Uint8Array(b), at = 8, size, k, i;
    var num = function () { var n = 0, s = 0, x; do { x = from[at++]; n |= (x & 127) << s; s += 7; } while (x & 128); return n; };
    for (;;) { k = at; i = from[at++]; size = num(); if (i === 5) break; at += size; }
    var body = from.slice(at, at + size), max = [0xc0, 0x0c];
    body[1] = 1;
    return compile.call(WebAssembly, new Uint8Array([].concat(Array.from(from.slice(0, k)), 5, size + 2, Array.from(body), max, Array.from(from.slice(at + size)))));
  };
  WebAssembly.instantiate = function (m, i) { return make.call(WebAssembly, m, i).then(function (r) {
    var e = Object.assign({}, r.exports), tick = e.tick;     e.tick = function (n) { if (window.HALT) throw new WebAssembly.RuntimeError('unreachable'); return tick(n); };
    return { exports: e };
  }); };
  var put = IDBObjectStore.prototype.put;
  IDBObjectStore.prototype.put = function () { if (window.FULL && this.name === 'rows') throw new DOMException('full', 'QuotaExceededError'); return put.apply(this, arguments); };
  var date = Date.now; window.SKIP = 0; Date.now = function () { return date() + window.SKIP; };
  window.TOOK = []; document.addEventListener('DOMContentLoaded', function () { if (!window.EW) return; if (window.EvHost) { var begin = window.EvHost.start; window.EvHost.start = function (m, k) { return begin(m, k).then(function (x) { var own = x.step; x.step = function (n, a, w) { var r = own(n, a, w); if (/^(Quick|SetQuick|Purse)/.test(n)) TOOK.push('(' + n + ' ' + JSON.stringify((a.args || {}).why || r.fault || r['goto'] || r.ok) + ')'); return r; }; return x; }); }; } var h = window.EW.host, step = h.step; h.step = function (n, a, p, x) { var file = a && a.file && a.file.name; return step(n, a, p, x).then(function (r) { TOOK.push(n + (file ? ' ' + a.file.size : '') + ' ' + ((r && (r['goto'] || (r.fault && r.fault.code))) || 'done')); return r; }); }; });
  window.SEEN = {}; (function look() { requestAnimationFrame(function () { var p = document.querySelector('.ev-app'); if (p) SEEN[p.dataset.state] = 1; look(); }); })();
})();`;
const kept = () => new Promise((ok, no) => {
  const r = indexedDB.open('eravon.web'); r.onerror = () => no(r.error);
  r.onsuccess = () => { const d = r.result, rows = d.transaction('rows').objectStore('rows'), k = rows.getAllKeys(), v = rows.getAll(); v.onsuccess = () => { d.close(); ok(Object.fromEntries(k.result.map((x, i) => [x, Array.from(v.result[i])]))); }; };
});

const walks = [], walk = (name, opts, go) => walks.push({ name, opts, go });
const words = (v) => v.until('no words', () => v.t.run('(() => { const w = HANDS.quiet() ? [...document.querySelectorAll("#ev-main .ev-word-w")].map((x) => x.textContent.trim()) : []; return w.length === 12 && w.every(Boolean) ? w : null; })()'));
const fields = (v) => v.until('the page is not at rest', () => v.t.run('HANDS.quiet()'));
const same = (a, b, what) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(what + ': ' + JSON.stringify(a) + ', not ' + JSON.stringify(b)); };
const anchor = (v) => v.t.run('EW.host.snapshot("vault").anchor');
const drew = async (v, ...states) => { const seen = await v.t.run('SEEN'); for (const s of states) if (!seen[s]) throw new Error('never drawn: ' + s); };
const again = async (v, path, ...want) => { await v.t.open(path); await v.t.run(hands); return v.at(...want); };
/* The browser puts an empty file in the place first, and the real one over it. */
const saved = async (v, name) => {
  const f = await v.until('no file was saved', async () => { const all = readdirSync(v.dir); return !all.some((x) => x.endsWith('.crdownload')) && all.find((x) => x.startsWith('eravon-recovery') && statSync(join(v.dir, x)).size > 0); });
  const to = join(files, name + v.tag + '.eravon'); copyFileSync(join(v.dir, f), to); rmSync(join(v.dir, f)); return to;
};
const pick = async (v, ...list) => { await fields(v); const { root: top } = await v.t.s('DOM.getDocument'); const { nodeId } = await v.t.s('DOM.querySelector', { nodeId: top.nodeId, selector: 'input[type=file]' }); await v.t.s('DOM.setFileInputFiles', { nodeId, files: list }); };
const go = async (v, hash, ...want) => { await v.t.run((h) => { location.hash = h; }, hash); return v.at(...want); };
const notYet = (v) => v.sees('WNotOpen');
/* Everything this browser keeps holds nothing anyone else could read. */
const sealed = async (v, all, ...pins) => {
  const rows = await v.t.run(kept), who = identityOf(all, PATH), list = Object.entries(rows);
  if (!rows.vault) throw new Error('nothing is kept');
  const raw = Buffer.concat(list.flatMap(([k, b]) => [Buffer.from(k), Buffer.from(b)]).concat(Buffer.from(await v.t.run('JSON.stringify(Object.entries(localStorage))'))));
  const text = raw.toString('latin1').toLowerCase();
  const secrets = { 'the words': all.join(' '), 'four words in a row': all.slice(0, 4).join(' '), ...Object.fromEntries(pins.map((p, i) => ['passcode ' + i, p])) };
  for (const [what, b] of [['the key', who.key], ['the seed', who.seed]]) for (const form of ['hex', 'base64', 'base64url', 'latin1']) secrets[what + ' as ' + form] = b.toString(form).replace(/=+$/, '');
  for (const [what, s] of Object.entries(secrets)) if (text.includes(s.toLowerCase())) throw new Error('kept in the open: ' + what);
  return rows;
};

const checked = async (v) => {
  await v.at('start*'); await v.tap('WSetupNew'); await v.at('new-words'); await v.tap('IdShowNewWords'); await v.at('new-words.shown');
  const all = await words(v);
  await v.tap('IdDoCopied'); await v.at('new-check');
  await v.until('three words to fill in', () => v.t.run('HANDS.quiet() && document.querySelectorAll(".ev-word--pick").length === 3'));
  const picks = await v.t.run('[...document.querySelectorAll(".ev-word--pick .ev-word-n")].map((x) => Number(x.textContent) - 1)');
  for (let i = 0; i < 3; i++) await v.fill(i, i ? all[picks[i]] : all.includes('zebra') ? 'zoo' : 'zebra');
  await v.tap('WSetupContinue'); await v.at('new-check.wrong'); await v.fill(0, all[picks[0]]);
  await v.until('no tick on the right words', () => v.t.run('document.querySelectorAll(".ev-word--pick .ev-ic").length === 3'));
  await v.tap('WSetupContinue'); await v.at('passcode-set');
  return all;
};
const made = async (v) => {
  const all = await checked(v);
  await v.fill(0, PIN); await v.fill(1, NEXT); await v.tap('WSetupContinue'); await v.at('passcode-set.fail-differ');
  await v.fill(1, PIN); await v.tap('WSetupContinue'); await v.at('backup-file');
  await drew(v, 'passcode-set.busy');
  same(await anchor(v), identityOf(all, PATH).address, 'the address of these words');
  return all;
};
const setUp = async (v) => {
  const all = await made(v);
  await v.tap('WSetupFileGet'); await v.at('backup-file.made'); const file = await saved(v, 'first');
  await v.tap('WSetupContinue'); await v.at('setup-done*');
  return { all, file, who: await anchor(v) };
};
const settle = async (v) => { await v.tap('WizFinish'); await v.at('home.*'); };
const unlock = async (v, pin = PIN) => { await fields(v); await v.fill(0, pin); };

walk('an identity from nothing: words, passcode, file, lock, new passcode, words again, clear', { first: true, files: true }, async (v) => {
  const { all, file, who } = await setUp(v);
  if (readFileSync(file, 'latin1').includes(all[0] + ' ' + all[1])) throw new Error('the file has the words in the open');
  Object.assign(v.mine, { all, file, who });
  await settle(v); await sealed(v, all, PIN);
  const says = await v.t.run('HANDS.text()'); for (const w of ['SyncAgreed']) if (says.includes(await v.word(w))) throw new Error('nothing was read, and home says ' + w);
  await v.nav(3); await v.at('settings.backed'); await v.sees('WNotRead'); await v.sees('WSetBackupDone');
  const text = await v.t.run('HANDS.text()'); for (const w of ['=0 ETH', 'SyncAgreed']) if (text.includes(await v.word(w))) throw new Error('nothing was read, and the settings say ' + w);
  if (await v.t.run('EW.host.snapshot("settings").shown.net.some((n) => n.shade === "ok")')) throw new Error('nothing was read, and a network is said to be there');
  await v.tap('NavLock'); await v.at('unlock'); same(await v.t.run('EW.router.stack.length'), 1, 'nothing to go back to from the lock');
  await again(v, '/#/set-words', 'unlock'); await unlock(v, 'Wr0ngOne'); await v.at('unlock.wrong'); await v.sees('PinWrongLeft|4');
  await unlock(v); await v.at('set-words.ask'); await drew(v, 'unlock.busy'); await go(v, '#/home', 'home.*');
  await v.nav(3); await v.at('settings.backed'); await v.tap('PhoneSecSecurity'); await v.at('set-security.normal'); await v.sees('WSetQuickNone');
  await v.tap('ChangePinTitle'); await v.at('set-passcode.idle'); await v.fill(0, PIN); await v.fill(1, NEXT); await v.fill(2, NEXT); await v.tap('ChangePinTitle'); await v.at('set-passcode.redownload');
  await v.tap('WSetRecoveryGet'); await v.at('set-recovery.saved'); v.mine.second = await saved(v, 'second'); await sealed(v, all, PIN, NEXT);
  await go(v, '#/set-security', 'set-security.normal'); await v.tap('IdWordsTitle'); await v.at('set-words.ask'); await v.fill(0, NEXT); await v.tap('SetShow'); await v.at('set-words.shown');
  await fields(v); const at = await v.t.run('(() => { const k = document.querySelector("#ev-main .ev-key--main").getBoundingClientRect(); return [k.left + k.width / 2, k.top + k.height / 2]; })()');
  await v.t.s('Input.dispatchMouseEvent', { type: 'mousePressed', x: at[0], y: at[1], button: 'left', clickCount: 1 }); same(await words(v), all, 'the words shown again'); await v.t.s('Input.dispatchMouseEvent', { type: 'mouseReleased', x: at[0], y: at[1], button: 'left', clickCount: 1 });
  await v.tap('WizFinish'); await go(v, '#/backup-file', 'backup-file*'); await v.tap('WSetupFileGet'); await v.at('backup-file.made'); await saved(v, 'third');
  await pick(v, file); await v.at('backup-file.verify-bad'); await v.sees('WSetupVerifyOther'); await pick(v, v.mine.second); await v.at('backup-file.verify-ok');
  await go(v, '#/set-wipe', 'set-wipe.ask'); await v.fill(0, NEXT); await v.tap('WSetupWipeGo'); await v.at('set-wipe.done');
  same(await v.t.run(kept), {}, 'what is left after clearing'); await again(v, '/', 'start');
});
walk('another browser: the twelve words bring the same address', { after: true }, async (v) => {
  const { all, who } = v.mine;
  await v.at('start'); await v.tap('PinRecoverTitle'); await v.at('restore'); await v.tap('IdTabWords'); await v.at('restore-words');
  await fields(v); await v.fill(0, 'zikaron'); for (let i = 1; i < 12; i++) await v.fill(i, all[i]);
  await v.tap('WSetupContinue'); await v.at('restore-words.fail-strange'); await v.sees('WordsNotInList|1'); await v.fill(0, all[0]); await v.tap('WSetupContinue');
  await v.at('passcode-set'); await v.fill(0, NEXT); await v.fill(1, NEXT); await v.tap('WSetupContinue'); await v.at('restore-scan.receipts-fail'); await v.tap('WSetupContinue'); await v.at('backup-file'); same(await anchor(v), who, 'the address'); await sealed(v, all, NEXT);
});
walk('another browser: the recovery file brings the same address', { after: true }, async (v) => {
  const { all, file, who } = v.mine;
  await v.at('start'); await v.tap('PinRecoverTitle'); await v.at('restore'); await v.tap('WSetupRecoveryFile'); await v.at('restore-file');
  const no = join(files, 'no' + v.tag + '.eravon'); writeFileSync(no, 'nothing of ours'); await pick(v, no); await v.at('restore-file.picked'); await v.fill(0, PIN); await v.tap('WSetupContinue'); await v.at('restore-file.fail-not-ours');
  await pick(v, file); await v.at('restore-file.picked'); await v.fill(0, 'Wr0ngOne'); await v.tap('WSetupContinue'); await v.at('restore-file.fail-password');
  await v.fill(0, PIN); await v.tap('WSetupContinue'); await v.at('restore-file.opened'); await drew(v, 'restore-file.busy');
  await v.tap('PinRecoverTitle'); await v.at('restore-scan.fail'); await v.tap('WSetupContinue'); await v.at('backup-file'); same(await anchor(v), who, 'the address'); await sealed(v, all, PIN); await again(v, '/', 'unlock'); await unlock(v); await v.at('home.*');
});
walk('five wrong passcodes, counted across a reload; the words set a new one', {}, async (v) => {
  const all = await made(v), who = await anchor(v); await again(v, '/', 'unlock');
  for (const left of [4, 3]) { await unlock(v, 'Wr0ngOne'); await v.sees('PinWrongLeft|' + left); }
  await again(v, '/', 'unlock'); await unlock(v, 'Wr0ngOne'); await v.sees('PinWrongLeft|2'); await unlock(v, 'Wr0ngOne'); await v.at('unlock.last'); await unlock(v, 'Wr0ngOne'); await v.at('unlock.dead');
  await again(v, '/#/settings', 'unlock.dead'); await v.tap('WSetupForgotWords'); await v.at('restore-words'); await fields(v); for (let i = 0; i < 12; i++) await v.fill(i, all[i]); await v.tap('WSetupContinue');
  await v.at('passcode-set'); await v.fill(0, NEXT); await v.fill(1, NEXT); await v.tap('WSetupContinue'); await v.at('forgot.done'); same(await anchor(v), who, 'the address');
});
walk('no randomness, no words', {}, async (v) => {
  for (const [how, js] of [['refused', 'function () { throw new Error("none"); }'], ['all zeros', 'function (a) { return a.fill(0); }'], ['the same twice', 'function (a) { return a.fill(7); }']]) {
    await v.t.run('Object.defineProperty(crypto, "getRandomValues", { configurable: true, value: ' + js + ' })');
    await fields(v); await v.tap('WSetupNew');
    await v.at('new-words.fail-entropy').catch((e) => { throw new Error('randomness ' + how + ': ' + e.message); });
    same(await v.t.run('EW.host.snapshot("new-words").shownWords'), null, 'words'); same(await v.t.run(kept), {}, 'what is kept');
  }
  await v.t.run('delete crypto.getRandomValues'); await fields(v); await v.tap('WSetupNew'); await v.at('new-words'); 
});
walk('what the browser does not store has not happened', {}, async (v) => {
  await checked(v); await v.t.run('window.FULL = true'); await v.fill(0, PIN); await v.fill(1, PIN); await v.tap('WSetupContinue'); await v.at('passcode-set.fail-store'); await v.sees('WSetupStoreFail'); same(await v.t.run(kept), {}, 'what is kept');
  await v.t.run('window.FULL = false'); await v.fill(0, PIN); await v.fill(1, PIN); await v.tap('FlowRetry'); await v.at('backup-file'); await again(v, '/', 'unlock');
  await v.t.run('window.FULL = true'); await unlock(v); await v.sees('WFaultStore'); await v.sees('WFaultStoreNext'); await v.at('unlock');
  await v.t.run('window.FULL = false'); await unlock(v); await v.at('home.*');
});
walk('no memory for the passcode', {}, async (v) => {
  await made(v); await again(v, '/', 'unlock');
  await v.t.run('sessionStorage.setItem("small", 1)'); await again(v, '/', 'unlock');
  await unlock(v); await v.sees('WFaultMemory'); await v.sees('WFaultMemoryNext'); same(await v.t.run('EW.host.snapshot("vault").triesLeft'), 5, 'tries left');
  await v.t.run('sessionStorage.clear()'); await again(v, '/', 'unlock'); await unlock(v); await v.at('home.*');
});
walk('it locks by itself, also after the computer slept', {}, async (v) => {
  await made(v); await v.t.run('SKIP = 14 * 60000'); await go(v, '#/set-security', 'set-security.normal'); await v.t.run('document.dispatchEvent(new Event("visibilitychange"))'); await sleep(200); await v.at('set-security.normal');
  await v.t.run('SKIP += 14 * 60000'); await v.t.run('document.dispatchEvent(new KeyboardEvent("keydown", { key: "a" }))'); await sleep(200); await v.at('set-security.normal');
  await v.t.run('SKIP += 16 * 60000'); await v.t.run('document.dispatchEvent(new KeyboardEvent("keydown", { key: "a" }))'); await v.at('unlock');
  await unlock(v); await v.at('home.*'); await v.t.run('SKIP += 16 * 60000'); await go(v, '#/settings', 'unlock');
  await unlock(v); await v.at('home.*'); await v.t.run('SKIP += 16 * 60000'); await v.t.run('document.dispatchEvent(new Event("visibilitychange"))'); await v.at('unlock');
});
walk('one page at a time', {}, async (v) => {
  await made(v);
  const two = await v.more(); await two.at('start.other-tab'); await two.sees('WSetupOtherTab'); await two.tap('WSetupTakeOver'); await two.at('unlock');
  await v.at('start.other-tab'); same(await anchor(v), null, 'the page before still has the identity'); await unlock(two); await two.at('home.*');
  await v.tap('WSetupTakeOver'); await v.at('unlock'); await two.at('start.other-tab'); await two.t.close();
});
walk('a browser that keeps nothing', { before: 'Object.defineProperty(window, "indexedDB", { get: function () { return { open: function () { throw new DOMException("no", "SecurityError"); } }; } });' }, async (v) => { await v.at('start.storage-off'); await v.sees('WSetupStorageOff'); await go(v, '#/settings', 'start.storage-off'); });
walk('a browser that is too old', { before: 'Object.defineProperty(Navigator.prototype, "locks", { get: function () { return undefined; } });' }, async (v) => { await v.at('start.unsupported'); await v.sees('WSetupUnsupported'); });
walk('what was here is gone', {}, async (v) => {
  await made(v);
  await v.t.run(() => new Promise((ok, no) => { const r = indexedDB.open('eravon.web'); r.onerror = no; r.onsuccess = () => { const t = r.result.transaction('rows', 'readwrite'); t.objectStore('rows').clear(); t.oncomplete = () => { r.result.close(); ok(1); }; }; })); await again(v, '/', 'start.missing'); await v.sees('WSetupMissing');
});
walk('a payment link before there is an identity', { path: LINK }, async (v) => {
  await v.at('entry.need-key'); await v.tap('WizardNext'); await v.at('start.pending'); await v.tap('WSetupNew'); await v.at('new-words'); await v.t.open('/'); await v.t.run(hands);
  await setUp(v); await again(v, LINK, 'unlock.pending'); await unlock(v); await v.at('entry.fail-down'); await v.sees('ErrECHAINTRANSPORT'); await v.tap('WPayGoNetwork'); await v.at('set-network*');
});
const COOKIES = 'window.MARKS = []; Object.defineProperty(Document.prototype, "cookie", { configurable: true, get: function () { return ""; }, set: function (c) { MARKS.push(c); } });';
const THERE = 'ew=1; Domain=shop.example; Secure; SameSite=Lax; Max-Age=34560000; Path=/', NOT_THERE = 'ew=; Domain=shop.example; Secure; SameSite=Lax; Max-Age=0; Path=/';
walk('what the visitor came for stays with the tab; the site learns that there is a wallet', { path: LINK + '&gas=210', before: COOKIES }, async (v) => {
  const marks = () => v.t.run('MARKS.slice(-1)'), asked = () => v.t.run('sessionStorage.getItem("eravon.web.asked")'), drawn = async (...want) => { await v.t.run('window.WAS = 1; location.reload()').catch(() => {}); await v.until('not drawn anew', () => v.t.run('!window.WAS && !!(window.EW && EW.host && EW.host.ready())').catch(() => false)); await v.t.run(hands); return v.at(...want); };
  await v.at('entry.need-key'); same(await marks(), [NOT_THERE], 'the mark without a wallet'); same(await v.t.run('[EW.entry.gas, location.search]'), ['210', ''], 'the fee asked for, and the address');
  await drawn('entry.need-key'); same(await v.t.run('EW.entry.gas'), '210', 'the fee asked for, drawn anew');
  await v.tap('WizardNext'); await v.at('start.pending'); await setUp(v); same(await marks(), [THERE], 'the mark with a wallet');
  await drawn('unlock.pending'); same(await marks(), [THERE], 'the mark, opened again');
  await v.t.run('sessionStorage.setItem("eravon.web.asked", "e=%%%25&n=x")'); await drawn('unlock'); same(await asked(), null, 'a request that is broken');
  await again(v, LINK, 'unlock.pending'); await again(v, LINK + '&n=1&ship=1', 'unlock.pending'); if (!/ship=1/.test(await asked())) throw new Error('the newer link did not take the place of the older');
  /* A tab that is brought back has its keeping and its place in the history, as here; one that is opened anew has not. */
  await v.t.run('sessionStorage.setItem("was", JSON.stringify([sessionStorage.getItem("eravon.web.asked"), history.state]))'); await again(v, '/', 'unlock');
  await v.t.run('(() => { const [q, s] = JSON.parse(sessionStorage.getItem("was")); sessionStorage.clear(); sessionStorage.setItem("eravon.web.asked", q); history.replaceState(s, ""); })()'); await drawn('unlock.pending'); same(await v.t.run('EW.entry.ship'), true, 'what a tab that is brought back asks for');
  await again(v, '/#/orders', 'unlock'); await unlock(v); await v.at('orders.*'); same(await v.t.run('EW.router.stack.length'), 1, 'nothing to go back to');
  await again(v, LINK, 'unlock.pending'); await unlock(v); await v.at('entry.fail-down'); await v.tap('WBackTo|' + await v.t.run('EW.siteName()')); await v.until('did not leave', () => v.t.run('!window.EW').catch(() => true));
  await again(v, '/', 'unlock'); same(await asked(), null, 'a request that was given up'); await unlock(v); await v.at('home.*');
  await go(v, '#/set-wipe', 'set-wipe.ask'); await v.fill(0, PIN); await v.tap('WSetupWipeGo'); await v.at('set-wipe.done'); same(await marks(), [NOT_THERE], 'the mark after clearing');
});
walk('a link of a chain the site does not serve', { path: '/?e=' + Buffer.from(JSON.stringify({ chainId: 56, hash: '0x' + 'c'.repeat(64), tx: '0x' + 'a'.repeat(64), v: 'eravon.link/1' })).toString('base64url') }, async (v) => { await v.at('entry.fail-chain'); });
walk('every screen the core does not have says so and leads back', {}, async (v) => {
  await v.t.s('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
  await made(v); const all = await v.t.run('Object.keys(EW.screens).filter((k) => k !== "site-entry")'), have = [];
  for (const s of all) {
    await v.t.run((x) => { EW.router.show(x, { by: 'direct' }); }, s); const at = await v.t.run('EW.router.cur.state');
    if (!await v.t.run('!!EW.router.cur.def.absent')) { have.push(s); continue; }
    if (at.split('.')[0] !== s) { if (at !== 'home.*') throw new Error(s + ' led to ' + at); have.push(s); continue; }
    await fields(v); await notYet(v);
    const said = await v.t.run('document.getElementById("ev-root").textContent');
    for (const w of ['SyncAgreed', '=0 ETH', '=undefined', '=null']) if (said.includes(await v.word(w))) throw new Error(s + ' says ' + w);
    if (!await v.t.run('[...document.querySelectorAll("#ev-main button, .ev-tabs button, .ev-side button")].some((e) => e.getClientRects().length && !e.disabled)')) throw new Error(s + ' leads nowhere');
  }
  if (have.length < 65 || all.length - have.length > 30) throw new Error('the core has ' + have.length + ' of ' + all.length + ': ' + have.join(' '));
  await v.t.run('EW.router.show("orders", { by: "direct" })'); await fields(v); await v.t.run('EW.host.step("QuickEnable")'); await v.sees('WNotOpen');
});
/* The box of one cell of the address form: those that are picked from a list have none. */
const cell = async (v, field, text) => { const i = await v.t.run((f) => window.EW.host.snapshot('ship-form').form.cells.filter((c) => !c.pick).findIndex((c) => c.field === f), field); await v.fill(i, text); };
const mail = (v, live) => v.until('the relays are not ' + live, () => v.t.run((l) => { const s = window.EW.host.snapshot('set-stations') || window.EW.host.snapshot('msg-inbox'); const all = s.shown.post ? s.shown.post.inbox : s.shown.status.inbox; return all.length > 0 && all.every((x) => x.live === l); }, live), 20000);
walk('messages and shipping addresses, with a relay on this computer', { mail: true }, async (v) => {
  const { all, who } = await setUp(v), line = v.t.line; await v.tap('WizFinish'); await v.at('home.*');
  await v.nav(2); await v.at('msg-inbox.not-set-up'); same(line.opened, 0, 'lines before the messages are on');
  await v.t.run('window.FULL = true'); await v.tap('MsgSetUpKey'); await v.sees('WFaultStore'); await v.at('msg-inbox.not-set-up'); same([line.opened, line.said], [0, 0], 'lines and frames when nothing was stored'); await v.t.run('window.FULL = false');
  await v.tap('MsgSetUpKey'); await v.at('msg-inbox.empty'); await mail(v, 'ok');
  await v.until('another member does not find this one', () => /"state":"ok"/.test(post.find(who)), 15000);
  const foreign = [...line.urls].filter((u) => !/^wss:/.test(u)); same(foreign, [], 'lines that are not wss');
  line.down = true; line.cut(); await v.at('msg-inbox.relay-down'); await v.sees('WMsgRelayDown'); line.down = false; await v.at('msg-inbox.empty'); await mail(v, 'ok');
  await v.nav(3); await v.at('settings*'); await v.tap('MsgRelays'); await v.at('set-stations.normal');
  await v.tap('LeftRefresh'); await v.until('the file servers were not asked', () => line.asked.some((x) => x.startsWith('HEAD '))); await v.at('set-stations.normal'); await v.until('a file server has no answer', () => v.t.run('EW.host.snapshot("set-stations").shown.post.files.every((x) => x.state === "ok")'));
  await v.tap('MsgAddRelay'); await v.at('set-station-add.idle'); await v.fill(0, 'http://relay-new.example'); await v.tap('ReadNetAdd'); await v.at('set-station-add.bad'); await v.fill(0, 'wss://relay-new.example'); await v.tap('ReadNetAdd'); await v.at('set-stations.*'); await v.sees('=wss://relay-new.example'); await v.at('set-stations.normal');
  await v.tap('MsgAddRelay'); await v.at('set-station-add.idle'); await v.fill(0, 'wss://relay-new.example'); await v.tap('ReadNetAdd'); await v.at('set-station-add.dup'); await v.tap('CfBack'); await v.at('set-stations.normal');
  if (await v.t.run('EW.band() === "phone"')) { await v.nav(3); await v.at('settings*'); }
  await v.tap('ShipOne'); await v.at('ship-book.empty'); await v.tap('ShipAdd'); await v.at('ship-form.new-first'); await v.tap('ReadNetSave'); await v.at('ship-form.bad');
  await v.tap('=' + await v.t.run('EW.host.snapshot("ship-form").form.countryName')); await v.at('ship-country.ok'); await v.fill(-1, '英国'); await v.tap('=' + await v.t.run('EW.host.snapshot("ship-country").countries.find((c) => c.code === "GB").name')); await v.at('ship-form*');
  await v.until('the country was not taken', () => v.t.run('EW.host.snapshot("ship-form").form.countryName === EW.host.snapshot("ship-country").countries.find((c) => c.code === "GB").name'));
  for (const [f, x] of [['label', 'Home'], ['name', 'Xiaoman Lin'], ['phone', '7700 900123'], ['line1', '1 Example Street'], ['city', 'London'], ['postcode', 'SW1A 1AA']]) await cell(v, f, x);
  await v.t.run('window.FULL = true'); await v.tap('ReadNetSave'); await v.at('ship-form.save-fail'); await v.t.run('window.FULL = false'); await v.tap('ReadNetSave'); await v.at('ship-book.*'); await v.sees('=Home');
  await v.tap('ShipAdd'); await v.at('ship-form.new'); for (const [f, x] of [['label', 'Office'], ['name', 'Xiaoman Lin'], ['phone', '7700 900124'], ['line1', '2 Example Street'], ['city', 'Leeds'], ['postcode', 'LS1 1AA']]) await cell(v, f, x);
  await v.tap('ShipSetDefault'); await v.tap('ReadNetSave'); await v.at('ship-book.*'); const book = () => v.t.run('EW.host.snapshot("ship-book").ship.rows.map((r) => [r.label, r.town, r.default])'); same((await book()).map((r) => [r[0], r[2]]), [['Home', false], ['Office', true]], 'the addresses');
  await v.tap('=Home'); await v.at('ship-form.edit'); await cell(v, 'city', 'York'); await v.tap('ReadNetSave'); await v.at('ship-book.*'); if (!(await book())[0][1].includes('York')) throw new Error('the address was not changed');
  await v.tap('=Office'); await v.at('ship-form.edit'); await v.tap('SetRemove'); await v.at('ship-form.delete-ask'); await v.tap('SetRemove'); await v.at('ship-book.*'); await v.until('the address is still there', async () => (await book()).length === 1);
  const rows = await sealed(v, all, PIN), open = Buffer.concat(Object.values(rows).map((x) => Buffer.from(x))).toString('latin1') + Object.keys(rows).join(' ');
  for (const w of ['Xiaoman', 'Example Street', 'SW1A', '7700', 'relay-new']) if (open.includes(w)) throw new Error('kept in the open: ' + w);
  await v.nav(3); await v.at('settings*'); await v.tap('NavLock'); await v.at('unlock'); await v.until('a line stands open', () => line.open() === 0); const opened = line.opened; await sleep(2500); same(line.opened, opened, 'lines opened while locked');
  await unlock(v); await v.at('home.*'); await v.until('no line opened again', () => line.open() > 0); await go(v, '#/ship-book', 'ship-book.*'); await v.sees('=Home'); await go(v, '#/set-stations', 'set-stations.*'); await v.sees('=wss://relay-new.example'); await mail(v, 'ok');
  await v.tap('LeftRefresh'); await v.t.run('EW.router.show("settings", { by: "direct" }); EW.host.step("Lock")'); await v.at('unlock'); await fields(v); if (await v.t.run('!!document.querySelector("[aria-busy=true]")')) throw new Error('something still turns after the lock');
  await unlock(v); await v.at('home.*'); await go(v, '#/set-stations', 'set-stations.*'); await v.tap('MsgMaster'); await v.at('set-stations.off'); await v.until('a line stands open with the messages off', () => line.open() === 0);
});
walk('a page that is taken over lets its lines go', { mail: true }, async (v) => {
  await made(v); await go(v, '#/msg-inbox', 'msg-inbox.not-set-up'); await v.tap('MsgSetUpKey'); await v.at('msg-inbox.empty'); await v.until('no line', () => v.t.line.open() > 0);
  const two = await v.more(); await two.at('start.other-tab'); await two.tap('WSetupTakeOver'); await two.at('unlock'); await v.at('start.other-tab'); await v.until('a line stands open', () => v.t.line.open() === 0); await two.t.close();
});
walk('a site turns its notifications on, says no, and hears nothing more', {}, async (v) => {
  const { who } = await setUp(v), page = '#/set-notify', bell = () => v.t.run('EW.host.snapshot("home").away.notify');
  const asks = async (n) => { await v.tap('WSetNotifyAt|' + await v.t.run('EW.siteName()')); await left(v, n); const u = new URL(v.left.at(-1)), q = u.searchParams; same([u.origin + u.pathname, q.get('address'), q.get('back')], ['https://shop.example/notify/bind', who.toLowerCase(), v.origin + '/'], 'what the site is told'); if (!/^[0-9a-f]{32}$/.test(q.get('state'))) throw new Error('no mark to know the answer by: ' + u); return q.get('state'); };
  const back = async (q, ...want) => { await again(v, '/?' + q, 'unlock'); if (await v.t.run('/notify=|state=/.test(location.href)')) throw new Error('the answer stays in the address'); await unlock(v); await v.at(...want); };
  await v.tap('WizFinish'); await v.at('home.*'); same(await bell(), 'off', 'at home, before'); await go(v, page, 'set-notify.unbound');
  /* It does not come back: nothing waits, and it is asked anew. */
  await asks(1); await again(v, '/', 'unlock'); await unlock(v); await v.at('home.*'); await go(v, page, 'set-notify.unbound');
  await back('notify=no&state=' + await asks(2), 'set-notify.bind-fail'); await v.sees('WSetNotifyFail');
  const state = await asks(3); await back('notify=on&state=' + 'ab'.repeat(16), 'set-notify.bind-fail');
  await back('notify=on&state=' + state, 'set-notify.bound'); await v.sees('WSetNotifyOn');
  await again(v, '/', 'unlock'); await unlock(v); await v.at('home.*'); same(await bell(), 'on', 'at home, after'); await v.sees('WOrdNotifyIs|' + await v.t.run('EW.siteName()')); await go(v, page, 'set-notify.bound');
});
walk('what waits for the chain says so', { mail: true, path: '/' }, async (v) => {
  await made(v); await go(v, '#/msg-inbox', 'msg-inbox.not-set-up'); await v.tap('MsgSetUpKey'); await v.at('msg-inbox.empty');
  await go(v, '#/chat?n=0', 'chat.fail-no-case'); await go(v, '#/evidence?n=0', 'evidence.empty');
  const a = join(files, 'a' + v.tag + '.txt'), c = join(files, 'c' + v.tag + '.txt'); writeFileSync(a, 'one'); writeFileSync(c, 'two'); await pick(v, a, c);
  await v.at('evidence.picked'); await v.until('two files', () => v.t.run('EW.host.snapshot("evidence").evidence.files.length === 2'));
  await go(v, '#/evidence-outbox?n=0', 'evidence-outbox.empty'); await go(v, '#/ship-send?n=0', 'ship-send.empty');
});
/* A face or a finger, by the authenticator that the browser has for trying it. A page is known by its name there, so these
   are at localhost. */
const eye = async (v, good = true) => { await v.t.s('WebAuthn.enable'); const { authenticatorId } = await v.t.s('WebAuthn.addVirtualAuthenticator', { options: { protocol: 'ctap2', ctap2Version: 'ctap2_1', transport: 'internal', hasResidentKey: true, hasUserVerification: true, hasPrf: true, isUserVerified: good, automaticPresenceSimulation: true } }); return { off: () => v.t.s('WebAuthn.removeVirtualAuthenticator', { authenticatorId }), clear: () => v.t.s('WebAuthn.clearCredentials', { authenticatorId }), all: async () => (await v.t.s('WebAuthn.getCredentials', { authenticatorId })).credentials.length }; };
/* The visitor closes what the system asks, as the browser says it. */
const closes = (v, yes) => v.t.run((y) => { const c = navigator.credentials; if (y) c.get = () => Promise.reject(new DOMException('closed', 'NotAllowedError')); else delete c.get; }, yes);
const quickKept = async (v) => (await v.t.run(kept)).quick !== undefined;
walk('a face or a finger: turned on, unlocks, refused, and gone from the device', { named: true, path: null }, async (v) => {
  /* First a face that is not known to the device, then one that is. */
  const other = await eye(v, false); await again(v, '/', 'start');
  const all = await checked(v); await v.fill(0, PIN); await v.fill(1, PIN); await v.tap('WSetupContinue'); await v.at('quick-unlock');
  await v.tap('WSetupQuickDo'); await v.at('quick-unlock.fail'); await v.sees('WSetupQuickFail'); same(await quickKept(v), false, 'something is kept of what was refused');
  await other.off(); const e = await eye(v); await v.tap('FlowRetry'); await v.at('quick-unlock.done'); await v.at('backup-file'); await drew(v, 'quick-unlock.busy'); same([await e.all(), await quickKept(v)], [1, true], 'the passkey and what is sealed with it'); await sealed(v, all, PIN);
  await again(v, '/', 'unlock.quick'); await v.tap('WSetupQuickTitle'); await v.at('home.*'); await drew(v, 'unlock.quick-busy');
  await v.nav(3); await v.at('settings*'); await v.tap('NavLock'); await v.at('unlock.quick'); await closes(v, true); await v.tap('WSetupQuickTitle'); await v.at('unlock.quick-fail'); await v.sees('WSetupQuickMissed');
  await unlock(v, 'Wr0ngOne'); await v.at('unlock.wrong'); await closes(v, false); await v.tap('WSetupQuickTitle'); await v.at('home.*');
  /* A passkey that is no longer on the device gives nothing, and the passcode still opens. */
  await v.nav(3); await v.at('settings*'); await v.tap('NavLock'); await v.at('unlock.quick'); await e.clear(); await v.tap('WSetupQuickTitle'); await v.at('unlock.quick-fail', 'unlock.quick-gone'); await unlock(v); await v.at('home.*');
  /* Taken off in the settings, and put on again there with the passcode. */
  await go(v, '#/set-security', 'set-security.normal'); await v.tap('WSetQuick'); await v.tap('WSetQuickOff'); await v.until('it is still kept', async () => !(await quickKept(v)));
  await v.tap('WSetQuick'); await v.fill(0, 'Wr0ngOne'); await v.tap('WSetQuickDo'); await v.sees('PinWrongLeft|4'); await v.fill(0, PIN); await v.tap('WSetQuickDo'); await v.until('it was not put on', () => quickKept(v)); await v.sees('WSetQuickHere'); await sealed(v, all, PIN);
  await again(v, '/', 'unlock.quick'); await v.tap('WSetupQuickUsePin'); await v.at('unlock'); await unlock(v); await v.at('home.*');
});
walk('what a passkey sealed for another wallet does not open this one', { named: true, path: null }, async (v) => {
  const e = await eye(v); await again(v, '/', 'start'); await checked(v); await v.fill(0, PIN); await v.fill(1, PIN); await v.tap('WSetupContinue'); await v.at('quick-unlock'); await v.tap('WSetupQuickDo'); await v.at('backup-file');
  await v.t.run(() => new Promise((ok, no) => { const r = indexedDB.open('eravon.web'); r.onerror = no; r.onsuccess = () => { const t = r.result.transaction('rows', 'readwrite'), o = t.objectStore('rows'), g = o.get('quick'); g.onsuccess = () => { const b = new Uint8Array(g.result); b[b.length - 1] ^= 1; o.put(b, 'quick'); }; t.oncomplete = () => { r.result.close(); ok(1); }; }; }));
  await again(v, '/', 'unlock.quick'); await v.tap('WSetupQuickTitle'); await v.at('unlock.quick-gone'); await v.sees('WSetupQuickGone'); same(await quickKept(v), false, 'what opened nothing is still kept'); await unlock(v); await v.at('home.*');
});
/* A site that asks for a sign-in or for a proof. Where it goes back to is answered here. */
const SITE_BACK = 'https://shop.example/signin.html', ask = (kind, o = {}) => '/?ask=' + kind + '&n=' + (o.n || 'Sample0123456789') + '&x=' + (Math.round(Date.now() / 1000) + (o.in ?? 600)) + (kind === 'prove' ? '&a=' + o.a + '&u=' + (o.u || 'walker') : '') + '&back=' + Buffer.from(o.back || SITE_BACK).toString('base64url');
const left = (v, n) => v.until('did not leave for the site', async () => v.left.length >= n && await v.t.run('!window.EW').catch(() => false));
walk('a site asks to sign in: signed, turned down, a stranger, too late', { path: ask('login') }, async (v) => {
  await v.at('ask-login.no-wallet'); if (await v.t.run('/ask=|back=/.test(location.href)')) throw new Error('the question stays in the address');
  await v.tap('WAgentNewWallet'); await v.at('new-words'); await v.tap('IdShowNewWords'); await v.at('new-words.shown'); const all = await words(v); await v.tap('IdDoCopied'); await v.at('new-check');
  await v.until('three words to fill in', () => v.t.run('HANDS.quiet() && document.querySelectorAll(".ev-word--pick").length === 3')); const picks = await v.t.run('[...document.querySelectorAll(".ev-word--pick .ev-word-n")].map((x) => Number(x.textContent) - 1)'); for (let i = 0; i < 3; i++) await v.fill(i, all[picks[i]]);
  await v.tap('WSetupContinue'); await v.at('passcode-set'); await v.fill(0, PIN); await v.fill(1, PIN); await v.tap('WSetupContinue'); await v.at('backup-file'); await v.tap('WSetupFileGet'); await v.at('backup-file.made'); await v.tap('WSetupContinue'); await v.at('setup-done.pending');
  await v.tap('WSetupContinue'); await v.at('ask-login'); await v.sees('=shop.example'); await v.sees('LgWarn'); const who = (await anchor(v)).toLowerCase();
  await v.tap('LgOk'); await left(v, 1); const u = new URL(v.left.at(-1)); same(u.origin + u.pathname, SITE_BACK, 'where it went back to');
  if (!u.href.toLowerCase().includes(who) || !/0x[0-9a-f]{130}/i.test(decodeURIComponent(u.href))) throw new Error('no address or no signature goes back: ' + u.href);
  await again(v, ask('login'), 'ask-login.locked'); await v.tap('WSetupUnlockTitle'); await v.at('unlock.pending'); await unlock(v); await v.at('ask-login'); await v.tap('CfBack'); await left(v, 2); same(v.left.at(-1), 'https://shop.example/', 'where it went when turned down');
  for (const [o, state] of [[{ back: 'https://other.example/in' }, 'stranger'], [{ in: -5 }, 'expired'], [{ in: 7200 }, 'bad'], [{ n: 'x' }, 'bad']]) await again(v, ask('login', o), 'ask-login.' + state);
  same(v.left.length, 2, 'something went out for a question that was not taken');
  await again(v, ask('prove', { a: '0x' + '1'.repeat(40) }), 'ask-prove.not-held');
  await again(v, ask('prove', { a: who }), 'ask-prove.locked'); await v.tap('WSetupUnlockTitle'); await v.at('unlock.pending'); await unlock(v); await v.at('ask-prove'); await v.sees('=walker'); await v.sees('PvWarn'); await v.tap('GoodsTabConfirm'); await left(v, 3); if (!/0x[0-9a-f]{130}/i.test(decodeURIComponent(v.left.at(-1)))) throw new Error('no signature goes back');
  await again(v, '/', 'unlock');
});
walk('a proof without a wallet here: only one that is brought back can give it', { path: ask('prove', { a: '0x' + '1'.repeat(40) }) }, async (v) => { await v.at('ask-prove.no-wallet'); if ((await v.t.run('HANDS.text()')).includes(await v.word('WAgentNewWallet'))) throw new Error('a new wallet is offered'); await v.tap('PinRecoverTitle'); await v.at('restore'); });
/* A key for Grok Bot, as far as it goes without a chain. The market answers what `v.market` says; every key it was sent is in `v.posts`. */
const b64 = (x) => Buffer.from(x).toString('base64url'), SOON = Math.round(Date.now() / 1000) + 3000, HALF = Buffer.alloc(32, 9).toString('base64url');
const pair = (o = {}) => '/#pair=' + (o.half || HALF) + '&id=' + (o.id || '00112233aabbccdd') + '&seat=' + (o.seat || 'buyer') + '&x=' + (o.x || SOON);
const PAY_TO = '0x' + '5a'.repeat(20), MARKET = 'market.example';
const gone = async (v) => { if (await v.t.run('/pair=|wallet=|topup=/.test(location.href)')) throw new Error('the request stays in the address'); };
/* A purse in the page: another program, and here only its name is asked. */
const firstWallet = async (v) => {
  await v.tap('WAgentNewWallet'); await v.at('new-words'); await v.tap('IdShowNewWords'); await v.at('new-words.shown'); const all = await words(v); await v.tap('IdDoCopied'); await v.at('new-check');
  await v.until('three words to fill in', () => v.t.run('HANDS.quiet() && document.querySelectorAll(".ev-word--pick").length === 3')); const picks = await v.t.run('[...document.querySelectorAll(".ev-word--pick .ev-word-n")].map((x) => Number(x.textContent) - 1)'); for (let i = 0; i < 3; i++) await v.fill(i, all[picks[i]]);
  await v.tap('WSetupContinue'); await v.at('passcode-set'); await v.fill(0, PIN); await v.fill(1, PIN); await v.tap('WSetupContinue'); await v.at('backup-file'); await v.sees('WAgentPending'); await v.tap('WSetupFileGet'); await v.at('backup-file.made'); await v.tap('WSetupContinue'); await v.at('setup-done.pending');
  return all;
};
const toPass = async (v, to = PAY_TO) => { await v.at('agent-make.buyer'); await v.fill(0, to); await v.at('agent-make.buyer-filled'); await v.tap('WSetupContinue'); await v.at('agent-pass.ask'); };
walk('a key for Grok Bot by one who has no wallet yet: made, registered, handed over, given once more', { path: pair(), market: true }, async (v) => {
  await v.at('agent-link.no-wallet'); await gone(v); await firstWallet(v); await v.tap('WSetupContinue'); await v.at('agent-link', 'agent-make.buyer');
  await v.at('agent-make.buyer'); const own = (await anchor(v)).toLowerCase();
  await v.fill(0, own); await v.at('agent-make.buyer-own'); await v.sees('WAgentAddrOwn'); await v.fill(0, '0x12'); await v.t.s('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 }); await v.at('agent-make.buyer-bad');
  await v.fill(0, PAY_TO); await v.at('agent-make.buyer-filled'); await v.tap('WSetupContinue'); await v.at('agent-pass.ask'); await v.fill(0, 'wrong one'); await v.tap('WAgentBuild'); await v.at('agent-pass.wrong');
  await v.fill(0, PIN); await v.tap('WAgentBuild');
  await v.at('agent-done.buyer'); same(v.posts.length, 1, 'keys sent to the market'); const one = v.posts[0]; same([one.v, one.seat, one.payout, one.chains, one.owner === own], ['eravon.agent-key/1', 'buyer', PAY_TO, [8453], false], 'what the market was sent');
  const line = await v.t.run('EW.host.snapshot("agent-done").line'); if (!/^eravon\.key\/1:[\w-]{400,}$/.test(line)) throw new Error('the line is ' + line.slice(0, 60));
  await v.tap('OrdersCopy'); same(await v.t.run('navigator.clipboard.readText()'), line, 'what was copied');
  await v.t.run('window.LEFT = []; EW.leave = function (u) { LEFT.push(u); }'); await v.tap('WAgentToGrok'); await v.at('agent-done.sent'); same((await v.t.run('LEFT')).map((u) => [u.split('?')[0], decodeURIComponent(u.split('text=')[1]).endsWith(line)]), [['grokbot://app/v1/prompt', true]], 'where it goes with the line');
  await v.tap('WizFinish'); await v.at('agent-keys.*'); await v.sees('WAgentBuyer'); same(await v.t.run('EW.asked.read()'), null, 'a link that was used');
  await v.nav(3); await v.at('settings*'); await v.tap('WAgentTitle'); await v.at('agent-keys.*'); await v.tap('WAgentLine'); await v.at('agent-line.buyer'); await v.sees('WAgentLineOnly'); await v.t.run('EW.back()'); await v.at('agent-keys.*');
  /* The same link again, and one of another computer: the key that is there can be handed over once more. */
  await again(v, pair(), 'agent-link.locked'); await gone(v); await v.tap('WSetupUnlockTitle'); await v.at('unlock.pending'); await unlock(v); await v.at('home*'); if (v.posts.length !== 1) throw new Error('a link that was used made another key');
  const other = Buffer.alloc(32, 7).toString('base64url'); await again(v, pair({ half: other, id: 'ffeeddccbbaa0011' }), 'agent-link.locked'); await v.tap('WSetupUnlockTitle'); await v.at('unlock.pending'); await unlock(v); await v.at('agent-link.have'); await v.sees('WAgentHaveSame'); await v.sees('WAgentHaveWarn');
  await v.tap('WSetupContinue'); await v.at('agent-pass.ask'); await v.fill(0, PIN); await v.tap('WAgentStripHand'); await v.at('agent-done.again'); same(v.posts.length, 1, 'a key handed over again is not registered anew');
  const next = await v.t.run('EW.host.snapshot("agent-done").line'); if (next === line) throw new Error('it is sealed for the computer before');
  /* It signs in nowhere, and proves nothing. */
  const agent = v.posts[0].address; await again(v, ask('prove', { a: agent }), 'ask-prove.locked'); await v.tap('WSetupUnlockTitle'); await v.at('unlock.pending'); await unlock(v); await v.at('ask-prove.grok-key'); await v.sees('WAskNotGrokProve');
  await again(v, ask('login'), 'ask-login.locked'); await v.tap('WSetupUnlockTitle'); await v.at('unlock.pending'); await unlock(v); await v.at('ask-login'); await v.sees('WAskNotGrokLogin');
  /* Drawn anew it is not asked for again; nor is one that was left for another address, when that is drawn anew. */
  await again(v, '/', 'unlock'); await unlock(v); await v.at('home.*');
  await again(v, ERRAND, 'agent-wallet.bad'); await again(v, '/?from=elsewhere', 'unlock'); same(await v.t.run('EW.asked.read()'), null, 'a link that was left');
});
walk('the market does not take a key for Grok Bot: each answer in its own words, and then it does', { path: pair({ id: '00112233aabbcc01' }), market: true, refused: true }, async (v) => {
  await v.at('agent-link.no-wallet'); await firstWallet(v); await v.tap('WSetupContinue'); v.market = () => 400; await toPass(v); await v.fill(0, PIN); await v.tap('WAgentBuild');
  const at = 'agent-register.fail', name = await v.t.run('EW.siteName()');
  for (const [next, word] of [[409, 'WAgentRegChain'], [403, 'WAgentRegTaken'], [null, 'WAgentRegOrder'], ['odd', 'WAgentRegDown'], [200, 'WAgentRegAnswer']]) {
    await v.at(at); await v.sees(word + '|' + name); await v.sees(word + 'Next|' + name); if (await v.t.run('EW.host.snapshot("agent-done") && EW.host.snapshot("agent-done").line')) throw new Error('there is a line for a key that is not registered');
    v.market = () => next; if (next !== 200) { const n = v.posts.length; if (word === 'WAgentRegTaken') { if (await v.t.run((w) => [...document.querySelectorAll('.ev-dock .ev-key')].some((k) => k.textContent.trim() === w), await v.word('FlowRetry'))) throw new Error('it offers what is of no use'); await v.tap('WAgentRegTakenGo'); await v.at('agent-keys.unfinished'); await v.tap('WAgentGoOn'); } else await v.tap('FlowRetry'); await v.until('not asked again', () => v.posts.length > n); await v.until('no new answer', () => v.t.run('EW.router.cur.state === "agent-register.fail"')); await sleep(300); continue; }
    /* Left for later and taken up in the settings, also after the page was drawn anew. */
    await v.tap('WAgentLater'); await v.at('agent-keys.unfinished'); await v.sees('WAgentUnfinished'); await again(v, '/', 'unlock'); await unlock(v); await v.at('home.*'); await v.nav(3); await v.at('settings*'); await v.tap('WAgentTitle'); await v.at('agent-keys.unfinished'); await v.tap('WAgentGoOn');
  }
  await v.at('agent-done.buyer');
});
for (const [name, path, state, word] of [
  ['that is an hour old', pair({ x: 1700000000 }), 'agent-link.expired', 'WAgentLinkOld'], ['that is cut off', '/#pair=' + HALF + '&id=00', 'agent-link.bad-seat', 'WAgentLinkSeat']
]) walk('a link of Grok Bot ' + name, { path, market: true }, async (v) => { await v.at(state); await v.sees(word); await gone(v); });
walk('a link of Grok Bot at a site without a market', { path: pair() }, async (v) => {
  await v.at('agent-link.no-site'); await gone(v); await again(v, '/', 'start*'); await made(v); await go(v, '#/settings', 'settings*');
  if (await v.t.run('HANDS.text().includes("Grok")')) throw new Error('settings name Grok Bot');
  await v.t.run('location.hash = "#/agent-keys"'); await v.at('home.*');
});
const ERRAND = '/#wallet=' + b64('a sample');
walk('a page for a wallet that cannot be read', { path: ERRAND, market: true }, async (v) => { await v.at('agent-wallet.bad'); await v.sees('WAgentWpBad'); await gone(v); });
walk('fees asked for a key that is not of this wallet', { path: '/#topup=fee&chain=8453&key=0x' + '1'.repeat(40), market: true }, async (v) => {
  await v.at('start*', 'agent-topup.unknown'); await gone(v);
  await made(v); await again(v, '/#topup=lf&chain=8453&key=0x' + '1'.repeat(40) + '&order=0x' + '2'.repeat(40), 'unlock*'); await gone(v); await unlock(v); await v.at('agent-topup.unknown'); await v.sees('WAgentTopUnknown');
});
walk('the core breaks off', {}, async (v) => { await made(v); await again(v, '/', 'unlock'); await v.t.run('window.HALT = true'); await unlock(v); await v.at('site-entry.core-missing'); });
for (const [name, js] of [
  ['one import more', 'l.concat({ module: "__wbindgen_placeholder__", name: "__wbg_fetch_0", kind: "function" })'],
  ['one import less', 'l.slice(1)'],
  ['an import of another name', 'l.map(function (i, n) { return n ? i : { module: i.module, name: i.name + "x", kind: i.kind }; })']
]) walk('a core with ' + name, { before: 'WebAssembly.Module.imports = (function (was) { return function (m) { var l = was.call(WebAssembly.Module, m); return ' + js + '; }; })(WebAssembly.Module.imports);' }, async (v) => { await v.at('site-entry.core-missing'); await v.sees('WCoreMissing'); });

/* --dir <package>: that package, with the core that is in it. */
const dir = flag('dir');
const cells = JSON.parse(readFileSync(join(dir || root, 'site.json'), 'utf8')), site = JSON.stringify({ ...cells, domain: 'shop.example' });
/* The same site, belonging to a market. */
const sold = JSON.stringify({ ...cells, domain: 'shop.example', eravon: { ...cells.eravon, market: 'https://' + MARKET } }), wasm = dir ? null : module();
const open = (x) => serve(dir ? { dir, fake: false, extra: { 'site.json': x } } : { fake: false, extra: { 'site.json': x, 'core.wasm': wasm } });
const server = await open(site), stall = await open(sold), b = await browser();
const post = await stand();
/* No node and no service of the site answers here. */
const CORS = { 'access-control-allow-origin': '*', 'access-control-allow-headers': 'content-type', 'access-control-allow-methods': 'POST' };
const registers = (v, r) => {
  if (r.method === 'OPTIONS') return { status: 204, headers: CORS, body: '' };
  const one = JSON.parse(Buffer.concat((r.postDataEntries || []).map((e) => Buffer.from(e.bytes, 'base64')))), said = v.market(one); v.posts.push(one);
  if (said === null) return null;
  const ok = said === 200 || said === 'odd';
  return { status: ok ? 200 : said, headers: { ...CORS, 'content-type': 'application/json' }, body: JSON.stringify(ok ? { address: said === 'odd' ? '0x' + '3'.repeat(40) : one.address, seat: one.seat, payout: one.payout, fund: one.fund, chains: one.chains, at: one.at } : { error: { code: 'E' } }) };
};
const silent = (v) => (r) => { if (r.url === 'https://' + MARKET + '/api/agent-keys') return registers(v, r); if (/^https:\/\/shop\.example\/((signin\.html|notify\/bind)(\?|$)|$)/.test(r.url)) { v.left.push(r.url); return { status: 200, headers: { 'content-type': 'text/html' }, body: '<!doctype html><title>shop</title>' }; } return (/^https:\/\/([a-z]+-[abc]\.rpc|logs\.shop|shop)\.example\//.test(r.url) ? null : undefined); };
const sizes = flag('as', '390-zh,1280-en,1280-zh,390-en').split(',').map((a) => a.split('-'));
const lines = [];
let bad = 0, count = 0;
const run = async ({ name, opts, go }, width, lang, mine) => {
  const at = mkdtempSync(join(files, 'd')), said = [], tabs = [], left = [], origin = (opts.market ? stall : server).origin, sells = { left, posts: [], market: () => 200 };
  const open = async (beside) => { const t = await tab(b, opts.named ? origin.replace('127.0.0.1', 'localhost') : origin, { width: Number(width), height: width === '390' ? 844 : 800, lang, downloads: at, before: REACH + (opts.before || ''), beside, mail: opts.mail ? post : null, far: silent(sells) }); tabs.push(t); return t; };
  const t = await open(), v = Object.assign(sells, visitor(t), { mine, dir: at, tag: '-' + width + '-' + lang, origin });
  v.at = ((was) => (...states) => was.call({ until: v.until }, ...states))(v.at);
  v.more = async () => { const x = await open(t); await x.open('/'); await x.run(hands); return Object.assign(visitor(x), { mine }); };
  try {
    if (opts.path !== null) { await t.open(opts.path || '/'); await t.run(hands); }
    await Promise.race([go(v), sleep(LONGEST).then(async () => { throw new Error('not through in ' + LONGEST / 1000 + ' seconds, at ' + await Promise.race([t.run('HANDS.at()'), sleep(2000)])); })]);
    const pages = await t.run('EW.host.ready() ? Object.fromEntries(Object.keys(EW.screens).concat("shell", "vault").map((k) => [k, EW.host.snapshot(k)]).filter((x) => x[1] && (!EW.screens[x[0]] || EW.stateIndex[x[1].state]))) : {}');
    for (const [k, p] of Object.entries(pages)) said.push(...pageTrouble(k, p));
  } catch (e) { said.push(String(e.message) + '\n      last steps: ' + (await Promise.race([t.run('TOOK.slice(-8).join(", ")'), sleep(2000)]).catch(() => '')) + '; files: ' + readdirSync(at).join(', ')); if (flag('shots')) await t.shot(join(flag('shots'), name.replace(/\W+/g, '-') + v.tag + '.png')).catch(() => {}); }
  for (const x of tabs) said.push(...x.errors.filter((e) => !/^Failed to load resource.*\.example/.test(e) && !(opts.refused && /market\.example/.test(e))).map((e) => 'console: ' + e), ...x.outside.map((o) => 'asked outside: ' + o));
  await t.close();
  count += 1; if (said.length) bad += 1;
  if (flag('shots') || process.env.SAY) console.error((said.length ? 'NOT ' : 'ok  ') + name + v.tag);
  lines.push((said.length ? 'NOT ' : 'ok  ') + name + ', ' + width + ' wide, ' + lang + [...new Set(said)].map((x) => '\n    ' + x).join(''));
};
const chosen = walks.filter((w) => !only.length || w.opts.first || only.some((o) => w.name.includes(o)));
const jobs = [];
for (const [width, lang] of sizes) {
  const mine = {}, first = chosen.find((w) => w.opts.first && (!only.length || only.some((o) => w.name.includes(o)) || chosen.some((x) => x.opts.after)));
  const begun = first ? { go: null } : null;
  if (first) jobs.push(async () => { await run(first, width, lang, mine); });
  if (begun) begun.done = new Promise((ok) => { const job = jobs.pop(); jobs.push(async () => { await job(); ok(); }); });
  for (const w of chosen) if (!w.opts.first) jobs.push(async () => { if (w.opts.after && begun) await begun.done; await run(w, width, lang, mine); });
}
await Promise.all([1, 2, 3, 4].map(async () => { while (jobs.length) await jobs.shift()(); }));
await b.close(); server.close(); stall.close(); post.stop(); rmSync(files, { recursive: true, force: true });
console.log(lines.sort().join('\n'));
console.log(count + ' walks with the core: ' + (bad ? bad + ' not through' : 'all through'));
process.exit(bad ? 1 : 0);
