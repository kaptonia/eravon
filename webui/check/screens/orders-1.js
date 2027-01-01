(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake;
  var K = SIM.ord = {};
  K.ST = {
    'pay': { word: 'OrdersWordAwaitPay', shade: 'blue', due: 46, span: 72, pre: 'pay', turn: 'BoTurnYou' },
    'pay-part': { word: 'OrdersWordAwaitPay', shade: 'blue', due: 46, span: 72, pre: 'pay', turn: 'BoTurnYou' },
    'pay-locked': { word: 'OrdersWordAwaitPay', shade: 'blue', due: 46, span: 72, pre: 'pay', turn: 'BoTurnYou' },
    'trading-off': { word: 'OrdersWordAwaitPay', shade: 'blue', due: 46, span: 72, pre: 'pay', turn: 'BoTurnYou' },
    'short-deposit': { word: 'OrdersWordAwaitPay', shade: 'blue', due: 46, span: 72, pre: 'short', turn: 'IdSeatAuthor' },
    'short-old': { word: 'OrdersWordAwaitPay', shade: 'blue', pre: 'short', past: true },
    'wait-open': { word: 'OrdersStateReady', shade: 'warn', due: 20, span: 72, pre: 'wait', turn: 'IdSeatAuthor' },
    'lapsed-open': { word: 'BoStateLapsedOpen', shade: 'warn', due: -3, span: 72, pre: 'lapsed', turn: 'BoTurnYou' },
    'revoked-open': { word: 'BoStateRevokedOpen', shade: 'warn', pre: 'lapsed', turn: 'BoTurnYou' },
    'stage-off': { word: 'BoStateStageOff', shade: 'warn', pre: 'stageOff', turn: 'BoTurnYou' },
    'ended': { word: 'OrdersStateExpired', shade: 'grey', pre: 'ended', done: true },
    'budget-fail': { word: 'OrdersWordAwaitPay', shade: 'blue', pre: 'error' },
    'await-accept': { word: 'OrdersWordAwaitAccept', shade: 'ok', due: 20, span: 24, turn: 'PlCands' },
    'await-redraw': { word: 'OrdersFacePendingRedraw', shade: 'warn', due: 9, span: 24, turn: 'PlCands' },
    'await-delivery': { word: 'OrdersWordAwaitDelivery', shade: 'ok', due: 70, span: 168, turn: 'IdSeatAuthor' },
    'await-confirm': { word: 'OrdersWordAwaitConfirm', shade: 'ok', due: 51, span: 72, turn: 'BoTurnYou' },
    'confirm-handed': { word: 'OrdersWordConfirmHanded', shade: 'ok', due: 51, span: 72, turn: 'IdSeatAuthor' },
    'confirm-passed': { word: 'OrdersWordConfirmPassed', shade: 'warn', due: -5, span: 72, turn: 'BoTurnAnyone' },
    'disputed': { word: 'OrdersWordDisputed', shade: 'warn', due: 120, span: 168, turn: 'PlCands' },
    'judge-overdue': { word: 'OrdersWordJudgeOverdue', shade: 'warn', due: -6, span: 168, turn: 'BoTurnAnyone' },
    'delivery-overdue': { word: 'OrdersWordDeliveryOverdue', shade: 'warn', due: -4, span: 168, turn: 'BoTurnAnyone' },
    'accept-overdue': { word: 'OrdersWordAcceptOverdue', shade: 'warn', due: -2, span: 24, turn: 'BoTurnAnyone' },
    'completed': { word: 'Done', shade: 'grey', done: true },
    'ruled': { word: 'OrdersWordRuled', shade: 'grey', done: true },
    'settled': { word: 'OrdersWordSettled', shade: 'grey', done: true },
    'refunded': { word: 'OrdersWordRefunded', shade: 'grey', done: true },
    'lapsed': { word: 'OrdersWordLapsed', shade: 'grey', done: true },
    'expired': { word: 'OrdersStateExpired', shade: 'grey', done: true },
    'cancelled': { word: 'OrdersStateCancelled', shade: 'grey', done: true },
    'not-synced': { word: 'SyncNotYet', shade: 'grey' },
    'unknown': { word: 'OrdersStateUnread', shade: 'bad' }
  };
  var SCENE_KIND = { signed: 'pay', paid: 'wait-open', opened: 'await-delivery', confirm: 'await-confirm', disputed: 'disputed', ruled: 'ruled', closed: 'completed' };
  K.sceneKind = function (scene) { return SCENE_KIND[scene && scene.order] || 'await-confirm'; };
  var PLACED = [-26, -98, -240];
  K.book = function (lite, kinds) {
    var ks = kinds || [K.sceneKind(lite.scene), 'await-delivery', 'completed'];
    return fake.orders().slice(0, ks.length).map(function (o, i) {
      return { i: i, o: o, kind: ks[i], st: K.ST[ks[i]], readOnly: false, past: !!K.ST[ks[i]].past, offer: false };
    });
  };
  K.argN = function () {
    var c = SIM.router && SIM.router.cur;
    var n = c && c.args ? Number(c.args.n) : 0;
    return n === 1 || n === 2 ? n : 0;
  };
  K.gate = function (door) {
    return {
      backup: door !== 'backup',
      save: { state: door === 'backup' || door === 'save' ? 'need' : 'kept' },
      receipt: { state: door ? 'idle' : 'held' },
      address: !door
    };
  };
  K.doorOf = function (gate) {
    if (!gate) return 'save';
    if (gate.backup === false) return 'backup';
    if (gate.address === true) return '';
    return gate.save && gate.save.state === 'kept' ? 'receipt' : 'save';
  };
  K.argDoor = function () {
    var c = SIM.router && SIM.router.cur;
    var d = c && c.args ? c.args.door : '';
    return d === 'backup' || d === 'receipt' ? d : 'save';
  };
  K.doorLeft = function (door) {
    var s = SIM.session;
    if (s.backup && (door === 'backup' || door === 'save')) door = 'receipt';
    if (door === 'receipt' && s.receipt) door = '';
    return door;
  };
  var seen = { scene: null, door: '' };
  K.seeDoor = function (door) { seen = { scene: SIM.scene().id, door: door }; };
  K.explorer = function (kind, value) { return 'https://explorer.example/' + kind + '/' + value; };
  /* Which sample order a row on this page stands for. */
  function who(a, ctx) {
    var d = ctx.d, found = null;
    (d.orders || []).concat(d.all || []).forEach(function (r) { if (r.instance === a.instance) found = { n: r.i, kind: r.kind }; });
    ((d.notes && d.notes.rows) || []).forEach(function (r) { if (!found && r.go.instance === a.instance) found = { n: r.n, kind: r.okind }; });
    return found || { n: 0, kind: 'await-confirm' };
  }
  function doorFor(a, ctx) {
    var w = who(a, ctx), st = K.ST[w.kind];
    if (!st || st.pre !== 'pay' || w.kind === 'pay-part') return '';
    var door = '';
    if (ctx.shell.backup && ctx.shell.backup.done === false) door = 'backup';
    else if (ctx.vault.backup && ctx.vault.backup.stale) door = 'save';
    else if (!w.n && seen.scene === SIM.scene().id) door = seen.door;
    return K.doorLeft(door);
  }
  K.openStep = {
    to: function (a, ctx) { return doorFor(a, ctx) ? 'order.pay-locked' : 'order.' + who(a, ctx).kind; },
    args: function (a, ctx) {
      var n = who(a, ctx).n, o = n ? { n: n } : {};
      var door = doorFor(a, ctx);
      if (door && door !== 'save') o.door = door;
      return o;
    }
  };
  K.hrow = function (e) {
    var st = e.st, o = e.o;
    return {
      instance: o.instance, name: o.name, amount: o.amount,
      deadline: st.due !== undefined ? fake.at(st.due) : '', turn: st.turn ? t(st.turn) : '',
      say: t(st.word), shade: st.shade, past: e.past ? t('OrdersPastPill') : null,
      readOnly: e.readOnly, seller: o.sellerLabel, source: e.readOnly ? 'scan' : 'file',
      i: e.i, kind: e.readOnly ? 'read-only' : e.kind
    };
  };
  K.lrow = function (e) {
    var r = K.hrow(e);
    r.number = e.o.number;
    r.offer = e.offer ? t('BoOfferHere') : null;
    r.lfGap = null;
    r.done = !!e.st.done;
    r.day = fake.day(PLACED[e.i]);
    return r;
  };
  var OPENED = ['OrdersEvOpened', 'OrdersEvSeated'];
  var DELIVERED = OPENED.concat(['OrdersEvDeliveryClaimed']);
  var IN_DISPUTE = DELIVERED.concat(['OrdersEvDisputed', 'OrdersEvCommitted']);
  var EVENTS = {
    'await-accept': ['OrdersEvOpened'], 'await-redraw': OPENED, 'accept-overdue': OPENED,
    'await-delivery': OPENED, 'delivery-overdue': OPENED,
    'await-confirm': DELIVERED, 'confirm-handed': DELIVERED, 'confirm-passed': DELIVERED,
    'disputed': IN_DISPUTE, 'judge-overdue': IN_DISPUTE,
    'completed': DELIVERED.concat(['OrdersEvConfirmed', 'OrdersEvClosed']),
    'ruled': IN_DISPUTE.concat(['OrdersEvRuled', 'OrdersEvClosed']),
    'settled': DELIVERED.concat(['OrdersEvDisputed', 'OrdersEvSettled', 'OrdersEvClosed']),
    'refunded': DELIVERED.concat(['OrdersEvDisputed', 'OrdersEvClosed']),
    'lapsed': IN_DISPUTE.concat(['OrdersEvLapsed', 'OrdersEvClosed'])
  };
  var EVENT_ICON = {
    OrdersEvOpened: 'wallet', OrdersEvSeated: 'user', OrdersEvDeliveryClaimed: 'box', OrdersEvDisputed: 'alert', OrdersEvCommitted: 'attach',
    OrdersEvConfirmed: 'check', OrdersEvClosed: 'check-circle', OrdersEvRuled: 'scale', OrdersEvSettled: 'check', OrdersEvLapsed: 'clock'
  };
  var NEWEST = [-2, -19, -52];
  function shortName(name) {
    var s = String(name || '');
    if (/[^\x00-\x7f]/.test(s)) return s.slice(0, 10);
    if (s.length <= 20) return s;
    var cut = s.slice(0, 20);
    return (cut.lastIndexOf(' ') > 8 ? cut.slice(0, cut.lastIndexOf(' ')) : cut).replace(/[\s,;:]+$/, '');
  }
  K.eventsOf = function (e) {
    var evs = EVENTS[e.kind] || [];
    return evs.map(function (key, k) {
      var hours = NEWEST[e.i] - (evs.length - 1 - k) * 7.3;
      return {
        line: t('WOrdActLine', shortName(e.o.name), t(key)), at: fake.at(hours), minute: fake.minute(hours),
        order: e.o.number, tx: k % 2 ? fake.hash.tx2 : fake.hash.tx, link: K.explorer('tx', k % 2 ? fake.hash.tx2 : fake.hash.tx), bad: false,
        event: t(key), icon: EVENT_ICON[key], name: e.o.name, 'short': shortName(e.o.name) + (shortName(e.o.name) === e.o.name ? '' : '…'), instance: e.o.instance, n: e.i, hours: hours
      };
    }).reverse();
  };
  K.acts = function (book) {
    var all = [];
    book.forEach(function (e) { all = all.concat(K.eventsOf(e)); });
    return all.sort(function (a, b) { return b.hours - a.hours; });
  };
  K.explorer = function (kind, value) { return 'https://explorer.example/' + kind + '/' + value; };
  var NOTE_OF = {
    'pay': ['pay', 'PhoneBhNotePay', 'BhNotePay'], 'pay-part': ['pay', 'PhoneBhNotePay', 'BhNotePay'], 'pay-locked': ['pay', 'PhoneBhNotePay', 'BhNotePay'],
    'wait-open': ['deploy', 'PhoneBhNotePaid', 'BhNotePaid', true],
    'lapsed-open': ['expire', 'BhNoteExpired', 'BhNoteExpired'],
    'await-redraw': ['redraw', 'PhoneBhNoteRedraw', 'BhNoteRedraw'],
    'await-confirm': ['confirm', 'PhoneBhNoteConfirm', 'BhNoteConfirm'],
    'confirm-passed': ['overdue', 'PhoneBhNoteConfirmPassed', 'BhNoteConfirmPassed'],
    'delivery-overdue': ['overdue', 'PhoneBhNoteDeliveryOverdue', 'BhNoteDeliveryOverdue'],
    'accept-overdue': ['overdue', 'PhoneBhNoteAcceptOverdue', 'BhNoteAcceptOverdue'],
    'disputed': ['disputed', 'PhoneBhNoteDisputed', 'BhNoteDisputed'],
    'ruled': ['owed', 'PhoneBhNoteOwed', 'BhNoteOwed']
  };
  K.noteOf = function (e) {
    var spec = NOTE_OF[e.kind];
    if (!spec && e.kind === 'await-delivery' && e.o.ship) spec = ['ship', 'ShipNote', 'ShipNote', true];
    if (!spec) return null;
    var x = e.st.due !== undefined ? fake.at(e.st.due) : '';
    if (spec[0] === 'pay') x = e.o.amount.shown;
    if (spec[0] === 'owed') x = fake.money(parseFloat(e.o.amount.shown) / 2).shown;
    return {
      key: spec[0] + ':' + e.o.instance, kind: spec[0], line: t(spec[2], e.o.name, x), sub: e.o.name,
      keeps: !!spec[3], flow: '', go: { to: 'order', instance: e.o.instance },
      words: [spec[1], spec[2]], args: [e.o.name, x], n: e.i, okind: e.kind
    };
  };
  K.notes = function (book) {
    return book.map(K.noteOf).filter(Boolean);
  };
  var DAY = /^\d{4}-\d{2}-\d{2}$/;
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
  K.search = function (o) {
    o = o || {};
    var from = o.from || '', to = o.to || '';
    return { q: o.q || '', from: from, to: to, range: K.rangeWord(from, to), said: o.said || null };
  };
  K.applySearch = function (s, a) {
    if (a.q !== undefined) s.q = String(a.q).trim();
    if (a.from !== undefined || a.to !== undefined) {
      var from = String(a.from || '').trim(), to = String(a.to || '').trim();
      var ok = (!from || DAY.test(from)) && (!to || DAY.test(to)) && (!from || !to || from <= to);
      if (!ok) {
        s.said = { bad: true, head: t('WOrdBadRange'), next: '', detail: '' };
        return false;
      }
      s.from = from; s.to = to;
    }
    s.said = null;
    s.range = K.rangeWord(s.from, s.to);
    return true;
  };
  K.hit = function (s, text, day) {
    if (s.q && String(text).toLowerCase().indexOf(s.q.toLowerCase()) < 0) return false;
    if (s.from && day < s.from) return false;
    if (s.to && day > s.to) return false;
    return true;
  };
  function homeBase(lite) {
    var book = K.book(lite);
    var going = book.filter(function (e) { return !e.st.done; });
    var done = book.filter(function (e) { return e.st.done; });
    var notes = K.notes(book);
    return {
      title: t('NavHome'), stateSay: null,
      active: { figure: String(going.length), short: false, sub: notes.length ? t('WOrdLabelN', notes.length, t('HomeTodo')) : '' },
      done: { figure: String(done.length), short: false, sub: '' },
      notes: { rows: notes, section: { state: 'ok' } },
      orders: going.map(K.hrow),
      activity: { more: true, rows: K.acts(book).slice(0, 10), section: { state: 'ok' } },
      acts: null, badge: notes.length, former: null, name: null,
      sync: { state: 'done', at: fake.clock(0), asked: 3, agreed: 3, chains: [] },
      backup: { state: 'ok', missing: 0, at: fake.at(-48) },
      away: { notify: EW.site.own.api.notifyBind ? 'off' : 'none', site: EW.siteName(), url: EW.site.own.api.notifyBind || '' },
      funds: null,
      handleFail: false
    };
  }
  function unreadData() {
    var said = t('SyncNotYet');
    return {
      active: { figure: t('SyncNever'), short: true, sub: '' }, done: { figure: t('SyncNever'), short: true, sub: '' },
      notes: { rows: [], section: { state: 'unread', said: said } }, orders: [],
      activity: { more: false, rows: [], section: { state: 'unread', said: said } },
      badge: 0, sync: { state: 'never', at: '' }
    };
  }

  SIM.screen('home', {
    area: 'orders',
    layout: 'tab',
    tab: 'home',
    base: homeBase,
    states: {
      'home.ready': {},
      'home.loading': { auto: { step: 'refresh', after: 900 } },
      'home.syncing': { data: { sync: { state: 'syncing' } }, shell: { sync: { state: 'syncing' } } },
      'home.never': { data: unreadData },
      'home.sync-fail': { data: { sync: { state: 'failed' } }, shell: { sync: { state: 'failed' } } },
      'home.disagree': { data: { sync: { state: 'disagree', agreed: 1 } }, shell: function () { return { nodes: [{ chainId: 8453, name: 'Base', asked: 3, answered: 3, agreed: 1, state: 'disagree' }] }; } },
      'home.chain-short': { data: { sync: { state: 'short', chains: ['OP Mainnet'] } } },
      'home.empty': { data: function () {
          return { active: { figure: '0', sub: '' }, done: { figure: '0' }, notes: { rows: [] }, orders: [], activity: { more: false, rows: [] }, badge: 0 };
        } },
      'home.no-key': { vault: { vault: 'absent', unlocked: false, anchor: null }, data: function () { return { stateSay: { head: t('ChipNoKey'), go: 'start' } }; } },
      'home.no-store': { vault: { store: { writable: false, persisted: false } }, data: function () { return { stateSay: { head: t('WOrdNoStore'), go: null } }; } },
      'home.locked': { vault: { vault: 'locked', unlocked: false }, data: function () { return { stateSay: { head: t('PinLockedTitle'), go: 'unlock' } }; } },
      'home.former': { data: function (lite) {
          var book = K.book(lite);
          book[1].past = true;
          return { former: t('HomeMovedN', 1), orders: book.filter(function (e) { return !e.st.done; }).map(K.hrow) };
        } },
      'home.fee-funds': { data: function () { return { funds: { chain: 'Base', eth: fake.money(0.0004, 'ETH').shown, usdc: null, need: fake.money(0.0002, 'ETH').shown } }; } },
      'home.act-bad': { data: function (lite) {
          var book = K.book(lite);
          var rows = K.eventsOf(book[0]);
          rows.push({ line: t('PhoneHomeActUnread'), at: '', minute: '', order: book[1].o.number, tx: '', bad: true, event: '', name: book[1].o.name, instance: book[1].o.instance, n: 1 });
          return { activity: { rows: rows } };
        } },
      'home.backup-due': { data: function (lite) { return lite.session.backup ? {} : { backup: { state: 'never', missing: 0, at: '' } }; }, vault: { backup: { at: null, name: null } }, shell: { backup: { done: false } } },
      'home.backup-stale': { data: function (lite) { return lite.session.backup ? {} : { backup: { state: 'stale', missing: 2 } }; }, vault: { backup: { stale: true, ordersNow: 2 } } },
      'home.notify-off': { data: { away: { notify: 'off' } } },
      'home.notify-on': { data: { away: { notify: 'on' } } },
      'home.notify-none': { data: { away: { notify: 'none', url: '' } } }
    },
    defaults: {
      net: { down: 'home.sync-fail' },
      scene: { first: 'home.no-key', ready: 'home.empty' }
    },
    steps: {
      'refresh': [
        { at: 'home.loading', to: 'home', replace: true },
        { at: ['home.never', 'home.sync-fail', 'home.disagree', 'home.chain-short'], via: 'home.syncing', wait: 1200, chain: true, to: 'home', replace: true }
      ],

      'home-order': K.openStep
    }
  });

  SIM.screen('alerts', {
    area: 'orders',
    layout: 'page',
    tab: 'home',
    back: 'home',
    page: 'home',
    base: homeBase,
    states: {
      'alerts.ready': { data: function (lite) { return { notes: { rows: K.notes(K.book(lite, ['await-confirm', 'await-delivery', 'ruled'])) } }; } },
      'alerts.empty': { data: { notes: { rows: [] }, badge: 0 } },
      'alerts.loading': { data: { notes: { rows: [], section: { state: 'loading' } } }, auto: { step: 'refresh', after: 900 } },
      'alerts.unread': { data: function () { return { notes: { rows: [], section: { state: 'unread', said: t('SyncNotYet') } } }; } },
      'alerts.fail': { data: function () {
          return { notes: { rows: [], section: { state: 'error', box: { head: t('PhoneBhNoteUnread'), next: t('SyncTryLater'), raw: 'E_NOTES_UNREAD\nsample (preview data)', rawTitle: t('U3RawError') } } } };
        } },
      'alerts.handle-fail': { data: function (lite) { return { handleFail: true, notes: { rows: K.notes(K.book(lite, ['await-confirm', 'await-delivery', 'ruled'])) } }; } }
    },
    steps: {
      'note-handle': {
        set: function (page, a) {
          page.notes.rows = page.notes.rows.filter(function (nt) { return nt.key !== a.key; });
          page.badge = page.notes.rows.length;
          page.handleFail = false;
        }
      },
      'refresh': [
        { at: 'alerts.loading', to: 'alerts.ready', replace: true },
        { at: ['alerts.unread', 'alerts.fail'], via: 'alerts.loading', wait: 1100, chain: true, to: 'alerts.ready', replace: true }
      ],
      'home-order': K.openStep
    }
  });

  SIM.screen('act-sheet', {
    area: 'orders',
    layout: 'sheet',
    over: 'home.ready',
    back: 'home',
    page: 'home',
    base: homeBase,
    view: function (ctx) {
      var a = ctx.args, op = SIM.pages().orders && SIM.pages().orders.open, all = (op ? op.record.rows : []).map(function (r) {
        return { event: r[1], order: op.head.number, minute: r[3], tx: r[2], link: K.explorer('tx', r[2]) };
      }).concat(ctx.d.activity.rows, K.acts(K.book(SIM.lite()))).filter(function (r) { return !r.bad; });
      return { act: all.filter(function (r) { return r.tx === a.p; })[0] || all[0] };
    },
    states: {
      'act-sheet.ready': {}
    }
  });
  function actsPage(lite, o) {
    o = o || {};
    var s = K.search({ q: o.q, from: o.from !== undefined ? o.from : fake.day(-144), to: o.to !== undefined ? o.to : fake.day(0), said: o.said });
    s.hint = t('HomeActsHint');
    s.all = K.acts(K.book(lite, o.kinds));
    s.rows = s.all.filter(function (r) { return K.hit(s, r.line + ' ' + r.order, r.minute.slice(0, 10)); });
    return s;
  }
  function argRange() {
    var a = (SIM.router.cur && SIM.router.cur.args) || {};
    return DAY.test(a.from || '') && DAY.test(a.to || '') ? { from: a.from, to: a.to } : {};
  }

  SIM.screen('acts', {
    area: 'orders',
    layout: 'page',
    tab: 'home',
    back: 'home',
    page: 'home',
    base: homeBase,
    states: {
      'acts.ready': { data: function (lite) { return { acts: actsPage(lite, argRange()) }; } },
      'acts.query': { data: function (lite) { return { acts: actsPage(lite, { q: lite.fake.order(0).number }) }; } },
      'acts.ranged': { data: function (lite) { return { acts: actsPage(lite, { from: fake.day(-696) }) }; } },
      'acts.empty': { data: function (lite) { return { acts: actsPage(lite, { from: fake.day(-2400), to: fake.day(-1440) }) }; } },
      'acts.bad-range': { data: function (lite) {
          var a = actsPage(lite);
          K.applySearch(a, { from: fake.day(0), to: fake.day(-144) });
          return { acts: a };
        } },
      'acts.picker': { over: 'acts.ready', data: function (lite) { return { acts: actsPage(lite) }; } }
    },
    steps: {
      'home-acts': {
        set: function (page, a) {
          var s = page.acts;
          if (K.applySearch(s, a)) s.rows = s.all.filter(function (r) { return K.hit(s, r.line + ' ' + r.order, r.minute.slice(0, 10)); });
        }
      }
    }
  });
})(window.EW, window.EW_SIM);
