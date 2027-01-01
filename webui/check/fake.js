(function (global) {
  'use strict';
  var EW = global.EW, SIM = global.EW_SIM = {};
  var fake = EW.fake = {};

  function rep(ch, n) { return new Array(n + 1).join(ch); }

  fake.addr = {
    buyer: '0x' + rep('1', 40),
    seller: '0x' + rep('2', 40),
    judge: '0x' + rep('3', 40),
    order: '0x' + rep('4', 40),
    order2: '0x' + rep('5', 40),
    order3: '0x' + rep('6', 40),
    payout: '0x' + rep('7', 40),
    guild: '0x' + rep('8', 40),
    token: '0x' + rep('9', 40),
    other: '0x' + rep('0', 39) + '1'
  };

  fake.hash = {
    tx: '0x' + rep('a', 64),
    tx2: '0x' + rep('b', 64),
    terms: '0x' + rep('c', 64),
    doc: '0x' + rep('d', 64),
    manifest: 'sha256:' + rep('e', 64)
  };

  fake.sig = '0x' + rep('f', 130);

  fake.receipt = 'eravon-receipt:SAMPLE-' + rep('4', 12);

  fake.words = 'legal winner thank year wave sausage worth useful legal winner thank yellow'.split(' ');
  fake.wordsAlt = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about'.split(' ');

  fake.chains = [
    { chainId: 8453, name: 'Base', usdcSwap: true },
    { chainId: 10, name: 'OP Mainnet', usdcSwap: false },
    { chainId: 1, name: 'Ethereum', usdcSwap: true }
  ];

  fake.now = new Date(2026, 11, 31, 10, 21, 0);
  function pad(n) { return (n < 10 ? '0' : '') + n; }
  function shift(hours) { return new Date(fake.now.getTime() + Math.round(hours * 3600) * 1000); }

  fake.at = function (hours) {
    var d = shift(hours || 0);
    var hm = pad(d.getHours()) + ':' + pad(d.getMinutes()), zh = EW.i18n.current() === 'zh';
    var days = Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()) - (function (n) { return new Date(n.getFullYear(), n.getMonth(), n.getDate()); })(shift(0))) / 864e5);
    if (days === 0) return (zh ? '今天 ' : 'Today ') + hm;
    if (days === -1) return (zh ? '昨天 ' : 'Yesterday ') + hm;
    if (days === 1) return (zh ? '明天 ' : 'Tomorrow ') + hm;
    if (zh) return (d.getMonth() + 1) + '月' + d.getDate() + '日 ' + hm;
    return ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'][d.getMonth()] + ' ' + d.getDate() + ', ' + hm;
  };

  fake.secs = function (hours) { return Math.round(shift(hours).getTime() / 1000); };
  fake.minute = function (hours) {
    var d = shift(hours || 0);
    return d.getFullYear() + '-' + pad(d.getMonth() + 1) + '-' + pad(d.getDate()) + ' ' + pad(d.getHours()) + ':' + pad(d.getMinutes());
  };

  fake.day = function (hours) { return fake.minute(hours).slice(0, 10); };

  EW.today = function (daysAgo) { return fake.day(-24 * (daysAgo || 0)); };
  fake.clock = function (hours) { return fake.minute(hours).slice(11); };

  fake.due = function (hours) {
    return { at: fake.at(hours), left: Math.round(hours * 3600) };
  };

  /* A little sent along with a payment, swapped for what later fees take; only where that can be swapped. */
  var LATER = { 8453: [0.008, 0.005], 1: [4.8, 0.6] };
  fake.fuel = function (chainId, n, state) {
    var x = LATER[chainId], usd = x && x[0] * 2 * (n || 1), all = x && usd + x[1];
    if (!x) return null;
    return { usdc: all.toFixed(all < 0.1 ? 3 : 2) + ' USDC', eth: (usd / 3000).toFixed(usd < 1 ? 7 : 4) + ' ETH', address: fake.addr.buyer, asked: 'idle', code: null, uri: 'ethereum:' + fake.addr.token + '@' + chainId + '/transfer?address=' + fake.addr.buyer, state: state || 'due' };
  };

  fake.money = function (n, unit, decimals) {
    unit = unit || 'USDC';
    var dec = decimals === undefined ? (unit === 'ETH' ? 18 : 6) : decimals;
    var showDec = unit === 'ETH' ? 5 : 2;
    var fixed = Number(n).toFixed(showDec);
    if (unit === 'ETH') fixed = fixed.replace(/0+$/, '').replace(/\.$/, '.0');
    var whole = Math.round(Number(n) * Math.pow(10, Math.min(dec, 9))).toString() + rep('0', Math.max(0, dec - 9));
    return { shown: fixed + ' ' + unit, whole: whole };
  };

  fake.short = function (a) { return String(a).slice(0, 6) + '…' + String(a).slice(-4); };

  fake.recoveryName = function () {
    return 'eravon-recovery-' + fake.addr.buyer.slice(0, 6) + '-' + fake.day(0) + '.eravon';
  };

  fake.orders = function () {
    var s = (SIM.session) || {};
    var payout = s.payout || fake.addr.payout;
    return samples(payout).map(function (o, i) {
      o.shipTo = null;
      if (i >= (s.signed || 0)) return o;
      if (s.judge) {
        o.judge = s.judge.address;
        o.judgeLabel = s.judge.guild ? EW.L(s.judge.name) : EW.L({ zh: '判官 · ' + s.judge.name.zh, en: 'Judge · ' + s.judge.name.en });
      }
      if (s.ship === true || s.ship === false) o.ship = s.ship;
      if (o.ship && s.shipTo) o.shipTo = { label: EW.L(s.shipTo.label), line: EW.L(s.shipTo.line) };
      return o;
    });
  };
  function samples(payout) {
    return [
      { instance: fake.addr.order, number: 'EV-4444', chainId: 8453, chain: 'Base',
        name: EW.L({ zh: '手冲咖啡豆 250g', en: 'Pour-over coffee beans, 250 g' }),
        amount: fake.money(40), seller: fake.addr.seller, sellerLabel: EW.L({ zh: '山脚咖啡', en: 'Foothill Coffee' }),
        judge: fake.addr.judge, judgeLabel: EW.L({ zh: '判官 · 林', en: 'Judge · Lin' }), payout: payout,
        placed: fake.at(-26), ship: true },
      { instance: fake.addr.order2, number: 'EV-5555', chainId: 8453, chain: 'Base',
        name: EW.L({ zh: '无线耳机', en: 'Wireless earbuds' }),
        amount: fake.money(129), seller: fake.addr.seller, sellerLabel: EW.L({ zh: '山脚咖啡', en: 'Foothill Coffee' }),
        judge: fake.addr.judge, judgeLabel: EW.L({ zh: '判官 · 林', en: 'Judge · Lin' }), payout: payout,
        placed: fake.at(-98), ship: true },
      { instance: fake.addr.order3, number: 'EV-6666', chainId: 10, chain: 'OP Mainnet',
        name: EW.L({ zh: '电子书《读链入门》', en: 'E-book: Reading the Chain' }),
        amount: fake.money(12.5), seller: fake.addr.other, sellerLabel: EW.L({ zh: '纸页书店', en: 'Paper Page Books' }),
        judge: fake.addr.judge, judgeLabel: EW.L({ zh: '判官 · 林', en: 'Judge · Lin' }), payout: payout,
        placed: fake.at(-240), ship: false }
    ];
  }

  fake.order = function (i) { return fake.orders()[i || 0]; };

  fake.linkParam = function () {
    return EW.util.b64urlEncode(JSON.stringify({ chainId: 8453, hash: fake.hash.terms, tx: fake.hash.tx, v: EW.product.linkVersion }));
  };

  fake.payUri = function (order) {
    order = order || fake.order();
    return 'ethereum:' + fake.addr.token + '@' + order.chainId + '/transfer?address=' + order.instance + '&uint256=' + order.amount.whole;
  };

  function hash32(s) {
    var x = 2166136261;
    for (var i = 0; i < s.length; i++) { x ^= s.charCodeAt(i); x = Math.imul(x, 16777619); }
    return x >>> 0;
  }
  /* Looks like a code and cannot be scanned. */
  fake.code = function (text) {
    var n = 29, m = [], i, j;
    var seed = hash32(String(text)) || 1;
    function rnd() { seed ^= seed << 13; seed >>>= 0; seed ^= seed >>> 17; seed ^= seed << 5; seed >>>= 0; return seed / 4294967296; }
    for (i = 0; i < n; i++) { m.push([]); for (j = 0; j < n; j++) m[i].push(rnd() < 0.47); }
    function finder(r, c) {
      for (var y = -1; y <= 7; y++) for (var x = -1; x <= 7; x++) {
        var rr = r + y, cc = c + x;
        if (rr < 0 || cc < 0 || rr >= n || cc >= n) continue;
        m[rr][cc] = y >= 0 && y <= 6 && x >= 0 && x <= 6 && (y === 0 || y === 6 || x === 0 || x === 6 || (y >= 2 && y <= 4 && x >= 2 && x <= 4));
      }
    }
    finder(0, 0); finder(0, n - 7); finder(n - 7, 0);
    for (i = 8; i < n - 8; i++) { m[6][i] = i % 2 === 0; m[i][6] = i % 2 === 0; }
    return { text: String(text), rows: m.map(function (row) { return row.map(function (on) { return on ? '1' : '0'; }).join(''); }) };
  };
})(window);
