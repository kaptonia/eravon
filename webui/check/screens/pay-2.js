(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake;
  var P = SIM.pay;
  function only(table, names) {
    var out = {};
    names.forEach(function (n) { out[n] = table[n]; });
    return out;
  }
  function link(patch) { return { link: patch }; }
  function bad(step, kind, more) {
    var b = {}; b[step] = kind;
    var patch = { checks: { bad: b } };
    Object.keys(more || {}).forEach(function (k) { patch[k] = more[k]; });
    return link(patch);
  }
  function unread(kind) { return link({ checks: { unread: { revoked: kind } } }); }
  function allOff(why) { return [{ n: 0, id: 'lin', off: why }, { n: 1, id: 'guild', off: why }]; }
  var verifyOf = function (r) {
    var s = P.shown(r).opened.stepsState;
    if (s === 'due') return 'pay-verify.due';
    if (s === 'fail') return 'pay-verify.fail';
    if (s === 'unread') return 'pay-verify.unread';
    return r.link.open ? 'pay-verify.open' : 'pay-verify.pass';
  };
  verifyOf.due = 'pay-verify.due';

  SIM.screen('pay-verify', {
    view: P.view,
    area: 'pay',
    layout: 'flow',
    page: 'paylink',
    base: P.base,
    states: {
      'pay-verify.pass': {},
      'pay-verify.due': { data: link({ checks: { state: 'due' } }), auto: { step: 'refresh', after: 400 } },
      'pay-verify.fail': { data: link({ checks: { bad: { revoked: 'revoked', expiry: 'expired' } } }) },
      'pay-verify.unread': { data: unread('one') },
      'pay-verify.open': { data: link({ open: true }) },
      'pay-verify.fail-revoked': { data: bad('revoked', 'revoked') },
      'pay-verify.fail-expired': { data: bad('expiry', 'expired') },
      'pay-verify.fail-series-same': { data: link({ checks: { series: true, bad: { series: 'series-same' } }, oneOnly: true }) },
      'pay-verify.fail-place-unplaced': { data: bad('place', 'place-unplaced') },
      'pay-verify.fail-place-retired': { data: bad('place', 'place-retired') },
      'pay-verify.fail-book': { data: bad('book', 'book') },
      'pay-verify.fail-judges': { data: bad('judges', 'judges', { cands: allOff('docs') }) },
      'pay-verify.fail-quote': { data: bad('quote', 'quote') },
      'pay-verify.fail-standard-chain': { data: bad('standard', 'standard-chain') },
      'pay-verify.fail-standard-logic': { data: bad('standard', 'standard-logic') },
      'pay-verify.fail-standard-nocode': { data: bad('standard', 'standard-nocode') },
      'pay-verify.fail-past-listing': { data: bad('standard', 'past-listing') },
      'pay-verify.fail-price': { data: bad('price', 'price', { cands: allOff('price') }) },
      'pay-verify.fail-consent': { data: bad('consent', 'consent', { cands: allOff('unregistered') }) },
      'pay-verify.fail-current': { data: bad('current', 'current', { cands: allOff('retired') }) },
      'pay-verify.fail-deposit': { data: bad('deposit', 'deposit', { cands: allOff('deposit') }) },
      'pay-verify.fail-act': { data: bad('act', 'act', { cands: allOff('quote') }) },
      'pay-verify.unread-down': { data: unread('down') },
      'pay-verify.unread-one': { data: unread('one') },
      'pay-verify.unread-split': { data: unread('split') },
      'pay-verify.unread-wrongchain': { data: unread('wrongchain') }
    },
    defaults: { net: { down: 'pay-verify.unread-down' } },
    steps: only(P.linkSteps(verifyOf), ['refresh', 'home-order'])
  });
  var THREE = [{ n: 0, id: 'lin' }, { n: 1, id: 'chen' }, { n: 2, id: 'guild' }];
  var WITH_GUILD = [{ n: 0, id: 'lin' }, { n: 1, id: 'guild' }];
  var candOf = function (r) {
    var o = P.shown(r).opened;
    if (!o.covenant) return o.cands.some(function (c) { return c.on; }) ? 'pay-cand.picked' : 'pay-cand.many';
    return o.covenant.loading ? 'pay-cand.law-loading' : o.covenant.unread ? 'pay-cand.law-unread' : 'pay-cand.law';
  };

  SIM.screen('pay-cand', {
    view: P.view,
    area: 'pay',
    layout: 'flow',
    page: 'paylink',
    base: P.base,
    states: {
      'pay-cand.one': { data: link({ cands: [{ n: 0, id: 'lin' }], pick: null }) },
      'pay-cand.many': { data: link({ cands: THREE, pick: null }) },
      'pay-cand.picked': { data: link({ cands: THREE, pick: 1 }) },
      'pay-cand.none': { data: link({ cands: allOff('deposit'), pick: null, checks: { bad: { deposit: 'deposit' } } }) },
      'pay-cand.off': { data: link({ cands: [{ n: 0, id: 'lin' }, { n: 1, id: 'chen', off: 'party' }, { n: 2, id: 'wu', off: 'cap' }, { n: 3, id: 'zhao', off: 'paused' }, { n: 4, id: 'guild', off: 'panel' }, { n: 5, id: 'north', off: 'unverified' }], pick: 0 }) },
      'pay-cand.priced-at-open': { data: link({ cands: [{ n: 0, id: 'lin', pricedAtOpen: true }, { n: 1, id: 'chen' }], pick: 0 }) },
      'pay-cand.ledger-chain': { data: link({ cands: [{ n: 0, id: 'lin' }, { n: 1, id: 'chen', off: 'ledger', chains: [42161] }], pick: 0 }) },
      'pay-cand.law': { data: link({ cands: WITH_GUILD, pick: 1 }) },
      'pay-cand.law-loading': { data: link({ cands: WITH_GUILD, pick: 1, law: 'loading' }), auto: { step: 'refresh', after: 900 } },
      'pay-cand.law-unread': { data: link({ cands: WITH_GUILD, pick: 1, law: 'unread' }) }
    },
    steps: only(P.linkSteps(candOf), ['refresh', 'pl-pick', 'lapse-open', 'pl-history', 'home-order'])
  });

  SIM.screen('pay-terms', {
    view: P.view,
    area: 'pay',
    layout: 'gate',
    back: 'pay',
    page: 'paylink',
    base: P.base,
    states: {
      'pay-terms.ok': {}
    }
  });
  var docOf = function (r) {
    var x = r.inner || {};
    if (x.checked === 'ok') return 'pay-doc.check-ok';
    if (x.checked === 'bad') return 'pay-doc.check-bad';
    if (x.checked === 'unreadable') return 'pay-doc.check-unreadable';
    if (x.image === 'ok') return 'pay-doc.img-ok';
    if (x.image === 'bad') return 'pay-doc.img-bad';
    return P.docState(r);
  };
  function doc(k, more) {
    var x = { kind: 'doc', k: k, checked: null, image: null };
    Object.keys(more || {}).forEach(function (n) { x[n] = more[n]; });
    return x;
  }

  function docOut(r) {
    var o = P.shown(r).opened, L = r.link;
    var x = r.inner && r.inner.kind === 'doc' ? r.inner : { k: 'goods' };
    var goods = x.k !== 'delivery';
    var st = L.described[goods ? 'goods' : 'delivery'];
    var head = t(goods ? 'PlSegGoods' : 'GoodsDeliveryNote');
    var word = goods ? o.described.goods : o.described.delivery;
    var body = null;
    if (st !== 'missing') {
      body = goods
        ? EW.L({ zh: '埃塞俄比亚水洗豆,中浅烘,250 克一袋。下单后三日内烘焙并寄出,袋上写有烘焙日期。\n\n风味:柑橘、茉莉、红茶。', en: 'Washed Ethiopian beans, medium-light roast, one 250 g bag. Roasted and shipped within three days of the order; the roast date is on the bag.\n\nNotes: citrus, jasmine, black tea.' })
        : EW.L({ zh: '快递寄送。发货后在案内消息里给出运单号。', en: 'Sent by courier. The tracking number is posted in the case messages after dispatch.' });
    }
    var images = goods && body && L.described.images ? [{ name: 'beans-front.jpg', sha256: fake.hash.doc.slice(2) }, { name: 'bag-label.jpg', sha256: fake.hash.terms.slice(2) }] : [];
    var said = null;
    if (x.checked === 'ok') said = { ok: true, line: t('PlSegSaid') };
    else if (x.checked === 'bad') said = { ok: false, line: t('ErrEPLSEGMENTHASH') };
    else if (x.checked === 'unreadable') said = { ok: false, line: t('ErrEPLSEGMENTREAD') };
    else if (x.image === 'ok') said = { ok: true, line: EW.tn('PhoneGoodsImageSame', 'GoodsImageSame', x.imageName || 'beans-front.jpg') };
    else if (x.image === 'bad') said = { ok: false, line: t('ErrEGOODSIMAGEDIFFERS') };
    return {
      title: o.title, sub: t('WPayDot2', head, word), goods: goods, head: head, body: body,
      missing: body ? null : EW.tn('WPayTextNotHeld', 'WPayTextNotHeldLong'),
      images: images, page: goods && body ? o.described.page : null,
      checked: said,
      digest: st === 'board' ? null : { k: t(goods ? 'CaseGoodsDigest' : 'CaseDeliveryDigest'), v: fake.hash.doc },
      pick: !body
    };
  }

  SIM.screen('pay-doc', {
    view: function (ctx) { return { doc: docOut(P.raw(ctx)) }; },
    area: 'pay',
    layout: 'gate',
    back: 'pay',
    page: 'paylink',
    base: P.base,
    states: {
      'pay-doc.on-board': { data: { inner: doc('goods'), link: { described: { images: false } } } },
      'pay-doc.held': { data: { inner: doc('delivery') } },
      'pay-doc.missing': { data: { inner: doc('delivery'), link: { described: { delivery: 'missing' } } } },
      'pay-doc.check-ok': { data: { inner: doc('delivery', { checked: 'ok' }) } },
      'pay-doc.check-bad': { data: { inner: doc('delivery', { checked: 'bad' }), link: { described: { delivery: 'missing' } } } },
      'pay-doc.check-unreadable': { data: { inner: doc('delivery', { checked: 'unreadable' }), link: { described: { delivery: 'missing' } } } },
      'pay-doc.img': { data: { inner: doc('goods') } },
      'pay-doc.img-ok': { data: { inner: doc('goods', { image: 'ok', imageName: 'beans-front.jpg' }) } },
      'pay-doc.img-bad': { data: { inner: doc('goods', { image: 'bad' }) } }
    },
    steps: {
      'pl-attach': {
        wait: 700,
        set: function (page, a, ctx) {
          var r = P.hold(ctx);
          var x = r.inner && r.inner.kind === 'doc' ? r.inner : (r.inner = doc('goods'));
          x.image = null;
          if (!a.size) { x.checked = 'unreadable'; return; }
          x.checked = 'ok';
          r.link.described[x.k === 'delivery' ? 'delivery' : 'goods'] = 'held';
        },
        to: function (a, ctx) { return docOf(P.raw(ctx)); }, args: P.keep
      },

      'pd-image-check': {
        wait: 700,
        set: function (page, a, ctx) {
          var r = P.hold(ctx);
          var x = r.inner && r.inner.kind === 'doc' ? r.inner : (r.inner = doc('goods'));
          x.checked = null; x.image = a.size ? 'ok' : 'bad'; x.imageName = a.name || '';
        },
        to: function (a, ctx) { return docOf(P.raw(ctx)); }, args: P.keep
      }
    }
  });

  function lookedAt(r) {
    var o = P.shown(r).opened;
    var n = r.inner && r.inner.kind === 'lapse' ? r.inner.n : null;
    return o.cands.filter(function (x) { return x.n === n; })[0] || o.cands.filter(function (x) { return x.on; })[0] || o.cands[0] || null;
  }
  function lapseOut(r) {
    var c = lookedAt(r);
    if (!c) return null;
    var q = P.CAND[c.id], to = t(q.lapse);
    var m = function (n) { return fake.money(n).shown; };
    var at = t('CasePricedAtOpen');
    var quote = [
      [t('CandsQPremium'), m(q.premium)],
      [t('OrdersKvLf'), c.pricedAtOpen ? at : m(q.lf)],
      [t('PlSellerDeposit'), c.pricedAtOpen ? at : m(q.deposit)],
      [t('CandsQAccept'), P.days(q.accept)],
      [t('CandsQRuling'), P.days(q.ruling)]
    ];
    if (c.guild && q.cap) quote.push([t('CandsQCap'), m(q.cap)]);
    return {
      c: c, quote: quote,
      state: r.link.lapse === 'loading' ? 'loading' : r.link.lapse === 'unread' ? 'unread' : 'ok',
      law: c.guild ? (r.link.law === 'unread' ? { unread: true } : { text: P.lawText() }) : null,
      rows: [
        { title: t('LapseNotTaken', P.days(q.accept)), sub: t(c.guild ? 'LapseNotTakenGuildSub' : 'LapseNotTakenSub'), word: t(c.guild ? 'LapseRedraw' : 'LapseFullRefund') },
        { title: t('LapseBeforeDelivery'), sub: c.guild ? t('WPayDot2', t('LapseDepositBack'), t('LapseNoRedraw')) : t('LapseDepositBack'), word: t('LapseFullRefund') },
        { title: t('LapseAfterDelivery'), sub: t('LapseAfterDeliverySub', to), word: t('LapseGoesOn') },
        { title: t('LapseInDispute'), sub: t('LapseInDisputeSub'), word: to },
        { title: t('LapseNoRuling', P.days(q.ruling)), sub: t('LapseNoRulingSub'), word: to }
      ]
    };
  }

  SIM.screen('pay-lapse', {
    view: function (ctx) { return { lapse: lapseOut(P.raw(ctx)) }; },
    area: 'pay',
    layout: 'sheet',
    over: 'pay.pick-needed',
    back: 'pay',
    page: 'paylink',
    states: {
      'pay-lapse.ok': { data: { inner: { kind: 'lapse', n: 0 } } },
      'pay-lapse.loading': { data: { inner: { kind: 'lapse', n: 0 }, link: { lapse: 'loading' } }, auto: { step: 'refresh', after: 900 } },
      'pay-lapse.unread': { data: { inner: { kind: 'lapse', n: 0 }, link: { lapse: 'unread' } } }
    },
    steps: {
      'refresh': {
        wait: 900,
        set: function (page, a, ctx) { P.hold(ctx).link.lapse = SIM.env.net === 'down' ? 'unread' : 'ok'; },
        to: function (a, ctx) { return P.raw(ctx).link.lapse === 'unread' ? 'pay-lapse.unread' : 'pay-lapse.ok'; }, args: P.keep
      },

      'pl-pick': {
        set: function (page, a, ctx) {
          var r = P.hold(ctx), st = SIM.router.stack, under = st.length > 1 ? st[st.length - 2] : null;
          P.pickOne(r.link, a.n);
          if (under && /^pay\./.test(under.state)) under.state = P.payState(r);
        },
        back: true
      },

      'pl-history': {
        set: function (page, a, ctx) { var r = P.hold(ctx); r.inner = { kind: 'history', a: a.a, candidate: true, from: a.n, state: 'loading' }; },
        to: 'pay-history.loading', replace: true, args: P.keep
      }
    }
  });
  function history(state, more) {
    var x = { kind: 'history', a: fake.addr.seller, candidate: false, state: state };
    Object.keys(more || {}).forEach(function (n) { x[n] = more[n]; });
    return { inner: x };
  }
  function historyOf(r) { return 'pay-history.' + ((r.inner && r.inner.state) || 'ok'); }

  function historyOut(r) {
    var o = P.shown(r).opened;
    var x = r.inner && r.inner.kind === 'history' ? r.inner : { a: o.seller, candidate: false, state: 'ok' };
    var who = x.a || o.seller;
    var rows = [[t('PlHistoryKeys'), t('WPayArrow2', fake.short(fake.addr.other), fake.short(who)), { mono: true }]];
    if (x.pending) rows.push([t('IdRotStClaim'), fake.short(fake.addr.token), { mono: true }]);
    rows.push([t('PlHistoryDocs'), '12'], [t('PlHistoryAttempts'), '0'], [t('PlHistoryCases'), '9']);
    return {
      title: t('WPayDot2', t('PlHistory'), fake.short(who)),
      note: x.candidate ? t('PlHistoryParty') : null,
      from: x.from === undefined ? null : x.from,
      body: {
        state: x.state || 'ok', rows: rows,
        box: { head: t('ErrECHAINTRANSPORT'), next: t('ErrECHAINTRANSPORTNext'), raw: 'E_CHAIN_TRANSPORT\n3 asked, 0 answered (preview sample)', rawTitle: t('U3RawError') }
      }
    };
  }

  SIM.screen('pay-history', {
    view: function (ctx) { return { history: historyOut(P.raw(ctx)) }; },
    area: 'pay',
    layout: 'sheet',
    over: 'pay.ready',
    back: 'pay',
    page: 'paylink',
    states: {
      'pay-history.ok': { data: history('ok') },
      'pay-history.loading': { data: history('loading'), auto: { step: 'refresh', after: 300 } },
      'pay-history.pending-key': { data: history('ok', { a: fake.addr.judge, candidate: true, pending: true }) },
      'pay-history.error': { data: history('error') },
      'pay-history.none': { data: history('none') }
    },
    steps: {
      'refresh': [
        { at: 'pay-history.loading', wait: 900, set: function (page, a, ctx) { var r = P.hold(ctx); if (r.inner) r.inner.state = SIM.env.net === 'down' ? 'error' : 'ok'; }, to: function (a, ctx) { return historyOf(P.raw(ctx)); }, args: P.keep },
        { at: ['pay-history.error', 'pay-history.none'], set: function (page, a, ctx) { var r = P.hold(ctx); if (r.inner) r.inner.state = 'loading'; }, to: 'pay-history.loading', args: P.keep }
      ],

      'lapse-open': { set: function (page, a, ctx) { P.hold(ctx).inner = { kind: 'lapse', n: a.n }; }, to: function (a, ctx) { return P.lapseState(P.raw(ctx)); }, replace: true, args: P.keep }
    }
  });
})(window.EW, window.EW_SIM);
