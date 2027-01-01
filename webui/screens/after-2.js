(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  var A = EW.after;
  var pair = A.pair;

  EW.screen('refund', {
    area: 'after',
    layout: 'sheet',
    over: 'order.await-confirm',
    back: 'order',
    title: 'BoActDispute',
    states: {
      'refund.review': {},
      'refund.loading': {},
      'refund.read-fail': {},
      'refund.lf-pay': {},
      'refund.lf-waiting': {},
      'refund.lf-arrived': {},
      'refund.lf-from-key': {},
      'refund.lf-short': {},
      'refund.sending-fee': { locked: true },
      'refund.sending-apply': { locked: true },
      'refund.done': { over: 'order.disputed' },
      'refund.window-passed': { over: 'order.confirm-passed' },
      'refund.handed': { over: 'order.confirm-handed' },
      'refund.revert': {}
    },
    render: function (ctx) {
      var d = ctx.d, r = d.refund;
      var head = d.act.head;
      if (ctx.is('done')) return A.done(d.act, { keys: ui.key({ label: t('BoTabDispute'), go: 'dispute-tab.open' }) });
      if (ctx.is('handed')) return A.refused(t('WAfterHandedNoRefund'), null, { note: true, icon: 'check' });
      if (ctx.is('window-passed')) {
        return [
          ui.result({ tone: 'failed', head: t('ErrEDISPUTEWINDOW'), sub: t('ErrEDISPUTEWINDOWNext'), extra: ui.kvs([[t('BoApplyBy'), ui.due(d.deadline)]]) }),
          A.keys({ close: true, main: ui.key({ kind: 'main', icon: 'sync', label: t('LeftRefresh'), step: 'refresh' }) })
        ];
      }
      if (ctx.is('sending-fee', 'sending-apply')) {
        var first = ctx.is('sending-fee');
        return A.running(d.act, {
          label: t('BoActDispute'),
          steps: [{ word: t('BoLf'), state: first ? 'run' : 'done', sub: r.lf.lf.shown }, { word: t('DoingDispute'), state: first ? 'wait' : 'run' }]
        });
      }
      if (!r) {
        return [
          A.hero(head),
          ui.kvs(['BoLf', 'PlCands', 'BoRulingRange', 'BoLapse'].map(function (k) { return [t(k), ui.busy(t('OrdersWordReading'))]; })),
          A.keys({ main: ui.key({ kind: 'main', label: t('BoActDispute'), disabled: true, why: t('OrdersWordReading'), whyElsewhere: true }) })
        ];
      }
      if (r.said) return A.stuck(d.act, { tone: 'bad', said: r.said.head, next: r.said.next, detail: r.said.detail, keys: ui.key({ label: t('FlowRetry'), step: 'bo-refund-open' }) });

      var lf = r.lf, owing = lf.state === 'pay' || lf.state === 'waiting' || lf.state === 'short';
      var blocked = function () { return ui.key({ kind: 'main', label: r.send, disabled: true, why: t('ErrEP6SHORTNext'), whyElsewhere: true }); };

      if (lf.open) {
        var waiting = lf.state === 'waiting';
        return [
          A.hero({ label: t('BoNeed'), amount: lf.need, status: waiting ? { text: t('WAfterLfWait'), tone: 'blue', live: true } : null, lines: [t('WAfterLfAny'), head.lines[1]] }),
          A.bar({ name: 'lf', label: t('BoLf'), pct: A.num(lf.stray) / A.num(lf.lf) * 100, left: pair(t('BoStray'), lf.stray.shown), right: pair(t('BoLf'), lf.lf.shown) })
        ].concat(A.payIn({ uri: lf.uri, code: lf.code, address: lf.contract, label: t('WAfterLfPay'), reread: 'lf-read', live: waiting }), [
          A.keys({ note: t('ErrEP6SHORTNext'), main: blocked() })
        ]);
      }

      var lfCell = lf.state === 'from-key' ? t('BoLfNow', lf.lf.shown)
        : (owing ? ui.text(t('AheadGap', lf.need.shown), { tone: 'warn', strong: true }) : ui.box({ dir: 'row', gap: 1, align: 'center' }, EW.icon('check', 16), ui.text(lf.lf.shown)));
      return [
        A.hero(head),
        ctx.is('revert') ? ui.banner({ tone: 'bad', head: t('ErrEVDOWN'), next: t('SaidNext'), detail: d.raw, detailTitle: t('U3RawError') }) : null,
        lf.state === 'short' ? ui.banner({ tone: 'bad', head: t('ErrEP6SHORT'), next: t('ErrEP6SHORTNext') }) : null,
        ui.kvs([[t('BoLf'), lfCell]].concat(r.rows, A.feeRows(d.feeGate))),
        owing ? ui.list([ui.row({ icon: 'wallet', title: t('WAfterLfPay'), sub: t('WAfterLfAny'), step: 'lf-read' })]) : null,
        ui.fold({ body: A.lines(r.raw) })
      ].concat(A.feeSeg(d.feeGate), [
        A.keys({
          note: owing ? (lf.state === 'short' ? null : t('ErrEP6SHORTNext')) : t('WAfterApplyLapse'),
          main: owing ? blocked() : A.mainKey(d.act, { fee: d.feeGate, label: ctx.is('revert') ? t('FlowRetry') : r.send })
        })
      ]);
    }
  });

  EW.screen('settle', {
    area: 'after',
    layout: 'sheet',
    over: 'order.offer',
    back: 'order',
    title: 'BoActSettle',
    local: { link: '', copied: false },
    states: {
      'settle.read': {},
      'settle.entry-offer': {},
      'settle.scanning': {},
      'settle.scan-none': {},
      'settle.link-bad': {},
      'settle.unposted': {},
      'settle.retired': {},
      'settle.propose': {},
      'settle.review': {},
      'settle.review-disputed': { over: 'order.disputed' },
      'settle.lapsed': {},
      'settle.signing': { locked: true },
      'settle.signed': {},
      'settle.call': {},
      'settle.done': { over: 'order.settled' }
    },
    render: function (ctx) {
      var d = ctx.d, o = d.order, s = d.settle;
      if (ctx.is('done')) return A.done(d.act);
      if (d.hand) return A.sigSheet(ctx, { head: d.act.head, sig: d.hand.sig, how: d.hand.how, wait: t('WAfterSettleWait'), below: ui.link({ label: t('ToastClose'), back: true }) });

      if (ctx.is('entry-offer')) return [ui.loading(A.join(t('BoOfferHere'), t('OrdersWordReading'))), A.keys({})];

      if (!s.rows) {
        var scanning = ctx.is('scanning');
        var paste = function () {
          var fail = function () { EW.toast({ tone: 'bad', head: t('WAfterPasteFail') }); };
          try {
            navigator.clipboard.readText().then(function (v) { d.link = String(v || '').trim(); ctx.redraw(); }, fail);
          } catch (e) { fail(); }
        };

        var proposeRow = ui.row({ icon: 'messages', title: t('WAfterSettlePropose'), go: 'chat' });
        var scanRow = scanning
          ? ui.row({ icon: 'search', title: t('BoOffersScan'), sub: t('OrdersWordReading'), trail: ui.spinner(18) })
          : ui.row({ icon: 'search', title: t('BoOffersScan'), step: 'bo-offers-scan' });
        return [
          ctx.is('scan-none') ? ui.banner({ tone: 'note', head: t('BoSettleNone') }) : null,
          ctx.is('unposted') ? ui.banner({ tone: 'bad', head: t('ErrEP6SETTLEUNPOSTED'), next: t('ErrEP6SETTLEUNPOSTEDNext') }) : null,
          ctx.is('retired') ? ui.banner({ tone: 'bad', head: t('ErrEP3OFFERRETIRED'), next: t('ErrEP3OFFERRETIREDNext') }) : null,
          ui.list(ctx.is('propose') ? [proposeRow, scanRow] : [scanRow, proposeRow]),
          ui.box({ gap: 2 },
            ui.field({
              label: t('WAfterSettleLink'), mono: true, placeholder: 'eravon://open?e=…', value: d.link, disabled: scanning,
              error: ctx.is('link-bad') ? t('BoSettleLinkBad') : null,
              oninput: function (v) { d.link = v; }
            }),
            ui.box({ dir: 'row', justify: 'tail' }, ui.key({ small: true, label: t('OrdersPaste'), onclick: paste, disabled: scanning, quiet: true }))),
          A.keys({ main: ui.key({ label: t('BoOfferRead'), step: 'bo-offer', args: function () { return { link: d.link }; }, disabled: scanning, quiet: true }) })
        ];
      }

      var signing = ctx.is('signing'), off = !!s.lapsed;
      var out = [
        A.hero(off ? { label: t('OrdersAmount'), amount: o.amount, status: { text: t('ErrEP6SETTLEEXPIRED'), tone: 'warn' }, lines: [t('ErrEP6SETTLEEXPIREDNext')] } : d.act.head),
        ui.kvs([[t('PlTitle'), o.name]].concat(A.rest(s.rows, off ? [] : ['BoBuyerBps']), d.call ? A.feeRows(d.feeGate) : []))
      ];
      var after = s.after.map(function (x) { return { say: x.say, warn: x.shade === 'warn' }; });
      if (d.call) {
        return out.concat(A.feeSeg(d.feeGate), [
          A.keys({ note: after, main: A.mainKey(d.act, { fee: d.feeGate, label: t('BoSettleCall') }) })
        ]);
      }

      out.push(A.keys({
        busy: signing, note: after,
        main: ui.key({ kind: 'main', label: t('BoSettleSign'), step: 'bo-settle-hand', busy: signing, disabled: off, why: off ? s.lapsed : null, whyElsewhere: true }),
        below: ui.box({ dir: 'row', justify: 'middle' }, ui.key({ kind: 'text', small: true, label: t('BoSettleCall'), step: 'fee-read', disabled: off || signing, quiet: true, why: off ? s.lapsed : null, whyElsewhere: true }))
      }));
      return out;
    }
  });
  A.splitOf = function (split, pct) {
    return ui.split({ a: { label: split[0][0], value: split[0][1] }, b: { label: split[1][0], value: split[1][1] }, share: parseFloat(pct) });
  };

  EW.screen('outcome', {
    area: 'after',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    title: 'OrdersResult',
    states: {
      'outcome.completed': {},
      'outcome.refunded': {},
      'outcome.settled': {},
      'outcome.ruled': {},
      'outcome.lapsed': {},
      'outcome.split-later': {}
    },
    render: function (ctx) {
      var d = ctx.d, o = d.order, c = d.card, split = d.fee.split;
      return [
        ui.hero({ center: true, title: o.name, amount: o.amount, status: { text: c.say, tone: c.shade }, lines: [c.done ? pair(t('PlToBuyer'), c.share) : o.number] }),

        c.done ? A.splitOf(split, c.share) : null,
        ui.group({ title: t('OrdersEvClosed'), body: ui.kvs(c.done ? split.slice(2) : split.map(function (r) { return [r[0], ui.text(r[1], { size: 'sub', tone: 'dim' })]; })) }),
        ui.group({ title: t('BoTabFee'), body: ui.kvs(d.fee.rows) }),
        c.done ? ui.dock({ keys: [ui.key({ icon: 'download', label: t('IdExportGroup'), go: 'export' })] }) : null
      ];
    }
  });

  EW.screen('advance', {
    area: 'after',
    layout: 'sheet',
    over: 'order.await-redraw',
    back: 'order',
    title: 'BoActAdvance',
    states: {
      'advance.review': {},
      'advance.delivery-overdue': { over: 'order.delivery-overdue' },
      'advance.accept-overdue': { over: 'order.accept-overdue' },
      'advance.confirm-passed': { over: 'order.confirm-passed' },
      'advance.judge-overdue': { over: 'order.judge-overdue' },
      'advance.done': { over: 'order.lapsed' }
    },
    render: function (ctx) {
      var d = ctx.d, o = d.order;
      if (ctx.is('done')) return A.done(d.act);

      var rows = d.timeout.rows, both = A.num(A.cell(rows, 'OrdersSplitBuyer')) && A.num(A.cell(rows, 'OrdersSplitSeller'));
      var gone = ['PlTitle', 'SetZkState'].concat(both ? ['OrdersSplitBuyer', 'OrdersSplitSeller'] : (A.num(A.cell(rows, 'OrdersSplitBuyer')) ? ['OrdersSplitBuyer'] : ['OrdersSplitSeller']));
      return [
        A.hero(d.act.head),
        ui.kvs([[t('OrdersAmount'), o.amount.shown]].concat(A.rest(rows, gone), A.feeRows(d.feeGate)))
      ].concat(A.feeSeg(d.feeGate), [
        A.keys({ note: [t('WAfterAnyoneMay'), t('WAfterAdvanceFinal')], main: A.mainKey(d.act, { fee: d.feeGate, label: d.timeout.send }) })
      ]);
    }
  });

  EW.screen('sweep', {
    area: 'after',
    layout: 'sheet',
    over: 'order.completed',
    back: 'order',
    title: 'BoActSweep',
    states: {
      'sweep.rows': {},
      'sweep.reading': {},
      'sweep.nothing': {},
      'sweep.unread-some': {},
      'sweep.read-fail': {},
      'sweep.done': {}
    },
    render: function (ctx) {
      var d = ctx.d, s = d.sweep, fg = d.feeGate;
      if (ctx.is('done')) return A.done(d.act);
      if (s.said) return A.refused(s.said.head, s.said.next, { detail: s.said.detail, keys: [ui.key({ label: t('FlowRetry'), step: 'bo-owed' })] });
      if (s.reading) return [ui.loading(s.reading), A.keys({ close: true })];
      if (s.nothing) return A.refused(s.nothing, null, { note: true, icon: 'wallet' });
      var tail = [s.unread ? ui.banner({ tone: 'note', head: s.unread, keys: s.rereads ? [ui.key({ small: true, icon: 'sync', label: s.reread, step: 'bo-owed' })] : null }) : null];

      if (s.rows.length === 1) {
        return [A.hero(d.act.head, { amount: s.rows[0].amount })].concat(tail, [ui.kvs([[t('BoRefundTo'), ui.addr(d.order.payout, { copy: false }), { stack: true }]].concat(A.feeRows(fg)))], A.feeSeg(fg), [
          A.keys({ main: A.mainKey(d.act, { fee: fg, args: { token: s.rows[0].token } }) })
        ]);
      }
      var short = fg.state !== 'enough';
      return [ui.list(s.rows.map(function (r) {
        return ui.row({
          lead: ui.coin(r.token), title: r.token, value: ui.amount(r.amount, { small: true }),
          trail: ui.key({ small: true, kind: 'main', label: t('BoActSweep'), step: 'bo-sweep', args: { token: r.token }, disabled: short, why: short ? t('AheadStepTitle') : null, whyElsewhere: true })
        });
      }))].concat(tail, A.feeRows(fg).length ? [ui.kvs(A.feeRows(fg))] : [], A.feeSeg(fg), [A.keys({ close: true })]);
    }
  });
})(window.EW);
