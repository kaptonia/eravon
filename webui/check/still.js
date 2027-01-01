(function (global) {
  'use strict';
  var EW = global.EW, SIM = global.EW_SIM, util = EW.util;
  var audit = EW.audit, seen = {};
  EW.env.selftest = true;
  audit.add = function (kind, detail) {
    var id = [kind, audit.at, audit.lang, detail].join('|');
    if (!seen[id]) { seen[id] = true; audit.items.push({ kind: kind, at: audit.now || audit.at, lang: audit.lang, detail: String(detail) }); }
  };
  var used = SIM.used = { steps: {}, opens: {} };
  function use(name, screen, state, args) {
    var u = ((used.steps[screen] = used.steps[screen] || {})[name] = used.steps[screen][name] || { at: {}, args: {} });
    u.at[state] = 1;
    Object.keys(args || {}).forEach(function (k) { if (args[k] !== undefined) (u.args[k] = u.args[k] || []).push(kindOf(args[k])); });
  }
  function kindOf(v) {
    if (v === null) return 'null';
    if (Array.isArray(v)) return 'list';
    if (typeof v === 'string') return /^0x[0-9a-fA-F]{40}$/.test(v) ? 'address' : 'string';
    if (typeof v === 'number') return Number.isInteger(v) ? 'int' : 'number';
    return typeof v === 'boolean' ? 'bool' : 'object';
  }
  EW.host.canStep = function (name) {
    var r = EW.rendering || EW.router.cur;
    if (r && !EW.host.globals[name] && !(r.def.does && r.def.does[name])) use(name, r.def.key, r.state);
    if (!r || EW.host.globals[name] || (r.def.does && r.def.does[name])) return true;
    var def = SIM.screens[r.def.key], own = SIM.now(r.def.key);
    return !def || !!SIM.findRule(def, def.states[own] && (def.states[own].as || own) === r.state ? own : r.state, name);
  };

  /* Which fields the screens look at: every path that is read while drawing. */
  var paths = SIM.paths = {};
  function watch(v, path, screen) {
    if (v === null || typeof v !== 'object' || v.nodeType || !(Array.isArray(v) || util.isPlain(v))) return v;
    return new Proxy(v, { get: function (o, k) {
      var x = o[k];
      if (typeof k === 'symbol' || typeof x === 'function') return x;
      var p = Array.isArray(o) ? path + '[]' : path + '.' + k;
      if (!Array.isArray(o) || k !== 'length') { (paths[screen] = paths[screen] || {})[p] = 1; }
      return Array.isArray(o) && k === 'length' ? x : watch(x, p, screen);
    } });
  }
  if ((global.EW_ENV || {}).record) {
    util.isPlain = function (v) {
      if (v === null || typeof v !== 'object') return false;
      var proto = Object.getPrototypeOf(v);
      return proto === Object.prototype || proto === null;
    };
    Object.keys(EW.screens).forEach(function (key) {
      var def = EW.screens[key];
      ['render', 'title', 'sub', 'actions', 'sel', 'strip'].forEach(function (k) {
        var inner = def[k];
        if (typeof inner === 'function') def[k] = function (ctx) { return inner(watched(ctx, key)); };
      });
      Object.keys(def.states).forEach(function (sk) {
        var t = def.states[sk].title;
        if (typeof t === 'function') def.states[sk].title = function (ctx) { return t(watched(ctx, key)); };
      });
    });
  }
  function watched(ctx, key) {
    return Object.assign({}, ctx, { d: watch(ctx.d, '', key), shell: watch(ctx.shell, '', 'shell'), vault: watch(ctx.vault, '', 'vault') });
  }

  function staticChecks() {
    Object.keys(SIM.screens).forEach(function (key) {
      var def = SIM.screens[key], real = EW.screens[key];
      audit.now = key;
      if (!real) { audit.add('shape', 'samples for a screen that is not there'); return; }
      Object.keys(def.states).forEach(function (sk) {
        var as = def.states[sk].as || sk;
        if (!real.states[as]) audit.add('shape', sk + ' draws a state the screen does not have');
        var over = def.states[sk].over || def.over;
        if (over && !SIM.resolve(over)) audit.add('dangling', 'under: ' + over);
      });
      Object.keys(real.states).forEach(function (sk) {
        if (!real.states[sk].own && !Object.keys(def.states).some(function (x) { return (def.states[x].as || x) === sk; })) audit.add('shape', 'no sample draws ' + sk);
        var auto = real.states[sk].auto;
        if (auto && !SIM.findRule(def, sk, auto.step)) audit.add('unwired', 'by itself: ' + auto.step);
      });
      Object.keys(def.steps || {}).forEach(function (name) {
        util.list(def.steps[name]).forEach(function (rule) {
          util.list(rule.at).forEach(function (a) { if (!def.states[a] && !SIM.stateIndex[a]) audit.add('badkey', name + ' at ' + a); });
          ['via', 'to'].forEach(function (k) { if (typeof rule[k] === 'string' && rule[k] !== '<' && !SIM.resolve(rule[k])) audit.add('dangling', name + ' leads to ' + rule[k]); });
        });
      });
      if (real.back && !EW.resolve(real.back)) audit.add('dangling', 'back: ' + real.back);
    });
    Object.keys(EW.screens).forEach(function (key) {
      if (!SIM.screens[key] && Object.keys(EW.screens[key].states).some(function (s) { return !EW.screens[key].states[s].own; })) audit.add('shape', key + ' has no samples');
    });
    EW.product.nav.forEach(function (n) { if (!EW.screens[n.screen]) audit.add('dangling', 'main navigation: ' + n.screen); });
    audit.now = null;
  }

  /* Press every key of the state shown and keep what each asked for. Nothing is carried out. */
  function press(show) {
    var host = EW.host, was = [host.step, EW.go, EW.back, EW.copy, EW.download, EW.menu, EW.router.show, EW.toast];
    function put(v) { host.step = v[0]; EW.go = v[1]; EW.back = v[2]; EW.copy = v[3]; EW.download = v[4]; EW.menu = v[5]; EW.router.show = v[6]; EW.toast = v[7]; }
    var at = EW.router.cur, nothing = function () { return; };
    nothing.clear = nothing;
    function step(name, args, pane, as) {
      var r = pane || at, own = as ? null : (r.def.does && r.def.does[name]) || host.globals[name];
      if (own) { if (r.def.does && r.def.does[name]) try { own.run(args || {}, EW.router.ctx()); } catch (e) { audit.add('throw', name + ': ' + (e && e.message)); } return Promise.resolve({ ok: true }); }
      use(name, as || r.def.key, as || r.state, args || {});
      return Promise.resolve({ ok: true });
    }
    function open(target, args) {
      var to = EW.resolve(target);
      if (!to) { audit.add('dangling', 'a key leads to ' + target); return; }
      var o = used.opens[to.def.key] = used.opens[to.def.key] || {};
      Object.keys(args || {}).forEach(function (k) { if (args[k] !== undefined) (o[k] = o[k] || []).push(kindOf(args[k])); });
    }
    function menu(src, items) {
      items.filter(Boolean).forEach(function (it) { if (it.disabled) return; if (it.onclick) it.onclick(); if (it.step) step(it.step, it.args); else if (it.go) open(it.go, it.goArgs); });
    }
    var fakes = [step, open, nothing, nothing, function () { audit.add('shape', 'the page makes a file itself'); }, menu, function (t, o) { open(t, o && o.args); return true; }, nothing];
    function keys() { return Array.prototype.slice.call((document.querySelector('dialog[open]') || document.getElementById('ev-root')).querySelectorAll('button, select, input[type=checkbox], input[type=search]')).filter(function (b) { return !b.disabled && !b.closest('.ev-tabs, .ev-side'); }); }
    Array.prototype.forEach.call(document.querySelectorAll('.ev-word--pick input'), function (x) { put(fakes); x.value = 'word'; x.dispatchEvent(new Event('input')); put(was); });
    var n = keys().length;
    for (var i = 0; i < n; i++) {
      var list = keys();
      if (list.length !== n) { put(was); show(); list = keys(); }
      if (!list[i]) continue;
      put(fakes);
      try {
        if (list[i].tagName === 'SELECT') list[i].dispatchEvent(new Event('change'));
        else if (list[i].type === 'search') list[i].dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
        else list[i].click();
      } catch (e) { audit.add('throw', 'pressing ' + list[i].textContent.slice(0, 30) + ': ' + (e && e.message)); }
      put(was);
      if (i + 1 < n) show();
    }
  }

  SIM.draw = async function (langs, wide) {
    var states = [], pages = {};
    Object.keys(SIM.screens).forEach(function (k) { states = states.concat(Object.keys(SIM.screens[k].states)); });
    staticChecks();
    for (var l = 0; l < langs.length; l++) {
      EW.i18n.set(langs[l]);
      for (var i = 0; i < states.length; i++) {
        var sk = states[i], def = SIM.screens[SIM.stateIndex[sk]], as = def.states[sk].as || sk;
        audit.now = sk;
        var show = function () {
          SIM.reset();
          SIM.force = sk;
          EW.router.stack.length = 0;
          try { EW.router.show('=' + as, { by: 'direct' }); } catch (e) { audit.add('throw', String(e && e.stack || e).slice(0, 400)); }
          SIM.force = null;
        };
        show();
        if (EW.trouble) { audit.add('throw', EW.trouble); EW.trouble = null; return { items: audit.items, stopped: sk }; }
        var cur = EW.router.cur.state;
        if (cur !== as) audit.add('shape', 'asked for ' + as + ', drew ' + cur);
        var box = document.querySelector('dialog[open]') || document.getElementById('ev-main');
        var text = (box ? box.textContent : '') + ' ' + (document.querySelector('.ev-side') || {}).textContent;
        var raw = /.{0,30}(undefined|\bnull\b|NaN|\[object|\{\d\}).{0,20}/.exec(text);
        if (raw) audit.add('raw', raw[0]);
        if (langs[l] !== 'zh') {
          var zh = /.{0,12}[\u4e00-\u9fff]+.{0,12}/.exec(text.replace(/中文|[\u4e00-\u9fff]+ (?=[A-Z][a-z])/g, ''));   // regions are written in both languages
          if (zh) audit.add('words', 'Chinese in ' + langs[l] + ': ' + zh[0]);
        }
        var over = document.documentElement.scrollWidth - document.documentElement.clientWidth;
        if (wide && over > 1) audit.add('wide', 'wider than the window by ' + over);
        if (wide) Array.prototype.forEach.call((document.querySelector('dialog[open]') || document.getElementById('ev-root')).querySelectorAll('.ev-key'), function (k) {
          var r = document.createRange(), tops = [], w = document.createTreeWalker(k, NodeFilter.SHOW_TEXT);
          while (w.nextNode()) {
            r.selectNodeContents(w.currentNode);
            Array.prototype.forEach.call(r.getClientRects(), function (x) { if (x.width > 1 && !tops.some(function (y) { return Math.abs(y - x.top) < 8; })) tops.push(x.top); });
          }
          var box = k.getBoundingClientRect(), out = 0;
          Array.prototype.forEach.call(k.querySelectorAll(':scope > span'), function (x) { var w = x.getBoundingClientRect(); out = Math.max(out, box.left + 5 - w.left, w.right - box.right + 5); });
          if ((k.scrollWidth > k.clientWidth + 1 || out > 0) && !k.classList.contains('ev-key--round')) audit.add('key', 'the words are cut off: ' + k.textContent);
          if (tops.length > 2) audit.add('key', 'three lines on a key: ' + k.textContent);
        });
        if (!l) (pages[def.key] = pages[def.key] || []).push(EW.host.snapshot(def.key));
        if (!l) (pages.shell = pages.shell || []).push(EW.host.snapshot('shell')), (pages.vault = pages.vault || []).push(EW.host.snapshot('vault'));
        if (!l && (global.EW_ENV || {}).press) press(show);
      }
    }
    return { items: audit.items, states: states.length, screens: Object.keys(SIM.screens).length, pages: pages, used: used, paths: Object.keys(paths).reduce(function (m, k) { m[k] = Object.keys(paths[k]); return m; }, {}) };
  };
})(window);
