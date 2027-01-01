(function (global) {
  'use strict';
  var TURN = 'turn', ROWS = 'rows';

  function asked(request) {
    return new Promise(function (ok, no) {
      request.onsuccess = function () { ok(request.result); };
      request.onerror = function () { no(request.error); };
    });
  }

  function hold(name, steal, lost) {
    return new Promise(function (ok, no) {
      global.navigator.locks.request(name, steal ? { steal: true } : { ifAvailable: true }, function (lock) {
        if (!lock) { ok(null); return null; }
        return new Promise(function (free) { ok(free); });
      }).catch(function (e) { no(e); lost(); });
    });
  }

  function open(name, options) {
    var o = options || {}, gone = false, free = null, db = null;
    function lost() {
      if (gone) return;
      gone = true;
      if (db) db.close();
      if (o.lost) o.lost();
    }
    return hold(name, !!o.here, lost).then(function (f) {
      if (!f) return { elsewhere: true };
      free = f;
      var request = global.indexedDB.open(name, 1);
      request.onupgradeneeded = function () { request.result.createObjectStore(ROWS); request.result.createObjectStore(TURN); };
      return asked(request).then(function (d) {
        db = d;
        db.onversionchange = lost;
        var tx = db.transaction([TURN, ROWS], 'readwrite', { durability: 'strict' });
        var turns = tx.objectStore(TURN), rows = tx.objectStore(ROWS), kept = new Map(), mine = 0;
        var finished = new Promise(function (ok, no) { tx.oncomplete = ok; tx.onabort = tx.onerror = function () { no(tx.error || new Error('not opened')); }; });
        asked(turns.get(TURN)).then(function (n) { mine = (n || 0) + 1; turns.put(mine, TURN); }).catch(function () { return; });
        Promise.all([asked(rows.getAllKeys()), asked(rows.getAll())]).then(function (r) { r[0].forEach(function (k, i) { kept.set(k, r[1][i]); }); }).catch(function () { return; });
        return finished.then(function () { return store(kept, mine); });
      }).catch(function (e) { free(); if (db) db.close(); throw e; });
    });

    function store(kept, mine) {
      return {
        load: function (key) { var v = kept.get(key); return v ? v.slice() : null; },
        keys: function () { return Array.from(kept.keys()); },
        save: function (changes) {
          if (gone) return Promise.reject(new Error('open in another page'));
          var set = changes.map(function (c) { return [c[0], c[1] === null ? null : c[1].slice()]; });
          return new Promise(function (ok, no) {
            var why = null, tx = db.transaction([TURN, ROWS], 'readwrite', { durability: 'strict' });
            var rows = tx.objectStore(ROWS), turn = tx.objectStore(TURN).get(TURN);
            turn.onsuccess = function () {
              if (turn.result !== mine) { why = new Error('open in another page'); tx.abort(); return; }
              try { set.forEach(function (c) { if (c[1] === null) rows.delete(c[0]); else rows.put(c[1], c[0]); }); } catch (e) { why = e; tx.abort(); }
            };
            tx.onabort = function () { no(why || tx.error || new Error('not stored')); };
            tx.oncomplete = function () {
              set.forEach(function (c) { if (c[1] === null) kept.delete(c[0]); else kept.set(c[0], c[1]); });
              ok();
            };
          });
        },
        close: function () { gone = true; db.close(); free(); }
      };
    }
  }

  function random(into) {
    for (var at = 0; at < into.length; at += 65536) global.crypto.getRandomValues(into.subarray(at, at + 65536));
    return into;
  }

  global.PageStore = { open: open, random: random };
})(globalThis);
