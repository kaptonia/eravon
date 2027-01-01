(function (global) {
  'use strict';
  var EW = global.EW, SIM = global.EW_SIM, fake = EW.fake;
  var util = EW.util;
  var ENV = global.EW_ENV || {};

  SIM.env = { scene: ENV.scene || 'ready', net: ENV.net || 'ok', slow: ENV.slow || 1, still: !!ENV.still, quick: ENV.quick || 'yes' };

  SIM.scenes = [
    { id: 'first', hasKey: false, order: 'none' },
    { id: 'ready', hasKey: true, order: 'none' },
    { id: 'signed', hasKey: true, order: 'signed' },
    { id: 'paid', hasKey: true, order: 'paid' },
    { id: 'opened', hasKey: true, order: 'opened' },
    { id: 'confirm', hasKey: true, order: 'confirm' },
    { id: 'disputed', hasKey: true, order: 'disputed' },
    { id: 'ruled', hasKey: true, order: 'ruled' },
    { id: 'closed', hasKey: true, order: 'closed' }
  ];
  SIM.nets = ['ok', 'partial', 'down'];
  SIM.scene = function () {
    var s = SIM.scenes.filter(function (x) { return x.id === SIM.env.scene; })[0];
    return { id: s.id, hasKey: s.hasKey, order: s.order, net: SIM.env.net };
  };
  SIM.setScene = function (id) { SIM.env.scene = id; };

  function blankSession() { return { payout: null, judge: null, ship: null, shipTo: null, signed: 0, backup: null, receipt: false }; }
  SIM.session = blankSession();
  SIM.reset = function () { SIM.session = blankSession(); };

  SIM.screens = {};
  SIM.stateIndex = {};
  SIM.screen = function (key, def) {
    def.key = key;
    def.layout = def.layout || 'page';
    Object.keys(def.states).forEach(function (sk) { SIM.stateIndex[sk] = key; });
    SIM.screens[key] = def;
  };
  function pick(def) {
    if (def.choose && router.cur) return def.choose(SIM.ctx());
    var d = def.defaults || {}, sc = SIM.scene();
    if (d.net && d.net[sc.net]) return d.net[sc.net];
    if (d.scene && d.scene[sc.id]) return d.scene[sc.id];
    return def.states[def.key] ? def.key : Object.keys(def.states)[0];
  }
  /* A site with trading off: no new order, and no address to pay an old one to. All the rest goes on. */
  var CLOSED = [
    [/^(pay|pay-confirm|pay-sign)(\.|$)|^entry\.need-key$|^pay-resume\.none$/, 'pay.trading-off'],
    [/^order\.pay(-part|-locked)?$|^(order-save|receipt-hand)(\.|$)|^pay-address(\.(wait|injected|reading|part|unread|disagree|locked))?$|^pay-resume\.(again|need-save|need-receipt)$/, 'order.trading-off'],
    [/^pay-batch\.(list|k-of-n|stopped|one-only|count-bad)$/, 'orders.active']
  ];
  SIM.resolve = function (target, exact) {
    var r = resolve(target, exact);
    if (!r || SIM.force || EW.site.own.trading !== false) return r;
    CLOSED.forEach(function (c) { if (c[0].test(r.state)) r = resolve(c[1], true); });
    return r;
  };
  function resolve(target, exact) {
    if (!target) return null;
    var t = String(target);
    if (t.charAt(0) === '=') { t = t.slice(1); exact = true; }
    var def = SIM.screens[t];
    if (def && !(exact && def.states[t])) return { def: def, state: pick(def) };
    return SIM.stateIndex[t] ? { def: SIM.screens[SIM.stateIndex[t]], state: t } : null;
  }

  /* The checks draw one sample state after another: this is the one asked for. */
  SIM.force = null;
  var ports = null;
  var pages = {};
  var now = {};
  var laid = {};
  var flying = [];
  var timer = null;
  var saved = null;
  SIM.now = function (screen) { return now[screen]; };
  SIM.pages = function () { return pages; };
  SIM.save = function (name, text) { saved = { name: name, type: 'application/octet-stream', bytes: text }; };

  var router = SIM.router = { cur: null, stack: [], navCount: 0 };

  function leftScreen(to, from) { return !!to && to.def !== from; }
  function landedOn(state) { return function (to) { return !!to && to.state === state; }; }
  function reached(screen) { return function (to) { return !!to && to.def.key === screen; }; }
  function keyMade() { if (!SIM.scene().hasKey) SIM.setScene('ready'); }
  function keyGone() { SIM.reset(); SIM.setScene('first'); }
  function orderSigned() {
    var s = SIM.session, parts = SIM.pay, r = parts.raw(SIM.ctx()), L = r.link || {};
    if (L.payout && L.payout.accepted) s.payout = L.payout.accepted;
    var on = parts.shown(r).opened.cands.filter(function (c) { return c.on; })[0];
    var c = on && parts.CAND[on.id];
    if (c) s.judge = { address: c.address, name: util.clone(c.name), guild: c.kind === 'guild' };
    if (L.ship === true || L.ship === false) s.ship = L.ship;
    s.shipTo = L.ship && L.shipTo ? util.clone(L.shipTo) : null;
    s.signed = (r.signed && r.signed.orders && r.signed.orders.length) || 1;
    s.backup = null;
    s.receipt = false;
    SIM.setScene('signed');
  }
  function orderPaid() { SIM.session.receipt = true; SIM.setScene('paid'); }
  function backedUp() { SIM.session.backup = { at: fake.minute(0) }; }
  function receiptHanded() { SIM.session.receipt = true; }
  var EFFECTS = {
    'SetPin': { screen: 'passcode-set', ok: leftScreen, run: keyMade },
    'RecoverWords': { screen: 'passcode-set', ok: leftScreen, run: keyMade },
    'RestoreBackup': { screen: 'restore-file', ok: leftScreen, run: keyMade },
    'Wipe': { screen: 'wipe', ok: landedOn('wipe.done'), run: keyGone },
    'wipe': { screen: 'set-wipe', ok: landedOn('set-wipe.done'), run: keyGone },
    'pl-sign-done': { screen: 'pay-sign', ok: landedOn('pay-sign.signed'), run: orderSigned },
    'ExportBackup': { screen: 'backup-file', ok: landedOn('backup-file.made'), run: backedUp },
    'pack-save': { screen: 'order-save', ok: landedOn('order-save.saved'), run: backedUp },
    'recovery-download': [
      { screen: 'set-recovery', ok: landedOn('set-recovery.saved'), run: backedUp },
      { screen: 'set-passcode', ok: landedOn('set-recovery.saved'), run: backedUp }
    ],
    'bo-open': { screen: 'receipt-hand', ok: leftScreen, run: receiptHanded },
    'refresh': [
      { screen: 'pay-address', ok: reached('pay-arrived'), run: orderPaid },
      { screen: 'pay-batch', ok: function (to) { return !!to; }, run: orderPaid }
    ],
    'wallet-injected': { screen: 'pay-address', ok: reached('pay-arrived'), run: orderPaid }
  };
  function effect(name, from, to) {
    util.list(EFFECTS[name]).forEach(function (e) { if (from.key === e.screen && e.ok(to, from)) e.run(); });
  }
  function remembered() {
    var b = SIM.session.backup;
    if (!b) return;
    pages.shell.backup.done = true;
    var was = pages.vault.backup;
    pages.vault.backup = util.merge(was, { at: b.at, name: was.name || fake.recoveryName(), orders: was.ordersNow || 0, stale: false, why: null });
  }

  function shellPage() {
    var sc = SIM.scene(), net = SIM.env.net;
    return {
      messages: (sc.order === 'opened' || sc.order === 'disputed') ? 2 : 0,
      flying: flying.slice(),
      sync: { state: net === 'down' ? 'failed' : 'done', at: fake.clock(0) },
      nodes: fake.chains.map(function (c, i) {
        return { name: c.name, state: net === 'down' ? 'down' : (net === 'partial' && i === 1 ? 'partial' : 'ok') };
      }),
      release: { version: '0.0.0-sample', manifest: fake.hash.manifest },
      backup: { done: sc.hasKey }
    };
  }
  function vaultPage() {
    var has = SIM.scene().hasKey;
    return {
      vault: has ? 'open' : 'absent', unlocked: has, anchor: has ? fake.addr.buyer : null,
      triesLeft: 5, wordsShown: false, autoLock: true, autoLockSecs: 900,
      backup: { at: has ? fake.minute(-48) : null, name: has ? fake.recoveryName() : null, orders: 0, ordersNow: 0, stale: false, why: null },
      store: { writable: true, persisted: true, home: false, iosTab: false },
      pending: null, otherTab: false, pinLeft: null, sealed: SIM.session.quick ? { id: '0c', salt: '0d' } : null,
      quick: SIM.env.quick === 'none' ? 'none' : (SIM.session.quick ? 'on' : 'off')
    };
  }

  SIM.lite = function () {
    return { scene: SIM.scene(), net: SIM.env.net, lang: EW.i18n.current(), t: EW.t, fake: fake, site: EW.site, session: SIM.session };
  };
  SIM.ctx = function () { return ctxOf(router.cur.def, router.cur.state); };
  function ctxOf(def, state) {
    var cur = { def: def, state: state, args: {} }, st = router.stack;
    for (var i = st.length - 1; i >= 0; i--) if (SIM.stateIndex[st[i].state] === def.key) { cur.args = st[i].args || {}; break; }
    var sub = cur.state === cur.def.key ? '' : cur.state.slice(cur.def.key.length + 1);
    return {
      key: cur.def.key, state: cur.state, sub: sub, args: cur.args || {}, d: pages[cur.def.page || cur.def.key], shell: pages.shell, vault: pages.vault,
      scene: SIM.scene(), net: SIM.env.net,
      is: function () { return Array.prototype.indexOf.call(arguments, sub) >= 0; }
    };
  }

  function enter(def, state, keep) {
    var st = def.states[state], lite = SIM.lite();
    if (!keep) {
      flying = util.list(st.flying).slice();
      pages = { shell: shellPage(), vault: vaultPage() };
      laid = {};
    }
    laid[def.key] = true;
    if (st.shell) pages.shell = util.merge(pages.shell, util.val(st.shell, lite));
    if (st.vault) pages.vault = util.merge(pages.vault, util.val(st.vault, lite));
    remembered();
    var page = def.page || def.key;
    pages[page] = util.merge(util.merge(pages[page] || {}, util.val(def.base, lite) || {}), util.val(st.data, lite));
    now[def.key] = state;
  }
  /* Where the visitor is on the way in goes along in the address; the page itself has it as values. */
  function setupPage(args, state) {
    var v = pages.vault, e = SIM.entry;
    var kind = args.p || (e && (e.state === 'ok' || e.state === 'back-refused') ? 'pay' : null);
    if ((!v.pending || args.p) && kind) v.pending = { kind: kind, title: fake.order(0).name };
    if (args.left !== undefined) v.triesLeft = v.pinLeft = Number(args.left);
    if (args.n !== undefined && v.backup) v.backup.ordersNow = Number(args.n);
    v.merged = args.n !== undefined ? Number(args.n) : 2;
  }
  function layoutOf(r) { return r.def.states[r.state].layout || r.def.layout; }
  function enterAll(r) {
    var st = router.stack, under = null;
    if (layoutOf(r) === 'sheet') {
      if (st.length > 1) under = SIM.resolve(st[st.length - 2].state, true);
      else under = SIM.resolve(r.def.states[r.state].over || r.def.over, true);
      if (under && layoutOf(under) === 'sheet') under = null;
    }
    if (under) enter(under.def, under.state, false);
    enter(r.def, r.state, !!under);
    if (r.def.area === 'setup') setupPage(router.cur.args || {}, r.state);
  }

  /* Go to a state the way the page will: the same list of screens to go back to is kept here. */
  SIM.show = router.show = function (target, o) {
    o = o || {};
    var r = SIM.resolve(target, o.exact);
    if (!r) throw new Error('no such sample screen: ' + target);
    router.navCount += 1;
    if (timer) { clearTimeout(timer); timer = null; }
    var entry = { state: r.state, args: o.args || {} };
    if (o.by === 'direct') router.stack = [entry];
    else if (o.by === 'back' && router.stack.length) router.stack[router.stack.length - 1] = entry;
    else if (o.replace && router.stack.length) router.stack[router.stack.length - 1] = entry;
    else router.stack.push(entry);
    router.cur = { def: r.def, state: r.state, args: entry.args, by: o.by || 'go' };
    enterAll(r);
    var auto = r.def.states[r.state].auto;
    if (auto && !o.noAuto && !SIM.env.still && o.by !== 'direct' && o.by !== 'back') {
      timer = setTimeout(function () {
        timer = null;
        Promise.resolve(step(auto.step, auto.args || {}, null)).then(function (a) { ports.change(wire(a)); });
      }, (auto.after || 1200) * SIM.env.slow);
    }
    var walk = r.def.states[r.state].walk;
    if (walk && !SIM.env.still && o.by !== 'direct' && o.by !== 'back') walk(SIM.ctx());
    return r;
  };
  /* Something the chain or the other side does while the visitor stays here. */
  SIM.later = function (ms, fn) {
    var nav = router.navCount;
    setTimeout(function () { if (nav === router.navCount) { fn(); ports.change(); } }, ms * SIM.env.slow);
  };

  function open(a) {
    var r, i;
    if (router.cur && router.cur.def.leave && a.by !== 'beside') router.cur.def.leave(SIM.ctx());
    if (SIM.force) a.state = SIM.force;
    r = SIM.resolve(a.state || a.screen, !!a.state);
    if (router.cur && JSON.stringify(a.args || {}) === JSON.stringify(router.cur.args)) a.args = router.cur.args;
    if (a.by === 'beside') { enter(r.def, r.state, true); return { applied: 'Open', ok: true }; }
    if (a.by === 'back') {
      for (i = router.stack.length - 1; i > 0; i--) if (SIM.stateIndex[router.stack[i].state] === r.def.key && i < router.stack.length - (router.stack.length > 1 && router.cur.def !== r.def ? 1 : 0)) break;
      router.stack.length = i + 1;
      var e = router.stack[i];
      SIM.show(e && SIM.stateIndex[e.state] === r.def.key ? e.state : r.state, { by: 'back', exact: true, args: e ? e.args : a.args });
    } else {
      if (a.by === 'clear') router.stack = [];
      if (r.def.opened) r.def.opened(a);
      SIM.show(a.state || a.screen, { by: a.by, exact: !!a.state, args: a.args, replace: a.replace });
    }
    var toast = router.cur.def.states[router.cur.state].toast;
    var moved = router.cur.def.key !== a.screen;
    return { applied: 'Open', ok: true, 'goto': moved ? router.cur.state : null, args: moved ? router.cur.args : null, toast: toast ? util.val(toast, SIM.lite()) : null };
  }

  function matches(rule, state, screen) {
    if (rule.at === undefined || rule.at === '*') return true;
    return util.list(rule.at).some(function (a) { return a === state || a === '*' || a === screen + '.*'; });
  }
  SIM.globals = {
    'refresh': { wait: 900, chain: true, redraw: true, toast: function () { return { tone: 'ok', head: EW.t('SyncDone') }; } }
  };
  SIM.findRule = function (def, state, name) {
    var rules = util.list(def && def.steps && def.steps[name]);
    for (var i = 0; i < rules.length; i++) if (matches(rules[i], state, def.key)) return rules[i];
    return SIM.globals[name] || null;
  };

  function step(name, args, at) {
    if (name === 'Open') return open(args);
    if (name === 'Start') { SIM.entry = args.entry; pages = { shell: shellPage(), vault: vaultPage() }; return { applied: name, ok: true }; }
    if (name === 'SetLang') { if (router.cur) enterAll(SIM.resolve(router.cur.state, true)); return { applied: name, ok: true }; }
    /* The page before these knows the order that is being paid for. */
    /* A wallet made for a question that waits: the core begins at its first page. */
    if (at && name === 'NewIdentity' && at.screen === 'start' && router.cur.def.area === 'ask') {
      var flow = { flow: 'new', p: router.cur.def.key.slice(4) };
      SIM.show('new-words', { by: 'step', args: flow });
      return { applied: name, ok: true, 'goto': 'new-words', args: flow, how: 'push' };
    }
    if (at && name === 'pay-later' && router.cur.def.key === 'pay-resume') at.screen = 'pay-resume';
    var beside = !!at && !!router.cur && at.screen !== router.cur.def.key;
    var def = beside ? SIM.screens[at.screen] : router.cur.def;
    if (at && !beside && def.states[at.state] && at.state !== (def.states[router.cur.state].as || router.cur.state)) { router.cur.state = at.state; }
    var state = beside ? now[at.screen] : router.cur.state;
    var rule = SIM.findRule(def, state, name);
    if (!rule) throw new Error(name + ' is not a step of ' + state);
    if (rule.chain && SIM.env.net === 'down') {
      return { applied: 'Trouble', ok: false, fault: { code: 'E_NO_NODES' }, toast: { tone: 'bad', head: EW.t('SyncNextTransport'), next: EW.t('WNeedTwoNodes') } };
    }
    if (beside) {
      if (rule.set) rule.set(pages[def.page || def.key], args, SIM.ctx());
      var aside = typeof rule.to === 'function' ? rule.to(args, SIM.ctx()) : rule.to;
      return { applied: name, ok: true, 'goto': aside || null, args: rule.args ? rule.args(args, SIM.ctx()) : null };
    }
    if (SIM.before) SIM.before(def, name, SIM.ctx());
    var ctx = SIM.ctx(), from = { state: state, args: router.cur.args };
    if (rule.first && rule.first(args, ctx)) ports.change();
    if (rule.via) { SIM.show(rule.via, { by: 'step', replace: true, exact: true, noAuto: true, args: from.args }); ports.change(); }
    var nav = router.navCount;
    flying.push(name);
    function finish() {
      var i = flying.indexOf(name);
      if (i >= 0) flying.splice(i, 1);
      if (router.navCount !== nav) return { applied: name, ok: true };
      saved = null;
      var had = router.stack.length;
      if (rule.set) rule.set(pages[def.page || def.key], args, ctx);
      var to = typeof rule.to === 'function' ? rule.to(args, ctx) : rule.to;
      if (rule.run) { var r = rule.run(args, ctx); if (typeof r === 'string') to = r; }
      var cut = had > 0 && router.stack.length === 0;
      var target = to && to !== '<' ? SIM.resolve(to) : null;
      effect(name, def, target);
      if (target) target = SIM.resolve(to);
      var out = { applied: name, ok: typeof rule.ok === 'function' ? !!rule.ok(args, ctx) : rule.ok !== false, save: saved };
      if (rule.hit) out.hit = !!rule.hit(args, ctx);
      if (rule.back || to === '<') { out.how = 'back'; } else if (target) {
        var over = SIM.moved ? SIM.moved(target.state) : null;
        var replace = rule.replace !== undefined ? rule.replace : target.def === def;
        var give = rule.args ? rule.args(args, ctx) : {};
        if (over && router.stack.length > 1 && router.stack[router.stack.length - 2].state !== over.state) { out.over = { screen: over.screen, args: SIM.putUnder(over) }; replace = false; }
        else if (rule.via && !replace) router.stack[router.stack.length - 1] = from;
        SIM.show(target.state, { by: 'step', exact: true, replace: replace, args: give });
        out['goto'] = target.state; out.args = give; out.how = cut ? 'clear' : (rule.peer ? 'peer' : (replace ? 'replace' : 'push'));
      } else if (rule.via) {
        SIM.show(from.state, { by: 'step', exact: true, replace: true, args: from.args });
        out['goto'] = from.state; out.args = from.args; out.how = 'replace';
      }
      if (rule.toast) out.toast = util.val(rule.toast, SIM.ctx());
      return out;
    }
    var wait = (rule.wait || 0) * SIM.env.slow;
    if (!wait || SIM.env.still) return finish();
    return new Promise(function (ok) { setTimeout(function () { ok(finish()); }, wait); });
  }

  SIM.putUnder = function (over) {
    var st = router.stack, args = over.args || {}, top = st.length - 1;
    for (var i = top; i >= 0; i--) {
      var r = SIM.resolve(st[i].state, true);
      if ((r.def.key === over.screen && JSON.stringify(st[i].args || {}) === JSON.stringify(args)) || i === top || (i === top - 1 && layoutOf(r) !== 'tab')) st.splice(i, 1);
    }
    st.push({ state: over.state, args: args });
    return args;
  };

  function plain(v) { return v === undefined ? null : JSON.parse(JSON.stringify(v)); }
  function wire(a) { return plain(a); }

  function own(screen, page) { var def = EW.screens[screen]; return def && def.local ? util.val(def.local, util.clone(page)) : {}; }
  function wanted(screen) { return SIM.shape && SIM.shape.pages[screen] ? Object.keys(SIM.shape.pages[screen].fields || {}) : null; }
  /* The samples hold more than a page shows: only what core-shape.json names goes out. */
  function trim(type, v) {
    var types = SIM.shape.types;
    if (v === null || v === undefined) return v;
    type = type.replace(/\?$/, '');
    if (type.charAt(0) === '[') return Array.isArray(v) ? v.map(function (x) { return trim(type.slice(1, -1), x); }) : v;
    if (type.charAt(0) !== '@' || typeof v !== 'object') return v;
    return only(types[type.slice(1)], v);
  }
  function only(fields, v) {
    var out = {};
    Object.keys(fields).forEach(function (k) { if (k in v) out[k] = trim(fields[k], v[k]); });
    return out;
  }
  SIM.page = function (name) {
    var def = SIM.screens[name];
    /* The list beside stays while the screen moves on: its sample is laid again. */
    if (def && now[name] && !laid[name] && router.cur && def !== router.cur.def) enter(def, now[name], true);
    var from = def ? (now[name] ? pages[def.page || def.key] : null) : pages[name];
    if (!from) return null;
    if (def && def.view) from = def.view(ctxOf(def, now[name]));
    var out = {}, fields = wanted(name), mine = def ? own(name, from) : {};
    Object.keys(from).forEach(function (k) { if (!(k in mine) && (!fields || fields.indexOf(k) >= 0)) out[k] = from[k]; });
    if (fields) out = only(SIM.shape.pages[name].fields || {}, out);
    if (def && 'state' in from) throw new Error(name + ' has a field named state');
    if (def) out.state = def.states[now[name]].as || now[name];
    return plain(out);
  };
  /* What the visitor had typed or ticked in this sample state. */
  SIM.seed = function (screen) {
    var def = SIM.screens[screen], from = def && pages[def.page || def.key], out = {};
    if (def && def.view) from = def.view(ctxOf(def, now[screen]));
    Object.keys(from ? own(screen, from) : {}).forEach(function (k) { if (from && k in from) out[k] = util.clone(from[k]); });
    return out;
  };

  global.EW_CORE = function (p) {
    ports = p;
    EW.host.seed = SIM.seed;
    return {
      snapshot: SIM.page,
      step: function (name, args, at) {
        var a = step(name, plain(args), plain(at));
        return a && typeof a.then === 'function' ? a.then(wire) : wire(a);
      }
    };
  };
})(window);
