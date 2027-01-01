(function (EW, SIM) {
  'use strict';
  var fake = EW.fake, merge = EW.util.merge, M = SIM.agent;
  var MARKET = 'https://market.example/agent-key.html';
  var relock = { run: function () { EW.leave(MARKET); } };

  function card(seat, o) { return merge({ seat: seat, to: M.MINE, nets: [8453], orders: seat === 'shop' ? 2 : 1, fee: seat === 'shop' ? 4.1 : 0.84, limit: seat === 'shop' ? 194 : null, low: false, refill: false }, o || {}); }
  function mine(x) { return card(x, M.over(x)); }
  function keys(list, bar) { return function () { return { keys: list(), bar: bar || null }; }; }
  function seatIs(seat) { M.s().seat = seat; }

  SIM.screen('agent-keys', {
    area: 'agent',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    base: function () { return { keys: [mine('buyer'), mine('shop')], bar: null }; },
    view: function (ctx) {
      var bar = ctx.d.bar, unread = bar === 'unread';
      return {
        bar: bar, left: bar === 'unfinished' ? 3 : null, still: bar === 'stopping' ? M.named([8453]) : null,
        keys: ctx.d.keys.map(function (k) {
          return {
            seat: k.seat, address: M.KEY[k.seat], to: k.refill ? '' : k.to, nets: M.named(k.nets), full: k.nets.length >= M.chains().length,
            orders: unread ? null : k.orders, fee: unread ? null : typeof k.fee === 'string' ? k.fee : M.usdc(k.fee), limit: unread || k.limit === null ? null : M.usdc(k.limit), low: k.low
          };
        })
      };
    },
    defaults: {
      get scene() {
        var b = M.held('buyer'), s = M.held('shop'), to = 'agent-keys.' + (b && s ? 'both' : b ? 'buyer' : s ? 'shop' : 'none'), o = {};
        SIM.scenes.forEach(function (x) { o[x.id] = to; });
        return o;
      },
      net: { down: 'agent-keys.unread' }
    },
    states: {
      'agent-keys.both': {},
      'agent-keys.buyer': { data: keys(function () { return [mine('buyer')]; }) },
      'agent-keys.shop': { data: keys(function () { return [mine('shop')]; }) },
      'agent-keys.none': { data: { keys: [] } },
      'agent-keys.loading': { auto: { step: 'refresh', after: 900 } },
      'agent-keys.unread': { data: { bar: 'unread' } },
      'agent-keys.nets': { as: 'agent-keys.both', data: keys(function () { return [card('buyer', { nets: [8453, 10] }), card('shop', { nets: [8453, 10, 1] })]; }) },
      'agent-keys.two-coins': { as: 'agent-keys.both', data: keys(function () { return [card('buyer', { fee: '4.10 USDC \u00b7 0.0012 ETH' }), card('shop', { fee: '479.249489 USDC \u00b7 0.999999\u2026 ETH' })]; }) },
      'agent-keys.limit-low': { data: keys(function () { return [card('buyer'), card('shop', { limit: 14, low: true })]; }) },
      'agent-keys.refill': { data: keys(function () { return [card('buyer', { refill: true }), card('shop', { refill: true })]; }, 'refill') },
      'agent-keys.relock': { data: keys(function () { return [card('buyer'), card('shop', { to: M.NEW_TO })]; }, 'relock') },
      'agent-keys.unfinished': { data: keys(function () { return [card('buyer')]; }, 'unfinished') },
      'agent-keys.stopping': { data: { bar: 'stopping' } }
    },
    steps: {
      'refresh': [
        { at: 'agent-keys.loading', to: 'agent-keys.both' },
        { at: 'agent-keys.unread', via: 'agent-keys.loading', wait: 900, chain: true, to: 'agent-keys.both' }
      ],
      'agent-relock': relock,
      'agent-grant-go': { run: function () { seatIs('shop'); }, to: 'agent-grant' },
      'agent-stop-on': { run: function () { seatIs('shop'); }, to: 'agent-stopping.declare' },
      'agent-open': {
        to: function (a, ctx) {
          var s = M.s(), shop = a.seat === 'shop', d = ctx.d.keys.filter(function (k) { return k.seat === a.seat; })[0];
          s.seat = a.seat; s.add = s.then = s.top = null; s.job = null;
          if (a.what === 'change') return 'agent-change.' + (d.refill ? (shop ? 'refill-shop' : 'refill') : a.seat);
          if (a.what === 'limit') return 'agent-topup.limit-key';
          if (a.what === 'fee') return 'agent-topup.fee-key';
          return { net: 'agent-net.', line: 'agent-line.', stop: 'agent-stop.' }[a.what] + a.seat;
        }
      }
    }
  });

  SIM.screen('agent-line', {
    area: 'agent',
    layout: 'sheet',
    tab: 'settings',
    over: 'agent-keys.both',
    back: 'agent-keys',
    base: function () { return { seat: M.seat(), line: M.LINE }; },
    view: function (ctx) { return merge(ctx.d, { address: M.KEY[ctx.d.seat] }); },
    states: {
      'agent-line.buyer': { data: { seat: 'buyer' } },
      'agent-line.shop': { data: { seat: 'shop' } }
    },
    steps: { 'agent-to-grok': M.toGrok }
  });

  function wrote(k, v) { var s = M.s(), x = s.over[M.seat()] = s.over[M.seat()] || {}; x[k] = v; }
  function typedTo(sample) { var s = M.peek(); return s.next !== undefined && s.next !== null ? s.next : sample; }
  function change(o) { return function () { return { change: o() }; }; }

  SIM.screen('agent-change', {
    area: 'agent',
    layout: 'sheet',
    tab: 'settings',
    over: 'agent-keys.both',
    back: 'agent-keys',
    page: 'agentchange',
    base: function () { return { change: { seat: M.seat(), now: M.over(M.seat()).to || M.MINE, to: '', line: null, why: null }, to: '' }; },
    view: function (ctx) { return { change: ctx.d.change, to: ctx.d.change.to, pin: '' }; },
    states: {
      'agent-change.buyer': { data: change(function () { return { seat: 'buyer' }; }) },
      'agent-change.shop': { data: change(function () { return { seat: 'shop' }; }) },
      'agent-change.refill': { over: 'agent-keys.refill', data: change(function () { return { seat: 'buyer', now: null }; }) },
      'agent-change.refill-shop': { over: 'agent-keys.refill', data: change(function () { return { seat: 'shop', now: null }; }) },
      'agent-change.bad': { data: change(function () { return { to: typedTo('0x7878abcd') }; }) },
      'agent-change.own': { data: change(function () { return { to: typedTo(fake.addr.buyer) }; }) },
      'agent-change.wrong': { vault: { triesLeft: 4 }, data: change(function () { return { to: typedTo(M.NEW_TO) }; }) },
      'agent-change.busy': { data: change(function () { return { to: typedTo(M.NEW_TO) }; }) },
      'agent-change.fail': { data: change(function () { return { to: typedTo(M.NEW_TO), why: 'down' }; }) },
      'agent-change.clock': { as: 'agent-change.fail', data: change(function () { return { to: typedTo(M.NEW_TO), why: 'clock' }; }) },
      'agent-change.done': { data: change(function () { return { seat: 'buyer', to: M.over('buyer').to || M.NEW_TO, line: M.LINE }; }) },
      'agent-change.done-shop': { over: 'agent-keys.relock', data: change(function () { return { seat: 'shop', to: M.over('shop').to || M.NEW_TO, line: M.LINE }; }) }
    },
    steps: {
      'agent-save-to': {
        at: ['agent-change.buyer', 'agent-change.shop', 'agent-change.refill', 'agent-change.refill-shop', 'agent-change.bad', 'agent-change.own', 'agent-change.wrong', 'agent-change.fail', 'agent-change.clock'],
        first: function (a, ctx) { var s = M.s(); s.seat = ctx.d.change.seat; s.next = a.to; },
        via: 'agent-change.busy', wait: 1100,
        to: function (a) {
          if (!M.good(a.to)) return 'agent-change.bad';
          if (M.own(a.to)) return 'agent-change.own';
          if (!a.pin) return 'agent-change.wrong';
          if (SIM.env.net === 'down') return 'agent-change.fail';
          wrote('to', a.to); wrote('refill', false);
          M.s().next = null;
          return M.seat() === 'shop' ? 'agent-change.done-shop' : 'agent-change.done';
        }
      },
      'agent-relock': relock,
      'agent-to-grok': M.toGrok
    }
  });

  function net(on, more) { return function () { return { net: merge({ nets: M.netList(on(), M.over(M.seat()).nets || [8453]) }, more || {}) }; }; }
  function picked(sample) { return function () { return M.peek().pick || sample; }; }

  SIM.screen('agent-net', {
    area: 'agent',
    layout: 'sheet',
    tab: 'settings',
    over: 'agent-keys.both',
    back: 'agent-keys',
    page: 'agentnet',
    base: function () { var had = M.over(M.seat()).nets || [8453]; return { net: { seat: M.seat(), nets: M.netList(had, had), added: [], line: null, why: null } }; },
    states: {
      'agent-net.buyer': { data: { net: { seat: 'buyer' } } },
      'agent-net.shop': { data: { net: { seat: 'shop' } } },
      'agent-net.op': { as: 'agent-net.buyer', data: net(function () { return [8453, 10]; }, { seat: 'buyer' }) },
      'agent-net.none': {},
      'agent-net.wrong': { vault: { triesLeft: 4 }, data: net(picked([8453, 1])) },
      'agent-net.busy': { data: net(picked([8453, 1])) },
      'agent-net.fail': { data: net(picked([8453, 1]), { why: 'chain' }) },
      'agent-net.done': { over: 'agent-keys.nets', data: net(picked([8453, 10]), { added: ['OP Mainnet'], line: M.LINE }) }
    },
    steps: {
      'agent-net-save': {
        at: ['agent-net.buyer', 'agent-net.shop', 'agent-net.op', 'agent-net.none', 'agent-net.wrong', 'agent-net.fail'],
        first: function (a, ctx) { var s = M.s(); s.seat = ctx.d.net.seat; s.pick = a.nets; },
        via: 'agent-net.busy', wait: 1200,
        to: function (a) {
          var s = M.s(), had = M.over(M.seat()).nets || [8453], add = a.nets.filter(function (id) { return had.indexOf(id) < 0; });
          if (!add.length) return 'agent-net.none';
          if (!a.pin) return 'agent-net.wrong';
          if (SIM.env.net === 'down') return 'agent-net.fail';
          if (M.seat() !== 'shop') return 'agent-net.done';
          s.add = add[0]; s.have = null;
          return 'agent-grant';
        }
      },
      'agent-to-grok': M.toGrok
    }
  });

  var LEFT = { shop: 4.1, buyer: 0.84 };
  function backFee(seat) { return M.usdc(LEFT[seat] - 0.02); }
  function stopSeat() { return { stop: { seat: M.peek().seat || 'shop' } }; }

  SIM.screen('agent-stop', {
    area: 'agent',
    layout: 'sheet',
    tab: 'settings',
    over: 'agent-keys.both',
    back: 'agent-keys',
    page: 'agentstop',
    base: function () { return { stop: { seat: M.seat(), idle: false, to: M.MINE }, pin: '' }; },
    states: {
      'agent-stop.shop': { data: { stop: { seat: 'shop' } } },
      'agent-stop.buyer': { data: { stop: { seat: 'buyer' } } },
      'agent-stop.buyer-idle': { data: { stop: { seat: 'buyer', idle: true } } },
      'agent-stop.wrong': { vault: { triesLeft: 4 }, data: stopSeat },
      'agent-stop.busy': { data: stopSeat }
    },
    steps: {
      'agent-stop-go': {
        at: ['agent-stop.shop', 'agent-stop.buyer', 'agent-stop.buyer-idle', 'agent-stop.wrong'],
        first: function (a, ctx) { var s = M.s(); s.seat = ctx.d.stop.seat; s.idle = ctx.d.stop.idle; },
        via: 'agent-stop.busy', wait: 800, replace: true,
        to: function (a) {
          if (!a.pin) return 'agent-stop.wrong';
          return M.peek().idle ? 'agent-stopping.return' : M.seat() === 'shop' ? 'agent-stopping.limit' : 'agent-stopping.declare';
        }
      }
    }
  });

  var ORDER = ['limit', 'declare', 'accede', 'consent', 'return', 'end'];
  function past(at, step) { return ORDER.indexOf(at) > ORDER.indexOf(step); }
  function stepsOf(seat, idle, id) { return idle ? ['return'] : [seat === 'shop' ? 'limit' : null, 'declare', 'accede', seat === 'shop' && id === 8453 ? 'consent' : null, 'return'].filter(Boolean); }
  function at(step, now, more) {
    return function () {
      var p = M.peek(), seat = (more && more.seat) || p.seat || 'shop', nets = M.over(seat).nets || [8453];
      return { stop: merge({ seat: seat, idle: !!p.idle, way: step === 'limit' ? M.way() : 'plug', stuck: null, head: null, short: null, nets: nets.map(function (id) {
        var on = step !== 'consent' || id === 8453;
        return { id: id, at: on ? step : 'return', now: on ? now : null };
      }) }, more || {}) };
    };
  }
  function two(now, more) { return function () { return merge(at('return', null, { seat: 'shop' })(), { stop: merge({ nets: [{ id: 8453, at: 'return', now: null }, { id: 10, at: 'declare', now: now }] }, more || {}) }); }; }
  function endOf() {
    var s = M.s(), seat = s.seat || 'shop', nets = M.over(seat).nets || [8453];
    s.gone[seat] = true; s.made[seat] = false;
    M.cut();
    return 'agent-stopped.' + (s.taken ? 'taken' : s.idle ? 'idle' : seat === 'shop' ? (nets.length > 1 ? 'nets' : 'shop') : 'buyer');
  }
  var next = { step: 'agent-stop-next', after: 1300 }, NO_LIMIT = ['agent-stopping.stuck-wallet', 'agent-stopping.stuck-chain', 'agent-stopping.stuck-account'];

  SIM.screen('agent-stopping', {
    area: 'agent',
    layout: 'gate',
    back: 'agent-keys',
    view: function (ctx) {
      var st = ctx.d.stop, shop = st.seat === 'shop';
      return { stop: {
        seat: st.seat, idle: st.idle, to: M.MINE, way: st.way, stuck: st.stuck === 'taken' ? null : st.stuck, head: st.head, short: st.short, stop: st.stop || null,
        link: M.LINK, code: M.code(),
        nets: st.nets.map(function (n) {
          return { name: M.chain(n.id).name, off: past(n.at, 'accede'), steps: stepsOf(st.seat, st.idle, n.id).map(function (x) {
            var here = x === n.at;
            return { id: x, n: x === 'consent' ? 1 : null, state: past(n.at, x) ? 'done' : !here ? 'wait' : n.now || 'now' };
          }) };
        }),
        taken: st.stuck === 'taken' ? { key: fake.addr.other, fee: M.usdc(LEFT[st.seat]), orders: fake.orders().slice(0, shop ? 2 : 1).map(function (o) { return { title: o.name, amount: o.amount }; }) } : null
      } };
    },
    states: {
      'agent-stopping.limit': { data: at('limit', null) },
      'agent-stopping.limit-scan': { as: 'agent-stopping.limit', data: at('limit', null, { way: 'scan' }) },
      'agent-stopping.limit-asking': { data: at('limit', 'ask'), auto: next },
      'agent-stopping.limit-waiting': { data: at('limit', 'chain', { way: 'phone' }), auto: next },
      'agent-stopping.declare': { data: at('declare', 'run'), auto: next, flying: ['agent-stop'] },
      'agent-stopping.accede': { data: at('accede', 'run'), auto: next, flying: ['agent-stop'] },
      'agent-stopping.consent': { data: at('consent', 'run'), auto: next, flying: ['agent-stop'] },
      'agent-stopping.return': { data: at('return', 'run'), auto: next, flying: ['agent-stop'] },
      'agent-stopping.buyer': { as: 'agent-stopping.declare', data: at('declare', 'run', { seat: 'buyer' }) },
      'agent-stopping.stuck-wallet': { data: at('limit', 'fail', { stuck: 'wallet', stop: 'refused' }) },
      'agent-stopping.stuck-chain': { as: 'agent-stopping.stuck-wallet', data: at('limit', 'fail', { stuck: 'wallet', stop: 'chain' }) },
      'agent-stopping.stuck-account': { as: 'agent-stopping.stuck-wallet', data: at('limit', 'fail', { stuck: 'wallet', stop: 'account' }) },
      'agent-stopping.stuck-fee': { data: at('declare', 'fail', { stuck: 'fee', short: '1.00 USDC' }) },
      'agent-stopping.stuck-half': { data: at('accede', 'fail', { stuck: 'half' }) },
      'agent-stopping.stuck-site': { data: at('none', null, { stuck: 'site', seat: 'buyer' }) },
      'agent-stopping.stuck-node': { data: at('declare', 'fail', { stuck: 'node' }) },
      'agent-stopping.stuck-orders': { as: 'agent-stopping.stuck-node', data: at('none', null, { stuck: 'node', seat: 'buyer' }) },
      'agent-stopping.stuck-consent': { data: at('consent', 'fail', { stuck: 'consent', head: '1' }) },
      'agent-stopping.stuck-return': { data: at('return', 'fail', { stuck: 'back' }) },
      'agent-stopping.nets': { data: two('fail', { stuck: 'net', head: 'OP Mainnet', short: '0.0004 ETH' }) },
      'agent-stopping.nets-on': { as: 'agent-stopping.declare', data: two('run'), auto: next },
      'agent-stopping.taken': { data: at('declare', 'fail', { stuck: 'taken' }) },
      'agent-stopping.taken-buyer': { as: 'agent-stopping.taken', data: at('declare', 'fail', { stuck: 'taken', seat: 'buyer' }) }
    },
    steps: {
      'agent-send': { at: ['agent-stopping.limit'].concat(NO_LIMIT), to: 'agent-stopping.limit-asking' },
      'agent-open-app': { at: ['agent-stopping.limit', 'agent-stopping.limit-waiting'].concat(NO_LIMIT), run: function () { var s = M.s(); s.seat = s.seat || 'shop'; return M.askApp('zero'); } },
      'agent-seen': { at: ['agent-stopping.limit', 'agent-stopping.limit-scan'].concat(NO_LIMIT), wait: 400, chain: true, to: 'agent-stopping.declare' },
      'agent-stop-next': [
        { at: ['agent-stopping.limit-asking', 'agent-stopping.limit-waiting'], to: function () { return M.peek().taken ? 'agent-stopping.return' : 'agent-stopping.declare'; } },
        { at: ['agent-stopping.declare', 'agent-stopping.buyer'], to: 'agent-stopping.accede' },
        { at: ['agent-stopping.accede', 'agent-stopping.nets-on'], to: function (a, ctx) { return ctx.d.stop.seat === 'shop' ? 'agent-stopping.consent' : 'agent-stopping.return'; } },
        { at: 'agent-stopping.consent', to: 'agent-stopping.return' },
        { at: 'agent-stopping.return', to: endOf }
      ],
      'agent-stop-on': [
        { at: ['agent-stopping.stuck-fee', 'agent-stopping.stuck-node', 'agent-stopping.stuck-orders'], to: 'agent-stopping.declare' },
        { at: 'agent-stopping.stuck-site', wait: 400, to: 'agent-stopping.stuck-site' },
        { at: 'agent-stopping.stuck-half', to: 'agent-stopping.accede' },
        { at: 'agent-stopping.stuck-consent', to: 'agent-stopping.consent' },
        { at: 'agent-stopping.stuck-return', to: 'agent-stopping.return' },
        { at: ['agent-stopping.taken', 'agent-stopping.taken-buyer'], run: function (a, ctx) { var s = M.s(); s.taken = true; s.seat = ctx.d.stop.seat; }, to: 'agent-stopping.return' }
      ],
      'agent-stop-unasked': { at: 'agent-stopping.stuck-site', run: function () { M.s().seat = 'buyer'; }, to: 'agent-stopping.declare' },
      'agent-stop-fee': {
        at: ['agent-stopping.stuck-fee', 'agent-stopping.nets'],
        to: function (a, ctx) {
          var s = M.s(), both = ctx.is('nets');
          s.seat = 'shop'; s.then = 'stop'; s.top = both ? 'fee-op' : 'fee'; s.resume = both ? 'agent-stopping.nets-on' : 'agent-stopping.declare';
          if (both) wrote('nets', [8453, 10]);
          return 'agent-topup.fee-stop';
        }
      },
      'agent-relock': relock
    }
  });

  function ended(o) { return { end: o }; }

  SIM.screen('agent-stopped', {
    area: 'agent',
    layout: 'gate',
    back: 'agent-keys',
    base: { end: { seat: 'shop', nets: [8453], open: 2, paid: 1, swap: true } },
    view: function (ctx) {
      var e = ctx.d.end, seat = ctx.is('taken') ? M.peek().seat || 'shop' : e.seat;
      return { end: {
        seat: seat, nets: M.named(e.nets), open: e.open, paid: e.paid, to: M.MINE, next: e.swap ? M.NEXT[seat] : null, rebuild: !!M.peek().rebuild,
        fees: (e.swap ? [backFee(seat)] : [M.usdc(LEFT[seat])]).concat(e.nets.length > 1 ? '0.0002 ETH' : [])
      } };
    },
    states: {
      'agent-stopped.shop': {},
      'agent-stopped.buyer': { data: ended({ seat: 'buyer', paid: 0 }) },
      'agent-stopped.idle': { data: ended({ seat: 'buyer', open: 0, paid: 0, swap: false }) },
      'agent-stopped.nets': { data: ended({ nets: [8453, 10] }) },
      'agent-stopped.taken': { data: ended({ open: 0, paid: 0, swap: false }) }
    },
    steps: {
      'agent-disconnect': { run: function () { EW.leave(EW.site.home); } },
      'agent-rebuild': { run: function () { var s = M.s(); s.taken = s.idle = s.rebuild = false; s.to = ''; M.cut(); }, to: 'agent-make' },
      'agent-finish': { run: function () { var s = M.s(); s.taken = s.idle = false; M.cut(); }, to: 'agent-keys' }
    }
  });

  function topOf(what, then, way) {
    var seat = what === 'limit' ? 'shop' : then === 'stop' ? (M.peek().seat || 'shop') : M.seat(), op = what === 'fee-op', o = fake.order(0);
    return {
      what: op ? 'fee' : what, then: then || 'grok', seat: seat, amt: what === 'lf' ? M.usdc(2) : what === 'limit' ? M.usdc(14) : op ? '0.0004 ETH' : M.usdc(1), net: M.chain(op ? 10 : 8453).name,
      order: !then || then === 'grok' ? { title: o.name, number: o.number, amount: o.amount } : null, to: what === 'lf' ? o.instance : M.KEY[seat],
      due: what === 'lf' ? fake.due(51) : null, swap: !op, limit: String(M.peek().limit || 200), way: way || M.way(), link: M.LINK, code: M.code(), stop: null
    };
  }
  function top(what, then, way) { return function () { return { top: topOf(what, then, way) }; }; }
  function topStop(why) { return function () { var x = topNow(); x.top.stop = why; return x; }; }
  function topNow() { var s = M.peek(); return { top: topOf(s.top || 'lf', s.then) }; }
  function stopTop() { return { top: topOf(M.peek().top === 'fee-op' ? 'fee-op' : 'fee', 'stop') }; }
  function arrived() { var x = topNow(); if (x.top.what === 'limit') x.top.amt = M.usdc(M.peek().limit || 200); return x; }
  var ASK = ['agent-topup.lf', 'agent-topup.fee', 'agent-topup.fee-op', 'agent-topup.limit', 'agent-topup.fee-key', 'agent-topup.limit-key', 'agent-topup.fee-stop', 'agent-topup.refused', 'agent-topup.wrong-chain', 'agent-topup.no-eth', 'agent-topup.account'];
  var KIND = { 'fee-key': ['fee', 'keys'], 'limit-key': ['limit', 'keys'], lf: ['lf', 'grok'], fee: ['fee', 'grok'], 'fee-op': ['fee-op', 'grok'], limit: ['limit', 'grok'], scan: ['lf', 'grok'] };
  function mark(a, ctx) { var s = M.s(), k = KIND[ctx.sub]; if (k) { s.top = k[0]; s.then = k[1]; } if (a.limit) s.limit = a.limit; }

  SIM.screen('agent-topup', {
    area: 'agent',
    layout: 'gate',
    back: 'home',
    base: topNow,
    view: function (ctx) { return { top: ctx.is('loading', 'unknown') ? null : ctx.d.top }; },
    states: {
      'agent-topup.loading': { auto: { step: 'agent-top-read', after: 1100 } },
      'agent-topup.lf': { data: top('lf') },
      'agent-topup.fee': { data: top('fee') },
      'agent-topup.fee-op': { as: 'agent-topup.fee', data: top('fee-op') },
      'agent-topup.limit': { data: top('limit') },
      'agent-topup.fee-key': { as: 'agent-topup.fee', data: top('fee', 'keys') },
      'agent-topup.limit-key': { as: 'agent-topup.limit', data: top('limit', 'keys') },
      'agent-topup.fee-stop': { as: 'agent-topup.fee', data: stopTop },
      'agent-topup.scan': { as: 'agent-topup.lf', data: top('lf', null, 'scan') },
      'agent-topup.asking': {},
      'agent-topup.waiting': { auto: { step: 'agent-top-read', after: 1700 } },
      'agent-topup.refused': { data: topStop('refused') },
      'agent-topup.wrong-chain': { as: 'agent-topup.refused', data: topStop('chain') },
      'agent-topup.no-eth': { as: 'agent-topup.refused', data: topStop('eth') },
      'agent-topup.account': { as: 'agent-topup.refused', data: topStop('account') },
      'agent-topup.arrived': { data: arrived },
      'agent-topup.arrived-stop': { as: 'agent-topup.arrived', data: stopTop },
      'agent-topup.enough': { data: top('lf') },
      'agent-topup.unknown': {},
      'agent-topup.passed': {},
      'agent-topup.unread': {}
    },
    steps: {
      'agent-top-limit': { run: function (a) { M.s().limit = a.limit; } },
      'agent-top-read': [
        { at: 'agent-topup.loading', replace: true, to: function () { return SIM.env.net === 'down' ? 'agent-topup.unread' : 'agent-topup.' + (M.peek().top || 'lf'); } },
        { at: 'agent-topup.unread', via: 'agent-topup.loading', wait: 1100, chain: true, to: 'agent-topup.lf' },
        { at: ['agent-topup.waiting', 'agent-topup.scan', 'agent-topup.lf', 'agent-topup.fee', 'agent-topup.limit'], wait: 400, chain: true, to: function () { return M.peek().then === 'stop' ? 'agent-topup.arrived-stop' : 'agent-topup.arrived'; } }
      ],
      'agent-pay': { at: ASK, first: mark, via: 'agent-topup.asking', wait: 1500, to: 'agent-topup.waiting' },
      'agent-open-app': { at: ASK.concat('agent-topup.waiting'), run: function (a, ctx) { mark(a, ctx); return M.askApp(ctx.d.top.what); } },
      'agent-to-grok': M.toGrok,
      'agent-top-done': { run: function () { var s = M.s(), to = s.then === 'stop' ? (s.resume || 'agent-stopping.declare') : 'agent-keys'; M.cut(); s.then = s.top = null; return to; } }
    }
  });
})(window.EW, window.EW_SIM);
