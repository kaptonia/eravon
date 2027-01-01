(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t, clone = EW.util.clone;
  function bookTabs(now) {
    return ui.seg({ value: now, options: [
      { id: 'ship', label: t('WMsgShipTab'), go: 'ship-book' },
      { id: 'chain', label: t('ShipTabChain'), go: 'addr-book' }
    ] });
  }

  EW.screen('ship-book', {
    area: 'msg',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    title: 'NavAddrbook',
    states: {
      'ship-book.ok': {},
      'ship-book.loading': {},
      'ship-book.empty': {},
      'ship-book.fail': {},
      'ship-book.auto-off': {},
      'ship-book.auto-on': {}
    },
    render: function (ctx) {
      var ship = ctx.d.ship, out = [bookTabs('ship')];
      if (!ship) return out.concat([ui.skeleton({ rows: 3 })]);
      if (ship.refused) {
        return out.concat([ui.banner({ tone: 'bad', head: ship.said, keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'book-list' })] })]);
      }
      var rows = ship.rows;

      var auto = ui.group({ rows: [ui.toggle({ title: t('ShipAuto'), sub: t('WMsgShipAutoSub'), on: !!ship.auto, step: 'shipto-auto' })] });
      var add = ui.key({ icon: 'plus', label: t('ShipAdd'), go: rows.length ? 'ship-form.new' : 'ship-form.new-first' });

      out.push(rows.length ? ui.group({ rows: rows.map(function (r, i) {
        return ui.row({ tile: r.label, title: r.label, sub: t('WMsgDot', r.name, r.town), value: r['default'] ? t('ShipDefault') : null, go: 'ship-form.edit', goArgs: { i: i } });
      }) }) : ui.empty({ icon: 'pin', text: t('HomeNone') }));
      out.push(auto, ui.dock({ keys: [add] }));
      return out;
    }
  });
  function pickCell(label, value, target, err, busy) {
    return ui.field({ picker: true, line: true, label: label, value: value, placeholder: t('ShipPick'), error: err, disabled: busy, quiet: true, go: target });
  }

  EW.screen('ship-form', {
    area: 'msg',
    layout: 'page',
    tab: 'settings',
    back: 'ship-book',
    local: function (d) { return { fields: clone(d.form.fields), asDefault: d.form['default'], turn: d.form.turn }; },
    arrive: function (d) {
      if (d.turn === d.form.turn) return;
      d.turn = d.form.turn; d.fields = clone(d.form.fields); d.asDefault = d.form['default'];
    },
    title: function (ctx) { return t(ctx.d.form && ctx.d.form.was !== null ? 'ShipEdit' : 'ShipAdd'); },
    actions: function (ctx) {
      var f = ctx.d.form;
      return f && f.was !== null && !f.busy ? [ui.iconKey({ icon: 'trash', label: t('SetRemove'), go: 'ship-form.delete-ask', goArgs: ctx.args })] : [];
    },
    states: {
      'ship-form.new': {},
      'ship-form.new-first': {},
      'ship-form.cn': {},
      'ship-form.us': {},
      'ship-form.gb': {},
      'ship-form.jp': {},
      'ship-form.any': {},
      'ship-form.bad': {},
      'ship-form.named': {},
      'ship-form.saving': {},
      'ship-form.save-fail': {},
      'ship-form.edit': {},
      'ship-form.delete-ask': { layout: 'sheet', over: 'ship-form.edit', title: 'ShipDeleteTitle' }
    },
    render: function (ctx) {
      var d = ctx.d, f = d.form, x = d.fields, busy = !!f.busy;
      if (ctx.is('delete-ask')) {
        return [
          ui.row({ tile: x.label, title: x.label, sub: t('WMsgDot', x.name, f.town) }),
          ui.text(t('GoodsDeleteSub'), { tone: 'dim' }),
          ui.foot({ keys: [ui.key({ label: t('CfBack'), back: true }), ui.key({ kind: 'main', danger: true, label: t('SetRemove'), step: 'shipto-remove' })] })
        ];
      }
      var bad = f.bad, cs = f.cells;
      var nodes = cs.map(function (c) {
        if (c.field === 'country') return pickCell(c.label, f.countryName, 'ship-country.ok', bad.country, busy);
        if (c.pick) return pickCell(c.label, x.region, 'ship-region.ok', bad.region, busy);

        var label = c.label, hint = c.required ? c.eg : (c.eg ? t('WMsgDot', t('DeliverOptional'), c.eg) : t('DeliverOptional'));
        if (c.field === 'phone' && f.dial) label = t('WMsgDot', label, t('WMsgDial', f.dial));
        return ui.field({ line: true, label: label, value: x[c.field], placeholder: hint || null, error: bad[c.field] || null, disabled: busy,
          inputmode: c.field === 'phone' ? 'tel' : null, oninput: function (v) { x[c.field] = v; } });
      });

      function part(from, to) { return ui.list(nodes.slice(from, to)); }
      var save = ui.key({ kind: 'main', label: t('ReadNetSave'), step: f.was !== null ? 'shipto-edit' : 'shipto-add', args: function () { return { fields: x, 'default': d.asDefault }; }, busy: busy });
      return [
        part(0, 4), part(4, cs.length - 2), part(cs.length - 2, cs.length),

        ui.list([(f.first || f.heldDefault)
          ? ui.row({ title: t('ShipSetDefault'), value: t('ShipDefault') })
          : ui.toggle({ title: t('ShipSetDefault'), on: !!d.asDefault, onchange: function (on) { d.asDefault = on; } })]),
        ui.hint(t('WMsgShipKept'), { icon: 'lock' }),

        ui.dock({ body: f.said ? ui.banner({ tone: 'bad', head: f.said.head, next: f.said.next }) : null, keys: [save] })
      ];
    }
  });
  /* What is on the form so far goes along: the page under this sheet has it. */
  function pickFor(ctx, field, value) {
    var form = EW.host.pages['ship-form'];
    ctx.step('shipto-pick', { field: field, value: value, fields: form.fields, 'default': form.asDefault });
  }
  function pickSheet(hint, q, items) {
    var list = ui.list([]), none = ui.empty({ icon: 'search', text: t('OrdersNoHit') });
    var rows = items.map(function (it) {
      return { words: it.words, node: ui.row({ title: it.title, value: it.value, on: it.on, compact: true, trail: it.on ? EW.icon('check') : null, chevron: false, onclick: it.pick }) };
    });
    function fill(word) {
      var found = rows.filter(function (r) { return r.words(word); });
      while (list.firstChild) list.removeChild(list.firstChild);
      found.forEach(function (r) { list.appendChild(r.node); });
      none.hidden = found.length > 0;
    }
    fill(q);
    return [ui.field({ type: 'search', placeholder: hint, value: q, oninput: fill }), none, list];
  }

  EW.screen('ship-country', {
    area: 'msg',
    layout: 'sheet',
    over: 'ship-form.new',
    back: 'ship-form.new',
    title: 'ShipFieldCountry',
    local: { q: '' },
    states: {
      'ship-country.ok': {},
      'ship-country.search': {},
      'ship-country.no-hit': {}
    },
    render: function (ctx) {
      var d = ctx.d;
      return pickSheet(t('ShipSearchCountry'), d.q, d.countries.map(function (c) {
        return { title: c.name, value: t('WMsgDial', c.dial), on: c.code === d.now, pick: function () { pickFor(ctx, 'country', c.code); }, words: function (w) {
          w = String(w || '').trim().toLowerCase();
          return !w || c.code.toLowerCase() === w || c.names.some(function (n) { return n.toLowerCase().indexOf(w) >= 0; });
        } };
      }));
    }
  });

  EW.screen('ship-region', {
    area: 'msg',
    layout: 'sheet',
    over: 'ship-form.new',
    back: 'ship-form.new',
    title: function (ctx) { return ctx.d.label; },
    states: {
      'ship-region.ok': {}
    },
    render: function (ctx) {
      var d = ctx.d, list = d.regions;
      if (!list.length) return ui.empty({ icon: 'search', text: t('OrdersNoHit') });
      return pickSheet(t('WMsgSearchIn', d.label), '', list.map(function (r) {
        return { title: r, on: r === d.now, words: function (w) { return r.toLowerCase().indexOf(String(w || '').trim().toLowerCase()) >= 0; }, pick: function () { pickFor(ctx, 'region', r); } };
      }));
    }
  });

  EW.screen('ship-send', {
    area: 'msg',
    layout: 'sheet',
    over: 'chat.all',
    back: 'chat.all',
    title: 'ShipSend',
    local: function (d) { return { pick: null, count: d.shown.shipSheet.rows.length }; },
    arrive: function (d) { var n = d.shown.shipSheet.rows.length; if (d.count !== n) { d.count = n; d.pick = null; } },
    states: {
      'ship-send.ok': {},
      'ship-send.replaces': {},
      'ship-send.empty': {},
      'ship-send.not-ready': {},
      'ship-send.seller-none': {},
      'ship-send.sending': { locked: true },
      'ship-send.fail': {}
    },
    render: function (ctx) {
      var d = ctx.d, sh = d.shown.shipSheet, busy = !!d.shown.busy, said = d.sent && d.sent.said;

      if (!sh.rows.length) {
        return [
          ui.empty({ icon: 'pin', text: t('HomeNone') }),
          ui.foot({ stack: true, keys: [ui.key({ label: t('CfBack'), back: true }), ui.key({ kind: 'main', icon: 'plus', label: t('ShipAdd'), go: 'ship-form.new-first', goArgs: { from: 'send' } })] })
        ];
      }
      var at = Math.min(d.pick !== null ? d.pick : sh.pick, sh.rows.length - 1), row = sh.rows[at];
      return [
        sh.replaces ? ui.hint(sh.replaces, { icon: 'info' }) : null,
        said ? ui.banner({ tone: 'bad', head: said.head, next: said.next }) : null,
        ui.list(sh.rows.map(function (r, i) {
          return ui.row({ tile: r.label, title: r.label, sub: t('WMsgDot', r.name, r.town), on: i === at, trail: i === at ? EW.icon('check') : null, chevron: false, disabled: busy, quiet: true,
            onclick: function () { d.pick = i; ctx.redraw(); } });
        }).concat(ui.row({ tile: { icon: 'plus' }, title: t('ShipAdd'), chevron: false, go: 'ship-form.new', goArgs: { from: 'send' }, disabled: busy, quiet: true }))),
        ui.group({ title: t('DataContent'), body: ui.box({ inset: true }, ui.text(row.text, { size: 'sub', pre: true })) }),
        ui.group({ title: t('MsgAgentTo'), body: ui.kvs([
          [t('IdSeatAuthor'), sh.sellerOpen ? sh.seller : t('WMsgDot', sh.seller, t('MsgStateNone'))],
          [t('PlCands'), t('ShipNoRead')]
        ]) }),
        ui.foot({ note: sh.ready ? null : t('ShipAfterAccept'), keys: [
          ui.key({ label: t('CfBack'), back: true, disabled: busy, quiet: true }),
          ui.key({ kind: 'main', label: said ? t('FlowRetry') : t('MsgSend'), step: 'shipto-send', args: { label: row.label }, busy: busy, disabled: !sh.ready, why: t('ShipAfterAccept'), whyElsewhere: true })
        ] })
      ];
    }
  });
  var GO = { send: 'ship-send', book: 'ship-book', messages: 'chat' };

  EW.screen('order-ship', {
    area: 'msg',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    title: 'NavOrders',
    states: {
      'order-ship.not-sent': {},
      'order-ship.later': {},
      'order-ship.auto': {},
      'order-ship.hold': {},
      'order-ship.sending': {},
      'order-ship.sent': {},
      'order-ship.elsewhere': {},
      'order-ship.failed': {},
      'order-ship.none': {},
      'order-ship.auto-sent': {}
    },
    render: function (ctx) {
      var d = ctx.d, o = d.order, s = o.ship, out = [], todo = !d.autoSent && s && s.state === 'notSent' && s.asked;
      if (d.autoSent) out.push(ui.banner({ tone: 'ok', head: t('ShipAutoSent') }));
      else if (todo) {
        out.push(ui.banner({ tone: 'warn', head: t('ShipNote'), keys: [ui.key({ small: true, label: t('ShipSend'), go: 'ship-send' })] }));
      }
      out.push(ui.hero({ center: true, title: o.name || t('BoUntitled'), sub: o.basics.number, amount: o.amount,
        lines: [t('WMsgDot', t('WMsgSeatName', t('OrdersColDeadline'), o.due.at), ui.leftWords(o.due.left))] }));
      var rows = [ui.row({ icon: 'store', title: t('IdSeatAuthor'), value: o.seller })];
      if (s) {
        var due = s.state === 'hold', bad = s.state === 'failed';
        rows.push(ui.row({ icon: 'pin', title: t('ShipOne'), sub: due || bad ? null : (s.state === 'sending' ? ui.live(s.words) : s.words),
          trail: due || bad ? ui.tag(s.words, bad ? 'bad' : 'warn') : null, go: GO[s.go] || null, goArgs: ctx.args }));
      }

      rows.push(d.chat['case']
        ? ui.row({ icon: 'messages', title: t('BoTabMessages'), trail: d.chat.unread ? ui.badge(d.chat.unread, { muted: d.chat.muted }) : null, go: 'chat', goArgs: ctx.args })
        : ui.row({ icon: 'messages', title: t('BoTabMessages'), disabled: true, why: t('ErrEMSGNOCASENext') }));
      out.push(ui.group({ title: t('GoodsBasics'), rows: rows }));
      return out;
    }
  });
})(window.EW);
