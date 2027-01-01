(function (EW, SIM) {
  'use strict';
  var fake = EW.fake, merge = EW.util.merge;
  var M = SIM.agent = {};

  function twice(two) { return '0x' + new Array(21).join(two); }
  M.KEY = { buyer: twice('12'), shop: twice('34') };
  M.NEXT = { buyer: twice('13'), shop: twice('35') };
  M.STD = twice('56');
  M.NEW_TO = twice('78');
  M.MINE = fake.addr.payout;
  M.HAVE = 120;
  M.LINE = 'eravon.key/1:SAMPLE';
  M.LINK = 'https://eravon.shop.example/#wallet=SAMPLE';
  M.GROK = 'grokbot://app/v1/prompt';

  /* What was done since the page was opened; a check that goes straight to a state starts without it. */
  M.s = function () {
    var h = SIM.session;
    if (!h.agent) h.agent = { seat: null, to: '', nets: null, limit: null, fee: null, have: null, job: null, top: null, then: null, rebuild: false, made: {}, gone: {}, over: {} };
    return h.agent;
  };
  M.peek = function () { return SIM.session.agent || {}; };
  M.seat = function () { return M.peek().seat || 'buyer'; };
  M.over = function (seat) { return (M.peek().over || {})[seat] || {}; };
  M.held = function (seat) {
    var s = M.peek(), sc = SIM.scene();
    return !!(s.made && s.made[seat]) || (sc.hasKey && sc.order !== 'none' && !(s.gone && s.gone[seat]));
  };
  M.chains = function () { return fake.chains.filter(function (c) { return EW.site.chains[c.chainId]; }); };
  M.chain = function (id) { return fake.chains.filter(function (c) { return c.chainId === id; })[0]; };
  M.nets = function () { return M.peek().nets || [8453]; };
  M.named = function (ids) { return ids.map(function (id) { return M.chain(id).name; }); };
  M.usdc = function (n) { return fake.money(Number(n) || 0).shown; };
  M.good = function (a) { return /^0x[0-9a-fA-F]{40}$/.test(String(a || '').trim()); };
  M.own = function (a) { return [fake.addr.buyer, M.KEY.buyer, M.KEY.shop].indexOf(String(a).trim().toLowerCase()) >= 0; };
  M.netList = function (on, had) {
    return M.chains().map(function (c) { return { chainId: c.chainId, name: c.name, on: on.indexOf(c.chainId) >= 0, fixed: (had || []).indexOf(c.chainId) >= 0, swap: c.usdcSwap }; });
  };
  M.code = function () { return fake.code(M.LINK); };
  M.leave = function (url) { return { run: function () { EW.leave(url); } }; };
  M.toGrok = M.leave(M.GROK);
  M.way = function () { return EW.band() === 'phone' ? 'phone' : 'plug'; };
  M.cut = function () { SIM.router.stack.length = 0; };

  function calls(job, net, o) {
    var p = M.peek(), c = M.chain(net), key = M.KEY[job === 'grant' || job === 'limit' || job === 'zero' ? 'shop' : (p.seat || 'buyer')];
    var zero = { id: 'zero', have: M.usdc(job === 'limit' ? 14 : o.have), addr: M.STD }, give = { id: 'limit', amt: M.usdc(p.limit || 200), addr: M.STD };
    if (job === 'zero') return [{ id: 'off', addr: M.STD }];
    if (job === 'limit') return [zero, give];
    if (job === 'lf') return [{ id: 'lf', amt: M.usdc(2), addr: fake.addr.order }];
    var pay = { id: 'fee', amt: job === 'fee' ? (p.top === 'fee-op' ? '0.0004 ETH' : M.usdc(1)) : (c.usdcSwap ? M.usdc(p.fee || 5) : '0.0017 ETH'), addr: key };
    if (job === 'fee') return [pay];
    return [{ id: 'reg', whom: o.wallet ? fake.short(o.wallet) : null, addr: M.STD }, pay, o.have ? zero : null, give].filter(Boolean);
  }
  /* st.at: how many are done. */
  M.cards = function (job, nets, st, o) {
    var i = 0;
    return nets.map(function (net) {
      return { chainId: net, name: M.chain(net).name, calls: calls(job, net, o || {}).map(function (c) {
        var at = i++, state = at < st.at ? 'done' : 'wait';
        if (state === 'wait' && st.now && st.now !== 'wait' && (st.all || at === st.at)) state = st.now;
        if (state === 'wait' && at === st.at && st.stop && st.stop !== 'unread') state = 'fail';
        return merge({ state: state, amt: null, have: null, whom: null }, c);
      }) };
    });
  };
  M.count = function (cards) { return cards.reduce(function (n, c) { return n + c.calls.length; }, 0); };

  /* The page that a wallet opens is a page of its own: going there, the list of pages to go back to is put aside. */
  M.askApp = function (job) { M.s().job = job; return 'agent-app'; };
  var BACK = { grant: 'agent-grant.phone-waiting', zero: 'agent-stopping.limit-waiting', fee: 'agent-topup.waiting', lf: 'agent-topup.waiting', limit: 'agent-topup.waiting' };

  SIM.screen('agent-link', {
    area: 'agent',
    layout: 'gate',
    back: 'home',
    page: 'agentlink',
    base: function () { return { seat: M.seat(), pick: 'same' }; },
    view: function (ctx) {
      var d = ctx.d, o = M.over(d.seat);
      return { seat: d.seat, pick: d.pick, key: ctx.is('have', 'have-shop', 'have-new') ? { address: M.KEY[d.seat], to: o.to || M.MINE, nets: M.named(o.nets || [8453]), orders: d.seat === 'shop' ? 2 : 1 } : null };
    },
    defaults: { get scene() {
      var o = {}, e = (SIM.entry && SIM.entry.pair && Object.fromEntries(new URLSearchParams(SIM.entry.pair))) || null, to;
      var seat = e ? { buyer: 'buyer', seller: 'shop' }[e.seat] : M.seat();
      if (e && seat) M.s().seat = seat;
      to = M.held(seat) ? (seat === 'shop' ? 'agent-link.have-shop' : 'agent-link.have') : 'agent-link';
      SIM.scenes.forEach(function (x) { o[x.id] = x.hasKey ? to : 'agent-link.no-wallet'; });
      if (e && (!e.pair || !/^[0-9a-f]{16}$/.test(e.id || '') || !seat)) Object.keys(o).forEach(function (k) { o[k] = 'agent-link.bad-seat'; });
      else if (e && !(Number(e.x) * 1000 > Date.now())) Object.keys(o).forEach(function (k) { o[k] = 'agent-link.expired'; });
      if (!EW.site.own.market) Object.keys(o).forEach(function (k) { o[k] = 'agent-link.no-site'; });
      return o;
    } },
    states: {
      'agent-link': {},
      'agent-link.expired': {},
      'agent-link.used': {},
      'agent-link.bad-seat': {},
      'agent-link.no-wallet': {},
      'agent-link.locked': {},
      'agent-link.have': { data: { seat: 'buyer' } },
      'agent-link.have-shop': { data: { seat: 'shop' } },
      'agent-link.have-new': { as: 'agent-link.have', data: { seat: 'buyer', pick: 'new' } },
      'agent-link.no-site': {}
    },
    steps: {
      'agent-link-go': { at: 'agent-link', replace: true, to: 'agent-make' },
      'agent-have-go': {
        to: function (a, ctx) {
          var s = M.s(), same = a.v === 'same';
          s.seat = ctx.d.seat; s.then = same ? 'again' : null; s.rebuild = !same;
          return same ? 'agent-pass.ask' : 'agent-stop.' + ctx.d.seat;
        }
      },
      'agent-to-grok': M.toGrok,
      'NewIdentity': { to: 'new-words', args: function () { return { flow: 'new', p: 'agent' }; } }
    }
  });

  function makeOf(seat, o) { return function () { return { make: merge({ seat: seat }, o ? o() : {}) }; }; }
  function typed(sample) { var s = M.peek(); return s.to && !M.good(s.to) ? s.to : sample; }
  function kept() { return { to: M.good(M.peek().to) && !M.own(M.peek().to) ? M.peek().to : M.MINE }; }

  SIM.screen('agent-make', {
    area: 'agent',
    layout: 'gate',
    back: 'home',
    page: 'agentmake',
    base: function () {
      var s = M.peek();
      return { make: { seat: s.seat || 'buyer', to: s.to || '', why: null, have: s.have ? M.usdc(s.have) : null, nets: M.netList(M.nets()), limit: s.limit || '200', fee: s.fee || '5', limitBad: false } };
    },
    defaults: { get scene() { var o = {}; if (M.seat() === 'shop') SIM.scenes.forEach(function (x) { o[x.id] = 'agent-make.shop'; }); return o; } },
    states: {
      'agent-make.buyer': { data: makeOf('buyer') },
      'agent-make.buyer-filled': { data: makeOf('buyer', kept) },
      'agent-make.buyer-bad': { data: makeOf('buyer', function () { return { to: typed('0x7777abcd'), why: 'bad' }; }) },
      'agent-make.buyer-own': { data: makeOf('buyer', function () { return { to: fake.addr.buyer, why: 'own' }; }) },
      'agent-make.buyer-nets': { as: 'agent-make.buyer-filled', data: makeOf('buyer', function () { return { to: M.MINE, nets: M.netList([8453, 10]) }; }) },
      'agent-make.shop': { data: makeOf('shop') },
      'agent-make.shop-filled': { data: makeOf('shop', kept) },
      'agent-make.shop-have': { data: makeOf('shop', function () { return merge(kept(), { have: M.usdc(M.HAVE) }); }) },
      'agent-make.shop-bad': { data: makeOf('shop', function () { return { to: typed('0x7777abcd'), why: 'bad' }; }) },
      'agent-make.shop-own': { data: makeOf('shop', function () { return { to: fake.addr.buyer, why: 'own' }; }) },
      'agent-make.shop-limit': { data: makeOf('shop', function () { return merge(kept(), { limit: '0', limitBad: true }); }) },
      'agent-make.shop-nets': { as: 'agent-make.shop-filled', data: makeOf('shop', function () { return { to: M.MINE, nets: M.netList([8453, 10]) }; }) }
    },
    steps: {
      'agent-addr': {
        to: function (a, ctx) {
          var s = M.s(), seat = ctx.d.make.seat;
          s.seat = seat; s.to = String(a.a).trim();
          if (!s.to) return 'agent-make.' + seat;
          if (!M.good(s.to)) return 'agent-make.' + seat + '-bad';
          if (M.own(s.to)) return 'agent-make.' + seat + '-own';
          s.have = seat === 'shop' ? M.HAVE : null;
          return seat === 'shop' ? 'agent-make.shop-have' : 'agent-make.buyer-filled';
        }
      },
      'agent-next': {
        to: function (a, ctx) {
          var m = ctx.d.make, s = M.s();
          s.seat = m.seat; s.to = m.to; s.nets = a.nets;
          if (m.seat === 'shop') { s.limit = a.limit; s.fee = a.fee; }
          return m.seat === 'shop' && !(Number(a.limit) > 0) ? 'agent-make.shop-limit' : 'agent-pass.ask';
        }
      }
    }
  });

  SIM.screen('agent-pass', {
    area: 'agent',
    layout: 'sheet',
    over: 'agent-make.buyer-filled',
    back: 'agent-make',
    base: function () { return { pin: '', again: M.peek().then === 'again' }; },
    states: {
      'agent-pass.ask': {},
      'agent-pass.wrong': { vault: { triesLeft: 4 } },
      'agent-pass.busy': {}
    },
    steps: {
      'agent-build': {
        at: ['agent-pass.ask', 'agent-pass.wrong'], via: 'agent-pass.busy', wait: 900,
        to: function (a) {
          if (!a.pin) return 'agent-pass.wrong';
          M.cut();
          if (M.peek().then === 'again') { M.s().then = null; return 'agent-done.again'; }
          return M.seat() === 'shop' ? 'agent-grant' : 'agent-register';
        }
      }
    }
  });

  function grant(o) { return { grant: o }; }
  var PLUG = ['agent-grant.account', 'agent-grant.once', 'agent-grant.each', 'agent-grant.have', 'agent-grant.nets', 'agent-grant.refused', 'agent-grant.half', 'agent-grant.no-eth'];

  SIM.screen('agent-grant', {
    area: 'agent',
    layout: 'gate',
    base: function () { var s = M.peek(); return { grant: { nets: s.add ? [s.add] : M.nets(), have: s.have || null, way: 'plug', at: 0, now: null, all: false, mode: 'once', stop: null, account: false } }; },
    view: function (ctx) {
      var g = ctx.d.grant, cards = M.cards('grant', g.nets, g, { have: g.have, wallet: g.way === 'plug' ? M.peek().to || M.MINE : null }), n = M.count(cards);
      return { grant: { cards: cards, count: n, left: Math.max(0, n - g.at), mode: g.mode, all: g.all, now: g.now, stop: g.stop, account: g.account, way: g.way, link: M.LINK, code: M.code() } };
    },
    defaults: { get scene() { var o = {}, to = M.way() === 'plug' ? 'agent-grant.once' : 'agent-grant.phone'; SIM.scenes.forEach(function (x) { o[x.id] = to; }); return o; } },
    states: {
      'agent-grant.once': {},
      'agent-grant.each': { data: grant({ mode: 'each' }) },
      'agent-grant.have': { data: grant({ have: M.HAVE }) },
      'agent-grant.nets': { data: grant({ nets: [8453, 10] }) },
      'agent-grant.asking': { data: grant({ now: 'ask', all: true }) },
      'agent-grant.sending': { data: grant({ now: 'chain', all: true }), auto: { step: 'agent-seen', after: 1600 } },
      'agent-grant.each-1': { data: grant({ mode: 'each', at: 0, now: 'ask' }), auto: { step: 'agent-seen', after: 1500 } },
      'agent-grant.each-2': { data: grant({ mode: 'each', at: 1, now: 'chain' }), auto: { step: 'agent-seen', after: 1500 } },
      'agent-grant.each-3': { data: grant({ mode: 'each', at: 2, now: 'ask' }), auto: { step: 'agent-seen', after: 1500 } },
      'agent-grant.refused': { data: grant({ stop: 'refused' }) },
      'agent-grant.account': { as: 'agent-grant.refused', data: grant({ stop: 'refused', account: true }) },
      'agent-grant.half': { data: grant({ mode: 'each', at: 2, stop: 'half' }) },
      'agent-grant.wrong-chain': { data: grant({ stop: 'chain' }) },
      'agent-grant.no-eth': { data: grant({ stop: 'eth' }) },
      'agent-grant.phone': { data: grant({ way: 'phone' }) },
      'agent-grant.phone-waiting': { data: grant({ way: 'phone', now: 'wait' }), auto: { step: 'agent-seen', after: 1500 } },
      'agent-grant.phone-part': { data: grant({ way: 'phone', at: 2, now: 'wait' }), auto: { step: 'agent-seen', after: 1400 } },
      'agent-grant.phone-unread': { data: grant({ way: 'phone', at: 1, stop: 'unread' }) },
      'agent-grant.scan': { data: grant({ way: 'scan' }) },
      'agent-grant.done': { data: grant({ at: 99 }) }
    },
    steps: {
      'agent-send': [
        { at: 'agent-grant.half', to: 'agent-grant.each-3' },
        { at: 'agent-grant.each', to: 'agent-grant.each-1' },
        { at: PLUG, via: 'agent-grant.asking', wait: 1500, to: 'agent-grant.sending' }
      ],
      'agent-switch': { at: 'agent-grant.wrong-chain', wait: 900, to: 'agent-grant.once' },
      'agent-seen': [
        { at: 'agent-grant.each-1', to: 'agent-grant.each-2' },
        { at: 'agent-grant.each-2', to: 'agent-grant.each-3' },
        { at: 'agent-grant.phone-waiting', to: 'agent-grant.phone-part' },
        { at: 'agent-grant.phone-unread', wait: 1000, chain: true, to: 'agent-grant.phone-part' },
        { at: ['agent-grant.sending', 'agent-grant.each-3', 'agent-grant.phone-part', 'agent-grant.scan'], wait: 400, chain: true, to: 'agent-grant.done' }
      ],
      'agent-open-app': { run: function () { return M.askApp('grant'); } },
      'agent-granted': { at: 'agent-grant.done', run: M.cut, to: 'agent-register' },
      'agent-leave': { to: 'agent-keys.unfinished', replace: true }
    }
  });

  SIM.screen('agent-app', {
    area: 'agent',
    layout: 'sheet',
    over: 'agent-grant.phone',
    back: 'agent-grant',
    base: { link: M.LINK },
    states: { 'agent-app': {} },
    steps: {
      /* The wallet's own page opens elsewhere; this one waits for what the chain shows. */
      'agent-app-go': { run: function (a) { EW.leave(M.LINK + '&app=' + a.app); return BACK[M.peek().job || 'grant']; }, replace: true }
    }
  });

  function wp(o) { return { wp: o }; }

  SIM.screen('agent-wallet', {
    area: 'agent',
    layout: 'gate',
    base: function () { var s = M.peek(), job = s.job || 'grant'; return { wp: { job: job, nets: [8453], have: null, on: true, at: 0, now: null, all: false, mode: 'once', stop: null, first: false, strange: null, refundOther: false } }; },
    view: function (ctx) {
      var w = ctx.d.wp, cards = M.cards(w.job, w.nets, w, { have: w.have, wallet: w.on ? M.MINE : null }), n = M.count(cards);
      return { wp: { cards: cards, count: n, left: Math.max(0, n - w.at), mode: w.mode, all: w.all, now: w.now, stop: w.stop, have: w.have && w.job === 'grant' ? M.usdc(w.have) : null, wallet: w.on ? M.MINE : null, link: M.LINK, first: w.first, strange: w.strange,
        key: M.KEY[w.job === 'grant' || w.job === 'zero' ? 'shop' : 'buyer'], refund: w.job === 'lf' ? (w.refundOther ? M.NEW_TO : M.MINE) : null, refundOther: w.refundOther } };
    },
    states: {
      'agent-wallet.connect': { data: wp({ on: false }) },
      'agent-wallet.ready': {},
      'agent-wallet.ready-each': { data: wp({ mode: 'each' }) },
      'agent-wallet.have': { data: wp({ have: M.HAVE }) },
      'agent-wallet.asking': { data: wp({ now: 'ask', all: true }) },
      'agent-wallet.sending': { data: wp({ now: 'chain', all: true }), auto: { step: 'agent-seen', after: 1500 } },
      'agent-wallet.each-2': { data: wp({ mode: 'each', at: 1, now: 'ask' }), auto: { step: 'agent-seen', after: 1500 } },
      'agent-wallet.refused': { data: wp({ stop: 'refused' }) },
      'agent-wallet.half': { data: wp({ mode: 'each', at: 2, stop: 'half' }) },
      'agent-wallet.wrong-chain': { data: wp({ stop: 'chain' }) },
      'agent-wallet.no-eth': { data: wp({ stop: 'eth' }) },
      'agent-wallet.nets': { data: wp({ nets: [8453, 10] }) },
      'agent-wallet.zero': { as: 'agent-wallet.ready', data: wp({ job: 'zero' }) },
      'agent-wallet.fee': { as: 'agent-wallet.ready', data: wp({ job: 'fee' }) },
      'agent-wallet.lf': { as: 'agent-wallet.ready', data: wp({ job: 'lf' }) },
      'agent-wallet.lf-other': { as: 'agent-wallet.ready', data: wp({ job: 'lf', refundOther: true }) },
      'agent-wallet.first': { as: 'agent-wallet.ready', data: wp({ first: true }) },
      'agent-wallet.stranger': { data: wp({ strange: 'wallet' }) },
      'agent-wallet.strange-order': { as: 'agent-wallet.stranger', data: wp({ job: 'lf', strange: 'order', on: false }) },
      'agent-wallet.strange-unread': { as: 'agent-wallet.stranger', data: wp({ strange: 'unread' }) },
      'agent-wallet.bad': { data: wp({ nets: [], on: false }) },
      'agent-wallet.no-wallet': { data: wp({ on: false }) },
      'agent-wallet.done': { data: wp({ at: 99 }) }
    },
    steps: {
      'agent-wp-connect': { at: 'agent-wallet.connect', wait: 900, to: 'agent-wallet.ready' },
      'agent-wp-go': [
        { at: 'agent-wallet.half', wait: 1300, to: 'agent-wallet.done' },
        { at: 'agent-wallet.ready-each', via: 'agent-wallet.asking', wait: 1300, to: 'agent-wallet.each-2' },
        { via: 'agent-wallet.asking', wait: 1500, to: 'agent-wallet.sending' }
      ],
      'agent-switch': { at: 'agent-wallet.wrong-chain', wait: 900, to: 'agent-wallet.ready' },
      'agent-seen': { at: ['agent-wallet.sending', 'agent-wallet.each-2', 'agent-wallet.no-eth', 'agent-wallet.refused'], to: 'agent-wallet.done' }
    }
  });

  var FAILED = ['fail', 'chain', 'taken', 'order', 'key', 'answer', 'store', 'clock'].map(function (x) { return 'agent-register.' + x; });

  SIM.screen('agent-register', {
    area: 'agent',
    layout: 'gate',
    base: function () { return { seat: M.seat(), why: null }; },
    states: {
      'agent-register': { auto: { step: 'agent-reg', after: 1300 } },
      'agent-register.fail': { data: { why: 'down' } },
      'agent-register.chain': { as: 'agent-register.fail', data: { why: 'chain' } },
      'agent-register.taken': { as: 'agent-register.fail', data: { why: 'taken' } },
      'agent-register.order': { as: 'agent-register.fail', data: { why: 'order' } },
      'agent-register.key': { as: 'agent-register.fail', data: { why: 'key' } },
      'agent-register.answer': { as: 'agent-register.fail', data: { why: 'answer' } },
      'agent-register.store': { as: 'agent-register.fail', data: { why: 'store' } },
      'agent-register.clock': { data: { why: 'clock' } }
    },
    steps: {
      'agent-reg': {
        at: 'agent-register', replace: true,
        to: function () {
          var s = M.s();
          if (SIM.env.net === 'down') return 'agent-register.fail';
          if (s.add) { s.add = null; return 'agent-net.done'; }
          s.made[M.seat()] = true; s.gone[M.seat()] = false; s.over[M.seat()] = { to: s.to || M.MINE, nets: M.nets() };
          return M.seat() === 'shop' ? 'agent-done.shop' : 'agent-done.buyer';
        }
      },
      'agent-reg-again': { at: FAILED, to: '=agent-register' },
      'agent-leave': { at: FAILED, to: 'agent-keys.unfinished' }
    }
  });

  SIM.screen('agent-done', {
    area: 'agent',
    layout: 'gate',
    base: function () { return { seat: M.seat(), line: M.LINE }; },
    view: function (ctx) { return merge(ctx.d, { address: M.KEY[ctx.d.seat] }); },
    states: {
      'agent-done.buyer': { data: { seat: 'buyer' } },
      'agent-done.shop': { data: { seat: 'shop' } },
      'agent-done.shop-bound': { data: { seat: 'shop' } },
      'agent-done.again': {},
      'agent-done.sent': {}
    },
    steps: {
      'agent-bind': { at: 'agent-done.shop', run: function () { EW.leave('https://market.example/agent-key.html'); }, to: 'agent-done.shop-bound' },
      'agent-to-grok': { run: M.toGrok.run, to: 'agent-done.sent' },
      'agent-finish': { run: M.cut, to: 'agent-keys' }
    }
  });
})(window.EW, window.EW_SIM);
