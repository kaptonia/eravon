(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake;
  var K = SIM.ord;
  var RAW = 'sample (preview data)';
  function key(act, label, fee) {
    return { act: act, label: t(label), enabled: true, why: '', fee: fee };
  }
  function num(money) { return parseFloat(money.shown); }
  function outcomeOf(kind, o) {
    var a = num(o.amount), fee = a * 0.01;
    var m = function (n) { return fake.money(n).shown; };
    if (kind === 'completed') return t('OrdersOutcome', m(0), m(0), m(a - fee));
    if (kind === 'ruled') return t('OrdersOutcome', m(a / 2), m(a / 2), m(a / 2 - fee));
    if (kind === 'settled') return t('OrdersOutcome', m(a / 4), m(a / 4), m(a * 0.75 - fee));
    if (kind === 'refunded') return t('OrdersEndSellerRefund');
    if (kind === 'lapsed') return t('OrdersEndJudgeLate');
    if (kind === 'expired') return t('OrdersNoteExpired');
    return null;
  }
  function splitOf(kind, o) {
    var a = num(o.amount), fee = a * 0.01;
    var m = function (n) { return fake.money(n).shown; };
    var later = t('OrdersSplitLater');
    var v = [later, later, later, later];
    if (kind === 'completed') v = [m(0), m(a - fee), m(fee), m(0)];
    if (kind === 'ruled' || kind === 'lapsed') v = [m(a / 2), m(a / 2 - fee), m(fee), m(2)];
    if (kind === 'settled') v = [m(a / 4), m(a * 0.75 - fee), m(fee), m(0)];
    if (kind === 'refunded') v = [m(a), m(0), m(0), m(0)];
    return [[t('OrdersSplitBuyer'), v[0]], [t('OrdersSplitSeller'), v[1]], [t('OrdersSplitJudge'), v[2]], [t('OrdersSplitBond'), v[3]]];
  }
  function sharesOf(kind, o) {
    var a = num(o.amount), mine = kind === 'ruled' ? a / 2 : (kind === 'settled' ? a / 4 : null);
    if (mine === null) return null;
    var theirs = a - mine - a * 0.01;
    return { mine: fake.money(mine).shown, theirs: fake.money(theirs).shown, share: Math.round(mine / a * 100) };
  }
  function openOf(kind, n, opt) {
    opt = opt || {};
    var st = K.ST[kind], o = fake.order(n), pre = st.pre;
    var due = st.due !== undefined ? fake.due(st.due) : null;
    var at = due ? due.at : '';
    var full = o.amount, zero = fake.money(0);
    var op = {
      instance: o.instance, tab: opt.tab || 'overview', sheet: null,
      head: {
        title: kind === 'stage-off' ? t('OrdersSeriesStage', o.name, 2, 3) : (o.name || t('BoUntitled')),
        say: t(st.word), shade: st.shade, past: (st.past || opt.past) ? t('OrdersPastPill') : null,
        number: o.number, amount: o.amount, placed: o.placed
      },
      budget: null, card: null, ops: [], said: null, term: null, canComplain: false,
      gate: K.gate(kind === 'pay-locked' ? K.doorLeft(K.argDoor()) : ''),
      n: n, kind: kind, agent: !!opt.agent, readOnly: !!opt.readOnly, stale: opt.stale ? { at: fake.at(-5) } : null, offer: null
    };
    if (opt.said) op.said = { bad: true, head: t('ToastNotSent'), next: t('SaidNext'), detail: 'E_SEND_FAILED\n' + RAW, feeChain: null };

    var AFTER = {
      'pay': 'WOrdLapseBack', 'pay-part': 'WOrdLapseBack', 'pay-locked': 'WOrdLapseBack', 'trading-off': 'WOrdLapseBack', 'wait-open': 'WOrdLapseBack', 'lapsed-open': 'WOrdLapseBack',
      'short-deposit': 'OrdersWhyDeposit', 'short-old': 'BoPastShut', 'revoked-open': 'BoRevokedTake', 'ended': 'WPayAddrEmpty',
      'await-confirm': 'WOrdAutoPay', 'confirm-passed': 'WOrdStillConfirm', 'delivery-overdue': 'WOrdClosesBack',
      'judge-overdue': 'HeadJudgeOverdue', 'accept-overdue': 'BoHeadAcceptOverdue'
    };
    var after = kind === 'stage-off' ? t('OrdersWhyStageRefunded', 1) : (AFTER[kind] ? t(AFTER[kind]) : '');
    if (due || after) {
      op.term = {
        label: !due ? '' : t('WOrdLabelN', t(pre ? 'SetOpenWindow' : (kind === 'await-confirm' ? 'BoApplyBy' : 'OrdersColDeadline')), at),
        left: due ? due.left : null, total: due && due.left > 0 && st.span ? st.span * 3600 : null,
        after: after, warn: st.shade === 'warn' || pre === 'short'
      };
      if (kind === 'wait-open' || kind === 'disputed') op.term.warn = false;
    }

    var refundTo = { k: t('BoRefundTo'), v: o.payout, mono: true };
    var arrived = function (m) { return { k: t('BoArrived'), v: m.shown }; };

    if (pre === 'pay') {
      var have = fake.money(kind === 'pay-part' ? 15 : 0);
      var rest = fake.money(num(full) - num(have));
      op.budget = {
        form: 'pay', title: t('PlTabPay'), sub: t('BoWaitArrival', have.shown.split(' ')[0], full.shown), have: have,
        payout: fake.short(o.payout), payoutFull: o.payout, facts: [arrived(have)],
        keys: [key('wallet', 'BoOpenInWallet'), key('copy', 'IdDoCopy')],
        cancel: key('cancel', num(have) > 0 ? 'BoActCancelRefund' : 'BoActCancel', true),
        uri: fake.payUri(EW.util.merge(o, { amount: rest })), code: fake.code(fake.payUri(EW.util.merge(o, { amount: rest }))), scan: t('BoPayScan'), waiting: have.shown, lead: 'wallet', due: due
      };
    } else if (pre === 'wait') {
      op.budget = {
        form: 'wait', title: t('PlTabPay'), sub: t('BoWaitOpenBy', at), have: full, payout: fake.short(o.payout), payoutFull: o.payout,
        facts: [arrived(full), refundTo],
        keys: [key('open', 'BoActOpenCase', true)], cancel: key('cancel', 'BoActCancelRefund', true), due: due
      };
    } else if (pre === 'short') {
      op.budget = {
        form: 'short', title: t('PlTabPay'), sub: t(kind === 'short-old' ? 'BoPastShut' : 'OrdersWhyDeposit'), have: zero, payout: fake.short(o.payout), payoutFull: o.payout,
        facts: [arrived(zero), refundTo], keys: [], cancel: key('cancel', 'BoActCancel', true), due: due
      };
    } else if (pre === 'lapsed') {
      op.budget = {
        form: 'lapsed', title: t('PlTabPay'), sub: kind === 'revoked-open' ? t('BoRevokedTake') : t('BoNotOpenedBy', at), have: full, payout: fake.short(o.payout), payoutFull: o.payout,
        facts: [arrived(full), refundTo], keys: [key('expire', 'BoActExpire', true)], lead: 'expire', due: null
      };
    } else if (pre === 'stageOff') {
      op.budget = {
        form: 'stageOff', title: t('PlTabPay'), sub: t('OrdersWhyStageRefunded', 1), have: full, payout: fake.short(o.payout), payoutFull: o.payout,
        facts: [arrived(full), refundTo], keys: [], cancel: key('cancel', 'BoActCancelRefund', true), due: null
      };
    } else if (pre === 'ended') {
      op.budget = {
        form: 'ended', title: t('PlTabPay'), sub: t('WPayAddrEmpty'), have: zero, payout: fake.short(o.payout), payoutFull: o.payout,
        facts: [arrived(zero), refundTo], keys: [], due: null
      };
    } else if (pre === 'error') {
      op.budget = { form: 'error', title: t('PlTabPay'), sub: '', box: { head: t('SyncReadFail'), next: t('SyncTryLater'), raw: 'E_BUDGET_UNREAD\n' + RAW, rawTitle: t('U3RawError') }, facts: [], keys: [], due: null };
    } else {
      var c = { say: t(st.word), shade: st.shade, deadline: at, due: due, lead: null, main: [], done: !!st.done, outcome: null, shares: sharesOf(kind, o), closedAt: null };
      var commit = key('commit', 'OrdersEvidenceKey', true), advance = key('advance', 'BoActAdvance', true), settle = key('settle', 'BoActSettle', false);
      var confirm = key('confirm', 'BoActConfirm', true), hand = key('confirmHand', 'BoActConfirmHand', false), dispute = key('dispute', 'BoActDispute', true);
      switch (kind) {
        case 'await-accept': case 'await-delivery': op.ops = [commit]; break;
        case 'await-redraw': op.ops = [commit, advance]; break;
        case 'await-confirm':

          c.lead = 'confirmHand'; c.main = [hand, dispute]; op.ops = [confirm, commit];
          break;
        case 'confirm-handed': c.main = [confirm]; op.ops = [hand, commit]; break;
        case 'confirm-passed': c.lead = 'confirmHand'; c.main = [hand, confirm]; op.ops = [commit, advance]; break;
        case 'disputed': c.main = [commit]; op.ops = [settle]; break;
        case 'judge-overdue': c.lead = 'advance'; c.main = [advance]; op.ops = [commit, settle]; op.canComplain = true; break;
        case 'delivery-overdue': c.lead = 'advance'; c.main = [advance]; op.ops = [commit]; break;
        case 'accept-overdue': c.lead = 'advance'; c.main = [advance]; op.ops = [commit]; break;
        default:
          if (st.done) {
            c.main = [key('export', 'IdExportGroup')];
            c.outcome = outcomeOf(kind, o);

            if (kind === 'ruled') { c.main.unshift(key('sweep', 'BoActSweep', true)); c.lead = 'sweep'; op.canComplain = true; }
          }
      }
      if (opt.offer) {
        op.offer = { line: t('PhoneBhNoteOffer', o.name, fake.at(30)) };
      }
      if (opt.agent) { c.lead = 'confirm'; c.main = [confirm, dispute]; op.ops = [commit]; }
      if (opt.past) {
        hand.enabled = false; hand.why = t('ErrEP6PASTLACKS');
        c.lead = 'confirm'; c.main = [confirm, dispute]; op.ops = [hand, commit];
      }
      op.card = c;
    }
    if (op.readOnly) {
      op.ops = []; op.canComplain = false;
      if (op.card) { op.card.main = []; op.card.lead = null; }
      if (op.budget) { op.budget.keys = []; op.budget.cancel = null; }
    }

    var opened = !pre;
    op.basics = {
      number: o.number, instance: o.instance, chain: o.chain, chainId: o.chainId, coin: o.amount.shown.replace(/^\S+\s+/, ''), explorer: K.explorer('address', o.instance),
      seller: o.seller, sellerLabel: o.sellerLabel, sellerShort: fake.short(o.seller), deadline: at,
      judge: opened ? o.judgeLabel : t('BoJudgeAtOpen'), judgeGo: opened,
      goodsDoc: t('CaseFrozen'), goodsMissing: false, lfGap: null,
      openBy: pre && pre !== 'error' && due ? t('BoOpenByLapse', at) : null,
      refundTo: o.payout, receipt: op.readOnly ? null : fake.receipt, receiptCode: op.readOnly ? null : fake.code(fake.receipt), backUrl: EW.site.home + 'orders/' + o.number, receiptFetch: !!EW.site.own.api.orders, backHost: String(EW.site.home).replace(/^https?:\/\//, '').replace(/\/.*$/, ''),
      ship: !!o.ship, shipLabel: o.shipTo ? o.shipTo.label : null
    };
    op.details = [
      [t(opened ? 'SetContractAddr' : 'BoPayAddr'), o.instance],
      [t('IdAddress'), op.agent ? '0x' + new Array(21).join('12') : fake.addr.buyer],
      [t('BoSellerAddr'), o.seller],
      [t('OrdersKvAddrNow'), o.seller],
      opened ? [t('OrdersKvJudgeAddr'), o.judge] : null,
      [t('PlToken'), fake.addr.token],
      [t('OrdersAmount'), o.amount.whole],
      kind === 'unknown' ? [t('OrdersKvStateRaw'), '0x0b'] : null
    ].filter(Boolean);

    var delivered = ['await-confirm', 'confirm-handed', 'confirm-passed', 'disputed', 'judge-overdue', 'completed', 'ruled', 'settled', 'refunded', 'lapsed'].indexOf(kind) >= 0;
    op.delivery = { done: delivered, state: t(delivered ? 'BoDelivered' : 'BoNotDelivered'), inMessages: delivered, rows: [] };

    var fought = ['disputed', 'judge-overdue', 'ruled', 'settled', 'lapsed'].indexOf(kind) >= 0;
    op.dispute = fought ? { rows: [[t('BoRuleBy'), due ? due.at : fake.at(-30)], [t('OrdersBuyerLf'), fake.money(2).shown], [t('BoEvidence'), '2']], seal: true } : null;

    var evs = K.eventsOf({ i: n, o: o, kind: kind });
    if (op.card && op.card.done && evs.length) op.card.closedAt = evs[0].at;
    op.record = { secs: [], rows: evs.map(function (e) { return [e.at, e.event, e.tx, e.minute]; }), empty: t('BoRecordNone') };
    if (opt.record === 'none') op.record.rows = [];
    if (opt.record === 'fail') { op.record.rows = []; op.record.box = { head: t('SyncReadFail'), next: t('SyncTryLater'), raw: 'E_RECORD_UNREAD\n' + RAW, rawTitle: t('U3RawError') }; }

    op.fee = {
      rows: [
        [t('ExPrice'), o.amount.shown],
        [t('CandsQPremium'), t('FeeBySeller', fake.money(num(o.amount) * 0.01).shown)],
        [t('BoMineFee'), t('WOrdDot', fake.money(0.00012, 'ETH').shown, t('BoTxs', 2))]
      ],
      split: splitOf(kind, o)
    };
    return op;
  }
  function mk(kind, opt) {
    return function () {
      var op = openOf(kind, K.argN(), opt);
      if (!op.n) K.seeDoor(K.doorOf(op.gate));
      return { open: op };
    };
  }
  function keepArgs(a, ctx) { return ctx.args; }
  function orderView(ctx) {
    var op = ctx.d.open;
    if (!op) return { open: null, tab: 'overview' };
    return { tab: op.tab, open: EW.util.merge(op, {
      unread: op.n ? 0 : ctx.shell.messages, door: op.kind === 'trading-off' ? 'trading' : ctx.shell.backup.done === false ? 'backup' : (K.doorOf(op.gate) || '')
    }) };
  }
  var REREAD = ['order.keys-off', 'order.not-synced', 'order.unknown', 'order.stale', 'order.tab-record-fail'];

  SIM.screen('order', {
    area: 'orders',
    layout: 'page',
    tab: 'orders',
    back: 'orders',
    page: 'orders',
    base: { open: null },
    view: orderView,
    states: {
      'order.await-confirm': { data: mk('await-confirm') },
      'order.loading': { auto: { step: 'refresh', after: 900 } },
      'order.pay': { data: mk('pay') },
      'order.pay-part': { data: mk('pay-part') },
      'order.pay-locked': { data: mk('pay-locked'), vault: function () {
          var door = K.doorLeft(K.argDoor());
          return door === 'backup' ? { backup: { at: null, name: null } } : (door === 'save' ? { backup: { stale: true, why: 'order', ordersNow: 1 } } : {});
        }, shell: function () { return K.doorLeft(K.argDoor()) === 'backup' ? { backup: { done: false } } : {}; } },
      'order.trading-off': { data: mk('trading-off') },
      'order.short-deposit': { data: mk('short-deposit') },
      'order.short-old': { data: mk('short-old') },
      'order.wait-open': { data: mk('wait-open') },
      'order.lapsed-open': { data: mk('lapsed-open') },
      'order.revoked-open': { data: mk('revoked-open') },
      'order.stage-off': { data: mk('stage-off') },
      'order.ended': { data: mk('ended') },
      'order.budget-fail': { data: mk('budget-fail') },
      'order.await-accept': { data: mk('await-accept') },
      'order.await-redraw': { data: mk('await-redraw') },
      'order.await-delivery': { data: mk('await-delivery') },
      'order.confirm-handed': { data: mk('confirm-handed') },
      'order.confirm-passed': { data: mk('confirm-passed') },
      'order.disputed': { data: mk('disputed') },
      'order.judge-overdue': { data: mk('judge-overdue') },
      'order.delivery-overdue': { data: mk('delivery-overdue') },
      'order.accept-overdue': { data: mk('accept-overdue') },
      'order.completed': { data: mk('completed') },
      'order.ruled': { data: mk('ruled') },
      'order.settled': { data: mk('settled') },
      'order.refunded': { data: mk('refunded') },
      'order.lapsed': { data: mk('lapsed') },
      'order.expired': { data: mk('expired') },
      'order.cancelled': { data: mk('cancelled') },
      'order.not-synced': { data: mk('not-synced'), shell: { sync: { state: 'failed' } } },
      'order.unknown': { data: mk('unknown') },
      'order.stale': { data: mk('await-confirm', { stale: true }), shell: { sync: { state: 'failed' } } },
      'order.read-only': { data: mk('await-confirm', { readOnly: true }) },
      'order.agent': { data: mk('await-confirm', { agent: true }) },
      'order.offer': { data: mk('await-confirm', { offer: true }) },
      'order.past': { data: mk('await-confirm', { past: true }) },
      'order.keys-off': { data: mk('await-confirm'), shell: { sync: { state: 'failed' } } },
      'order.said': { data: mk('await-confirm', { said: true }) },
      'order.tab-delivery-none': { as: 'order.await-delivery', data: mk('await-delivery', { tab: 'delivery' }) },
      'order.tab-delivery-done': { as: 'order.await-confirm', data: mk('await-confirm', { tab: 'delivery' }) },
      'order.tab-dispute-none': { as: 'order.await-confirm', data: mk('await-confirm', { tab: 'dispute' }) },
      'order.tab-dispute': { as: 'order.disputed', data: mk('disputed', { tab: 'dispute' }) },
      'order.tab-record': { as: 'order.await-confirm', data: mk('await-confirm', { tab: 'record' }) },
      'order.tab-record-none': { as: 'order.await-accept', data: mk('await-accept', { tab: 'record', record: 'none' }) },
      'order.tab-record-fail': { as: 'order.await-confirm', data: mk('await-confirm', { tab: 'record', record: 'fail' }) },
      'order.tab-fee': { as: 'order.await-confirm', data: mk('await-confirm', { tab: 'fee' }) },
      'order.tab-fee-closed': { as: 'order.completed', data: mk('completed', { tab: 'fee' }) }
    },
    defaults: {
      scene: {
        signed: 'order.pay', paid: 'order.wait-open', opened: 'order.await-delivery', confirm: 'order.await-confirm',
        disputed: 'order.disputed', ruled: 'order.ruled', closed: 'order.completed'
      }
    },
    steps: {
      'bo-history': { to: 'order-history.loading', args: keepArgs },
      'case-judge': { to: 'order-judge.loading', args: keepArgs },
      'case-docs': { to: 'order-docs.loading', args: keepArgs },
      'lapse-open': { to: 'order-lapse', args: keepArgs },
      'bo-open-case': { to: 'fee-gate', args: keepArgs },
      'bo-open': { at: 'order.pay-locked', to: function (args, ctx) { return K.doorOf(ctx.d.open.gate) === 'receipt' ? 'receipt-hand' : 'order-save'; } },

      'web-receipt-fetch': {
        at: 'order.read-only', wait: 1400, to: 'order.await-confirm', args: keepArgs, replace: true,
        toast: function (ctx) { return { tone: 'ok', head: t('OrdersReceiptIn', ctx.d.open.head.number) }; }
      },
      'refresh': [
        { at: 'order.loading', to: 'order', args: keepArgs, replace: true },
        { at: 'order.budget-fail', via: 'order.loading', wait: 1200, chain: true, to: 'order.pay', args: keepArgs, replace: true },
        { at: REREAD, via: 'order.loading', wait: 1200, chain: true, to: 'order.await-confirm', args: keepArgs, replace: true }
      ]
    }
  });

  SIM.screen('order-no', {
    area: 'orders',
    layout: 'sheet',
    over: 'order',
    back: 'order',
    page: 'orders',
    view: orderView,
    states: {
      'order-no.ready': {},
      'order-no.no-explorer': { data: { open: { basics: { explorer: null } } } }
    }
  });
  function failBox(head, headPhone) {
    return { head: head, headPhone: headPhone || null, next: t('SyncTryLater'), raw: 'E_READ_FAILED\n' + RAW, rawTitle: t('U3RawError') };
  }
  function setTab(page, a) {
    if (page.open && page.open.inner && a.tab !== undefined) page.open.inner.tab = Number(a.tab) || 0;
  }
  function days(n) { return t('WOrdSpanDays', n); }
  function hours(n) { return t('WOrdSpanHours', n); }
  function judgeInner(n) {
    var o = fake.order(n);
    var fee = fake.money(num(o.amount) * 0.01).shown;
    return {
      kind: 'judge', tab: 0, title: o.judgeLabel, sub: fake.short(o.judge), pill: t('OrdersJudgeAccepted'), shade: 'ok',
      tabs: [t('CandsTabOverview'), t('CandsLaw'), t('CandsTabQuotes')],
      overview: {
        rows: [
          { k: t('OrdersKvJudgeAddr'), v: o.judge, kind: 'copy' },
          { k: t('CandsHome'), v: 'https://judge.example/lin', kind: 'link' },
          { k: t('JudgeRecipient'), v: fake.short(fake.addr.judge), kind: 'text' }
        ],
        noteHead: t('JudgeNote'),
        note: EW.L({ zh: '样例自述:受理实物与数字商品的交付争议,七天内裁决。', en: 'Sample self-description: handles delivery disputes over physical and digital goods; rules within seven days.' })
      },
      law: {
        head: t('WOrdDot', t('CaseJudgeCovenant'), t('CaseBound')),
        details: [[t('CaseCovenantWord'), fake.hash.doc], [t('Version'), '3'], [t('CasePublisher'), o.judge]],
        text: EW.L({ zh: '样例约法:一、判官只依双方提交的证据裁决。二、逾期不裁,按约定比例结清。三、判官费由卖家支付。', en: 'Sample covenant: 1. The judge rules only on the evidence both sides submit. 2. If no ruling is made in time, the order closes out at the agreed share. 3. The judge fee is paid by the seller.' })
      },
      quotes: {
        head: t('WOrdDot', t('CandsTabQuotes'), t('CasePricedAtOpen')),
        details: [[t('CaseQuoteHash'), fake.hash.terms]],
        rows: [[t('CandsQPremium'), fee], [t('OrdersKvLf'), fake.money(2).shown], [t('PlSellerDeposit'), fake.money(4).shown], [t('LapseOfferWindowName'), hours(24)], [t('CandsQRuling'), days(7)]],
        lapse: { k: t('CandsQLapse'), v: t('WOrdLabelN', t('PlToBuyer'), '50%') }
      }
    };
  }

  SIM.screen('order-judge', {
    area: 'orders',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    page: 'orders',
    base: function () { return { open: { inner: judgeInner(K.argN()) } }; },
    states: {
      'order-judge.ready': {},
      'order-judge.law': { as: 'order-judge.ready', data: { open: { inner: { tab: 1 } } } },
      'order-judge.quotes': { as: 'order-judge.ready', data: { open: { inner: { tab: 2 } } } },
      'order-judge.loading': { data: { open: { inner: { loading: true } } }, auto: { step: 'case-judge', after: 800 } },
      'order-judge.fail': { data: function () { return { open: { inner: { box: failBox(t('CaseJudgeCardUnread'), t('PhoneCaseJudgeCardUnread')) } } }; } }
    },
    steps: {
      'case-judge': [
        { at: 'order-judge.loading', to: 'order-judge.ready', args: keepArgs, replace: true },
        { at: 'order-judge.fail', via: 'order-judge.loading', wait: 1100, chain: true, to: 'order-judge.ready', args: keepArgs, replace: true },
        { at: ['order-judge.ready', 'order-judge.law', 'order-judge.quotes'], set: setTab }
      ],
      'lapse-open': { to: 'order-lapse', args: keepArgs }
    }
  });
  function rung(i, share) { return [t('PlRungN', i), t('WOrdLabelN', t('PlToBuyer'), share)]; }
  function docsInner(n) {
    var o = fake.order(n);
    return {
      kind: 'docs', tab: 0, title: o.name, sub: o.number,
      tabs: [t('PlStepTerms'), t('PlSegGoods'), t('GoodsDeliveryNote'), t('CaseDigests')],
      terms: {
        head: t('CaseKeyTerms'),
        rows: [
          [t('OrdersAmount'), o.amount.shown], [t('GoodsT1'), days(7)], [t('GoodsT2'), days(3)], [t('SetOpenWindow'), days(3)],
          [t('CaseBuyerMayOpen'), t('Yes')],
          [t('CandsJudges'), o.judgeLabel], [t('IdSeatAuthor'), o.seller], [t('SetPayout'), fake.addr.other]
        ],
        ladder: [rung(1, '100%'), rung(2, '50%'), rung(3, '0%')],
        textHead: t('PlTerms'),
        text: EW.L({ zh: '样例条款:卖家在交付期限内发货并提交交付;买家在确认期限内确认收货或申请退款;争议由约定的判官裁决。', en: 'Sample terms: the seller ships and claims delivery within the delivery window; the buyer confirms receipt or requests a refund within the confirmation window; disputes are ruled by the agreed judge.' })
      },
      goods: {
        head: t('PlSegGoods'), details: [[t('CaseGoodsDigest'), fake.hash.doc]],
        body: EW.L({ zh: '样例商品说明:产地与批次见包装;未开封可退。', en: 'Sample goods description: origin and batch are on the package; unopened items can be returned.' })
      },
      delivery: { head: t('GoodsDeliveryNote'), details: [[t('CaseDeliveryDigest'), fake.hash.terms]], missing: t('WOrdTextNotHeld') },
      digests: [[t('OrdersTerms'), fake.hash.terms], [t('CaseGoodsDigest'), fake.hash.doc], [t('CaseDeliveryDigest'), fake.hash.terms]]
    };
  }

  SIM.screen('order-docs', {
    area: 'orders',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    page: 'orders',
    base: function () { return { open: { inner: docsInner(K.argN()) } }; },
    states: {
      'order-docs.ready': {},
      'order-docs.goods': { as: 'order-docs.ready', data: { open: { inner: { tab: 1 } } } },
      'order-docs.delivery': { as: 'order-docs.ready', data: { open: { inner: { tab: 2 } } } },
      'order-docs.digests': { as: 'order-docs.ready', data: { open: { inner: { tab: 3 } } } },
      'order-docs.loading': { data: { open: { inner: { loading: true } } }, auto: { step: 'case-docs', after: 800 } },
      'order-docs.missing': { data: function () { return { open: { inner: { missing: t('BoTermsMissing') } } }; } },
      'order-docs.fail': { data: function () { return { open: { inner: { box: failBox(t('WOrdTermsUnread')) } } }; } }
    },
    steps: {
      'case-docs': [
        { at: 'order-docs.loading', to: 'order-docs.ready', args: keepArgs, replace: true },
        { at: 'order-docs.fail', via: 'order-docs.loading', wait: 1100, to: 'order-docs.ready', args: keepArgs, replace: true },
        { at: ['order-docs.ready', 'order-docs.goods', 'order-docs.delivery', 'order-docs.digests'], set: setTab }
      ]
    }
  });

  SIM.screen('order-history', {
    area: 'orders',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    page: 'orders',
    base: function () {
      var o = fake.order(K.argN());
      return {
        open: {
          inner: {
            kind: 'history',
            history: {
              title: t('PlHistory'), full: o.seller, addr: fake.short(o.seller), note: t('PlHistoryParty'), who: o.sellerLabel,
              body: { state: 'ok', rows: [[t('PlHistoryKeys'), fake.short(o.seller)], [t('PlHistoryDocs'), '12'], [t('PlHistoryAttempts'), '0'], [t('PlHistoryCases'), '31']] }
            }
          }
        }
      };
    },
    states: {
      'order-history.ready': {},
      'order-history.loading': { data: { open: { inner: { history: { body: { state: 'loading' } } } } }, auto: { step: 'bo-history', after: 800 } },
      'order-history.fail': { data: function () { return { open: { inner: { history: { body: { state: 'error', box: failBox(t('SyncReadFail')) } } } } }; } }
    },
    steps: {
      'bo-history': [
        { at: 'order-history.loading', to: 'order-history.ready', args: keepArgs, replace: true },
        { at: 'order-history.fail', via: 'order-history.loading', wait: 1100, chain: true, to: 'order-history.ready', args: keepArgs, replace: true }
      ]
    }
  });

  SIM.screen('order-lapse', {
    area: 'orders',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    page: 'orders',
    base: function () {
      var o = fake.order(K.argN());
      var to = t('WOrdLabelN', t('PlToBuyer'), '50%');
      return {
        open: {
          inner: {
            kind: 'lapse',
            lapse: {
              title: o.judgeLabel,
              terms: [[t('LapseOfferWindowName'), hours(24)], [t('CandsQRuling'), days(7)]],
              rows: [
                { title: t('LapseNotTaken', hours(24)), sub: t('LapseNotTakenSub'), word: t('LapseFullRefund') },
                { title: t('LapseBeforeDelivery'), sub: t('LapseDepositBack'), word: t('LapseFullRefund') },
                { title: t('LapseAfterDelivery'), sub: t('LapseAfterDeliverySub', to), word: t('LapseGoesOn') },
                { title: t('LapseInDispute'), sub: t('LapseInDisputeSub'), word: to },
                { title: t('LapseNoRuling', days(7)), sub: t('LapseNoRulingSub'), word: to }
              ]
            }
          }
        }
      };
    },
    states: {
      'order-lapse.ready': {},
      'order-lapse.none': { data: { open: { inner: { lapse: null } } } }
    }
  });
})(window.EW, window.EW_SIM);
