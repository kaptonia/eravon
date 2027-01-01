(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  var M = EW.parts.agent = {};

  M.and = function (names) { return names.reduce(function (a, b) { return t('WAgentAnd', a, b); }); };
  M.names = function (names) { return names.reduce(function (a, b) { return t('WAgentDot', a, b); }); };
  M.on = function (nets) { return nets.filter(function (n) { return n.on; }); };
  M.middle = function (x) { return ui.box({ dir: 'row', justify: 'middle' }, x); };
  M.line = function (text, icon) { return ui.hint(text, { icon: icon || 'info' }); };
  M.good = function (a) { return /^0x[0-9a-fA-F]{40}$/.test(String(a || '').trim()); };
  M.grokKey = function (o) { return ui.key(EW.util.merge({ kind: 'main', icon: 'external', label: t('WAgentToGrok'), step: 'agent-to-grok' }, o || {})); };
  M.copyLine = function (line) {
    var k = ui.key({ icon: 'copy', label: t('OrdersCopy'), onclick: function () { EW.copy(line, function () { ui.ticked(k); }); } });
    return k;
  };
  M.addrWhy = function (why) { return why ? t(why === 'own' ? 'WAgentAddrOwn' : 'WAgentAddrBad') : null; };
  M.pinField = function (ctx, d, busy, wrong) {
    return ui.field({ label: t('IdPin'), type: 'password', eye: !busy, value: d.pin, disabled: busy, autocomplete: 'current-password',
      error: wrong ? t('PinWrongLeft', ctx.vault.triesLeft) : null, oninput: function (v) { d.pin = v; } });
  };

  /* A place for an address. One that is taken is written out in groups of four, to be compared. An empty one has a key at its
     end: the wallet in the page, where there is one, and otherwise what was copied. */
  function addrField(ctx, o) {
    if (o.ok) {
      return ui.box({ gap: 2 },
        ui.box({ dir: 'row', justify: 'between', align: 'center' }, ui.text(o.label, { size: 'sub', strong: true }), ui.link({ label: t('WAgentChange'), step: 'agent-addr', args: { a: '' } })),
        ui.addr(o.value, { copy: false, block: true, ends: true }),
        o.help ? ui.text(o.help, { size: 'sub', tone: 'dim' }) : null);
    }
    var here = EW.walletHere();
    function take(v) { ctx.step('agent-addr', { a: String(v).trim() }); }
    return ui.field({
      label: o.label, value: o.value, placeholder: t('WAgentPastePh'), mono: true, error: o.error, help: o.help,
      action: ui.key({ small: true, label: t(here ? 'WAgentConnect' : 'WAgentPaste'), step: here ? 'agent-connect' : 'agent-paste' }),
      oninput: function (v) { if (M.good(v)) take(v); },
      onenter: take
    });
  }

  M.netRows = function (nets, onpick) {
    var on = M.on(nets);
    return nets.map(function (n) {
      var last = n.on && on.length === 1 && !n.fixed;
      var sub = n.fixed ? t('WAgentNetUsed') : n.on && !n.swap ? t('WAgentNetNoSwap') : last ? t('WAgentNetLast') : null;
      return ui.check({
        label: [n.name, sub ? [EW.h('br'), ui.text(sub, { tag: 'span', size: 'sub', tone: n.on && !n.swap && !n.fixed ? 'warn' : 'dim' })] : null],
        checked: n.on, disabled: n.fixed || last,
        onchange: function (yes) { onpick(nets.map(function (x) { return x.chainId === n.chainId ? EW.util.merge(x, { on: yes }) : x; })); }
      });
    });
  };
  M.ids = function (nets) { return M.on(nets).map(function (n) { return n.chainId; }); };

  /* What the wallet outside is asked to do, one line for each. */
  var CALL = {
    reg: { icon: 'edit', word: 'WAgentCallReg', std: true }, fee: { icon: 'wallet', word: 'WAgentCallFee' }, zero: { icon: 'minus', word: 'WAgentCallZero', std: true },
    limit: { icon: 'shield', word: 'WAgentCallLimit', std: true }, off: { icon: 'shield', word: 'WAgentStLimit', std: true }, lf: { icon: 'scale', word: 'WAgentTopLfWord' }
  };
  /* A short address stays on one line. */
  function whole(a) { return ui.short(a).replace('…', '\u2060…\u2060'); }
  function callSub(c) {
    if (c.id === 'reg') return c.whom ? t('WAgentCallRegSub', c.whom) : t('WAgentCallRegThis');
    if (c.id === 'fee') return t('WAgentCallFeeSub', whole(c.addr));
    if (c.id === 'zero') return t('WAgentCallZeroSub', c.have);
    return t({ limit: 'WAgentCallLimitSub', off: 'WAgentStLimitSub', lf: 'WAgentTopContract' }[c.id]);
  }
  /* o.all: asked for at once, and what is awaited stands at the foot, not in every line. o.whom: to whom it goes. */
  M.callCards = function (cards, o) {
    o = o || {};
    return cards.map(function (card) {
      var list = ui.list(card.calls.map(function (c) {
        var a = CALL[c.id], run = c.state === 'ask' || c.state === 'chain';
        var lead = c.state === 'done' ? ui.text(EW.icon('check-circle', 24), { tone: 'ok', tag: 'span' })
          : run ? ui.spinner(24) : c.state === 'fail' ? ui.text(EW.icon('alert', 24), { tone: 'warn', tag: 'span' }) : EW.icon(a.icon);
        return ui.row({
          lead: lead, title: t(a.word), value: c.amt ? ui.amount(c.amt, { small: true }) : null,
          sub: run && !o.all ? t(c.state === 'ask' ? 'WAgentInWallet' : 'WAgentOnChain') : o.whom ? (a.std ? t('WAgentTo', t('WAgentStd')) : callSub(c)) : callSub(c)
        });
      }));
      return cards.length > 1 ? ui.group({ title: card.name, body: list }) : list;
    });
  };
  /* The network that is next; and the account outside that the calls are for. */
  function nextNet(cards) { return (cards.filter(function (c) { return c.calls.some(function (x) { return x.state !== 'done'; }); })[0] || cards[0]).name; }
  function whomOf(cards) { var c = [].concat.apply([], cards.map(function (x) { return x.calls; })).filter(function (x) { return x.whom; })[0]; return c ? whole(c.whom) : null; }
  M.nowSaid = function (now) { return t(now === 'ask' ? 'WAgentInWallet' : 'WAgentOnChain'); };

  M.stopBar = function (why, o) {
    o = o || {};
    if (why === 'account') return ui.banner({ tone: 'warn', head: t('WPurseAccount'), next: o.whom ? t('WAgentAccountNext', o.whom) : t('WPurseAccountNext') });
    if (why === 'refused') return ui.banner({ tone: 'warn', head: t('WAgentRefused'), next: t('WAgentRefusedNext') });
    if (why === 'half') return ui.banner({ tone: 'warn', head: t('WAgentHalf', o.left), next: t('WAgentHalfNext') });
    if (why === 'chain') return ui.banner({ tone: 'warn', head: t('WAgentWrongNet'), next: t('WAgentWrongNetNext', o.net) });
    if (why === 'eth') return ui.banner({ tone: 'warn', head: t('WAgentNoEth'), next: t('WAgentNoEthNext', o.net) });
    return ui.banner({ tone: 'bad', head: t('WAgentUnread'), next: t('WAgentUnreadNext'), keys: [ui.key({ small: true, icon: 'sync', label: t('LeftRefresh'), step: o.look || 'agent-seen' })] });
  };
  M.phoneDock = function (o) {
    o = o || {};
    return ui.dock({
      keys: [ui.key({ kind: o.again ? 'plain' : 'main', icon: 'external', label: t(o.again ? 'WAgentOpenAgain' : 'WAgentOpenApp'), step: o.step || 'agent-open-app', args: o.args || undefined, busy: !!o.busy, disabled: !!o.off, why: o.off })],
      below: o.more ? M.middle(o.more) : null
    });
  };
  M.scanCard = function (o) {
    return ui.card({ body: ui.box({ align: 'center', gap: 3 }, ui.qr({ code: o.code, label: t('WAgentScan'), live: true }), ui.key({ small: true, icon: 'copy', label: t('WAgentCopyLink'), onclick: function () { EW.copy(o.link); } })) });
  };
  M.waiting = function () { return ui.box({ gap: 1, align: 'center' }, ui.live(t('WAgentPhoneWait')), ui.text(t('WAgentPhoneWaitNext'), { size: 'sub', tone: 'dim', center: true })); };

  EW.strip('agent-buyer', ['WAgentStripSet', 'WAgentStripHand']);
  EW.strip('agent-shop', ['WAgentStripSet', 'WAgentStripGrant', 'WAgentStripHand']);
  M.strip = function (seat, at) { return seat === 'shop' ? ['agent-shop', at] : ['agent-buyer', Math.min(at, 1)]; };

  EW.screen('agent-link', {
    area: 'agent',
    layout: 'gate',
    back: 'home',
    title: function (ctx) { return ctx.is('have', 'have-shop') ? t(ctx.d.seat === 'shop' ? 'WAgentHaveShop' : 'WAgentHaveBuyer') : ''; },
    local: { pick: 'same' },
    does: { 'agent-have-pick': { run: function (a) { EW.host.put('agent-link', { pick: a.v }); } } },
    states: {
      'agent-link': { auto: { step: 'agent-link-go', after: 900, direct: true } },
      'agent-link.expired': {},
      'agent-link.used': {},
      'agent-link.bad-seat': {},
      'agent-link.no-wallet': {},
      'agent-link.locked': {},
      'agent-link.have': {},
      'agent-link.have-shop': {},
      'agent-link.no-site': {}
    },
    render: function (ctx) {
      var d = ctx.d;
      if (ctx.key === ctx.state) return [ui.intro({ icon: 'key', title: t('WAgentTitle'), body: ui.live(t('WAgentLinkReading')) }), ui.dock({ keys: [ui.key({ kind: 'text', label: t('WizardNext'), step: 'agent-link-go' })] })];
      if (ctx.is('have', 'have-shop')) {
        var same = d.pick === 'same', k = d.key;
        var one = function (v, word) { return { name: t(word), sub: t(word + 'Next'), on: d.pick === v, step: 'agent-have-pick', args: { v: v } }; };
        return [
          ui.kvs([[t('WAgentKeyAddr'), ui.short(k.address), { mono: true }], [t(d.seat === 'shop' ? 'SetPayout' : 'WAgentRefundTo'), ui.short(k.to), { mono: true }], [t('SetNetwork'), M.names(k.nets)], [t('WAgentOrders'), String(k.orders)]]),
          ui.options([one('same', 'WAgentHaveSame'), one('new', 'WAgentHaveNew')], t('WAgentTitle')),
          same ? ui.banner({ tone: 'warn', head: t('WAgentHaveWarn'), next: t('WAgentHaveWarnNext') }) : null,
          ui.dock({ keys: [ui.key({ label: t('CfBack'), back: true }), ui.key({ kind: 'main', label: t('WSetupContinue'), step: 'agent-have-go', args: { v: d.pick } })] })
        ];
      }
      if (ctx.is('no-wallet')) {
        return [
          ui.intro({ icon: 'key', title: t('WAgentLinkNoWallet'), sub: t('WAgentLinkNoWalletNext') }),
          ui.dock({ stack: true, keys: [
            ui.key({ label: t('PinRecoverTitle'), go: '=restore', goArgs: { p: 'agent' } }),
            ui.key({ kind: 'main', label: t('WAgentNewWallet'), step: 'NewIdentity' })
          ], below: t('WSetupStartRestoreSub') })
        ];
      }
      if (ctx.is('locked')) {
        return [
          ui.intro({ icon: 'lock', title: t('WAgentLinkLocked'), sub: t('WAgentLinkLockedNext') }),
          ui.dock({ keys: [ui.key({ kind: 'main', label: t('WSetupUnlockTitle'), go: '=unlock' })] })
        ];
      }
      if (ctx.is('no-site')) {
        return [
          ui.result({ tone: 'failed', head: t('WAgentLinkNoSite', ctx.siteName), sub: t('WAgentLinkNoSiteNext') }),
          ui.dock({ keys: [ui.key({ label: t('WBackTo', ctx.siteName), step: 'web-back-site' })] })
        ];
      }
      var w = ctx.is('expired') ? 'WAgentLinkOld' : (ctx.is('used') ? 'WAgentLinkUsed' : 'WAgentLinkSeat');
      return [
        ui.result({ tone: ctx.is('expired') ? 'pending' : 'failed', head: t(w), sub: t(w + 'Next') }),
        ui.dock({ keys: [M.grokKey()] })
      ];
    }
  });

  EW.screen('agent-make', {
    area: 'agent',
    layout: 'gate',
    back: 'home',
    strip: function (ctx) { return M.strip(ctx.d.make.seat, 0); },
    title: function (ctx) { return t(ctx.d.make.seat === 'shop' ? 'WAgentMakeShop' : 'WAgentMakeBuyer'); },
    local: function (d) { return { nets: d.make.nets, limit: d.make.limit, fee: d.make.fee, open: M.on(d.make.nets).length > 1 }; },
    does: {
      /* The wallet may refuse, and a browser may not show what was copied: then the place stays as it was. */
      'agent-connect': { run: function (a, ctx) { EW.walletAddress().then(function (v) { ctx.step('agent-addr', { a: v }); }, function () { EW.toast({ tone: 'warn', head: t('WAgentRefused') }); }); } },
      'agent-paste': { run: function (a, ctx) {
        var clip = window.navigator.clipboard;
        function none() { var f = document.querySelector('#ev-main .ev-field-box--act input'); if (f) f.focus(); }
        if (clip && clip.readText) clip.readText().then(function (v) { if (v.trim()) ctx.step('agent-addr', { a: v.trim() }); else none(); }, none); else none();
      } }
    },
    states: {
      'agent-make.buyer': {},
      'agent-make.buyer-filled': {},
      'agent-make.buyer-bad': {},
      'agent-make.buyer-own': {},
      'agent-make.shop': {},
      'agent-make.shop-filled': {},
      'agent-make.shop-have': {},
      'agent-make.shop-bad': {},
      'agent-make.shop-own': {},
      'agent-make.shop-limit': {}
    },
    render: function (ctx) {
      var d = ctx.d, m = d.make, shop = m.seat === 'shop', ok = M.good(m.to) && !m.why;
      var can = function (keys, no) { return keys.map(function (x) { return ui.row({ compact: true, lead: ui.text(EW.icon(no ? 'close' : 'check'), { tone: no ? 'bad' : 'ok', tag: 'span' }), title: x }); }); };
      var need = t(shop ? 'WAgentNeedPayout' : 'WAgentNeedRefund'), on = M.on(d.nets);
      return [
        ui.card({ body: ui.box({ gap: 5 },
          addrField(ctx, { label: t(shop ? 'SetPayout' : 'WAgentRefundTo'), help: shop ? null : t('WAgentRefundHelp'), value: m.to, ok: ok, error: M.addrWhy(m.why) }),
          shop ? ui.field({ label: t('WAgentLimit'), type: 'number', value: d.limit, help: t('WAgentLimitHelp'), error: m.limitBad ? t('WAgentLimitBad') : null, oninput: function (v) { d.limit = v; } }) : null,
          shop && m.have ? ui.banner({ tone: 'warn', head: t('WAgentHave', m.have), next: t('WAgentHaveNext') }) : null,
          shop ? ui.field({ label: t('WAgentFee'), type: 'number', value: d.fee, help: t('WAgentFeeHelp'), oninput: function (v) { d.fee = v; } }) : null) }),
        ui.list([
          ui.row({ icon: 'globe', title: t('SetNetwork'), value: M.names(on.map(function (n) { return n.name; })), trail: ui.caret('agent:nets', d.open), chevron: false, onclick: function () { d.open = !d.open; ctx.redraw(); } }),
          ui.unfold('agent:nets', d.open, function () {
            return M.netRows(d.nets, function (nets) { d.nets = nets; ctx.redraw(); }).concat(shop && on.length > 1 ? M.line(t('WAgentNetEach')) : []);
          })
        ]),
        ui.group({ title: t('WAgentCan'), rows: can(shop ? [t('WAgentShopCan1'), t('WAgentShopCan2'), t('WAgentBuyerCan2')] : [t('WAgentBuyerCan1'), t('WAgentBuyerCan2')]) }),
        ui.group({ title: t('WAgentCannot'), rows: can(shop ? [t('WAgentShopNot1'), t('WAgentShopNot2', ctx.siteName)] : [t('WAgentBuyerNot1'), t('WAgentBuyerNot2')], true) }),
        ui.box({ gap: 2 }, M.line(t('WAgentXai')), M.line(t('WAgentOnlyMine'), 'link')),
        ui.banner({ tone: 'warn', head: t(shop ? 'WAgentRiskShop' : 'WAgentRiskBuyer'), next: t('WAgentRiskTaken') }),
        ui.dock({ note: ok ? null : need, keys: [ui.key({ label: t('CfBack'), back: true }), ui.key({ kind: 'main', label: t('WSetupContinue'), step: 'agent-next', disabled: !ok, why: need, whyElsewhere: true,
          args: function () { return shop ? { nets: M.ids(d.nets), limit: String(d.limit), fee: String(d.fee) } : { nets: M.ids(d.nets) }; } })] })
      ];
    }
  });

  EW.screen('agent-pass', {
    area: 'agent',
    layout: 'sheet',
    over: 'agent-make.buyer-filled',
    back: 'agent-make',
    title: 'PinGateTitle',
    local: { pin: '' },
    states: {
      'agent-pass.ask': {},
      'agent-pass.wrong': {},
      'agent-pass.busy': { locked: true }
    },
    render: function (ctx) {
      var d = ctx.d, busy = ctx.is('busy'), send = function () { return { pin: d.pin }; };
      var pin = M.pinField(ctx, d, busy, ctx.is('wrong'));
      pin.input.addEventListener('keydown', function (ev) { if (ev.key === 'Enter') ctx.step('agent-build', send()); });
      return [pin, ui.foot({ keys: [ui.key({ label: t('CfBack'), back: true, disabled: busy, quiet: true }), ui.key({ kind: 'main', label: t(d.again ? 'WAgentStripHand' : 'WAgentBuild'), step: 'agent-build', args: send, busy: busy })] })];
    }
  });

  EW.screen('agent-grant', {
    area: 'agent',
    layout: 'gate',
    strip: ['agent-shop', 1],
    title: function (ctx) { return t('WAgentGrantTitle', ctx.d.grant.count); },
    states: {
      'agent-grant.once': {},
      'agent-grant.each': {},
      'agent-grant.have': {},
      'agent-grant.nets': {},
      'agent-grant.asking': {},
      'agent-grant.sending': {},
      'agent-grant.each-1': {},
      'agent-grant.each-2': {},
      'agent-grant.each-3': {},
      'agent-grant.refused': {},
      'agent-grant.half': {},
      'agent-grant.wrong-chain': {},
      'agent-grant.no-eth': {},
      'agent-grant.phone': {},
      'agent-grant.phone-waiting': {},
      'agent-grant.phone-part': {},
      'agent-grant.phone-unread': {},
      'agent-grant.scan': {},
      'agent-grant.done': { auto: { step: 'agent-granted', after: 900 } }
    },
    render: function (ctx) {
      var g = ctx.d.grant, net = nextNet(g.cards), wait = g.now === 'wait', cards = M.callCards(g.cards, { all: g.all });
      if (ctx.is('done')) return [cards, ui.dock({ keys: [ui.key({ kind: 'main', label: t('WizardNext'), step: 'agent-granted' })] })];
      var later = M.middle(ui.link({ label: t('WAgentLater'), step: 'agent-leave' })), out = [];
      if (g.stop) out.push(M.stopBar(g.account ? 'account' : g.stop, { left: g.left, net: net, whom: whomOf(g.cards) }));
      else if (wait) out.push(M.waiting());
      else if (g.way === 'phone') out.push(ui.lead(t('WAgentPhoneWhy')));
      else if (g.way === 'scan') out.push(ui.lead(t('WAgentScanWhy')));
      if (g.way === 'scan') out.push(M.scanCard(g));
      out = out.concat(cards);
      if (g.cards.length === 1) out.push(M.line(t('WAgentDot', t('SetNetwork'), net), 'globe'));

      if (g.way === 'phone') out.push(g.stop ? ui.dock({ below: later }) : M.phoneDock({ again: wait, more: ui.link({ label: t('WAgentLater'), step: 'agent-leave' }) }));
      else if (g.way === 'scan') out.push(ui.dock({ keys: [ui.key({ icon: 'sync', label: t('LeftRefresh'), step: 'agent-seen' })], below: later }));
      else if (g.stop === 'chain') out.push(ui.dock({ keys: [ui.key({ kind: 'main', label: t('WAgentSwitch', net), step: 'agent-switch' })], below: later }));
      else {
        var busy = !!g.now;
        out.push(ui.dock({
          note: busy ? (g.all ? M.nowSaid(g.now) : t('WBusyLeave')) : g.stop === 'half' ? null : g.mode === 'each' ? t('WAgentEach', g.count) : g.cards.length > 1 ? t('WAgentOnceNets') : t('WAgentOnce', g.count),
          keys: [ui.key({ kind: 'main', icon: 'wallet', label: g.stop === 'half' ? t('WAgentGoRest', g.left) : t('WAgentUsePlug'), step: 'agent-send', busy: busy })],
          below: busy ? null : later
        }));
      }
      return out;
    }
  });

  /* Each wallet opens a page by an address of its own form. The one chosen last comes first. */
  var APPS = [['MetaMask', 'metamask'], ['OKX Wallet', 'okx'], ['Trust Wallet', 'trust'], ['Bitget Wallet', 'bitget'], ['Base', 'base'], ['TokenPocket', 'tokenpocket'], ['imToken', 'imtoken']];

  EW.screen('agent-app', {
    area: 'agent',
    layout: 'sheet',
    over: 'agent-grant.phone',
    back: 'agent-grant',
    title: 'WAgentOpenApp',
    does: {
      'agent-app-pick': { run: function (a) { EW.store.set('wallet-app', a.app); EW.host.step('agent-app-go', a); } },
      'agent-app-copy': { run: function (a, ctx) { EW.copy(ctx.d.link); EW.back(); } }
    },
    states: {
      'agent-app': {}
    },
    render: function () {
      var was = EW.store.get('wallet-app'), last = APPS.filter(function (x) { return x[1] === was; });
      return ui.list(last.concat(APPS.filter(function (x) { return x[1] !== was; })).map(function (x) {
        return ui.row({ lead: ui.tile({ img: 'img/wallets/' + x[1] + '.svg' }), title: x[0], value: x[1] === was ? t('WAgentAppLast') : null, step: 'agent-app-pick', args: { app: x[1] } });
      }).concat(ui.row({ lead: ui.tile({ icon: 'copy' }), title: t('WAgentAppOther'), sub: t('WAgentPhoneElse'), chevron: false, step: 'agent-app-copy' })));
    }
  });

  /* The page that is opened inside a wallet: what it is asked to do, to whom, how much. No key and no passcode. */
  EW.screen('agent-wallet', {
    area: 'agent',
    layout: 'gate',
    title: function (ctx) { return ctx.is('done', 'no-wallet', 'stranger', 'bad') ? '' : t('WAgentWpTitle', ctx.d.wp.count); },
    states: {
      'agent-wallet.connect': {},
      'agent-wallet.ready': {},
      'agent-wallet.ready-each': {},
      'agent-wallet.have': {},
      'agent-wallet.asking': {},
      'agent-wallet.sending': {},
      'agent-wallet.each-2': {},
      'agent-wallet.refused': {},
      'agent-wallet.half': {},
      'agent-wallet.wrong-chain': {},
      'agent-wallet.no-eth': {},
      'agent-wallet.nets': {},
      'agent-wallet.no-wallet': {},
      'agent-wallet.stranger': {},
      'agent-wallet.bad': {},
      'agent-wallet.done': {}
    },
    render: function (ctx) {
      var w = ctx.d.wp;
      if (ctx.is('bad')) return ui.result({ tone: 'failed', head: t('WAgentWpBad'), sub: t('WAgentWpBadNext') });
      /* Not what it says it is, or not checked: the wallet is asked nothing. */
      if (ctx.is('stranger')) {
        var odd = { order: 'WAgentWpStrangeOrder', wallet: 'WAgentWpStrangeWallet', unread: 'WAgentWpStrangeUnread' }[w.strange];
        return [
          ui.result({ tone: w.strange === 'unread' ? 'pending' : 'failed', head: t(odd), sub: t(odd + 'Next') }),
          ui.kvs([w.wallet ? [t('WAgentWpWallet'), ui.short(w.wallet), { mono: true }] : null, [t('WAgentKeyAddr'), ui.addr(w.key, { copy: false }), { stack: true }]]),
          w.strange === 'wallet' ? ui.dock({ keys: [ui.key({ label: t('FlowRetry'), step: 'reload' })] }) : null
        ];
      }
      if (ctx.is('no-wallet')) {
        return [
          ui.intro({ icon: 'wallet', title: t('WAgentWpNoWallet'), sub: t('WAgentWpNoWalletNext') }),
          ui.dock({ keys: [ui.key({ kind: 'main', icon: 'copy', label: t('WAgentCopyLink'), onclick: function () { EW.copy(w.link); } })] })
        ];
      }
      var net = nextNet(w.cards), busy = !!w.now, cards = M.callCards(w.cards, { all: w.all, whom: true });
      if (ctx.is('done')) return [ui.result({ tone: 'ok', head: t('WAgentWpDone'), sub: t('WAgentWpDoneNext') }), cards];
      var seen = {}, addrs = [];
      w.cards.forEach(function (card) { card.calls.forEach(function (c) { if (!seen[c.addr]) { seen[c.addr] = 1; addrs.push([CALL[c.id].std ? t('WAgentStd') : callSub(c), ui.addr(c.addr, { copy: false }), { stack: true }]); } }); });
      var key;
      if (!w.wallet) key = ui.key({ kind: 'main', icon: 'wallet', label: t('WAgentWpConnect'), step: 'agent-wp-connect' });
      else if (w.stop === 'chain') key = ui.key({ kind: 'main', label: t('WAgentSwitch', net), step: 'agent-switch' });
      else key = ui.key({ kind: 'main', label: w.stop === 'half' ? t('WAgentGoRest', w.left) : t('WAgentWpConfirm'), step: 'agent-wp-go', busy: busy });
      return [
        ui.lead(t('WAgentWpLead')),
        w.stop ? M.stopBar(w.stop, { left: w.left, net: net }) : null,
        w.first ? ui.banner({ tone: 'warn', head: t('WAgentWpFirst'), next: t('WAgentWpFirstNext') }) : null,
        w.refundOther ? ui.banner({ tone: 'warn', head: t('WAgentWpRefund'), next: t('WAgentWpRefundNext') }) : null,
        w.have ? ui.banner({ tone: 'warn', head: t('WAgentHave', w.have), next: t('WAgentHaveNext') }) : null,
        ui.kvs([w.first ? [t('WAgentKeyAddr'), ui.addr(w.key, { copy: false, ends: true }), { stack: true }] : null, w.refund ? [t('WAgentRefundTo'), ui.addr(w.refund, { copy: false, ends: true }), { stack: true }] : null, w.wallet ? [t('WAgentWpWallet'), ui.short(w.wallet), { mono: true }] : null, [t('SetNetwork'), M.names(w.cards.map(function (c) { return c.name; }))]]),
        cards,
        ui.card({ body: ui.fold({ summary: t('WAgentWpAddrs'), body: ui.kvs(addrs) }) }),
        M.line(t('WAgentWpSafe'), 'shield'),
        ui.dock({ note: busy && w.all ? M.nowSaid(w.now) : w.wallet && !busy && !w.stop && w.count > 1 ? (w.mode === 'each' ? t('WAgentEach', w.count) : w.cards.length > 1 ? t('WAgentOnceNets') : t('WAgentOnce', w.count)) : null, keys: [key] })
      ];
    }
  });

  /* Why the site did not take the key, each in its own words. */
  var WHY = M.WHY = { chain: 'WAgentRegChain', taken: 'WAgentRegTaken', order: 'WAgentRegOrder', down: 'WAgentRegDown', clock: 'WAgentRegClock', key: 'WAgentRegKey', answer: 'WAgentRegAnswer', store: 'WAgentRegStore' };

  EW.screen('agent-register', {
    area: 'agent',
    layout: 'gate',
    strip: function (ctx) { return M.strip(ctx.d.seat, 2); },
    title: 'WAgentRegTitle',
    states: {
      'agent-register': {},
      'agent-register.fail': {},
      'agent-register.clock': {}
    },
    render: function (ctx) {
      var bad = ctx.state !== ctx.key, w = WHY[ctx.d.why] || WHY.down;
      return [
        bad ? ui.banner({ tone: 'bad', head: t(w, ctx.siteName), next: t(w + 'Next', ctx.siteName) }) : null,
        ui.card({ body: ui.steps([
          { word: t('WAgentStepKey'), state: 'done' },
          ctx.d.seat === 'shop' ? { word: t('WAgentStepWallet'), state: 'done' } : null,
          { word: t('WAgentStepReg', ctx.siteName), sub: t('WAgentStepRegSub'), state: bad ? 'fail' : 'run' }
        ].filter(Boolean)) }),
        bad && ctx.d.why === 'taken' ? ui.dock({ keys: [ui.key({ kind: 'main', label: t('WAgentRegTakenGo'), step: 'agent-leave' })] }) : bad ? ui.dock({ keys: [ui.key({ label: t('WAgentLater'), step: 'agent-leave' }), ui.key({ kind: 'main', label: t('FlowRetry'), step: 'agent-reg-again' })] }) : null
      ];
    }
  });

  EW.screen('agent-done', {
    area: 'agent',
    layout: 'gate',
    strip: function (ctx) { return ctx.is('again') ? null : M.strip(ctx.d.seat, 2); },
    states: {
      'agent-done.buyer': {},
      'agent-done.shop': {},
      'agent-done.shop-bound': {},
      'agent-done.again': {},
      'agent-done.sent': {}
    },
    render: function (ctx) {
      var d = ctx.d, copy = function () { return M.copyLine(d.line); };
      if (ctx.is('sent')) {
        return [
          ui.result({ tone: 'ok', head: t('WAgentSentTitle'), sub: t('WAgentSentNext') }),
          ui.dock({ keys: [copy(), ui.key({ kind: 'main', label: t('WizFinish'), step: 'agent-finish' })], below: M.middle(ui.link({ label: t('WAgentToGrok'), step: 'agent-to-grok' })) })
        ];
      }
      return [
        ui.result({ tone: 'ok', head: t(ctx.is('again') ? 'WAgentAgainHead' : 'WAgentDone') }),
        ui.card({ body: ui.addr(d.address, { label: t('WAgentKeyAddr') }) }),
        ui.box({ gap: 2 }, M.line(t('WAgentBackedUp'), 'check'), M.line(t('WAgentSealed'), 'lock')),
        ctx.is('shop')
          ? ui.dock({ note: t('WAgentBindThen', ctx.siteName), keys: [ui.key({ kind: 'main', icon: 'external', label: t('WAgentBind'), step: 'agent-bind' })] })
          : ui.dock({ note: ctx.is('shop-bound') ? t('WAgentBound') : null, keys: [copy(), M.grokKey()] })
      ];
    }
  });
})(window.EW);
