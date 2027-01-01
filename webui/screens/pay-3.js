(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  var P = EW.parts.pay;

  EW.screen('pay-payout', {
    area: 'pay',
    layout: 'flow',
    strip: ['pay', 0],
    title: P.noTitle,
    local: P.own,
    arrive: P.arrive,
    states: {
      'pay-payout.empty': {},
      'pay-payout.typing': {},
      'pay-payout.ok': {},
      'pay-payout.bad': {},
      'pay-payout.own-key': {}
    },
    render: function (ctx) { return P.page(ctx, ['payout']); }
  });
  function sheetHead(o) {
    return ui.hero({
      center: true, title: o.title, sub: t('WPayOnNet', o.network), amount: o.total,
      lines: o.count > 1 ? [t('WPayManyLine', o.count, o.amount.shown), t('PlSeparateN', o.count)] : null
    });
  }

  EW.screen('pay-confirm', {
    area: 'pay',
    layout: 'sheet',
    over: 'pay.ready',
    back: 'pay',
    title: 'PhoneSignOrder',
    local: { folds: {} },
    states: {
      'pay-confirm.one': {},
      'pay-confirm.many': { over: 'pay.qty' },
      'pay-confirm.ship': { over: 'pay.ship' },
      'pay-confirm.back': {},
      'pay-confirm.missing-seg': {},
      'pay-confirm.guild': {}
    },
    render: function (ctx) {
      var o = ctx.d.opened, c = o.confirm;
      var cancel = ui.key({ label: t('CfBack'), back: true });
      if (!c) return [ui.banner({ tone: 'warn', head: t('PlKeyNoPick') }), ui.foot({ keys: [cancel] })];

      var inside = [t('PlQuantity'), t('PlPerOrder'), t('CandsQLapse'), t('CandsQPremium'), t('PlSellerDeposit')];
      var said = [t('PlTitle'), t('TrTotal'), t('SetNetwork')];
      var under = function (names, k) { return names.some(function (n) { return k === n || k === t('WPayDot2', n, t('PlPerOrder')); }); };
      var facts = c.rows.filter(function (x) { return !under(said, x[0]) && !under(inside, x[0]); });
      var rest = c.rows.filter(function (x) { return under(inside, x[0]); });
      facts.sort(function (x, y) { return (y[0] === t('PlPickedCand')) - (x[0] === t('PlPickedCand')); });
      if (c.covenant && o.covenant && o.covenant.rows) {
        facts = facts.concat(P.more(ctx, { name: 'law', title: t('CandsGuildLaw') }, function () {
          return o.covenant.rows.concat([ui.box({ inset: true }, ui.text(o.covenant.text, { pre: true, size: 'sub' }))]);
        }));
      }

      if (o.fuel && o.fuel.on) facts.push([t('WPayFuel'), o.fuel.usdc]);
      facts.push([t('PlPayout'), ui.addr(o.payout.accepted, { copy: false }), { stack: true }]);
      facts = facts.concat(P.more(ctx, { name: 'raw', title: t('ToastDetail') }, function () {
        return rest.concat(c.raw.filter(function (x) { return x[0] !== t('PlPayout'); }).map(function (x) { return [x[0], x[1], { mono: true, stack: true }]; }));
      }));
      return [
        sheetHead(o),
        c.missing.map(function (line) { return ui.banner({ tone: 'note', head: line }); }),
        ui.kvs(facts),
        ui.foot({ note: t('WPaySignNote'), keys: [cancel, ui.key({ kind: 'main', label: t('PhoneSignOrder'), step: 'pl-sign', disabled: !o.payKey.enabled, why: o.payKey.why })] })
      ];
    }
  });
  var STOP = {
    revoked: { say: function () { return EW.tn('PhonePlRevoked', 'PlRevoked'); }, next: 'ErrEA1REVOKEDNext' },
    stale: { head: 'OrdersStatePriceStale', retry: true },
    refused: { head: 'ErrGateWindow' },
    taken: { head: 'ErrEP3OPENBYPINNED', next: 'ErrEP3OPENBYPINNEDNext' },
    'series-prev': { head: 'ErrEP3SERIESPREV', next: 'ErrEP3SERIESPREVNext' },
    expired: { head: 'ErrEP3EXPIRED', next: 'ErrEP3EXPIREDNext' },
    changed: { head: 'ErrESTORESTALE', next: 'ErrESTORESTALENext', retry: true },
    unread: { head: 'ErrECHAINTRANSPORT', next: 'ErrECHAINTRANSPORTNext', retry: true },
    store: { whole: 'WPaySignStore', retry: true },
    deposit: { head: 'OrdersStateDepositShort' }
  };

  EW.screen('pay-sign', {
    area: 'pay',
    layout: 'sheet',
    over: 'pay.ready',
    back: 'pay',
    title: 'PhoneSignOrder',
    states: {
      'pay-sign.signing': { locked: true },
      'pay-sign.signed': { over: 'pay.signed' },
      'pay-sign.signed-deposit-short': {},
      'pay-sign.stop-revoked': {},
      'pay-sign.stop-stale': {},
      'pay-sign.stop-refused': {},
      'pay-sign.stop-taken': {},
      'pay-sign.stop-series-prev': {},
      'pay-sign.stop-expired': {},
      'pay-sign.stop-changed': {},
      'pay-sign.stop-unread': {},
      'pay-sign.stop-store': {}
    },
    render: function (ctx) {
      var o = ctx.d.opened, g = ctx.d.signed;
      var head = sheetHead(o);
      if (g.state === 'signing') {
        return [
          head,
          ui.card({ body: ui.steps([
            { word: t('PhonePreOpenCheck'), state: g.step > 0 ? 'done' : 'run' },
            { word: t('PhoneSignOrder'), state: g.step > 0 ? 'run' : 'wait', sub: o.count > 1 ? t('WPaySignN', o.count) : null }
          ]) }),
          ui.foot({ note: t('WBusyLeave'), keys: [] })
        ];
      }
      if (g.state === 'signed') {
        return [
          head,
          ui.result({ tone: 'ok', head: t('PlSignedUnpaid') }),
          ui.kvs(g.orders.map(function (x) { return [t('OrdersColNo'), x.number]; })),
          ui.foot({ keys: [ui.key({ kind: 'main', label: t('WizardNext'), step: 'pl-signed-next' })] })
        ];
      }
      var s = STOP[g.stop] || STOP.changed;
      var reason = s.say ? s.say() : (s.head ? t(s.head) : null);
      var next = g.next ? g.next : (s.next ? t(s.next) : null);
      var keys = s.retry
        ? [ui.key({ label: t('CfBack'), back: true }), ui.key({ kind: 'main', label: t('FlowRetry'), step: 'pl-sign' })]
        : [ui.key({ label: t('ToastClose'), back: true })];
      return [
        head,
        ui.result({
          tone: 'failed', head: s.whole ? t(s.whole) : t('WPayNotPlaced'), sub: reason,
          extra: ui.box({ gap: 2, align: 'center' }, next ? ui.text(next, { size: 'sub', tone: 'dim', center: true }) : null, ui.fold({ summary: t('U3RawError'), body: g.raw }))
        }),
        ui.foot({ keys: keys })
      ];
    }
  });
})(window.EW);
