/* What the core asks of the wallet in this page (web/README.md, `purse`): to send, all at once or one. Knows no screen.
   Whether a wallet may be asked again is the core's to say: what is not known here is answered as not known. */
(function (global) {
  'use strict';
  var EW = global.EW;
  var WHOLE = 0, LATE = 1, BROKE = 2;
  var LONGEST = 300000, LOOK = 2000, CAPABLE = 3000;
  var NO = { 4001: 'refused', 4100: 'account', 4200: 'refused', 4902: 'chain', 5710: 'chain', 5750: 'refused', '-32601': 'refused', '-32602': 'refused' };

  function wait(ms) { return new Promise(function (ok) { global.setTimeout(ok, ms); }); }
  function hex(n) { return '0x' + BigInt(n).toString(16); }
  function ask(p, method, params) {
    return Promise.resolve().then(function () { return p.request(params ? { method: method, params: params } : { method: method }); });
  }
  function no(why) { var e = new Error(why); e.why = why; return e; }
  function whyOf(e) { return (e && (e.why || NO[e.code] || NO[e.data && e.data.originalError && e.data.originalError.code])) || null; }
  function lower(x) { return String(x || '').toLowerCase(); }

  function connect(p) {
    return ask(p, 'eth_requestAccounts').then(function (all) {
      if (!all || !all[0]) throw no('refused');
      return String(all[0]);
    });
  }
  /* The chains on which this account sends several transfers as one, or not at all. */
  function wholeOn(p, who) {
    return Promise.race([ask(p, 'wallet_getCapabilities', [who]), wait(CAPABLE)]).then(function (all) {
      return Object.keys(all || {}).filter(function (k) {
        var a = (all[k] || {}).atomic;
        return !!a && (a.status === 'supported' || a.status === 'ready');
      }).map(Number).filter(function (n) { return Number.isSafeInteger(n) && n > 0; });
    }, function () { return []; });
  }
  function facts(p, who) {
    return (who ? wholeOn(p, who) : Promise.resolve([])).then(function (whole) { return { here: true, whole: whole, who: who ? lower(who) : null }; });
  }
  /* What can be told without asking the visitor anything. */
  function now() {
    var p = EW.wallet();
    if (!p) return Promise.resolve({ here: false, whole: [], who: null });
    return ask(p, 'eth_accounts').then(function (all) { return facts(p, all && all[0]); }, function () { return facts(p, null); });
  }

  /* Before a step that may ask the wallet: which account pays, and whether it sends several at once. What was answered
     holds for the question that follows, so that nobody is asked twice for one press. */
  var just = null;
  function ready() {
    var p = EW.wallet();
    if (!p) return now();
    just = connect(p).then(function (who) { return { who: who }; }, function (e) { return { no: whyOf(e) || 'refused' }; });
    return just.then(function (r) { return r.who ? facts(p, r.who) : null; });
  }

  function onChain(p, chain) {
    var want = hex(chain);
    function there() { return ask(p, 'eth_chainId').then(function (id) { return Number(id) === Number(chain); }); }
    return there().then(function (yes) {
      return yes || ask(p, 'wallet_switchEthereumChain', [{ chainId: want }]).then(there);
    }).then(function (yes) { if (!yes) throw no('chain'); }, function () { throw no('chain'); });
  }

  /* A set of transfers has a number of its own; the chain knows their hashes once it is in a block. */
  function hashes(p, id, stopped) {
    return ask(p, 'wallet_getCallsStatus', [id]).then(function (s) { return s; }, function () { return null; }).then(function (s) {
      var got = ((s && s.receipts) || []).map(function (r) { return r.transactionHash; }).filter(Boolean);
      if (stopped()) return [];
      if (!s || s.status === 100 || s.status === 'PENDING') return wait(LOOK).then(function () { return stopped() ? [] : hashes(p, id, stopped); });
      if (got.length) return got.filter(function (x, i) { return got.indexOf(x) === i; });
      if (s.status >= 400 && s.status < 500) throw no('refused');
      throw new Error('no hashes');
    });
  }
  function one(m) {
    var c = { to: m.to, value: hex(m.value || 0) };
    if (m.data && m.data !== '0x') c.data = m.data;
    return c;
  }
  function send(p, who, q, stopped) {
    if (!q.whole) return ask(p, 'eth_sendTransaction', [Object.assign({ from: who }, one(q.moves[0]))]).then(function (tx) { return [String(tx)]; });
    return ask(p, 'wallet_sendCalls', [{ version: '2.0.0', from: who, chainId: hex(q.chain), atomicRequired: true, calls: q.moves.map(one) }]).then(function (r) {
      return hashes(p, typeof r === 'string' ? r : r.id, stopped);
    });
  }

  /* q: {chain, moves, whole, from}; `from` is the one account that may send them, or null. `answer(came, body)` is called once, unless it is given up first. Given up or late, nothing
     more is sent: only a question the wallet shows already cannot be taken back. */
  function start(q, answer) {
    var p = EW.wallet(), over = false, sending = false, timer = null, had = just;
    just = null;
    function end(came, v) {
      if (over) return;
      over = true; global.clearTimeout(timer);
      answer(came, v ? JSON.stringify(v) : '');
    }
    function stopped() { return over; }
    timer = global.setTimeout(function () { end(LATE); }, LONGEST);
    Promise.resolve().then(function () {
      if (!p) throw no('refused');
      return had ? had.then(function (r) { if (r.no) throw no(r.no); return r.who; }) : connect(p);
    }).then(function (who) {
      if (q.from && lower(q.from) !== lower(who)) throw no('account');
      return onChain(p, q.chain).then(function () { return ask(p, 'eth_accounts'); }).then(function (all) {
        if (!all || lower(all[0]) !== lower(who)) throw no('account');
        if (over) return null;
        sending = true;
        return send(p, who, q, stopped);
      });
    }).then(function (sent) {
      if (!sent) return;
      if (sent.length && sent.every(function (x) { return /^0x[0-9a-fA-F]{64}$/.test(x); })) end(WHOLE, { sent: sent }); else end(BROKE);
    }, function (e) {
      var why = whyOf(e) || (sending ? null : 'refused');
      if (why) end(WHOLE, { sent: [], why: why }); else end(BROKE);
    });
    return { stop: function () { over = true; global.clearTimeout(timer); } };
  }

  /* Calls back when something of this may have changed. */
  function told(then) {
    var heard = null;
    function look() {
      var p = EW.wallet();
      if (p && p !== heard && typeof p.on === 'function') {
        heard = p;
        try { p.on('accountsChanged', then); } catch (e) { heard = p; }
      }
      then();
    }
    EW.walletTold(look);
    look();
  }

  global.EvPurse = { here: EW.walletHere, now: now, ready: ready, start: start, told: told };
})(window);
