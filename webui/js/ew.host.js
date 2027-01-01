(function (global) {
  'use strict';
  var EW = global.EW;
  var util = EW.util;

  var core = null;
  var host = EW.host = { pages: { shell: {}, vault: {} }, flying: [], globals: {}, seed: null };
  var kept = {};

  host.attach = function (c) { core = c; };
  host.ready = function () { return !!core; };
  host.canStep = function () { return true; };
  host.lacks = function (screen) { return !!(core && core.lacks && core.lacks(screen)); };
  host.snapshot = function (page) { return core ? core.snapshot(page) : null; };

  host.shared = function () {
    host.pages.shell = host.snapshot('shell') || {};
    host.pages.vault = host.snapshot('vault') || {};
  };
  host.stateOf = function (def) {
    var page = host.snapshot(def.key);
    return page && page.state && EW.stateIndex[page.state] === def.key ? page.state : null;
  };

  /* keep: the visitor stays on this screen, or comes back to it */
  host.load = function (def, state, keep) {
    var page = util.clone(host.snapshot(def.key) || {});
    var own = def.local ? util.val(def.local, page) : {};
    var had = keep ? kept[def.key] : null;
    var seed = had ? null : (host.seed && host.seed(def.key, state));
    Object.keys(own).forEach(function (k) {
      page[k] = had && k in had ? had[k] : (seed && k in seed ? seed[k] : own[k]);
    });
    if (def.arrive) def.arrive(page, state, had ? had.$state : null);
    host.pages[def.key] = page;
    kept[def.key] = { $state: state };
    Object.keys(own).forEach(function (k) {
      Object.defineProperty(kept[def.key], k, { enumerable: true, get: function () { return page[k]; } });
    });
    return page;
  };

  /* A fresh arrival: what was typed or unfolded elsewhere is gone. The list beside the screen keeps its own. */
  host.forget = function (but) {
    Object.keys(kept).forEach(function (k) { if (k !== but) { delete kept[k]; delete host.pages[k]; } });
  };

  /* Something only this page knows (what is ticked, unfolded, copied) on the screen shown now. */
  host.put = function (screen, more) {
    var cur = EW.router.cur, page = host.pages[screen];
    if (!cur || cur.def.key !== screen || !page) return;
    Object.keys(more).forEach(function (k) { page[k] = more[k]; });
    EW.redraw();
  };

  EW.steps = function (table) {
    Object.keys(table).forEach(function (k) { host.globals[k] = table[k]; });
  };

  function broke(name, e) {
    return { applied: name, ok: false, toast: { tone: 'bad', head: EW.say('stepFailed'), detail: String((e && e.message) || e) } };
  }

  host.call = function (name, args, at) {
    if (!core) throw new Error('no core');
    return core.step(name, args || {}, at || null);
  };

  /* `as`: the screen whose step it is, where the core knows the step on another one only. */
  host.step = function (name, args, pane, as) {
    var at = pane || EW.router.cur;
    var own = as ? null : (at && at.def.does && at.def.does[name]) || host.globals[name];
    args = args || {};
    if (own) {
      own.run(args, pane ? EW.router.paneCtx() : EW.router.ctx());
      return Promise.resolve({ applied: name, ok: true });
    }
    var visit = EW.router.visit;
    var said;
    host.flying.push(name);
    try { said = Promise.resolve(host.call(name, args, at ? { screen: as || at.def.key, state: at.state, args: at.args } : null)); } catch (e) { said = Promise.reject(e); }
    return said.catch(function (e) { return broke(name, e); }).then(function (a) {
      var i = host.flying.indexOf(name);
      if (i >= 0) host.flying.splice(i, 1);
      EW.router.answer(a || {}, { visit: visit, pane: pane || null });
      return a;
    });
  };
})(window);
