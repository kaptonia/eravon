(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;

  EW.strip('pay', ['WPayStripOrder', 'WPayStripSave', 'WPayStripPay']);

  function isOpen(ctx, name, first) {
    var f = ctx.d.folds;
    return f[name] !== undefined ? f[name] : !!first;
  }
  function setOpen(ctx, name, on) {
    ctx.d.folds[name] = on;
    ctx.redraw();
  }

  function more(ctx, o, body) {
    var open = isOpen(ctx, o.name, o.first);
    var row = ui.row({
      compact: true, title: o.title, sub: o.sub, chevron: false, trail: [o.value || null, ui.caret('pay:' + o.name, open)],
      onclick: function () { setOpen(ctx, o.name, !open); }
    });
    row.setAttribute('aria-expanded', String(open));
    return [row, ui.unfold('pay:' + o.name, open, body)].filter(Boolean);
  }

  function hero(ctx, o) {
    return ui.hero({
      plain: true, big: true, title: o.title,
      sub: ui.box({ dir: 'row', gap: 1, align: 'center' },
        ui.text(t('IdSeatAuthor'), { size: 'sub', tone: 'dim', tag: 'span' }),
        ui.text(o.sellerShort, { size: 'sub', tone: 'dim', mono: true, tag: 'span' }), ui.copyKey(o.seller)),
      tag: o.signedHere && !o.again ? ui.tag(o.payKey.word, 'ok') : null,
      amount: o.amount, side: o.count > 1 ? ui.text(t('PlPerOrder'), { size: 'sub', tone: 'dim' }) : null
    });
  }

  function topBanner(ctx, o) {
    if (!o.store) return ui.banner({ tone: 'bad', head: t('WPayStoreBlocked') });
    if (o.heldUnread) return ui.banner({ tone: 'bad', head: o.heldUnread.head, detail: o.heldUnread.detail, detailTitle: t('U3RawError') });
    if (o.again) return ui.banner({ tone: 'info', head: o.again.head });
    if (o.oldHeld) return ui.banner({ tone: 'note', head: o.oldHeld, keys: [ui.key({ small: true, label: t('HomeGoOrder'), step: 'home-order', args: { instance: o.oldHeldOrder.instance } })] });
    if (o.followUnread) return ui.banner({ tone: 'bad', head: o.followUnread.head, next: o.followUnread.next });
    if (o.seeking) return ui.banner({ tone: 'note', head: t('PlSeeking') });
    if (o.followed) return ui.banner({ tone: 'info', head: o.followed });
    if (o.backRefused) return ui.banner({ tone: 'warn', head: t('PhonePlBackRefused'), next: t('WPayBackRefusedNote') });
    return null;
  }

  /* When the checks are through, their list stays open for a moment and folds by itself. */
  function foldLater(ctx) {
    if (ctx.d.ticking !== 'now' || EW.env.selftest) return;
    ctx.d.ticking = 'on';
    window.setTimeout(function () {
      var at = document.activeElement;
      if (at && at.tagName === 'INPUT') ctx.d.ticking = null; else EW.host.put(ctx.key, { ticking: null });
    }, EW.motion.ms(1700));
  }

  function verifyPart(ctx, o) {
    var st = o.stepsState, d = ctx.d;
    var tone = { pass: 'ok', fail: 'bad', unread: 'warn' }[st];
    var due = st === 'due';
    foldLater(ctx);
    var open = due || !!d.ticking || d.stepsOpen;
    var head = ui.row({
      icon: 'shield', title: t('PlSteps'), chevron: false,
      trail: due ? ui.busy(o.stepsSummary) : [ui.tag(o.stepsSummary, tone), ui.caret('pay:steps', open)],
      onclick: due ? null : function () { d.ticking = null; d.stepsOpen = !open; ctx.redraw(); }
    });
    if (!due) head.setAttribute('aria-expanded', String(open));
    var wrong = o.steps.filter(function (s) { return !s.pass && !s.due; });
    var rows = [head].concat(wrong.map(function (s) {
      return ui.row({
        compact: true, icon: s.unread ? 'sync' : 'alert', danger: !s.unread, title: s.why,
        sub: ui.box({ gap: 0 }, s.next ? ui.text(s.next, { tag: 'span' }) : null, ui.text(t('WPayDot2', s.title, s.word), { tag: 'span' }))
      });
    }));
    rows.push(ui.unfold('pay:steps', open, function () {
      return [ui.checks(o.steps.map(function (s) { return { title: s.title, state: s.due ? 'due' : s.pass ? 'pass' : s.unread ? 'unread' : 'fail' }; }), 'pay')];
    }));
    var first = wrong[0];
    var keys = [];
    if (first && first.order) keys.push(ui.key({ small: true, label: t('HomeGoOrder'), step: 'home-order', args: { instance: o.sameSeries } }));
    if (st === 'unread') {
      keys.push(ui.key({ small: true, icon: 'sync', label: t('WPayReread'), step: 'refresh' }));
      if (first && first.nodes) keys.push(ui.key({ small: true, label: t('WPayGoNetwork'), go: 'set-network' }));
    }
    var silent = !due && o.reads.answered < o.reads.asked;
    var tail = [
      !first && silent && open ? ui.hint(t('WNodeOneSilent', o.network), { icon: 'info' }) : null,
      keys.length ? ui.box({ dir: 'row', gap: 2, wrap: true }, keys) : null
    ].filter(Boolean);
    return tail.length ? ui.box({ gap: 2 }, ui.kvs(rows), tail) : ui.kvs(rows);
  }

  function stepper(o) {
    return ui.stepper({ value: o.count, min: 1, max: o.countMax, step: 'pl-count', less: t('PlDecrease'), more: t('PlIncrease'), lessWhy: t('WPayQtyMin'), moreWhy: t('GoodsMaxCount') });
  }

  function orderPart(ctx, o) {
    var said = [];
    if (o.countBad) said.push(t('PlCountBad'));
    if (o.oneOnly) said.push(t('ErrEPAYCOUNTSTAGED'));
    if (o.count > 1) said.push(t('PlSeparateN', o.count));
    if (o.maxSaid && !o.oneOnly) said.push(t('WPayDot2', t('GoodsMaxCount'), o.countMax));
    var sub = said.length > 1 ? ui.box({ gap: 0 }, said.map(function (x) { return ui.text(x, { tag: 'span' }); })) : said[0];
    return ui.list([
      ui.row({ title: t('SetNetwork'), value: o.network }),
      ui.row({ title: t('PlQuantity'), sub: sub, value: o.oneOnly ? String(o.count) : null, trail: o.oneOnly ? null : stepper(o) }),
      o.fuel ? ui.toggle({ title: t('WPayFuel'), sub: t(o.fuel.on ? 'WPayFuelOn' : 'WPayFuelOff', o.fuel.usdc), on: o.fuel.on, step: 'pl-fuel' }) : null,
      o.ship ? ui.row({ title: t('ShipOne'), sub: o.shipTo ? EW.h('bdi', null, o.shipTo.line) : t('WPayShipAfterOpen'), value: o.shipTo ? o.shipTo.label : t('ShipPick'), go: 'ship-book' }) : null
    ]);
  }

  function basicsPart(ctx, o) {
    return ui.group({ title: t('GoodsBasics'), body: ui.kvs([
      [t('GoodsT1'), o.t1],
      [t('GoodsT2'), o.t2],
      ui.row({ compact: true, title: t('WPaySellerHistory'), step: 'pl-history', args: { a: o.seller } })
    ]) });
  }

  function describedPart(ctx, o) {
    var d = o.described;
    var rows = [
      ui.row({ title: t('PlSegGoods'), value: d.goods, step: 'pd-doc', args: { k: 'goods' } }),
      ui.row({ title: t('GoodsDeliveryNote'), value: d.delivery, step: 'pd-doc', args: { k: 'delivery' } })
    ];
    if (d.page) rows.push(ui.row({ title: t('GoodsPage'), trail: EW.icon('external', 16), chevron: false, step: 'url-open', args: { url: d.page } }));
    return ui.group({ title: t('GoodsDescribed'), rows: rows });
  }

  function termsPart(ctx, o, has) {
    var rows = [];
    if (has('ladder')) {
      rows = more(ctx, { name: 'ladder', title: t('GoodsLadder'), value: t('WPayRungCount', o.rungs.length) }, function () {
        return o.rungs.map(function (r) {
          return ui.kv({ k: r[0], stack: true, v: ui.box({ gap: 0 }, ui.text(r[1]), ui.text(r[2], { size: 'sub', tone: 'dim' })) });
        });
      });
    }
    if (has('terms')) rows.push(ui.row({ compact: true, title: t('PlTerms'), go: 'pay-terms', goArgs: ctx.args }));
    return ui.group({ title: t('PlStepTerms'), body: ui.kvs(rows) });
  }

  function bare(shown) { return String(shown).replace(/ USDC$/, ''); }
  function candItem(o, c) {
    var lapse = o.lapses.filter(function (l) { return l.n === c.n; })[0];
    var cv = c.on ? o.covenant : null;
    var kind = t(c.guild ? 'CandsGuild' : 'PlCands');
    var note = c.note || null;
    if (c.addChains.length) {
      note = ui.box({ gap: 2, align: 'start' }, ui.hint(c.note, { icon: 'alert' }), c.addChains.map(function (x) { return ui.key({ small: true, icon: 'plus', label: x.label, go: 'set-network' }); }));
    } else if (cv && cv.unread) {
      note = ui.box({ gap: 2, align: 'start' }, ui.hint(cv.unread, { icon: 'alert' }), ui.key({ small: true, icon: 'sync', label: t('WPayReread'), step: 'refresh' }));
    } else if (cv && cv.loading) {
      note = ui.busy(t('WPayDot2', t('CandsGuildLaw'), t('OrdersWordReading')));
    } else if (cv) {
      note = ui.link({ label: t('CandsGuildLaw'), icon: 'chevron', step: 'lapse-open', args: { n: c.n } });
    }
    return {
      name: c.label, on: c.on, off: !c.choosable, note: note,
      sub: lapse && lapse.word ? t('WPayTermLine', kind, t('CandsQLapse'), lapse.word) : kind,
      cells: c.cells.map(function (x) { return [x[0], bare(x[1])]; }),
      step: 'pl-pick', args: { n: c.n },
      info: { step: 'lapse-open', args: { n: c.n }, label: t('WPayPair', c.label, t('ToastDetail')) }
    };
  }

  function candsPart(ctx, o) {
    if (o.stepsState === 'due') return ui.group({ title: t('PlCands'), body: ui.skeleton({ rows: 2 }) });
    var free = o.cands.some(function (c) { return c.choosable; });
    var picked = o.cands.some(function (c) { return c.on && c.choosable; });
    return ui.group({ title: t('PlCands'), note: free && !picked ? t('ShipPick') : t('WPayFeesIn', 'USDC'), body: ui.options(o.cands.map(function (c) { return candItem(o, c); }), t('PlCands')) });
  }

  /* What is typed and not saved yet does not count: the key waits for it. */
  function unsaved(ctx, o) { return ctx.d.typed !== null && ctx.d.typed !== o.payout.accepted && (!!o.payout.accepted || !!o.payout.why); }
  function payKeyNow(ctx, o) {
    var k = o.payKey;
    if (!unsaved(ctx, o) || !(k.enabled || k.at === 'payout')) return k;
    return { enabled: false, why: t('PlKeyNoPayout'), word: k.word, at: 'payout', saidAbove: false };
  }
  function payoutPart(ctx, o, refs) {
    var p = o.payout;

    if (p.accepted && (ctx.d.typed === null || ctx.d.typed === p.accepted) && !isOpen(ctx, 'payout')) {
      return ui.group({
        title: t('PlPayout'),
        action: ui.link({ label: t('WPayPayoutEdit'), onclick: function () { setOpen(ctx, 'payout', true); } }),
        body: ui.card({ body: [ui.addr(p.accepted, { copy: false }), ui.text(t('WPayPayoutHelp'), { size: 'sub', tone: 'dim' })] })
      });
    }
    var d = ctx.d;
    function save(v) { d.typed = null; d.folds.payout = false; ctx.step('pl-payout', { a: v }); }
    function build(err) {
      var f = ui.field({
        aria: t('PlPayout'), value: d.typed !== null ? d.typed : p.value, placeholder: '0x…', mono: true,
        help: t('WPayPayoutHelp'), error: err,
        oninput: function (v) {
          var had = unsaved(ctx, o);
          d.typed = v;
          if (err) {
            var at = f.input.selectionStart;
            var nf = build(null);
            f.parentNode.replaceChild(nf, f);
            refs.payout = nf;
            nf.input.focus();
            nf.input.setSelectionRange(at, at);
          }
          if (refs.refoot && (err || had !== unsaved(ctx, o))) refs.refoot();
        },
        onenter: save
      });
      return f;
    }
    refs.payout = build(p.why && d.typed === null ? (p.next ? t('WPayDot2', p.why, p.next) : p.why) : null);
    return ui.group({
      title: t('PlPayout'),
      body: ui.card({ body: [
        refs.payout,
        ui.box({ dir: 'row', justify: 'tail' }, ui.key({ small: true, label: t('PlPayoutSave'), onclick: function () { save(refs.payout.input.value); } }))
      ] })
    });
  }

  function bring(el) { if (el) el.scrollIntoView({ block: 'center', behavior: EW.motion.calm() ? 'auto' : 'smooth' }); }

  function footPart(ctx, o, refs) {
    var k = payKeyNow(ctx, o);
    var why = null;
    if (!k.enabled && !k.saidAbove && !o.again && !o.signedHere) {
      why = {
        label: k.why,
        onclick: k.at === 'payout' && refs.payout ? function () { refs.payout.input.focus({ preventScroll: true }); bring(refs.payout); }
          : k.at === 'cands' && refs.cands ? function () { bring(refs.cands); }
            : k.at === 'checks' && refs.checks && o.stepsState !== 'due' ? function () { bring(refs.checks); } : null
      };
    }

    var main, side = null;

    if (o.again || o.signedHere) {
      main = ui.key({ kind: 'main', label: t('PlAgainPay'), step: 'bo-open', args: { instance: o.held } });
      side = ui.link({ label: t('PlAgainFresh'), step: 'pl-fresh' });
    } else {
      main = ui.key({ kind: 'main', label: t('WPayPlace'), go: 'pay-confirm', goArgs: ctx.args, disabled: !k.enabled, why: k.why, whyElsewhere: true });
    }
    return ui.dock({
      total: o.total, totalLabel: (o.count > 1 ? t('WPayTotalN', o.count) : t('TrTotal')) + (o.fuel && o.fuel.on ? t('WPayTotalFuel', o.fuel.usdc) : ''), keys: [main], why: why,
      below: side ? ui.box({ dir: 'row', justify: 'middle' }, side) : null
    });
  }

  function page(ctx, parts) {
    var o = ctx.d.opened, refs = {};
    var has = function (p) { return !parts || parts.indexOf(p) >= 0; };

    var a = [hero(ctx, o)], b = [];
    if (has('basics')) a.push(orderPart(ctx, o));
    if (has('checks')) { refs.checks = verifyPart(ctx, o); a.push(refs.checks); }
    if (has('basics')) a.push(basicsPart(ctx, o));
    if (has('cands')) { refs.cands = candsPart(ctx, o); b.push(refs.cands); }
    if (has('payout')) b.push(payoutPart(ctx, o, refs));
    if (has('described')) (ctx.wide ? a : b).push(describedPart(ctx, o));
    if (has('ladder') || has('terms')) b.push(termsPart(ctx, o, has));
    var out = [topBanner(ctx, o)].concat(parts ? a.concat(b) : ui.columns(a, b));
    var foot = footPart(ctx, o, refs);

    refs.refoot = function () {
      var next = footPart(ctx, o, refs);
      if (foot.parentNode) foot.parentNode.replaceChild(next, foot);
      foot = next;
    };
    out.push(foot);
    return out;
  }

  /* The site takes no new orders: what is for sale can be read, and an order made before is one key away. */
  function closedPage(ctx) {
    var o = ctx.d.opened, held = o.again || o.signedHere ? o.held : (o.oldHeldOrder ? o.oldHeldOrder.instance : null);
    var site = ui.key({ kind: held ? 'plain' : 'main', label: t('WBackTo', ctx.siteName), step: 'web-back-site' });
    return [
      ui.banner({ tone: 'note', head: t('WTradingOff') }), hero(ctx, o), basicsPart(ctx, o), describedPart(ctx, o),
      ui.dock({ keys: held ? [site, ui.key({ kind: 'main', label: t('HomeGoOrder'), step: 'home-order', args: { instance: held } })] : [site] })
    ];
  }

  function noTitle() { return ''; }

  /* What a part of the checkout page keeps for itself while the visitor stays on it. */
  function own() { return { folds: {}, typed: null, ticking: null, stepsOpen: false }; }
  function arrive(d, state, was) {
    if (was && was !== state && /\.(verifying|due)$/.test(was)) { d.ticking = 'now'; d.stepsOpen = false; }
    if (/\.(verifying|due)$/.test(state)) d.ticking = null;
  }

  var ENTRY_FAIL = {
    link: { head: 'ErrFormLink', next: 'WPayEntryAgain', site: true },
    notpay: { head: 'PlNotPayLink', next: 'WPayEntryAgain', site: true },
    chain: { head: 'WPayChainOff', site: true, chain: true },
    nonode: { head: 'ErrEP4NOENDPOINT', next: 'ErrECHAINUSAGENext', network: true },
    down: { head: 'ErrECHAINTRANSPORT', next: 'ErrECHAINTRANSPORTNext', retry: true, network: true },
    one: { head: 'ErrECHAINUNREAD', next: 'WPayOneNode', retry: true },
    split: { head: 'ErrECHAINDISAGREE', next: 'ErrECHAINDISAGREENext', retry: true, network: true },
    wrongchain: { head: 'ErrECHAINWRONG', next: 'ErrECHAINWRONGNext', network: true },
    unposted: { head: 'ErrELINKUNPOSTED', next: 'WPayEntryAgain', site: true },
    listing: { head: 'ErrFormListing', next: 'ErrFormListingNext', site: true }
  };

  EW.screen('entry', {
    area: 'pay',
    layout: 'flow',
    states: {
      'entry.opening': { strip: ['pay', 0] },
      'entry.need-key': { layout: 'gate' },
      'entry.fail-link': { layout: 'gate', title: 'PlOpenFailed' },
      'entry.fail-notpay': { layout: 'gate', title: 'PlOpenFailed' },
      'entry.fail-chain': { layout: 'gate' },
      'entry.fail-nonode': { layout: 'gate' },
      'entry.fail-down': { layout: 'gate' },
      'entry.fail-one': { layout: 'gate' },
      'entry.fail-split': { layout: 'gate' },
      'entry.fail-wrongchain': { layout: 'gate' },
      'entry.fail-unposted': { layout: 'gate', title: 'PlOpenFailed' },
      'entry.fail-listing': { layout: 'gate', title: 'PlOpenFailed' }
    },
    render: function (ctx) {
      var e = ctx.d.entry, site = ctx.siteName;
      var toSite = function (kind) { return ui.key({ kind: kind, label: t('WBackTo', site), step: 'web-back-site' }); };
      if (e.state === 'opening') {
        return [ui.busy(t('WPayReading')), ui.skeleton({ kind: 'detail', rows: 1 }), ui.skeleton({ rows: 1 }), ui.skeleton({ rows: 2 })];
      }
      if (e.state === 'need-key') {
        return [
          ui.intro({ icon: 'key', title: t('WPayNeedKey'), sub: t('WPayNeedKeyThen') }),
          ui.dock({ stack: true, keys: [toSite('plain'), ui.key({ kind: 'main', label: t('WizardNext'), go: 'start' })] })
        ];
      }
      var f = ENTRY_FAIL[e.kind];
      var main = f.retry ? ui.key({ kind: 'main', label: t('FlowRetry'), step: 'pl-open' })
        : f.network ? ui.key({ kind: 'main', label: t('WPayGoNetwork'), go: 'set-network' }) : toSite('main');

      var three = f.retry && f.network;
      return [
        ui.result({
          tone: 'failed', head: t(f.head), sub: f.next ? t(f.next) : (f.chain && e.chain ? t('WPayDot2', t('SetNetwork'), e.chain.name) : null),
          extra: ui.box({ align: 'center' }, ui.fold({ summary: t('U3RawError'), body: e.raw }))
        }),
        ui.dock({
          stack: true, keys: [three || f.site ? null : toSite('plain'), main],
          below: three ? ui.box({ dir: 'row', gap: 4, justify: 'middle', wrap: true },
            ui.link({ label: t('WPayGoNetwork'), go: 'set-network' }), ui.link({ label: t('WBackTo', site), step: 'web-back-site' })) : null
        })
      ];
    }
  });

  EW.screen('pay', {
    area: 'pay',
    layout: 'flow',
    strip: ['pay', 0],
    title: noTitle,
    local: own,
    arrive: arrive,
    states: {
      'pay.ready': {},
      'pay.verifying': {},
      'pay.blocked': {},
      'pay.unread': {},
      'pay.untitled': {},
      'pay.private': {},
      'pay.back-refused': {},
      'pay.count-bad': {},
      'pay.seeking': {},
      'pay.followed': {},
      'pay.follow-unread': {},
      'pay.old-held': {},
      'pay.old-full': {},
      'pay.here-full': {},
      'pay.again': {},
      'pay.held-unread': {},
      'pay.qty': {},
      'pay.qty-max': {},
      'pay.qty-one': {},
      'pay.ship': {},
      'pay.store-blocked': {},
      'pay.pick-needed': {},
      'pay.payout-empty': {},
      'pay.payout-bad': {},
      'pay.signed': {},
      'pay.trading-off': { strip: null }
    },
    render: function (ctx) { return ctx.is('trading-off') ? closedPage(ctx) : page(ctx); }
  });

  EW.parts.pay = { page: page, more: more, own: own, arrive: arrive, noTitle: noTitle };
})(window.EW);
