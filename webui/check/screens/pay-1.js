(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake, util = EW.util;

  /* What the visitor has set on one link so far, by the entry it was opened with. */
  var drafts = new WeakMap();
  function raw(ctx) { return drafts.get(ctx.args) || ctx.d; }
  function hold(ctx) {
    if (!drafts.has(ctx.args)) drafts.set(ctx.args, util.clone(ctx.d));
    return drafts.get(ctx.args);
  }
  function keep(a, ctx) { return ctx.args; }
  function begin(ctx) {
    var args = {};
    var r = util.clone(ctx.d);
    r.link.pick = null;
    r.link.payout = { accepted: '', value: '', why: null };
    r.link.checks = { state: 'due', series: false, bad: {}, unread: {} };
    drafts.set(args, r);
    return args;
  }

  function sampleAddr(ch) { return '0x' + new Array(41).join(ch); }

  var CAND = {
    lin: { kind: 'judge', address: fake.addr.judge, name: { zh: '林', en: 'Lin' }, ruling: 7, premium: 0.4, lf: 2, deposit: 2.4, lapse: 'LapseFullRefund', accept: 2 },
    chen: { kind: 'judge', address: fake.addr.other, name: { zh: '陈', en: 'Chen' }, ruling: 5, premium: 0.6, lf: 2.5, deposit: 3.1, lapse: 'LapseHalf', accept: 2 },
    wu: { kind: 'judge', address: sampleAddr('a'), name: { zh: '吴', en: 'Wu' }, ruling: 7, premium: 0.5, lf: 2, deposit: 2.5, lapse: 'LapseToSeller', accept: 2 },
    zhao: { kind: 'judge', address: sampleAddr('b'), name: { zh: '赵', en: 'Zhao' }, ruling: 14, premium: 0.3, lf: 1.5, deposit: 1.8, lapse: 'LapseFullRefund', accept: 3 },
    guild: { kind: 'guild', address: fake.addr.guild, name: { zh: '东岸仲裁行会', en: 'East Shore Arbitration Guild' }, ruling: 10, premium: 0.5, lf: 3, deposit: 3.5, lapse: 'LapseFullRefund', accept: 3, cap: 500 },
    north: { kind: 'guild', address: sampleAddr('c'), name: { zh: '北港商事行会', en: 'North Harbour Trade Guild' }, ruling: 10, premium: 0.8, lf: 4, deposit: 4.8, lapse: 'LapseHalf', accept: 3, cap: 2000 }
  };

  var OFF = {
    party: function () { return t('PlParty'); },
    cap: function () { return EW.tn('PhonePlOverCap', 'PlOverCap'); },
    deposit: function () { return t('OrdersStateDepositShort'); },
    price: function () { return t('OrdersStatePriceStale'); },
    unregistered: function () { return t('PlNotRegistered'); },
    unverified: function () { return t('PlUnverified'); },
    docs: function () { return t('ErrEACTJUDGENONE'); },
    quote: function () { return t('ErrEACTQUOTE'); },
    paused: function () { return t('ErrEACTJUDGEPAUSED'); },
    panel: function () { return t('ErrEPOOLPANELEXPIRED'); },
    retired: function () { return t('ErrEP3OFFERRETIRED'); },
    ledger: function () { return t('ErrEACTLEDGERUNDECIDED'); }
  };

  var CHECKS = ['payload', 'terms', 'bound', 'book', 'place', 'revoked', 'expiry', 'series', 'judges', 'quote', 'standard', 'price', 'consent', 'current', 'deposit', 'act'];
  var CHECK_TITLE = {
    payload: 'PlStepPayload', terms: 'PlStepTerms', bound: 'PlStepBound', book: 'PlStepBook', place: 'PlStepPlace', revoked: 'PlStepRevoked',
    expiry: 'PlStepExpiry', series: 'PlStepSeries', judges: 'PlStepJudges', quote: 'CandsTabQuotes', standard: 'PlStepStandard', price: 'PlStepPrice',
    consent: 'PlStepConsent', current: 'PlStepCurrent', deposit: 'PlSellerDeposit', act: 'PlStepAct'
  };

  var FAIL = {
    'revoked': { code: 'E_A1_REVOKED', head: 'ErrEA1REVOKED', next: 'ErrEA1REVOKEDNext' },
    'expired': { code: 'E_P3_EXPIRED', head: 'ErrEP3EXPIRED', next: 'ErrEP3EXPIREDNext' },
    'series-same': { code: 'E_P3_SERIES_SAME', say: function () { return t('WPayDot2', t('ErrEP3SERIESSAME'), fake.order(1).number); }, next: 'ErrEP3SERIESSAMENext', order: true },
    'place-unplaced': { code: 'UNPLACED', head: 'ErrUNPLACED', next: 'ErrUNPLACEDNext' },
    'place-retired': { code: 'SELLER_KEY_RETIRED', head: 'ErrSELLERKEYRETIRED', next: 'ErrSELLERKEYRETIREDNext' },
    'book': { code: 'E_V_ROTATE_NO_CHAIN', head: 'ErrEVROTATENOCHAIN' },
    'judges': { code: '', say: function () { return EW.tn('PhonePlAllHiddenDocs', 'PlAllHiddenDocs'); } },
    'quote': { code: 'E_P3_QUOTE', say: function () { return EW.tn('PhoneErrEP3QUOTE', 'ErrEP3QUOTE'); } },
    'standard-chain': { code: 'E_P3_STANDARD_CHAIN', head: 'ErrEP3STANDARDCHAIN' },
    'standard-logic': { code: 'E_P3_STANDARD_LOGIC', head: 'ErrEP3STANDARDLOGIC', next: 'ErrEP3STANDARDLOGICNext' },
    'standard-nocode': { code: 'E_P3_STANDARD_NOCODE', head: 'ErrEP3STANDARDNOCODE' },
    'past-listing': { code: 'E_A1_PAST_LISTING', head: 'ErrEA1PASTLISTING', next: 'ErrEA1PASTLISTINGNext' },
    'price': { code: '', say: function () { return EW.tn('OrdersStatePriceStale', 'PlPriceStale'); } },
    'consent': { code: '', say: function () { return EW.tn('PhonePlAllHiddenUnregistered', 'PlAllHiddenUnregistered'); } },
    'current': { code: 'E_P3_OFFER_RETIRED', head: 'ErrEP3OFFERRETIRED', next: 'ErrEP3OFFERRETIREDNext' },
    'deposit': { code: '', head: 'OrdersStateDepositShort', nextSay: function () { return t('PlDepositGap', fake.short(fake.addr.seller), fake.money(1.2).shown, fake.money(2.4).shown); } },
    'act': { code: '', head: 'PlAllHiddenAct' }
  };

  var UNREAD = {
    down: { code: 'E_CHAIN_TRANSPORT', head: 'ErrECHAINTRANSPORT', next: 'ErrECHAINTRANSPORTNext', nodes: true },
    one: { code: 'E_CHAIN_UNREAD', head: 'ErrECHAINUNREAD', next: 'WPayOneNode' },
    split: { code: 'E_CHAIN_DISAGREE', head: 'ErrECHAINDISAGREE', next: 'ErrECHAINDISAGREENext', nodes: true },
    wrongchain: { code: 'E_CHAIN_WRONG', head: 'ErrECHAINWRONG', next: 'ErrECHAINWRONGNext', nodes: true }
  };

  function days(n) { return t('WPayDays', n); }

  function full(n) { return Number(n).toFixed(6) + ' USDC'; }
  function chainName(id) {
    var c = fake.chains.filter(function (x) { return x.chainId === id; })[0];
    return c ? c.name : (id === 42161 ? 'Arbitrum One' : String(id));
  }

  function base() {
    var en = SIM.entry || {};
    var live = en.state === 'ok' || en.state === 'back-refused';
    return {
      entry: { state: 'opening', kind: null, chain: null },
      link: {
        item: 0, titled: 'name', unit: 40, chainId: 8453, t1: 7, t2: 3,
        count: live ? en.count : 1,
        countMax: live && en.max ? en.max : 10, maxSaid: !!(live && en.max),
        countBad: !!(live && en.countBad), oneOnly: false,
        checks: { state: 'done', series: false, bad: {}, unread: {} }, open: false,
        follow: null,
        old: null,
        fuel: true, again: false, heldUnread: false,
        back: live ? (en.back || null) : null, backRefused: !!(live && en.backRefused),
        described: { goods: 'board', delivery: 'held', images: true, page: true },
        cands: [{ n: 0, id: 'lin' }, { n: 1, id: 'guild' }], pick: 0,
        law: 'ok',
        lapse: 'ok',
        payout: { accepted: fake.addr.payout, value: fake.addr.payout, why: null },
        ship: live ? en.ship : null, shipTo: null,
        store: true, signed: false
      },
      inner: null,
      signed: null
    };
  }

  function candOut(L, x) {
    var c = CAND[x.id];
    var m = function (n) { return fake.money(n).shown; };
    var cells = [[t('CandsQRuling'), days(c.ruling)], [t('CandsQPremium'), m(c.premium)]];
    if (x.pricedAtOpen) cells.push([t('OrdersKvLf'), t('CasePricedAtOpen')]);
    else { cells.push([t('OrdersKvLf'), m(c.lf)]); cells.push([t('PlSellerDeposit'), m(c.deposit)]); }
    var guild = c.kind === 'guild';
    var off = x.off || null;
    if (!off && guild && L.pick === x.n && L.law === 'unread') off = 'law';
    var name = EW.L(c.name);
    return {
      n: x.n, id: x.id, guild: guild, label: name, address: c.address,
      who: t('WPayDot2', t(guild ? 'CandsGuild' : 'PlCands'), name),
      cells: cells, pricedAtOpen: !!x.pricedAtOpen,
      choosable: !off, on: false,
      note: !off ? '' : (off === 'law' ? t('WPayDot2', t('PlCovenantUnread'), t('ErrECHAINTRANSPORT')) : OFF[off]()),
      addChains: (x.chains || []).map(function (id) { return { chain: id, label: t('LedgerAddChain', chainName(id)) }; })
    };
  }

  function fuelOf(L, n) {
    var f = L.signed || L.again ? null : fake.fuel(L.chainId, n);
    return f ? { eth: f.eth, usdc: f.usdc, on: L.fuel } : null;
  }

  function stepRows(L) {
    var c = L.checks;
    return CHECKS.filter(function (n) { return n !== 'series' || c.series; }).map(function (name) {
      var bad = c.bad && c.bad[name], un = c.unread && c.unread[name];
      var row = { name: name, title: t(CHECK_TITLE[name]), due: c.state === 'due', pass: false, unread: false, code: '', why: '', next: '', word: '', order: false, nodes: false };
      if (row.due) return row;
      if (bad) {
        var f = FAIL[bad];
        row.code = f.code; row.word = t('PlFail'); row.order = !!f.order;
        row.why = f.say ? f.say() : t(f.head);
        row.next = f.nextSay ? f.nextSay() : (f.next ? t(f.next) : '');
      } else if (un) {
        var u = UNREAD[un];
        row.unread = true; row.code = u.code; row.word = t('SetNotRead'); row.nodes = !!u.nodes;
        row.why = t(u.head); row.next = t(u.next);
      } else {
        row.pass = true; row.word = t('PlPass');
      }
      return row;
    });
  }

  function rungs() {
    var say = function (buyer, seller, bearer) { return t('WPayRungSay', t('PlToBuyer'), buyer, t('PlToSeller'), seller, t(bearer)); };
    return [
      [t('PlRungN', 1), say('100%', '0%', 'PlBearerSeller'), EW.L({ zh: '未收到货,或收到的不是所订的商品', en: 'Nothing arrived, or what arrived is not the item ordered' })],
      [t('PlRungN', 2), say('50%', '50%', 'PlBearerSplit'), EW.L({ zh: '商品有明显瑕疵,买家愿意留下', en: 'The item has a clear defect and the buyer keeps it' })],
      [t('PlRungN', 3), say('0%', '100%', 'PlBearerBuyer'), EW.L({ zh: '商品与描述相符', en: 'The item matches the description' })]
    ];
  }

  function termsText(it, L) {
    var pad = function (k, v) { return k + new Array(Math.max(1, 13 - k.length)).join(' ') + v; };
    return [
      'eravon.terms/1 (preview sample)', '',
      pad('chainId', L.chainId),
      pad('amount', fake.money(L.unit).whole),
      pad('t1', (L.t1 * 86400) + '  delivery, s'),
      pad('t2', (L.t2 * 86400) + '  confirmation, s'),
      pad('rungs', '10000/0/seller'),
      pad('', '5000/5000/split'),
      pad('', '0/10000/buyer'), '',
      'token  USDC', fake.addr.token, '',
      'seller', it.seller, '',
      L.cands.map(function (x) { return 'candidate  ' + CAND[x.id].kind + '\n' + CAND[x.id].address; }).join('\n\n'), '',
      'goods', fake.hash.doc, '',
      'delivery', fake.hash.doc, '',
      'terms hash', fake.hash.terms
    ].join('\n');
  }

  var SEG_WORD = { board: 'GoodsTextOnBoard', held: 'PlSegHeld', missing: 'PlSegMissing' };

  function lawText() {
    return EW.L({
      zh: '东岸仲裁行会约法(样例)\n一、本会判官由名单簿抽签产生,买卖双方不得指定。\n二、判官须在接单期内接单,在裁决期内作出裁决。\n三、判官辞任或逾期未裁决的,依辞任条款处置。',
      en: 'East Shore Arbitration Guild covenant (sample)\n1. Judges are drawn from the panel book; neither party may name one.\n2. A judge accepts within the acceptance window and rules within the ruling window.\n3. If a judge resigns or does not rule in time, the resignation terms apply.'
    });
  }

  function shown(r) {
    var L = r.link, it = fake.order(L.item || 0);
    var steps = stepRows(L);
    var stepsState = steps.some(function (s) { return s.due; }) ? 'due'
      : steps.some(function (s) { return !s.pass && !s.unread; }) ? 'fail'
        : steps.some(function (s) { return s.unread; }) ? 'unread' : 'pass';
    var failed = steps.filter(function (s) { return !s.pass && !s.unread && !s.due; }).length;
    var stepsSummary = stepsState === 'due' ? t('PlDue') : stepsState === 'fail' ? t('WPayChecksFailed', failed) : stepsState === 'unread' ? t('SetNotRead') : t('PlAllPass');

    var cands = stepsState === 'due' ? [] : L.cands.map(function (x) { return candOut(L, x); });
    var free = cands.filter(function (c) { return c.choosable; });
    var pick = L.pick;
    if ((pick === null || pick === undefined) && free.length === 1) pick = free[0].n;
    cands.forEach(function (c) { c.on = c.n === pick; });
    var on = cands.filter(function (c) { return c.on; })[0] || null;
    var chosen = on && on.choosable ? on : null;

    var count = L.oneOnly ? 1 : L.count;
    var amount = fake.money(L.unit), total = fake.money(L.unit * count);
    var title = L.titled === 'untitled' ? t('BoUntitled') : L.titled === 'private' ? t('PlGoodsPrivate') : it.name;
    var network = chainName(L.chainId);

    var covenant = null;
    if (on && on.guild) {
      var g = CAND[on.id];
      covenant = {
        loading: L.law === 'loading',
        unread: L.law === 'unread' ? on.note : null,
        rows: L.law === 'ok' ? [
          [t('CandsQPremium'), fake.money(g.premium).shown], [t('OrdersKvLf'), fake.money(g.lf).shown], [t('CandsQRuling'), days(g.ruling)],
          [t('CandsQLapse'), t(g.lapse)], [t('CandsQCap'), fake.money(g.cap).shown], [t('CandsQAccept'), days(g.accept)]
        ] : null,
        text: L.law === 'ok' ? lawText() : null
      };
    }

    var lapses = cands.map(function (c) {
      if (L.lapse === 'loading') return { key: c.address, n: c.n, title: c.who, loading: true };
      if (L.lapse === 'unread') return { key: c.address, n: c.n, title: c.who, err: t('ErrECHAINTRANSPORT') };
      return { key: c.address, n: c.n, title: c.who, sub: '', word: t(CAND[c.id].lapse) };
    });

    var p = L.payout;
    var payout = {
      accepted: p.accepted || '', tried: p.why ? p.value : '', value: p.value || '',
      why: p.why === 'bad' ? t('PlKeyPayoutBad') : p.why === 'own' ? t('WPayPayoutOwn') : p.why === 'empty' ? t('PlKeyNoPayout') : null,
      next: p.why === 'bad' ? t('ErrEVAULTADDRESSNext') : null,
      ownKey: p.why === 'own'
    };

    var payKey = { enabled: true, why: '', word: t('WPayPlace'), at: '', saidAbove: false };
    function stop(why, at, saidAbove) { payKey.enabled = false; payKey.why = why; payKey.at = at || ''; payKey.saidAbove = !!saidAbove; }
    if (!L.store) stop(t('WPayStoreBlocked'), '', true);
    else if (stepsState === 'due') stop(t('PlDue'), 'checks');
    else if (stepsState === 'fail') stop(t('PlKeyFailed'), 'checks');
    else if (stepsState === 'unread') stop(t('SetNotRead'), 'checks');
    else if (!chosen) stop(t('PlKeyNoPick'), 'cands');
    else if (p.why === 'bad') stop(t('PlKeyPayoutBad'), 'payout');
    else if (!p.accepted || p.why) stop(t('PlKeyNoPayout'), 'payout');
    else if (L.signed) { stop(t('PlSignedUnpaid'), ''); payKey.word = t('WPayPlaced'); }
    else if (L.heldUnread) stop(t('PlHeldUnread'), '', true);

    var heldNo = fake.order(1).number;
    var oldHeld = L.old === 'held' ? t('PlOldHeld', heldNo) : L.old === 'full' ? t('PlOldPaidFull', heldNo) : L.old === 'here-full' ? t('PlHerePaidFull', heldNo) : null;

    var confirm = null;
    if (chosen) {
      var c = CAND[chosen.id], many = count > 1;
      var per = function (k) { return many ? t('WPayDot2', k, t('PlPerOrder')) : k; };
      var rows = [[t('PlTitle'), title]];
      if (many) rows.push([t('PlQuantity'), String(count)], [t('PlPerOrder'), amount.shown], [t('TrTotal'), total.shown]);
      rows.push(
        [t('GoodsT1'), t('WPayTermLine', days(L.t1), t('GoodsT2'), days(L.t2))],
        [t('PlPickedCand'), chosen.who],
        [t('CandsQLapse'), t(c.lapse)],
        [t('SetNetwork'), network],
        [per(t('CandsQPremium')), t('FeeBySeller', fake.money(c.premium).shown)]);
      if (chosen.pricedAtOpen) rows.push([per(t('OrdersKvLf')), t('PlPricedAtOpen')]);
      else rows.push([per(t('OrdersKvLf')), t('PlFeeLfNote', fake.money(c.lf).shown)], [per(t('PlSellerDeposit')), t('PlDepositSay', fake.money(c.deposit).shown)]);
      if (L.ship) rows.push([t('ShipOne'), L.shipTo ? EW.L(L.shipTo.label) : t('WPayShipAfterOpen')]);
      if (L.back) rows.push([t(many ? 'PlBackAll' : 'PlBackRow'), hostOf(L.back)]);
      var rawRows = [[t('OrdersAmount'), full(L.unit)], [t('AmtRaw'), amount.whole], [t('IdSeatAuthor'), it.seller], [t('PlPayout'), payout.accepted]];
      if (L.back) rawRows.push([t('PlBackRow'), L.back]);
      var missing = [];
      if (L.described.goods === 'missing') missing.push(t('PlSegWithout', t('PlSegGoods')));
      if (L.described.delivery === 'missing') missing.push(t('PlSegWithout', t('GoodsDeliveryNote')));
      confirm = { rows: rows, raw: rawRows, missing: missing, separate: many ? t('PlSeparateN', count) : null, covenant: chosen.guild };
    }

    var opened = {
      title: title, chainId: L.chainId, network: network, amount: amount, fuel: fuelOf(L, count), amountFull: full(L.unit), total: total,
      count: count, countMax: L.countMax, maxSaid: L.maxSaid, countBad: L.countBad, oneOnly: L.oneOnly,
      seller: it.seller, sellerShort: fake.short(it.seller), t1: days(L.t1), t2: days(L.t2),
      steps: steps, stepsState: stepsState, stepsSummary: stepsSummary, passed: stepsState === 'pass',
      seeking: L.follow === 'seeking',
      followed: typeof L.follow === 'number' ? t('PlFollowed', L.follow) : null,
      followUnread: L.follow === 'unread' ? { head: t('ErrEFOLLOWUNREAD'), next: t('ErrEFOLLOWUNREADNext') } : null,
      oldHeld: oldHeld, oldHeldOrder: oldHeld ? { instance: fake.order(1).instance, label: heldNo } : null,
      heldUnread: L.heldUnread ? { head: t('PlHeldUnread'), detail: 'E_STORE_READ\norder file unreadable (preview sample)' } : null,
      again: L.again ? { enabled: true, head: t('PlAgainHead', fake.order(0).number), instance: fake.order(0).instance } : null,
      backRefused: L.backRefused,
      described: { goods: t(SEG_WORD[L.described.goods]), delivery: t(SEG_WORD[L.described.delivery]), page: L.described.page ? 'https://shop.example/item/coffee-250' : null },
      rungs: rungs(),
      terms: { human: t('WPayTermsHuman', days(L.t1), days(L.t2), 3), text: termsText(it, L) },
      cands: cands, covenant: covenant, lapses: lapses,
      histories: [{ address: it.seller, label: fake.short(it.seller) }].concat(cands.filter(function (c) { return !c.guild; }).map(function (c) { return { address: c.address, label: c.who }; })),
      payout: payout, payKey: payKey, confirm: confirm,
      ship: L.ship, shipTo: L.shipTo ? { label: EW.L(L.shipTo.label), line: EW.L(L.shipTo.line) } : null,
      reads: { asked: 3, answered: SIM.env.net === 'partial' ? 2 : 3, agreed: true },
      store: L.store, signedHere: L.signed, sameSeries: fake.order(1).instance,
      held: (r.signed && r.signed.orders && r.signed.orders[0]) ? r.signed.orders[0].instance : fake.order(0).instance
    };
    return { r: r, entry: r.entry, opened: opened, inner: r.inner, signed: r.signed };
  }

  function hostOf(url) {
    var m = /^https:\/\/([^\/]+)/.exec(String(url || ''));
    return m ? m[1] : String(url || '');
  }

  function takePayout(L, a) {
    a = String(a === undefined || a === null ? '' : a).trim();
    var p = L.payout;
    p.value = a;
    if (!a) { p.why = 'empty'; p.accepted = ''; return; }
    if (!/^0x[0-9a-fA-F]{40}$/.test(a)) { p.why = 'bad'; p.accepted = ''; return; }
    if (a.toLowerCase() === fake.addr.buyer.toLowerCase()) { p.why = 'own'; p.accepted = ''; return; }
    p.why = null; p.accepted = a.toLowerCase(); p.value = p.accepted;
  }
  function takeCount(L, v) {
    var n = Math.round(Number(v));
    if (!(n >= 1)) n = 1;
    L.count = Math.min(L.countMax, n);
    L.countBad = false;
  }
  function pickOne(L, n) { L.pick = n; L.law = 'ok'; }

  function lapseState(r) { var s = r.link.lapse; return s === 'loading' ? 'pay-lapse.loading' : s === 'unread' ? 'pay-lapse.unread' : 'pay-lapse.ok'; }

  function landChecks(L) {
    L.checks.state = 'done';
    if (SIM.env.net === 'down') { L.checks.unread = { payload: 'down' }; return; }
    L.checks.unread = {};
    if (L.law !== 'ok') L.law = 'ok';
    if (L.lapse !== 'ok') L.lapse = 'ok';
  }

  function payState(r) {
    var o = shown(r).opened, L = r.link;
    if (!L.store) return 'pay.store-blocked';
    if (o.stepsState === 'due') return 'pay.verifying';
    if (o.stepsState === 'fail') return 'pay.blocked';
    if (o.stepsState === 'unread') return 'pay.unread';
    if (L.again) return 'pay.again';
    if (o.payKey.at === 'cands') return 'pay.pick-needed';
    if (o.payKey.at === 'payout') return L.payout.why === 'bad' || L.payout.why === 'own' ? 'pay.payout-bad' : 'pay.payout-empty';
    if (L.signed) return 'pay.signed';
    if (L.heldUnread) return 'pay.held-unread';
    return 'pay.ready';
  }

  function confirmState(r) {
    var s = shown(r).opened, L = r.link;
    if (s.confirm && s.confirm.covenant) return 'pay-confirm.guild';
    if (s.count > 1) return 'pay-confirm.many';
    if (L.ship) return 'pay-confirm.ship';
    if (L.back) return 'pay-confirm.back';
    if (s.confirm && s.confirm.missing.length) return 'pay-confirm.missing-seg';
    return 'pay-confirm.one';
  }

  function handArgs(r) {
    var g = r.signed;
    var n = g && g.orders && g.orders.length ? g.orders.length : r.link.count;
    return n > 1 ? { n: n } : {};
  }

  function resumeTo(r) { return r.link.again ? 'pay-address' : 'order-save'; }
  function resumeArgs(r) { return r.link.again ? {} : handArgs(r); }
  function docState(r) {
    var k = (r.inner && r.inner.k) || 'goods';
    var st = r.link.described[k];
    if (st === 'board') return k === 'goods' && r.link.described.images ? 'pay-doc.img' : 'pay-doc.on-board';
    return st === 'held' ? 'pay-doc.held' : 'pay-doc.missing';
  }

  function linkSteps(stateOf) {
    var land = function (a, ctx) { return stateOf(raw(ctx)); };
    return {
      'refresh': stateOf.due ? [
        { at: stateOf.due, wait: 1500, set: function (page, a, ctx) { var L = hold(ctx).link; landChecks(L); }, to: land, args: keep },
        { set: function (page, a, ctx) { var L = hold(ctx).link; L.checks.state = 'due'; L.open = false; }, to: function () { return stateOf.due; }, args: keep }
      ] : { wait: 1200, set: function (page, a, ctx) { landChecks(hold(ctx).link); }, to: land, args: keep },
      'pl-count': { set: function (page, a, ctx) { takeCount(hold(ctx).link, a.v); }, to: land, args: keep },
      'pl-fuel': { set: function (page, a, ctx) { hold(ctx).link.fuel = a.on; }, to: land, args: keep },
      'pl-pick': { set: function (page, a, ctx) { pickOne(hold(ctx).link, a.n); }, to: land, args: keep },
      'pl-payout': { set: function (page, a, ctx) { var r = hold(ctx); takePayout(r.link, a.a); }, to: land, args: keep },

      'pl-fresh': { set: function (page, a, ctx) { var L = hold(ctx).link; L.again = false; L.signed = false; L.old = null; }, to: land, args: keep },

      'bo-open': { to: function (a, ctx) { return resumeTo(raw(ctx)); }, args: function (a, ctx) { return resumeArgs(raw(ctx)); } },

      'pd-doc': { set: function (page, a, ctx) { hold(ctx).inner = { kind: 'doc', k: a.k === 'delivery' ? 'delivery' : 'goods', checked: null, image: null }; }, to: function (a, ctx) { return docState(raw(ctx)); }, args: keep },
      'lapse-open': { set: function (page, a, ctx) { hold(ctx).inner = { kind: 'lapse', n: a.n }; }, to: function (a, ctx) { return lapseState(raw(ctx)); }, args: keep },
      'pl-history': { set: function (page, a, ctx) { hold(ctx).inner = { kind: 'history', a: a.a, candidate: !!a.candidate, state: 'loading' }; }, to: 'pay-history.loading', args: keep },
      'home-order': { to: 'order' }
    };
  }

  var RAW = {
    link: 'E_LINK_SHAPE\npointer: missing field `hash` (preview sample)',
    notpay: 'E_P1_NOT_LISTING\nrecord kind: settlement (preview sample)',
    chain: 'E_CHAIN_NOT_ADDED\nchainId 42161 (preview sample)',
    nonode: 'E_P3_NO_ENDPOINT\nchainId 8453 (preview sample)',
    down: 'E_CHAIN_TRANSPORT\n3 asked, 0 answered (preview sample)',
    one: 'E_CHAIN_UNREAD\n3 asked, 1 answered (preview sample)',
    split: 'E_CHAIN_DISAGREE\n3 asked, 3 answered, 1 + 1 + 1 (preview sample)',
    wrongchain: 'E_CHAIN_WRONG\nwant chainId 8453, got 10 (preview sample)',
    unposted: 'E_LINK_UNPOSTED\n' + fake.hash.terms,
    listing: 'E_LISTING_SHAPE\nlisting record does not decode (preview sample)'
  };
  function failState(kind) {
    return { data: { entry: { state: 'fail', kind: kind, chain: kind === 'chain' ? { id: 42161, name: 'Arbitrum One' } : null, raw: RAW[kind] } } };
  }
  function openTo(a, ctx) {
    if (!ctx.scene.hasKey) return 'entry.need-key';
    if (SIM.env.net === 'down') return 'entry.fail-down';
    return 'pay.verifying';
  }
  function openArgs(a, ctx) { return ctx.scene.hasKey && SIM.env.net !== 'down' ? begin(ctx) : {}; }

  SIM.screen('entry', {
    area: 'pay',
    layout: 'flow',
    page: 'paylink',
    base: base,
    states: {
      'entry.opening': { auto: { step: 'pl-open', after: 1300 } },
      'entry.need-key': { layout: 'gate', data: { entry: { state: 'need-key' } } },
      'entry.fail-link': failState('link'),
      'entry.fail-notpay': failState('notpay'),
      'entry.fail-chain': failState('chain'),
      'entry.fail-nonode': failState('nonode'),
      'entry.fail-down': failState('down'),
      'entry.fail-one': failState('one'),
      'entry.fail-split': failState('split'),
      'entry.fail-wrongchain': failState('wrongchain'),
      'entry.fail-unposted': failState('unposted'),
      'entry.fail-listing': failState('listing')
    },
    defaults: { scene: { first: 'entry.need-key' } },
    steps: {
      'pl-open': [
        { at: 'entry.opening', to: openTo, args: openArgs, replace: true },
        { at: ['entry.fail-down', 'entry.fail-one', 'entry.fail-split'], via: 'entry.opening', wait: 1300, to: openTo, args: openArgs, replace: true }
      ]
    }
  });

  function view(ctx) {
    var r = raw(ctx), s = shown(r);
    return { opened: s.opened, folds: {}, typed: null, ticking: null, stepsOpen: !!r.link.open };
  }
  var payOf = function (r) { return payState(r); };
  payOf.due = 'pay.verifying';

  SIM.pay = {
    raw: raw, hold: hold, keep: keep, shown: shown, base: base, linkSteps: linkSteps, view: view, pickOne: pickOne, lapseState: lapseState,
    payState: payState, confirmState: confirmState, docState: docState, handArgs: handArgs, CAND: CAND, days: days, lawText: lawText
  };

  SIM.screen('pay', {
    area: 'pay',
    layout: 'flow',
    page: 'paylink',
    base: base,
    view: view,
    states: {
      'pay.ready': { },
      'pay.verifying': { data: { link: { checks: { state: 'due' } } }, auto: { step: 'refresh', after: 400 } },
      'pay.blocked': { data: { link: { checks: { bad: { revoked: 'revoked' } } } } },
      'pay.unread': { data: { link: { checks: { unread: { deposit: 'down' } } } } },
      'pay.untitled': { data: { link: { titled: 'untitled' } } },
      'pay.private': { data: { link: { titled: 'private', described: { goods: 'missing', delivery: 'missing', page: false } } } },
      'pay.back-refused': { data: { link: { backRefused: true } } },
      'pay.count-bad': { data: { link: { count: 1, countBad: true } } },
      'pay.seeking': { data: { link: { follow: 'seeking' } } },
      'pay.followed': { data: { link: { follow: 2 } } },
      'pay.follow-unread': { data: { link: { follow: 'unread' } } },
      'pay.old-held': { data: { link: { follow: 2, old: 'held' } } },
      'pay.old-full': { data: { link: { follow: 2, old: 'full' } } },
      'pay.here-full': { data: { link: { old: 'here-full' } } },
      'pay.again': { data: { link: { again: true } } },
      'pay.held-unread': { data: { link: { heldUnread: true } } },
      'pay.fuel-off': { as: 'pay.ready', data: { link: { fuel: false } } },
      'pay.fuel-none': { as: 'pay.ready', data: { link: { chainId: 10 } } },
      'pay.qty': { data: { link: { count: 2 } } },
      'pay.qty-max': { data: { link: { count: 5, countMax: 5, maxSaid: true } } },
      'pay.qty-one': { data: { link: { oneOnly: true } } },
      'pay.ship': { data: { link: { ship: true, shipTo: { label: { zh: '家', en: 'Home' }, line: { zh: '样例市 样例路 1 号', en: '1 Sample Road, Sample City' } } } } },
      'pay.store-blocked': { data: { link: { store: false } } },
      'pay.pick-needed': { data: { link: { cands: [{ n: 0, id: 'lin' }, { n: 1, id: 'chen' }, { n: 2, id: 'guild' }], pick: null } } },
      'pay.payout-empty': { data: { link: { payout: { accepted: '', value: '', why: null } } } },
      'pay.payout-bad': { data: { link: { payout: { accepted: '', value: '0x7777abcd', why: 'bad' } } } },
      'pay.signed': { data: { link: { signed: true } } },
      'pay.trading-off': { data: function (lite) { return { link: { again: lite.scene.order === 'signed', old: lite.scene.order === 'paid' ? 'here-full' : null } }; } }
    },
    defaults: {
      net: { down: 'pay.unread' },
      scene: { signed: 'pay.again', paid: 'pay.here-full' }
    },
    steps: linkSteps(payOf)
  });
})(window.EW, window.EW_SIM);
