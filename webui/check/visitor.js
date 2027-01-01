import { sleep } from './browser.js';

/* In the page: what a visitor sees and can press. `w` is a word of the page, by its key, or plain text after a "=". */
export function hands() {
  const EW = window.EW;
  const clean = (s) => String(s).replace(/[\u2060\u2066-\u2069\u200e\u200f]/g, '').replace(/\s+/g, ' ').trim();
  const word = (w) => clean(w[0] === '=' ? w.slice(1) : EW.t(...w.split('|')));
  const scope = () => document.querySelector('dialog.ev-menu[open]:not([data-closing])') || document.querySelector('dialog[open]:not([data-closing])') || document.getElementById('ev-root');
  const seen = (e) => e.getClientRects().length > 0;
  const moving = () => document.documentElement.matches(':active-view-transition') || !!document.querySelector('dialog[data-closing]') || document.getAnimations().some((a) => a.playState === 'running' && a.effect.getComputedTiming().iterations !== Infinity);
  window.HANDS = {
    quiet: () => !moving(),
    /* A screen that says it is not open yet has the name of the one that was wanted. */
    at: () => (EW.router.cur.def.absent ? 'not open: ' : '') + EW.router.cur.state,
    text: () => clean((document.getElementById('ev-toasts')?.textContent || '') + ' ' + scope().textContent),
    word,
    find(w, nth) {
      if (moving()) return { none: 'the screen is still changing' };
      const want = word(w);
      const all = [...scope().querySelectorAll('button, [role=button], label.ev-check, label.ev-file, summary')].filter((e) => seen(e) && !e.disabled && !e.closest('[data-leaving], .ev-ghosts, .ev-tabs, .ev-side-nav'));
      const names = (e) => [e.textContent, e.getAttribute('aria-label') || '', ...[...e.querySelectorAll('.ev-row-title, .ev-opt-name, .ev-menu-item > span, .ev-seg-opt')].map((x) => x.childNodes[0] ? x.childNodes[0].textContent : '')].map(clean);
      const rows = [...scope().querySelectorAll('[role=switch]')].filter((e) => seen(e) && clean(document.getElementById(e.getAttribute('aria-labelledby'))?.textContent || '') === want);
      const hit = all.filter((e) => names(e).includes(want)).concat(rows);
      if (!hit.length) return { none: all.map((e) => clean(e.textContent) || e.getAttribute('aria-label')).join(' | ').slice(0, 500) };
      const e = hit[nth === undefined ? hit.length - 1 : nth];
      e.scrollIntoView({ block: 'center', behavior: 'instant' });
      const r = e.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2, top = document.elementFromPoint(x, y);
      return { x, y, under: !top || !(e.contains(top) || (top !== document.documentElement && top.contains(e) && top.closest('.ev-row, .ev-opt'))) ? (top && (top.className || top.tagName)) || 'nothing' : null };
    },
    box(i) {
      if (moving()) return null;
      const all = [...scope().querySelectorAll('input:not([type=checkbox]):not([type=file]), textarea')].filter((e) => seen(e) && !e.disabled && !e.readOnly);
      if (i < 0) i = all.length + i;
      if (!all[i]) return null;
      all[i].focus(); all[i].select?.();
      return all.length;
    },
    tab(i) { if (moving()) return null; const e = [...document.querySelectorAll('.ev-tabs .ev-nav, .ev-side-nav .ev-nav')].filter(seen)[i]; if (!e) return null; const r = e.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; }
  };
}

export function visitor(t) {
  const fail = async (what) => { throw new Error(what + '; the page is at ' + (await t.run('HANDS.at()')) + ': ' + (await t.run('HANDS.text()')).slice(0, 240)); };
  const until = async (what, fn, ms = 8000) => { for (const end = Date.now() + ms; Date.now() < end;) { const r = await fn(); if (r) return r; await sleep(25); } return fail(what); };
  const press = async (p) => { for (const type of ['mousePressed', 'mouseReleased']) await t.s('Input.dispatchMouseEvent', { type, x: p.x, y: p.y, button: 'left', clickCount: 1 }); };
  return {
    t, until,
    async at(...states) { await until('did not come to ' + states.join(' or '), async () => { const s = await t.run('HANDS.at()'); return states.some((x) => s === x || (x.endsWith('*') && s.startsWith(x.slice(0, -1)))); });
      /* A part that could not be drawn, here or beside. */
      const crash = await t.run('(document.querySelector(".ev-crash") || { textContent: "" }).textContent'); if (crash) throw new Error('not drawn at ' + await t.run('HANDS.at()') + ': ' + crash.slice(0, 400));
      /* A mark of a state has its word beside it. */
      const mute = await t.run('[...document.querySelectorAll("#ev-app .ev-busy, #ev-main .ev-busy")].filter((e) => !e.textContent.trim()).map((e) => (e.closest(".ev-row") || e.parentElement).textContent).join()'); if (mute) throw new Error('a mark without a word at ' + await t.run('HANDS.at()') + ': ' + mute);
      /* A word that is asked for and not in the package shows its own name. */
      const lost = await t.run(() => { const a = window.EW && EW.audit; if (!a || !EW.router.cur) return ''; if (!a.lost) { a.lost = []; const add = a.add; a.add = (kind, what) => { if (kind === 'missing') a.lost.push(what); return add(kind, what); }; EW.redraw(); } return a.lost.join(); });
      if (lost) throw new Error('no such word at ' + await t.run('HANDS.at()') + ': ' + lost);
      return t.run('HANDS.at()'); },
    async tap(w, nth) {
      let last;
      const p = await until('no key ' + w, async () => { const was = last; last = await t.run((a, b) => window.HANDS.find(a, b === null ? undefined : b), w, nth ?? null); return last.x !== undefined && !last.under && was && was.x === last.x && was.y === last.y ? last : null; }, 4000)
        .catch(async (e) => { throw new Error(e.message + '\n      ' + (last.under ? 'covered by ' + last.under : 'keys: ' + last.none)); });
      await press(p);
    },
    async nav(i) { await until('the page does not come to rest', () => t.run('HANDS.quiet()')); while (await t.run('![...document.querySelectorAll(".ev-tabs, .ev-side")].some((e) => e.getClientRects().length)')) { const was = await t.run('EW.router.visit'); await this.tap('ModeBack'); await until('did not go back', () => t.run('EW.router.visit > ' + was + ' && HANDS.quiet()')); }
      await press(await until('no main navigation', () => t.run('HANDS.tab(' + i + ')'))); },
    async fill(i, text) { await until('no box ' + i, () => t.run('HANDS.box(' + i + ')'), 3000); await t.s('Input.insertText', { text }); },
    async sees(w) { await until('does not say ' + w, () => t.run((a) => window.HANDS.text().includes(window.HANDS.word(a)), w), 4000); },
    async word(w) { return t.run((a) => window.HANDS.word(a), w); }
  };
}
