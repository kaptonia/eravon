(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  var P = EW.parts.pay;

  EW.screen('pay-verify', {
    area: 'pay',
    layout: 'flow',
    strip: ['pay', 0],
    title: P.noTitle,
    local: P.own,
    arrive: P.arrive,
    states: {
      'pay-verify.pass': {},
      'pay-verify.due': {},
      'pay-verify.fail': {},
      'pay-verify.unread': {},
      'pay-verify.open': {},
      'pay-verify.fail-revoked': {},
      'pay-verify.fail-expired': {},
      'pay-verify.fail-series-same': {},
      'pay-verify.fail-place-unplaced': {},
      'pay-verify.fail-place-retired': {},
      'pay-verify.fail-book': {},
      'pay-verify.fail-judges': {},
      'pay-verify.fail-quote': {},
      'pay-verify.fail-standard-chain': {},
      'pay-verify.fail-standard-logic': {},
      'pay-verify.fail-standard-nocode': {},
      'pay-verify.fail-past-listing': {},
      'pay-verify.fail-price': {},
      'pay-verify.fail-consent': {},
      'pay-verify.fail-current': {},
      'pay-verify.fail-deposit': {},
      'pay-verify.fail-act': {},
      'pay-verify.unread-down': {},
      'pay-verify.unread-one': {},
      'pay-verify.unread-split': {},
      'pay-verify.unread-wrongchain': {}
    },
    render: function (ctx) { return P.page(ctx, ['checks']); }
  });

  EW.screen('pay-cand', {
    area: 'pay',
    layout: 'flow',
    strip: ['pay', 0],
    title: P.noTitle,
    local: P.own,
    arrive: P.arrive,
    states: {
      'pay-cand.one': {},
      'pay-cand.many': {},
      'pay-cand.picked': {},
      'pay-cand.none': {},
      'pay-cand.off': {},
      'pay-cand.priced-at-open': {},
      'pay-cand.ledger-chain': {},
      'pay-cand.law': {},
      'pay-cand.law-loading': {},
      'pay-cand.law-unread': {}
    },
    render: function (ctx) {
      var o = ctx.d.opened;

      var none = o.cands.length > 0 && !o.cands.some(function (c) { return c.choosable; });
      return P.page(ctx, none ? ['checks', 'cands'] : ['cands']);
    }
  });

  EW.screen('pay-terms', {
    area: 'pay',
    layout: 'gate',
    back: 'pay',
    title: 'PlTerms',
    states: {
      'pay-terms.ok': {}
    },
    render: function (ctx) {
      var o = ctx.d.opened;
      return [
        ui.box({ gap: 1 }, ui.text(o.title, { strong: true }), ui.text(o.terms.human, { size: 'sub', tone: 'dim' })),
        ui.card({ body: ui.text(o.terms.text, { mono: true, pre: true, size: 'cap' }) })
      ];
    }
  });

  EW.screen('pay-doc', {
    area: 'pay',
    layout: 'gate',
    back: 'pay',
    title: P.noTitle,
    states: {
      'pay-doc.on-board': {},
      'pay-doc.held': {},
      'pay-doc.missing': {},
      'pay-doc.check-ok': {},
      'pay-doc.check-bad': {},
      'pay-doc.check-unreadable': {},
      'pay-doc.img': {},
      'pay-doc.img-ok': {},
      'pay-doc.img-bad': {}
    },
    render: function (ctx) {
      var d = ctx.d.doc;
      var digest = d.digest ? ui.kvs([[d.digest.k, d.digest.v, { mono: true, copy: true, stack: true }]]) : null;
      var out = [ui.hero({ plain: true, title: d.title, sub: d.sub })];
      if (d.checked) out.push(ui.banner({ tone: d.checked.ok ? 'ok' : 'bad', head: d.checked.line }));

      if (d.body) out.push(ui.card({ body: ui.text(d.body, { pre: true }) }));
      else out.push(ui.card({ body: [ui.text(d.missing, { size: 'sub', tone: 'dim' }), digest] }));
      if (d.pick) out.push(ui.file({ label: t('PhonePlSegCheck'), accept: '.txt,.md,text/plain', step: 'pl-attach' }));
      if (d.images.length) {
        out.push(ui.group({
          title: t('GoodsImages'),
          rows: d.images.map(function (im) { return ui.row({ compact: true, icon: 'file', title: im.name, sub: ui.text(im.sha256, { mono: true, size: 'cap', tag: 'span' }) }); })
        }));
        out.push(ui.file({ label: t('PhoneGoodsImageCheck'), accept: 'image/*', step: 'pd-image-check' }));
      }
      if (d.page) out.push(ui.list([ui.row({ title: t('GoodsLinkOut'), sub: d.page, trail: EW.icon('external', 16), chevron: false, step: 'url-open', args: { url: d.page } })]));
      if (digest && d.body) out.push(ui.group({ title: t('ToastDetail'), body: digest }));
      return out;
    }
  });

  EW.screen('pay-lapse', {
    area: 'pay',
    layout: 'sheet',
    over: 'pay.pick-needed',
    back: 'pay',
    title: function (ctx) { var l = ctx.d.lapse; return l ? l.c.who : t('CandsQLapse'); },
    states: {
      'pay-lapse.ok': {},
      'pay-lapse.loading': {},
      'pay-lapse.unread': {}
    },
    render: function (ctx) {
      var l = ctx.d.lapse;
      var close = ui.key({ label: t('ToastClose'), back: true });
      if (!l) return [ui.loading(t('OrdersWordReading')), ui.foot({ keys: [close] })];
      var c = l.c, out = [];
      out.push(ui.group({ title: t('CandsTabQuotes'), body: ui.kvs(l.quote) }));
      out.push(ui.kvs([
        [t(c.guild ? 'WPayGuildAddr' : 'WPayJudgeAddr'), ui.addr(c.address), { stack: true }],
        c.guild ? null : ui.row({ compact: true, title: t('PlHistory'), step: 'pl-history', args: { a: c.address, n: c.n } })
      ]));
      var body = l.state === 'loading' ? { body: ui.skeleton({ rows: 3, dots: false }) }
        : l.state === 'unread' ? { body: ui.banner({ tone: 'bad', head: t('ErrECHAINTRANSPORT'), next: t('ErrECHAINTRANSPORTNext'), keys: [ui.key({ small: true, icon: 'sync', label: t('WPayReread'), step: 'refresh' })] }) }
          : { rows: l.rows.map(function (x) { return ui.row({ title: x.title, sub: x.sub, value: x.word }); }) };
      body.title = t('CandsQLapse');
      out.push(ui.group(body));
      if (l.law) out.push(ui.group({ title: t('CandsGuildLaw'), body: l.law.unread ? ui.hint(c.note || t('PlCovenantUnread'), { icon: 'alert' }) : ui.box({ inset: true }, ui.text(l.law.text, { pre: true, size: 'sub' })) }));

      out.push(c.on
        ? ui.foot({ note: t('WPayPicked'), keys: [close] })
        : ui.foot({ note: c.choosable ? null : c.note, keys: [ui.key({ kind: 'main', label: t(c.guild ? 'WPayPickGuild' : 'WPayPickJudge'), step: 'pl-pick', args: { n: c.n }, disabled: !c.choosable, why: c.note, whyElsewhere: true })] }));
      return out;
    }
  });

  EW.screen('pay-history', {
    area: 'pay',
    layout: 'sheet',
    over: 'pay.ready',
    back: 'pay',
    title: function (ctx) { return ctx.d.history.title; },
    states: {
      'pay-history.ok': {},
      'pay-history.loading': {},
      'pay-history.pending-key': {},
      'pay-history.error': {},
      'pay-history.none': {}
    },
    render: function (ctx) {
      var x = ctx.d.history, b = x.body, from = x.from;
      var shut = function () { return from === null ? ui.key({ label: t('ToastClose'), back: true }) : ui.key({ label: t('ModeBack'), step: 'lapse-open', args: { n: from } }); };
      var close = ui.foot({ keys: [shut()] });
      var note = x.note ? ui.hint(x.note, { icon: 'info' }) : null;
      if (b.state === 'loading') return [ui.loading(t('OrdersWordReading')), close];
      if (b.state === 'error') return [ui.said(b.box), ui.foot({ keys: [shut(), ui.key({ kind: 'main', label: t('FlowRetry'), step: 'refresh' })] })];
      if (b.state === 'none') return [ui.empty({ text: t('SetNotRead'), key: ui.key({ icon: 'sync', label: t('WPayReread'), step: 'refresh' }) }), close];
      return [ui.kvs(b.rows), note, close];
    }
  });
})(window.EW);
