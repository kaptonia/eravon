(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake;
  function platformHost() {
    var url = EW.site.own.api.receipts || EW.site.home || '';
    return String(url).replace(/^[a-z]+:\/\//, '').split('/')[0];
  }
  function arrivedBase() {
    var o = fake.order(0), e = SIM.entry || {};
    var openBy = fake.due(73.65);
    var site = EW.siteName();
    return {
      instance: o.instance,
      head: { title: o.name, say: t('OrdersStateReady'), shade: 'blue', number: o.number, amount: o.amount.shown, placed: o.placed },
      paid: {
        instance: o.instance, stop: 'awaitSeller', openTx: null, toOrder: true,
        line: { text: t('PlPaidAwaitSeller'), tone: 'ok' },
        goOrder: { instance: o.instance, label: t('HomeGoOrder') }, details: null
      },
      back: { shown: platformHost(), key: t('WBackTo', site), going: null, failed: false },
      backRefused: false,
      budget: {
        form: 'wait', title: t('OrdersStateReady'), sub: t('BoWaitOpenBy', openBy.at),
        facts: [
          { k: t('BoArrived'), v: o.amount.shown },
          { k: t('SetOpenWindow'), v: t('BoOpenByLapse', openBy.at), due: openBy },
          { k: t('BoRefundTo'), v: o.payout, addr: true }
        ],
        cancel: { act: 'cancel', label: t('BoActCancelRefund'), why: t('BoCancelNeedsCoin', 'ETH') }
      },
      basics: { number: o.number, chain: o.chain, chainId: o.chainId, openBy: openBy, refundTo: o.payout, receipt: fake.receipt, backHost: platformHost() },
      gate: { receipt: { state: 'busy', host: platformHost(), text: fake.receipt } },
      watch: { state: 'ok', agree: 2, of: 2, arrived: 'paid', over: null, why: null },
      ship: (e.ship === true || e.ship === false) ? e.ship : o.ship,
      shipLabel: o.shipTo ? o.shipTo.label : null,
      long: false,
      injected: false,
      revoked: false,
      copied: false
    };
  }
  var CAN_BACK = ['pay-arrived.await-seller', 'pay-arrived.await-stage', 'pay-arrived.opened', 'pay-arrived.over', 'pay-arrived.told',
    'pay-arrived.not-told', 'pay-arrived.next-ship', 'pay-arrived.next-digital', 'pay-arrived.unread', 'pay-arrived.fuel-due', 'pay-arrived.fuel-asking', 'pay-arrived.fuel-sent', 'pay-arrived.fuel-silent', 'pay-arrived.fuel-refused', 'pay-arrived.fuel-chain', 'pay-arrived.fuel-account', 'pay-arrived.fuel-swap', 'pay-arrived.fuel-ok', 'pay-arrived.fuel-left'];
  function fuelAs(state, asked) { return { as: 'pay-arrived.told', data: function () { return { fuel: EW.util.merge(fake.fuel(8453, 1, state), { asked: asked || 'idle' }), injected: true, gate: { receipt: { state: 'told' } } }; } }; }

  SIM.screen('pay-arrived', {
    area: 'funds',
    layout: 'gate',
    base: arrivedBase,
    view: function (ctx) { return EW.util.merge(ctx.d, { fuel: ctx.d.fuel || SIM.session.fuel || null }); },
    defaults: {
      net: { down: 'pay-arrived.unread' },
      scene: { opened: 'pay-arrived.opened', confirm: 'pay-arrived.opened', disputed: 'pay-arrived.opened', ruled: 'pay-arrived.opened', closed: 'pay-arrived.opened' }
    },
    states: {
      'pay-arrived.await-seller': { auto: { step: 'receipt-hand', after: 1500 } },
      'pay-arrived.await-stage': { data: function () { return { paid: { stop: 'awaitStage', line: { text: t('PlPaidStage') } }, long: true, gate: { receipt: { state: 'told' } } }; } },
      'pay-arrived.opened': { data: function () {
          return {
            head: { say: t('WFundsStOpened'), shade: 'ok' },
            paid: { stop: 'opened', line: { text: t('WFundsStOpened') } },
            budget: { form: 'opened', sub: null, cancel: null, facts: [{ k: t('BoArrived'), v: fake.order(0).amount.shown }, { k: t('BoRefundTo'), v: fake.order(0).payout, addr: true }] },
            gate: { receipt: { state: 'told' } }
          };
        } },
      'pay-arrived.over': { data: function () { return { watch: { arrived: 'over', over: fake.money(1) }, gate: { receipt: { state: 'told' } } }; } },
      'pay-arrived.told': { data: { gate: { receipt: { state: 'told' } } } },
      'pay-arrived.fuel-due': fuelAs('due'),
      'pay-arrived.fuel-asking': fuelAs('due', 'asking'),
      'pay-arrived.fuel-sent': fuelAs('due', 'sent'),
      'pay-arrived.fuel-silent': fuelAs('due', 'silent'),
      'pay-arrived.fuel-refused': fuelAs('due', 'refused'),
      'pay-arrived.fuel-chain': fuelAs('due', 'chain'),
      'pay-arrived.fuel-account': fuelAs('due', 'account'),
      'pay-arrived.fuel-swap': fuelAs('swap'),
      'pay-arrived.fuel-ok': fuelAs('ok'),
      'pay-arrived.fuel-left': fuelAs('left'),
      'pay-arrived.not-told': { data: { gate: { receipt: { state: 'fail' } } } },
      'pay-arrived.next-ship': { data: { ship: true, gate: { receipt: { state: 'told' } } } },
      'pay-arrived.next-digital': { data: { ship: false, gate: { receipt: { state: 'told' } } } },
      'pay-arrived.going-back': { auto: { step: 'pl-back', after: 1100 }, data: function () { return { back: { going: t('PlBacking', EW.siteName()) }, gate: { receipt: { state: 'told' } } }; } },
      'pay-arrived.back-refused': { data: { back: null, backRefused: true, gate: { receipt: { state: 'told' } } } },
      'pay-arrived.no-back': { data: { back: null, gate: { receipt: { state: 'told' } } } },
      'pay-arrived.stage-off': { data: function () {
          return {
            head: { say: t('BoStateStageOff'), shade: 'warn' }, back: null,
            paid: { stop: 'stageOff', line: { text: t('BoStateStageOff'), tone: 'bad' } },
            budget: { form: 'stageOff', sub: null }, gate: { receipt: { state: 'told' } }
          };
        } },
      'pay-arrived.lapsed-paid': { data: function () {
          var o = fake.order(0), past = fake.due(-5);
          return {
            head: { say: t('BoStateLapsedOpen'), shade: 'warn' }, back: null,
            paid: { stop: 'lapsed', line: { text: t('BoStateLapsedOpen'), tone: 'bad' } },
            budget: {
              form: 'lapsed', sub: t('BoNotOpenedBy', past.at), cancel: null,
              facts: [{ k: t('BoArrived'), v: o.amount.shown }, { k: t('SetOpenWindow'), v: t('BoOpenByLapse', past.at), due: past }, { k: t('BoRefundTo'), v: o.payout, addr: true }]
            },
            basics: { openBy: past }, gate: { receipt: { state: 'told' } }
          };
        } },
      'pay-arrived.revoked-paid': { data: function () {
          return {
            head: { say: t('BoStateRevokedOpen'), shade: 'warn' }, back: null, revoked: true,
            paid: { stop: 'revoked', line: { text: t('BoStateRevokedOpen'), tone: 'bad' } },
            budget: { form: 'lapsed', sub: t('BoRevokedTake'), cancel: null }, gate: { receipt: { state: 'told' } }
          };
        } },
      'pay-arrived.unread': { data: function () { return { watch: { state: 'unread', why: t('SyncNextLate') }, gate: { receipt: { state: 'held' } } }; } }
    },
    steps: {
      'receipt-hand': [
        { at: 'pay-arrived.await-seller', to: 'pay-arrived.told' },
        { at: 'pay-arrived.not-told', wait: 1500, to: 'pay-arrived.told' }
      ],

      'fuel-skip': { set: SIM.fuel.skip },
      'fuel-ask': { set: SIM.fuel.ask, redraw: true },
      'fuel-retry': { set: SIM.fuel.retry },
      'pl-back': [
        { at: 'pay-arrived.going-back', to: 'pay-return.reading', args: function () { return { status: 'paid' }; } },
        {
          at: CAN_BACK, via: 'pay-arrived.going-back', wait: 1100, to: 'pay-return.reading',
          args: function (args, ctx) { return { status: ctx.d.paid.stop === 'opened' ? 'opened' : 'paid' }; }
        }
      ],
      'pay-later': {
        replace: true,
        to: function (args, ctx) { return { opened: 'order.await-delivery', stageOff: 'order.stage-off', revoked: 'order.revoked-open', lapsed: 'order.lapsed-open' }[ctx.d.paid.stop] || 'order.wait-open'; }
      },
      'refresh': { at: 'pay-arrived.unread', wait: 1200, chain: true, to: 'pay-arrived.await-seller' }
    }
  });
  function reply(patch) {
    var o = fake.order(0);
    var one = { chain: o.chainId, order: o.instance, state: 'told', buyer: fake.addr.buyer, seller: o.seller, title: o.name, item: 'sample-item', price: '40.00', got: '40.00', image: null, stage: null, stages: null };
    return { orders: [EW.util.merge(one, patch || {})] };
  }
  function returnBase() {
    return {
      status: 'paid', view: 'reading', chain: fake.order(0).chain,
      reply: reply(),
      rest: 0,
      cause: 0
    };
  }

  SIM.screen('pay-return', {
    area: 'funds',
    layout: 'bare',
    back: 'pay-arrived',
    base: returnBase,
    states: {
      'pay-return.reading': { auto: { step: 'refresh', after: 1500 } },
      'pay-return.paid': { data: { view: 'paid' } },
      'pay-return.opened': { data: function () { return { view: 'opened', status: 'opened', reply: reply({ state: 'opened', stage: 1, stages: 3 }) }; } },
      'pay-return.part': { data: function () { return { view: 'part', reply: reply({ state: 'unpaid', got: '15.00' }) }; } },
      'pay-return.none': { data: function () { return { view: 'none', status: '', reply: reply({ state: 'unpaid', got: '0.00' }) }; } },
      'pay-return.unchecked': { data: { view: 'unchecked' } },
      'pay-return.ended': { data: function (lite) { return { view: 'ended', cause: lite.scene.id === 'closed' ? 4 : 2, reply: reply({ state: 'refunded' }) }; } },
      'pay-return.tab-done': { data: { view: 'tab-done' } },
      'pay-return.rest': { data: { view: 'rest', rest: 2 } }
    },
    steps: {
      'refresh': [

        { at: 'pay-return.reading', to: function (args, ctx) { return ctx.args.status === 'opened' ? 'pay-return.opened' : 'pay-return.paid'; }, args: function (args, ctx) { return ctx.args; } },
        { at: 'pay-return.unchecked', via: 'pay-return.reading', wait: 1400, chain: true, to: 'pay-return.paid' }
      ]
    }
  });
  function resumeBase() {
    var o = fake.order(0);
    return {
      again: { head: t('PlAgainHead', o.number), instance: o.instance, enabled: true },
      order: { number: o.number, title: o.name, chain: o.chain, amount: o.amount.shown, say: t('PlSignedUnpaid'), shade: 'blue' },
      gate: { backup: true, save: { state: 'kept' }, receipt: { state: 'held' }, address: true },
      foreign: false
    };
  }

  SIM.screen('pay-resume', {
    area: 'funds',
    layout: 'flow',
    base: resumeBase,
    defaults: {
      scene: {
        first: 'pay-resume.gone', ready: 'pay-resume.none', signed: 'pay-resume.again',
        paid: 'pay-resume.paid', opened: 'pay-resume.paid', confirm: 'pay-resume.paid', disputed: 'pay-resume.paid', ruled: 'pay-resume.paid', closed: 'pay-resume.paid'
      }
    },
    states: {
      'pay-resume.again': {},
      'pay-resume.need-save': { data: { gate: { save: { state: 'need' }, receipt: { state: 'idle' }, address: false } } },
      'pay-resume.need-receipt': { data: { gate: { receipt: { state: 'fail' }, address: false } } },
      'pay-resume.paid': { data: function () { return { again: null, order: { say: t('PlPaidAwaitSeller'), shade: 'ok' } }; } },
      'pay-resume.gone': { data: { again: null, foreign: true } },
      'pay-resume.none': { auto: { step: 'pl-fresh', after: 900 }, data: { again: null, order: null } }
    },
    steps: {
      'bo-open': [
        { at: 'pay-resume.again', to: 'pay-address', replace: true },
        { at: 'pay-resume.need-save', to: 'order-save', replace: true },
        { at: 'pay-resume.need-receipt', to: 'receipt-hand', replace: true }
      ],

      'pay-later': [
        { at: 'pay-resume.again', to: 'order.pay', replace: true },
        { at: 'pay-resume.paid', to: 'order.wait-open', replace: true },
        { to: 'order.pay-locked', replace: true }
      ],

      'pl-fresh': [
        { at: 'pay-resume.again', to: 'pay.ready', replace: true },
        { at: 'pay-resume.none', to: 'pay', replace: true }
      ]
    }
  });
})(window.EW, window.EW_SIM);
