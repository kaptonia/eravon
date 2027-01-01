/* The network for the core: it says what to ask, and is told what came. web/README.md has each kind. A question is
   answered once, unless it is given up, and nothing given up is heard of again. */
(function (global) {
  'use strict';
  var WHOLE = 0, LATE = 1, BROKE = 2, TEXT = 0, GONE = 2, SMALL = 256 * 1024;

  /* `to` has answer(ticket, came, status, body), heard(line, what, text) and purse(question, answer), which gives back how
     to let go of it. */
  function open(to) {
    var lines = new Map(), asked = new Map(), over = false;

    function answered(ticket, came, status, body) {
      if (over || !asked.delete(ticket)) return;
      to.answer(ticket, came, status, body);
    }
    function later(ticket) { global.setTimeout(function () { answered(ticket, BROKE, 0, ''); }, 0); }

    function line(a) {
      var ws, late;
      asked.set(a.ticket, function () { global.clearTimeout(late); shut(ws); });
      try { ws = new global.WebSocket(a.url); } catch (e) { later(a.ticket); return; }
      ws.binaryType = 'arraybuffer';
      late = global.setTimeout(function () { shut(ws); answered(a.ticket, LATE, 0, ''); }, a.withinMs);
      ws.onopen = function () {
        global.clearTimeout(late);
        if (!asked.has(a.ticket)) { shut(ws); return; }
        lines.set(a.ticket, ws);
        answered(a.ticket, WHOLE, 0, '');
      };
      ws.onmessage = function (m) {
        if (lines.get(a.ticket) !== ws) return;
        if (typeof m.data === 'string') { to.heard(a.ticket, TEXT, m.data); return; }
        lines.delete(a.ticket); shut(ws); to.heard(a.ticket, GONE, '');
      };
      ws.onclose = function () {
        global.clearTimeout(late);
        if (lines.get(a.ticket) === ws) { lines.delete(a.ticket); to.heard(a.ticket, GONE, ''); } else answered(a.ticket, BROKE, 0, '');
      };
    }
    function shut(ws) {
      if (!ws) return;
      ws.onopen = ws.onmessage = ws.onclose = null;
      try { ws.close(); } catch (e) { return; }
    }

    /* Reads no more than `most`, and waits no longer than `idle` for the next piece. */
    function body(r, most, alive) {
      if (!r.body) return Promise.resolve(new Uint8Array(0));
      var from = r.body.getReader(), parts = [], n = 0;
      return from.read().then(function next(p) {
        if (p.done) {
          var all = new Uint8Array(n), at = 0;
          parts.forEach(function (x) { all.set(x, at); at += x.length; });
          return all;
        }
        alive();
        n += p.value.length;
        if (n > most) { from.cancel(); throw new Error('more than was asked for'); }
        parts.push(p.value);
        return from.read().then(next);
      });
    }
    /* With `whole` the body comes back whatever the status: a shop and a node say in it what is wrong. */
    function request(a, method, whole) {
      var stop = new AbortController(), late = null, slow = false;
      function wait(ms) { global.clearTimeout(late); late = global.setTimeout(function () { slow = true; stop.abort(); }, ms); }
      asked.set(a.ticket, function () { global.clearTimeout(late); stop.abort(); });
      wait(a.idleMs || a.withinMs);
      global.fetch(a.url, {
        method: method, headers: a.headers, body: a.bytes, signal: stop.signal,
        mode: 'cors', credentials: 'omit', redirect: 'error', referrerPolicy: 'no-referrer', cache: 'no-store'
      }).then(function (r) {
        if (!whole && (!r.ok || method === 'HEAD')) return [r.status, r.ok ? '' : (r.headers.get('X-Reason') || '')];
        if (a.idleMs) wait(a.idleMs);
        return body(r, a.most || SMALL, function () { if (a.idleMs) wait(a.idleMs); }).then(function (b) { return [r.status, b]; });
      }).then(function (got) {
        global.clearTimeout(late);
        answered(a.ticket, WHOLE, got[0], got[1]);
      }, function () {
        global.clearTimeout(late);
        answered(a.ticket, slow ? LATE : BROKE, 0, '');
      });
    }

    var kinds = {
      open: line,
      say: function (a) { var ws = lines.get(a.line); if (ws && ws.readyState === 1) ws.send(a.text); },
      put: function (a) { request(a, 'PUT'); },
      post: function (a) { request(a, 'POST', true); },
      get: function (a) { request(a, 'GET'); },
      head: function (a) { request(a, 'HEAD'); },
      purse: function (a) {
        var it = null;
        asked.set(a.ticket, function () { if (it) it.stop(); });
        it = to.purse({ chain: a.chain, moves: a.moves, whole: a.whole, from: a.from || null }, function (came, body) { answered(a.ticket, came, came === WHOLE ? 200 : 0, body); });
      }
    };
    function drop(n) {
      var stop = asked.get(n), ws = lines.get(n);
      asked.delete(n); lines.delete(n);
      if (stop) stop();
      shut(ws);
    }
    return {
      ask: function (list) {
        list.forEach(function (a) { if (!kinds[a['do']]) throw new Error('the core asks for ' + a['do']); kinds[a['do']](a); });
      },
      drop: function (list) { list.forEach(drop); },
      stop: function () { over = true; Array.from(asked.keys()).concat(Array.from(lines.keys())).forEach(drop); }
    };
  }

  global.EvNet = { open: open };
})(window);
