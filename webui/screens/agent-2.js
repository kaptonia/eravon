(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  var M = EW.parts.agent;

  function unreadWord() { return ui.text(t('SetNotRead'), { tag: 'span', tone: 'faint' }); }

  EW.screen('agent-keys', {
    area: 'agent',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    sel: 'agent-keys',
    title: 'WAgentTitle',
    states: {
      'agent-keys.both': {},
      'agent-keys.buyer': {},
      'agent-keys.shop': {},
      'agent-keys.none': {},
      'agent-keys.loading': {},
      'agent-keys.unread': {},
      'agent-keys.limit-low': {},
      'agent-keys.refill': {},
      'agent-keys.relock': {},
      'agent-keys.unfinished': {},
      'agent-keys.stopping': {}
    },
    render: function (ctx) {
      var d = ctx.d, bar = null;
      if (ctx.is('loading')) return [ui.skeleton({ kind: 'detail', rows: 3 }), ui.skeleton({ kind: 'detail', rows: 4 })];
      if (!d.keys.length && !d.bar) return ui.empty({ icon: 'key', text: t('WAgentNone') });
      function small(label, step, args) { return [ui.key({ small: true, label: label, step: step, args: args })]; }
      if (d.bar === 'unread') bar = ui.banner({ tone: 'bad', head: t('SyncReadFail'), next: t('SyncTryLater'), keys: small(t('FlowRetry'), 'refresh') });
      else if (d.bar === 'refill') bar = ui.banner({ tone: 'warn', head: t('WAgentRefillHead'), next: t('WAgentRefillNext') });
      else if (d.bar === 'relock') bar = ui.banner({ tone: 'warn', head: t('WAgentRelock', ctx.siteName), next: t('WAgentRelockNext'), keys: small(t('WAgentRelockGo'), 'agent-relock') });
      else if (d.bar === 'unfinished') bar = ui.banner({ tone: 'warn', head: t('WAgentUnfinished'), next: t('WAgentUnfinishedNext'), keys: small(t('WAgentGoOn'), 'agent-grant-go') });
      else if (d.bar === 'stopping') bar = ui.banner({ tone: 'warn', head: t('WAgentStopHalf'), next: t('WAgentStopHalfNext', M.and(d.still)), keys: small(t('WAgentStopGo'), 'agent-stop-on') });
      return [bar].concat(d.keys.map(function (k) {
        var shop = k.seat === 'shop', to = function (what) { return { step: 'agent-open', args: { seat: k.seat, what: what } }; };
        function row(o, what) { return ui.row(what ? Object.assign(o, to(what)) : o); }
        /* Two coins stand one under the other. */
        function money(x) { return x ? ui.box({ gap: 0, align: 'end' }, x.split(' \u00b7 ').map(function (one) { return ui.amount(one, { small: true }); })) : unreadWord(); }
        return ui.group({
          title: t(shop ? 'WAgentShop' : 'WAgentBuyer'), note: ui.text(ui.short(k.address), { tag: 'span', mono: true, size: 'sub', tone: 'dim' }),
          rows: [
            row({ icon: 'pin', title: t(shop ? 'SetPayout' : 'WAgentRefundTo'), value: k.to ? ui.short(k.to) : ui.tag(t('WAgentRefill'), 'warn') }, 'change'),
            shop ? row({ icon: 'orders', title: t('WAgentOrders'), value: k.orders === null ? unreadWord() : String(k.orders) })
              : ui.row({ icon: 'orders', title: t('WAgentOrders'), value: k.orders === null ? unreadWord() : String(k.orders), go: 'orders' }),
            shop ? row({ icon: 'shield', title: t('WAgentLimitLeft'), sub: k.low ? ui.text(t('WAgentLow'), { tag: 'span', tone: 'warn' }) : null, value: money(k.limit) }, 'limit') : null,
            row({ icon: 'wallet', title: t('WAgentFeeLeft'), value: money(k.fee) }, 'fee'),
            k.full ? row({ icon: 'globe', title: t('SetNetwork'), sub: M.names(k.nets), value: t('WAgentNetsAll') }) : row({ icon: 'globe', title: t('SetNetwork'), value: M.names(k.nets) }, 'net'),
            row({ icon: 'grok', title: t('WAgentLine') }, 'line'),
            d.bar === 'stopping' && shop ? null : row({ icon: 'close', title: t('WAgentStop'), danger: true, chevron: false }, 'stop')
          ]
        });
      }));
    }
  });

  EW.screen('agent-line', {
    area: 'agent',
    layout: 'sheet',
    tab: 'settings',
    over: 'agent-keys.both',
    back: 'agent-keys',
    title: 'WAgentLine',
    states: {
      'agent-line.buyer': {},
      'agent-line.shop': {}
    },
    render: function (ctx) {
      var d = ctx.d;
      return [
        ui.kvs([[t(d.seat === 'shop' ? 'WAgentMakeShop' : 'WAgentMakeBuyer'), ui.short(d.address), { mono: true }]]),
        ui.box({ gap: 2 }, M.line(t('WAgentLineOnly'), 'lock'), M.line(t('WAgentLineNew'))),
        ui.foot({ keys: [M.copyLine(d.line), M.grokKey()] })
      ];
    }
  });

  /* After a change: Grok Bot uses it only when it has the new text. A shop locks its new address at the site as well. */
  function handBody(ctx, o) {
    return [
      ui.banner({ tone: 'ok', head: o.said }),
      ui.kvs(o.rows),
      ui.text(t('WAgentHandNewSub'), { tone: 'dim' }),
      o.lock ? ui.list([ui.row({ icon: 'lock', title: t('WAgentRelock', ctx.siteName), sub: t('WAgentRelockNext'), chevron: false, step: 'agent-relock' })]) : null,
      ui.foot({ keys: [M.copyLine(o.line), M.grokKey()] })
    ];
  }

  /* A change the site did not take: why, where it is known. */
  function failBar(ctx, word, why) {
    return ui.banner({ tone: 'bad', head: t(word), next: why === 'clock' ? t('WAgentRegClockNext') : why ? t(M.WHY[why], ctx.siteName) : t('SyncTryLater') });
  }

  EW.screen('agent-change', {
    area: 'agent',
    layout: 'sheet',
    tab: 'settings',
    over: 'agent-keys.both',
    back: 'agent-keys',
    title: function (ctx) {
      var c = ctx.d.change, shop = c.seat === 'shop';
      if (ctx.is('done', 'done-shop')) return t('WAgentHandNew');
      if (!c.now) return t(shop ? 'WAgentRefillPayout' : 'WAgentRefillRefund');
      return t(shop ? 'WAgentChangePayout' : 'WAgentChangeRefund');
    },
    local: function (d) { return { to: d.change.to, pin: '' }; },
    states: {
      'agent-change.buyer': {},
      'agent-change.shop': {},
      'agent-change.refill': { over: 'agent-keys.refill' },
      'agent-change.refill-shop': { over: 'agent-keys.refill' },
      'agent-change.bad': {},
      'agent-change.own': {},
      'agent-change.wrong': {},
      'agent-change.busy': { locked: true },
      'agent-change.fail': {},
      'agent-change.done': {},
      'agent-change.done-shop': { over: 'agent-keys.relock' }
    },
    render: function (ctx) {
      var d = ctx.d, c = d.change, shop = c.seat === 'shop', busy = ctx.is('busy'), word = t(shop ? 'SetPayout' : 'WAgentRefundTo');
      if (ctx.is('done', 'done-shop')) return handBody(ctx, { said: t('WAgentChanged'), rows: [[word, ui.addr(c.to, { copy: false }), { stack: true }]], lock: shop, line: c.line });
      return [
        ctx.is('fail') ? failBar(ctx, 'WAgentChangeFail', c.why) : null,
        c.now ? ui.kvs([[t('WAgentNow'), ui.short(c.now), { mono: true }]]) : null,
        ui.field({ label: c.now ? t(shop ? 'WAgentNewPayout' : 'WAgentNewRefund') : word, value: d.to, mono: true, placeholder: t('WAgentPastePh'), disabled: busy,
          error: M.addrWhy(ctx.is('bad') ? 'bad' : ctx.is('own') ? 'own' : null), oninput: function (v) { d.to = v; } }),
        M.pinField(ctx, d, busy, ctx.is('wrong')),
        ui.hint(t('WAgentChangeOnly'), { icon: 'info' }),
        ui.foot({ keys: [
          ui.key({ label: t('CfBack'), back: true, disabled: busy, quiet: true }),
          ui.key({ kind: 'main', label: t(ctx.is('fail') ? 'FlowRetry' : 'ReadNetSave'), step: 'agent-save-to', busy: busy, args: function () { return { to: String(d.to).trim(), pin: d.pin }; } })
        ] })
      ];
    }
  });

  EW.screen('agent-net', {
    area: 'agent',
    layout: 'sheet',
    tab: 'settings',
    over: 'agent-keys.both',
    back: 'agent-keys',
    title: function (ctx) { return t(ctx.is('done') ? 'WAgentHandNew' : 'WAgentNetAdd'); },
    local: function (d) { return { nets: d.net.nets, pin: '' }; },
    states: {
      'agent-net.buyer': {},
      'agent-net.shop': {},
      'agent-net.none': {},
      'agent-net.wrong': {},
      'agent-net.busy': { locked: true },
      'agent-net.fail': {},
      'agent-net.done': {}
    },
    render: function (ctx) {
      var d = ctx.d, n = d.net, busy = ctx.is('busy'), shop = n.seat === 'shop', on = M.on(d.nets);
      var fresh = on.filter(function (x) { return !x.fixed; }), names = function (l) { return l.map(function (x) { return x.name; }); };
      if (ctx.is('done')) return handBody(ctx, { said: t('WAgentNetAdded', M.and(n.added)), rows: [[t('SetNetwork'), M.names(names(M.on(n.nets)))]], line: n.line });
      return [
        ctx.is('fail') ? failBar(ctx, 'WAgentNetFail', n.why) : null,
        ctx.is('none') && !fresh.length ? ui.banner({ tone: 'warn', head: t('WAgentNetPick') }) : null,
        ui.list(M.netRows(d.nets, function (nets) { d.nets = nets; ctx.redraw(); })),
        M.pinField(ctx, d, busy, ctx.is('wrong')),
        ui.hint(shop ? t('WAgentTwo', t('WAgentNetOnly'), t('WAgentNetShop')) : t('WAgentNetOnly'), { icon: 'info' }),
        ui.foot({ note: busy ? t('WAgentNetCheck') : null, keys: [
          ui.key({ label: t('CfBack'), back: true, disabled: busy, quiet: true }),
          ui.key({ kind: 'main', label: t(ctx.is('fail') ? 'FlowRetry' : 'ReadNetSave'), step: 'agent-net-save', busy: busy, args: function () { return { nets: M.ids(d.nets), pin: d.pin }; } })
        ] })
      ];
    }
  });

  EW.screen('agent-stop', {
    area: 'agent',
    layout: 'sheet',
    tab: 'settings',
    over: 'agent-keys.both',
    back: 'agent-keys',
    title: function (ctx) { return t(ctx.d.stop.seat === 'shop' ? 'WAgentStopAskShop' : 'WAgentStopAskBuyer'); },
    local: { pin: '' },
    states: {
      'agent-stop.shop': {},
      'agent-stop.buyer': {},
      'agent-stop.buyer-idle': {},
      'agent-stop.wrong': {},
      'agent-stop.busy': { locked: true }
    },
    render: function (ctx) {
      var d = ctx.d, s = d.stop, shop = s.seat === 'shop', busy = ctx.is('busy');
      return [
        ui.steps([
          shop ? { word: t('WAgentStLimit'), sub: t('WAgentStLimitSub') } : null,
          s.idle ? null : { word: t('WAgentStSwap'), sub: t('WAgentStSwapSub') },
          { word: t('WAgentStReturn'), sub: t('WAgentStReturnRest', ui.short(s.to)) }
        ].filter(Boolean)),
        s.idle ? M.line(t('WAgentStopIdle')) : ui.box({ gap: 2 },
          M.line(t('WAgentStopFirst'), 'orders'),
          M.line(shop ? t('WAgentStopWhere') : t('WAgentStopUnseen', ctx.siteName), shop ? 'external' : 'info'),
          M.line(t('WAgentStopPublic'))),
        s.idle ? null : ui.banner({ tone: 'warn', head: t('WAgentStopRace') }),
        M.pinField(ctx, d, busy, ctx.is('wrong')),
        ui.foot({ keys: [
          ui.key({ label: t('CfBack'), back: true, disabled: busy, quiet: true }),
          ui.key({ kind: 'main', danger: true, label: t('WAgentStop'), step: 'agent-stop-go', busy: busy, args: function () { return { pin: d.pin }; } })
        ] })
      ];
    }
  });

  function stepWord(s, to) {
    if (s.id === 'limit') return { word: t('WAgentStLimit'), sub: t('WAgentStLimitSub') };
    if (s.id === 'declare') return { word: t('WAgentSwDeclare') };
    if (s.id === 'accede') return { word: t('WAgentSwAccede') };
    if (s.id === 'consent') return { word: t('WAgentSwConsent', s.n), sub: t('WAgentSwConsentSub') };
    return { word: t('WAgentStReturn'), sub: t('WAgentStReturnRest', ui.short(to)) };
  }
  /* One group for each network; its head says whether the old key still works there. */
  function netGroup(st, n) {
    return ui.group({
      title: n.name,
      action: st.idle ? null : ui.tag(t(n.off ? 'WAgentOldOff' : 'WAgentOldOn'), n.off ? 'ok' : 'warn'),
      body: ui.card({ body: ui.steps(n.steps.map(function (s) {
        var w = stepWord(s, st.to);
        if (s.state === 'ask' || s.state === 'chain') w.sub = t(s.state === 'ask' ? 'WAgentInWallet' : 'WAgentOnChain');
        w.state = s.state === 'ask' || s.state === 'chain' ? 'run' : s.state;
        return w;
      })) })
    });
  }
  /* Where it stopped; and whether the old key works now. */
  var STUCK = { wallet: 'WAgentStuckWallet', fee: 'WAgentStuckFee', half: 'WAgentStuckHalf', node: 'WAgentStuckNode', consent: 'WAgentStuckConsent', back: 'WAgentStuckReturn', net: 'WAgentStuckNet' };

  EW.screen('agent-stopping', {
    area: 'agent',
    layout: 'gate',
    back: 'agent-keys',
    title: function (ctx) { return t(ctx.d.stop.seat === 'shop' ? 'WAgentStopShop' : 'WAgentStopBuyer'); },
    states: {
      'agent-stopping.limit': {},
      'agent-stopping.limit-asking': {},
      'agent-stopping.limit-waiting': {},
      'agent-stopping.declare': {},
      'agent-stopping.accede': {},
      'agent-stopping.consent': {},
      'agent-stopping.return': {},
      'agent-stopping.stuck-wallet': {},
      'agent-stopping.stuck-fee': {},
      'agent-stopping.stuck-half': {},
      'agent-stopping.stuck-site': {},
      'agent-stopping.stuck-node': {},
      'agent-stopping.stuck-consent': {},
      'agent-stopping.stuck-return': {},
      'agent-stopping.nets': {},
      'agent-stopping.taken': {}
    },
    render: function (ctx) {
      var st = ctx.d.stop, shop = st.seat === 'shop', early = st.stuck === 'node' && st.nets.every(function (n) { return n.steps.every(function (s) { return s.state === 'wait'; }); }), word = early ? 'WAgentStuckOrders' : STUCK[st.stuck], groups = st.nets.map(function (n) { return netGroup(st, n); }), x = st.taken;
      if (x) {
        return [
          ui.banner({ tone: 'bad', head: t('WAgentTaken'), next: t('WAgentTakenNext', M.and(st.nets.map(function (n) { return n.name; }))) }),
          x.orders.length ? ui.group({ title: t('WAgentTakenOrders'), rows: x.orders.map(function (o) { return ui.row({ tile: o.title, title: o.title, sub: t(shop ? 'WAgentTakenShop' : 'WAgentTakenBuyer'), value: ui.amount(o.amount, { small: true }) }); }) }) : null,
          ui.box({ gap: 2 },
            M.line(t('WAgentTakenPaid', ui.short(st.to)), 'lock'),
            shop ? M.line(t('WAgentTakenLimit'), 'shield') : null),
          ui.kvs([[t('WAgentTakenKey'), ui.short(x.key), { mono: true }], [t('WAgentFeeLeft'), x.fee]]),
          ui.dock({ stack: true, keys: [
            ui.key({ icon: 'external', label: t('WAgentTakenTell', ctx.siteName), step: 'agent-relock' }),
            ui.key({ kind: 'main', label: t('WAgentTakenGo'), step: 'agent-stop-on' })
          ] })
        ];
      }
      var at = st.nets.filter(function (n) { return n.steps.some(function (s) { return s.id === 'limit' && s.state === 'fail'; }); })[0] || st.nets[0];
      var bar = /^(chain|eth|account)$/.test(st.stop || '') ? M.stopBar(st.stop, { net: at.name }) : word ? ui.banner({ tone: 'warn', head: t(word, st.head), next: t(word + 'Next', st.short) }) : null;
      /* The site was asked which orders the key has signed, and says nothing: the owner need not wait for it. */
      if (st.stuck === 'site') {
        return [
          ui.banner({ tone: 'warn', head: t('WAgentStuckSite', ctx.siteName), next: t('WAgentStuckSiteNext', ctx.siteName) }),
          M.line(t('WAgentStopUnseen', ctx.siteName), 'info'),
          groups,
          ui.dock({ stack: true, keys: [
            ui.key({ label: t('WAgentStopUnasked', ctx.siteName), step: 'agent-stop-unasked' }),
            ui.key({ kind: 'main', label: t('WAgentStopAskAgain'), step: 'agent-stop-on' })
          ] })
        ];
      }
      if (ctx.is('limit', 'limit-waiting', 'limit-asking', 'stuck-wallet')) {
        var waiting = ctx.is('limit-waiting');
        return [
          bar,
          waiting ? M.waiting() : null,
          st.way === 'scan' ? M.scanCard(st) : null,
          groups,
          ctx.is('limit-asking') ? ui.dock({ note: t('WBusyLeave'), keys: [ui.key({ kind: 'main', icon: 'wallet', label: t('WAgentUsePlug'), busy: true })] })
            : st.way === 'phone' ? M.phoneDock({ again: waiting })
              : st.way === 'scan' ? ui.dock({ keys: [ui.key({ icon: 'sync', label: t('LeftRefresh'), step: 'agent-seen' })] })
                : ui.dock({ keys: [ui.key({ kind: 'main', icon: 'wallet', label: t('WAgentUsePlug'), step: 'agent-send' })] })
        ];
      }
      if (!word) return [groups, ui.dock({ note: t('WBusyLeave') })];
      var fee = st.stuck === 'fee' || st.stuck === 'net';
      return [bar, groups, ui.dock({ keys: [ui.key({ kind: 'main', label: t(fee ? 'WAgentStopFee' : 'WAgentStopGo'), step: fee ? 'agent-stop-fee' : 'agent-stop-on' })] })];
    }
  });

  EW.screen('agent-stopped', {
    area: 'agent',
    layout: 'gate',
    back: 'agent-keys',
    states: {
      'agent-stopped.shop': {},
      'agent-stopped.buyer': {},
      'agent-stopped.idle': {},
      'agent-stopped.nets': {},
      'agent-stopped.taken': {}
    },
    render: function (ctx) {
      var e = ctx.d.end, shop = e.seat === 'shop', nets = M.and(e.nets);
      var rows = [
        e.open ? [t('WAgentStoppedOpen', e.open), t(shop ? 'WAgentStoppedOpenApp' : 'WAgentStoppedOpenDo')] : null,
        e.paid ? [t('WAgentStoppedPaid', e.paid), t('WAgentStoppedPaidDo')] : null,
        [t('WAgentStoppedFee'), M.and(e.fees)],
        [t('WAgentStoppedTo'), ui.short(e.to), { mono: true }],
        e.next ? [t('WAgentNewKey'), ui.short(e.next), { mono: true, copy: e.next }] : null
      ];
      return [
        ctx.is('taken') ? ui.result({ tone: 'pending', head: t(shop ? 'WAgentStoppedTaken' : 'WAgentStoppedTakenBuyer'), sub: t('WAgentTakenNext', nets) })
          : ui.result({ tone: 'ok', head: t('WAgentStopped'), sub: e.next ? t('WAgentStoppedOff', nets) : t('WAgentStoppedIdle') }),
        ui.kvs(rows),
        ui.list([ui.row({ icon: 'external', title: t('WAgentDisconnect', ctx.siteName), chevron: false, step: 'agent-disconnect' })]),
        e.open && shop ? ui.box({ gap: 2 }, M.line(t('WAgentStoppedHow')), M.line(t('WAgentStoppedNewGrok'), 'grok')) : M.line(t('WAgentAgain')),
        ui.dock({ keys: [e.rebuild ? ui.key({ kind: 'main', label: t('WAgentRebuild'), step: 'agent-rebuild' }) : ui.key({ kind: 'main', label: t('WizFinish'), step: 'agent-finish' })] })
      ];
    }
  });

  /* What Grok Bot, the page of keys, or a stop that ran out of fees asks the owner to add. The core works out how much and to where. */
  var typing = null;
  function relink(ctx, v) {
    clearTimeout(typing);
    typing = setTimeout(function () { if (Number(v) > 0 && EW.router.cur.def.key === 'agent-topup') ctx.step('agent-top-limit', { limit: String(v) }); }, 500);
  }

  EW.screen('agent-topup', {
    area: 'agent',
    layout: 'gate',
    back: 'home',
    title: function (ctx) { var x = ctx.d.top; return !x || ctx.is('unknown', 'unread', 'passed', 'enough') ? '' : t(x.what === 'lf' ? 'WAgentTopLf' : x.what === 'limit' ? 'WAgentTopLimit' : 'WAgentTopFee'); },
    local: { limit: null },
    does: {
      /* A wallet that is opened by a link or a code is asked for what stands in the link: what was typed goes there first. */
      'agent-top-app': { run: function (a, ctx) { ctx.step('agent-top-limit', a).then(function (x) { if (x && x.ok) EW.host.step('agent-open-app'); }); } }
    },
    states: {
      'agent-topup.loading': {},
      'agent-topup.lf': {},
      'agent-topup.fee': {},
      'agent-topup.limit': {},
      'agent-topup.asking': {},
      'agent-topup.waiting': {},
      'agent-topup.refused': {},
      'agent-topup.arrived': {},
      'agent-topup.enough': {},
      'agent-topup.unknown': {},
      'agent-topup.passed': {},
      'agent-topup.unread': {}
    },
    render: function (ctx) {
      var d = ctx.d, x = d.top;
      if (ctx.is('loading')) return [ui.skeleton({ kind: 'detail', rows: 3 }), ui.dock({ below: M.middle(ui.live(t('WAgentTopReading'))) })];
      function out(tone, word, arg) {
        return [
          ui.result({ tone: tone, head: t(word), sub: t(word + 'Next', arg) }),
          x && x.order ? ui.list([ui.row({ tile: x.order.title, title: x.order.title, sub: x.order.number, value: ui.amount(x.order.amount, { small: true }) })]) : null,
          ui.dock({ keys: [ctx.is('unread') ? ui.key({ kind: 'main', label: t('FlowRetry'), step: 'agent-top-read' }) : M.grokKey()] })
        ];
      }
      if (ctx.is('enough')) return out('ok', 'WAgentTopEnough', x.amt);
      if (ctx.is('unknown')) return out('failed', 'WAgentTopUnknown');
      if (ctx.is('passed')) return out('pending', 'WAgentTopPassed');
      if (ctx.is('unread')) return out('failed', 'WAgentTopUnread');

      var w = x.what, lf = w === 'lf', limit = w === 'limit', asking = ctx.is('asking'), waiting = ctx.is('waiting'), got = ctx.is('arrived');
      var status = asking ? { text: t('WAgentInWallet'), tone: 'blue', live: true } : waiting ? { text: t(limit ? 'WAgentOnChain' : 'WAgentTopWait'), tone: 'blue', live: true }
        : got ? { text: t(limit ? 'WAgentTopLimitDone' : 'WAgentTopArrived'), tone: 'ok' } : null;
      var line = got ? (limit && x.then === 'keys' ? null : t({ stop: 'WAgentTopArrivedStop', keys: 'WAgentTopWhyOwn', grok: 'WAgentTopArrivedNext' }[x.then]))
        : x.due ? t('WAgentDot', t('WAfterPair', t('BoApplyBy'), x.due.at), ui.leftWords(x.due.left)) : null;
      var hero = ui.hero({
        center: true, title: x.order && !limit ? x.order.title : t(x.seat === 'shop' ? 'WAgentMakeShop' : 'WAgentMakeBuyer'),
        sub: t(lf ? 'WAgentTopLfWord' : limit ? 'WAgentLimitLeft' : 'WlFee'), amount: x.amt, status: status, lines: [line]
      });
      var rows = ui.kvs([
        x.order && !limit ? [t('OrdersColNo'), x.order.number] : null,
        [t('SetNetwork'), x.net],
        limit ? null : [t(lf ? 'WAgentTopContract' : 'WAgentTopKey'), ui.addr(x.to, { ends: true }), { stack: true }]
      ]);
      if (got) return [hero, rows, ui.dock({ keys: [x.then === 'grok' ? M.grokKey() : ui.key({ kind: 'main', label: t(x.then === 'stop' ? 'WAgentStopGo' : 'WizFinish'), step: 'agent-top-done' })] })];
      var why = lf ? 'WAgentTopWhyLf' : !x.swap ? 'WAgentTopWhyFeeOp' : { grok: 'WAgentTopWhyFee', stop: 'WAgentTopWhyStop', keys: 'WAgentTopWhyOwn' }[x.then];
      var busy = asking || waiting, dock, want = d.limit === null ? x.limit : d.limit, fits = !limit || Number(want) > 0;
      if (x.way === 'scan') dock = ui.dock({ keys: [ui.key({ icon: 'sync', label: t('LeftRefresh'), step: 'agent-top-read' })] });
      else if (x.way === 'phone') dock = M.phoneDock({ again: waiting, busy: asking, step: limit ? 'agent-top-app' : null, args: limit ? { limit: String(want) } : null, off: fits ? null : t('WAgentLimitBad') });
      else dock = ui.dock({ note: busy ? t('WBusyLeave') : null, keys: [ui.key({ kind: 'main', icon: 'wallet', label: t(limit ? 'WAgentUsePlug' : 'WAfterFeeExtInjected'), step: 'agent-pay', busy: busy, disabled: !busy && !fits, why: t('WAgentLimitBad'), whyElsewhere: true, args: function () { return limit ? { limit: String(d.limit === null ? x.limit : d.limit) } : {}; } })] });
      return [
        hero,
        ctx.is('refused') ? M.stopBar(x.stop || 'refused', { net: x.net, left: 1, look: 'agent-top-read' }) : null,
        x.way === 'scan' ? M.scanCard(x) : null,
        limit && !busy ? ui.card({ body: ui.field({ label: t('WAgentTopLimitNew'), type: 'number', value: want, help: t('WAgentTopLimitHelp'), error: fits || d.limit === null ? null : t('WAgentLimitBad'), oninput: function (v) { var was = fits; d.limit = v; if (Number(v) > 0 !== was) ctx.redraw(); if (x.way === 'scan') relink(ctx, v); } }) }) : null,
        rows,
        limit ? null : M.line(t(why)),
        dock
      ];
    }
  });
})(window.EW);
