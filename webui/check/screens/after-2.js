(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake;
  var A = SIM.after;
  var pair = A.pair;

  SIM.screen('refund', {
    area: 'after',
    layout: 'sheet',
    over: 'order.await-confirm',
    back: 'order',
    base: function () {
      var s = A.sample(), o = s.o, zero = fake.money(0);
      return {
        order: o,
        refund: {
          rows: [
            [t('PlCands'), o.judgeLabel],
            [t('BoRulingRange'), pair(t('PlToBuyer'), '0% · 50% · 100%')],
            [t('BoLapse'), t('BoLapseSay', pair(t('PlToBuyer'), '50%'))]
          ],
          raw: [[t('BoLf'), A.join(s.lf.shown, s.lf.whole)], [t('BoStray'), A.join(zero.shown, '0')], [t('BoNeed'), A.join(s.lf.shown, s.lf.whole)]],
          send: t('BoActDispute'),
          lf: {
            need: s.lf, stray: zero, lf: s.lf, contract: o.instance, state: 'pay',
            uri: 'ethereum:' + fake.addr.token + '@' + o.chainId + '/transfer?address=' + o.instance + '&uint256=' + s.lf.whole, code: fake.code('sample ' + o.instance)
          }
        },
        deadline: fake.due(51),
        feeGate: A.fee('enough', { act: 'dispute' }),
        raw: s.raw
      };
    },
    states: {
      'refund.review': {},
      'refund.loading': { data: { refund: null }, auto: { step: 'bo-refund-open', after: 1100 } },
      'refund.read-fail': { data: function () { return { refund: { said: { bad: true, head: t('SyncReadFail'), next: t('SyncTryLater'), detail: A.sample().raw } } }; } },
      'refund.lf-pay': { data: { refund: { lf: { state: 'pay', open: true } } } },
      'refund.lf-waiting': { auto: { step: 'lf-read', after: 2200 }, data: function () { return { refund: { lf: { state: 'waiting', open: true, stray: fake.money(1), need: fake.money(1) } } }; } },
      'refund.lf-arrived': { data: function () { var s = A.sample(), zero = fake.money(0); return { refund: { lf: { state: 'arrived', stray: s.lf, need: zero } } }; } },
      'refund.lf-from-key': { data: function () { return { refund: { send: t('BoPrepayApply'), lf: { state: 'from-key' } }, feeGate: { txs: 2 } }; } },
      'refund.lf-short': { data: { refund: { lf: { state: 'short' } } } },
      'refund.sending-fee': { flying: ['bo-dispute'] },
      'refund.sending-apply': { flying: ['bo-dispute'], auto: { step: 'bo-dispute', after: 1700 } },
      'refund.done': { over: 'order.disputed', moved: true },
      'refund.window-passed': { over: 'order.confirm-passed', data: function () { return { deadline: fake.due(-2) }; } },
      'refund.handed': { over: 'order.confirm-handed' },
      'refund.revert': { data: function () { var s = A.sample(), zero = fake.money(0); return { refund: { lf: { state: 'arrived', stray: s.lf, need: zero } } }; } }
    },
    defaults: { scene: { disputed: 'refund.done', closed: 'refund.window-passed', ruled: 'refund.window-passed' } },
    steps: A.gateSteps({
      'bo-refund-open': [
        { at: 'refund.loading', to: 'refund.review' },
        { at: 'refund.read-fail', via: 'refund.loading', wait: 1100, chain: true, to: 'refund.review' }
      ],

      'lf-read': [
        { at: ['refund.review', 'refund.lf-short'], wait: 600, chain: true, to: 'refund.lf-pay' },
        { at: 'refund.lf-pay', wait: 900, chain: true, to: 'refund.lf-waiting' },
        { at: 'refund.lf-waiting', to: 'refund.lf-arrived' }
      ],
      'bo-dispute': [
        { at: ['refund.lf-arrived', 'refund.revert'], via: 'refund.sending-apply', wait: 1700, chain: true, to: 'refund.done' },
        { at: 'refund.lf-from-key', via: 'refund.sending-fee', wait: 1500, chain: true, to: 'refund.sending-apply' },
        { at: 'refund.sending-apply', to: 'refund.done' }
      ],
      'refresh': { at: 'refund.window-passed', wait: 1000, chain: true, back: true }
    })
  });
  function offer(disputed, lapsed) {
    var after = [{ say: t('BoTakeFinal'), shade: 'grey' }];
    if (disputed) after.push({ say: t('BoTakeEnds'), shade: 'warn' });
    var rows = [[t('BoBuyerBps'), '60%']];
    if (disputed) rows.push([t('BoTakeFee'), fake.money(2).shown]);
    rows.push([t('BoExpiry'), fake.day(lapsed ? -24 : 72)], [t('BoOfferSeller'), t('BoOfferSellerSigned')]);
    return {
      after: lapsed ? [] : after, rows: rows, company: false,
      lapsed: lapsed ? A.join(t('ErrEP6SETTLEEXPIRED'), t('ErrEP6SETTLEEXPIREDNext')) : null
    };
  }
  A.ACTS.settle.head = function () {
    return {
      label: t('WAfterYouGet'), amount: fake.money(24), keeps: t('WAfterSellerKeeps', fake.money(16).shown),
      split: { a: { label: t('PlToBuyer'), value: '60%' }, b: { label: t('BoToSeller'), value: '40%' }, share: 60 }
    };
  };
  A.ACTS.settle.after = function () { return [[t('PlTitle'), fake.order(0).name]]; };
  function byScene(lite) { return offer(lite.scene.order === 'disputed', false); }
  function reviewOf(a, ctx) { return ctx.scene.order === 'disputed' ? 'settle.review-disputed' : 'settle.review'; }
  var SETTLE_READ = ['settle.read', 'settle.entry-offer', 'settle.scan-none', 'settle.link-bad', 'settle.unposted', 'settle.retired', 'settle.propose'];

  SIM.screen('settle', {
    area: 'after',
    layout: 'sheet',
    over: 'order.offer',
    back: 'order',
    base: function () {
      return { order: fake.order(0), settle: { said: null }, link: '', hand: null, copied: false, feeGate: A.fee('enough', { act: 'settle' }) };
    },
    states: {
      'settle.read': {},
      'settle.entry-offer': { auto: { step: 'bo-offers-scan', after: 900 } },
      'settle.scanning': {},
      'settle.scan-none': {},
      'settle.link-bad': { data: { link: 'https://shop.example/not-an-offer' } },
      'settle.unposted': { data: function () { return { link: 'eravon://open?e=' + fake.linkParam() }; } },
      'settle.retired': { data: function () { return { link: 'eravon://open?e=' + fake.linkParam() }; } },
      'settle.propose': {},
      'settle.review': { data: function () { return { settle: offer(false, false) }; } },
      'settle.review-disputed': { over: 'order.disputed', data: function () { return { settle: offer(true, false) }; } },
      'settle.lapsed': { data: function () { return { settle: offer(false, true) }; } },
      'settle.signing': { data: function (lite) { return { settle: byScene(lite) }; } },
      'settle.signed': { data: function (lite) { return { settle: byScene(lite), hand: { sig: fake.sig, how: t('WAfterSettleHandHow') } }; } },
      'settle.call': { data: function (lite) { return { settle: byScene(lite), call: true }; } },
      'settle.done': { over: 'order.settled', moved: true }
    },
    defaults: A.defaults({ 'order.offer': 'settle.entry-offer' }, { disputed: 'settle.entry-offer' }),
    steps: A.gateSteps({
      'bo-offer': {
        at: SETTLE_READ, wait: 900, chain: true,
        to: function (a, ctx) {
          return /^eravon:\/\/open\?e=[A-Za-z0-9_\-.%=]+$/.test(String(a.link || '').trim()) ? reviewOf(a, ctx) : 'settle.link-bad';
        }
      },
      'bo-offers-scan': [
        { at: 'settle.scanning', to: reviewOf },
        { at: SETTLE_READ, via: 'settle.scanning', wait: 1300, chain: true, to: reviewOf }
      ],

      'bo-settle-hand': { at: ['settle.review', 'settle.review-disputed'], via: 'settle.signing', wait: 1100, to: 'settle.signed' },

      'fee-read': { at: ['settle.review', 'settle.review-disputed'], wait: 700, chain: true, to: 'settle.call' },
      'bo-settle': A.send('settle.call', 'settle.done'),
      'msg-send': { at: 'settle.signed', wait: 900, toast: function () { return { tone: 'ok', head: t('BoInMessages') }; } }
    })
  });
  function ending(word, shade, pct, buyer, seller, judge, bond) {
    return function () {
      var m = function (n) { return fake.money(n).shown; };
      return {
        card: { say: t(word), shade: shade, done: true, share: pct },
        fee: { split: [[t('OrdersSplitBuyer'), m(buyer)], [t('OrdersSplitSeller'), m(seller)], [t('OrdersSplitJudge'), m(judge)], [t('OrdersSplitBond'), m(bond)]] }
      };
    };
  }

  SIM.screen('outcome', {
    area: 'after',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    base: function () {
      var o = fake.order(0);
      return {
        order: o,
        card: { say: t('Done'), shade: 'ok', done: true, share: '0%' },
        fee: { rows: [[t('ExPrice'), o.amount.shown], [t('CandsQPremium'), t('FeeBySeller', fake.money(0.4).shown)]], split: [] }
      };
    },
    states: {
      'outcome.completed': { data: ending('Done', 'ok', '0%', 0, 39.6, 0.4, 0) },
      'outcome.refunded': { data: ending('OrdersWordRefunded', 'grey', '100%', 40, 0, 0, 0) },
      'outcome.settled': { data: ending('OrdersWordSettled', 'ok', '60%', 24, 16, 0, 0) },
      'outcome.ruled': { data: ending('OrdersWordRuled', 'blue', '50%', 20, 19.6, 0.4, 2) },
      'outcome.lapsed': { data: ending('OrdersWordLapsed', 'grey', '50%', 20, 20, 0, 0) },
      'outcome.split-later': { data: function () {
          var later = t('OrdersSplitLater');
          return {
            card: { say: t('OrdersWordDisputed'), shade: 'warn', done: false },
            fee: { split: [[t('OrdersSplitBuyer'), later], [t('OrdersSplitSeller'), later], [t('OrdersSplitJudge'), later], [t('OrdersSplitBond'), later]] }
          };
        } }
    },
    defaults: { scene: { ruled: 'outcome.ruled', disputed: 'outcome.split-later', opened: 'outcome.split-later', confirm: 'outcome.split-later' } }
  });
  function overdue(word, head, buyer, seller, judge) {
    return function () {
      var o = fake.order(0), m = function (n) { return fake.money(n).shown; };
      return {
        head: head ? head() : null,
        timeout: { rows: [[t('PlTitle'), o.name], [t('SetZkState'), t(word)], [t('OrdersSplitBuyer'), m(buyer)], [t('OrdersSplitSeller'), m(seller)], [t('OrdersSplitJudge'), m(judge)]] }
      };
    };
  }
  A.ACTS.advance.head = function (from) {
    var st = SIM.screens.advance.states[from], p = (st && st.data ? st : SIM.screens.advance.states['advance.review']).data();
    var rows = p.timeout.rows, o = fake.order(0);
    var buyer = A.cell(rows, 'OrdersSplitBuyer'), seller = A.cell(rows, 'OrdersSplitSeller'), b = A.num(buyer), s = A.num(seller);
    return {
      label: t(b ? 'WAfterToYou' : 'BoToSeller'), amount: b ? buyer : seller,
      lines: p.head ? [o.name, p.head] : [A.join(o.name, A.cell(rows, 'SetZkState'))],
      split: b && s ? { a: { label: t('OrdersSplitBuyer'), value: buyer }, b: { label: t('OrdersSplitSeller'), value: seller }, share: b / (b + s) * 100 } : null
    };
  };
  A.ACTS.advance.after = function () { return []; };

  SIM.screen('advance', {
    area: 'after',
    layout: 'sheet',
    over: 'order.await-redraw',
    back: 'order',
    base: function () {
      return {
        order: fake.order(0), head: null,
        timeout: { act: 'advance', title: t('BoActAdvance'), send: t('BoActAdvance'), tag: 'advanceSend', short: false, line: null, rows: [] },
        feeGate: A.fee('enough', { act: 'advance' })
      };
    },
    states: {
      'advance.review': { data: overdue('OrdersWordAwaitAccept', null, 40, 0, 0) },
      'advance.delivery-overdue': { over: 'order.delivery-overdue', data: overdue('OrdersWordDeliveryOverdue', function () { return t('BoHeadDeliveryOverdue', fake.at(-6)); }, 40, 0, 0) },
      'advance.accept-overdue': { over: 'order.accept-overdue', data: overdue('OrdersWordAcceptOverdue', function () { return t('BoHeadAcceptOverdue'); }, 40, 0, 0) },
      'advance.confirm-passed': { over: 'order.confirm-passed', data: overdue('OrdersWordConfirmPassed', function () { return t('BoHeadConfirmPassed', fake.at(-5)); }, 0, 39.6, 0.4) },
      'advance.judge-overdue': { over: 'order.judge-overdue', data: overdue('OrdersWordJudgeOverdue', function () { return t('PhoneNoteJudgeOverdue'); }, 20, 20, 0) },
      'advance.done': { over: 'order.lapsed', moved: true }
    },
    defaults: A.defaults({
      'order.await-redraw': 'advance.review', 'order.delivery-overdue': 'advance.delivery-overdue', 'order.accept-overdue': 'advance.accept-overdue',
      'order.confirm-passed': 'advance.confirm-passed', 'order.judge-overdue': 'advance.judge-overdue'
    }, { confirm: 'advance.confirm-passed', disputed: 'advance.judge-overdue' }),
    steps: A.gateSteps({
      'bo-advance': A.send(['advance.review', 'advance.delivery-overdue', 'advance.accept-overdue', 'advance.confirm-passed', 'advance.judge-overdue'], 'advance.done')
    })
  });

  SIM.screen('sweep', {
    area: 'after',
    layout: 'sheet',
    over: 'order.completed',
    back: 'order',
    base: function () {
      return {
        order: fake.order(0),
        sweep: { reading: '', rows: [{ amount: fake.money(1.25).shown, token: 'USDC' }], nothing: null, unread: null, rereads: false, reread: t('LeftRefresh'), said: null },
        feeGate: A.fee('enough', { act: 'sweep' })
      };
    },
    states: {
      'sweep.rows': {},
      'sweep.reading': { data: function () { return { sweep: { reading: t('BoSweepReading'), rows: [] } }; }, auto: { step: 'bo-owed', after: 1200 } },
      'sweep.nothing': { data: function () { return { sweep: { rows: [], nothing: A.join(t('ErrEP6NOTHING'), t('ErrEP6NOTHINGNext')) } }; } },
      'sweep.unread-some': { data: function () { return { sweep: { unread: pair(t('WlUnread'), 'DAI'), rereads: true } }; } },
      'sweep.read-fail': { data: function () { return { sweep: { rows: [], said: { bad: true, head: t('SyncReadFail'), next: t('SyncTryLater'), detail: A.sample().raw } } }; } },
      'sweep.done': {}
    },
    steps: A.gateSteps({
      'bo-owed': [
        { at: 'sweep.reading', to: 'sweep.rows' },
        { at: ['sweep.unread-some', 'sweep.read-fail'], via: 'sweep.reading', wait: 1200, chain: true, to: 'sweep.rows' }
      ],
      'bo-sweep': A.send(['sweep.rows', 'sweep.unread-some'], 'sweep.done')
    })
  });
})(window.EW, window.EW_SIM);
