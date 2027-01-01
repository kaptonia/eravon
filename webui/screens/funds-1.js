(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  EW.strip('funds', ['WFundsStripSave', 'WFundsStripReceipt', 'WFundsStripAddress']);
  function copyText(text, done, node) {
    function old() {
      if (!node) { EW.copy(text); done(null); return; }
      var ok = false;
      try {
        var sel = window.getSelection(), range = document.createRange();
        range.selectNodeContents(node);
        sel.removeAllRanges();
        sel.addRange(range);
        ok = document.execCommand('copy');
        sel.removeAllRanges();
      } catch (e) { ok = false; }
      done(!!ok);
    }
    var clip = window.navigator && window.navigator.clipboard;
    if (clip && clip.writeText) clip.writeText(String(text)).then(function () { done(true); }, old);
    else old();
  }
  function payHead(o) {
    return ui.hero({
      center: true, lead: o.mark ? ui.mark(o.mark) : null, title: o.title,
      sub: o.stage ? t('WFundsDot', t('WFundsPayNext', o.stage), t('WFundsOnNet', o.chain)) : (o.sub || t('WFundsOnNet', o.chain)), amount: o.amount, status: o.status, warn: o.warn, body: o.body,
      lines: [o.n > 1 ? t('WFundsManyLine', o.n, o.each) : null].concat(o.lines || []).filter(Boolean)
    });
  }
  function gateHead(d) {
    var b = d.bill;
    return payHead({ title: b.title, chain: b.chain, n: b.n, each: b.each, amount: b.amount, status: { text: t('PlSignedUnpaid'), tone: 'blue' } });
  }
  EW.parts.payHead = payHead;
  /* The order that is being paid for. The page that takes a payment up again borrows the step of the one before it. */
  EW.steps({ 'pay-leave': { run: function (a, ctx) { EW.host.step('pay-later', {}, null, ctx && ctx.key === 'pay-resume' ? 'order-save' : null); } } });
  function links() {
    var all = Array.prototype.slice.call(arguments).filter(Boolean);
    return all.length ? ui.box({ dir: 'row', gap: 4, justify: 'middle', wrap: true }, all) : null;
  }

  EW.screen('order-save', {
    area: 'funds',
    layout: 'flow',
    strip: ['funds', 0],
    title: function () { return ''; },
    cancel: { step: 'pay-later' },
    local: { ticked: false },
    arrive: function (d, state) { if (state === 'order-save.busy') d.ticked = false; },
    states: {
      'order-save.need': {},
      'order-save.busy': {},
      'order-save.saved': {},
      'order-save.unticked': {},
      'order-save.fail': {},
      'order-save.batch': {}
    },
    render: function (ctx) {
      var d = ctx.d, s = d.save;
      var got = s.state === 'saved' || s.state === 'kept';
      var n = d.bill.n;

      return [
        gateHead(d),
        s.state === 'fail' ? ui.banner({ tone: 'bad', head: t('WFundsSaveFail') }) : null,
        (ctx.is('unticked') && !d.ticked) ? ui.banner({ tone: 'warn', head: t('WFundsSaveUnticked') }) : null,
        ui.group({
          title: t('WFundsSaveTitle'),
          body: ui.card({ body: [
            ui.doc({ name: s.file, sub: n > 1 ? t('WFundsSaveBatch', n) : null, trail: got ? ui.tag(t('WFundsSaveGot'), 'ok') : null }),
            ui.text(t('WFundsSaveLead'), { size: 'sub', tone: 'dim' }),
            got ? ui.check({ label: t('WFundsSaveKept'), checked: d.ticked, onchange: function (on) { d.ticked = on; ctx.redraw(); } }) : null
          ] })
        }),
        got
          ? ui.dock({
            keys: [ui.key({ kind: 'main', label: t('WizardNext'), step: 'pack-kept', args: function () { return { ticked: d.ticked }; } })],
            below: links(ui.link({ label: t('WFundsSaveAgain'), step: 'pack-save' }))
          })
          : ui.dock({ keys: [ui.key({ kind: 'main', icon: 'download', label: t('WFundsSaveGet'), step: 'pack-save', busy: s.state === 'busy' })] })
      ];
    }
  });

  EW.screen('receipt-hand', {
    area: 'funds',
    layout: 'flow',
    strip: ['funds', 1],
    title: function () { return ''; },
    cancel: { step: 'pay-later' },
    local: { copied: false, copyFailed: false, kept: false },
    states: {
      'receipt-hand.busy': {},
      'receipt-hand.held': {},
      'receipt-hand.told': {},
      'receipt-hand.retry': {},
      'receipt-hand.unread': {},
      'receipt-hand.fail': {},
      'receipt-hand.noshop': {},
      'receipt-hand.bad': {},
      'receipt-hand.lapsed': {}
    },
    render: function (ctx) {
      var d = ctx.d, r = d.receipt, site = ctx.siteName;
      var next = function (o) { return ui.key(EW.util.merge({ kind: 'main', label: t('WizardNext'), step: 'bo-open' }, o || {})); };

      var head = gateHead(d);
      var paper = function (trail, say, more) {
        return ui.group({ title: t('WFundsHandTitle'), body: ui.card({ body: [
          ui.doc({ name: r.text, brief: !(d.copyFailed && !d.copied), icon: 'file', sub: t('PlCompanyReceipt'), trail: trail || null }), more || null,
          say ? ui.text(say, { size: 'sub', tone: 'dim' }) : null
        ] }) });
      };
      var tick = function () { return ui.text(EW.icon('check-circle', 24), { tone: 'ok', tag: 'span' }); };

      if (ctx.is('busy')) return [head, paper(ui.spinner(24), t('WFundsHandBusy', site))];
      if (ctx.is('retry', 'unread')) return [head, paper(ui.spinner(24), t('WFundsRcpBusy'), ui.progress(100 * r.tries / r.of, t('WFundsRcpBusy')))];
      if (ctx.is('held')) return [head, paper(tick(), t('WFundsHandHeld', site)), ui.dock({ keys: [next()] })];
      if (ctx.is('told')) return [head, paper(tick(), t('WFundsRcpTold')), ui.dock({ keys: [next()] })];
      if (ctx.is('bad')) {
        return [
          head,
          ui.banner({ tone: 'bad', head: t('WFundsRcpBad'), detail: r.raw }),
          paper(),
          ui.dock({ keys: [ui.key({ label: t('HomeGoOrder'), step: 'pay-later' })] })
        ];
      }
      if (ctx.is('lapsed')) {
        return [
          head,
          ui.banner({ tone: 'warn', head: t('WFundsRcpLapsed') }),
          paper(),
          ui.dock({ keys: [ui.key({ kind: 'main', label: t('PlAgainFresh'), step: 'pl-fresh' })] })
        ];
      }

      var failed = ctx.is('fail');
      var byHand = d.copyFailed && !d.copied;
      if (r.checked) return [head, paper(tick(), t('WFundsHandChecked', site)), ui.dock({ keys: [next()] })];
      var whole = paper(d.copied ? tick() : null);
      var doCopy = function () {
        copyText(r.text, function (sure) { d.copied = sure === true; d.copyFailed = !d.copied; ctx.redraw(); }, whole.querySelector('bdi'));
      };
      var again = links(ui.link({ label: t('PlCopyReceipt'), onclick: doCopy }));
      return [
        head,
        failed
          ? ui.banner({ tone: 'bad', head: t('WFundsRcpFail'), detail: r.raw, keys: [ui.key({ small: true, label: t('WFundsRcpRetry'), step: 'receipt-hand' })] })
          : ui.banner({ tone: 'warn', head: t('WFundsRcpNoshop') }),
        whole,
        byHand ? ui.hint(t('WCopyFail'), { icon: 'warn' }) : null,
        byHand ? ui.list([ui.check({ label: t('WFundsRcpKept'), checked: d.kept, onchange: function (on) { d.kept = on; ctx.redraw(); } })]) : null,
        d.copied ? ui.dock({ keys: [next()], below: again })
          : byHand ? ui.dock({ note: d.kept ? null : t('WFundsRcpKeptFirst'), keys: [next({ disabled: !d.kept, why: t('WFundsRcpKeptFirst'), whyElsewhere: true })], below: again })
            : ui.dock({ note: t('WFundsHandCopyFirst'), keys: [ui.key({ kind: 'main', icon: 'copy', label: t('PlCopyReceipt'), onclick: doCopy })] })
      ];
    }
  });
  /* What is paid on another network does not reach this order. */
  function onlyThis(chain, coin) { return ui.banner({ tone: 'warn', head: t('WFundsOnlyThis', chain, coin), next: t('WFundsWrongNet') }); }
  EW.parts.onlyThis = onlyThis;
  function helpBlock(d) {
    var say = function (x) { return ui.text(x, { size: 'sub', tone: 'dim' }); };
    return ui.box({ gap: 2, align: 'start' },
      say(t('WFundsAnyWallet')),
      d.helpOpen ? say(t('WFundsOtherToken')) : null,
      ui.link({ label: t(d.helpOpen ? 'ToastHideDetail' : 'ToastDetail'), step: 'help' }));
  }
  function copyKey(ctx, text) {
    var done = !!ctx.d.copied;
    return ui.key({
      wide: true, icon: done ? 'check' : 'copy', label: t(done ? 'SaidCopiedAddress' : 'IdDoCopy'),
      onclick: function () { copyText(text, function (sure) { if (sure) ctx.step('copy'); }); }
    });
  }
  function arrived(o) {
    var num = function (m) { return parseFloat(m.shown); };
    return [
      ui.kvs([[t('BoArrived'), ui.box({ dir: 'row', gap: 1, align: 'center' },
        EW.h('bdi', { dir: 'ltr' }, t('WFundsOf', o.have.shown.split(' ')[0], o.all.shown)),
        ui.iconKey({ icon: 'sync', label: t('NavRefresh'), step: 'refresh', busy: o.reading }))]], { plain: true }),
      ui.progress(100 * num(o.have) / num(o.all), t('BoArrived'), { name: 'funds:arrived' })
    ];
  }
  function arrivalSlot(ctx) {
    var d = ctx.d, w = d.watch;
    function retry() { return [ui.key({ small: true, label: t('FlowRetry'), step: 'refresh' })]; }
    if (w.state === 'unread') return ui.banner({ tone: 'bad', head: t('SetReadFailedNow', w.why), keys: retry() });
    if (w.state === 'disagree') return ui.banner({ tone: 'bad', head: t('ErrECHAINDISAGREE'), keys: retry() });
    return arrived({ have: d.budget.have, all: d.price, reading: w.state === 'reading' });
  }
  function waitStatus(w) {
    if (w.state === 'unread' || w.state === 'disagree') return { text: t('OrdersWordAwaitPay'), tone: 'blue' };
    return { text: t(w.arrived === 'part' ? 'WFundsPartWord' : 'WFundsWaiting'), tone: 'blue', live: true };
  }
  function payCard(ctx, o) {
    var code = ui.qr({ code: o.code, label: t('BoPayScan'), live: o.live });
    var addr = [ui.addr(o.instance, { big: true, block: true, copy: false, ends: true, label: t('BoPayAddr') }), copyKey(ctx, o.instance)];
    var only = onlyThis(o.chain, o.coin);
    return ui.card({ body: EW.band() === 'phone' ? [o.slot, only].concat(addr, code, o.help || null)
      : [o.slot, only, ui.box({ dir: 'row', gap: 5, align: 'center' }, code, ui.box({ gap: 3, grow: true }, addr, o.help || null))] });
  }
  /* A page cannot see whether a wallet took the address: still being here a moment later says none did. */
  function openWallet(screen, uri) {
    EW.leave(uri);
    setTimeout(function () { if (document.visibilityState === 'visible') EW.host.put(screen, { noWallet: true }); }, 1500);
  }
  function noWalletNote() {
    return ui.box({ gap: 0 }, ui.text(t('WFundsNoWallet'), { tone: 'warn', strong: true }), ui.text(t('BoNoWalletNext')));
  }
  function orderHead(d, mute) {
    return payHead({ title: d.head.title, chain: d.basics.chain, amount: d.head.amount, status: mute ? null : { text: d.head.say, tone: d.head.shade } });
  }
  function lockedView(ctx) {
    var g = ctx.d.gate;
    var kept = g.save.state === 'kept';
    return [
      orderHead(ctx.d),
      ui.banner({ tone: 'note', head: t('WFundsGate'), icon: 'lock' }),
      ui.dock({ keys: [ui.key({ kind: 'main', label: t(kept ? 'WFundsHandTitle' : 'WFundsSaveTitle'), go: kept ? 'receipt-hand' : 'order-save' })] })
    ];
  }
  function stoppedView(ctx) {
    var d = ctx.d, f = d.flags, b = d.budget;
    var site = ui.key({ kind: 'main', label: t('WBackTo', ctx.siteName), step: 'web-back-site' });
    var order = links(ui.link({ label: t('HomeGoOrder'), step: 'pay-leave' }));
    if (f.depositShort) {
      return [
        orderHead(d),
        ui.banner({ tone: 'warn', head: b.sub }),
        cancelRow(d),
        ui.dock({ keys: [ui.key({ label: t('WFundsLater'), step: 'pay-leave' }), ui.key({ icon: 'sync', label: t('NavRefresh'), step: 'refresh' })] })
      ];
    }
    if (f.lapsed) return [orderHead(d), ui.banner({ tone: 'note', head: b.sub }), ui.dock({ keys: [site], below: order })];

    return [orderHead(d, true), ui.banner({ tone: 'bad', head: b.sub }), ui.dock({ keys: [site], below: f.revoked ? null : order })];
  }
  /* Where a question to the wallet stands, as the core says it. It alone knows when the wallet may be asked again. */
  EW.parts.purse = function (asked, chain, step) {
    var at = { on: asked === 'idle' || asked === 'refused' || asked === 'chain' || asked === 'account', busy: asked === 'asking', said: null };
    var again = [ui.key({ small: true, label: t('WPurseAgain'), step: step })];
    if (asked === 'sent') at.said = ui.banner({ tone: 'note', icon: 'clock', head: t('WPurseSent'), next: t('WPurseLater'), keys: again });
    if (asked === 'silent') at.said = ui.banner({ tone: 'warn', head: t('WPurseSilent'), next: t('WPurseSilentNext'), keys: again });
    if (asked === 'refused') at.said = ui.banner({ tone: 'warn', head: t('WAfterFeeExtRefused') });
    if (asked === 'chain') at.said = ui.banner({ tone: 'warn', head: t('WAfterFeeExtWrongChain', chain) });
    if (asked === 'account') at.said = ui.banner({ tone: 'warn', head: t('WPurseAccount'), next: t('WPurseAccountNext') });
    return at;
  };
  function cancelRow(d) {
    var k = d.budget.keys.filter(function (x) { return x.act === 'cancel'; })[0];
    return k ? ui.list([ui.row({ title: k.label, sub: k.why, danger: true, step: 'pay-take-back', args: { to: 'cancel' } })]) : null;
  }

  EW.screen('pay-address', {
    area: 'funds',
    layout: 'flow',
    strip: ['funds', 2],
    title: function () { return ''; },
    cancel: { step: 'pay-stop' },
    local: { copied: false, helpOpen: false, leaving: false, noWallet: false },
    does: {
      'copy': { run: function () { EW.host.put('pay-address', { copied: true }); setTimeout(function () { EW.host.put('pay-address', { copied: false }); }, 2400); } },
      'help': { run: function (a, ctx) { EW.host.put('pay-address', { helpOpen: !ctx.d.helpOpen }); } },
      'wallet': { run: function (a, ctx) { openWallet('pay-address', ctx.d.budget.uri); } },
      'pay-stop': { run: function (a, ctx) {
        var d = ctx.d;
        if (d.gate.address && d.budget.form === 'pay' && !d.leaving && (d.watch.state === 'ok')) EW.host.put('pay-address', { leaving: true });
        else EW.host.step('pay-leave');
      } },
      'pay-stay': { run: function () { EW.host.put('pay-address', { leaving: false }); } }
    },
    states: {
      'pay-address.wait': {},
      'pay-address.injected': {},
      'pay-address.reading': {},
      'pay-address.part': {},
      'pay-address.unread': {},
      'pay-address.disagree': {},
      'pay-address.deposit-short': {},
      'pay-address.shut': {},
      'pay-address.lapsed-empty': {},
      'pay-address.revoked-empty': { cancel: { step: 'web-back-site' } },
      'pay-address.locked': { strip: ['funds', 0] }
    },
    render: function (ctx) {
      var d = ctx.d, b = d.budget;
      if (ctx.is('locked')) return lockedView(ctx);
      if (b.form !== 'pay') return stoppedView(ctx);
      /* Until the chain was read just now there is no address to pay. */
      if (!d.instance) {
        return [
          orderHead(d),
          ui.card({ body: d.watch.state === 'unread' || d.watch.state === 'disagree' ? arrivalSlot(ctx) : ui.busy(t('OrdersWordReading')) }),
          cancelRow(d),
          ui.dock({ keys: [ui.key({ label: t('WFundsLater'), step: 'pay-leave' })] })
        ];
      }
      /* A wallet in the page is offered only where there is one and the core can ask it. Without one, a computer shows the
         code to scan and a phone opens the wallet. */
      var mine = d.injected && EW.walletHere(), purse = mine ? EW.parts.purse(d.purse, d.basics.chain, 'wallet-injected') : null;
      return [
        d.leaving ? ui.banner({
          tone: 'note', head: t('WFundsLeave'),
          keys: [ui.key({ small: true, label: t('PlAgainPay'), step: 'pay-stay' }), ui.key({ small: true, label: t('WFundsLater'), step: 'pay-leave' })]
        }) : null,

        payHead({
          title: d.head.title, chain: d.basics.chain, stage: ctx.args.stage, amount: b.sub, status: waitStatus(d.watch),
          lines: [
            d.watch.arrived === 'part' ? t('WFundsPartLeft', d.owe.shown) : null,
            t('WFundsPair', t('SetOpenWindow'), t('WFundsDot', d.basics.openBy.at, ui.leftWords(d.basics.openBy.left))), t('WFundsLapseBack')
          ]
        }),
        purse ? purse.said : null,
        payCard(ctx, { slot: arrivalSlot(ctx), code: b.code, instance: d.instance, chain: d.basics.chain, coin: d.basics.coin, live: d.watch.state !== 'unread' && d.watch.state !== 'disagree', help: helpBlock(d) }),
        ui.kvs([[t('BoRefundTo'), ui.addr(d.basics.refundTo, { copy: false }), { stack: true }]]),
        cancelRow(d),
        d.leaving ? null : ui.hint(t('WFundsLeave'), { icon: 'info' }),

        ui.dock({
          stack: true, note: d.noWallet ? noWalletNote() : purse && purse.busy ? ui.live(t('WAfterFeeExtAsking')) : (!purse || purse.on) && d.fuel && d.watch.arrived !== 'part' ? t(mine ? 'WFundsTwo' : 'WFundsThen', d.head.amount, d.fuel.usdc) : null,
          keys: [
            ui.key({ kind: EW.band() === 'phone' && !mine ? 'main' : 'plain', icon: 'external', label: t('BoOpenInWallet'), step: 'wallet' }),
            purse && (purse.on || purse.busy) ? ui.key({ kind: 'main', icon: 'wallet', label: t(EW.band() === 'phone' ? 'WFundsPayInApp' : 'WFundsPayInjected'), step: 'wallet-injected', busy: purse.busy }) : null
          ],
          below: d.leaving ? null : links(ui.link({ label: t('WFundsLater'), step: 'pay-leave' }))
        })
      ];
    }
  });
  function batchOrderOf(ctx) { return ctx.d.batch.at > 1 ? 'order.wait-open' : 'order.pay'; }
  function batchRows(ctx, k, o) {
    var d = ctx.d;
    o = o || {};
    return d.batch.rows.slice(0, o.to !== undefined ? o.to : d.batch.rows.length).map(function (r, i) {
      var paid = i < k - 1;
      var wordy = !paid && o.words;
      return ui.row({
        title: r.number, sub: wordy ? t('PlSignedUnpaid') : r.short, value: d.item.amount.shown,
        trail: wordy ? null : ui.tag(t(paid ? 'BoArrived' : 'OrdersWordAwaitPay'), paid ? 'ok' : 'blue')
      });
    });
  }

  EW.screen('pay-batch', {
    area: 'funds',
    layout: 'flow',
    strip: ['funds', 2],
    title: function () { return ''; },
    cancel: { step: 'pl-stop' },
    local: { receiptsCopied: false, noWallet: false, copied: false },
    does: {
      'wallet': { run: function (a, ctx) { openWallet('pay-batch', ctx.d.now.uri); } },
      'copy': { run: function () { EW.host.put('pay-batch', { copied: true }); } }
    },
    states: {
      'pay-batch.list': {},
      'pay-batch.k-of-n': {},
      'pay-batch.done': {},
      'pay-batch.stopped': {},
      'pay-batch.back-long': {},
      'pay-batch.one-only': {},
      'pay-batch.count-bad': {}
    },
    render: function (ctx) {
      var d = ctx.d, b = d.batch, k = b.at;
      var copyWord = t(d.receiptsCopied ? 'SaidCopied' : 'PlCopyAll');
      function doCopyAll() { copyText(b.receipts, function (sure) { if (sure) { d.receiptsCopied = true; ctx.redraw(); } }); }
      var toOrder = ui.link({ label: t('HomeGoOrder'), go: batchOrderOf(ctx) });

      if (ctx.is('k-of-n')) {
        var cur = b.rows[Math.min(k, b.n) - 1];
        var paidRows = batchRows(ctx, k, { to: k - 1 });
        return [
          payHead({ title: d.item.title, sub: t('WFundsDot', t('PlOrderKN', Math.min(k, b.n), b.n), d.item.chain), amount: d.item.amount, status: { text: t('WFundsWaiting'), tone: 'blue', live: true } }),
          payCard(ctx, {
            slot: arrived({ have: d.now.have, all: d.item.amount }),
            code: d.now.code, instance: cur.instance, chain: d.item.chain, coin: d.item.coin, live: true,
            help: ui.text(t('WFundsAnyWallet'), { size: 'sub', tone: 'dim' })
          }),
          paidRows.length ? ui.list(paidRows) : null,
          ui.hint(t('WFundsLeave'), { icon: 'info' }),
          ui.dock({
            note: d.noWallet ? noWalletNote() : null,
            keys: [ui.key({ kind: 'main', icon: 'external', label: t('BoOpenInWallet'), step: 'wallet' })],
            below: links(ui.link({ label: t('WFundsLater'), step: 'pl-stop' }))
          })
        ];
      }
      if (ctx.is('done', 'back-long')) {
        return [
          payHead({ mark: 'ok', title: d.item.title, chain: d.item.chain, amount: d.total, status: { text: t('PlAllPaidN', b.n), tone: 'ok' } }),
          b.backLong ? ui.banner({ tone: 'warn', head: t('PlBackTooLong'), next: t('PlBackTooLongNext') }) : null,
          ui.list(batchRows(ctx, b.n + 1)),
          EW.parts.fuelCard(d.fuel, d.item.chain),
          b.backLong ? ui.dock({ keys: [ui.key({ kind: 'main', icon: d.receiptsCopied ? 'check' : 'copy', label: copyWord, onclick: doCopyAll })], below: links(toOrder) })
            : d.back ? ui.dock({ keys: [ui.key({ kind: 'main', label: t('WBackTo', ctx.siteName), step: 'pl-back' })], below: links(toOrder) })
              : ui.dock({ keys: [ui.key({ kind: 'main', label: t('HomeGoOrder'), go: batchOrderOf(ctx) })] })
        ];
      }
      if (ctx.is('stopped')) {
        return [
          payHead({ title: d.item.title, chain: d.item.chain, amount: d.total, status: { text: t('PlPlacedN', k - 1, b.n), tone: 'blue' }, n: b.n, each: d.item.amount.shown }),
          ui.card({ body: [ui.progress(100 * (k - 1) / b.n, t('PlPlacedN', k - 1, b.n), { name: 'funds:batch' }), ui.list(batchRows(ctx, k, { words: true }))] }),
          ui.dock({
            keys: [ui.key({ kind: 'main', label: t('PlMoreN', b.n - k + 1), step: 'pl-count' })],
            below: links(ui.link({ label: copyWord, onclick: doCopyAll }), toOrder)
          })
        ];
      }

      return [
        d.countBad ? ui.banner({ tone: 'warn', head: t('PlCountBad') }) : null,
        payHead({
          title: d.item.title, chain: d.item.chain, amount: d.total, n: b.n, each: d.item.amount.shown, status: { text: t('PlSignedUnpaid'), tone: 'blue' },
          lines: b.n > 1 ? [t('PlSeparateN', b.n)] : null
        }),
        d.oneOnly ? ui.list([ui.row({ title: t('PlQuantity'), value: String(d.count), disabled: true, why: t('ErrEPAYCOUNTSTAGED') })]) : null,
        ui.list(batchRows(ctx, 1)),
        ui.dock({ keys: [ui.key({ kind: 'main', label: t('WizardNext'), step: 'bo-open' })] })
      ];
    }
  });
})(window.EW);
