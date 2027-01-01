(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake;
  function keep(a, ctx) { return ctx.args; }
  function platformHost() {
    var url = EW.site.own.api.receipts || EW.site.home || '';
    return String(url).replace(/^[a-z]+:\/\//, '').split('/')[0];
  }
  function argsNow() { return (SIM.router.cur && SIM.router.cur.args) || {}; }
  function billOf(n) {
    var o = fake.order(0);
    return { title: o.name, chain: o.chain, n: n, each: o.amount.shown, amount: n > 1 ? fake.money(parseFloat(o.amount.shown) * n) : o.amount };
  }
  function gateBase() {
    return {
      bill: billOf(Number(argsNow().n) || (SIM.entry && SIM.entry.count) || 1),
      backup: true,
      save: { state: 'need', file: fake.recoveryName(), orders: (SIM.entry && SIM.entry.count) || 1 },
      receipt: { state: 'idle', host: platformHost(), text: fake.receipt, tries: 0, of: 5, raw: null, checked: false },
      address: false,
      ticked: false,
      copied: false, copyFailed: false, kept: false
    };
  }
  function packCount(ctx) { return Number(ctx.args.n) || ctx.d.save.orders || 1; }
  function packArgs(a, ctx) { return { n: packCount(ctx) }; }

  SIM.screen('order-save', {
    area: 'funds',
    layout: 'flow',
    page: 'gate',
    base: gateBase,
    states: {
      'order-save.need': {},
      'order-save.busy': { data: { save: { state: 'busy' } } },
      'order-save.saved': { data: { save: { state: 'saved' } } },
      'order-save.unticked': { data: { save: { state: 'saved' } } },
      'order-save.fail': { data: { save: { state: 'fail' } } },
      'order-save.batch': { data: function () { return { bill: billOf(3), save: { state: 'saved', orders: 3 } }; } }
    },
    steps: {
      'pack-save': {
        via: 'order-save.busy', wait: 1200, to: 'order-save.saved', args: packArgs,
        run: function (args, ctx) { SIM.save(ctx.d.save.file, 'Eravon recovery file (preview sample)\n'); }
      },

      'pack-kept': {
        at: ['order-save.saved', 'order-save.unticked', 'order-save.batch'],
        to: function (args, ctx) { return args.ticked ? 'receipt-hand' : 'order-save.unticked'; },
        args: packArgs, replace: true, peer: true
      },
      'pay-later': { to: 'order.pay-locked', replace: true }
    }
  });

  SIM.screen('receipt-hand', {
    area: 'funds',
    layout: 'flow',
    page: 'gate',
    base: function () {
      var g = gateBase();
      g.save.state = 'kept';
      g.receipt.state = 'busy';
      return g;
    },
    states: {
      'receipt-hand.busy': { auto: { step: 'receipt-hand', after: 1400 } },
      'receipt-hand.held': { auto: { step: 'bo-open', after: 1800 }, data: { receipt: { state: 'held' }, address: true } },
      'receipt-hand.told': { data: { receipt: { state: 'told' }, address: true } },
      'receipt-hand.retry': { auto: { step: 'receipt-hand', after: 4000 }, data: { receipt: { state: 'retry', tries: 2 } } },
      'receipt-hand.unread': { auto: { step: 'receipt-hand', after: 4000 }, data: { receipt: { state: 'retry', tries: 4 } } },
      'receipt-hand.fail': { data: { receipt: { state: 'fail', raw: 'POST /api/receipts\nnetwork error (preview sample)' } } },
      'receipt-hand.noshop': { data: { receipt: { state: 'noshop' } } },
      'receipt-hand.checked': { as: 'receipt-hand.noshop', data: { receipt: { state: 'noshop', checked: true } } },
      'receipt-hand.bad': { data: { receipt: { state: 'bad', raw: 'E_FORM\nPOST /api/receipts (preview sample)' } } },
      'receipt-hand.lapsed': { data: { receipt: { state: 'lapsed' } } }
    },
    steps: {
      'receipt-hand': [
        { at: ['receipt-hand.busy', 'receipt-hand.retry'], to: 'receipt-hand.held', args: keep },
        { at: 'receipt-hand.unread', to: 'receipt-hand.fail', args: keep },
        { at: 'receipt-hand.fail', via: 'receipt-hand.retry', wait: 1600, to: 'receipt-hand.held', args: keep }
      ],

      'bo-open': [
        { at: 'receipt-hand.told', to: 'pay-arrived.told', replace: true },
        {
          at: ['receipt-hand.held', 'receipt-hand.fail', 'receipt-hand.noshop', 'receipt-hand.checked'], replace: true, peer: true, args: keep,
          to: function (args, ctx) { return Number(ctx.args.n) > 1 ? 'pay-batch.list' : 'pay-address'; }
        }
      ],
      'pl-fresh': { at: 'receipt-hand.lapsed', to: 'pay.ready', replace: true },

      'pay-later': [
        { at: 'receipt-hand.held', to: 'order.pay', replace: true },
        { at: 'receipt-hand.told', to: 'order.wait-open', replace: true },
        { at: 'receipt-hand.lapsed', to: 'order.ended', replace: true },
        { to: 'order.pay-locked', replace: true }
      ]
    }
  });
  function payBase() {
    var o = fake.order(0);
    var zero = fake.money(0);
    var openBy = fake.due(73.65);
    return {
      instance: o.instance, sheet: '',
      head: { title: o.name, say: t('OrdersWordAwaitPay'), shade: 'blue', number: o.number, amount: o.amount.shown, placed: o.placed },
      budget: {
        form: 'pay', title: t('PlTabPay'), sub: o.amount.shown, scan: t('BoPayScan'), uri: fake.payUri(o), code: fake.code(fake.payUri(o)),
        waiting: t('BoWaitArrival', zero.shown, o.amount.shown),
        keys: [
          { act: 'wallet', enabled: true, label: t('BoOpenInWallet'), why: null },
          { act: 'copy', enabled: true, label: t('IdDoCopy'), why: null },
          { act: 'cancel', enabled: true, label: t('BoActCancel'), why: t('BoCancelNeedsCoin', 'ETH') }
        ],
        have: zero, payout: fake.short(o.payout), payoutFull: o.payout
      },
      basics: {
        number: o.number, chain: o.chain, chainId: o.chainId, coin: 'USDC', instance: o.instance,
        seller: o.seller, sellerLabel: o.sellerLabel, openBy: openBy, refundTo: o.payout, receipt: fake.receipt, backHost: platformHost()
      },
      gate: { backup: true, save: { state: 'kept', file: fake.recoveryName(), orders: 1 }, receipt: { state: 'held', host: platformHost() }, address: true },
      watch: { state: 'ok', agree: 2, of: 2, arrived: 'none', over: null, why: null },
      flags: { depositShort: false, shut: false, lapsed: false, revoked: false },
      owe: o.amount, price: o.amount,
      injected: false, purse: 'idle',
      noWallet: false,
      copied: false, helpOpen: false, leaving: false
    };
  }
  var LIVE = ['pay-address.wait', 'pay-address.copied', 'pay-address.injected', 'pay-address.no-wallet', 'pay-address.part', 'pay-address.help'];
  var PURSE = ['injected', 'purse-asking', 'purse-sent', 'purse-silent', 'purse-refused', 'purse-chain', 'purse-account'].map(function (s) { return 'pay-address.' + s; });
  function arrivedTo(args, ctx) {
    var e = SIM.entry || {};
    if (ctx.args.stage) return 'pay-arrived.await-stage';
    if (e.backRefused) return 'pay-arrived.back-refused';
    if (!e.back) return 'pay-arrived.no-back';
    return 'pay-arrived.await-seller';
  }

  function fuelOf(d) {
    var f = SIM.session.fuel || (SIM.session.signed ? null : fake.fuel(d.basics.chainId, 1));
    return f ? EW.util.merge(f, { state: 'due' }) : null;
  }

  SIM.screen('pay-address', {
    area: 'funds',
    layout: 'flow',
    base: payBase,
    view: function (ctx) { return EW.util.merge(ctx.d, { fuel: fuelOf(ctx.d) }); },
    defaults: { net: { down: 'pay-address.unread' } },
    states: {
      'pay-address.wait': { auto: { step: 'refresh', after: 9000 } },
      'pay-address.copied': { as: 'pay-address.wait', data: { copied: true } },
      'pay-address.injected': { data: { injected: true } },
      'pay-address.purse-asking': { as: 'pay-address.injected', data: { injected: true, purse: 'asking' } },
      'pay-address.purse-sent': { as: 'pay-address.injected', data: { injected: true, purse: 'sent' } },
      'pay-address.purse-silent': { as: 'pay-address.injected', data: { injected: true, purse: 'silent' } },
      'pay-address.purse-refused': { as: 'pay-address.injected', data: { injected: true, purse: 'refused' } },
      'pay-address.purse-chain': { as: 'pay-address.injected', data: { injected: true, purse: 'chain' } },
      'pay-address.purse-account': { as: 'pay-address.injected', data: { injected: true, purse: 'account' } },
      'pay-address.no-wallet': { as: 'pay-address.wait', data: { noWallet: true } },
      'pay-address.reading': { auto: { step: 'refresh', after: 1400 }, data: { instance: '', budget: { uri: null, code: null }, gate: { address: false }, watch: { state: 'reading' } } },
      'pay-address.part': { data: function () {
          var o = fake.order(0), have = fake.money(15), owe = fake.money(25), uri = fake.payUri({ chainId: o.chainId, instance: o.instance, amount: owe });
          return {
            budget: { sub: owe.shown, uri: uri, code: fake.code(uri), waiting: t('BoWaitArrival', have.shown, o.amount.shown), have: have },
            watch: { arrived: 'part' }, owe: owe
          };
        } },
      'pay-address.unread': { data: function () { return { instance: '', budget: { uri: null, code: null }, gate: { address: false }, watch: { state: 'unread', why: t('SyncNextLate') } }; } },
      'pay-address.disagree': { data: { instance: '', budget: { uri: null, code: null }, gate: { address: false }, watch: { state: 'disagree', agree: 1 } } },
      'pay-address.help': { as: 'pay-address.wait', data: { helpOpen: true } },
      'pay-address.deposit-short': { data: function () { return { instance: '', gate: { address: false }, budget: { form: 'short', uri: null, code: null, sub: t('BhNoteDepositShort', fake.order(0).number) }, flags: { depositShort: true } }; } },
      'pay-address.shut': { data: function () { return { instance: '', gate: { address: false }, budget: { form: 'short', uri: null, code: null, sub: t('BoPastShut') }, flags: { shut: true } }; } },
      'pay-address.lapsed-empty': { data: function () { return { instance: '', gate: { address: false }, head: { say: t('OrdersStateExpired'), shade: 'grey' }, budget: { form: 'ended', uri: null, code: null, sub: t('WPayAddrEmpty') }, flags: { lapsed: true } }; } },
      'pay-address.revoked-empty': { data: function () { return { instance: '', gate: { address: false }, budget: { form: 'ended', uri: null, code: null, sub: t('PlRevoked') }, flags: { revoked: true } }; } },
      'pay-address.locked': { data: { instance: '', budget: { uri: null, code: null }, gate: { save: { state: 'need' }, receipt: { state: 'idle' }, address: false } } },
      'pay-address.leave': { as: 'pay-address.wait', data: { leaving: true } }
    },
    steps: {
      'refresh': [
        { at: ['pay-address.unread', 'pay-address.disagree', 'pay-address.deposit-short'], via: 'pay-address.reading', wait: 1200, chain: true, to: 'pay-address.wait', args: keep },
        { at: 'pay-address.reading', chain: true, to: 'pay-address.wait', args: keep },
        { at: 'pay-address.part', wait: 1400, chain: true, to: arrivedTo, replace: true, peer: true },
        { at: LIVE.concat('pay-address.leave'), via: 'pay-address.reading', wait: 1400, chain: true, to: arrivedTo, replace: true, peer: true }
      ],

      'pay-later': {
        replace: true,
        to: function (args, ctx) {
          var d = ctx.d, f = d.flags;
          if (ctx.is('locked')) return 'order.pay-locked';
          return f.depositShort ? 'order.short-deposit' : f.shut ? 'order.short-old' : f.lapsed || f.revoked ? 'order.ended' : d.watch.arrived === 'part' ? 'order.pay-part' : 'order.pay';
        }
      },
      'wallet-injected': { at: PURSE, via: 'pay-address.reading', wait: 2200, chain: true,
        set: function (page) { var f = SIM.session.fuel || (SIM.session.signed ? null : fake.fuel(page.basics.chainId, 1)); if (f) { f.state = 'swap'; SIM.session.fuel = f; } },
        to: arrivedTo, replace: true, peer: true }
    }
  });
  function noFuel(page) { page.fuel = SIM.session.fuel = null; }
  function againFuel(page) { var f = page.fuel || SIM.session.fuel; f.state = 'swap'; }
  function askFuel(page) { var f = page.fuel || SIM.session.fuel; f.asked = 'sent'; }
  SIM.fuel = { skip: noFuel, retry: againFuel, ask: askFuel };
  function batchCount() {
    var cur = SIM.router && SIM.router.cur;
    var n = cur && cur.args ? Math.floor(Number(cur.args.n)) : 0;
    return n >= 2 && n <= 10 ? n : 3;
  }
  function batchSpots(n) {
    var all = fake.orders(), out = [];
    for (var i = 0; i < n; i++) {
      var o = all[i % all.length];
      out.push(i < all.length
        ? { instance: o.instance, number: o.number }
        : { instance: '0x' + new Array(21).join('e' + (i + 1).toString(16)), number: o.number + '-' + (i + 1) });
    }
    return out;
  }
  function batchBase() {
    var o = fake.order(0);
    var n = batchCount();
    var spots = batchSpots(n), at = Math.max(1, Math.min(n + 1, Number(argsNow().k) || 1));
    var uri = fake.payUri({ chainId: o.chainId, instance: spots[Math.min(at, n) - 1].instance, amount: o.amount });
    return {
      item: { title: o.name, amount: o.amount, chain: o.chain, chainId: o.chainId, coin: 'USDC' },
      count: n, countBad: false, countMax: 10, oneOnly: false, total: fake.money(parseFloat(o.amount.shown) * n).shown,
      now: { have: fake.money(0), uri: uri, code: fake.code(uri) },
      batch: {
        n: n, placed: n, done: false, at: at,
        rows: spots.map(function (x) { return { instance: x.instance, short: fake.short(x.instance), number: x.number, opened: false, state: 'signed' }; }),
        stopped: false, backLong: false, receipts: 'eravon-receipts:SAMPLE-' + spots.map(function (x) { return x.number.slice(3); }).join('-')
      },
      watch: { state: 'ok', agree: 2, of: 2 },
      back: !!(SIM.entry && SIM.entry.back), backHost: SIM.entry && SIM.entry.back ? platformHost() : null,
      copied: false, noWallet: false, receiptsCopied: false
    };
  }
  function batchAt(ctx) {
    var b = ctx.d.batch;
    var k = Number(ctx.args.k) || b.at;
    return Math.max(1, Math.min(b.n + 1, k));
  }
  function batchArgs(ctx, k) {
    var a = { k: k };
    if (ctx.args.n) a.n = ctx.args.n;
    return a;
  }
  function batchOrderOf(ctx) { return batchAt(ctx) > 1 ? 'order.wait-open' : 'order.pay'; }

  SIM.screen('pay-batch', {
    area: 'funds',
    layout: 'flow',
    base: batchBase,
    view: function (ctx) { return EW.util.merge(ctx.d, { fuel: ctx.d.fuel || SIM.session.fuel || null }); },
    states: {
      'pay-batch.list': {},
      'pay-batch.k-of-n': { auto: { step: 'refresh', after: 9000 }, data: function () { return argsNow().k ? {} : { batch: { at: 2 } }; } },
      'pay-batch.done': { data: { batch: { at: 99, done: true } } },
      'pay-batch.done-fuel': { as: 'pay-batch.done', data: function () { return { batch: { at: 99, done: true }, fuel: fake.fuel(8453, 3) }; } },
      'pay-batch.stopped': { data: function () { return { batch: argsNow().k ? { stopped: true } : { at: 2, stopped: true } }; } },
      'pay-batch.back-long': { data: { batch: { at: 99, done: true, backLong: true } } },
      'pay-batch.one-only': { data: function () { var b = batchBase(); return { count: 1, oneOnly: true, total: b.item.amount.shown, batch: { n: 1, placed: 1, rows: b.batch.rows.slice(0, 1) } }; } },
      'pay-batch.count-bad': { data: function () { var b = batchBase(); return { count: 1, countBad: true, total: b.item.amount.shown, batch: { n: 1, placed: 1, rows: b.batch.rows.slice(0, 1) } }; } }
    },
    steps: {
      'bo-open': {
        at: ['pay-batch.list', 'pay-batch.one-only', 'pay-batch.count-bad'], replace: true,
        to: function (args, ctx) { return ctx.d.batch.n > 1 ? 'pay-batch.k-of-n' : 'pay-address'; },
        args: function (args, ctx) { return ctx.d.batch.n > 1 ? batchArgs(ctx, 1) : {}; }
      },

      'refresh': {
        at: 'pay-batch.k-of-n', wait: 1400, chain: true,
        to: function (args, ctx) { return batchAt(ctx) >= ctx.d.batch.n ? 'pay-batch.done' : 'pay-batch.k-of-n'; },
        args: function (args, ctx) { return batchArgs(ctx, batchAt(ctx) + 1); }
      },

      'fuel-skip': { set: noFuel },
      'fuel-ask': { set: askFuel, redraw: true },
      'fuel-retry': { set: againFuel },
      'pl-stop': [
        { at: 'pay-batch.k-of-n', to: 'pay-batch.stopped', args: keep },
        { to: function (args, ctx) { return batchOrderOf(ctx); }, replace: true }
      ],

      'pl-count': { at: 'pay-batch.stopped', to: 'pay-batch.k-of-n', args: keep },

      'pl-back': { at: 'pay-batch.done', wait: 900, to: 'pay-return.reading', args: function () { return { status: 'paid' }; } }
    }
  });
})(window.EW, window.EW_SIM);
