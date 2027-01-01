(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake, clone = EW.util.clone;
  var carry = {};
  var seenNav = -1;
  function kept() {
    var r = SIM.router;
    if (r.cur && r.cur.by === 'direct' && r.navCount !== seenNav && carry.keepNav !== r.navCount) carry = {};
    seenNav = r.navCount;
    return carry;
  }
  function keepNext() { carry.keepNav = SIM.router.navCount + 1; }
  function cannedEntries() {
    var os = fake.orders();
    function ref(o) { return { number: o.number, instance: o.instance, chainId: o.chainId }; }
    return [
      { address: os[0].seller, label: os[0].sellerLabel, orders: [ref(os[0]), ref(os[1])] },
      { address: os[0].judge, label: os[0].judgeLabel, orders: os.map(ref) },
      { address: os[2].seller, label: os[2].sellerLabel, orders: [ref(os[2])] },
      { address: fake.addr.guild, label: '', orders: [] }
    ];
  }
  function entriesNow() { return kept().entries || cannedEntries(); }
  function matches(e, q) {
    q = String(q || '').trim().toLowerCase();
    if (!q) return true;
    return e.label.toLowerCase().indexOf(q) >= 0 || e.address.toLowerCase().indexOf(q) >= 0 ||
      e.orders.some(function (o) { return o.number.toLowerCase().indexOf(q) >= 0; });
  }
  function base() {
    var q = kept().q || '';
    return {
      book: { me: fake.addr.buyer, q: q, entries: entriesNow().filter(function (e) { return matches(e, q); }), said: null },
      tried: false
    };
  }

  SIM.screen('addr-book', {
    area: 'msg',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    page: 'addrbook',
    base: base,
    states: {
      'addr-book.ok': {},
      'addr-book.loading': { auto: { step: 'book-list', after: 900 } },
      'addr-book.empty': { data: function () { return kept().entries ? {} : { book: { q: '', entries: [] } }; } },
      'addr-book.no-hit': { data: function () { return kept().q ? {} : { book: { q: 'zzz', entries: [] } }; } },
      'addr-book.fail': { data: function () { return { book: { entries: [], said: t('WMsgBookUnread') } }; } }
    },
    steps: {
      'book-list': [
        { at: 'addr-book.loading', to: 'addr-book.ok' },
        { at: 'addr-book.fail', via: 'addr-book.loading', wait: 900, to: 'addr-book.ok' },
        { to: function (a) {
          var k = kept(), q = String(a.q || '').trim();
          k.entries = k.entries || cannedEntries();
          k.q = q;
          return k.entries.some(function (e) { return matches(e, q); }) ? 'addr-book.ok' : 'addr-book.no-hit';
        } }
      ]
    }
  });
  function entryNow() {
    var list = entriesNow(), at = (SIM.router.cur.args || {}).address;
    return list.filter(function (e) { return e.address === at; })[0] || list[0];
  }
  function commitRename() {
    var k = kept(), r = k.rename;
    if (!r) return '<';
    k.entries = clone(entriesNow()).map(function (e) { if (e.address === r.address) e.label = r.label; return e; });
    k.rename = null; k.draft = null;
    keepNext();
    return '<';
  }
  function removeEntry() {
    var k = kept(), e = entryNow();
    k.entries = clone(entriesNow()).filter(function (x) { return x.address !== e.address; });
    k.draft = null;
    keepNext();
    return '<';
  }

  SIM.screen('addr-entry', {
    view: function (ctx) { return { entry: entryNow(), tried: !!ctx.d.tried }; },
    area: 'msg',
    layout: 'sheet',
    over: 'addr-book.ok',
    back: 'addr-book.ok',
    page: 'addrbook',
    states: {
      'addr-entry.ok': {},
      'addr-entry.saving': { auto: { step: 'book-rename', after: 700 } },
      'addr-entry.delete-ask': {}
    },
    steps: {
      'book-rename': [
        { at: 'addr-entry.saving', run: commitRename, toast: function () { return { tone: 'ok', head: t('SettingSaved') }; } },
        { at: 'addr-entry.ok',
          set: function (page) { page.tried = true; }, args: function (a, ctx) { return ctx.args; },
          to: function (a) {
            var label = String(a.label || '').trim();
            if (!label) return null;
            kept().rename = { address: a.address, label: label };
            return 'addr-entry.saving';
          } }
      ],
      'book-remove': { at: 'addr-entry.delete-ask', wait: 600, run: removeEntry }
    }
  });
})(window.EW, window.EW_SIM);
