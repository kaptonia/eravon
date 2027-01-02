(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  var K = EW.ord = {};
  K.glue = function (text) {
    return String(text).split(' · ').map(function (part) { return part.length > 30 ? part : part.replace(/ /g, '\u00a0').split('').join('\u2060'); }).join('\u00a0· ');
  };
  K.orderRow = function (ctx, r, step) {
    var lines = [];
    if (r.number) {
      lines.push(ctx.narrow ? K.glue(r.number) : t('WOrdDot', r.number, r.seller));
      if (r.deadline) lines.push(t('WOrdLabelN', t('OrdersColDeadline'), r.deadline));
      if (!ctx.narrow) lines = [lines.length > 1 ? t('WOrdDot', lines[0], lines[1]) : lines[0]];
    } else if (r.deadline || r.turn) {
      lines.push(r.deadline && r.turn ? t('WOrdDot', r.deadline, t('WOrdTurn', r.turn)) : (r.deadline || t('WOrdTurn', r.turn)));
    }
    var marks = [r.past ? ui.tag(r.past, 'grey') : null, r.readOnly ? ui.tag(t('BoReadOnly'), 'grey') : null].filter(Boolean);
    var sub = lines.map(function (w) { return ui.text(w, { size: 'sub', tone: 'dim', tag: 'span' }); });
    if (r.offer) sub.unshift(ui.text(r.offer, { size: 'sub', tone: 'accent', tag: 'span' }));
    if (marks.length && ctx.narrow) sub.push(ui.box({ dir: 'row', gap: 1, wrap: true }, marks));
    return ui.row({
      tile: r.name, title: r.name, sub: ui.box({ gap: marks.length && ctx.narrow ? 1 : 0 }, sub),
      trail: ui.box({ gap: 1, align: 'end' },
        ui.amount(r.amount, { small: true }),
        ui.box({ dir: 'row', gap: 1 }, ctx.narrow ? null : marks, ui.tag(r.say, r.shade))),
      chevron: false, sel: r.number ? 'order:' + r.number : null,
      step: step, args: { instance: r.instance }
    });
  };
  K.actRow = function (r, number, goArgs) {
    if (r.bad) return ui.row({ icon: 'alert', title: r.line, sub: r.name });
    return ui.row({ icon: r.icon || 'check', title: r.event, sub: r['short'],
      value: number ? ui.box({ gap: 0, align: 'end' }, ui.text(r.at, { size: 'sub', tag: 'span' }), ui.text(number, { size: 'cap', tone: 'faint', tag: 'span' })) : r.at,
      chevron: false, go: 'act-sheet', goArgs: goArgs });
  };
  var NOTE_ICON = { confirm: 'box', disputed: 'scale', redraw: 'user', overdue: 'clock', pay: 'wallet', deploy: 'clock', expire: 'clock', owed: 'download', offer: 'scale', ship: 'pin', unread: 'alert' };
  K.noteRow = function (ctx, nt, narrow, bare) {
    var line = t(narrow || ctx.narrow ? nt.words[0] : nt.words[1], nt.args[0], nt.args[1]);
    return ui.row({
      icon: NOTE_ICON[nt.kind] || 'info', title: line, sub: line.indexOf(nt.args[0]) >= 0 ? null : nt.sub, chevron: !bare,
      step: 'home-order', args: { instance: nt.go.instance }
    });
  };
  K.none = function (text) { return ui.list([ui.row({ title: ui.text(text, { size: 'sub', tone: 'dim', center: true }) })]); };
  function dayWord(iso) {
    var month = t('MonthsShort').split(' ')[Number(iso.slice(5, 7)) - 1] || '';
    return t('DayOfMonth', month, Number(iso.slice(8, 10)));
  }
  K.rangeWord = function (from, to) {
    if (from && to) return t('DateRangeSpan', dayWord(from), dayWord(to));
    if (from) return t('DateRangeFrom', dayWord(from));
    if (to) return t('DateRangeTo', dayWord(to));
    return '';
  };
  K.hit = function (s, text, day) {
    if (s.q && String(text).toLowerCase().indexOf(s.q.toLowerCase()) < 0) return false;
    if (s.from && day < s.from) return false;
    if (s.to && day > s.to) return false;
    return true;
  };
  K.stepper = function () {
    var pane = EW.pane;
    return function (name, args) { return EW.host.step(name, args, pane); };
  };
  K.datesBody = function (s, apply) {
    var from = s.from, to = s.to;
    var say = ui.text(s.range || t('WOrdPickSpan'), { size: 'sub', tone: 'dim', center: true });
    return [
      say,
      ui.calendar({ from: from, to: to, onpick: function (a, b) { from = a; to = b; say.textContent = K.rangeWord(a, b); } }),
      ui.foot({ keys: [
        ui.key({ label: t('WOrdLast7'), onclick: function () { apply(EW.today(6), EW.today()); } }),
        ui.key({ label: t('WOrdLast30'), onclick: function () { apply(EW.today(29), EW.today()); } }),
        ui.key({ kind: 'main', label: t('ReadNetSave'), onclick: function () { apply(from, to); } })
      ] })
    ];
  };
  K.searchBar = function (s, hint, step, fill, seg) {
    var walk = K.stepper();
    return [
      ui.box({ dir: 'row', gap: 2 },
        ui.field({
          type: 'search', placeholder: hint, value: s.q,
          oninput: function (v) { s.q = v.trim(); fill(s.q); },
          onenter: function (v) { walk(step, { q: v }); }
        }),
        ui.key({ kind: 'round', icon: 'calendar', label: t('DateRangeKey'), onclick: function () {
          EW.sheet.open({ title: t('DateRangeTitle'), body: K.datesBody(s, function (from, to) { EW.sheet.close(); walk(step, { q: s.q, from: from, to: to }); }) });
        } })),
      seg || null,
      s.range ? ui.box({ dir: 'row' }, ui.chip({ icon: 'calendar', aria: t('WOrdDot', s.range, t('DateRangeClear')), label: s.range, step: step, args: function () { return { q: s.q, from: '', to: '' }; } })) : null,
      s.said ? ui.said(s.said) : null
    ];
  };
  K.liveList = function (rows, none, q) {
    var list = ui.list([]);
    function fill(word) {
      var n = 0;
      list.textContent = '';
      rows.forEach(function (r) { if (K.hit({ q: word }, r.words)) { list.appendChild(r.node); n += 1; } });
      none.hidden = n > 0;
    }
    fill(q || '');
    return { nodes: [list, none], fill: fill };
  };
  K.stateGate = function (ctx) {
    var d = ctx.d;
    if (ctx.is('no-key')) return ui.empty({ icon: 'key', text: d.stateSay.head, key: ui.key({ kind: 'main', label: t('PageFirstRun'), go: 'start' }) });
    if (ctx.is('locked')) return ui.empty({ icon: 'lock', text: d.stateSay.head, key: ui.key({ kind: 'main', label: t('PinGateTitle'), go: 'unlock' }) });
    return null;
  };
  function sectionSay(sec) {
    if (sec.state === 'loading') return ui.skeleton({ rows: 2 });
    if (sec.state === 'unread') return K.none(sec.said || t('SyncNotYet'));
    if (sec.state === 'error') return ui.said(sec.box);
    return null;
  }
  function todoGroup(ctx) {
    var n = ctx.d.notes, rows = n.rows || [];
    var say = sectionSay(n.section);
    return ui.group({
      title: t('PhoneTodo'),
      action: rows.length ? ui.link({ label: t('PhoneAllN', rows.length), go: 'alerts' }) : null,
      rows: !say && rows.length ? rows.slice(0, 3).map(function (nt) { return K.noteRow(ctx, nt, ctx.wide); }) : null,
      body: say || (rows.length ? null : K.none(t('AlertsNone')))
    });
  }
  function ordersGroup(ctx) {
    var d = ctx.d, rows = d.orders || [];
    var going = Number(d.active.figure), done = Number(d.done.figure);
    var all = null;
    if (going > 0) all = ui.link({ label: t('PhoneAllN', d.active.figure), step: 'page', args: { to: 'orders' } });
    else if (done > 0) all = ui.link({ label: t('WOrdLabelN', t('Done'), d.done.figure), step: 'page', args: { to: 'orders' } });

    else if (!d.active.short) all = ui.link({ label: t('WBackTo', ctx.siteName), step: 'web-back-site' });
    return ui.group({
      title: t('NavOrders'), action: all,
      rows: rows.length ? rows.slice(0, 6).map(function (r) { return K.orderRow(ctx, r, 'home-order'); }) : null,
      body: rows.length ? null : K.none(d.active.short || d.notes.section.state === 'unread' ? t('SyncNotYet') : t('OrdersNone'))
    });
  }
  var ACTS_SHOWN = 5;
  function activityGroup(ctx) {
    var a = ctx.d.activity, rows = (a.rows || []).slice(0, ACTS_SHOWN);
    var say = sectionSay(a.section);
    return ui.group({
      title: t('HomeActivity'),
      action: rows.length && a.more ? ui.link({ label: t('HomeActsMore'), go: 'acts' }) : null,
      rows: !say && rows.length ? rows.map(function (r) { return K.actRow(r, '', { p: r.tx }); }) : null,
      body: say || (rows.length ? null : K.none(t('HomeActsNone')))
    });
  }
  function awayNote(d) {
    var a = d.away;
    return ui.box({ gap: 2, align: 'center' },
      ui.text(t('WOrdAway'), { size: 'cap', tone: 'dim', center: true }),
      a.notify === 'on' ? ui.text(t('WOrdNotifyIs', EW.siteName()), { size: 'cap', tone: 'dim', center: true }) : null,
      a.notify === 'off' ? ui.key({ kind: 'text', small: true, label: t('WOrdNotifyOn', EW.siteName()), go: 'set-notify' }) : null);
  }
  function homeLoading() {
    function part(title, rows) { return ui.group({ title: t(title), body: ui.skeleton({ rows: rows }) }); }
    return ui.columns([part('PhoneTodo', 2), part('NavOrders', 2)], [part('HomeActivity', 5)]);
  }

  EW.screen('home', {
    area: 'orders',
    layout: 'tab',
    tab: 'home',
    title: 'NavHome',
    states: {
      'home.ready': {},
      'home.loading': {},
      'home.syncing': {},
      'home.never': {},
      'home.sync-fail': {},
      'home.disagree': {},
      'home.chain-short': {},
      'home.empty': {},
      'home.no-key': {},
      'home.no-store': {},
      'home.locked': {},
      'home.former': {},
      'home.fee-funds': {},
      'home.act-bad': {},
      'home.backup-due': {},
      'home.backup-stale': {},
      'home.notify-off': {},
      'home.notify-on': {},
      'home.notify-none': {}
    },
    render: function (ctx) {
      var d = ctx.d;
      if (ctx.is('loading')) return homeLoading();
      var gate = K.stateGate(ctx);
      if (gate) return gate;
      if (ctx.is('no-store')) return ui.empty({ icon: 'alert', text: d.stateSay.head });

      var s = d.sync, out = [];

      var toNetwork = ui.key({ small: true, label: t('SetNetwork'), go: 'set-network' });
      if (s.state === 'failed' && !ctx.wide) out.push(ui.banner({ tone: 'bad', head: t('SyncFailed'), next: t('HomeUnsyncedNext'), keys: [toNetwork] }));
      if (s.state === 'disagree' && !ctx.wide) out.push(ui.banner({ tone: 'bad', head: t('SyncNextDisagree'), keys: [toNetwork] }));
      if (s.state === 'short') out.push(ui.banner({ tone: 'warn', head: t('HomeChainsShort', s.chains.join(t('ListJoin'))), next: t('HomeUnsyncedNext'), keys: [ui.key({ small: true, label: t('LeftRefresh'), step: 'refresh' })] }));

      if (d.backup.state === 'never' || d.backup.state === 'stale') {
        out.push(ui.banner({
          tone: 'warn', head: d.backup.state === 'never' ? t('WOrdBackupDue') : t('WOrdBackupStale', d.backup.missing),
          keys: [ui.key({ small: true, icon: 'download', label: t('WOrdBackupGet'), go: d.backup.state === 'never' ? '=backup-file' : 'backup-file.stale' })]
        }));
      }

      if (s.state === 'never') {
        out.push(ui.empty({ icon: 'sync', text: t('WriteUnread'), key: ui.key({ icon: 'sync', label: t('LeftRefresh'), step: 'refresh' }) }));
        out.push(awayNote(d));
        return out;
      }
      if (d.former) out.push(ui.banner({ tone: 'note', head: d.former }));

      var left = [todoGroup(ctx)], right = activityGroup(ctx);

      if (d.funds) {
        left.push(ui.list([
          ui.row({ icon: 'wallet', title: t('WOrdFeeFunds'), value: d.funds.eth, sub: d.funds.need ? t('AheadUnder', d.funds.need) : d.funds.chain, go: 'key-balance' })
        ]));
      }
      left.push(ordersGroup(ctx));

      if (s.state === 'syncing') { left = left.map(ui.stale); right = ui.stale(right); }
      out.push(ui.columns(left, right));
      out.push(awayNote(d));
      return out;
    }
  });

  EW.screen('alerts', {
    area: 'orders',
    layout: 'page',
    tab: 'home',
    back: 'home',
    title: 'NavAlerts',
    states: {
      'alerts.ready': {},
      'alerts.empty': {},
      'alerts.loading': {},
      'alerts.unread': {},
      'alerts.fail': {},
      'alerts.handle-fail': {}
    },
    render: function (ctx) {
      var d = ctx.d, n = d.notes, rows = n.rows || [];
      if (n.section.state === 'loading') return ui.skeleton({ rows: 4 });
      if (n.section.state === 'unread') return ui.empty({ icon: 'sync', text: t('WriteUnread'), key: ui.key({ icon: 'sync', label: t('LeftRefresh'), step: 'refresh' }) });
      if (n.section.state === 'error') {
        var box = n.section.box;
        return [ui.banner({ tone: 'bad', head: box.head, next: box.next, detail: box.raw, detailTitle: box.rawTitle, keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'refresh' })] })];
      }
      if (!rows.length) return ui.empty({ icon: 'bell', text: t('AlertsNone') });

      return [
        d.handleFail ? ui.banner({ tone: 'bad', head: t('WOrdHandleFail'), next: t('SyncTryLater') }) : null,
        ui.group({ title: t('PhoneTodo'), rows: rows.map(function (nt) {
          return nt.keeps ? K.noteRow(ctx, nt) : ui.box({ dir: 'row', gap: 1 }, K.noteRow(ctx, nt, false, true), ui.iconKey({ icon: 'check', label: t('HomeHandle'), step: 'note-handle', args: { key: nt.key } }));
        }) }),
        ui.hint(t('WOrdHandleHint'))
      ];
    }
  });

  EW.screen('act-sheet', {
    area: 'orders',
    layout: 'sheet',
    over: 'home.ready',
    back: 'home',
    title: 'HomeActivity',
    states: {
      'act-sheet.ready': {}
    },
    render: function (ctx) {
      var act = ctx.d.act;
      return [
        ui.kvs([
          [t('BoEvent'), act.event],
          [t('OrdersColNo'), act.order],
          [t('WlColTime'), act.minute]
        ]),
        ui.addr(act.tx, { block: true, label: t('WlHash') }),
        act.link ? ui.list([ui.row({ icon: 'external', title: t('OrdersExplorer'), chevron: false, step: 'url-open', args: { url: act.link } })]) : null
      ];
    }
  });

  EW.screen('acts', {
    area: 'orders',
    layout: 'page',
    tab: 'home',
    back: 'home',
    title: 'HomeActsMore',
    states: {
      'acts.ready': {},
      'acts.query': {},
      'acts.ranged': {},
      'acts.empty': {},
      'acts.bad-range': {},
      'acts.picker': { layout: 'sheet', over: 'acts.ready', title: 'DateRangeTitle' }
    },
    render: function (ctx) {
      var s = ctx.d.acts;
      if (ctx.is('picker')) {
        return K.datesBody(s, function (from, to) { EW.router.show('acts.ready', { by: 'go', replace: true, args: { from: from, to: to } }); });
      }
      var rows = s.all.filter(function (r) { return K.hit({ from: s.from, to: s.to }, '', r.minute.slice(0, 10)); }).map(function (r) {
        return { words: r.line + ' ' + r.order, node: K.actRow(r, r.order, { p: r.tx }) };
      });
      var live = K.liveList(rows, ui.empty({ icon: 'search', text: t('HomeActsNone') }), s.q);
      return K.searchBar(s, s.hint, 'home-acts', live.fill).concat(live.nodes);
    }
  });
})(window.EW);
