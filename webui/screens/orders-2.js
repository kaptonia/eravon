(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  var K = EW.ord;

  EW.screen('orders', {
    area: 'orders',
    layout: 'tab',
    tab: 'orders',
    title: 'NavOrders',
    local: { queueOpen: false },
    actions: function (ctx) {
      if (ctx.is('no-key', 'locked')) return [];
      return [ui.iconKey({ icon: 'more', label: t('PhoneMore'), onclick: function (ev) {
        EW.menu(ev.currentTarget, [
          { icon: 'upload', label: t('WOrdImportTitle'), go: 'order-import' },
          { icon: 'download', label: t('IdExportGroup'), go: 'export.unpicked' }
        ]);
      } })];
    },
    states: {
      'orders.active': {},
      'orders.done': {},
      'orders.loading': {},
      'orders.no-key': {},
      'orders.locked': {},
      'orders.empty': {},
      'orders.fail': {},
      'orders.scan-fail': {},
      'orders.scanning': {},
      'orders.query': {},
      'orders.ranged': {},
      'orders.query-none': {},
      'orders.search-bad': {},
      'orders.queued': {}
    },
    render: function (ctx) {
      var d = ctx.d;
      var gate = K.stateGate(ctx);
      if (gate) return gate;
      if (d.list.state === 'loading') return ui.skeleton({ rows: 5 });
      if (d.list.state === 'error') {
        var box = d.list.box;
        return ui.banner({ tone: 'bad', head: box.head, next: box.next, detail: box.raw, detailTitle: box.rawTitle, keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'refresh' })] });
      }
      var none = !d.all.length;
      if (none && d.scan.state === 'idle') {
        return ui.empty({ icon: 'orders', text: t('OrdersNone'), key: ui.key({ icon: 'upload', label: t('WOrdImportTitle'), go: 'order-import' }) });
      }

      var out = [];
      if (d.unscanned) {
        out.push(ui.banner({ tone: 'warn', head: d.unscanned.head, next: d.unscanned.next, detail: d.unscanned.raw, detailTitle: d.unscanned.rawTitle, keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'web-scan' })] }));
      }
      if (d.scan.state === 'done' && d.scan.found) out.push(ui.banner({ tone: 'ok', head: t('WOrdScanFound', d.scan.found) }));

      var s = d.search, walk = K.stepper();
      var rows = d.all.filter(function (r) { return r.done === d.doneTab && K.hit({ from: s.from, to: s.to }, '', r.day); });
      var live = K.liveList(rows.map(function (r) { return { words: r.name + ' ' + r.number + ' ' + r.seller, node: K.orderRow(ctx, r, 'bo-open') }; }),
        ui.empty({ icon: s.q || s.range ? 'search' : 'orders', text: t('OrdersNone') }), s.q);
      function part(id, word, n) { return { id: id, label: ui.box({ dir: 'row', gap: 1 }, t(word), ui.text(String(n), { tone: 'dim', tag: 'span' })) }; }
      out = out.concat(K.searchBar(s, t('BoSearchHint'), 'bo-search', live.fill, ui.seg({
        label: t('NavOrders'), value: d.doneTab ? 'done' : 'active', onpick: function (id) { walk('bo-list-tab', { v: id, q: s.q }); },
        options: [part('active', 'OrdersActive', d.going), part('done', 'Done', d.done)]
      })));

      if (d.scan.state === 'scanning') out.push(ui.list([ui.row({ icon: 'search', title: t('WOrdScanning'), trail: ui.spinner(18) })]));

      if (d.queued) {
        out.push(ui.list([
          ui.row({ icon: 'clock', title: d.queued, chevron: false, trail: ui.caret('queue', d.queueOpen), onclick: function () { d.queueOpen = !d.queueOpen; ctx.redraw(); } }),
          ui.unfold('queue', d.queueOpen, function () {
            return d.queue.map(function (q) { return ui.row({ compact: true, title: q.what, sub: t('WOrdDot', q.number, t('QueueWaiting')), value: q.at }); });
          })
        ]));
      }

      return out.concat(live.nodes);
    }
  });

  EW.screen('order-import', {
    area: 'orders',
    layout: 'page',
    tab: 'orders',
    back: 'orders',
    title: 'WOrdImportTitle',
    states: {
      'order-import.idle': {},
      'order-import.picked': {},
      'order-import.busy': {},
      'order-import.done': {},
      'order-import.fail-foreign': {},
      'order-import.fail-chain': {},
      'order-import.fail-file': {}
    },
    render: function (ctx) {
      var im = ctx.d['import'];
      if (im.done) {
        return [
          ui.result({ tone: 'ok', head: t('PlImportedSaid'), extra: im.file ? ui.doc({ name: im.file.name, sub: t('PlOrderFile'), icon: 'file' }) : null }),
          ui.dock({ keys: [ui.key({ kind: 'main', label: t('WizFinish'), go: 'orders.active' })] })
        ];
      }
      return [
        im.said ? ui.said(im.said) : null,
        ui.file({ label: t('PlOrderFile'), name: im.file ? im.file.name : null, accept: '.eravon,.json', hint: t('PlDropTitle'), step: 'pl-file', disabled: !!im.busy, why: im.busy ? t('OrdersWordReading') : null }),
        ui.dock({
          note: im.file ? null : t('PlOrderFileFirst'),
          keys: [
            ui.key({ label: t('CfBack'), back: true, disabled: !!im.busy, quiet: true }),
            ui.key({ kind: 'main', label: t('SetImport'), step: 'pl-import', busy: !!im.busy, disabled: !im.file, why: t('PlOrderFileFirst'), whyElsewhere: true })
          ]
        })
      ];
    }
  });
})(window.EW);
