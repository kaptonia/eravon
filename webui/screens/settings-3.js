(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  function red(text) { return ui.text(text, { tag: 'span', tone: 'bad' }); }

  EW.screen('key-balance', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    title: 'WSetKeyBalance',
    states: {
      'key-balance.ok': {},
      'key-balance.loading': {},
      'key-balance.unread-chain': {},
      'key-balance.unread-all': {},
      'key-balance.differ': {},
      'key-balance.empty': {}
    },
    render: function (ctx) {
      var w = ctx.d.shown;

      var head = ui.hero({
        lead: ui.tile({ icon: 'key' }, true), title: t('WlCurrent'),
        tag: ui.key({ small: true, icon: 'qr', label: t('WlReceive'), go: 'key-receive.normal' }),
        body: ui.kvs([[t('Address'), ui.addr(w.receive.address), { stack: true }]])
      });

      var foot = ui.box({ gap: 3 },
        ui.list([ui.row({ icon: 'external', title: t('WSetMoveApp'), go: 'set-move-app' })]),
        ui.hint(t('WSetBalanceFoot'), { icon: 'info' }));
      if (w.state === 'loading') return [head, ui.skeleton({ rows: 4 }), foot];

      var allUnread = w.chains.length > 0 && w.chains.every(function (c) { return c.unread && !c.differ; });
      if (allUnread) {
        return [
          head,
          ui.banner({ tone: 'bad', head: t('WSetUnreadWhy', t('WlUnread'), w.chains[0].unread), keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'refresh' })] }),
          foot
        ];
      }

      function coinRow(name, have) {
        return ui.row({ lead: ui.coin(name), title: name, value: ui.amount(have + ' ' + name, { small: true }) });
      }
      var empty = true, retry = false;
      var cards = w.chains.map(function (c) {
        if (c.unread) {
          retry = true;
          return ui.group({
            title: c.name, action: ui.key({ small: true, kind: 'text', label: t('FlowRetry'), step: 'refresh' }),
            rows: [ui.row({ title: ui.live(red(c.differ ? c.unread : t('WSetUnreadWhy', t('WlUnread'), c.unread)), { tone: 'bad', still: true }) })]
          });
        }
        if (Number(c.native.have) > 0) empty = false;
        c.coins.forEach(function (k) { if (Number(k.have) > 0) empty = false; });
        return ui.group({ title: c.name, rows: [coinRow(c.nativeName, c.native.have)].concat(c.coins.map(function (k) { return coinRow(k.name, k.have); })) });
      });
      return [head, empty && !retry ? ui.hint(t('WSetBalanceEmptyNote'), { icon: 'info' }) : null, cards, foot];
    }
  });

  EW.screen('key-receive', {
    area: 'settings',
    layout: 'sheet',
    tab: 'settings',
    over: 'key-balance',
    back: 'key-balance',
    title: 'WlReceive',
    does: { 'wl-copy': { run: function (a) { EW.copy(a.address, null, t('SaidCopiedAddress')); } } },
    states: {
      'key-receive.normal': {}
    },
    render: function (ctx) {
      var r = ctx.d.shown.receive;
      return [
        ui.qr({ code: r.code, label: t('PhoneSameAddress', r.chains) }),
        ui.addr(r.address, { big: true, block: true, copy: false }),
        ui.foot({ keys: [ui.key({ kind: 'main', icon: 'copy', label: t('IdDoCopy'), step: 'wl-copy', args: { address: r.address } })] })
      ];
    }
  });

  EW.screen('fee-usdc', {
    area: 'settings',
    layout: 'page',
    tab: 'orders',
    back: 'fee-gate',
    sel: function () { var o = EW.host.pages.order; return o && o.open ? 'order:' + o.open.head.number : null; },
    title: 'AheadSwitch',
    local: { cell: null },
    arrive: function (d, state, was) { if (was && was !== state) d.cell = null; },
    states: {
      'fee-usdc.no-usdc': {},
      'fee-usdc.usdc-waiting': {},
      'fee-usdc.reading': {},
      'fee-usdc.ready': {},
      'fee-usdc.under': {},
      'fee-usdc.small': {},
      'fee-usdc.gap': {},
      'fee-usdc.low': {},
      'fee-usdc.fee-over': {},
      'fee-usdc.down': {},
      'fee-usdc.refused': {},
      'fee-usdc.check': {},
      'fee-usdc.permit': {},
      'fee-usdc.code': {},
      'fee-usdc.in-flight': {},
      'fee-usdc.signing': {},
      'fee-usdc.moved': {},
      'fee-usdc.uid': {},
      'fee-usdc.swapping': {},
      'fee-usdc.unsubmitted': {},
      'fee-usdc.unconfirmed': {},
      'fee-usdc.swapped': {},
      'fee-usdc.expired': {},
      'fee-usdc.left': {},
      'fee-usdc.unsupported': {}
    },
    render: function (ctx) {
      var d = ctx.d;
      var fg = d.fee, sg = fg.stepGas, a = sg.ahead;
      var back = ui.key({ label: t('ModeBack'), back: true });
      if (!fg.usdc.supported) return ui.empty({ icon: 'wallet', text: t('AheadNoChain', fg.chainName), key: back });

      var said = fg.said ? ui.banner({ tone: ctx.is('left', 'in-flight') ? 'warn' : 'bad', head: fg.said.head, next: fg.said.next, detail: fg.said.detail, detailTitle: t('U3RawError') }) : null;

      if (ctx.is('no-usdc', 'usdc-waiting')) {
        return [
          ui.hero({ center: true, title: t('WSetUsdcFirst'), amount: fg.usdc.gap, lines: [fg.chainName] }),
          ui.card({ body: [
            ctx.is('usdc-waiting') ? ui.box({ dir: 'row', justify: 'middle' }, ui.live(t('WSetFeeWaiting'))) : null,
            ui.qr({ code: fg.usdc.code, label: t('WSetFeeSendOn', fg.chainName, fg.usdc.gap), live: ctx.is('usdc-waiting') }),
            ui.addr(fg.key, { big: true, block: true, copy: false, label: t('Address') }),
            ui.key({ wide: true, icon: 'copy', label: t('IdDoCopy'), onclick: function () { EW.copy(fg.key); } })
          ] }),
          ui.kvs([
            [t('SetNetwork'), fg.chainName, { copy: true }],
            [t('OrdersAmount'), fg.usdc.gap, { copy: fg.usdc.gap.split(' ')[0] }],
            [t('AheadStepTitle'), sg.say]
          ]),
          ui.dock({
            keys: [ui.key({ kind: 'main', icon: 'external', label: t('BoOpenInWallet'), step: 'url-open', args: { url: fg.usdc.uri } })],
            below: ui.box({ dir: 'row', justify: 'middle' }, ui.link({ label: t('ModeBack'), back: true }))
          })
        ];
      }

      var until = fg.order ? [[t('BoExpiry'), fg.order.until]] : [];
      function valueOf(label) { return a ? a.rows.filter(function (r) { return r.label === label; }).map(function (r) { return r.value; })[0] : null; }

      function head() {
        return ui.hero({ center: true, title: t('AheadSell'), amount: valueOf(t('AheadSell')),
          lines: [a ? t('WSetDot', t('WlMinGet'), valueOf(t('WlMinGet'))) : null, t('WSetDot', fg.chainName, t('GlVia'))] });
      }

      function rows(extra) {
        return ui.kvs([[t('AheadStepTitle'), sg.say]].concat(a ? [[t('GlServiceFee'), valueOf(t('GlServiceFee'))]] : [], extra || []));
      }

      function track(at) {
        return ui.card({ body: ui.steps([t('BundleSigning'), t('AheadSwapping'), t('AheadGoing')].map(function (word, i) {
          return { word: word, state: i < at ? 'done' : (i === at ? 'run' : 'wait') };
        })) });
      }
      function close() { return ui.key({ label: t('ToastClose'), step: 'tg-close' }); }

      if (ctx.is('signing')) return [head(), track(0), ui.dock({ note: t('GlFoot'), keys: [ui.key({ kind: 'main', label: t('AheadStepGo'), busy: true })] })];
      if (ctx.is('swapping')) return [head(), track(1), ui.dock({ note: fg.order ? t('WSetDot', t('BoExpiry'), fg.order.until) : null, keys: [close()] })];

      if (ctx.is('swapped')) return [head(), track(2)];
      if (ctx.is('expired')) {
        return [ui.result({ tone: 'failed', head: fg.said.head, sub: fg.said.next }), ui.dock({ keys: [back, ui.key({ kind: 'main', label: t('FlowRetry'), step: 'tg-gas' })] })];
      }
      if (ctx.is('left')) {
        return [head(), said, rows(until), ui.dock({ keys: [ui.key({ label: t('WizFinish'), back: true })] })];
      }

      if (ctx.is('unsubmitted')) {
        return [head(), ui.banner({ tone: 'warn', head: t('GlUnsubmitted') }), rows(until), ui.dock({ keys: [close(), ui.key({ kind: 'main', label: t('GlResubmit'), step: 'tg-go' })] })];
      }
      if (ctx.is('unconfirmed')) {
        return [head(), ui.banner({ tone: 'info', head: t('WSetGlUnconfirmed') }), rows(until), ui.dock({ keys: [close(), ui.key({ kind: 'main', icon: 'sync', label: t('NavRefresh'), step: 'refresh' })] })];
      }
      if (ctx.is('in-flight')) {
        return [head(), said, rows(until),
          ui.dock({ keys: [back, ui.key({ label: t('ToastDetail'), go: 'fee-usdc.swapping' })] })];
      }

      var fatal = ctx.is('check', 'permit', 'code', 'uid');
      var retry = ctx.is('low', 'fee-over', 'down', 'refused');
      var out = [head(), said];
      if (a) {
        out.push(rows());
        var cell = ui.field({ label: t('AheadCell'), type: 'number', value: d.cell !== null ? d.cell : a.cell, error: a.why,
          disabled: sg.reading || fatal, oninput: function (v) { d.cell = v; } });

        cell.input.addEventListener('change', function () {
          if (d.cell === null || String(d.cell) === String(a.cell)) return;
          sg.reading = true; sg.ready = false;
          ctx.redraw();
          ctx.step('tg-gas', { eth: d.cell });
        });
        out.push(ui.card({ body: cell }));
      } else if (sg.reading) {
        out.push(ui.skeleton({ rows: 2, dots: false, label: t('MsgEvFeeReading') }));
      }
      if (a) out.push(ui.box({ gap: 2 }, a.notes.map(function (n) { return ui.hint(n, { icon: 'info' }); })));
      var main;
      if (fatal) main = null;
      else if (retry) main = ui.key({ kind: 'main', label: t('FlowRetry'), step: 'tg-gas' });
      else main = ui.key({ kind: 'main', label: t('AheadStepGo'), step: 'tg-go', disabled: !sg.ready, why: (a && a.why) || t('MsgEvFeeReading'), whyElsewhere: true });
      if (fatal || retry) out.push(ui.dock({ keys: [back, main] }));
      else out.push(ui.dock({
        note: sg.reading ? ui.busy(t('MsgEvFeeReading')) : t('GlFoot'), keys: [main],
        below: ui.box({ dir: 'row', justify: 'middle' }, ui.link({ label: t('ModeBack'), back: true }))
      }));
      return out;
    }
  });
})(window.EW);
