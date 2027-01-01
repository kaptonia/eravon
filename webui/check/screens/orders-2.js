(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake;
  var K = SIM.ord;
  function pickRows(page) {
    var s = page.search;
    return page.all.filter(function (r) {
      return r.done === page.doneTab && K.hit(s, r.name + ' ' + r.number + ' ' + r.seller, r.day);
    });
  }
  function listPage(lite, o) {
    o = o || {};
    var book = K.book(lite, o.kinds);
    if (o.mark) o.mark(book);
    var all = book.map(K.lrow);
    var page = {
      title: t('NavOrders'), stateSay: null,
      doneTab: !!o.doneTab,
      going: all.filter(function (r) { return !r.done; }).length,
      done: all.filter(function (r) { return r.done; }).length,
      list: { state: 'ok', rows: [] },
      unscanned: null,
      search: K.search(o.search),
      queued: null, queue: [], queueOpen: false, said: null,
      scan: { state: 'idle', found: 0 },
      'import': { file: null, done: false, said: null },
      all: all
    };
    page.list.rows = pickRows(page);
    return page;
  }
  function openDone() {
    var c = SIM.router.cur, st = c && c.def.key === 'order' ? K.ST[c.state.slice(6)] : null;
    return !!(st && st.done);
  }

  SIM.screen('orders', {
    area: 'orders',
    layout: 'tab',
    tab: 'orders',
    base: function (lite) { return listPage(lite, { doneTab: openDone() }); },
    states: {
      'orders.active': {},
      'orders.done': { data: function (lite) { return listPage(lite, { doneTab: true }); } },
      'orders.loading': { data: { list: { state: 'loading', rows: [] } }, auto: { step: 'refresh', after: 900 } },
      'orders.no-key': { vault: { vault: 'absent', unlocked: false, anchor: null }, data: function () { return { stateSay: { head: t('ChipNoKey'), go: 'start' } }; } },
      'orders.locked': { vault: { vault: 'locked', unlocked: false }, data: function () { return { stateSay: { head: t('PinLockedTitle'), go: 'unlock' } }; } },
      'orders.empty': { data: { going: 0, done: 0, list: { rows: [] }, all: [] } },
      'orders.fail': { data: function () {
          return { list: { state: 'error', rows: [], box: { head: t('BoListFailed'), next: t('HomeUnsyncedNext'), raw: 'E_LIST_UNREAD\nsample (preview data)', rawTitle: t('U3RawError') } } };
        } },
      'orders.scan-fail': { data: function () {
          return { scan: { state: 'failed' }, unscanned: { head: t('WOrdScanRefused'), next: t('SyncTryLater'), raw: 'E_SCAN_REFUSED\nsample (preview data)', rawTitle: t('U3RawError') } };
        } },
      'orders.scanning': { data: function (lite) { return EW.util.merge(listPage(lite, { kinds: [K.sceneKind(lite.scene), 'await-delivery'] }), { scan: { state: 'scanning' } }); }, auto: { step: 'web-scan', after: 1600 } },
      'orders.query': { data: function (lite) { return listPage(lite, { search: { q: lite.fake.order(1).number } }); } },
      'orders.ranged': { data: function (lite) { return listPage(lite, { search: { from: fake.day(-144), to: fake.day(0) } }); } },
      'orders.query-none': { data: function (lite) { return listPage(lite, { search: { q: 'EV-0000' } }); } },
      'orders.search-bad': { data: function (lite) {
          var page = listPage(lite);
          K.applySearch(page.search, { from: fake.day(0), to: fake.day(-144) });
          return page;
        } },
      'orders.queued': { data: function (lite) {
          var os = lite.fake.orders();
          return {
            queued: t('QueueWaitingN', 2),
            queue: [
              { what: t('OrdersEvidenceKey'), number: os[0].number, at: fake.at(-0.1) },
              { what: t('BoActCancel'), number: os[1].number, at: fake.at(-0.3) }
            ]
          };
        } }
    },
    defaults: { scene: { first: 'orders.no-key', ready: 'orders.empty' } },
    steps: {
      'bo-list-tab': { set: function (page, a) { page.doneTab = a.v === 'done'; if (a.q !== undefined) page.search.q = a.q; page.list.rows = pickRows(page); } },

      'bo-search': { set: function (page, a) { if (K.applySearch(page.search, a)) page.list.rows = pickRows(page); } },

      'bo-open': K.openStep,
      'refresh': [
        { at: 'orders.loading', to: 'orders.active', replace: true },
        { at: 'orders.fail', via: 'orders.loading', wait: 1200, chain: true, to: 'orders.active', replace: true }
      ],

      'web-scan': [
        {
          at: 'orders.scanning',
          set: function (page) {
            var e = K.book(SIM.lite(), ['await-confirm', 'await-delivery', 'await-confirm'])[2];
            e.readOnly = true;
            page.all.push(K.lrow(e));
            page.going = page.all.filter(function (r) { return !r.done; }).length;
            page.scan = { state: 'done', found: 1 };
            page.list.rows = pickRows(page);
          }
        },
        { at: 'orders.scan-fail', via: 'orders.scanning', wait: 1600, chain: true, to: 'orders.active', replace: true }
      ]
    }
  });
  function looksLikeOrderFile(file) {
    return !!file && /\.(eravon|json)$/i.test(file.name || '');
  }

  SIM.screen('order-import', {
    area: 'orders',
    layout: 'page',
    tab: 'orders',
    back: 'orders',
    page: 'orders',
    base: function (lite) { return listPage(lite); },
    states: {
      'order-import.idle': {},
      'order-import.picked': { data: { 'import': { file: { name: 'eravon-order-EV-6666.eravon', size: 18432 } } } },
      'order-import.busy': { data: { 'import': { file: { name: 'eravon-order-EV-6666.eravon', size: 18432 }, busy: true } }, flying: ['pl-import'], auto: { step: 'pl-import', after: 1200 } },
      'order-import.done': { data: { 'import': { file: { name: 'eravon-order-EV-6666.eravon', size: 18432 }, done: true } } },
      'order-import.fail-foreign': { data: function () { return { 'import': { file: { name: 'eravon-order-EV-7777.eravon', size: 18002 }, said: { bad: true, head: t('WOrdForeignKey'), next: t('WOrdImportRestore'), detail: 'E_P4_FOREIGN_KEY' } } }; } },
      'order-import.fail-chain': { data: function () { return { 'import': { file: { name: 'eravon-order-EV-8888.eravon', size: 17650 }, said: { bad: true, head: t('WOrdImportChain'), next: '', detail: 'E_CHAIN_NOT_ADDED\nchainId 42161' } } }; } },
      'order-import.fail-file': { data: function () { return { 'import': { file: { name: 'holiday-photo.png', size: 482113 }, said: { bad: true, head: t('PlNotOrderFile'), next: t('ErrFormPackNext'), detail: '' } } }; } }
    },
    steps: {
      'pl-file': { set: function (page, a) { page['import'] = { file: { name: a.name, size: a.size }, done: false, said: null }; } },

      'pl-import': [
        { at: 'order-import.busy', to: 'order-import.done', replace: true },
        {
          at: ['order-import.idle', 'order-import.picked', 'order-import.fail-foreign', 'order-import.fail-chain', 'order-import.fail-file'], wait: 1200,
          to: function (a, ctx) { return looksLikeOrderFile(ctx.d['import'].file) ? 'order-import.done' : 'order-import.fail-file'; }
        }
      ]
    }
  });
})(window.EW, window.EW_SIM);
