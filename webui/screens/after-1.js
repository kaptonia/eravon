(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t, util = EW.util;
  var A = EW.after = {};
  A.join = function (a, b) { return t('WAfterJoin', a, b); };
  A.pair = function (a, b) { return t('WAfterPair', a, b); };
  A.num = function (m) { return parseFloat(m && m.shown !== undefined ? m.shown : m) || 0; };
  A.hero = function (h, more) {
    var x = Object.assign({}, h, more || {});
    var body = x.split ? ui.split(x.split) : null;
    if (x.keeps) body = ui.box({ gap: 4 }, ui.text(x.keeps, { strong: true, center: true }), body);
    return ui.hero({ center: true, sub: x.label, amount: x.amount, status: x.status, lines: util.list(x.lines).filter(Boolean), warn: x.warn, body: body });
  };
  A.dueLine = function (key, due) { return A.join(A.pair(t(key), due.at), ui.leftWords(due.left)); };
  A.txRow = function (tx) { return [t('WAfterTx'), ui.short(tx), { mono: true, copy: tx }]; };
  A.bar = function (o) {
    var bar = ui.progress(o.pct, o.label || null, { name: o.name, tone: o.tone });
    var cap = function (x) { return ui.text(x, { size: 'cap', tone: 'dim' }); };
    return ui.box({ gap: 2 }, bar, (o.left || o.right) ? ui.box({ dir: 'row', gap: 2, wrap: true, justify: 'between' }, cap(o.left), cap(o.right)) : null);
  };
  A.says = function (note) {
    var list = util.list(note).filter(Boolean);
    if (!list.length) return null;
    return ui.box({ gap: 0 }, list.map(function (x) { return ui.text(x.say || x, { tone: x.warn ? 'warn' : 'dim', center: true }); }));
  };
  /* `leave`: beside a key that takes something back, `Cancel` would read like that key. The Chinese words are apart. */
  A.keys = function (o) {
    var keys = [o.cancel || ui.key({ label: t(o.close ? 'ToastClose' : (o.leave && EW.i18n.current() !== 'zh' ? 'ModeBack' : 'CfBack')), back: true, disabled: !!o.busy, quiet: true })].concat(util.list(o.main)).filter(Boolean);
    return ui.dock({ note: A.says(o.note), keys: keys, stack: keys.some(function (k) { return A.stack(k.textContent, !!k.querySelector('.ev-ic')); }), below: o.below || null });
  };
  A.rest = function (rows, drop) {
    var gone = (drop || []).map(function (k) { return t(k); });
    return rows.filter(function (r) { return gone.indexOf(r[0]) < 0; }).map(function (r) {
      return r[2] && r[2].mono ? [r[0], ui.addr(r[1], { copy: false }), { stack: true }] : r;
    });
  };
  A.lines = function (rows) { return rows.map(function (r) { return A.pair(r[0], r[1]); }).join('\n'); };
  A.cell = function (rows, key) {
    var hit = rows.filter(function (r) { return r[0] === t(key); })[0];
    return hit ? hit[1] : null;
  };
  A.payIn = function (o) {
    return [
      ui.addr(o.address, { block: true, label: o.label }),
      o.more || null,
      ui.box({ dir: 'row', gap: 2, wrap: true, justify: 'middle' },
        ui.key({ small: true, icon: 'external', label: t('BoOpenInWallet'), step: 'url-open', args: { url: o.uri }, disabled: !!o.live, quiet: true }),
        ui.key({ small: true, icon: 'sync', label: t('LeftRefresh'), step: o.reread, disabled: !!o.live, quiet: true })),
      ui.qr({ code: o.code, label: t('BoPayScan'), live: !!o.live })
    ];
  };
  A.stack = function (labels, icon) {
    return util.list(labels).some(function (s) { return String(s).replace(/[\u2e80-\uffff]/g, '··').length + (icon ? 3 : 0) > 16; });
  };
  A.running = function (act, o) {
    return [
      A.hero(o.head || act.head),
      o.mid || null,
      ui.steps(o.steps),
      A.keys({ busy: true, note: t('WBusyLeave'), main: ui.key({ kind: 'main', label: o.label, busy: true }) })
    ];
  };
  A.txSteps = function (act) {
    return [act.paid === 'usdc' ? { word: t('AheadCell'), sub: t('GlVia'), state: 'done' } : { word: t('WlFee'), state: 'done' }, { word: act.doing, state: 'run' }];
  };
  A.done = function (act, o) {
    o = o || {};
    var h = o.head || act.head;
    return [
      A.hero(h, { label: act.kind === 'sweep' ? t('WAfterToYou') : h.label, status: { text: act.said[0], tone: 'ok' }, lines: [act.said[1]], warn: false }),
      o.half ? ui.banner({ tone: 'warn', head: o.half, detail: o.raw }) : null,
      o.mid || null,
      ui.kvs((o.rows || act.rows).filter(function (r) { return r[1] !== ''; }).concat([A.txRow(act.tx)])),
      A.keys({ close: true, main: o.keys })
    ];
  };
  function feeWords(fg) { return fg.txs > 1 ? A.join(fg.need.shown, t('BoTxs', fg.txs)) : fg.need.shown; }
  A.feeRows = function (fg) {
    if (!fg) return [];
    if (fg.state === 'reading') return [[t('WlFee'), ui.busy(t('MsgEvFeeReading'))]];
    return fg.state === 'enough' ? [[t('WlFee'), feeWords(fg)]] : [];
  };
  function wayRows(fg) {
    return ui.list([
      ui.row({ icon: 'wallet', title: t('WAfterFeeExt'), step: 'tg-gas', args: { way: 'ext' } }),
      fg.ways.indexOf('usdc') >= 0
        ? ui.row({ icon: 'sync', title: t('AheadSwitch'), sub: t('GlVia'), step: 'tg-gas', args: { way: 'usdc' } })
        : ui.row({ icon: 'sync', title: t('AheadSwitch'), disabled: true, why: t('AheadNoChain', fg.chain.name) })
    ]);
  }
  function gapBar(fg, have, tone) {
    have = have || fg.have;
    var need = A.num(fg.need);
    return A.bar({ name: 'fee-gap', label: t('WlFee'), pct: need ? A.num(have) / need * 100 : 0, tone: tone || 'warn', left: A.pair(t('BoCoinNow', fg.coin), have.shown), right: A.pair(t('WlFee'), feeWords(fg)) });
  }
  A.feeSeg = function (fg) {
    if (!fg || fg.state === 'reading' || fg.state === 'enough') return [];
    if (fg.state === 'unread') {
      return [ui.banner({ tone: 'bad', head: t('WAfterFeeUnread'), keys: [ui.key({ small: true, label: t('LeftRefresh'), step: 'fee-read' })] })];
    }
    return [
      ui.box({ gap: 3 },
        ui.box({ dir: 'row', gap: 2, wrap: true, align: 'center', justify: 'between' }, ui.text(t('AheadGap', fg.gap.shown), { strong: true }), ui.tag(t('AheadStepTitle'), 'warn')),
        gapBar(fg)),
      wayRows(fg)
    ];
  };
  A.mainKey = function (act, o) {
    var fg = o.fee;
    var off = !!fg && fg.state !== 'enough';
    return ui.key({
      kind: 'main', danger: !!o.danger, label: o.label || act.send, step: act.step, args: o.args,
      disabled: off || !!o.disabled, why: o.why || (off ? (fg.state === 'reading' ? t('MsgEvFeeReading') : t('AheadStepTitle')) : null),
      whyElsewhere: o.whyElsewhere !== undefined ? o.whyElsewhere : off
    });
  };
  A.refused = function (head, next, o) {
    o = o || {};
    return [
      o.note
        ? ui.empty({ icon: o.icon || 'info', text: head })
        : ui.result({ tone: 'failed', head: head, sub: next, extra: o.detail ? ui.box({ align: 'center' }, ui.fold({ summary: t('U3RawError'), body: o.detail })) : null }),
      ui.foot({ stack: A.stack(util.list(o.keys).map(function (k) { return k.textContent; })), keys: [ui.key({ label: t('ToastClose'), back: true })].concat(util.list(o.keys)) })
    ];
  };
  A.stuck = function (act, o) {
    return [A.hero(o.head || act.head), ui.banner({ tone: o.tone || 'warn', icon: o.icon, head: o.said, next: o.next, detail: o.detail, detailTitle: t('U3RawError') }), A.keys({ close: true, main: o.keys })];
  };
  A.sigSheet = function (ctx, o) {
    var d = ctx.d;
    return [
      A.hero(o.head, { status: { text: o.wait, tone: 'blue', live: true }, lines: [o.how], warn: false }),
      ui.addr(o.sig, { group: false, copy: false, block: true, label: t('OrdersSigHint') }),
      o.sent ? ui.banner({ tone: 'ok', head: t('BoInMessages'), keys: [ui.key({ small: true, label: t('BoTabMessages'), go: 'chat' })] }) : null,
      ui.dock({
        stack: A.stack([t('BoCopySig'), t('WAfterSendInChat')], true),
        keys: [
          ui.key({ icon: d.copied ? 'check' : 'copy', label: t('BoCopySig'), onclick: function () { EW.copy(o.sig); d.copied = true; ctx.redraw(); } }),
          o.sent ? null : ui.key({ icon: 'send', label: t('WAfterSendInChat'), step: 'msg-send' })
        ],
        below: ui.box({ dir: 'row', justify: 'middle' }, o.below)
      })
    ];
  };
  A.noPack = function () {
    return A.refused(t('ErrEP6NOPACK'), t('ErrEP6NOPACKNext'), { keys: [ui.key({ label: t('WAfterImportPack'), go: 'order-import' })] });
  };
  EW.screen('fee-gate', {
    area: 'after',
    layout: 'sheet',
    over: 'order.wait-open',
    back: 'order',
    title: function (ctx) { return ctx.d.act.title; },
    states: {
      'fee-gate.short': {},
      'fee-gate.reading': {},
      'fee-gate.enough': {},
      'fee-gate.unread': {},
      'fee-gate.ext': {},
      'fee-gate.ext-asking': {},
      'fee-gate.ext-refused': {},
      'fee-gate.ext-wrong-chain': {},
      'fee-gate.ext-account': {},
      'fee-gate.ext-waiting': {},
      'fee-gate.ext-arrived': {},
      'fee-gate.usdc': {},
      'fee-gate.usdc-need': {},
      'fee-gate.usdc-quoting': {},
      'fee-gate.usdc-ready': {},
      'fee-gate.usdc-under': {},
      'fee-gate.usdc-small': {},
      'fee-gate.usdc-refused': {},
      'fee-gate.usdc-swapping': { locked: true },
      'fee-gate.usdc-going': { locked: true },
      'fee-gate.usdc-left': {},
      'fee-gate.usdc-none-on-chain': {}
    },
    render: function (ctx) {
      var fg = ctx.d.feeGate, e = fg.ext, u = fg.usdc, act = ctx.d.act, out = [];

      var what = A.join(ctx.d.order.name, fg.chain.name);
      var gap = function (more) { return A.hero({ label: t('WAfterFeeGap'), amount: fg.gap || e.amount, lines: [what] }, more); };
      var mine = function () { return A.hero(act.head); };
      var cancel = function (off) { return ui.key({ label: t('CfBack'), step: 'tg-close', disabled: !!off, quiet: true }); };
      var go = function (o) { return ui.key(Object.assign({ kind: 'main', label: t('AheadStepGo') }, o)); };

      if (ctx.is('usdc-swapping', 'usdc-going')) {
        var got = ctx.is('usdc-going');
        return [
          A.hero({ label: t('WlMinGet'), amount: u.rows[2].value, lines: [what] }),
          ui.steps([{ word: t('AheadCell'), state: got ? 'done' : 'run', sub: t('GlVia') }, { word: act.doing, state: got ? 'run' : 'wait' }]),
          A.keys({ cancel: cancel(true), note: [t(got ? 'AheadGoing' : 'AheadSwapping'), t('WBusyLeave')], main: go({ busy: true }) })
        ];
      }

      if (fg.way === 'ext') {
        var s = e.state, arrived = s === 'arrived', waiting = s === 'waiting' || arrived || s === 'asking';
        if (arrived) out.push(A.hero({ label: t('WlFee'), amount: fg.need, status: { text: t('WAfterFeeExtArrived'), tone: 'ok' }, lines: [what] }));
        else if (s === 'waiting') out.push(gap({ amount: e.left, status: { text: t('WAfterFeeExtWaiting', e.arrived.shown), tone: 'blue', live: true } }));
        else if (s === 'asking') out.push(gap({ status: { text: t('WAfterFeeExtAsking'), tone: 'blue', live: true } }));
        else out.push(gap());
        out.push(gapBar(fg, e.have, arrived ? 'ok' : 'warn'));
        if (s === 'refused') out.push(ui.banner({ tone: 'warn', head: t('WAfterFeeExtRefused') }));
        if (s === 'account') out.push(ui.banner({ tone: 'warn', head: t('WPurseAccount'), next: t('WPurseAccountNext') }));
        if (s === 'wrong-chain') out.push(ui.banner({ tone: 'warn', head: t('WAfterFeeExtWrongChain', fg.chain.name) }));
        if (!arrived) {
          out = out.concat(A.payIn({
            uri: e.uri, code: e.code, address: e.address, label: t('WAfterFeeExtSend', s === 'waiting' ? e.left.shown : e.amount.shown), reread: 'fee-read', live: waiting,
            more: e.injected && EW.walletHere() && !waiting ? ui.key({ wide: true, icon: 'wallet', label: t(EW.band() === 'phone' ? 'WAfterFeeExtInApp' : 'WAfterFeeExtInjected'), step: 'fee-ext-ask' }) : null
          }));

          if (!waiting) out.push(ui.hint(t('WAfterFeeExchange', fg.chain.name), { icon: 'info' }));
        }
        out.push(A.keys({
          cancel: cancel(arrived),
          main: arrived ? ui.key({ kind: 'main', label: act.send, busy: true }) : ui.key({ kind: 'main', label: act.send, disabled: true, why: t('AheadGap', fg.gap.shown), whyElsewhere: true })
        }));
        return out;
      }

      if (fg.way === 'usdc') {
        var st = u.state;
        if (st === 'left') {
          return [
            mine(),
            ui.banner({ tone: 'warn', head: t('ErrEAHEADLEFT'), next: t('ErrEAHEADLEFTNext'), keys: [ui.key({ small: true, label: t('ToastDetail'), go: 'fee-usdc.left' })] }),
            ui.kvs(A.feeRows(fg)),
            A.keys({ cancel: cancel(), main: ui.key({ kind: 'main', label: act.send, step: act.step }) })
          ];
        }
        out.push(gap());
        if (st === 'refused') out.push(ui.banner({ tone: 'bad', head: t('ErrEVDOWN'), detail: u.raw, detailTitle: t('U3RawError'), keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'fee-usdc-quote' })] }));
        if (st === 'idle') {
          out.push(ui.kvs([[t('BoCoinNow', 'USDC'), u.held.shown]]));
          out.push(ui.box({ gap: 1 }, u.notes.map(function (n) { return ui.hint(n); })));
          out.push(ui.dock({
            keys: [ui.key({ label: t('AheadSwitch'), step: 'fee-usdc-quote' })],
            below: ui.box({ dir: 'row', justify: 'middle' }, ui.link({ label: t('CfBack'), step: 'tg-close' }))
          }));
          return out;
        }
        if (st === 'need') {
          out.push(ui.kvs([[t('BoCoinNow', 'USDC'), u.held.shown]]));
          out = out.concat(A.payIn({ uri: u.topUri, code: u.topCode, address: u.address, label: t('WAfterFeeUsdcNeed', u.top.shown), reread: 'fee-usdc-quote' }));
        } else if (st !== 'refused') {
          var quoting = st === 'quoting', ready = st === 'ready';
          out.push(ui.field({
            label: t('AheadCell'), type: 'number', value: u.cell, disabled: quoting,
            error: st === 'under' ? t('AheadUnder', u.under) : (st === 'small' ? t('AheadSmall', u.small) : null),
            oninput: function (v) { u.cell = v; }
          }));
          if (ready || quoting) out.push(ui.kvs(u.rows.map(function (r) { return [r.label, quoting ? ui.busy(t('OrdersWordReading')) : r.value]; })));
          out.push(ui.box({ dir: 'row', gap: 2, justify: 'between' },
            ui.key({ small: true, icon: 'sync', label: t('LeftRefresh'), step: 'tg-gas', args: function () { return { cell: u.cell }; }, disabled: quoting, quiet: true }),
            ready ? ui.link({ label: t('ToastDetail'), go: 'fee-usdc.ready' }) : null));
          if (ready || quoting) out.push(ui.box({ gap: 1 }, u.notes.map(function (n) { return ui.hint(n); })));
        }
        out.push(A.keys({ cancel: cancel(), main: st === 'ready' ? go({ step: 'tg-go' }) : go({ disabled: true, why: t('MsgEvFeeReading'), whyElsewhere: true }) }));
        return out;
      }

      if (fg.state !== 'short') {
        out.push(mine());
        if (A.feeRows(fg).length) out.push(ui.kvs(A.feeRows(fg)));
        out = out.concat(A.feeSeg(fg));
        out.push(A.keys({
          cancel: cancel(),
          main: fg.state === 'enough'
            ? ui.key({ kind: 'main', label: act.send, step: act.step })
            : ui.key({ kind: 'main', label: act.send, disabled: true, why: t(fg.state === 'reading' ? 'MsgEvFeeReading' : 'WAfterFeeUnread'), whyElsewhere: true })
        }));
        return out;
      }

      return [
        gap(),
        gapBar(fg),
        wayRows(fg),
        A.keys({ cancel: cancel(), main: ui.key({ kind: 'main', label: act.send, disabled: true, why: t('AheadGap', fg.gap.shown), whyElsewhere: true }) })
      ];
    }
  });
  var TX_FAIL = {
    'busy': ['ErrESENDBUSY', 'ErrESENDBUSYNext'],
    'gap': ['ErrENONCEGAP', 'ErrENONCEGAPNext'],
    'precheck': ['ErrEA1PRECHECK', null],
    'stale': ['ErrESTORESTALE', 'ErrESTORESTALENext'],
    'no-node': ['WriteNoChain', null],
    'unsynced': ['WriteUnread', null],
    'reverted': ['ErrEVREVERTED', 'ErrEVREVERTEDNext'],
    'down': ['ErrEVDOWN', null]
  };
  var TX_RETRY = ['tx-run.busy', 'tx-run.gap', 'tx-run.stale', 'tx-run.reverted', 'tx-run.down'];
  EW.screen('tx-run', {
    area: 'after',
    layout: 'sheet',
    over: 'order.wait-open',
    back: 'order',
    title: function (ctx) { return ctx.d.act.title; },
    states: {
      'tx-run.sending': { locked: true },
      'tx-run.done': {},
      'tx-run.unknown': {},
      'tx-run.busy': {},
      'tx-run.gap': {},
      'tx-run.precheck': {},
      'tx-run.stale': {},
      'tx-run.no-node': {},
      'tx-run.unsynced': {},
      'tx-run.reverted': {},
      'tx-run.down': {}
    },
    render: function (ctx) {
      var act = ctx.d.act;
      if (ctx.is('sending')) return A.running(act, { steps: A.txSteps(act), label: act.send });
      if (ctx.is('done')) return A.done(act);
      if (ctx.is('unknown')) {
        return A.stuck(act, {
          tone: 'note', icon: 'clock', said: t('ErrEVUNCONFIRMED'), next: t('ErrEVUNCONFIRMEDNext'),
          keys: ui.key({ kind: 'main', icon: 'sync', label: t('LeftRefresh'), step: 'refresh' })
        });
      }
      var w = TX_FAIL[ctx.sub], keys = [], hard = ctx.is('precheck', 'reverted', 'down');
      if (TX_RETRY.indexOf(ctx.state) >= 0) keys.push(ui.key({ kind: 'main', label: t('FlowRetry'), step: act.step }));
      if (ctx.is('no-node')) keys.push(ui.key({ label: t('SetNetwork'), go: 'set-network' }));
      if (ctx.is('unsynced')) keys.push(ui.key({ icon: 'sync', label: t('LeftRefresh'), step: 'refresh' }));
      return A.stuck(act, { tone: hard ? 'bad' : 'warn', said: t(w[0]), next: w[1] ? t(w[1]) : null, detail: hard ? ctx.d.raw : null, keys: keys });
    }
  });
  function handHead(o, state) {
    return { label: t('WAfterRelease'), amount: o.amount, lines: [state ? A.join(o.name, state) : o.name, t('WAfterHandFree')] };
  }

  EW.screen('confirm-hand', {
    area: 'after',
    layout: 'sheet',
    over: 'order.await-confirm',
    back: 'order',
    title: 'BoActConfirmHand',
    local: { copied: false },
    states: {
      'confirm-hand.review': {},
      'confirm-hand.late': {},
      'confirm-hand.signing': { locked: true },
      'confirm-hand.fail-stale': {},
      'confirm-hand.signed': { title: 'BoHandedTitle', over: 'order.confirm-handed' },
      'confirm-hand.sent-in-chat': { title: 'BoHandedTitle', over: 'order.confirm-handed' },
      'confirm-hand.seen-again': { title: 'BoHandedTitle', over: 'order.confirm-handed' },
      'confirm-hand.submitted': { title: 'BoActConfirm', over: 'order.completed' }
    },
    render: function (ctx) {
      var d = ctx.d, o = d.order, h = d.handed;

      var head = handHead(o, A.cell(d.timeout.rows, 'SetZkState'));
      if (ctx.is('submitted')) return A.done(d.act, { head: head, rows: [[t('IdSeatAuthor'), o.sellerLabel]] });

      if (h) return A.sigSheet(ctx, { head: head, sig: h.sig, how: h.how, sent: ctx.is('sent-in-chat'), wait: t('OrdersWordConfirmHanded'), below: ui.key({ kind: 'text', small: true, icon: 'sync', label: t('LeftRefresh'), step: 'refresh' }) });

      var signing = ctx.is('signing'), late = ctx.is('late');
      return [
        A.hero(head),
        ctx.is('fail-stale') ? ui.banner({ tone: 'bad', head: t('ErrESTORESTALE'), next: t('ErrESTORESTALENext') }) : null,
        late ? ui.banner({ tone: 'note', head: t('BoHeadConfirmPassed', d.deadline.at) }) : null,
        ui.kvs([[t('IdSeatAuthor'), o.sellerLabel], late ? null : [t('OrdersColDeadline'), ui.due(d.deadline)]]),
        A.keys({
          busy: signing, note: [t('WAfterHandThen'), { say: t('WAfterHandNoteFinal'), warn: true }],
          main: ui.key({ kind: 'main', label: d.timeout.send, step: 'bo-confirm-hand', busy: signing }),
          below: ui.box({ dir: 'row', justify: 'middle' }, ui.link({ label: t('WAfterConfirmSelf'), step: 'bo-confirm-open', disabled: signing, quiet: true }))
        })
      ];
    }
  });

  EW.screen('confirm-send', {
    area: 'after',
    layout: 'sheet',
    over: 'order.await-confirm',
    back: 'order',
    title: 'BoActConfirm',
    states: {
      'confirm-send.review': {},
      'confirm-send.loading': {},
      'confirm-send.read-fail': {},
      'confirm-send.done': { over: 'order.completed' }
    },
    render: function (ctx) {
      var d = ctx.d, c = d.confirm, o = d.order;
      if (ctx.is('done')) return A.done(d.act);

      var whole = { label: t('WAfterRelease'), amount: o.amount, lines: [o.name] };
      if (c && c.said) return A.stuck(d.act, { head: whole, tone: 'bad', said: c.said.head, next: c.said.next, detail: c.said.detail, keys: ui.key({ label: t('FlowRetry'), step: 'bo-confirm-open' }) });
      if (!c) {
        var busy = function () { return ui.busy(t('OrdersWordReading')); };
        return [
          A.hero(whole),
          ui.kvs([[t('OrdersAmount'), o.amount.shown], [t('CandsQPremium'), busy()]].concat(A.feeRows(d.feeGate))),
          A.keys({ main: ui.key({ kind: 'main', label: t('BoConfirmSend'), disabled: true, why: t('OrdersWordReading'), whyElsewhere: true }) })
        ];
      }
      return [
        A.hero(d.act.head, { amount: A.cell(c.rows, 'BoToSeller') }),
        ui.kvs([[t('OrdersAmount'), o.amount.shown]].concat(A.rest(c.rows, ['BoToSeller']), A.feeRows(d.feeGate))),
        ui.fold({ body: A.lines(c.raw) })
      ].concat(A.feeSeg(d.feeGate), [
        A.keys({ note: { say: t('WAfterConfirmFinal'), warn: true }, main: A.mainKey(d.act, { fee: d.feeGate, label: c.send }) })
      ]);
    }
  });

  function actTitle(ctx) { return ctx.d.act.title; }

  EW.screen('cancel', {
    area: 'after',
    layout: 'sheet',
    over: 'order.pay',
    back: 'order',
    title: 'BoActCancel',
    states: {
      'cancel.review': {},
      'cancel.loading': {},
      'cancel.review-paid': { title: 'BoActCancelRefund', over: 'order.wait-open' },
      'cancel.done': { title: actTitle, over: 'order.cancelled' },
      'cancel.done-not-kept': { title: actTitle, over: 'order.cancelled' },
      'cancel.barred-held': {},
      'cancel.barred-opened': { over: 'order.await-accept' },
      'cancel.barred-precheck': {},
      'cancel.no-pack': { over: 'order.read-only' }
    },
    render: function (ctx) {
      var d = ctx.d, tm = d.timeout;
      if (ctx.is('done')) return A.done(d.act);
      if (ctx.is('done-not-kept')) return A.done(d.act, { half: t('WAfterNotKept'), raw: d.keep });
      if (ctx.is('no-pack')) return A.noPack();
      var paid = ctx.is('review-paid');
      var barred = ctx.is('barred-opened', 'barred-held', 'barred-precheck');

      var out = [
        A.hero(d.act.head),
        ctx.is('barred-opened') ? ui.banner({ tone: 'note', head: t('WAfterCancelOpened') }) : null,
        ui.kvs(A.rest(tm.rows, paid ? ['PlTitle', 'SetZkState', 'BoArrived'] : ['PlTitle', 'SetZkState']).concat(barred ? [] : A.feeRows(d.feeGate)))
      ];
      if (ctx.is('barred-opened')) {
        out.push(A.keys({ leave: true, main: ui.key({ kind: 'main', icon: 'sync', label: t('LeftRefresh'), step: 'refresh' }) }));
        return out;
      }
      if (barred) {
        var why = t(ctx.is('barred-held') ? 'StageHeld' : 'ErrEA1PRECHECK');
        if (ctx.is('barred-precheck')) out.push(ui.fold({ summary: t('U3RawError'), body: d.raw }));
        out.push(A.keys({ leave: true, note: why, main: ui.key({ kind: 'main', danger: true, label: tm.send, disabled: true, why: why, whyElsewhere: true }) }));
        return out;
      }
      return out.concat(A.feeSeg(d.feeGate), [
        A.keys({ leave: true, note: d.feeGate.state === 'short' ? null : t('WAfterEndsOrder'), main: A.mainKey(d.act, { fee: d.feeGate, danger: true, label: tm.send }) })
      ]);
    }
  });

  EW.screen('expire', {
    area: 'after',
    layout: 'sheet',
    over: 'order.lapsed-open',
    back: 'order',
    title: 'BoActExpire',
    states: {
      'expire.review': {},
      'expire.review-revoked': { over: 'order.revoked-open' },
      'expire.budget-unread': {},
      'expire.done': { over: 'order.expired' },
      'expire.done-not-kept': { over: 'order.expired' },
      'expire.fail-opened': { over: 'order.await-accept' },
      'expire.emptied': { over: 'order.expired' },
      'expire.no-pack': { over: 'order.read-only' }
    },
    render: function (ctx) {
      var d = ctx.d, b = d.budget;
      if (ctx.is('done')) return A.done(d.act);
      if (ctx.is('done-not-kept')) return A.done(d.act, { half: t('WAfterNotKept'), raw: d.keep });
      if (ctx.is('fail-opened')) return A.refused(t('ErrEP6OPENED'), t('ErrEP6OPENEDNext'));
      if (ctx.is('emptied')) return A.refused(t('WPayAddrEmpty'), null, { note: true, icon: 'wallet' });
      if (ctx.is('no-pack')) return A.noPack();
      if (b.box) return A.refused(b.box.head, b.box.next, { detail: b.box.raw, keys: [ui.key({ label: t('FlowRetry'), step: 'refresh' })] });
      return [
        A.hero(d.act.head),
        ui.kvs(A.rest(d.timeout.rows, ['PlTitle', 'SetZkState', 'BoArrived']).concat(A.feeRows(d.feeGate)))
      ].concat(A.feeSeg(d.feeGate), [
        A.keys({ note: t('WAfterSellerToo'), main: A.mainKey(d.act, { fee: d.feeGate, label: d.timeout.send }) })
      ]);
    }
  });
})(window.EW);
