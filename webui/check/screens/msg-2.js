(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake, L = EW.L, merge = EW.util.merge, clone = EW.util.clone;
  var carry = {};
  var seenNav = -1;
  function kept() {
    var r = SIM.router;
    if (r.cur && r.cur.by === 'direct' && r.navCount !== seenNav && carry.keepNav !== r.navCount) carry = {};
    seenNav = r.navCount;
    return carry;
  }
  function keepNext() { carry.keepNav = SIM.router.navCount + 1; }
  var COUNTRIES = [
    ['CN', '86', '中国', 'China'],
    ['US', '1', '美国', 'United States'],
    ['DE', '49', '德国', 'Germany'],
    ['AE', '971', '阿拉伯联合酋长国', 'United Arab Emirates'],
    ['ID', '62', '印度尼西亚', 'Indonesia'],
    ['FR', '33', '法国', 'France'],
    ['ES', '34', '西班牙', 'Spain'],
    ['SA', '966', '沙特阿拉伯', 'Saudi Arabia'],
    ['AU', '61', '澳大利亚', 'Australia'],
    ['BR', '55', '巴西', 'Brazil'],
    ['CA', '1', '加拿大', 'Canada'],
    ['IS', '354', '冰岛', 'Iceland'],
    ['IN', '91', '印度', 'India'],
    ['IT', '39', '意大利', 'Italy'],
    ['JP', '81', '日本', 'Japan'],
    ['MX', '52', '墨西哥', 'Mexico'],
    ['NL', '31', '荷兰', 'Netherlands'],
    ['SG', '65', '新加坡', 'Singapore'],
    ['KR', '82', '韩国', 'South Korea'],
    ['GB', '44', '英国', 'United Kingdom']
  ];
  var REGIONS = {
    CN: '北京市 Beijing|天津市 Tianjin|河北省 Hebei|山西省 Shanxi|内蒙古自治区 Inner Mongolia|辽宁省 Liaoning|吉林省 Jilin|黑龙江省 Heilongjiang|上海市 Shanghai|江苏省 Jiangsu|浙江省 Zhejiang|安徽省 Anhui|福建省 Fujian|江西省 Jiangxi|山东省 Shandong|河南省 Henan|湖北省 Hubei|湖南省 Hunan|广东省 Guangdong|广西壮族自治区 Guangxi|海南省 Hainan|重庆市 Chongqing|四川省 Sichuan|贵州省 Guizhou|云南省 Yunnan|西藏自治区 Tibet|陕西省 Shaanxi|甘肃省 Gansu|青海省 Qinghai|宁夏回族自治区 Ningxia|新疆维吾尔自治区 Xinjiang'.split('|'),
    US: 'Alabama|Alaska|Arizona|Arkansas|California|Colorado|Connecticut|Delaware|District of Columbia|Florida|Georgia|Hawaii|Idaho|Illinois|Indiana|Iowa|Kansas|Kentucky|Louisiana|Maine|Maryland|Massachusetts|Michigan|Minnesota|Mississippi|Missouri|Montana|Nebraska|Nevada|New Hampshire|New Jersey|New Mexico|New York|North Carolina|North Dakota|Ohio|Oklahoma|Oregon|Pennsylvania|Puerto Rico|Rhode Island|South Carolina|South Dakota|Tennessee|Texas|Utah|Vermont|Virginia|Washington|West Virginia|Wisconsin|Wyoming'.split('|'),
    JP: '北海道 Hokkaido|青森県 Aomori|岩手県 Iwate|宮城県 Miyagi|秋田県 Akita|山形県 Yamagata|福島県 Fukushima|茨城県 Ibaraki|栃木県 Tochigi|群馬県 Gunma|埼玉県 Saitama|千葉県 Chiba|東京都 Tokyo|神奈川県 Kanagawa|新潟県 Niigata|富山県 Toyama|石川県 Ishikawa|福井県 Fukui|山梨県 Yamanashi|長野県 Nagano|岐阜県 Gifu|静岡県 Shizuoka|愛知県 Aichi|三重県 Mie|滋賀県 Shiga|京都府 Kyoto|大阪府 Osaka|兵庫県 Hyogo|奈良県 Nara|和歌山県 Wakayama|鳥取県 Tottori|島根県 Shimane|岡山県 Okayama|広島県 Hiroshima|山口県 Yamaguchi|徳島県 Tokushima|香川県 Kagawa|愛媛県 Ehime|高知県 Kochi|福岡県 Fukuoka|佐賀県 Saga|長崎県 Nagasaki|熊本県 Kumamoto|大分県 Oita|宮崎県 Miyazaki|鹿児島県 Kagoshima|沖縄県 Okinawa'.split('|')
  };
  function countryRow(code) { return COUNTRIES.filter(function (c) { return c[0] === code; })[0] || null; }
  function countryName(code) { var c = countryRow(code); return c ? L({ zh: c[2], en: c[3] }) : (code || ''); }
  function dialOf(code) { var c = countryRow(code); return c ? c[1] : ''; }
  function regionsOf(code) { return REGIONS[code] || []; }
  var EU = { fields: ['line1', 'line2', 'postcode', 'city'], must: ['line1', 'postcode', 'city'], named: {}, zips: ['99999'], eg: '10999' };
  var ANY = { fields: ['line1', 'line2', 'city', 'region', 'postcode'], must: ['line1', 'city'], named: {}, zips: [], eg: '' };
  var FORMS = {
    CN: { fields: ['region', 'city', 'district', 'line1', 'line2', 'postcode'], must: ['region', 'city', 'district', 'line1'], named: { region: 'ShipRegionProvince', city: 'ShipCityCn' }, zips: ['999999'], eg: '518057' },
    JP: { fields: ['postcode', 'region', 'city', 'line1', 'line2'], must: ['postcode', 'region', 'city', 'line1'], named: { region: 'ShipRegionJp', city: 'ShipCityJp' }, zips: ['999-9999'], eg: '150-0001' },
    US: { fields: ['line1', 'line2', 'city', 'region', 'postcode'], must: ['line1', 'city', 'region', 'postcode'], named: { region: 'ShipRegionState', postcode: 'ShipZipUs' }, zips: ['99999', '99999-9999'], eg: '94103' },
    GB: { fields: ['line1', 'line2', 'city', 'postcode'], must: ['line1', 'city', 'postcode'], named: { city: 'ShipCityGb', postcode: 'ShipZipGb' }, zips: ['A9 9AA', 'A99 9AA', 'AA9 9AA', 'AA99 9AA', 'A9A 9AA', 'AA9A 9AA'], eg: 'SW1A 1AA' },
    DE: EU,
    FR: merge(EU, { eg: '75011' })
  };
  function formOf(country) { return FORMS[country] || ANY; }
  var LABELS = { label: 'BookColName', country: 'ShipFieldCountry', name: 'ShipFieldName', phone: 'ShipFieldPhone', line1: 'ShipFieldLine1', line2: 'ShipFieldLine2',
    city: 'ShipCity', region: 'ShipRegion', district: 'ShipDistrict', postcode: 'ShipZip', customsId: 'ShipCustoms', note: 'ShipFieldNote' };

  function labelOf(country, field) {
    var key = formOf(country).named[field] || LABELS[field];
    var zh = EW.i18n.current() === 'zh';
    if (zh && (key === 'ShipZipUs' || key === 'ShipZipGb')) key = 'ShipZip';
    if (!zh && key === 'ShipCityCn') key = 'ShipCity';
    return t(key);
  }

  function cells(country) {
    var form = formOf(country);
    return ['label', 'country', 'name', 'phone'].concat(form.fields, ['customsId', 'note']).map(function (f) {
      var fixed = f === 'label' || f === 'country' || f === 'name' || f === 'phone';
      return { field: f, label: labelOf(country, f), required: fixed || form.must.indexOf(f) >= 0,
        eg: f === 'postcode' ? form.eg : '', pick: f === 'country' || (f === 'region' && regionsOf(country).length > 0) };
    });
  }

  function fits(mask, said) {
    if (mask.length !== said.length) return false;
    for (var i = 0; i < mask.length; i++) {
      var m = mask.charAt(i), c = said.charAt(i);
      if (m === '9') { if (!/[0-9]/.test(c)) return false; }
      else if (m === 'A') { if (!/[A-Z]/.test(c)) return false; }
      else if (m === '*') { if (!/[0-9A-Z]/.test(c)) return false; }
      else if (m !== c) return false;
    }
    return true;
  }
  function trouble(x) {
    var form = formOf(x.country), out = {};
    function empty(k) { return !String(x[k] || '').trim(); }
    ['label', 'name', 'phone'].forEach(function (k) { if (empty(k)) out[k] = t('ShipRequired'); });
    if (!x.country) out.country = t('ShipPick');
    form.must.forEach(function (k) { if (empty(k)) out[k] = (k === 'region' && regionsOf(x.country).length) ? t('ShipPick') : t('ShipRequired'); });
    if (!empty('phone') && !/^[0-9]{5,15}$/.test(String(x.phone).replace(/[\s-]/g, ''))) out.phone = t('ShipBadPhone');
    var zip = String(x.postcode || '').trim();
    if (zip && form.zips.length && !form.zips.some(function (m) { return fits(m, zip); })) out.postcode = t('ShipForm', form.eg);
    return out;
  }
  function blank(country) {
    return { label: '', country: country || '', name: '', phone: '', dial: dialOf(country), region: '', city: '', district: '', line1: '', line2: '', postcode: '', customsId: '', note: '' };
  }
  function townOf(x) { return x.city || x.region || countryName(x.country); }
  function textOf(x) {
    var lines = [x.name, '+' + x.dial + ' ' + x.phone];
    formOf(x.country).fields.forEach(function (k) { if (x[k]) lines.push(x[k]); });
    lines.push(countryName(x.country));
    if (x.note) lines.push(x.note);
    return lines.join('\n');
  }
  function rowOf(fields, isDefault) {
    return { label: fields.label, name: fields.name, town: townOf(fields), 'default': !!isDefault, fields: clone(fields) };
  }
  function cnFields() {
    return merge(blank('CN'), { label: L({ zh: '家', en: 'Home' }), name: L({ zh: '样例收货人', en: 'Sample Recipient' }), phone: '13800000000',
      region: '广东省 Guangdong', city: L({ zh: '深圳市', en: 'Shenzhen' }), district: L({ zh: '南山区', en: 'Nanshan' }),
      line1: L({ zh: '样例路 1 号 101 室', en: 'Room 101, 1 Sample Road' }), postcode: '518057' });
  }
  function usFields() {
    return merge(blank('US'), { label: L({ zh: '公司', en: 'Office' }), name: 'Sample Recipient', phone: '4155550100',
      region: 'California', city: 'San Francisco', line1: '1 Example Street', line2: 'Suite 100', postcode: '94103' });
  }
  function cannedRows() { return [rowOf(cnFields(), true), rowOf(usFields(), false)]; }
  function rowsNow() { return kept().rows || cannedRows(); }
  function formOn(fields, more) {
    return merge({ was: null, fields: fields, 'default': false, heldDefault: false, first: false, tried: false, taken: false, said: null, busy: false }, more || {});
  }
  function editForm(i) {
    var rows = rowsNow(), r = rows[i] || rows[0];
    if (!r) return formOn(blank('CN'));
    return formOn(clone(r.fields), { was: r.label, 'default': r['default'], heldDefault: r['default'] });
  }
  function nearCountry() {
    var d = rowsNow().filter(function (r) { return r['default']; })[0];
    return d ? d.fields.country : 'CN';
  }
  function book() {
    var k = kept();
    return {
      ship: { auto: !!k.auto, rows: rowsNow() },
      form: k.form ? clone(k.form) : formOn(blank(nearCountry()))
    };
  }
  function canned(fn) {
    return function (lite) { return kept().form ? {} : fn(lite); };
  }

  SIM.screen('ship-book', {
    area: 'msg',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    page: 'addrbook',
    base: book,
    states: {
      'ship-book.ok': {},
      'ship-book.loading': { data: { ship: null }, auto: { step: 'book-list', after: 900 } },
      'ship-book.empty': { data: { ship: { rows: [] } } },
      'ship-book.fail': { data: function () { return { ship: { refused: 'E_SHIPTO_STORE', said: t('WMsgShipUnread'), rows: [] } }; } },
      'ship-book.auto-off': { data: { ship: { auto: false } } },
      'ship-book.auto-on': { data: { ship: { auto: true } } }
    },
    steps: {
      'book-list': [
        { at: 'ship-book.loading', to: 'ship-book.ok' },
        { at: 'ship-book.fail', via: 'ship-book.loading', wait: 900, to: 'ship-book.ok' }
      ],

      'shipto-auto': { to: function (a) { kept().auto = !!a.on; return a.on ? 'ship-book.auto-on' : 'ship-book.auto-off'; } }
    }
  });
  /* A form is opened from the book or from sending: where it goes back to, and which row it edits. */
  function formOpened(a) {
    var k = kept(), pages = SIM.pages(), cur = SIM.router.cur;
    if (a.by !== 'go' || (cur && cur.def.key === 'ship-form')) return;
    if (a.args.from === 'send') { if (pages.post && !pages.post.shown.shipSheet.rows.length) k.rows = []; }
    else if (pages.addrbook && pages.addrbook.ship) k.rows = clone(pages.addrbook.ship.rows);
    k.form = null; k.from = a.args.from || null; k.edit = a.args.i === undefined ? null : Number(a.args.i);
  }
  function formView(ctx) {
    var f = ctx.d.form, x = f.fields, bad = f.tried ? trouble(x) : {};
    if (f.taken) bad.label = t('ErrESHIPTONAMED');
    return { form: merge(f, { bad: bad, cells: cells(x.country), town: townOf(x), countryName: countryName(x.country), dial: dialOf(x.country), turn: kept().turn || 0 }) };
  }
  function pickInto(a, ctx) {
    var k = kept(), f = clone(k.form || ctx.d.form), x = f.fields = clone(a.fields);
    f['default'] = a['default'];
    if (a.field === 'region') x.region = a.value;
    else if (x.country !== a.value) { x.country = a.value; x.dial = dialOf(a.value); x.region = ''; x.city = ''; x.district = ''; x.postcode = ''; }
    k.form = f; k.turn = (k.turn || 0) + 1;
    keepNext();
    return '<';
  }
  function judgeForm(a, ctx) {
    var f = clone(ctx.d.form), k = kept();
    f.fields = clone(a.fields); f['default'] = a['default'];
    f.tried = true; f.taken = false; f.said = null; f.busy = false;
    k.form = f;
    if (Object.keys(trouble(f.fields)).length) return 'ship-form.bad';
    var name = String(f.fields.label).trim();
    if (rowsNow().some(function (r) { return r.label === name && r.label !== f.was; })) { f.taken = true; return 'ship-form.named'; }
    f.busy = true;
    return 'ship-form.saving';
  }
  function commit() {
    var k = kept(), f = k.form;
    if (!f) return '<';
    var rows = clone(rowsNow()), x = clone(f.fields), i;
    x.label = String(x.label).trim();
    var row = rowOf(x, f['default'] || f.first || !rows.length);
    if (row['default']) rows.forEach(function (r) { r['default'] = false; });
    if (f.was !== null) {
      for (i = 0; i < rows.length; i++) if (rows[i].label === f.was) break;
      rows[i] = row;
    } else rows.push(row);
    if (!rows.some(function (r) { return r['default']; })) rows[0]['default'] = true;
    k.rows = rows; k.form = null; k.pick = row.label;
    keepNext();
    if (k.from === 'send') return '<';
    SIM.router.stack.length = 0;
    return 'ship-book.ok';
  }
  function removeRow(a, ctx) {
    var k = kept(), was = ctx.d.form.was;
    var rows = clone(rowsNow()).filter(function (r) { return r.label !== was; });
    if (rows.length && !rows.some(function (r) { return r['default']; })) rows[0]['default'] = true;
    k.rows = rows; k.form = null;
    keepNext();
    SIM.router.stack.length = 0;
    return rows.length ? 'ship-book.ok' : 'ship-book.empty';
  }

  SIM.screen('ship-form', {
    view: formView,
    opened: formOpened,
    area: 'msg',
    layout: 'page',
    tab: 'settings',
    back: 'ship-book',
    page: 'addrbook',
    base: book,
    states: {
      'ship-form.new': {},
      'ship-form.new-first': { data: canned(function () { return { ship: { rows: [] }, form: formOn(blank('CN'), { first: true, 'default': true, heldDefault: true }) }; }) },
      'ship-form.cn': { data: canned(function () { return { form: formOn(merge(cnFields(), { label: L({ zh: '父母家', en: 'Parents' }) })) }; }) },
      'ship-form.us': { data: canned(function () { return { form: formOn(merge(usFields(), { label: L({ zh: '朋友', en: 'Friend' }) })) }; }) },
      'ship-form.gb': { data: canned(function () { return { form: formOn(blank('GB')) }; }) },
      'ship-form.jp': { data: canned(function () { return { form: formOn(blank('JP')) }; }) },
      'ship-form.any': { data: canned(function () { return { form: formOn(blank('IS')) }; }) },
      'ship-form.bad': { data: canned(function () {
        return { form: formOn(merge(cnFields(), { label: L({ zh: '父母家', en: 'Parents' }), name: '', phone: '12', region: '', postcode: '5180' }), { tried: true }) };
      }) },
      'ship-form.named': { data: canned(function () { return { form: formOn(cnFields(), { tried: true, taken: true }) }; }) },
      'ship-form.saving': { auto: { step: 'shipto-add', after: 900 }, data: canned(function () {
        return { form: formOn(merge(cnFields(), { label: L({ zh: '父母家', en: 'Parents' }) }), { busy: true }) };
      }) },
      'ship-form.save-fail': { data: canned(function () {
        return { form: formOn(merge(cnFields(), { label: L({ zh: '父母家', en: 'Parents' }) }), { said: { head: t('ErrESHIPTOFIELD'), next: t('ErrESHIPTOFIELDNext') } }) };
      }) },
      'ship-form.edit': { data: canned(function () { return { form: editForm(kept().edit || 0) }; }) },
      'ship-form.delete-ask': { over: 'ship-form.edit', data: canned(function () { return { form: editForm(kept().edit || 0) }; }) }
    },
    steps: {
      'shipto-add': [
        { at: 'ship-form.saving', run: commit, toast: function () { return kept().from === 'send' ? null : { tone: 'ok', head: t('SettingSaved') }; } },
        { to: judgeForm }
      ],
      'shipto-edit': { to: judgeForm },
      'shipto-remove': { at: 'ship-form.delete-ask', wait: 600, run: removeRow }
    }
  });

  SIM.screen('ship-country', {
    view: function (ctx) {
      return { now: ctx.d.form.fields.country, q: ctx.d.pick.q, countries: COUNTRIES.map(function (c) { return { code: c[0], dial: c[1], name: countryName(c[0]), names: [c[2], c[3]] }; }) };
    },
    steps: { 'shipto-pick': { run: pickInto } },
    area: 'msg',
    layout: 'sheet',
    over: 'ship-form.new',
    back: 'ship-form.new',
    page: 'addrbook',
    states: {
      'ship-country.ok': { data: { pick: { q: '' } } },
      'ship-country.search': { data: function () { return { pick: { q: L({ zh: '国', en: 'united' }) } }; } },
      'ship-country.no-hit': { data: { pick: { q: 'zzz' } } }
    }
  });

  SIM.screen('ship-region', {
    view: function (ctx) { var x = ctx.d.form.fields; return { now: x.region, label: labelOf(x.country, 'region'), regions: regionsOf(x.country) }; },
    steps: { 'shipto-pick': { run: pickInto } },
    area: 'msg',
    layout: 'sheet',
    over: 'ship-form.new',
    back: 'ship-form.new',
    page: 'addrbook',
    states: {
      'ship-region.ok': {}
    }
  });
  function sheetOf() {
    var o = fake.order(0), k = kept(), pick = 0;
    var rows = rowsNow().map(function (r) { return { label: r.label, name: r.name, town: r.town, country: r.fields.country, 'default': r['default'], text: textOf(r.fields) }; });
    rows.forEach(function (r, i) { if (k.pick ? r.label === k.pick : r['default']) pick = i; });
    return { instance: o.instance, pick: pick, ready: true, replaces: null, seller: o.sellerLabel, sellerOpen: true, rows: rows };
  }

  SIM.screen('ship-send', {
    area: 'msg',
    layout: 'sheet',
    over: 'chat.all',
    back: 'chat.all',
    page: 'post',
    base: function () { return { shown: { shipSheet: sheetOf(), busy: false }, sent: { said: null } }; },
    states: {
      'ship-send.ok': {},
      'ship-send.replaces': { data: function () { return { shown: { shipSheet: { replaces: t('ShipReplaces', fake.at(-20)) } } }; } },
      'ship-send.empty': { data: function () { return kept().rows ? {} : { shown: { shipSheet: { rows: [] } } }; } },
      'ship-send.not-ready': { data: { shown: { shipSheet: { ready: false } } } },
      'ship-send.seller-none': { data: { shown: { shipSheet: { sellerOpen: false } } } },
      'ship-send.sending': { data: { shown: { busy: true } } },
      'ship-send.fail': { data: function () { return { sent: { said: { head: t('ErrEMSGRELAYDOWN'), next: t('ErrEMSGRELAYDOWNNext') } } }; } }
    },
    steps: {
      'shipto-send': {
        at: ['ship-send.ok', 'ship-send.replaces', 'ship-send.seller-none', 'ship-send.fail'], via: 'ship-send.sending', wait: 1300, replace: true,
        to: function (a, ctx) {
          var st = SIM.router.stack, under = st.length > 1 ? st[st.length - 2].state : '';
          var fromOrder = under.indexOf('order-ship') === 0;
          kept().pick = a.label;
          if (!ctx.d.shown.shipSheet.sellerOpen) return fromOrder ? 'order-ship.failed' : 'chat.msg-peer-none';
          return fromOrder ? 'order-ship.sent' : 'chat.ship-card';
        }
      }
    }
  });
  function shipRow(state) {
    var label = (cannedRows()[0] || {}).label || '';
    var table = {
      later: ['', t('ShipAfterAccept')],
      auto: ['book', t('ShipAutoAt', label)],
      hold: ['send', t('ShipAutoHold')],
      notSent: ['send', t('ShipNotSent')],
      sending: ['send', t('MsgSending')],
      sent: ['send', t('ShipSentAt', fake.at(-2))],
      elsewhere: ['send', t('ShipElsewhere')],
      failed: ['messages', t('MsgNotDelivered')]
    };
    return { state: state, go: table[state][0], asked: true, id: state === 'later' || state === 'auto' || state === 'hold' || state === 'notSent' ? '' : 'm9', words: table[state][1] };
  }
  function shipData(state, more) {
    return function () { return merge({ order: { ship: shipRow(state) } }, more || {}); };
  }

  SIM.screen('order-ship', {
    area: 'msg',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    page: 'orders',
    base: function (lite) {
      var o = fake.order(0), stage = lite.scene.order;
      return {
        order: { basics: { instance: o.instance, number: o.number, chainId: o.chainId }, name: o.name, amount: o.amount, seller: o.sellerLabel, due: fake.due(51), ship: shipRow('notSent') },
        chat: { 'case': stage !== 'none' && stage !== 'signed' && stage !== 'paid', muted: false, unread: 0 },
        autoSent: false
      };
    },
    states: {
      'order-ship.not-sent': { data: shipData('notSent') },
      'order-ship.later': { data: shipData('later') },
      'order-ship.auto': { data: shipData('auto') },
      'order-ship.hold': { data: shipData('hold') },
      'order-ship.sending': { data: shipData('sending') },
      'order-ship.sent': { data: shipData('sent') },
      'order-ship.elsewhere': { data: shipData('elsewhere') },
      'order-ship.failed': { data: shipData('failed') },
      'order-ship.none': { data: { order: { ship: null } } },
      'order-ship.auto-sent': { data: shipData('sent', { autoSent: true }) }
    },
    defaults: { scene: { paid: 'order-ship.later', confirm: 'order-ship.sent', disputed: 'order-ship.sent', ruled: 'order-ship.sent', closed: 'order-ship.sent' } }
  });
})(window.EW, window.EW_SIM);
