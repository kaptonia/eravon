(function (EW, SIM) {
  'use strict';
  var ui = EW.ui, t = EW.t, fake = EW.fake, util = EW.util;
  var A = SIM.after = {};
  var boxes = {};
  function stale(box, keep) {
    var cur = SIM.router.cur;
    if (!box) return true;
    if (!cur || box.nav === SIM.router.navCount) return false;
    return cur.by === 'direct' || (cur.by === 'go' && !(keep && keep(cur)));
  }
  A.mem = function (name, seed, keep) {
    if (stale(boxes[name], keep)) boxes[name] = { nav: SIM.router.navCount, v: seed() };
    return boxes[name].v;
  };
  A.peek = function (name) { return boxes[name] ? boxes[name].v : null; };
  A.put = function (name, v) { boxes[name] = { nav: SIM.router.navCount, v: v }; };
  A.ACTS = {
    confirm: {
      title: 'BoActConfirm', send: 'BoConfirmSend', step: 'bo-confirm', doing: 'DoingConfirm', done: 'confirm-send.done',
      said: function () { return [t('WAfterDoneConfirm'), t('WAfterDoneConfirmSub')]; },
      head: function () { var s = A.sample(); return { label: t('BoToSeller'), amount: s.toSeller, lines: [s.o.name] }; },
      after: function () { var s = A.sample(); return [[t('IdSeatAuthor'), s.o.sellerLabel], [t('CandsQPremium'), s.judgeFee.shown]]; }
    },
    cancel: {
      title: 'BoActCancel', step: 'bo-cancel', doing: 'DoingCancel', done: 'cancel.done',
      said: function () { return [t('WAfterDoneCancel'), t('WAfterDoneCancelSub')]; },
      head: function (from) {
        var o = fake.order(0), paid = from !== 'cancel.review';
        return { label: paid ? t('WAfterToYou') : t('OrdersAmount'), amount: o.amount, lines: [A.join(o.name, t(paid ? 'PlPaidAwaitSeller' : 'OrdersWordAwaitPay'))] };
      },
      after: function (from) { return from === 'cancel.review' ? [] : [A.payoutRow()]; }
    },
    expire: {
      title: 'BoActExpire', step: 'bo-expire', doing: 'DoingRefund', done: 'expire.done',
      said: function () { return t('WAfterReturned', fake.order(0).amount.shown); },
      head: function (from) { var o = fake.order(0); return { label: t('WAfterToYou'), amount: o.amount, lines: [o.name, from === 'expire.review-revoked' ? t('BoRevokedTake') : t('BoNotOpenedBy', fake.at(-3))] }; },
      after: function () { return [A.payoutRow()]; }
    },
    dispute: {
      title: 'BoActDispute', step: 'bo-dispute', doing: 'DoingDispute', done: 'refund.done', resume: 'refund.sending-apply',
      said: function () { return [t('WAfterDoneDispute'), t('WAfterDoneDisputeSub')]; },
      head: function () { var o = fake.order(0); return { label: t('WAfterAskBack'), amount: o.amount, lines: [o.name, A.dueLine('BoApplyBy', fake.due(51))] }; },
      after: function () { return [[t('PlCands'), fake.order(0).judgeLabel]]; }
    },
    settle: { title: 'BoActSettle', send: 'BoSettleCall', step: 'bo-settle', doing: 'DoingSettle', done: 'settle.done', said: function () { return t('BoSettleSaid'); } },
    advance: { title: 'BoActAdvance', step: 'bo-advance', doing: 'DoingAdvance', done: 'advance.done', said: function () { return t('BoAdvanceSaid'); } },
    sweep: {
      title: 'BoActSweep', step: 'bo-sweep', doing: 'DoingWithdraw', done: 'sweep.done',
      said: function () { return t('WAfterTook', fake.money(1.25).shown); },
      head: function () { return { label: t('WAfterMayTake'), amount: fake.money(1.25), lines: [t('WAfterLeftOver')] }; },
      after: function () { return [A.payoutRow()]; }
    },
    commit: { title: 'OrdersEvidenceKey', step: 'bo-commit', doing: 'DoingSealEvidence', done: 'evidence.done', resume: 'evidence.sealing', said: function () { return t('OrdersSentCommit'); } },

    open: {
      title: 'BoActOpenCase', step: 'bo-open-case', doing: 'OrdersWordOpening', done: 'tx-run.done', then: 'order.await-accept',
      said: function () { return t('OrdersSentDeploy'); },
      head: function () { var o = fake.order(0); return { label: t('WAfterIntoCase'), amount: o.amount, lines: [o.name] }; },
      after: function () { return []; }
    }
  };
  var FLOW0 = { act: 'cancel', from: 'cancel.review-paid', title: 'BoActCancelRefund' };
  /* The action a screen is about, as the page shows it. */
  var ACT_OF = { 'confirm-hand': 'confirm', 'confirm-send': 'confirm', cancel: 'cancel', expire: 'expire', refund: 'dispute', settle: 'settle', advance: 'advance', sweep: 'sweep', evidence: 'commit' };
  A.now = function (ctx) {
    var f = A.flow(), kind = ACT_OF[ctx.key] || f.act, a = A.ACTS[kind], flow = f.act === kind;
    var from = !ACT_OF[ctx.key] ? String(f.from) : (/\.done/.test(ctx.state) ? A.from(kind) : ctx.state);
    if (kind === 'cancel' && ACT_OF[ctx.key] && !/\.done|review-paid/.test(ctx.state)) from = 'cancel.review';
    var title = (flow && f.title) || a.title, two = util.list(a.said());
    return {
      kind: kind, title: t(title), send: t((flow && f.send) || a.send || title), step: a.step, doing: t(a.doing), paid: f.paid || null,
      head: util.merge({ lines: [], keeps: null, split: null }, a.head(from)), said: two, rows: a.after(from), tx: fake.hash.tx
    };
  };
  SIM.before = function (def, name, ctx) {
    var kind = ACT_OF[def.key];
    if (!kind || (name !== A.ACTS[kind].step && name !== 'tg-gas' && name !== 'fee-read') || /^evidence\.(sealing|uploading|registering|queued|upload-fail)$|^refund\.sending/.test(ctx.state)) return;
    A.begin(kind, ctx.state, ctx.state === 'cancel.review-paid' ? { title: 'BoActCancelRefund' } : null);
  };
  SIM.moved = function (state) {
    var over = A.orderAfter(state), e = orderEntry();
    return over ? { screen: ORDER, state: over, args: (e && e.args) || {} } : null;
  };
  function flowFromOutside() {
    var cur = SIM.router.cur, st = SIM.router.stack;
    var prev = (cur && cur.by === 'go' && st.length > 1) ? String(st[st.length - 2].state) : '';
    if (prev.indexOf('order') === 0) return { act: 'open', from: prev, outside: true };
    if (prev.indexOf('chat') === 0) return { act: 'commit', from: prev, outside: true, done: 'tx-run.done', resume: 'tx-run.sending' };
    return null;
  }
  A.flow = function () { return A.mem('flow', function () { return flowFromOutside() || util.clone(FLOW0); }); };
  A.begin = function (act, from, more) { A.put('flow', util.merge({ act: act, from: from }, more || {})); };
  A.act = function () { return A.ACTS[A.flow().act] || A.ACTS.cancel; };
  A.from = function (act) { var f = A.flow(); return f.act === act ? String(f.from) : ''; };
  function resume() { return A.flow().resume || A.act().resume || 'tx-run.sending'; }
  function paidBy(way) { return function () { A.flow().paid = way; return resume(); }; }
  function landed() { return A.flow().done || A.act().done; }
  var ORDER = 'order';
  function screenOf(state) { return SIM.stateIndex[state]; }
  function orderEntry() {
    var st = SIM.router.stack;
    for (var i = st.length - 1; i >= 0; i--) if (screenOf(st[i].state) === ORDER) return st[i];
    return null;
  }
  A.defaults = function (byOrder, scene) {
    var d = { byOrder: byOrder };
    Object.defineProperty(d, 'scene', {
      enumerable: true,
      get: function () {
        var e = orderEntry(), hit = e ? byOrder[e.state] : null;
        if (!hit) return scene;
        var m = util.merge({}, scene || {});
        m[SIM.scene().id] = hit;
        return m;
      }
    });
    return d;
  };
  A.orderAfter = function (state) {
    var def = SIM.screens[screenOf(state)];
    var st = def && def.states[state];
    if (!st || !st.moved) return null;
    return (typeof st.moved === 'function' ? st.moved() : st.over) || null;
  };
  A.wire = function () {
    Object.keys(SIM.screens).forEach(function (key) {
      var def = SIM.screens[key], inner = def.view;
      if (!ACT_OF[key] && key !== 'fee-gate' && key !== 'tx-run') return;
      def.view = function (ctx) { return Object.assign({}, inner ? inner(ctx) : ctx.d, { act: A.now(ctx) }); };
    });
  };
  A.sample = function () {
    var o = fake.order(0);
    return {
      o: o, toSeller: fake.money(39.6), judgeFee: fake.money(0.4), lf: fake.money(2),
      raw: 'E_V_DOWN\nexecution reverted: sample (preview data)\ntx ' + fake.hash.tx,
      keep: 'E_STORE_WRITE: sample (preview data)'
    };
  };
  A.join = function (a, b) { return t('WAfterJoin', a, b); };
  A.pair = function (a, b) { return t('WAfterPair', a, b); };
  A.num = function (m) { return parseFloat(m && m.shown !== undefined ? m.shown : m) || 0; };
  A.dueLine = function (key, due) { return A.join(A.pair(t(key), due.at), ui.leftWords(due.left)); };
  A.payoutRow = function () { var p = fake.order(0).payout; return [t('BoRefundTo'), fake.short(p), { mono: true, copy: p }]; };
  A.cell = function (rows, key) {
    var hit = rows.filter(function (r) { return r[0] === t(key); })[0];
    return hit ? hit[1] : null;
  };
  A.fee = function (state, patch) {
    var o = fake.order(0);
    var short = state === 'short';
    var gap = fake.money(0.00031, 'ETH');
    var top = fake.money(3);
    var fg = {
      act: 'cancel', chain: { chainId: o.chainId, name: o.chain }, coin: 'ETH', txs: 1,
      state: state || 'enough', way: null,
      need: fake.money(0.00042, 'ETH'), have: fake.money(short ? 0.00011 : 0.0009, 'ETH'), gap: short ? gap : null,
      ways: ['ext', 'usdc'],
      ext: {
        address: fake.addr.buyer, amount: gap, injected: true, state: 'idle', arrived: fake.money(0, 'ETH'), left: gap, have: fake.money(short ? 0.00011 : 0.0009, 'ETH'),
        uri: 'ethereum:' + fake.addr.buyer + '@' + o.chainId + '?value=' + gap.whole, code: fake.code('ethereum:' + fake.addr.buyer + '@' + o.chainId + '?value=' + gap.whole)
      },
      usdc: {
        chain: o.chainId, on: true, supported: true, cell: '0.0009', why: null, state: 'ready', word: null,
        rows: [{ label: t('AheadSell'), value: '2.31 USDC' }, { label: t('GlServiceFee'), value: '0.31 USDC' }, { label: t('WlMinGet'), value: '0.0009 ETH' }],
        notes: [t('AheadLaterBuyer'), t('GlSay')],
        held: fake.money(12.5), top: top, under: gap.shown, small: '0.0005 ETH', raw: A.sample().raw, address: fake.addr.buyer, topCode: fake.code('sample ' + top.whole),
        topUri: 'ethereum:' + fake.addr.token + '@' + o.chainId + '/transfer?address=' + fake.addr.buyer + '&uint256=' + top.whole
      }
    };
    return patch ? util.merge(fg, patch) : fg;
  };
  A.gateSteps = function (steps) {
    steps['tg-gas'] = { to: function (a) { return a.way === 'usdc' ? 'fee-gate.usdc' : 'fee-gate.ext'; }, replace: true };
    return steps;
  };
  A.send = function (at, done) { return { at: at, via: 'tx-run.sending', wait: 1700, chain: true, to: done }; };
  function closeGate() { var f = A.flow(); return f.outside ? '<' : f.from; }
  var actSteps = {};
  Object.keys(A.ACTS).forEach(function (k) {
    actSteps[A.ACTS[k].step] = { at: ['fee-gate.enough', 'fee-gate.usdc-left'], to: function (a, ctx) { return paidBy(ctx.is('usdc-left') ? 'usdc' : null)(); }, replace: true };
  });

  SIM.screen('fee-gate', {
    area: 'after',
    layout: 'sheet',
    over: 'order.wait-open',
    back: 'order',
    base: function () { return { order: fake.order(0), feeGate: A.fee('short') }; },
    states: {
      'fee-gate.short': {},
      'fee-gate.reading': { data: { feeGate: { state: 'reading' } }, auto: { step: 'fee-read', after: 1200 } },
      'fee-gate.enough': { data: function () { return { feeGate: A.fee('enough') }; } },
      'fee-gate.unread': { data: { feeGate: { state: 'unread' } } },
      'fee-gate.ext': { data: { feeGate: { way: 'ext' } } },
      'fee-gate.ext-asking': { data: { feeGate: { way: 'ext', ext: { state: 'asking' } } } },
      'fee-gate.ext-refused': { data: { feeGate: { way: 'ext', ext: { state: 'refused' } } } },
      'fee-gate.ext-wrong-chain': { data: { feeGate: { way: 'ext', ext: { state: 'wrong-chain' } } } },
      'fee-gate.ext-account': { data: { feeGate: { way: 'ext', ext: { state: 'account' } } } },
      'fee-gate.ext-waiting': { auto: { step: 'fee-read', after: 2200 }, data: function () { return { feeGate: { way: 'ext', ext: { state: 'waiting', arrived: fake.money(0.0002, 'ETH'), left: fake.money(0.00011, 'ETH'), have: fake.money(0.00031, 'ETH') } } }; } },
      'fee-gate.ext-arrived': { auto: { step: 'fee-read', after: 1200 }, data: function () { return { feeGate: { way: 'ext', ext: { state: 'arrived', arrived: fake.money(0.00031, 'ETH'), left: fake.money(0, 'ETH'), have: fake.money(0.00042, 'ETH') } } }; } },
      'fee-gate.usdc': { data: { feeGate: { way: 'usdc', usdc: { state: 'idle' } } } },
      'fee-gate.usdc-need': { data: function () { return { feeGate: { way: 'usdc', usdc: { state: 'need', held: fake.money(0) } } }; } },
      'fee-gate.usdc-quoting': { data: { feeGate: { way: 'usdc', usdc: { state: 'quoting' } } } },
      'fee-gate.usdc-ready': { data: { feeGate: { way: 'usdc', usdc: { state: 'ready' } } } },
      'fee-gate.usdc-under': { data: { feeGate: { way: 'usdc', usdc: { state: 'under', cell: '0.0002' } } } },
      'fee-gate.usdc-small': { data: { feeGate: { way: 'usdc', usdc: { state: 'small', cell: '0.0004' } } } },
      'fee-gate.usdc-refused': { data: { feeGate: { way: 'usdc', usdc: { state: 'refused' } } } },
      'fee-gate.usdc-swapping': { flying: ['tg-go'], data: { feeGate: { way: 'usdc', usdc: { state: 'swapping' } } } },
      'fee-gate.usdc-going': { flying: ['tg-go'], auto: { step: 'tg-go', after: 1200 }, data: { feeGate: { way: 'usdc', usdc: { state: 'going' } } } },
      'fee-gate.usdc-left': { data: function () { return { feeGate: util.merge(A.fee('enough'), { way: 'usdc', usdc: { state: 'left' } }) }; } },
      'fee-gate.usdc-none-on-chain': { data: function () { var o = fake.order(2); return { feeGate: { chain: { chainId: o.chainId, name: o.chain }, ways: ['ext'] } }; } }
    },
    steps: util.merge(actSteps, {
      'fee-read': [
        { at: 'fee-gate.reading', to: 'fee-gate.short' },
        { at: ['fee-gate.short', 'fee-gate.unread'], via: 'fee-gate.reading', wait: 1100, chain: true, to: 'fee-gate.short' },
        { at: ['fee-gate.ext', 'fee-gate.ext-refused', 'fee-gate.ext-wrong-chain', 'fee-gate.ext-account'], wait: 900, chain: true, to: 'fee-gate.ext-waiting' },
        { at: 'fee-gate.ext-waiting', to: 'fee-gate.ext-arrived' },
        { at: 'fee-gate.ext-arrived', to: paidBy('ext'), replace: true }
      ],
      'tg-gas': [
        { at: 'fee-gate.short', to: function (a) { return a.way === 'usdc' ? 'fee-gate.usdc' : 'fee-gate.ext'; } },
        { at: 'fee-gate.usdc-none-on-chain', to: 'fee-gate.ext' },
        {
          at: ['fee-gate.usdc-ready', 'fee-gate.usdc-under', 'fee-gate.usdc-small'], via: 'fee-gate.usdc-quoting', wait: 1000, chain: true,
          to: function (a, ctx) {
            var n = Number(a.cell);
            if (!(n >= 0.00031)) return 'fee-gate.usdc-under';
            return n < 0.0005 ? 'fee-gate.usdc-small' : 'fee-gate.usdc-ready';
          }
        }
      ],
      'fee-usdc-quote': { at: ['fee-gate.usdc', 'fee-gate.usdc-need', 'fee-gate.usdc-refused'], via: 'fee-gate.usdc-quoting', wait: 1300, chain: true, to: 'fee-gate.usdc-ready' },
      'fee-ext-ask': { at: ['fee-gate.ext', 'fee-gate.ext-refused', 'fee-gate.ext-wrong-chain', 'fee-gate.ext-account'], via: 'fee-gate.ext-asking', wait: 1800, to: 'fee-gate.ext-waiting' },
      'tg-go': [
        { at: 'fee-gate.usdc-ready', via: 'fee-gate.usdc-swapping', wait: 2200, chain: true, to: 'fee-gate.usdc-going' },
        { at: 'fee-gate.usdc-going', to: paidBy('usdc'), replace: true }
      ],

      'tg-close': [
        { at: ['fee-gate.ext-asking', 'fee-gate.ext-waiting'], replace: true, run: closeGate, toast: function () { return { tone: 'ok', head: t('WAfterFeeLeft') }; } },
        { replace: true, run: closeGate }
      ]
    })
  });
  var TX_RETRY = ['tx-run.busy', 'tx-run.gap', 'tx-run.stale', 'tx-run.reverted', 'tx-run.down'];
  var txSteps = {};
  Object.keys(A.ACTS).forEach(function (k) {
    txSteps[A.ACTS[k].step] = { at: TX_RETRY, via: 'tx-run.sending', wait: 1700, chain: true, to: 'tx-run.done' };
  });

  SIM.screen('tx-run', {
    area: 'after',
    layout: 'sheet',
    over: 'order.wait-open',
    back: 'order',
    base: function () { return { raw: A.sample().raw }; },
    states: {
      'tx-run.sending': { flying: ['bo-send'], auto: { step: 'refresh', after: 1700 } },
      'tx-run.done': { moved: function () {
          var a = A.act(), done = A.flow().done || a.done;
          return done === 'tx-run.done' ? (a.then || null) : A.orderAfter(done);
        } },
      'tx-run.unknown': {},
      'tx-run.busy': {},
      'tx-run.gap': {},
      'tx-run.precheck': {},
      'tx-run.stale': {},
      'tx-run.no-node': {},
      'tx-run.unsynced': {},
      'tx-run.reverted': { data: function () { return { raw: 'E_V_REVERTED\nsample (preview data)\ntx ' + fake.hash.tx }; } },
      'tx-run.down': {}
    },
    steps: util.merge(txSteps, {
      'refresh': [
        { at: 'tx-run.sending', to: landed, replace: true },
        { at: 'tx-run.unknown', wait: 1300, chain: true, to: 'tx-run.done' },
        { at: 'tx-run.unsynced', wait: 1100, chain: true, to: function () { return A.flow().from; }, replace: true }
      ]
    })
  });

  SIM.screen('confirm-hand', {
    area: 'after',
    layout: 'sheet',
    over: 'order.await-confirm',
    back: 'order',
    base: function () {
      var o = fake.order(0);
      return {
        order: o,
        timeout: {
          act: 'confirmHand', title: t('BoActConfirmHand'), send: t('WAfterSign'), tag: 'confirmHandSend', short: false,
          rows: [[t('PlTitle'), o.name], [t('SetZkState'), t('OrdersWordAwaitConfirm')]],
          line: t('BoHandNote')
        },
        deadline: fake.due(51),
        handed: null, copied: false
      };
    },
    states: {
      'confirm-hand.review': {},
      'confirm-hand.late': { data: function () { var o = fake.order(0); return { deadline: fake.due(-5), timeout: { rows: [[t('PlTitle'), o.name], [t('SetZkState'), t('OrdersWordConfirmPassed')]] } }; } },
      'confirm-hand.signing': {},
      'confirm-hand.fail-stale': {},
      'confirm-hand.signed': { over: 'order.confirm-handed', moved: true, data: function () { return { handed: { sig: fake.sig, how: t('BoHandedHow') } }; } },
      'confirm-hand.copied': { as: 'confirm-hand.signed', over: 'order.confirm-handed', moved: true, data: function () { return { handed: { sig: fake.sig, how: t('BoHandedHow') }, copied: true }; } },
      'confirm-hand.sent-in-chat': { over: 'order.confirm-handed', moved: true, data: function () { return { handed: { sig: fake.sig, how: t('BoHandedHow') } }; } },
      'confirm-hand.seen-again': { over: 'order.confirm-handed', data: function () { return { handed: { sig: fake.sig, how: t('BoHandedHow') } }; } },
      'confirm-hand.submitted': { over: 'order.completed', moved: true }
    },
    defaults: A.defaults(
      { 'order.confirm-handed': 'confirm-hand.seen-again', 'order.confirm-passed': 'confirm-hand.late' },
      { confirm: 'confirm-hand.review', closed: 'confirm-hand.submitted' }),
    steps: {
      'bo-confirm-hand': { at: ['confirm-hand.review', 'confirm-hand.late', 'confirm-hand.fail-stale'], via: 'confirm-hand.signing', wait: 1100, to: 'confirm-hand.signed' },

      'bo-confirm-open': { at: ['confirm-hand.review', 'confirm-hand.late', 'confirm-hand.fail-stale'], to: 'confirm-send.loading', replace: true },

      'msg-send': { at: ['confirm-hand.signed', 'confirm-hand.copied', 'confirm-hand.seen-again'], wait: 900, to: 'confirm-hand.sent-in-chat' },

      'refresh': { at: ['confirm-hand.signed', 'confirm-hand.copied', 'confirm-hand.sent-in-chat', 'confirm-hand.seen-again'], wait: 1000, chain: true, to: 'confirm-hand.submitted' }
    }
  });

  SIM.screen('confirm-send', {
    area: 'after',
    layout: 'sheet',
    over: 'order.await-confirm',
    back: 'order',
    base: function () {
      var s = A.sample();
      return {
        order: s.o,
        confirm: {
          rows: [[t('BoToSeller'), s.toSeller.shown], [t('CandsQPremium'), s.judgeFee.shown]],
          raw: [[t('BoToSeller'), A.join(s.toSeller.shown, s.toSeller.whole)], [t('CandsQPremium'), A.join(s.judgeFee.shown, s.judgeFee.whole)]],
          send: t('BoConfirmSend')
        },
        feeGate: A.fee('enough', { act: 'confirm' })
      };
    },
    states: {
      'confirm-send.review': {},
      'confirm-send.loading': { data: { confirm: null, feeGate: { state: 'reading' } }, auto: { step: 'bo-confirm-open', after: 1100 } },
      'confirm-send.read-fail': { data: function () { return { confirm: { said: { bad: true, head: t('SyncReadFail'), next: t('SyncTryLater'), detail: A.sample().raw } } }; } },
      'confirm-send.done': { over: 'order.completed', moved: true }
    },
    steps: A.gateSteps({
      'bo-confirm-open': [
        { at: 'confirm-send.loading', to: 'confirm-send.review' },
        { at: 'confirm-send.read-fail', via: 'confirm-send.loading', wait: 1100, chain: true, to: 'confirm-send.review' }
      ],
      'bo-confirm': A.send('confirm-send.review', 'confirm-send.done')
    })
  });

  SIM.screen('cancel', {
    area: 'after',
    layout: 'sheet',
    over: 'order.pay',
    back: 'order',
    base: function () {
      var o = fake.order(0);
      return {
        order: o,
        timeout: {
          act: 'cancel', title: t('BoActCancel'), send: t('BoActCancel'), tag: 'cancelSend', short: false,
          rows: [[t('PlTitle'), o.name], [t('SetZkState'), t('OrdersWordAwaitPay')], [t('BoArrived'), fake.money(0).shown], [t('BoRefundTo'), o.payout, { mono: true }]]
        },
        feeGate: A.fee('enough'),
        raw: A.sample().raw, keep: A.sample().keep
      };
    },
    states: {
      'cancel.review': {},
      'cancel.loading': { data: { feeGate: { state: 'reading' } }, auto: { step: 'bo-sheet', after: 1100 } },
      'cancel.review-paid': { over: 'order.wait-open', data: function () {
          var o = fake.order(0);
          return {
            timeout: { title: t('BoActCancelRefund'), send: t('BoActCancelRefund'), short: true,
              rows: [[t('PlTitle'), o.name], [t('SetZkState'), t('PlPaidAwaitSeller')], [t('BoArrived'), o.amount.shown], [t('BoRefundTo'), o.payout, { mono: true }]] },
            feeGate: A.fee('short')
          };
        } },
      'cancel.done': { over: 'order.cancelled', moved: true },
      'cancel.done-not-kept': { over: 'order.cancelled', moved: true },
      'cancel.barred-held': {},
      'cancel.barred-opened': { over: 'order.await-accept' },
      'cancel.barred-precheck': {},
      'cancel.no-pack': { over: 'order.read-only' }
    },
    defaults: A.defaults({ 'order.pay': 'cancel.review', 'order.trading-off': 'cancel.review', 'order.wait-open': 'cancel.review-paid' }, { paid: 'cancel.review-paid' }),
    steps: A.gateSteps({
      'bo-sheet': { at: 'cancel.loading', to: 'cancel.review' },
      'bo-cancel': A.send(['cancel.review', 'cancel.review-paid'], 'cancel.done'),
      'refresh': { at: 'cancel.barred-opened', wait: 1000, chain: true, back: true }
    })
  });

  SIM.screen('expire', {
    area: 'after',
    layout: 'sheet',
    over: 'order.lapsed-open',
    back: 'order',
    base: function () {
      var o = fake.order(0);
      return {
        order: o,
        budget: { form: 'lapsed', title: t('BoActExpire'), sub: t('BoNotOpenedBy', fake.at(-3)), have: o.amount, payout: fake.short(o.payout), payoutFull: o.payout, box: null },
        timeout: {
          act: 'expire', title: t('BoActExpire'), send: t('BoActExpire'), tag: 'expireSend', short: false, line: null,
          rows: [[t('PlTitle'), o.name], [t('SetZkState'), t('PlPaidAwaitSeller')], [t('BoArrived'), o.amount.shown], [t('BoRefundTo'), o.payout, { mono: true }]]
        },
        feeGate: A.fee('enough', { act: 'expire', txs: 2 }),
        keep: A.sample().keep
      };
    },
    states: {
      'expire.review': {},
      'expire.review-revoked': { over: 'order.revoked-open', data: function () { return { budget: { sub: t('BoRevokedTake') } }; } },
      'expire.budget-unread': { data: function () { return { budget: { form: 'error', box: { head: t('SyncReadFail'), next: t('SyncTryLater'), raw: A.sample().raw } } }; } },
      'expire.done': { over: 'order.expired', moved: true },
      'expire.done-not-kept': { over: 'order.expired', moved: true },
      'expire.fail-opened': { over: 'order.await-accept' },
      'expire.emptied': { over: 'order.expired' },
      'expire.no-pack': { over: 'order.read-only' }
    },
    defaults: A.defaults({ 'order.revoked-open': 'expire.review-revoked' }),
    steps: A.gateSteps({
      'bo-expire': A.send(['expire.review', 'expire.review-revoked'], 'expire.done'),
      'refresh': { at: 'expire.budget-unread', wait: 1100, chain: true, to: 'expire.review' }
    })
  });
})(window.EW, window.EW_SIM);
