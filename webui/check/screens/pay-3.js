(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake;
  var P = SIM.pay;
  function link(patch) { return { link: patch }; }
  var payoutOf = function (r) {
    var p = r.link.payout;
    if (p.why === 'bad') return 'pay-payout.bad';
    if (p.why === 'own') return 'pay-payout.own-key';
    if (p.accepted) return 'pay-payout.ok';
    return p.value && !p.why ? 'pay-payout.typing' : 'pay-payout.empty';
  };

  SIM.screen('pay-payout', {
    view: P.view,
    area: 'pay',
    layout: 'flow',
    page: 'paylink',
    base: P.base,
    states: {
      'pay-payout.empty': { data: link({ payout: { accepted: '', value: '', why: null } }) },
      'pay-payout.typing': { data: link({ payout: { accepted: '', value: '0x7777777777', why: null } }) },
      'pay-payout.ok': { data: link({ payout: { accepted: fake.addr.payout, value: fake.addr.payout, why: null } }) },
      'pay-payout.bad': { data: link({ payout: { accepted: '', value: '0x7777abcd', why: 'bad' } }) },
      'pay-payout.own-key': { data: link({ payout: { accepted: '', value: fake.addr.buyer, why: 'own' } }) }
    },
    steps: { 'pl-payout': P.linkSteps(payoutOf)['pl-payout'] }
  });

  SIM.screen('pay-confirm', {
    view: P.view,
    choose: function (ctx) { return P.confirmState(P.raw(ctx)); },
    area: 'pay',
    layout: 'sheet',
    over: 'pay.ready',
    back: 'pay',
    page: 'paylink',
    states: {
      'pay-confirm.one': {},
      'pay-confirm.many': { over: 'pay.qty', data: link({ count: 3 }) },
      'pay-confirm.ship': { over: 'pay.ship' },
      'pay-confirm.back': { data: link({ back: 'https://shop.example/orders/return' }) },
      'pay-confirm.fuel-off': { as: 'pay-confirm.one', data: link({ fuel: false }) },
      'pay-confirm.missing-seg': { data: link({ described: { delivery: 'missing' } }) },
      'pay-confirm.guild': { data: link({ cands: [{ n: 0, id: 'lin' }, { n: 1, id: 'guild' }], pick: 1 }) }
    },
    steps: {
      'pl-sign': {
        set: function (page, a, ctx) { P.hold(ctx).signed = { state: 'signing', step: 0, stop: null, orders: [] }; },
        to: 'pay-sign.signing', args: P.keep, replace: true
      }
    }
  });
  function stopped(kind) { return { signed: { state: 'stopped', step: 1, stop: kind, orders: [] } }; }
  function signOf(r) {
    var g = r.signed || {};
    if (g.state === 'signed') return 'pay-sign.signed';
    if (g.state === 'stopped') return g.stop === 'deposit' ? 'pay-sign.signed-deposit-short' : 'pay-sign.stop-' + g.stop;
    return 'pay-sign.signing';
  }
  function ordersOf(n) {
    var all = fake.orders(), out = [];
    for (var i = 0; i < n; i++) out.push({ instance: all[i % all.length].instance, number: all[i % all.length].number + (i >= all.length ? '-' + (i + 1) : '') });
    return out;
  }

  var RAW = {
    revoked: 'E_A1_REVOKED',
    stale: 'E_P3_PRICE_STALE',
    refused: 'E_A1_PRECHECK\ngate: window (preview sample)',
    taken: 'E_P3_OPEN_BY_PINNED',
    'series-prev': 'E_P3_SERIES_PREV',
    expired: 'E_P3_EXPIRED',
    changed: 'E_STORE_STALE',
    unread: 'E_CHAIN_TRANSPORT\n3 asked, 0 answered (preview sample)',
    store: 'E_STORE_WRITE\nQuotaExceededError (preview sample)',
    deposit: 'E_DEPOSIT_SHORT'
  };
  function signView(ctx) {
    var r = P.raw(ctx), g = r.signed || { state: 'signing', step: 0, stop: null, orders: [] };
    return { opened: P.shown(r).opened, signed: {
      state: g.state, step: g.step, stop: g.stop, orders: g.orders, raw: g.stop ? RAW[g.stop] : null,
      next: g.stop === 'deposit' ? t('PlDepositGap', fake.short(fake.addr.seller), fake.money(1.2).shown, fake.money(2.4).shown) : null
    } };
  }

  SIM.screen('pay-sign', {
    view: signView,
    area: 'pay',
    layout: 'sheet',
    over: 'pay.ready',
    back: 'pay',
    page: 'paylink',
    states: {
      'pay-sign.signing': { data: { signed: { state: 'signing', step: 0, stop: null, orders: [] } }, auto: { step: 'pl-sign-done', after: 900 } },
      'pay-sign.signed': { over: 'pay.signed', data: function () { return { signed: { state: 'signed', step: 2, stop: null, orders: ordersOf(1) }, link: { signed: true } }; }, auto: { step: 'pl-signed-next', after: 1600 } },
      'pay-sign.signed-deposit-short': { data: stopped('deposit') },
      'pay-sign.stop-revoked': { data: stopped('revoked') },
      'pay-sign.stop-stale': { data: stopped('stale') },
      'pay-sign.stop-refused': { data: stopped('refused') },
      'pay-sign.stop-taken': { data: stopped('taken') },
      'pay-sign.stop-series-prev': { data: stopped('series-prev') },
      'pay-sign.stop-expired': { data: stopped('expired') },
      'pay-sign.stop-changed': { data: stopped('changed') },
      'pay-sign.stop-unread': { data: stopped('unread') },
      'pay-sign.stop-store': { data: stopped('store') }
    },
    steps: {
      'pl-sign-done': {
        at: 'pay-sign.signing',
        wait: 900,
        set: function (page, a, ctx) {
          var r = P.hold(ctx), g = r.signed || (r.signed = { state: 'signing', step: 0, stop: null, orders: [] });
          if (SIM.env.net === 'down') { g.state = 'stopped'; g.stop = 'unread'; return; }
          if (!r.link.store) { g.state = 'stopped'; g.stop = 'store'; return; }
          if (g.step === 0) { g.step = 1; return; }
          g.state = 'signed'; g.step = 2; g.stop = null;
          g.orders = ordersOf(P.shown(r).opened.count);
          r.link.signed = true;
        },
        to: function (a, ctx) { return signOf(P.raw(ctx)); }, args: P.keep
      },

      'pl-sign': {
        at: ['pay-sign.stop-stale', 'pay-sign.stop-changed', 'pay-sign.stop-unread', 'pay-sign.stop-store'],
        set: function (page, a, ctx) { P.hold(ctx).signed = { state: 'signing', step: 0, stop: null, orders: [] }; },
        to: 'pay-sign.signing', args: P.keep
      },

      'pl-signed-next': { at: 'pay-sign.signed', to: 'order-save', replace: true, args: function (a, ctx) { return P.handArgs(P.raw(ctx)); } }
    }
  });
})(window.EW, window.EW_SIM);
