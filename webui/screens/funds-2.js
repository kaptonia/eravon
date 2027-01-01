(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  var payHead = EW.parts.payHead;
  function copyText(text, done) {
    var clip = window.navigator && window.navigator.clipboard;
    if (clip && clip.writeText) {
      clip.writeText(String(text)).then(function () { done(true); }, function () { EW.copy(text); done(null); });
    } else {
      EW.copy(text);
      done(null);
    }
  }
  function receiptWord(state) {
    if (state === 'told') return t('WFundsRcpTold');
    if (state === 'held') return t('WFundsRcpWait');
    if (state === 'fail') return t('WFundsRcpFail');
    return t('WFundsRcpBusy');
  }

  /* What was sent along for later fees: still to come, being swapped, swapped, or not swapped. */
  EW.parts.fuelCard = function (f, chain) {
    if (!f) return null;
    if (f.state === 'ok') return ui.list([ui.row({ icon: 'check', title: t('WPayFuel'), sub: t('WFundsFuelOk', f.eth) })]);
    var title = ui.text(t('WPayFuel'), { strong: true });
    if (f.state === 'swap') return ui.card({ body: ui.box({ gap: 2 }, title, ui.busy(t('WFundsFuelSwap', f.usdc))) });
    if (f.state === 'left') return ui.banner({ tone: 'warn', head: t('WFundsFuelLeft', f.usdc), keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'fuel-retry' })] });
    var purse = EW.walletHere() ? EW.parts.purse(f.asked, chain, 'fuel-ask') : null;
    return ui.card({ body: [
      ui.box({ gap: 1 }, title, ui.text(t('WFundsFuelDue', f.usdc), { size: 'sub', tone: 'dim' })),
      purse ? purse.said : null,
      purse && purse.busy ? ui.live(t('WAfterFeeExtAsking')) : null,
      ui.addr(f.address, { block: true, ends: true, label: t('WFundsFuelTo') }),
      ui.box({ dir: 'row', gap: 2, wrap: true },
        purse && (purse.on || purse.busy) ? ui.key({ small: true, icon: 'wallet', label: t(EW.band() === 'phone' ? 'WAfterFeeExtInApp' : 'WAfterFeeExtInjected'), step: 'fuel-ask', busy: purse.busy }) : null,
        ui.key({ small: true, icon: 'external', label: t('BoOpenInWallet'), step: 'url-open', args: { url: f.uri } }),
        ui.key({ small: true, label: t('WFundsFuelSkip'), step: 'fuel-skip' }))
    ] });
  };

  EW.screen('pay-arrived', {
    area: 'funds',
    layout: 'gate',
    local: { copied: false },
    states: {
      'pay-arrived.await-seller': {},
      'pay-arrived.await-stage': {},
      'pay-arrived.opened': {},
      'pay-arrived.over': {},
      'pay-arrived.told': {},
      'pay-arrived.not-told': {},
      'pay-arrived.next-ship': {},
      'pay-arrived.next-digital': {},
      'pay-arrived.going-back': {},
      'pay-arrived.back-refused': {},
      'pay-arrived.no-back': {},
      'pay-arrived.stage-off': {},
      'pay-arrived.lapsed-paid': {},
      'pay-arrived.revoked-paid': {},
      'pay-arrived.unread': {}
    },
    render: function (ctx) {
      var d = ctx.d, p = d.paid, b = d.budget, r = d.gate.receipt;
      var going = !!(d.back && d.back.going);
      var takeBack = b.form === 'stageOff' || b.form === 'lapsed';

      var banner = null;
      if (d.watch.state === 'unread') {
        banner = ui.banner({ tone: 'bad', head: t('SetReadFailedNow', d.watch.why), keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'refresh' })] });
      } else if (d.backRefused) {
        banner = ui.banner({ tone: 'warn', head: t('PhonePlBackRefused'), next: t('WFundsBackStay') });
      } else if (r.state === 'fail') {
        banner = ui.banner({
          tone: 'warn', head: t('WFundsRcpFail'),
          keys: [
            ui.key({ small: true, label: t('WFundsRcpRetry'), step: 'receipt-hand' }),
            ui.key({
              small: true, icon: d.copied ? 'check' : 'copy', label: t(d.copied ? 'SaidCopied' : 'PlCopyReceipt'),
              onclick: function () { copyText(r.text, function (sure) { if (sure) { d.copied = true; ctx.redraw(); } }); }
            })
          ]
        });
      } else if (d.watch.arrived === 'over' && d.watch.over) {
        banner = ui.banner({ tone: 'note', head: t('WFundsOver', d.watch.over.shown) });
      }

      var goOrder = { label: p.goOrder.label, step: 'pay-leave' };
      var main, below = [];
      if (b.form === 'stageOff') main = ui.key({ label: t('BoActCancelRefund'), step: 'pay-take-back', args: { to: 'cancel' } });
      else if (b.form === 'lapsed') main = ui.key({ label: t('BoActExpire'), step: 'pay-take-back', args: { to: 'expire' } });
      else if (d.back) main = ui.key({ kind: 'main', label: d.back.key, step: 'pl-back', busy: going });
      else {
        main = ui.key({ kind: 'main', label: goOrder.label, step: goOrder.step });
        below.push(ui.link({ label: t('WizFinish'), step: 'page', args: { to: 'home' } }));
      }
      if (takeBack || d.back) below.push(ui.link(goOrder));

      var due = null;
      var facts = b.facts.filter(function (f) { if (f.due) due = f.due; return f.v !== d.head.amount && !f.due; }).map(function (f) {
        return f.addr ? { k: f.k, v: ui.addr(f.v, { copy: false }), stack: true } : f;
      });
      if (r.state !== 'fail') {
        facts.push({ k: t('PlCompanyReceipt'), v: r.state === 'busy' ? ui.busy(receiptWord(r.state)) : receiptWord(r.state) });
      }

      var good = p.line.tone === 'ok';
      /* What the visitor still has to do comes first. */
      var fuel = d.fuel, fuelFirst = !!fuel && !takeBack && !going && (fuel.state === 'due' || fuel.state === 'left');

      var lines = going ? [d.back.going] : d.long ? [p.line.text]
        : good && due ? [t('WFundsPair', t('SetOpenWindow'), t('WFundsDot', due.at, ui.leftWords(due.left))), t('WFundsLapseBack')] : [b.sub];
      var out = [
        payHead({
          mark: good ? 'ok' : 'failed', title: d.head.title, chain: d.basics.chain, amount: d.head.amount,
          status: { text: d.long ? d.head.say : p.line.text, tone: good ? 'ok' : 'warn' }, lines: lines
        }),
        banner,
        fuelFirst ? EW.parts.fuelCard(fuel, d.basics.chain) : null,
        ui.kvs(facts)
      ];
      if (!takeBack && !going && !fuelFirst) out.push(EW.parts.fuelCard(fuel, d.basics.chain));

      if (!takeBack) {
        if (d.ship === true) out.push(ui.list([ui.row({ icon: 'pin', title: t('ShipOne'), sub: t('WFundsNextShip'), value: d.shipLabel })]));
        if (d.ship === false) out.push(ui.list([ui.row({ icon: 'messages', title: t('WFundsNextDigital') })]));
      }

      if (p.stop === 'awaitSeller') {
        out.push(ui.card({ body: ui.box({ gap: 3 },
          ui.hint(t('WFundsEscrow'), { icon: 'lock' }),
          ui.hint(t('WFundsCancelBefore'), { icon: 'clock' }),
          ui.hint(t('WFundsLostKey', ui.short(d.basics.refundTo)), { icon: 'key' })) }));
      }

      if (b.cancel && !going && !takeBack) out.push(ui.list([ui.row({ title: b.cancel.label, sub: b.cancel.why, danger: true, step: 'pay-take-back', args: { to: 'cancel' } })]));
      out.push(ui.dock({ keys: [main], below: ui.box({ dir: 'row', gap: 4, justify: 'middle', wrap: true }, below) }));
      return out;
    }
  });

  EW.screen('pay-return', {
    area: 'funds',
    layout: 'bare',
    back: 'pay-arrived',
    states: {
      'pay-return.reading': {},
      'pay-return.paid': {},
      'pay-return.opened': {},
      'pay-return.part': {},
      'pay-return.none': {},
      'pay-return.unchecked': {},
      'pay-return.ended': {},
      'pay-return.tab-done': {},
      'pay-return.rest': {}
    },
    render: function (ctx) {
      var d = ctx.d, o = d.reply.orders[0];
      var top = ui.box({ dir: 'row', justify: 'middle' }, ui.brand());
      var chain = d.chain;
      if (ctx.is('reading')) return [top, payHead({ title: o.title, chain: chain, amount: o.price + ' USDC', status: { text: t('WFundsRetReading'), tone: 'grey', live: true } })];

      var orderAt = ctx.is('opened') ? 'order.await-delivery'
        : ctx.is('ended') ? (d.cause === 4 ? 'order.cancelled' : 'order.expired') : 'order.wait-open';
      var main = null, order = true, bar = null;
      var seen = t('WFundsPaidSeen', o.got);
      var head, sub = null, tone = 'ok';
      if (ctx.is('paid')) { head = t('WFundsStPaid'); sub = seen; }
      else if (ctx.is('opened')) {
        head = t('WFundsStOpened'); sub = seen;

        if (o.stages && o.stage < o.stages && !ctx.args.status) main = ui.key({ kind: 'main', label: t('WFundsPayNext', o.stage + 1), go: 'pay-address.wait', goArgs: { stage: o.stage + 1 } });
      }
      else if (ctx.is('part')) {
        head = t('WFundsStNone'); tone = 'pending'; order = false;
        sub = t('WFundsPayPart', o.got, (Number(o.price) - Number(o.got)).toFixed(2));
        bar = ui.progress(100 * Number(o.got) / Number(o.price), sub, { name: 'return:' + o.order });
        main = ui.key({ kind: 'main', label: t('PlAgainPay'), go: 'pay-address.part' });
      }
      else if (ctx.is('none')) { head = t('WFundsStNone'); sub = t('WFundsPaidNot'); tone = 'pending'; order = false; main = ui.key({ kind: 'main', label: t('PlAgainPay'), go: 'pay-resume' }); }
      else if (ctx.is('unchecked')) { head = t('WFundsStPaid'); sub = t('WFundsUnchecked'); tone = 'pending'; main = ui.key({ kind: 'main', label: t('FlowRetry'), step: 'refresh' }); }
      else if (ctx.is('ended')) { head = t(d.cause === 4 ? 'WFundsCauseCancelled' : 'WFundsCauseExpired'); tone = 'pending'; }
      else if (ctx.is('tab-done')) { head = t('WFundsTabDone'); order = false; }
      else { head = t('WFundsStPaid'); sub = seen; main = ui.key({ kind: 'main', label: t('WFundsPayRest', d.rest), go: 'pay-batch.k-of-n' }); }

      var told = ctx.is('paid', 'opened', 'rest');
      var dock = null;
      if (main) dock = ui.dock({ keys: [main], below: order ? ui.box({ dir: 'row', justify: 'middle' }, ui.link({ label: t('HomeGoOrder'), go: orderAt })) : null });
      else if (order) dock = ui.dock({ keys: [ui.key({ kind: ctx.is('ended') ? 'plain' : 'main', label: t('HomeGoOrder'), go: orderAt })] });

      if (ctx.is('tab-done')) return [top, ui.result({ tone: tone, head: head })];
      return [
        top,
        payHead({
          mark: tone, title: o.title, chain: chain, amount: o.price + ' USDC',
          status: { text: head, tone: tone === 'ok' ? 'ok' : 'grey' }, lines: [sub, told ? receiptWord('told') : null], body: bar
        }),
        dock
      ];
    }
  });

  EW.screen('pay-resume', {
    area: 'funds',
    layout: 'flow',
    title: function () { return ''; },
    cancel: { go: 'orders' },
    states: {
      'pay-resume.again': { cancel: { step: 'pay-leave' } },
      'pay-resume.need-save': { cancel: { step: 'pay-leave' } },
      'pay-resume.need-receipt': { cancel: { step: 'pay-leave' } },
      'pay-resume.paid': { cancel: { step: 'pay-leave' } },
      'pay-resume.gone': {},
      'pay-resume.none': {}
    },
    render: function (ctx) {
      var d = ctx.d;
      if (ctx.is('none')) {
        return [ui.loading(), ui.dock({ keys: [ui.key({ kind: 'text', label: t('WizardNext'), step: 'pl-fresh' })] })];
      }
      var one = d.order ? payHead({
        mark: ctx.is('paid') ? 'ok' : null, title: d.order.title, sub: d.order.number.indexOf(d.order.chain) === 0 ? d.order.number : t('WFundsDot', d.order.number, d.order.chain), amount: d.order.amount,
        status: ctx.is('gone') ? null : { text: d.order.say, tone: d.order.shade }
      }) : null;
      if (ctx.is('gone')) {
        return [one, ui.banner({ tone: 'bad', head: t('WFundsKeyNotHere') }), ui.dock({ keys: [ui.key({ kind: 'main', label: t('PinRecoverTitle'), go: 'restore' })] })];
      }
      if (ctx.is('paid')) {
        return [one, ui.dock({ keys: [ui.key({ kind: 'main', label: t('HomeGoOrder'), step: 'pay-leave' })] })];
      }
      if (ctx.is('need-save')) {
        return [one, ui.banner({ tone: 'warn', head: d.again.head, next: t('WFundsSaveLead') }), ui.dock({ keys: [ui.key({ kind: 'main', label: t('WFundsSaveTitle'), step: 'bo-open' })] })];
      }
      if (ctx.is('need-receipt')) {
        return [one, ui.banner({ tone: 'warn', head: d.again.head, next: t('WFundsGate') }), ui.dock({ keys: [ui.key({ kind: 'main', label: t('WFundsHandTitle'), step: 'bo-open' })] })];
      }
      return [
        one, ui.banner({ tone: 'info', head: d.again.head }),
        ui.dock({ keys: [ui.key({ kind: 'main', label: t('PlAgainPay'), step: 'bo-open' })], below: ui.box({ dir: 'row', justify: 'middle' }, ui.link({ label: t('PlAgainFresh'), step: 'pl-fresh' })) })
      ];
    }
  });
})(window.EW);
