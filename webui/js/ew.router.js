(function (global) {
  'use strict';
  var EW = global.EW;
  var h = EW.h, util = EW.util, ui = EW.ui, host = EW.host, product = EW.product;

  EW.strips = {};
  EW.strip = function (name, keys) { EW.strips[name] = keys; };

  EW.parts = {};
  EW.screens = {};
  EW.stateIndex = {};

  var LAYOUTS = { tab: 1, page: 1, flow: 1, gate: 1, sheet: 1, bare: 1 };

  EW.screen = function (key, def) {
    if (EW.screens[key]) throw new Error('two screens are named ' + key);
    def.key = key;
    def.layout = def.layout || 'page';
    if (!LAYOUTS[def.layout]) throw new Error(key + ' has no such layout: ' + def.layout);
    if (product.areas.indexOf(def.area) < 0) throw new Error(key + ' has no such area: ' + def.area);
    Object.keys(def.states).forEach(function (sk) {
      if (sk !== key && sk.indexOf(key + '.') !== 0) throw new Error(sk + ' is not a state of ' + key);
      EW.stateIndex[sk] = key;
    });
    EW.screens[key] = def;
  };

  /* A target is a screen or one of its states. A screen is drawn in the state the core gives it. */
  EW.resolve = function (target) {
    if (!target) return null;
    var t = String(target), exact = t.charAt(0) === '=';
    if (exact) t = t.slice(1);
    var def = EW.screens[t];
    if (def && !(exact && def.states[t])) return { def: def, state: def.states[t] ? t : Object.keys(def.states)[0], picked: true };
    return EW.stateIndex[t] ? { def: EW.screens[EW.stateIndex[t]], state: t, picked: false } : null;
  };

  EW.band = function () {
    if (EW.env.band) return EW.env.band;
    var w = global.innerWidth || document.documentElement.clientWidth || 390;
    return w < 720 ? 'phone' : (w < 960 ? 'tablet' : 'desktop');
  };

  /* A screen that this core does not have yet. It keeps its name and its place in the navigation. */
  var absents = {};
  function absentOf(def) {
    if (absents[def.key]) return absents[def.key];
    var tab = def.layout === 'tab';
    var it = absents[def.key] = {
      key: def.key, area: def.area, tab: def.tab, back: def.back, sel: typeof def.sel === 'string' ? def.sel : null, absent: true,
      layout: tab ? 'tab' : 'page', title: typeof def.title === 'string' ? def.title : null, states: {},
      render: function (ctx) {
        return [
          ui.empty({ icon: 'info', text: EW.say('notOpen') }),
          ui.dock({ keys: tab ? null : [ui.key({ label: EW.say('back'), back: true })],
            below: ctx.wide ? null : ui.box({ dir: 'row', justify: 'middle' }, ui.link({ label: EW.say('backTo', ctx.siteName), step: 'web-back-site' })) })
        ];
      }
    };
    Object.keys(def.states).forEach(function (s) { it.states[s] = { own: true }; });
    return it;
  }
  function absentAt(def) { return { def: absentOf(def), state: Object.keys(def.states)[0] }; }

  var router = EW.router = { cur: null, stack: [], visit: 0 };
  var autoTimer = null;
  var rootEl = null;
  var opening = 0;
  var asked = 0;
  var drawn = '';

  EW.root = function () { return product.root(host.snapshot('vault')); };

  function parseHash() {
    var raw = (global.location.hash || '').replace(/^#\/?/, '');
    if (!raw) return null;
    var q = raw.indexOf('?');
    var args = {};
    if (q >= 0) {
      new URLSearchParams(raw.slice(q + 1)).forEach(function (v, k) { args[k] = v; });
      raw = raw.slice(0, q);
    }
    try { raw = decodeURIComponent(raw); } catch (e) { return null; }
    return EW.screens[raw] ? { target: raw, args: args } : null;
  }
  function hashOf(entry) {
    var s = '#/' + EW.stateIndex[entry.state];
    var keys = Object.keys(entry.args || {});
    if (keys.length) s += '?' + keys.map(function (k) { return encodeURIComponent(k) + '=' + encodeURIComponent(entry.args[k]); }).join('&');
    return s;
  }

  var histAt = 0;
  function histNo() {
    var s = global.history.state;
    return (s && typeof s.ew === 'number') ? s.ew : null;
  }
  function setHash(entry, replace) {
    if (EW.env.selftest) return;
    var hash = hashOf(entry);
    if (replace) { global.history.replaceState({ ew: histAt }, '', hash); return; }
    histAt += 1;
    global.history.pushState({ ew: histAt }, '', hash);
  }

  /* o.by: 'go' a key was pressed; 'step' a step led here; 'direct' the main navigation or the address; 'back'.
     o.replace: the screen shown now is not kept to go back to. */
  router.show = function (target, o) {
    o = o || {};
    var r = EW.resolve(target);
    if (!r) { EW.audit.add('dangling', 'no such screen: ' + target); return false; }
    router.visit += 1;
    if (r.def.states[r.state].own && !(r.picked && o.by === 'direct')) { land(r, o); return true; }
    return ask(r, o);
  };

  /* The screen an address named while the page was locked. It is shown once the page is open. */
  var wanted = null, first = true;

  function ask(r, o) {
    var mine = asked += 1, by = o.by || 'go', a;
    opening = mine;
    function got(a) {
      if (mine !== asked) return;
      opening = 0;
      var to = a && a['goto'] ? EW.resolve('=' + a['goto']) : r;
      wanted = first && to.def.key === product.lock && r.def !== to.def ? { target: r.def.key, args: o.args } : null;
      first = false;
      if (a && a.absent) { land(absentAt(to.def), a['goto'] ? { by: by, replace: o.replace, args: a.args } : o); return; }
      var state = host.stateOf(to.def);
      if (!state) { lost(new Error('the core gave no state for ' + to.def.key)); return; }
      land({ def: to.def, state: state }, a && a['goto'] ? { by: by, replace: o.replace, args: a.args, clear: a.how === 'clear' } : o);
      if (a && a.toast) EW.toast(a.toast);
    }
    function lost(e) { opening = 0; EW.lost(e); }
    try { a = host.call('Open', { screen: r.def.key, state: r.picked ? null : r.state, args: o.args || {}, by: o.clear ? 'clear' : by, replace: !!o.replace }); } catch (e) { lost(e); return false; }
    if (a && typeof a.then === 'function') a.then(got, lost); else got(a);
    return true;
  }

  function land(r, o) {
    var by = o.by || 'go';
    if (autoTimer) { clearTimeout(autoTimer); autoTimer = null; }
    if (!(by === 'back' && backing)) EW.toast.clear();
    backing = false;
    EW.sheet.close();
    var entry = { state: r.state, args: o.args || {} };
    var prev = router.cur;
    var y0 = global.scrollY || 0;
    var same = !!prev && prev.def === r.def;
    if (router.stack.length && by !== 'back') router.stack[router.stack.length - 1].y = y0;
    if (by === 'back') { if (router.stack.length) router.stack[router.stack.length - 1].state = r.state; }
    else if (by === 'direct' || o.clear) router.stack = [entry];
    else if (o.replace && router.stack.length) router.stack[router.stack.length - 1] = entry;
    else router.stack.push(entry);
    router.cur = { def: r.def, state: r.state, args: entry.args, by: by };
    if (by === 'direct' || o.clear) host.forget(product.panes[r.def.tab] && product.panes[r.def.tab].root);
    host.shared();
    host.load(r.def, r.state, by === 'back' || (same && by !== 'direct'));
    var kind = kindOf(prev, r, by, !!o.peer);
    EW.motion.page(kind.vt, function () {
      var y = global.scrollY || 0, tab = tabOn();
      if (kind.vt !== 'none') EW.sheet.drop();
      if (o.still) typing(function () { draw(kind); }); else draw(kind);
      if (!same || by === 'back') global.scrollTo(0, (by === 'back' && o.y) || 0); else holdTab(y, tab);
      if (kind.hop && EW.band() !== 'desktop') EW.motion.hop([document.querySelector('.ev-main > .ev-col')], kind.hop);
      if (r.def.tail && layoutOf(r) !== 'sheet' && by !== 'back') tailTo(same);
      EW.motion.scrolled();
    });
    if (product.entryEnds(r.state)) EW.asked.drop();
    setHash(entry, o.replace || by === 'direct' || by === 'back');
    var auto = r.def.states[r.state].auto;
    if (auto && (by !== 'direct' || auto.direct) && by !== 'back' && !EW.env.selftest) {
      autoTimer = setTimeout(function () { autoTimer = null; host.step(auto.step, auto.args); }, (auto.after || 1200) * EW.env.slow);
    }
    if (EW.landed) EW.landed(router.cur);
  }

  function stamp() {
    var cur = router.cur;
    return cur ? JSON.stringify([cur.state, host.snapshot(cur.def.key), host.snapshot('shell'), host.snapshot('vault')]) : '';
  }

  /* The core moved by itself, or answered without naming a screen: show what it says now. */
  router.settle = function () {
    var cur = router.cur;
    if (!cur || opening || !host.ready()) return;
    var own = cur.def.states[cur.state].own, state = own ? null : host.stateOf(cur.def);
    if (!own && !state) return;
    if (state && state !== cur.state) { land({ def: cur.def, state: state }, { by: 'step', replace: true, args: cur.args, still: true }); return; }
    if (stamp() === drawn) return;
    host.shared();
    host.load(cur.def, cur.state, true);
    router.redraw();
  };

  /* A step's answer. `goto` is a screen or state that the core has open already. */
  router.answer = function (a, o) {
    /* An address of another program leaves this page where it is, and it goes on to its own next screen. */
    if (a.leave) { host.shared(); EW.leave(a.leave); if (!a['goto']) return; }
    if (a.save) EW.download(a.save.name, a.save.bytes, a.save.type);
    if (o.visit !== undefined && o.visit !== router.visit) { router.settle(); return; }
    var to = a['goto'] ? EW.resolve('=' + a['goto']) : null;
    if (wanted && to && to.def.key !== product.lock) {
      var there = to.def.key === EW.root() ? wanted : null;
      wanted = null;
      if (there) { router.show(there.target, { by: 'direct', args: there.args }); return; }
    }
    if (a.absent === 'step') {
      EW.toast({ tone: 'bad', head: EW.say('notOpen') });
      return;
    }
    if (o.pane && a.how !== 'clear') {
      if (to && to.def !== o.pane.def) router.fromPane(a['goto'], a.args); else router.redraw();
    } else if (a.how === 'back') {
      EW.back();
    } else if (to || a.absent) {
      var same = !!router.cur && (!to || to.def.key === router.cur.def.key);
      if (!same) router.visit += 1;
      if (a.how === 'clear') { router.stack = []; host.forget(); }
      if (a.absent) { land(absentAt(to ? to.def : router.cur.def), { by: 'step', replace: !to || a.how === 'replace', args: to ? a.args : router.cur.args }); return; }
      var replace = a.how === 'replace' || (same && a.how !== 'push');
      if (a.over) { putUnder(a.over); replace = false; }
      land({ def: to.def, state: host.stateOf(to.def) || to.state }, { by: 'step', replace: replace, args: a.args, peer: a.how === 'peer' });
    } else {
      router.settle();
    }
    if (a.toast) EW.toast(a.toast);
  };

  /* The page under a sheet has changed: older pages of the same thing go, so that going back never shows them. */
  function putUnder(over) {
    var st = router.stack, args = over.args || {};
    function sameThing(e) { return EW.stateIndex[e.state] === over.screen && JSON.stringify(e.args || {}) === JSON.stringify(args); }
    var top = st.length - 1;
    for (var i = top; i >= 0; i--) {
      var def = EW.screens[EW.stateIndex[st[i].state]];
      var isRoot = (def.states[st[i].state].layout || def.layout) === 'tab';
      if (sameThing(st[i]) || i === top || (i === top - 1 && !isRoot)) st.splice(i, 1);
    }
    st.push({ state: host.stateOf(EW.screens[over.screen]) || Object.keys(EW.screens[over.screen].states)[0], args: args });
    mounted = null;
  }

  function layoutOf(r) { return r.def.states[r.state].layout || r.def.layout; }

  /* The bar of parts that stays under the top, and which part is chosen. */
  function tabBar() { return Array.prototype.filter.call(document.querySelectorAll('.ev-app .ev-sticky'), function (n) { return !n.closest('.ev-pane'); })[0] || null; }
  function tabOn() { var b = tabBar(), on = b && b.querySelector('[aria-checked="true"]'); return on ? on.textContent : null; }
  /* Where the same screen stays when it is drawn anew: where it was. With another part chosen while the bar lies at the top,
     at the beginning of that part, so that the bar does not move; a part too short for that makes the page long enough. */
  function holdTab(y, was) {
    if (EW.env.selftest) return;
    var bar = tabBar(), on = tabOn();
    if (bar && was !== null) {
      bar.style.position = 'static';
      var home = bar.getBoundingClientRect().top + (global.scrollY || 0);
      bar.style.position = '';
      var stuck = Math.max(0, Math.round(home - (parseFloat(global.getComputedStyle(bar).insetBlockStart) || 0)));
      if (y > stuck && on !== was) y = stuck;
      var col = bar.closest('.ev-col'), lack = Math.min(y, stuck) + global.innerHeight - document.documentElement.scrollHeight;
      if (col && lack > 0) col.style.minBlockSize = (col.offsetHeight + lack) + 'px';
    }
    global.scrollTo(0, y);
  }

  function tailTo(smooth) {
    if (EW.env.selftest) return;
    global.scrollTo({ top: document.documentElement.scrollHeight, behavior: smooth && !EW.motion.calm() ? 'smooth' : 'auto' });
  }

  function kindOf(prev, r, by, peer) {
    var layout = r.def.states[r.state].layout || r.def.layout;
    if (!prev) return { vt: 'none', enter: true };
    if (layout === 'sheet') return { vt: 'none', enter: false };
    var was = prev.def.states[prev.state].layout || prev.def.layout;
    if (was === 'sheet' && mounted && mounted.screen === r.def.key) return { vt: 'none', enter: false, arrive: true };
    if (prev.def === r.def && r.def.inplace && by !== 'direct') return { vt: 'none', enter: false };
    if (prev.def === r.def) return { vt: by === 'direct' ? 'none' : 'morph', enter: by === 'direct', arrive: true };
    if (EW.band() === 'desktop' && product.panes[r.def.tab] && prev.def.tab === r.def.tab && paneFor(r.def, layout) && paneFor(prev.def, was)) return { vt: 'morph', enter: false, arrive: true };
    if (peer) return { vt: 'morph', enter: false, arrive: true };
    if (by === 'back') return { vt: 'pop', enter: false };
    /* The main navigation: there at once, from the side that was pressed. */
    if (by === 'direct' && layout === 'tab' && was === 'tab') return { vt: 'none', enter: false, hop: tabAt(r.def.tab) - tabAt(prev.def.tab) };
    if (by === 'direct') return { vt: 'fade', enter: true };
    return { vt: 'push', enter: false, arrive: true };
  }
  function tabAt(id) { return product.nav.map(function (n) { return n.id; }).indexOf(id); }

  function typed() {
    var scope = document.querySelector('dialog[open]:not([data-closing])') || document.getElementById('ev-main');
    return scope ? Array.prototype.slice.call(scope.querySelectorAll('input:not([type=file]):not([type=checkbox]), textarea')) : [];
  }
  function typing(paint) {
    var was = typed(), at = was.indexOf(document.activeElement), sel = null;
    if (at >= 0) { try { sel = [was[at].selectionStart, was[at].selectionEnd]; } catch (e) { sel = null; } }
    paint();
    var now = typed();
    if (at >= 0 && now.length === was.length && !now[at].disabled) {
      now[at].focus({ preventScroll: true });
      if (sel && sel[0] !== null && now[at].value === was[at].value) { try { now[at].setSelectionRange(sel[0], sel[1]); } catch (e) { sel = null; } }
    }
  }
  /* Draw again in place. What is being typed, and where, stays. */
  router.redraw = function () {
    if (!router.cur) return;
    EW.motion.page('morph', function () {
      var y = global.scrollY || 0, tab = tabOn();
      typing(function () { draw({ still: true }); });
      if (!EW.env.selftest) { holdTab(y, tab); EW.motion.scrolled(); }
    });
  };
  EW.redraw = function () { router.redraw(); };

  /* What a screen is about goes along to the next one, as the product says. */
  EW.go = function (target, args, clear) {
    var from = router.cur, r = EW.resolve(target), more = product.carry && from && r ? product.carry(from.def.key, from.args || {}, r.def.key) : null;
    return router.show(target, { by: 'go', args: more ? util.merge(more, args || {}) : args, clear: !!clear });
  };

  var backing = false;

  EW.back = function () {
    if (router.stack.length > 1) {
      if (EW.env.selftest) { popBack(); return; }
      EW.toast.clear();
      backing = true;
      global.history.back();
      return;
    }
    var def = router.cur && router.cur.def;
    router.show((def && def.back) || EW.root(), { by: 'direct' });
  };

  function popBack() {
    router.stack.pop();
    var top = router.stack[router.stack.length - 1];
    router.show('=' + top.state, { by: 'back', args: top.args, y: top.y });
  }

  function backByStack() {
    var cur = router.cur;
    if (router.stack.length > 1) { popBack(); return; }
    backing = false;
    var layout = cur.def.states[cur.state].layout || cur.def.layout;
    if (layout === 'page' || layout === 'sheet' || cur.def.back) router.show(cur.def.back || EW.root(), { by: 'direct' });
    else setHash({ state: cur.state, args: cur.args }, true);
  }

  function onHistory() {
    var p = parseHash(), no = histNo();
    var same = !!(p && router.cur && p.target === router.cur.def.key && hashOf({ state: router.cur.state, args: router.cur.args }) === hashOf({ state: Object.keys(EW.screens[p.target].states)[0], args: p.args }));
    if (no !== null && no !== histAt) {
      var back = no < histAt;
      histAt = no;
      if (back && router.cur) { backByStack(); return; }
      if (p && !same) router.show(p.target, { by: 'direct', args: p.args });
      return;
    }
    if (!p || same) return;
    if (no === null) { histAt += 1; global.history.replaceState({ ew: histAt }, '', global.location.href); }
    router.show(p.target, { by: 'direct', args: p.args });
  }

  function makeCtx(def, state, args) {
    var band = EW.band();
    var sub = state === def.key ? '' : state.slice(def.key.length + 1);
    var pane = product.panes[def.tab];
    var inPane = band === 'desktop' && !EW.env.selftest && pane && pane.root === def.key;
    return {
      key: def.key, state: state, sub: sub, args: args || {},
      d: host.pages[def.key], shell: host.pages.shell, vault: host.pages.vault,
      site: EW.site, siteName: EW.siteName(),
      band: band, narrow: band === 'phone' || inPane, wide: band === 'desktop',
      t: EW.t, tn: EW.tn, redraw: EW.redraw,
      step: function (name, a, pane) { return host.step(name, a, pane); },
      is: function () { return Array.prototype.indexOf.call(arguments, sub) >= 0; }
    };
  }
  router.ctx = function () {
    return router.cur ? makeCtx(router.cur.def, router.cur.state, router.cur.args) : null;
  };

  function titleOf(def, st, ctx) {
    var t = st.title !== undefined ? st.title : def.title;
    if (typeof t === 'function') return t(ctx) || '';
    return t ? EW.t(t) : '';
  }

  function brief(e) {
    var lines = String(e && e.stack || e).split('\n');
    var where = (lines[1] || '').replace(/^\s*at\s+/, '').replace(/\(?file:\/\/[^)\s]*\/([^\/)\s]+)\)?/, '$1');
    return lines[0] + (where ? ' @ ' + where : '');
  }
  EW.brief = brief;

  function renderScreen(def, state, args) {
    var prev = EW.rendering;
    EW.rendering = { def: def, state: state };
    var out;
    try {
      out = def.render(makeCtx(def, state, args));
    } catch (e) {
      EW.audit.add('throw', brief(e));
      out = broken(state + '\n' + String(e && e.stack || e));
    }
    EW.rendering = prev;
    var box = document.createDocumentFragment();
    h.append(box, out);
    return box;
  }

  /* A screen that cannot be drawn: what to do now, and the error itself for whoever helps. */
  function broken(raw) {
    return [
      ui.result({ tone: 'failed', head: EW.say('broken'), sub: EW.say('brokenNext'),
        extra: ui.box({ align: 'center' }, ui.fold({ body: ui.box({ gap: 2, align: 'start' }, h('pre.ev-crash', null, raw),
          ui.key({ small: true, icon: 'copy', label: EW.say('copy'), onclick: function () { EW.copy(raw); } })) })) }),
      ui.dock({ keys: [ui.key({ kind: 'main', label: EW.say('reload'), step: 'reload' })] })
    ];
  }

  function isEmpty(node) {
    return !node.textContent.replace(/\s+/g, '') && !node.querySelector('svg, img, input, textarea, select, .ev-skel, .ev-spin');
  }

  function navBar(cls, current, shell, side) {
    var pill = h('i.ev-nav-pill', { 'aria-hidden': 'true' });
    var bar = h('nav', { 'class': cls, 'aria-label': EW.siteName() }, pill, product.nav.map(function (it) { return navItem(it, current, shell); }));
    var on = bar.querySelector('[aria-current="page"]');
    if (!on) pill.hidden = true;
    else if (side) sidePill(bar, pill, on);
    else EW.motion.slider(bar, pill, on, 'nav');
    return bar;
  }

  function sidePill(bar, pill, on) {
    var i = Array.prototype.indexOf.call(bar.querySelectorAll('.ev-nav'), on);
    var put = function (k) { pill.style.transform = 'translateY(calc(' + k + ' * (100% + 2px)))'; };
    var was = EW.motion.was('nav:side', i);
    if (was === undefined || was === i || EW.motion.calm()) { put(i); return; }
    put(was);
    global.requestAnimationFrame(function () { global.requestAnimationFrame(function () { put(i); }); });
  }

  function navItem(item, current, shell) {
    var n = item.unread ? item.unread(shell) : 0;
    var el = h('button.ev-nav', { type: 'button', 'aria-current': item.id === current ? 'page' : null },
      EW.icon(item.icon, 24), h('span.ev-nav-label', null, EW.t(item.label)), n ? ui.badge(n) : null);
    el.addEventListener('click', function () { router.show(item.screen, { by: 'direct' }); });
    return el;
  }

  EW.langOptions = function () {
    return EW.i18n.langs.filter(function (l) { return !EW.site.langs.length || EW.site.langs.indexOf(l.id) >= 0; }).map(function (l) { return { id: l.id, label: l.name }; });
  };

  function langSelect() {
    var sel = h('select', { 'aria-label': EW.say('language') });
    EW.langOptions().forEach(function (l) { var op = h('option', { value: l.id }, l.label); if (l.id === EW.i18n.lang) op.selected = true; sel.appendChild(op); });
    sel.addEventListener('change', function () { host.step('SetLang', { lang: sel.value }); });
    return h('span.ev-lang', null, EW.icon('globe', 16), h('span', { 'aria-hidden': 'true' }, (EW.i18n.langs.filter(function (l) { return l.id === EW.i18n.lang; })[0] || {}).short || EW.i18n.lang), sel);
  }

  function openSyncSheet() {
    var shell = host.pages.shell;
    var info = product.sync(shell);
    EW.sheet.open({
      title: EW.say('sync'),
      body: [
        ui.banner({ tone: info.tone === 'grey' ? 'note' : (info.tone || 'note'), head: info.head, next: info.sub }),
        ui.foot({ keys: [ui.key({ kind: 'main', label: EW.say('sync'), icon: 'sync', onclick: function () { EW.sheet.close(); host.step('refresh'); } })] })
      ]
    });
  }

  var paneY = 0, paneNow = null;
  function paneFor(def, layout) {
    if (EW.env.selftest || EW.band() !== 'desktop' || (layout !== 'tab' && layout !== 'page')) return null;
    var p = product.panes[def.tab];
    if (def.absent && p && p.root === def.key) return null;
    return p && EW.screens[p.root] ? p : null;
  }
  var paneVisit = -1;
  function buildPane(p, def) {
    var root = EW.screens[p.root];
    if (def === root) { paneNow = null; paneVisit = router.visit; return null; }
    if (paneVisit !== router.visit) {
      paneVisit = router.visit;
      var a = host.call('Open', { screen: root.key, state: null, args: {}, by: 'beside' });
      if (a && typeof a.then === 'function') a.then(function () { router.redraw(); }, EW.lost);
    }
    var st = host.stateOf(root);
    if (!st) return null;
    host.load(root, st, true);
    EW.pane = paneNow = { def: root, state: st, args: {} };
    var body = [headFor(root, st, makeCtx(root, st, {})), renderScreen(root, st, {})];
    EW.pane = null;
    return body;
  }
  router.paneCtx = function () { return paneNow ? makeCtx(paneNow.def, paneNow.state, {}) : router.ctx(); };

  router.fromPane = function (target, args) {
    var p = product.panes[router.cur.def.tab];
    var root = p && EW.screens[p.root];
    if (root) router.stack = [{ state: host.stateOf(root) || Object.keys(root.states)[0], args: {} }];
    router.show(target, { by: 'go', args: args });
  };

  function headFor(def, state, ctx) {
    var info = product.sync(host.pages.shell), acts = def.actions ? util.list(def.actions(ctx)) : [];
    var line = h('button.ev-head-sync', { type: 'button', dataset: { tone: info.tone || null } },
      h('i.ev-dot', { dataset: { tone: info.busy ? 'wait' : (info.tone || null), live: info.busy ? '' : null } }), h('span', null, info.head));
    line.addEventListener('click', openSyncSheet);
    return h('header.ev-head', null,
      h('div.ev-head-words', null, h('h1.ev-head-title', null, titleOf(def, def.states[state], ctx)), line),
      h('div.ev-head-keys', null, acts, ui.iconKey({ icon: 'sync', label: EW.say('sync'), step: 'refresh', busy: !!info.busy })));
  }

  function buildApp(layout, def, state, ctx, content) {
    var st = def.states[state];
    var shell = host.pages.shell;
    var info = product.sync(shell);
    var title = titleOf(def, st, ctx);
    var pane = paneFor(def, layout), left = pane ? buildPane(pane, def) : null;
    var canBack = layout === 'page' || (layout === 'gate' && (def.back || router.stack.length > 1));

    var side = h('aside.ev-side', { 'aria-label': EW.siteName() },
      ui.brand(),
      navBar('ev-side-nav', def.tab, shell, true),
      h('div.ev-side-foot', null,
        h('div.ev-syncline', { dataset: { tone: info.tone || 'ok' } },
          ui.iconKey({ icon: 'sync', label: EW.say('sync'), step: 'refresh', busy: !!info.busy, mark: info.tone === 'grey' ? null : (info.tone || null) }),
          h('div.ev-syncline-text', null, h('span.ev-syncline-head', null, info.head), info.sub ? h('span', null, info.sub) : null)),
        (function () {
          var b = h('button.ev-nav.ev-side-back', { type: 'button' }, EW.icon('store', 24), h('span.ev-nav-label', null, EW.say('backTo', EW.siteName())));
          b.addEventListener('click', function () { host.step('web-back-site'); });
          return b;
        })()));

    var start = [], mid, end = [], head = null;
    if (layout === 'flow') {
      var cancel = st.cancel || def.cancel || { step: 'web-back-site' };
      start.push(ui.key({ kind: 'text', label: EW.say('cancel'), step: cancel.step, go: cancel.go, args: cancel.args }));
      mid = ui.brand();
    } else if (layout === 'gate') {
      if (canBack) start.push(ui.iconKey({ icon: 'back', label: EW.say('back'), back: true }));
      mid = ui.brand();
      end.push(langSelect());
    } else {
      if (layout === 'page' && !(pane && router.stack.length <= 2 && (!router.stack.length || EW.stateIndex[router.stack[0].state] === pane.root))) start.push(ui.iconKey({ icon: 'back', label: EW.say('back'), back: true }));
      else start.push(ui.brand());
      var acts = def.actions ? util.list(def.actions(ctx)) : [];
      if (layout === 'tab') {
        mid = [h('div.ev-bar-site', null, EW.siteName()), h('div.ev-bar-title', { 'aria-hidden': 'true' }, title)];
        head = headFor(def, state, ctx);
      } else {
        var under = def.sub ? def.sub(ctx) : null;
        mid = [h('div.ev-bar-site', { dataset: { sub: under ? '' : null } }, under || EW.siteName()), h('h1.ev-bar-title', null, title)];
        end = end.concat(acts);
        end.push(h('span.ev-bar-sync', null, ui.iconKey({ icon: 'sync', label: EW.say('sync'), onclick: openSyncSheet, busy: !!info.busy, mark: info.tone === 'grey' ? null : (info.tone || null) })));
      }
    }
    var bar = h('header', { 'class': 'ev-bar' + ((layout === 'flow' || layout === 'gate') ? ' ev-bar--center' : '') },
      h('div.ev-bar-in', null, h('div.ev-bar-start', null, start), h('div.ev-bar-mid', null, mid), h('div.ev-bar-end', null, end)));

    var stripSpec = st.strip !== undefined ? st.strip : def.strip;
    if (typeof stripSpec === 'function') stripSpec = stripSpec(ctx);
    var strip = null;
    if (stripSpec && EW.strips[stripSpec[0]]) {
      var at = stripSpec[1];
      strip = h('div.ev-strip', null, h('div.ev-strip-in', null, ui.steps(EW.strips[stripSpec[0]].map(function (k, i) {
        return { word: EW.t(k), state: i < at ? 'done' : (i === at ? 'now' : 'wait') };
      }), { row: true })));
    }

    var col = h('div.ev-col');
    if (head) col.appendChild(head);
    if ((layout === 'flow' || layout === 'gate') && title) col.appendChild(h('h1.ev-h1', null, title));
    col.appendChild(content);
    var main = h('main.ev-main', { id: 'ev-main', tabindex: '-1' }, col);

    var tabs = navBar('ev-tabs', def.tab, shell, false);

    var app = h('div.ev-app', { dataset: { layout: layout, band: EW.band(), screen: def.key, state: state } },
      side, h('div.ev-stage', null, h('div.ev-top', null, bar, strip), main, tabs));
    if (pane) {
      var own = def.key === pane.root, stage = app.querySelector('.ev-stage');
      var aside = h('section.ev-pane', { 'aria-label': EW.t(product.nav.filter(function (n) { return n.id === def.tab; })[0].label) });
      if (own) {
        aside.appendChild(col);
        main.appendChild(h('div.ev-col', null, ui.empty({ icon: pane.icon, text: EW.t(pane.say) })));
      } else {
        aside.appendChild(h('div.ev-col', null, left));
        var sel = typeof def.sel === 'function' ? def.sel(ctx) : (def.sel || def.key);
        Array.prototype.forEach.call(aside.querySelectorAll('[data-sel]'), function (x) { if (x.dataset.sel === sel) { x.classList.add('ev-row--on'); x.setAttribute('aria-current', 'true'); } });
      }
      app.dataset.panes = '';
      app.insertBefore(aside, stage);
      aside.addEventListener('scroll', function () { paneY = aside.scrollTop; }, { passive: true });
      EW.motion.soon(function () { aside.scrollTop = paneY; });
    }
    if (stripSpec) {
      var stepWas = EW.motion.was('strip:' + stripSpec[0], stripSpec[1]);
      if (stepWas !== stripSpec[1]) app.setAttribute('data-step-moved', '');
    }
    return { app: app, main: main, col: col };
  }

  var mounted = null;

  function draw(how) {
    var cur = router.cur;
    var def = cur.def, st = def.states[cur.state];
    EW.audit.at = cur.state;
    EW.audit.lang = EW.i18n.current();
    document.title = product.title();
    drawn = host.ready() ? stamp() : '';

    var layout = st.layout || def.layout;
    var built, content;
    if (layout !== 'sheet') {
      content = renderScreen(def, cur.state, cur.args);
      if (EW.env.selftest && isEmpty(content)) EW.audit.add('empty', 'nothing is drawn');
      built = buildApp(layout, def, cur.state, makeCtx(def, cur.state, cur.args), content);
      mount(built.app, { screen: def.key, state: cur.state }, how);
      return;
    }
    var under = null, args = {};
    if (router.stack.length > 1) {
      var e = router.stack[router.stack.length - 2];
      under = EW.resolve('=' + e.state);
      args = e.args;
    } else if (st.over || def.over) {
      under = EW.resolve('=' + (st.over || def.over));
    }
    if (under && layoutOf(under) === 'sheet') under = null;
    if (under && under.def !== def && host.stateOf(under.def)) under.state = host.stateOf(under.def);
    if (under && !EW.env.selftest && mounted && mounted.state === under.state && !how.still) {
      openSheet(def, st, cur, how, null);
      return;
    }
    content = document.createDocumentFragment();
    if (under) {
      if (under.def !== def) host.load(under.def, under.state, true);
      var add = EW.audit.add, was = EW.rendering;
      EW.audit.add = function () { return; };
      content = renderScreen(under.def, under.state, args);
      EW.rendering = under;
      built = buildApp(layoutOf(under), under.def, under.state, makeCtx(under.def, under.state, args), content);
      EW.rendering = was;
      EW.audit.add = add;
    } else {
      built = buildApp('tab', { key: def.key, states: def.states, tab: def.tab }, cur.state, makeCtx(def, cur.state, cur.args), content);
    }
    mount(built.app, under ? { screen: under.def.key, state: under.state } : null, {});
    openSheet(def, st, cur, how, EW.env.selftest ? built.col : null);
  }

  function openSheet(def, st, cur, how, box) {
    var body = renderScreen(def, cur.state, cur.args);
    if (EW.env.selftest && isEmpty(body)) EW.audit.add('empty', 'the sheet is empty');
    EW.sheet.open({
      title: titleOf(def, st, makeCtx(def, cur.state, cur.args)),
      sub: st.sub ? EW.t(st.sub) : null,
      body: body, locked: !!st.locked, inplace: !!how.still,
      mount: box,
      onclose: function () { EW.back(); }
    });
    EW.motion.flush();
  }

  function mount(app, what, how) {
    mounted = what;
    if (how.enter && !EW.env.selftest) app.setAttribute('data-enter', '');
    if (how.arrive && !EW.env.selftest) app.setAttribute('data-arrive', '');
    if (!rootEl) rootEl = document.getElementById('ev-root');
    while (rootEl.firstChild) rootEl.removeChild(rootEl.firstChild);
    var skip = h('a.ev-skip', { href: '#ev-main' }, EW.say('skip'));
    skip.addEventListener('click', function (ev) { ev.preventDefault(); var m = document.getElementById('ev-main'); if (m) m.focus(); });
    rootEl.appendChild(skip);
    rootEl.appendChild(app);
    EW.motion.land(app);
    EW.motion.flush();
  }

  router.checkBand = function () {
    var b = EW.band();
    if (b !== router.band) { router.band = b; router.redraw(); }
  };

  EW.applyLook = function () {
    var root = document.documentElement;
    if (EW.env.mode === 'light' || EW.env.mode === 'dark') root.setAttribute('data-mode', EW.env.mode); else root.removeAttribute('data-mode');
    EW.applyTheme();
    root.style.setProperty('--ev-sl', String(EW.env.slow || 1));
    EW.motion.apply();
  };

  EW.setLang = function (lang) {
    EW.i18n.set(lang);
    EW.store.set('lang', EW.i18n.lang);
    EW.langHere('');
    var a = host.ready() ? host.call('SetLang', { lang: EW.i18n.lang }) : null;
    Promise.resolve(a).then(function () { drawn = ''; router.settle(); router.redraw(); }, EW.lost);
  };
  EW.setMode = function (mode) {
    EW.env.mode = (mode === 'light' || mode === 'dark') ? mode : 'system';
    EW.store.set('mode', EW.env.mode);
    EW.applyLook();
    router.redraw();
  };

  EW.mayNotify = function () { return 'Notification' in global ? global.Notification.permission : 'unsupported'; };
  EW.askNotify = function () { return global.Notification.requestPermission(); };

  EW.leave = function (url) { if (url) global.location.assign(url); };

  EW.steps({
    'SetLang': { run: function (a) { EW.setLang(a.lang); } },
    'SetAppearance': { run: function (a) { EW.setMode(a.look); } },
    'page': { run: function (a) {
      var it = product.nav.filter(function (n) { return n.id === a.to; })[0];
      if (it) router.show(it.screen, { by: 'direct' });
    } },
    'inner-back': { run: function () { EW.back(); } },
    'url-open': { run: function (a) { EW.leave(a.url); } },
    'reload': { run: function () { global.location.reload(); } },
    'open-alone': { run: function () { global.open(global.location.href, '_blank', 'noopener'); } }
  });
  EW.steps(product.steps);

  /* A page that needs no core: the program or the settings are not there. */
  function stop(state) {
    host.pages.shell = {}; host.pages.vault = {};
    land(EW.resolve('=site-entry.' + state), { by: 'direct' });
  }
  EW.lost = function (e) {
    EW.trouble = String((e && e.message) || e);
    host.attach(null);
    stop('core-missing');
  };

  function start(wanted) {
    host.pages.shell = {}; host.pages.vault = {};
    var entry = EW.entry;
    land(EW.resolve('=site-entry.ok'), { by: 'direct' });
    if (!global.EW_CORE) { EW.lost(new Error('no core')); return; }
    Promise.resolve().then(function () {
      return global.EW_CORE({ change: function (a) { if (a) router.answer(a, {}); else router.settle(); }, broke: EW.lost });
    }).then(function (core) {
      host.attach(core);
      return host.call('Start', { site: product.coreSite(EW.site), entry: entry, lang: EW.i18n.lang });
    }).then(function () {
      var first = product.entryScreen(entry);
      /* What this core cannot do yet says so at once, whoever asks for it. */
      if (first && host.lacks(first)) { EW.asked.drop(); land(absentAt(EW.screens[first]), { by: 'direct' }); } else if (first) router.show(first, { by: 'direct' });
      else if (wanted) router.show(wanted.target, { by: 'direct', args: wanted.args }); else router.show(EW.root(), { by: 'direct' });
    }).catch(EW.lost);
  }
  EW.start = start;

  EW.boot = function () {
    rootEl = document.getElementById('ev-root');
    EW.i18n.apply();
    if (global.top !== global.self) { stop('framed'); return; }
    EW.loadSite().then(begin, function (e) {
      EW.trouble = e.message; EW.wrongCell = e.cell || null;
      stop('config-failed');
    });
  };
  function begin() {
    if (EW.site.defaultLang && !EW.env.lang) EW.i18n.lang = EW.site.defaultLang;
    var offered = EW.langOptions().map(function (l) { return l.id; });
    if (offered.length && offered.indexOf(EW.i18n.lang) < 0) {
      EW.i18n.lang = offered.indexOf(EW.site.defaultLang) >= 0 ? EW.site.defaultLang : (offered.indexOf('en') >= 0 ? 'en' : offered[0]);
    }
    if (EW.query.lang) EW.langHere(EW.i18n.lang);
    EW.i18n.apply();
    EW.applyLook();
    router.band = EW.band();
    global.addEventListener('resize', router.checkBand);

    var icon = document.querySelector('link[rel="icon"]');
    if (icon) icon.setAttribute('href', EW.site.logo);
    /* An address brings what the visitor asks for. A page that is opened again (drawn anew, called back, a tab brought
       back) has it from this tab's own keeping; a new address without one starts with nothing. */
    var keep = new URLSearchParams(global.location.search), again = histNo() !== null;
    product.entryKeys.forEach(function (k) { keep.delete(k); });
    var tail = global.location.hash.slice(1), behind = product.entryTail.test(tail);
    /* Letter by letter as it stood in the address: what is signed may be made of it. */
    var came = behind ? tail : global.location.search.slice(1).split('&').filter(function (p) { var k = p.split('=')[0]; return k !== 'lang' && product.entryKeys.indexOf(k) >= 0; }).join('&');
    function readEntry(text) { return product.readEntry(Object.fromEntries(new URLSearchParams(text)), text); }
    EW.entry = readEntry(came);
    function stops() { return product.entryStops.indexOf(EW.entry.state) >= 0; }
    if (stops()) EW.asked.drop();
    else if (product.entryScreen(EW.entry)) EW.asked.keep(came);
    else if (again) {
      EW.entry = readEntry(EW.asked.read() || '');
      if (stops()) { EW.asked.drop(); EW.entry = readEntry(''); }
    } else EW.asked.drop();
    var rest = keep.toString();
    histAt = histNo() || 0;
    global.history.replaceState({ ew: histAt }, '', global.location.pathname + (rest ? '?' + rest : '') + (behind ? '' : global.location.hash));

    if (stops()) { stop(EW.entry.state); return; }
    global.addEventListener('hashchange', onHistory);
    global.addEventListener('popstate', onHistory);
    global.addEventListener('beforeunload', function (ev) {
      if (host.flying.length || (host.pages.shell.flying || []).length) { ev.preventDefault(); ev.returnValue = ''; }
    });
    start(parseHash());
  }
})(window);
