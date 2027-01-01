/* Loads the core and works for it: what this browser keeps, files, time, and one page at a time. */
(function (global) {
  'use strict';
  var EW = global.EW, doc = global.document;
  var NAME = EW.product.id + '.web', VAULT = 'vault', HAD = 'had';
  var ASK_AGAIN = [150, 350, 700], QUICK = 1500, STAY = 5000, STIR = 60, DRAWN = 1500, LONGEST = 0x7fffffff, FOUR_HUNDRED_DAYS = 34560000;
  /* Steps the wallet in this page is asked for: first it says who pays, and whether it sends several at once. */
  var PURSE = { 'wallet-injected': 1, 'fuel-ask': 1, 'fee-ext-ask': 1, 'agent-send': 1, 'agent-switch': 1, 'agent-pay': 1, 'agent-wp-connect': 1, 'agent-wp-go': 1 };
  /* A state that says it is reading: this step does the reading. */
  var READS = { 'entry.opening': 'pl-open', 'pay-resume.none': 'pl-fresh' };
  var EMPTY = {
    shell: { messages: 0, flying: [], nodes: [], sync: { state: 'never', at: '' } },
    vault: { anchor: null, autoLock: false, autoLockSecs: 0, backup: { name: null }, pending: null, quick: 'none', sealed: null, triesLeft: 0 }
  };

  function wait(ms) { return new Promise(function (ok) { global.setTimeout(ok, ms); }); }
  /* Working on a passcode stops the page, so what was drawn has to be on the glass first. */
  function drawn() {
    if (doc.visibilityState !== 'visible') return wait(0);
    return Promise.race([wait(DRAWN), new Promise(function (ok) {
      (function look() {
        global.requestAnimationFrame(function () { if (doc.documentElement.hasAttribute('data-vt')) look(); else global.setTimeout(ok, 0); });
      })();
    })]);
  }
  var ahead = -Infinity;
  function now() {
    ahead = Math.max(ahead, Date.now() - global.performance.now());
    return Math.floor(global.performance.now() + ahead);
  }
  function phone() {
    var n = global.navigator;
    return n.userAgentData ? !!n.userAgentData.mobile : /Android|iPhone|iPad|iPod|Mobile/.test(n.userAgent) || (/Mac/.test(n.platform) && n.maxTouchPoints > 1);
  }
  function hex(bytes) { return Array.prototype.map.call(bytes, function (x) { return (x < 16 ? '0' : '') + x.toString(16); }).join(''); }
  function unhex(s) { return Uint8Array.from(String(s).match(/../g) || [], function (x) { return parseInt(x, 16); }); }
  function codeOf(a) { return (a && a.fault && a.fault.code) || null; }
  /* The other pages of the site learn that there is a wallet in this browser, and nothing else of it. */
  function marks(there) {
    if (EW.site.domain) doc.cookie = 'ew=' + (there ? '1' : '') + '; Domain=' + EW.site.domain + '; Secure; SameSite=Lax; Max-Age=' + (there ? FOUR_HUNDRED_DAYS : 0) + '; Path=/';
  }

  function core(module, ports) {
    var me = null, store = null, net = null, shut = null, missing = false, started = null;
    var waiting = null, drawing = false, timer = null, stirred = null, stayed = 0, lacks = {};
    var place = { persisted: null, iosTab: global.navigator.standalone === false, writable: true }, untold = false;
    var purse = { here: false, whole: [], who: null }, purseAsked = false, quick = false, eye = null;

    /* The core is let go of, and with it every line that stands open. */
    function leave() {
      if (net) net.stop();
      unlook();
      global.clearTimeout(timer); global.clearTimeout(stirred);
      me = store = net = stirred = null;
      drawing = false;
      free(null);
    }
    function gone(e) {
      var was = me;
      leave(); shut = shut || 'gone';
      if (was) global.setTimeout(function () { ports.broke(e); }, 0);
      throw e;
    }
    function ask(name, given) { try { return me[name].apply(null, given); } catch (e) { return gone(e); } }
    function has(screen) { var p = ask('page', [screen]); return !!p && EW.stateIndex[p.state] === screen; }

    function open(here) {
      return global.PageStore.open(NAME, { here: here, lost: lost }).then(null, function () { return null; }).then(function (s) {
        if (!s) { shut = 'storage-off'; return true; }
        if (s.elsewhere) return false;
        return global.EvHost.start(module, s.keys().map(function (k) { return [k, s.load(k)]; })).then(function (m) {
          me = m; store = s; shut = null; lacks = {};
          net = global.EvNet.open({
            answer: function (ticket, came, status, body) { if (me === m) go(ask('answer', [ticket, came, status, body, now()])); },
            heard: function (line, what, text) { if (me === m) go(ask('heard', [line, what, text, now()])); },
            purse: global.EvPurse.start
          });
          missing = EW.store.get(HAD) === '1' && !s.load(VAULT);
          marks(!!s.load(VAULT));
          return true;
        });
      });
    }
    /* The page before this one may still be letting go. */
    function first(waits) {
      return open(false).then(function (got) {
        if (got) return null;
        if (!waits.length) { shut = 'other-tab'; return null; }
        return wait(waits[0]).then(function () { return first(waits.slice(1)); });
      });
    }
    function lost() {
      leave(); shut = 'other-tab';
      ports.change({ applied: 'Lock', ok: true, 'goto': 'start.other-tab', args: {}, how: 'clear' });
    }

    function step(name, args, at) {
      return ask('step', [name, { args: args || {}, at: at || {} }, now()]);
    }
    function arm(at) {
      global.clearTimeout(timer);
      timer = typeof at === 'number' ? global.setTimeout(beat, Math.min(LONGEST, Math.max(0, at - now()))) : null;
    }
    function soon() { global.clearTimeout(timer); timer = global.setTimeout(beat, 0); }
    /* The step that is under way ends. With null there is no answer: the page locked over it. */
    function free(a) {
      var w = waiting;
      waiting = null;
      if (w) global.setTimeout(function () { w(a); }, 0);
      if (untold) global.setTimeout(tell, 0);
    }
    function stir() {
      if (stirred === null) stirred = global.setTimeout(function () { stirred = null; ports.change(); }, STIR);
    }
    /* One turn of the core. Returns an answer that no step waits for: it locked by itself. */
    function turned(t) {
      var mine = me, alone = null;
      net.drop(t.drop);
      try { net.ask(t.ask); } catch (e) { gone(e); }
      if (t.save) keep(t.save.changes).then(function (took) { if (mine === me) go(ask('saved', [t.save.id, took, now()])); });
      if (t.give) {
        var took = hand(t.give);
        global.setTimeout(function () { if (mine === me) go(ask('given', [t.give.id, took, now()])); }, 0);
      }
      if (t.done && t.done !== true) {
        if (t.done.applied === 'Lock') unlook();
        if (waiting && t.done.applied !== 'Lock') free(t.done); else { free(null); alone = t.done; }
      } else if (t.done === true && waiting) free({ ok: true });
      if (!drawing) arm(t.wakeMs);
      if (t.stir) stir();
      return alone ? after(alone, null) : null;
    }
    function go(t) { var a = turned(t); if (a) ports.change(a); }
    /* Whether it is time to lock. Asked before anything that counts as using the page, also after a computer slept. */
    function lapsed() { return me && !drawing ? turned(ask('tick', [now()])) : null; }
    function beat() { var a = lapsed(); if (a) ports.change(a); }
    function used() {
      if (!me || drawing || now() - stayed < STAY) return;
      var a = lapsed();
      if (a) { ports.change(a); return; }
      stayed = now();
      step('Stay');
    }

    function tell() {
      if (!me) return;
      untold = !!waiting;
      if (untold) return;
      step('StoreSaid', place);
      step('PurseSaid', purse);
      soon();
      ports.change();
    }
    function persist() {
      var s = global.navigator.storage;
      if (!s || !s.persist) return;
      s.persist().then(function (yes) { place.persisted = yes; tell(); }, function () { return; });
    }
    function keep(changes) {
      if (!store) return Promise.resolve(false);
      return store.save(changes).then(function () {
        changes.forEach(function (c) {
          if (c[0] !== VAULT) return;
          EW.store.set(HAD, c[1] ? '1' : '');
          marks(!!c[1]);
          missing = false;
          if (c[1] && !place.persisted) persist();
        });
        return true;
      }, function () { return false; });
    }
    function hand(file) { try { EW.download(file.name, file.bytes, file.type); return true; } catch (e) { return false; } }

    /* A step that takes longer: what it says now is drawn first. */
    function work() {
      return new Promise(function (ok) {
        var mine = me;
        waiting = ok; drawing = true;
        global.clearTimeout(timer);
        ports.change();
        drawn().then(function () { if (mine === me) { drawing = false; beat(); } });
      });
    }

    /* What the core left to the page: errors in the visitor's words, and what is not there yet. */
    function after(a, screen) {
      var code = codeOf(a), says = EW.product.faults[code];
      delete a.more;
      if (code === 'E_WEB_NO_STEP') a = { applied: '', ok: false, absent: 'step' };
      else if (code === 'E_WEB_NO_READ') a = { applied: a.applied, ok: false, absent: 'page' };
      else if (says) a.toast = { tone: 'bad', head: EW.t(says[0]), next: EW.t(says[1]), detail: code + ': ' + a.fault.detail };
      var to = a['goto'] ? a['goto'].split('.')[0] : (screen || null);
      /* A screen that an answer names is open in the core already; one that is not is opened before it is called missing. */
      if (a['goto'] && !has(to)) {
        var o = step('Open', { screen: to, args: a.args || {}, by: a.how === 'clear' ? 'clear' : 'go' });
        if (o['goto']) { a['goto'] = o['goto']; a.args = o.args; to = o['goto'].split('.')[0]; }
        if (!o.ok || !has(to)) a.absent = 'page'; else if (!o['goto']) a['goto'] = ask('page', [to]).state;
        soon();
      }
      if (!to || a.absent || !has(to)) return a;
      var state = ask('page', [to]).state;
      if (READS[state]) {
        var r = step(READS[state], {}, { screen: to, state: state, args: a.args || {} });
        if (codeOf(r) === 'E_WEB_NO_READ') a.absent = 'page';
        else if (r.more) work().then(function (x) { if (x) ports.change(after(x, to)); });
        else if (r['goto']) return after(r, null);
      }
      return a;
    }
    function visit(args) {
      var a = lapsed();
      if (a) return a;
      soon();
      if (eye && args.by !== 'beside') unlook();
      a = step('Open', args);
      if (codeOf(a) !== 'E_WEB_NO_PAGE') return args.by === 'beside' ? a : after(a, args.screen);
      if (args.by === 'beside') return { applied: 'Open', ok: false, absent: 'page' };
      /* A page that is not there yet: whoever is not in yet comes to the door all the same. */
      a = step('Open', { screen: 'unlock', args: {}, by: args.by });
      if (/^home\b/.test(a['goto'])) return { applied: 'Open', ok: false, absent: 'page' };
      if (!a['goto']) { a['goto'] = ask('page', ['unlock']).state; a.args = {}; }
      return after(a, null);
    }
    function start(args) {
      started = args;
      if (shut) return { applied: 'Start', ok: true };
      soon();
      purse = { here: false, whole: [], who: null };
      var a = step('Start', EW.util.merge(args, { store: place, zone: -new Date().getTimezoneOffset(), quick: quick, phone: phone(), origin: global.location.origin }));
      global.EvPurse.told(pursed);
      return a;
    }
    /* Whether there is a wallet in this page, told again when that changes. */
    function pursed() {
      if (purseAsked) return;
      global.EvPurse.now().then(function (f) {
        if (purseAsked || JSON.stringify(f) === JSON.stringify(purse)) return;
        purse = f; tell();
      });
    }
    function withPurse(name, args, at) {
      if (purseAsked) return { applied: name, ok: false };
      var mine = me;
      purseAsked = true;
      return global.EvPurse.ready().then(function (f) {
        purseAsked = false;
        if (mine !== me) return { applied: name, ok: false };
        if (f) { purse = f; step('PurseSaid', purse); }
        return take(name, args, at);
      });
    }

    /* A face or a finger: the browser asks for it, and the core is told what came. Another step gives the question up. */
    function unlook() { var e = eye; eye = null; if (e) e.abort(); }
    function looks(at, args, run) {
      unlook();
      var mine = me, here = eye = new global.AbortController(), state = EW.stateIndex[at];
      return run(here.signal).then(function (r) {
        if (eye !== here || mine !== me) return null;
        eye = null;
        var with_ = { screen: state, state: at, args: args || {} };
        if (r.refused) return Promise.resolve(take('QuickRefused', { why: r.refused }, with_)).then(function (a) { a.why = r.refused; return a; });
        var secret = Array.from(r.secret);
        return take(r.id ? 'QuickMade' : 'QuickSecret', r.id ? { id: hex(r.id), salt: hex(r.salt), secret: secret } : { secret: secret }, with_);
      });
    }
    function made(stop) { return global.WebUnlock.make({ site: EW.siteName(), label: EW.product.name + ' ' + EW.ui.short(ask('page', ['vault']).anchor), stop: stop }); }
    function asked(stop) { var s = ask('page', ['vault']).sealed; return global.WebUnlock.ask({ id: unhex(s.id), salt: unhex(s.salt), stop: stop }); }
    function goesOn(said) { said.then(function (a) { if (a) ports.change(a); }); }
    /* What a step answered may be followed by the question of the browser. */
    function quickly(name, args, a) {
      if (!a || !me) return a;
      if (name === 'QuickEnable' && a['goto'] === 'quick-unlock.busy') goesOn(looks(a['goto'], a.args, made));
      if (name === 'QuickUnlock' && a['goto'] === 'unlock.quick-busy') goesOn(looks(a['goto'], a.args, asked));
      if (name === 'SetQuick' && args.on) {
        if (a.ok) return looks('set-security.normal', {}, made).then(function (x) { return x ? Object.assign(x, { applied: name }) : { applied: name, ok: false, why: 'missed' }; });
        if (!a.fault && !a['goto']) a.why = 'pin';
      }
      return a;
    }
    function takeOver() {
      return open(true).then(function () {
        start(EW.util.merge(started, { lang: EW.i18n.lang }));
        var to = EW.product.entryScreen(started.entry) || 'start', a = visit({ screen: to, state: null, args: {}, by: 'clear' });
        return a['goto'] || a.absent ? EW.util.merge(a, { how: 'clear' }) : { applied: 'TakeOver', ok: true, 'goto': ask('page', [to]).state, args: {}, how: 'clear' };
      });
    }

    function snapshot(page) {
      if (shut) {
        if (page === 'start' && shut !== 'gone') return { state: 'start.' + shut, fatal: null, store: { iosTab: place.iosTab } };
        return EMPTY[page] || null;
      }
      var p = ask('page', [page]);
      if (page === 'start' && missing && p && /^start(\.pending|\.a2hs)?$/.test(p.state)) p.state = 'start.missing';
      return global.EvWhen.plain(p, page);
    }
    function take(name, args, at) {
      var a = lapsed();
      if (a) return a;
      if (eye) unlook();
      a = step(name, args, at);
      if (a.more) return work().then(function (x) { return x ? quickly(name, args, after(x, null)) : { applied: name, ok: false }; });
      if (name === 'Lock' && a.ok) free(null);
      soon();
      return quickly(name, args, after(a, null));
    }
    /* A file goes to the core with the step that takes it, and the core holds one: of several, each goes by itself.
       One that is refused goes once more at the end, so that the page shows what is wrong with it. */
    function carry(name, args, file, more, at) {
      return file.arrayBuffer().then(function (b) {
        if (!me) return { applied: name, ok: false };
        var id = ask('file', [String(file.name), new Uint8Array(b)]);
        if (id === null) return after({ applied: name, ok: false, fault: { code: 'E_WEB_MEMORY', detail: 'no memory for the file' } }, null);
        return take(name, Object.assign({}, args, more(id)), at);
      });
    }
    function each(name, args, at) {
      var bad = null, last = { applied: name, ok: true };
      function one(f) { return carry(name, args, f.file, function (id) { return { files: [{ name: f.name, size: f.size, file: id }] }; }, at); }
      return args.files.reduce(function (before, f) {
        return before.then(function () { return one(f); }).then(function (a) { if (a.ok) last = a; else bad = f; });
      }, Promise.resolve()).then(function () { return bad ? one(bad) : last; });
    }

    ['pointerdown', 'keydown', 'wheel'].forEach(function (e) { doc.addEventListener(e, used, { capture: true, passive: true }); });
    doc.addEventListener('visibilitychange', function () { if (doc.visibilityState === 'visible') beat(); });

    var api = {
      snapshot: snapshot,
      /* Whether this core has a screen at all. */
      lacks: function (screen) {
        if (shut) return false;
        if (lacks[screen] !== undefined) return lacks[screen];
        soon();
        lacks[screen] = codeOf(step('Open', { screen: screen, args: {}, by: 'beside' })) === 'E_WEB_NO_PAGE';
        return lacks[screen];
      },
      step: function (name, args, at) {
        if (name === 'Start') return start(args);
        if (shut) {
          if (name === 'TakeOver' && shut === 'other-tab') return takeOver();
          return name === 'Open' && args.screen !== 'start' ? { applied: name, ok: true, 'goto': 'start.' + shut, args: {} } : { applied: name, ok: name === 'Open' || name === 'SetLang' };
        }
        if (name === 'Open') return visit(args);
        if (name === 'SetLang') { soon(); return step(name, args, at); }
        if (Array.isArray(args.files)) return each(name, args, at);
        if (args.file instanceof global.Blob) return carry(name, args, args.file, function (id) { return { file: id }; }, at);
        if (PURSE[name] && global.EvPurse.here()) return withPurse(name, args, at);
        return take(name, typeof args.file === 'string' ? EW.util.merge(args, { file: null }) : args, at);
      }
    };
    return first(ASK_AGAIN).then(function () {
      var s = global.navigator.storage;
      return shut || !s || !s.persisted ? null : s.persisted().then(function (yes) { place.persisted = yes; }, function () { return; });
    }).then(function () {
      return Promise.race([global.WebUnlock.can(), wait(QUICK)]).then(function (yes) { quick = yes === true; });
    }).then(function () { return api; });
  }

  function tooOld() { return !(global.WebAssembly && global.TextDecoder && global.crypto && global.crypto.getRandomValues && global.navigator.locks && global.Blob && global.Blob.prototype.arrayBuffer); }

  global.EW_CORE = function (ports) {
    if (global.isSecureContext === false) return Promise.reject(new Error('this address is not https'));
    if (tooOld()) {
      return {
        snapshot: function (page) { return page === 'start' ? { state: 'start.unsupported', fatal: null, store: { iosTab: false } } : EMPTY[page] || null; },
        step: function (name, args) { return name === 'Open' && args.screen !== 'start' ? { applied: name, ok: true, 'goto': 'start.unsupported', args: {} } : { applied: name, ok: true }; }
      };
    }
    return global.EvHost.load().then(function (module) { return core(module, ports); });
  };
})(window);
