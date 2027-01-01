(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  var K = EW.ord;
  function num(money) { return parseFloat(money.shown); }
  var ACT = {
    confirmHand: { go: 'confirm-hand' }, confirm: { go: 'confirm-send' }, dispute: { go: 'refund' }, commit: { go: 'evidence' },
    settle: { go: 'settle' }, advance: { go: 'advance' }, sweep: { go: 'sweep' }, expire: { go: 'expire' }, cancel: { go: 'cancel' },
    open: { step: 'bo-open-case' }, complain: { go: 'complaint' }, 'export': { go: 'export', free: true },
    wallet: { free: true }, copy: { free: true }
  };
  function offWhy(ctx) {
    var nodes = ctx.shell.nodes || [];
    if (nodes.some(function (n) { return n.state === 'disagree'; })) return t('SyncNextDisagree');
    if (nodes.length && nodes.every(function (n) { return n.state === 'down'; })) return t('WNeedTwoNodes');
    var s = ctx.shell.sync.state;
    if (s === 'failed' || s === 'never') return t('WriteUnread');
    return '';
  }
  function wireAct(op, k, off, o) {
    var a = ACT[k.act] || {};
    var byOff = !!off && !a.free && k.enabled;
    o.disabled = !k.enabled || byOff;
    if (byOff) o.quiet = true; else if (!k.enabled) o.why = k.why;
    if (a.go) { o.go = a.go; o.goArgs = op.n ? { n: op.n } : undefined; }
    else if (a.step) o.step = a.step;
    else if (k.act === 'wallet') { o.step = 'url-open'; o.args = { url: op.budget.uri }; }
    else if (k.act === 'copy') o.onclick = function () { EW.copy(op.instance); };
    return o;
  }
  function feeWord(k) {
    return k.fee === true ? t('WOrdNeedsFee') : (k.fee === false ? t('WOrdNoFee') : null);
  }
  var ACT_ICON = {
    confirmHand: 'edit', confirm: 'check', dispute: 'wallet', commit: 'attach', settle: 'check-circle', advance: 'clock', sweep: 'download',
    expire: 'wallet', cancel: 'close', open: 'file', 'export': 'download', wallet: 'external'
  };
  function opRow(op, k, off) {
    return ui.row(wireAct(op, k, off, { icon: ACT_ICON[k.act], title: k.act === 'confirm' && op.kind === 'await-confirm' ? t('WOrdConfirmSelf') : k.label, sub: feeWord(k), danger: k.act === 'cancel' }));
  }
  function dockOf(ctx, op, keys, lead, off) {
    var out = keys.slice(0, 2).reverse().map(function (k) {
      return ui.key(wireAct(op, k, off, { kind: k.act === lead && (k.act !== 'wallet' || EW.band() === 'phone') ? 'main' : 'plain', icon: k.act === 'wallet' ? 'external' : null, label: k.act === 'confirmHand' ? t('BoActConfirm') : k.label }));
    });
    var talk = op.budget ? null : ui.key({ kind: 'round', icon: 'messages', label: t('BoTabMessages'), badge: op.unread, go: 'chat', goArgs: { n: op.n } });
    return out.length ? ui.dock({ keys: out.concat(talk || []) }) : null;
  }
  function split(op, door) {
    var b = op.budget, c = op.card;
    var main = (b ? b.keys.filter(function (k) { return k.act !== 'copy' && !(door && k.act === 'wallet'); }) : (c ? c.main : [])).slice();
    var lead = b ? (b.lead || null) : (c && c.lead);
    main.sort(function (x, y) { return (y.act === lead) - (x.act === lead); });
    var rest = main.slice(2).concat(op.ops, b && b.cancel ? [b.cancel] : []);
    return { main: main.slice(0, 2), lead: lead, rest: rest };
  }
  function offNote(ctx, off) {
    if (ctx.wide) return ui.hint(t('WOrdKeysOff'), { icon: 'info' });
    return ui.banner({ tone: 'warn', head: off, keys: [ui.key({ small: true, icon: 'sync', label: t('LeftRefresh'), step: 'refresh' })] });
  }
  function doorNow(ctx, op) {
    return op.budget ? op.door : '';
  }
  function doorSay(door) {
    return t(door === 'trading' ? 'WTradingOff' : (door === 'backup' ? 'WOrdPayLocked' : 'WFundsLocked'));
  }
  function doorBanner(door) {
    if (door === 'backup') return ui.banner({ tone: 'warn', head: t('WOrdBackupDue'), next: doorSay(door) });
    return ui.banner({ tone: 'note', icon: door === 'trading' ? 'info' : 'lock', head: doorSay(door) });
  }
  function doorDock(door) {
    if (door === 'trading') return null;
    var key = door === 'backup' ? { icon: 'download', label: t('WOrdBackupGet') } : { label: t(door === 'save' ? 'WFundsSaveTitle' : 'WFundsHandTitle') };
    key.kind = 'main'; key.step = 'bo-open';
    return ui.dock({ keys: [ui.key(key)] });
  }
  var RAIL_AT = {
    'pay': 0, 'pay-part': 0, 'pay-locked': 0, 'trading-off': 0, 'short-deposit': 0, 'short-old': 0,
    'wait-open': 1, 'lapsed-open': 1, 'revoked-open': 1, 'stage-off': 1, 'await-accept': 2, 'await-redraw': 2, 'accept-overdue': 2,
    'await-delivery': 2, 'delivery-overdue': 2, 'await-confirm': 3, 'confirm-handed': 3, 'confirm-passed': 3,
    'disputed': 3, 'judge-overdue': 3, 'completed': 5, 'ruled': 5, 'settled': 5, 'refunded': 5, 'lapsed': 5
  };
  function railOf(op) {
    var at = RAIL_AT[op.kind];
    if (at === undefined) return null;
    return ui.rail({
      name: op.instance, at: at, tone: op.head.shade === 'warn' ? 'warn' : null,
      words: [t('WRailPay'), t('WRailOpen'), t('WRailDeliver'), t(op.dispute ? 'WRailRule' : 'WRailConfirm'), t('WRailClose')]
    });
  }
  /* The day stands in the line above already. */
  function afterOf(term) {
    var parts = term.after.split(' · ');
    return parts.length > 1 && term.label.indexOf(parts[0]) >= 0 ? parts.slice(1).join(' · ') : term.after;
  }
  function headOf(ctx, op) {
    var h = op.head, c = op.card, term = op.term, lines = [];
    if (term) {
      if (term.label) lines.push(t('WOrdDot', term.label, ui.leftWords(term.left)));
      if (term.after) lines.push(afterOf(term));
    }
    if (c && c.closedAt) lines.push(t('WOrdClosedAt', c.closedAt));
    if (c && c.outcome && !c.shares) lines.push(K.glue(c.outcome));
    if (op.stale) lines.push(t('WOrdDot', t('SyncStale'), t('SyncReadAt', op.stale.at)));
    var marks = [h.past, op.agent ? t('WAgentSigned') : null, op.readOnly ? t('BoReadOnly') : null].filter(Boolean);
    return ui.hero({
      center: true, title: h.title, sub: marks.length ? marks.join(' · ') : null, amount: h.amount,
      status: { text: h.say, tone: h.shade }, lines: lines, warn: !!(term && term.warn), body: railOf(op)
    });
  }
  function addrRow(k, v) { return [k, ui.addr(v), { stack: true }]; }
  function budgetPart(ctx, op) {
    var b = op.budget, door = doorNow(ctx, op);
    if (b.form === 'error') {
      return [ui.banner({ tone: 'bad', head: b.box.head, next: b.box.next, detail: b.box.raw, detailTitle: b.box.rawTitle, keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'refresh' })] })];
    }

    if (door) return [doorBanner(door)];
    if (b.form === 'pay') {
      var got = num(b.have);

      var code = ui.qr({ code: b.code, label: b.scan, live: true }), addr = ui.addr(op.instance, { big: true, block: true, ends: true, label: t('BoPayAddr') });
      return [ui.card({
        body: [
          EW.parts.onlyThis((EW.site.chains[op.basics.chainId] || { name: String(op.basics.chainId) }).name, op.basics.coin),
          EW.band() === 'phone' ? [addr, code] : ui.box({ dir: 'row', gap: 5, align: 'center' }, code, ui.box({ gap: 3, grow: true }, addr)),
          ui.box({ gap: 3, align: got > 0 ? null : 'center' }, ui.live(b.sub), got > 0 ? ui.progress(got / num(op.head.amount) * 100, b.sub, { name: op.instance }) : null)
        ]
      })];
    }
    return [ui.group({ title: b.title, body: ui.kvs(b.facts.map(function (f) { return f.mono ? addrRow(f.k, f.v) : [f.k, f.v]; })) })];
  }
  function factLine(title, value, o) {
    o = o || {}; o.title = title; o.value = value; o.compact = true;
    return ui.row(o);
  }
  function basicsParts(op) {
    var b = op.basics, term = op.term, own = op.n ? { n: op.n } : undefined;

    var openBy = b.openBy && !(term && (term.after === b.openBy || term.after === t('WOrdLapseBack')));
    var refund = !(op.budget && op.budget.facts.some(function (f) { return f.v === b.refundTo; }));
    return [
      ui.group({
        title: t('GoodsBasics'),
        rows: [
          factLine(t('OrdersColNo'), b.number, { step: 'bo-sheet', args: { v: 'number' } }),
          factLine(t('BoKvPlaced'), op.head.placed),
          b.lfGap ? factLine(t('BoColLfGap'), b.lfGap.text) : null,
          openBy ? factLine(t('SetOpenWindow'), b.openBy) : null,
          factLine(t('OrdersGoodsDetail'), b.goodsMissing ? t('BoTermsMissing') : b.goodsDoc, { step: 'case-docs', args: { tab: '0' } }),
          b.ship ? factLine(t('ShipOne'), b.shipLabel, { go: 'order-ship', goArgs: own }) : null,
          refund ? factLine(t('BoRefundTo'), null, { trail: [ui.text(ui.short(b.refundTo), { mono: true, tag: 'span' }), ui.copyKey(b.refundTo)] }) : null,
          b.receipt ? factLine(t('BoReceiptQr'), null, { step: 'bo-sheet', args: { v: 'receipt' } }) : null,
          b.backUrl ? factLine(t('BoBackPage'), b.backHost, { chevron: false, trail: EW.icon('external', 16), step: 'bo-back-page' }) : null
        ]
      }),
      ui.group({
        title: t('WOrdParties'),
        rows: [
          factLine(t('IdSeatAuthor'), b.sellerLabel, { step: 'bo-history' }),
          factLine(t('PlCands'), b.judge, b.judgeGo ? { step: 'case-judge', args: { tab: '0' } } : null),
          b.judgeGo ? factLine(t('CandsQLapse'), null, { step: 'lapse-open' }) : null
        ]
      })
    ];
  }
  function receiptSheet(op) {
    EW.sheet.open({
      title: t('BoReceiptQr'),
      body: [
        ui.qr({ code: op.basics.receiptCode, label: op.head.number }),
        ui.foot({ keys: [ui.key({ label: t('ToastClose'), onclick: function () { EW.sheet.close(); } }), ui.key({ icon: 'copy', label: t('PlCopyReceipt'), onclick: function () { EW.copy(op.basics.receipt); } })] })
      ]
    });
  }
  var TABS = [['overview', 'CandsTabOverview'], ['delivery', 'BoTabDelivery'], ['dispute', 'BoTabDispute'], ['record', 'CandsTabRecords'], ['fee', 'BoTabFee']];
  var TAB = {
    overview: function (ctx, op, off) {
      var door = doorNow(ctx, op), c = op.card, b = op.budget;

      var parts = split(op, door), rest = parts.rest, first = parts.main;
      var ops = rest.map(function (k) { return opRow(op, k, off); });
      if (op.canComplain) ops.push(ui.row({ icon: 'alert', title: t('OrdersComplain'), go: 'complaint', goArgs: op.n ? { n: op.n } : undefined }));

      var out = [];
      if (op.offer) out.push(ui.banner({ tone: 'info', icon: 'scale', head: op.offer.line, keys: [ui.key({ small: true, label: t('BoActSettle'), go: 'settle', goArgs: op.n ? { n: op.n } : undefined })] }));

      if (off && rest.concat(first || []).some(function (k) { return k.enabled && !(ACT[k.act] || {}).free; })) out.push(offNote(ctx, off));
      if (b) out = out.concat(budgetPart(ctx, op));

      if (c && c.shares) out.push(ui.split({ a: { label: t('OrdersSplitBuyer'), value: c.shares.mine }, b: { label: t('OrdersSplitSeller'), value: c.shares.theirs }, share: c.shares.share }));
      if (ops.length) out.push(ui.group({ title: t('OrdersOps'), rows: ops }));
      out = out.concat(basicsParts(op));

      var details = op.details.filter(function (r) { return r[1] && !(door && r[1] === op.instance); });
      out.push(ui.card({ body: ui.fold({ body: ui.kvs(details.map(function (r) { return String(r[1]).length > 20 ? addrRow(r[0], r[1]) : [r[0], r[1]]; })) }) }));
      return out;
    },
    delivery: function (ctx, op) {
      var dl = op.delivery;
      if (!dl.done) return [ui.empty({ icon: 'box', text: dl.state })];
      return [ui.list([
        ui.row({ icon: 'box', title: t('SetZkState'), value: dl.state }),
        dl.inMessages ? ui.row({ icon: 'messages', title: t('BoInMessages'), go: 'chat', goArgs: op.n ? { n: op.n } : undefined }) : null
      ])];
    },
    dispute: function (ctx, op) {
      if (!op.dispute) return [ui.empty({ icon: 'scale', text: t('BoNoDispute') })];
      return [
        ui.group({ title: t('OrdersClaimSection'), body: ui.kvs(op.dispute.rows) }),
        op.dispute.seal ? ui.group({ title: t('SealSection'), rows: [ui.row({ icon: 'scale', title: t('PlCands'), sub: op.basics.judge, go: 'evidence-seal', goArgs: op.n ? { n: op.n } : undefined })] }) : null
      ];
    },
    record: function (ctx, op) {
      var rc = op.record;
      if (rc.box) return [ui.banner({ tone: 'bad', head: rc.box.head, next: rc.box.next, detail: rc.box.raw, detailTitle: rc.box.rawTitle, keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'refresh' })] })];
      if (!rc.rows.length) return [ui.empty({ icon: 'clock', text: rc.empty })];

      return [ui.timeline(rc.rows.map(function (r) {
        return { at: r[0], text: r[1], go: 'act-sheet', goArgs: { p: r[2] } };
      }))];
    },
    fee: function (ctx, op) {
      var later = t('OrdersSplitLater'), open = op.fee.split.every(function (r) { return r[1] === later; });
      return [
        ui.group({ title: t('BoTabFee'), body: ui.kvs(op.fee.rows) }),
        ui.group({ title: t('OrdersEvClosed'), body: ui.kvs(open ? [[t('WOrdSplitAll'), ui.text(later, { tone: 'faint', tag: 'span' })]] : op.fee.split) })
      ];
    }
  };

  EW.screen('order', {
    area: 'orders',
    layout: 'page',
    tab: 'orders',
    back: 'orders',
    title: 'NavOrders',
    sel: function (ctx) { return ctx.d.open ? 'order:' + ctx.d.open.head.number : null; },
    local: { tab: 'overview' },
    does: {
      'bo-tab': { run: function (a, ctx) { EW.host.put(ctx.key, { tab: a.v }); } },
      'bo-sheet': { run: function (a, ctx) { if (a.v === 'number') EW.go('order-no', ctx.args); else receiptSheet(ctx.d.open); } },
      'bo-back-page': { run: function (a, ctx) { EW.leave(ctx.d.open.basics.backUrl); } }
    },
    states: {
      'order.await-confirm': {},
      'order.loading': {},
      'order.pay': {},
      'order.pay-part': {},
      'order.pay-locked': {},
      'order.trading-off': {},
      'order.short-deposit': {},
      'order.short-old': {},
      'order.wait-open': {},
      'order.lapsed-open': {},
      'order.revoked-open': {},
      'order.stage-off': {},
      'order.ended': {},
      'order.budget-fail': {},
      'order.await-accept': {},
      'order.await-redraw': {},
      'order.await-delivery': {},
      'order.confirm-handed': {},
      'order.confirm-passed': {},
      'order.disputed': {},
      'order.judge-overdue': {},
      'order.delivery-overdue': {},
      'order.accept-overdue': {},
      'order.completed': {},
      'order.ruled': {},
      'order.settled': {},
      'order.refunded': {},
      'order.lapsed': {},
      'order.expired': {},
      'order.cancelled': {},
      'order.not-synced': {},
      'order.unknown': {},
      'order.stale': {},
      'order.read-only': {},
      'order.offer': {},
      'order.agent': {},
      'order.past': {},
      'order.keys-off': {},
      'order.said': {}
    },
    render: function (ctx) {
      var op = ctx.d.open;
      if (!op) return ui.skeleton({ kind: 'detail', rows: 6 });
      var off = offWhy(ctx);
      var out = [];
      if (op.said) out.push(ui.said(op.said));
      out.push(headOf(ctx, op));
      if (op.readOnly) {
        out.push(ui.banner({
          tone: 'note', head: t('ErrEP6READONLY'), next: t('WOrdReadOnlyWhy'),

          keys: [
            ui.key({ small: true, icon: 'upload', label: t('WOrdImportTitle'), go: 'order-import' }),
            op.basics.receiptFetch ? ui.key({ small: true, label: t('WOrdReceiptFetch'), step: 'web-receipt-fetch', args: { instance: op.instance } }) : null
          ]
        }));
      }
      out.push(ui.sticky(ui.seg({
        label: t('NavOrders'), value: ctx.d.tab, step: 'bo-tab', name: 'v',
        options: TABS.map(function (p) { return { id: p[0], label: t(p[1]) }; })
      })));
      out = out.concat((TAB[ctx.d.tab] || TAB.overview)(ctx, op, off));
      var door = doorNow(ctx, op), parts = split(op, door);
      out.push(op.budget && op.budget.form === 'pay' && door ? doorDock(door) : dockOf(ctx, op, parts.main, parts.lead, off));
      return out.filter(Boolean);
    }
  });

  EW.screen('order-no', {
    area: 'orders',
    layout: 'sheet',
    over: 'order',
    back: 'order',
    title: 'OrdersColNo',
    states: {
      'order-no.ready': {},
      'order-no.no-explorer': {}
    },
    render: function (ctx) {
      var op = ctx.d.open;
      var b = op.basics;
      var door = doorNow(ctx, op);
      if (door) {
        return [
          ui.kvs([[t('OrdersColNo'), b.number], [t('SetChain'), b.chain]]),
          ui.text(doorSay(door), { size: 'sub', tone: 'dim' }),
          ui.foot({ keys: [ui.key({ label: t('ToastClose'), back: true })] })
        ];
      }
      var explorer = ctx.is('no-explorer') ? null : b.explorer;
      return [
        ui.kvs([[t('OrdersColNo'), b.number], [t('SetChain'), b.chain]]),
        b.instance ? ui.addr(b.instance, { block: true, label: t('Address'), copy: false }) : null,
        explorer ? ui.list([ui.row({ icon: 'external', title: t('OrdersExplorer'), chevron: false, step: 'url-open', args: { url: explorer } })]) : null,
        ui.text(t('OrdersNumberNote'), { size: 'sub', tone: 'dim' }),
        ui.foot({ keys: [b.instance ? ui.key({ kind: 'main', icon: 'copy', label: t('OrdersCopyWhole'), onclick: function () { EW.copy(b.instance); } }) : ui.key({ label: t('ToastClose'), back: true })] })
      ];
    }
  });
  function boxBanner(ctx, box, step, args) {
    return ui.banner({ tone: 'bad', head: (ctx.narrow && box.headPhone) || box.head, next: box.next, detail: box.raw, detailTitle: box.rawTitle, keys: [ui.key({ small: true, label: t('FlowRetry'), step: step, args: args })] });
  }
  function innerTabs(inner, step) {
    return ui.sticky(ui.seg({ value: String(inner.tab), step: step, name: 'tab', options: inner.tabs.map(function (label, i) { return { id: String(i), label: label }; }) }));
  }
  function innerTitle(word) {
    return function (ctx) { var x = ctx.d.open && ctx.d.open.inner; return (x && !x.loading && !x.box && x.title) || t(word); };
  }
  function factRow(r) { return String(r[1]).length > 20 ? addrRow(r[0], r[1]) : [r[0], r[1]]; }

  EW.screen('order-judge', {
    area: 'orders',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    title: innerTitle('PlCands'),
    states: {
      'order-judge.ready': {},
      'order-judge.loading': {},
      'order-judge.fail': {}
    },
    render: function (ctx) {
      var j = ctx.d.open.inner;
      if (j.loading) return ui.skeleton({ kind: 'detail', rows: 4 });
      if (j.box) return boxBanner(ctx, j.box, 'case-judge');
      var out = [innerTabs(j, 'case-judge')];
      if (j.tab === 1) {
        out.push(ui.group({ title: j.law.head, body: ui.kvs(j.law.details.map(factRow)) }));
        out.push(ui.card({ body: ui.text(j.law.text, { pre: true }) }));
      } else if (j.tab === 2) {
        out.push(ui.group({ title: j.quotes.head, body: ui.kvs(j.quotes.rows) }));
        out.push(ui.list([factLine(j.quotes.lapse.k, j.quotes.lapse.v, { step: 'lapse-open' })]));
        out.push(ui.card({ body: ui.fold({ body: ui.kvs(j.quotes.details.map(factRow)) }) }));
      } else {
        out.push(ui.list([factLine(t('SetZkState'), null, { trail: ui.tag(j.pill, j.shade) })].concat(j.overview.rows.filter(function (r) { return r.kind !== 'copy'; }).map(function (r) {
          return r.kind === 'link' ? factLine(r.k, r.v.replace(/^https:\/\//, ''), { chevron: false, trail: EW.icon('external', 16), step: 'url-open', args: { url: r.v } }) : factLine(r.k, r.v);
        }))));
        out.push(ui.kvs(j.overview.rows.filter(function (r) { return r.kind === 'copy'; }).map(function (r) { return addrRow(r.k, r.v); })));
        if (j.overview.note) out.push(ui.group({ title: j.overview.noteHead, body: ui.card({ body: ui.text(j.overview.note) }) }));
      }
      return out;
    }
  });

  EW.screen('order-docs', {
    area: 'orders',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    title: 'CaseDocsTitle',
    states: {
      'order-docs.ready': {},
      'order-docs.loading': {},
      'order-docs.missing': {},
      'order-docs.fail': {}
    },
    render: function (ctx) {
      var p = ctx.d.open.inner;
      if (p.loading) return ui.skeleton({ kind: 'detail', rows: 5 });
      if (p.box) return boxBanner(ctx, p.box, 'case-docs');
      if (p.missing) return ui.empty({ icon: 'file', text: p.missing, key: ui.key({ icon: 'upload', label: t('WOrdImportTitle'), go: 'order-import' }) });
      var out = [innerTabs(p, 'case-docs')];
      if (p.tab === 1 || p.tab === 2) {
        var part = p.tab === 1 ? p.goods : p.delivery;
        out.push(ui.card({ body: [
          part.missing ? ui.text(part.missing, { tone: 'dim' }) : ui.text(part.body, { pre: true }),
          ui.fold({ body: ui.kvs(part.details.map(factRow)) })
        ] }));
      } else if (p.tab === 3) {
        out.push(ui.kvs(p.digests.map(factRow)));
      } else {
        out.push(ui.group({ title: p.terms.head, body: ui.kvs(p.terms.rows.map(factRow)) }));
        out.push(ui.group({ title: t('GoodsLadder'), body: ui.kvs(p.terms.ladder) }));
        out.push(ui.group({ title: p.terms.textHead, body: ui.card({ body: ui.text(p.terms.text, { pre: true }) }) }));
      }
      return out;
    }
  });

  EW.screen('order-history', {
    area: 'orders',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    title: 'PlHistory',
    states: {
      'order-history.ready': {},
      'order-history.loading': {},
      'order-history.fail': {}
    },
    render: function (ctx) {
      var hs = ctx.d.open.inner.history, b = hs.body;
      if (b.state === 'loading') return ui.skeleton({ kind: 'detail', rows: 4 });
      if (b.state === 'error') return boxBanner(ctx, b.box, 'bo-history');
      return [
        ui.group({ title: b.rows[0][0], body: ui.kvs([addrRow(hs.who, hs.full)]) }),
        ui.group({ title: t('WOrdDealings'), body: ui.kvs(b.rows.slice(1)) }),
        ui.hint(hs.note, { icon: 'info' })
      ];
    }
  });

  EW.screen('order-lapse', {
    area: 'orders',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    title: 'CandsQLapse',
    states: {
      'order-lapse.ready': {},
      'order-lapse.none': {}
    },
    render: function (ctx) {
      var lp = ctx.d.open.inner.lapse;
      if (!lp) return ui.empty({ icon: 'scale', text: ctx.tn('PhoneErrEJUDGENONE', 'ErrEJUDGENONE') });
      return [
        ui.list(lp.rows.map(function (r) { return ui.row({ title: r.title, sub: r.sub, value: r.word }); })),
        ui.group({ title: t('WOrdTermsOf', lp.title), body: ui.kvs(lp.terms) })
      ];
    }
  });
})(window.EW);
