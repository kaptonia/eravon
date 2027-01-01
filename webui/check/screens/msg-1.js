(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake, L = EW.L, merge = EW.util.merge;
  var FILE_MAX = 16777216;
  var TEXT_MAX = 4096;
  var carry = {};
  var seenNav = -1;
  function kept() {
    var r = SIM.router;
    if (r.cur && r.cur.by === 'direct' && r.navCount !== seenNav) carry = {};
    seenNav = r.navCount;
    return carry;
  }
  function which() {
    var c = SIM.router.cur, k = kept(), n = c && c.def.key === 'chat' && c.args ? c.args.n : undefined;
    if (n !== undefined) k.n = Number(n) || 0;
    return k.n || 0;
  }
  function lone() { return SIM.router.stack.length < 2; }
  function seatWord(seat) { return t(seat === 'buyer' ? 'IdSeatGrantee' : (seat === 'seller' ? 'IdSeatAuthor' : 'PlCands')); }
  function people() {
    var o = fake.order(which()), k = kept().labels || {};
    function lab(seat, own) { return k[seat] !== undefined ? k[seat] : own; }
    return {
      buyer: { seat: 'buyer', me: true, address: fake.addr.buyer, label: '' },
      seller: { seat: 'seller', me: false, address: o.seller, label: lab('seller', o.sellerLabel) },
      judge: { seat: 'judge', me: false, address: o.judge, label: lab('judge', o.judgeLabel) }
    };
  }
  function member(p, lines, state) {
    return { seat: p.seat, me: !!p.me, address: p.address, label: p.label, inBook: !!p.label, state: state || 'ok', lines: lines };
  }
  function deliverySaid(state, why, seat) {
    var role = seatWord(seat);
    function failed(cause, settings) { return { words: t('MsgFailed', cause), hard: true, resend: true, settings: settings }; }
    if (state === 'none') return { words: t('WMsgSeatThen', role, t('MsgDNoneResend')), hard: false, resend: true, settings: false };
    if (state === 'off' || state === 'closed') return { words: t('WMsgSeatThen', role, t('MsgStateClosed')), hard: false, resend: false, settings: false };
    if (state !== 'failed') return null;
    if (why === 'filesDown') return failed(t('ErrEMSGFILESDOWN'), true);
    if (why === 'filesMedia') return failed(t('ErrEMSGFILESMEDIA'), true);
    if (why === 'filesRefused') return failed(t('MsgDFilesRefused'), true);
    if (why === 'relayRefused') return failed(t('MsgDRelayRefused', role), false);
    return failed(t('MsgDRelay', role), false);
  }
  function rcpt(p, state, why, line) {
    var said = deliverySaid(state, why, p.seat);
    return { address: p.address, label: p.label, seat: p.seat, state: state, why: why || '', line: line || 'all',
      resend: !!(said && said.resend), said: said ? said.words : '', hard: !!(said && said.hard), settings: !!(said && said.settings) };
  }
  function delivery(seller, judge, why) {
    var p = people(), w = Array.isArray(why) ? why : [why, why];
    var to = [];
    if (seller) to.push(rcpt(p.seller, seller, w[0]));
    if (judge) to.push(rcpt(p.judge, judge, w[1]));
    return { sending: to.some(function (x) { return x.state === 'sending'; }), to: to };
  }
  function msg(id, hours, seat, kind, more) {
    var p = people()[seat];
    return merge({ seq: id, id: 'm' + id, at: fake.secs(hours), unread: false, line: 'all', kind: kind, text: '',
      from: { address: p.address, label: p.label, me: !!p.me, seat: seat, former: false } }, more || {});
  }
  function theirs(id, hours, seat, text, more) { return msg(id, hours, seat, 'text', merge({ text: text }, more || {})); }
  function mine(id, hours, text, seller, judge, more) {
    return msg(id, hours, 'buyer', 'text', merge({ text: text, delivery: delivery(seller || 'received', judge || 'received') }, more || {}));
  }
  function sys(id, hours, event, more) { return msg(id, hours, 'buyer', 'system', { system: merge({ event: event }, more || {}) }); }
  function thread() {
    return [
      theirs(1, -19.3, 'seller', L({ zh: '您好,订单已收到,今天下午发货。', en: 'Hello, we have your order and will ship it this afternoon.' })),
      mine(2, -19.2, L({ zh: '好的,谢谢。请用纸箱包装。', en: 'Thanks. Please pack it in a box.' })),
      theirs(3, -0.7, 'seller', L({ zh: '已经寄出,请留意查收。', en: 'Shipped. Please look out for it.' }))
    ];
  }
  function swapped() {
    return [theirs(4, -0.5, 'judge', L({ zh: '此前的往来我都看过了。', en: 'I have read the earlier exchange.' }), { from: { former: true } }), sys(5, -0.4, 'judgeSwap')];
  }
  function sentBack(a, why, hidden) {
    kept().unsent = { text: a.text, why: why, hidden: !!hidden };
    return 'chat.msg-unsent';
  }
  function own() { return kept().text || L({ zh: '收到后我会尽快确认。', en: 'I will confirm as soon as it arrives.' }); }
  function fileNow() { return kept().file || { name: 'sample-photo.jpg', bytes: 2516582 }; }
  function fileMsg(id, hours, seat, state, more) {
    var f = seat === 'buyer' ? fileNow() : { name: 'sample-parcel.jpg', bytes: 1887437 };
    return msg(id, hours, seat, 'file', merge({ file: { name: f.name, bytes: f.bytes, sha256: fake.hash.doc, state: state, kept: state === 'fetched' } }, more || {}));
  }
  function shipMsg(id, hours, current, seller) {
    var rows = [
      { field: 'name', label: t('ShipFieldName'), value: L({ zh: '样例收货人', en: 'Sample Recipient' }) },
      { field: 'phone', label: t('ShipFieldPhone'), value: '+86 138 0000 0000' },
      { field: 'country', label: t('ShipFieldCountry'), value: L({ zh: '中国', en: 'China' }) },
      { field: 'region', label: t('ShipRegionProvince'), value: L({ zh: '广东省', en: 'Guangdong' }) },
      { field: 'city', label: t('ShipCity'), value: L({ zh: '深圳市', en: 'Shenzhen' }) },
      { field: 'line1', label: t('ShipFieldLine1'), value: current ? L({ zh: '样例路 1 号 101 室', en: 'Room 101, 1 Sample Road' }) : L({ zh: '样例路 9 号', en: '9 Sample Road' }) },
      { field: 'postcode', label: t('ShipZip'), value: '518057' }
    ];
    return msg(id, hours, 'buyer', 'text', {
      hidden: { content: true, fingerprint: fake.hash.doc, of: 'address' },
      shipTo: { country: 'CN', current: current, formatted: rows.map(function (r) { return r.value; }).join('\n'), rows: rows },
      delivery: delivery(seller || 'received', 'received')
    });
  }
  function evMsg(id, hours, chained) {
    return msg(id, hours, 'buyer', 'evidence', { evidence: { files: 1, messages: 3, state: chained ? 'delivered' : 'held', why: '', from: 'buyer', chained: chained } });
  }
  function S(shown, local) { return local ? { shown: shown, local: local } : { shown: shown }; }
  function withMsgs(extra, shown, local) {
    return S(merge({ list: { messages: thread().concat(extra || []) } }, shown || {}), local);
  }
  function convs(kind) {
    var os = fake.orders(), p = people();
    function who(x) { return { seat: x.seat, me: !!x.me, label: x.label }; }
    var a = { instance: os[0].instance, title: os[0].name, face: os[0].sellerLabel, seat: 'buyer', line: 'all', unread: 0, muted: false, active: true,
      last: { seq: 3, from: who(p.seller), kind: 'text', text: '', name: '', say: L({ zh: '已经寄出,请留意查收。', en: 'Shipped. Please look out for it.' }), at: fake.secs(-0.7) } };
    var b = { instance: os[0].instance, title: os[0].name, face: os[0].sellerLabel, seat: 'buyer', line: 'judge', unread: 0, muted: false, active: true,
      last: { seq: 2, from: who(p.judge), kind: 'text', text: '', name: '', say: L({ zh: '有争议时把凭据发到这条线上。', en: 'If there is a dispute, send your evidence on this line.' }), at: fake.secs(-22) } };
    var c = { instance: os[1].instance, title: os[1].name, face: os[1].sellerLabel, seat: 'buyer', line: 'all', unread: 0, muted: false, active: true,
      last: { seq: 7, from: who(p.buyer), kind: 'file', text: '', name: 'sample-receipt.pdf', say: 'sample-receipt.pdf', at: fake.secs(-30) } };

    var e = { instance: os[2].instance, title: os[2].name, face: os[2].sellerLabel, seat: 'buyer', line: 'all', unread: 1, muted: false, active: false,
      last: { seq: 5, from: { seat: 'seller', me: false, label: os[2].sellerLabel }, kind: 'file', text: '', name: '', hidden: { content: false, of: 'file' },
        say: t('WMsgDot', t('HideSentFile'), t('HideNotCome')), at: fake.secs(-3) } };
    if (kind === 'unread') { a.unread = 2; return [a, e, b, c]; }
    if (kind === 'muted') { a.unread = 2; a.muted = true; return [a, b, c]; }
    if (kind === 'none') return [];
    return [a, b, c];
  }
  function inboxOf(kind) {
    var list = convs(kind);
    return { ok: true, count: list.filter(function (c) { return c.unread && !c.muted; }).length, setUp: true, live: true, pulledAt: fake.clock(0), conversations: list };
  }
  function stations(live) {
    return {
      inbox: EW.site.own.relays.map(function (u) { return { url: u, state: live === 'unreachable' ? 'unreachable' : 'ok', checkedAt: fake.clock(-0.1), live: live || 'ok' }; }),
      files: EW.site.own.fileHosts.map(function (u) { return { url: u, state: 'ok', checkedAt: fake.clock(-0.1), live: null }; })
    };
  }
  function post() {
    var o = fake.order(which()), p = people(), k = kept(), st = stations();
    return {
      shown: {
        instance: o.instance, title: o.name, line: 'all', below: 0, setUpSaid: '',
        lines: { ok: true, instance: o.instance, live: true, pulledAt: fake.clock(0), setUp: true, on: true, company: false, judgeAccepted: true, awaitsDelivery: false,
          receiving: true, muted: !!k.muted, unread: 0,
          lines: [{ line: 'all', unread: 0, readThrough: 3 }, { line: 'judge', unread: 0, readThrough: 2 }],
          members: [member(p.buyer, ['all', 'judge']), member(p.seller, ['all']), member(p.judge, ['all', 'judge'])] },
        list: { ok: true, instance: o.instance, line: 'all', live: true, pulledAt: fake.clock(0), cursor: 0, more: false, messages: thread() },
        inbox: inboxOf(),
        status: { address: fake.addr.buyer, currentKey: true, key: fake.addr.buyer, live: true, on: true, setUp: true, setUpAt: -26, pulledAt: fake.clock(0), inbox: st.inbox, files: st.files },
        shipSheet: null,
        noShip: false, ended: false, busy: false, settingUp: false, picking: false, picked: [], fileMax: FILE_MAX,
        unsent: k.words || '', unsentSaid: '', unsentHidden: false, fetching: null, moving: [], resending: null, quote: null, lock: null,
        pulling: false
      },

      words: '',
      local: { file: null, hide: false, hideAsked: false }
    };
  }

  SIM.screen('msg-inbox', {
    area: 'msg',
    layout: 'tab',
    tab: 'messages',
    page: 'post',
    base: post,
    states: {
      'msg-inbox.ok': { shell: { messages: 0 } },
      'msg-inbox.unread': { shell: { messages: 2 }, data: function () { return S({ inbox: inboxOf('unread') }); } },
      'msg-inbox.muted': { shell: { messages: 0 }, data: function () { return S({ inbox: inboxOf('muted') }); } },
      'msg-inbox.loading': { data: S({ inbox: null }), auto: { step: 'msg-inbox', after: 900 } },
      'msg-inbox.receiving': { data: S({ pulling: true }), auto: { step: 'msg-inbox', after: 1500 } },
      'msg-inbox.empty': { shell: { messages: 0 }, data: function () { return S({ inbox: inboxOf('none') }); } },
      'msg-inbox.fail': { data: function () { return S({ inbox: { ok: false, refused: 'E_MSG_STORE', said: t('WMsgStoreUnread') } }); } },
      'msg-inbox.not-set-up': { data: function () { return S({ inbox: { setUp: false }, status: { setUp: false }, lines: { setUp: false } }); } },
      'msg-inbox.master-off': { data: S({ status: { on: false }, lines: { on: false } }) },
      'msg-inbox.relay-down': { data: function () { return S({ status: { live: false, inbox: stations('unreachable').inbox } }); } }
    },
    defaults: { scene: { first: 'msg-inbox.empty', ready: 'msg-inbox.empty', signed: 'msg-inbox.empty', paid: 'msg-inbox.empty', opened: 'msg-inbox.unread', disputed: 'msg-inbox.unread' } },
    steps: {
      'msg-inbox': [
        { at: 'msg-inbox.loading', to: 'msg-inbox.ok' },
        { at: 'msg-inbox.receiving', to: 'msg-inbox.unread' },
        { at: 'msg-inbox.fail', via: 'msg-inbox.loading', wait: 900, to: 'msg-inbox.ok' }
      ],

      'msg-status': { at: 'msg-inbox.relay-down', via: 'msg-inbox.receiving', wait: 1300, to: 'msg-inbox.ok' },

      'set-messages': { at: 'msg-inbox.not-set-up', wait: 1400, to: 'msg-inbox.ok' },

      'home-order': {
        to: function (a, ctx) {
          var c = ctx.d.shown.inbox.conversations.filter(function (x) { return x.instance === a.instance && x.line === a.line; })[0];
          return a.line === 'judge' ? 'chat.judge' : (c && c.unread ? 'chat.new-line' : 'chat.all');
        },
        args: function (a) { return { n: Math.max(0, fake.orders().map(function (o) { return o.instance; }).indexOf(a.instance)) }; }
      }
    }
  });
  var MSG_FILE = 'Eravon case message attachment (preview sample)';

  SIM.screen('chat', {
    area: 'msg',
    layout: 'page',
    tab: 'messages',
    back: 'msg-inbox',
    page: 'post',
    base: post,
    states: {
      'chat.all': {},
      'chat.judge': { data: function () {
        var p = people();
        return S({ line: 'judge', list: { line: 'judge', messages: [
          theirs(1, -22, 'judge', L({ zh: '有争议时把凭据发到这条线上。', en: 'If there is a dispute, send your evidence on this line.' }), { line: 'judge' }),
          msg(2, -21.9, 'buyer', 'text', { line: 'judge', text: L({ zh: '明白,谢谢。', en: 'Understood, thank you.' }), delivery: { sending: false, to: [rcpt(p.judge, 'received', '', 'judge')] } })
        ] } });
      } },
      'chat.loading': { data: S({ lines: null, list: null }), auto: { step: 'msg-list', after: 900 } },
      'chat.receiving': { data: S({ pulling: true }), auto: { step: 'msg-list', after: 1500 } },
      'chat.fail-no-case': { data: function () { return S({ lines: { ok: false, refused: 'E_MSG_NO_CASE', said: t('ErrEMSGNOCASE'), next: t('ErrEMSGNOCASENext') } }); } },
      'chat.fail-chain-unread': { data: function () { return S({ lines: { ok: false, refused: 'E_MSG_CHAIN_UNREAD', said: t('ErrEMSGCHAINUNREAD'), next: t('ErrEMSGCHAINUNREADNext') } }); } },
      'chat.fail-not-member': { data: function () { return S({ lines: { ok: false, refused: 'E_MSG_NOT_MEMBER', said: t('ErrEMSGNOTMEMBER'), next: t('WMsgNotMemberNext') } }); } },
      'chat.not-set-up': { data: S({ lines: { setUp: false }, status: { setUp: false } }) },
      'chat.setting-up': { data: S({ lines: { setUp: false }, status: { setUp: false }, settingUp: true }) },
      'chat.set-up-fail': { data: function () { return S({ lines: { setUp: false }, status: { setUp: false }, setUpSaid: t('ErrEMSGRELAYDOWN') }); } },
      'chat.master-off': { data: S({ lines: { on: false }, status: { on: false } }) },
      'chat.members': { data: function () {
        var p = people();
        return S({ lines: { members: [member(p.buyer, ['all', 'judge']), member(p.seller, ['all'], 'none'), member(p.judge, ['all', 'judge'], 'closed')] } });
      } },
      'chat.empty': { data: S({ list: { messages: [] } }) },
      'chat.list-fail': { data: function () { return S({ list: { ok: false, refused: 'E_MSG_STORE', said: t('WMsgStoreUnread'), messages: [] } }); } },
      'chat.new-line': { auto: { step: 'msg-read', after: 1400 }, data: function () {
        return withMsgs([
          theirs(4, -0.3, 'seller', L({ zh: '包裹照片发您了。', en: 'I have sent you a photo of the parcel.' }), { unread: true }),
          theirs(5, -0.2, 'seller', L({ zh: '预计后天送到。', en: 'It should arrive the day after tomorrow.' }), { unread: true })
        ], { lines: { unread: 2, lines: [{ line: 'all', unread: 2, readThrough: 3 }, { line: 'judge', unread: 0, readThrough: 2 }] } });
      } },
      'chat.below': { data: S({ lines: { unread: 2, lines: [{ line: 'all', unread: 2, readThrough: 3 }, { line: 'judge', unread: 0, readThrough: 2 }] }, below: 2 }) },
      'chat.msg-text': { data: function () {
        return withMsgs([theirs(4, -0.4, 'judge', L({ zh: '我已接单。', en: 'I have accepted this order.' })), mine(5, -0.2, own())]);
      } },
      'chat.msg-former-judge': { data: function () { return withMsgs(swapped()); } },
      'chat.msg-sending': { auto: { step: 'msg-list', after: 1100 }, data: function () { return withMsgs([mine(9, 0, own(), 'sending', 'sending', { fresh: true })]); } },
      'chat.msg-delivered': { auto: { step: 'msg-list', after: 1300 }, data: function () { return withMsgs([mine(9, 0, own(), 'delivered', 'delivered')]); } },
      'chat.msg-received': { data: function () { return withMsgs([mine(9, 0, own())]); } },
      'chat.msg-failed': { data: function () { return withMsgs([mine(9, -0.1, own(), 'failed', 'received')]); } },
      'chat.msg-peer-none': { data: function () { return withMsgs([mine(9, -0.1, own(), 'none', 'received')]); } },
      'chat.msg-peer-closed': { data: function () { return withMsgs([mine(9, -0.1, own(), 'received', 'closed')]); } },
      'chat.msg-unsent': { data: function () {
        var u = kept().unsent || { text: L({ zh: '请问什么时候能到?', en: 'When will it arrive?' }), why: 'ErrEMSGUNSENT' };
        var back = { unsent: u.text, unsentSaid: t(u.why), unsentHidden: !!u.hidden };

        if (u.hidden) return withMsgs(kept().judgeGone ? swapped() : [], merge(back, { lines: { judgeAccepted: false } }), { hide: true });
        return S(back);
      } },
      'chat.hide-on': { as: 'chat.all', data: function () { return kept().judgeGone ? withMsgs(swapped(), {}, { hide: true }) : S({}, { hide: true }); } },
      'chat.hide-wait': { as: 'chat.all', data: function () { return S({ lines: { judgeAccepted: false } }, { hideAsked: true }); } },
      'chat.ended': { data: function () {
        var p = people();
        return S({ ended: true, lines: { judgeAccepted: false, lines: [{ line: 'all', unread: 0, readThrough: 3 }], members: [member(p.buyer, ['all']), member(p.seller, ['all'])] } });
      } },
      'chat.msg-hidden': { data: function () {
        return withMsgs([mine(9, -0.1, own(), 'received', 'received', { hidden: { content: true, fingerprint: fake.hash.doc, of: 'message' } })]);
      } },
      'chat.msg-hidden-waiting': { auto: { step: 'msg-list', after: 1500 }, data: function () {
        return withMsgs([mine(9, 0, own(), 'delivered', 'waiting', { fresh: true, hidden: { content: true, fingerprint: fake.hash.doc, of: 'message' } })]);
      } },
      'chat.msg-alone': { data: function () {
        return withMsgs([
          theirs(4, -0.4, 'seller', '', { hidden: { content: false, fingerprint: fake.hash.doc, of: 'message' } }),
          theirs(5, -0.3, 'seller', '', { hidden: { content: false, fingerprint: fake.hash.doc, of: 'file' } })
        ]);
      } },
      'chat.file-picked': { as: 'chat.all', data: function () { return S({}, { file: fileNow() }); } },
      'chat.file-over': { as: 'chat.all', data: function () {
        var f = kept().file || { name: 'sample-video.mp4', bytes: 20971520 };
        return S({}, { file: { name: f.name, bytes: f.bytes, why: 'over' } });
      } },
      'chat.file-unreadable': { as: 'chat.all', data: S({}, { file: { name: 'sample-photo.jpg', bytes: 2516582, why: 'unreadable' } }) },
      'chat.file-uploading': { auto: { step: 'msg-list', after: 1600 }, data: function () {
        return withMsgs([fileMsg(9, 0, 'buyer', 'sent', { fresh: true, delivery: delivery('sending', 'sending') })], { moving: [{ id: 'm9', done: 1560281, total: fileNow().bytes, percent: 62 }] });
      } },
      'chat.file-sent': { data: function () { return withMsgs([fileMsg(9, 0, 'buyer', 'sent', { delivery: delivery('delivered', 'delivered') })]); } },
      'chat.file-no-server': { data: function () { return S({ status: { files: [] } }, { file: fileNow(), tried: true }); } },
      'chat.file-new': { data: function () { return withMsgs([fileMsg(4, -0.3, 'seller', 'new')]); } },
      'chat.file-downloading': { data: function () { return withMsgs([fileMsg(4, -0.3, 'seller', 'new')], { fetching: 'm4' }); } },
      'chat.file-fetched': { data: function () { return withMsgs([fileMsg(4, -0.3, 'seller', 'fetched')]); } },
      'chat.file-bad': { data: function () { return withMsgs([fileMsg(4, -0.3, 'seller', 'bad')]); } },
      'chat.file-gone': { data: function () { return withMsgs([fileMsg(4, -0.3, 'seller', 'gone')]); } },
      'chat.msg-system': { data: function () {
        return S({ list: { messages: [sys(0, -26, 'setUpDone'), sys(10, -25.5, 'judgeOn')].concat(thread(), [
          sys(11, -0.5, 'memberClosed', { seat: 'seller' }), sys(12, -0.4, 'memberReopened', { seat: 'seller' }), sys(13, -0.2, 'evSent', { seat: 'seller' })]) } });
      } },
      'chat.msg-away': { data: function () {
        return withMsgs([
          theirs(4, -6, 'seller', L({ zh: '包裹照片发您了。', en: 'I have sent you a photo of the parcel.' }), { fresh: true }),
          theirs(5, -5.5, 'judge', L({ zh: '我已接单。', en: 'I have accepted this order.' }), { fresh: true })
        ], { lock: [fake.secs(-9), fake.secs(0)] });
      } },
      'chat.ship-card': { data: function () { return withMsgs([merge(shipMsg(9, -0.1, true), { fresh: true })]); } },
      'chat.ship-card-old': { data: function () { return withMsgs([shipMsg(8, -18, false), shipMsg(9, -0.1, true)]); } },
      'chat.ev-card-waiting': { auto: { step: 'msg-list', after: 2200 }, data: function () { return withMsgs([merge(evMsg(9, 0, false), { fresh: true })]); } },
      'chat.ev-card-chained': { data: function () { return withMsgs([evMsg(9, -0.1, true)]); } },
      'chat.muted': { data: S({ lines: { muted: true } }) },
      'chat.closed': { data: function () {
        return withMsgs([sys(9, -0.1, 'selfClosed')], { lines: { receiving: false } });
      } },
      'chat.picking': { data: function () {
        return withMsgs([fileMsg(4, -0.3, 'seller', 'fetched')], { picking: true, picked: kept().picked || ['m1', 'm4'] });
      } },
      'chat.relay-down': { data: function () { return S({ status: { live: false, inbox: stations('unreachable').inbox } }); } },
      'chat.relay-connecting': { auto: { step: 'msg-list', after: 1500 }, data: function () { return S({ status: { live: false, inbox: stations('connecting').inbox } }); } }
    },
    defaults: { scene: { first: 'chat.fail-no-case', ready: 'chat.fail-no-case', signed: 'chat.fail-no-case', paid: 'chat.fail-no-case' } },
    steps: {
      'msg-list': [
        { at: 'chat.loading', to: 'chat.all' },
        { at: 'chat.receiving', to: 'chat.msg-away' },
        { at: 'chat.relay-connecting', to: 'chat.all' },
        { at: 'chat.msg-sending', to: 'chat.msg-delivered' },
        { at: 'chat.msg-delivered', to: 'chat.msg-received' },
        { at: 'chat.msg-hidden-waiting', to: 'chat.msg-hidden' },
        { at: 'chat.file-uploading', to: 'chat.file-sent' },
        { at: 'chat.ev-card-waiting', to: 'chat.ev-card-chained' },
        { at: 'chat.list-fail', via: 'chat.loading', wait: 900, to: 'chat.all' },
        { at: 'chat.fail-chain-unread', via: 'chat.loading', wait: 900, chain: true, to: 'chat.all' },

        { at: ['chat.fail-no-case', 'chat.fail-not-member'], via: 'chat.loading', wait: 900 }
      ],
      'msg-status': { at: 'chat.relay-down', via: 'chat.relay-connecting', wait: 1300, to: 'chat.all' },

      'set-messages': { at: ['chat.not-set-up', 'chat.set-up-fail'], via: 'chat.setting-up', wait: 1400, to: 'chat.msg-system' },
      'msg-line': { to: function (a) { return a.line === 'judge' ? 'chat.judge' : 'chat.all'; } },
      'msg-read': { at: ['chat.new-line', 'chat.below'], to: 'chat.all' },
      'msg-send': [

        { at: 'chat.relay-down', to: function (a) { return sentBack(a, 'ErrEMSGUNSENT'); } },
        { at: ['chat.hide-on', 'chat.msg-former-judge'], to: function (a, ctx) {
          if (ctx.is('msg-former-judge') && !a.hidden) { kept().text = a.text; return 'chat.msg-sending'; }
          if (ctx.is('msg-former-judge')) kept().judgeGone = true;
          if (kept().judgeGone) return sentBack(a, 'ErrEMSGHIDDENNOJUDGE', true);
          kept().text = a.text;
          kept().words = null;
          return 'chat.msg-hidden-waiting';
        } },

        { at: 'chat.judge', set: function (page, a) {
          var p = people(), list = page.shown.list.messages;
          list.forEach(function (m) { m.fresh = false; });
          list.push(msg(list.length + 1, 0, 'buyer', 'text', { fresh: true, line: 'judge', text: a.text, delivery: { sending: false, to: [rcpt(p.judge, 'delivered', '', 'judge')] } }));
        } },
        { to: function (a, ctx) {
          if (a.hidden && !ctx.d.shown.lines.judgeAccepted) return sentBack(a, 'ErrEMSGHIDDENNOJUDGE', true);
          if (a.text.length > TEXT_MAX) return sentBack(a, 'ErrEMSGTOOLONG');
          kept().text = a.text;
          kept().words = null;
          return a.hidden ? 'chat.msg-hidden-waiting' : 'chat.msg-sending';
        } }
      ],

      'msg-send-file': { to: function (a, ctx) { kept().file = { name: a.name, bytes: a.size }; return ctx.d.shown.status.files.length ? 'chat.file-uploading' : 'chat.file-no-server'; } },

      'msg-fetch': [
        { at: 'chat.file-new', via: 'chat.file-downloading', wait: 1300, to: 'chat.file-fetched', run: function () { SIM.save('sample-parcel.jpg', MSG_FILE); } },
        { at: ['chat.file-fetched', 'chat.picking'], run: function () { SIM.save('sample-parcel.jpg', MSG_FILE); } }
      ],
      'msg-mute': { to: function (a) { kept().muted = !!a.on; return a.on ? 'chat.muted' : 'chat.all'; } },
      'msg-receiving': { at: 'chat.closed', to: 'chat.all' },

      'msg-pick': [
        { at: 'chat.picking',
          set: function (page, a) {
            if (a.off || !a.id) return;
            var list = page.shown.picked, i = list.indexOf(a.id);
            if (i >= 0) list.splice(i, 1); else list.push(a.id);
            kept().picked = list.slice();
          },
          to: function (a) { return a.off ? 'chat.all' : null; } },

        { to: function () { kept().picked = []; return 'chat.picking'; } }
      ]
    }
  });

  SIM.screen('chat-member', {
    area: 'msg',
    layout: 'sheet',
    over: 'chat.all',
    back: 'chat.all',
    page: 'post',
    states: {
      'chat-member.ok': {},
      'chat-member.saving': { data: S({ busy: true }) }
    },
    steps: {
      'order-label': {
        at: 'chat-member.ok', via: 'chat-member.saving', wait: 700, back: true,
        run: function (a) {
          var k = kept();
          k.labels = k.labels || {};
          k.labels[a.seat] = String(a.label || '').trim();
          k.said = k.labels[a.seat] ? 'BookSaved' : 'BookRemoved';
          k.draft = null;
        },
        toast: function () { return { tone: 'ok', head: t(kept().said || 'BookSaved') }; }
      }
    }
  });
  function deliveryData(seller, judge, why, file) {
    return function () {
      if (!lone()) return {};
      var m = file ? fileMsg(9, -0.1, 'buyer', 'sent', { delivery: delivery(seller, judge, why) }) : mine(9, -0.1, own(), seller, judge);
      return withMsgs([m]);
    };
  }

  SIM.screen('chat-delivery', {
    area: 'msg',
    layout: 'sheet',
    over: 'chat.all',
    back: 'chat.all',
    page: 'post',
    states: {
      'chat-delivery.ok': { data: deliveryData('received', 'delivered') },
      'chat-delivery.failed': { data: deliveryData('failed', 'received') },
      'chat-delivery.resending': { data: function () {
        var base = deliveryData('failed', 'received')();
        return merge(base, S({ resending: { message: kept().dl || 'm9', to: kept().resendTo || people().seller.address } }));
      } },
      'chat-delivery.files': { data: deliveryData('failed', 'failed', ['filesDown', 'filesRefused'], true) }
    },
    steps: {
      'msg-resend': { at: ['chat-delivery.failed', 'chat-delivery.files'], first: function (a) { kept().dl = a.message; kept().resendTo = a.to; }, via: 'chat-delivery.resending', wait: 1300, to: 'chat.msg-delivered', replace: true }
    }
  });

  SIM.screen('chat-close', {
    area: 'msg',
    layout: 'sheet',
    over: 'chat.all',
    back: 'chat.all',
    page: 'post',
    states: {
      'chat-close.ask': {}
    },
    steps: {
      'msg-receiving': { at: 'chat-close.ask', wait: 600, to: 'chat.closed', replace: true }
    }
  });
  function evidenceView(ctx) { return merge(ctx.d, { shown: { picked: kept().picked || [] } }); }
  function quoteOf(kind) {
    var need = '0.00021 ETH', gap = '0.00042 ETH';
    if (kind === 'refused') return { ok: false, refused: 'E_MSG_CHAIN_UNREAD', said: t('ErrEMSGCHAINUNREAD'), next: t('ErrEMSGCHAINUNREADNext') };
    return { ok: true, quote: true, fee: { fee: need, short: kind === 'short' ? t('AheadGap', gap) : '', unread: '' },
      files: ['transcript.txt', 'sample-parcel.jpg'], instance: fake.order(which()).instance, manifest: fake.hash.manifest, messages: 2 };
  }

  SIM.screen('chat-evidence', {
    view: evidenceView,
    area: 'msg',
    layout: 'sheet',
    over: 'chat.picking',
    back: 'chat.all',
    page: 'post',
    states: {
      'chat-evidence.quoting': { data: S({ quote: null }), auto: { step: 'msg-evidence', after: 1100 } },
      'chat-evidence.ready': { data: function () { return S({ quote: quoteOf() }); } },
      'chat-evidence.fee-short': { data: function () { return S({ quote: quoteOf('short') }); } },
      'chat-evidence.refused': { data: function () { return S({ quote: quoteOf('refused') }); } },
      'chat-evidence.sending': { flying: ['msg-evidence'], data: function () { return S({ quote: quoteOf(), busy: true }); } }
    },
    steps: {
      'msg-evidence': [
        { at: 'chat-evidence.quoting', to: 'chat-evidence.ready' },
        { at: 'chat-evidence.refused', via: 'chat-evidence.quoting', wait: 1100, chain: true, to: 'chat-evidence.ready' },
        { at: 'chat-evidence.ready', via: 'chat-evidence.sending', wait: 1700, chain: true, to: 'chat.ev-card-waiting', replace: true }
      ]
    }
  });
})(window.EW, window.EW_SIM);
