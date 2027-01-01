(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  function matches(e, q) {
    q = String(q || '').trim().toLowerCase();
    if (!q) return true;
    return e.label.toLowerCase().indexOf(q) >= 0 || e.address.toLowerCase().indexOf(q) >= 0 ||
      e.orders.some(function (o) { return o.number.toLowerCase().indexOf(q) >= 0; });
  }
  function bookTabs(now) {
    return ui.seg({ value: now, options: [
      { id: 'ship', label: t('WMsgShipTab'), go: 'ship-book' },
      { id: 'chain', label: t('ShipTabChain'), go: 'addr-book' }
    ] });
  }

  EW.screen('addr-book', {
    area: 'msg',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    title: 'NavAddrbook',
    states: {
      'addr-book.ok': {},
      'addr-book.loading': {},
      'addr-book.empty': {},
      'addr-book.no-hit': {},
      'addr-book.fail': {}
    },
    render: function (ctx) {
      var d = ctx.d, b = d.book, out = [bookTabs('chain')];
      if (ctx.is('loading')) return out.concat([ui.skeleton({ rows: 4 })]);
      if (b.said) {
        return out.concat([ui.banner({ tone: 'bad', head: b.said, keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'book-list' })] })]);
      }
      var shown = b.entries;
      var list = ui.list([]), none = ui.empty({ icon: 'search', text: t('OrdersNoHit') });
      var rows = shown.map(function (e) {
        var sub = b.q && e.orders.length
          ? ui.box({ gap: 0 }, ui.text(ui.short(e.address), { size: 'sub', tone: 'dim', mono: true }), e.orders.map(function (o) { return ui.text(o.number, { size: 'sub', tone: 'dim', mono: true }); }))
          : ui.short(e.address);
        return { e: e, node: ui.row({ tile: e.label || { icon: 'user' }, title: e.label || t('OrdersNoLabel'), sub: sub,
          go: 'addr-entry.ok', goArgs: { address: e.address } }) };
      });

      function fill(word) {
        var n = 0;
        while (list.firstChild) list.removeChild(list.firstChild);
        rows.forEach(function (r) { if (matches(r.e, word)) { list.appendChild(r.node); n += 1; } });
        none.hidden = n > 0;
      }
      out.push(ui.field({ type: 'search', placeholder: t('BookSearchHint'), value: b.q, oninput: fill, onenter: function (v) { ctx.step('book-list', { q: v }); } }));
      if (!shown.length) {
        out.push(ui.empty({ icon: b.q ? 'search' : 'user', text: t(b.q ? 'OrdersNoHit' : 'HomeNone') }));
        return out;
      }
      fill('');
      out.push(none);
      out.push(ui.group({ body: list }));
      return out;
    }
  });

  EW.screen('addr-entry', {
    area: 'msg',
    layout: 'sheet',
    over: 'addr-book.ok',
    back: 'addr-book.ok',
    local: { draft: null },
    title: function (ctx) { var e = ctx.d.entry; return (e && e.label) || t('OrdersNoLabel'); },
    states: {
      'addr-entry.ok': {},
      'addr-entry.saving': { locked: true },
      'addr-entry.delete-ask': { title: 'BookDeleteTitle' }
    },
    render: function (ctx) {
      var d = ctx.d, e = d.entry, busy = ctx.is('saving');
      function swap(state) { return function () { EW.router.show(state, { by: 'go', replace: true, args: ctx.args }); }; }
      if (!e) return ui.empty({ text: t('HomeNone') });
      if (ctx.is('delete-ask')) {
        return [
          ui.row({ tile: e.label || { icon: 'user' }, title: e.label || t('OrdersNoLabel'), sub: ui.short(e.address) }),
          ui.text(t('GoodsDeleteSub'), { tone: 'dim' }),
          ui.foot({ keys: [ui.key({ label: t('CfBack'), onclick: swap('addr-entry.ok') }), ui.key({ kind: 'main', danger: true, label: t('SetRemove'), step: 'book-remove' })] })
        ];
      }
      var val = d.draft !== null ? d.draft : e.label;
      var empty = !String(val).trim();
      return [
        ui.addr(e.address, { block: true }),
        ui.field({ label: t('BookColName'), value: val, disabled: busy, error: d.tried && empty ? t('ErrECANDSLABEL') : null, oninput: function (v) { d.draft = v; } }),
        ui.foot({ keys: [
          ui.key({ danger: true, label: t('SetRemove'), onclick: swap('addr-entry.delete-ask'), disabled: busy, quiet: true }),
          ui.key({ kind: 'main', label: t('ReadNetSave'), step: 'book-rename', busy: busy,
            args: function () { return { address: e.address, label: d.draft !== null ? d.draft : e.label }; } })
        ] })
      ];
    }
  });
})(window.EW);
