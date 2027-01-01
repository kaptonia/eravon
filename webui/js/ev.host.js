/* The module and its calls, in plain values. web/README.md says what each call does. Knows no screen. */
(function (global) {
  'use strict';
  var FILE = 'core.wasm';
  var PLACE = '__wbindgen_placeholder__', TABLE = '__wbindgen_externref_xform__';
  var RANDOM = '__wbg_getRandomValues_436a51d0629d84e1', THROW = '__wbg___wbindgen_throw_5d9e815e6fdf150f', DROP = '__wbindgen_object_drop_ref';
  var ASKED = [
    [TABLE, '__wbindgen_externref_table_grow'], [TABLE, '__wbindgen_externref_table_set_null'],
    [PLACE, '__wbg___wbindgen_jspi_spawn_poll_186c854bb4cd8b1a'], [PLACE, THROW], [PLACE, RANDOM], [PLACE, '__wbindgen_describe'], [PLACE, DROP]
  ].map(function (x) { return x.join('.'); }).sort();
  var CALLS = ['answer', 'boot', 'file', 'free', 'given', 'heard', 'kept', 'out', 'page', 'room', 'saved', 'step', 'tick'];
  var THROWN = 1028, MOST = 65536, LOOK = 32;

  function load() {
    return global.fetch(FILE).then(function (r) {
      if (!r.ok) throw new Error(FILE + ': ' + r.status);
      /* Worked on while it still comes, where the server says what it is. */
      if (global.WebAssembly.compileStreaming && r.headers.get('content-type') === 'application/wasm') return global.WebAssembly.compileStreaming(r);
      return r.arrayBuffer().then(function (b) { return global.WebAssembly.compile(b); });
    }).then(function (module) {
      var asks = global.WebAssembly.Module.imports(module).map(function (i) { return i.module + '.' + i.name; }).sort();
      if (asks.join() !== ASKED.join()) throw new Error(FILE + ' asks for ' + (asks.filter(function (a) { return ASKED.indexOf(a) < 0; }).join(', ') || 'less than it should'));
      return module;
    });
  }

  /* The core cannot tell good randomness from bad: what is all zeros or the same twice is not handed over. */
  var last = '';
  function draw(len) {
    var got = new Uint8Array(Math.max(len, LOOK));
    for (var at = 0; at < got.length; at += MOST) global.crypto.getRandomValues(got.subarray(at, at + MOST));
    var head = Array.prototype.join.call(got.subarray(0, LOOK), ' ');
    if (head === last || !got.some(function (x) { return x !== 0; })) throw new Error('no randomness');
    last = head;
    return got.subarray(0, len);
  }

  function start(module, kept) {
    var x = null, links = {}, coder = new TextEncoder(), reader = new TextDecoder();
    var real = {};
    real[RANDOM] = function (at, len) {
      try { new Uint8Array(x.memory.buffer, at >>> 0, len >>> 0).set(draw(len >>> 0)); } catch (e) { x.__wbindgen_exn_store(THROWN); }
    };
    real[THROW] = function (at, len) { throw new Error(reader.decode(lent(at >>> 0, len >>> 0))); };
    real[DROP] = function () { return; };
    ASKED.forEach(function (name) {
      var at = name.indexOf('.'), from = name.slice(0, at), what = name.slice(at + 1);
      (links[from] = links[from] || {})[what] = real[what] || function () { throw new Error(what + ' was called'); };
    });

    function lent(at, len) { return new Uint8Array(x.memory.buffer, at, len).slice(); }
    /* null: the browser had no memory for what was to be handed in. */
    function call(name, given) {
      var put = [], out = [];
      for (var i = 0; i < given.length; i++) {
        if (typeof given[i] === 'number') { out.push(given[i]); continue; }
        var bytes = typeof given[i] === 'string' ? coder.encode(given[i]) : given[i];
        var at = bytes.length ? x.room(bytes.length) >>> 0 : 0;
        if (bytes.length && !at) { put.forEach(function (p) { x.free(p[0], p[1]); }); return null; }
        if (bytes.length) { new Uint8Array(x.memory.buffer, at, bytes.length).set(bytes); put.push([at, bytes.length]); }
        out.push(at, bytes.length);
      }
      return x[name].apply(null, out);
    }
    function said(name, given) {
      var n = call(name, given);
      if (n === null) return { ok: false, fault: { code: 'E_WEB_MEMORY', detail: 'the browser gave no memory' } };
      return n < 0 ? null : JSON.parse(reader.decode(lent(x.out() >>> 0, n)));
    }
    /* What was handed in may have been too much for the memory: then it came broken. */
    function turn(name, given, instead) {
      var t = said(name, given);
      if (t.ok === false && instead) t = said(instead[0], instead[1]);
      if (t.save) t.save.changes = t.save.changes.map(function (c) { return [c.key, c.at === null ? null : lent(c.at, c.len)]; });
      if (t.give) t.give.bytes = lent(t.give.at, t.give.len);
      t.ask.forEach(function (a) { if (a.at !== undefined) a.bytes = lent(a.at, a.len); });
      return t;
    }

    return global.WebAssembly.instantiate(module, links).then(function (made) {
      x = made.exports;
      CALLS.concat('__wbindgen_exn_store').forEach(function (c) { if (typeof x[c] !== 'function') throw new Error(FILE + ' has no ' + c); });
      kept.forEach(function (k) { if (call('kept', k) === null) throw new Error('no memory'); });
      x.boot();
      return {
        page: function (name) { var p = said('page', [name]); return p && p.fault && !p.state ? null : p; },
        step: function (name, asked, now) { return said('step', [name, JSON.stringify(asked), now]); },
        file: function (name, bytes) { return call('file', [name, bytes]); },
        tick: function (now) { return turn('tick', [now]); },
        saved: function (id, took, now) { return turn('saved', [id, took ? 1 : 0, now]); },
        given: function (id, took, now) { return turn('given', [id, took ? 1 : 0, now]); },
        answer: function (ticket, came, status, body, now) { return turn('answer', [ticket, came, status, body, now], ['answer', [ticket, 2, 0, '', now]]); },
        heard: function (line, what, text, now) { return turn('heard', [line, what, text, now], ['heard', [line, 2, '', now]]); }
      };
    });
  }

  global.EvHost = { load: load, start: start };
})(window);
