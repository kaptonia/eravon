(function (global) {
  'use strict';
  var EW = global.EW;

  var i18n = EW.i18n = {
    langs: EW.product.langs,
    tables: { zh: {}, en: {} },
    lang: 'zh',
    forced: null
  };

  function known(id) {
    return i18n.langs.some(function (l) { return l.id === id; });
  }

  function fromBrowser() {
    var prefs = (global.navigator && (navigator.languages || [navigator.language])) || [];
    for (var i = 0; i < prefs.length; i++) {
      var id = String(prefs[i] || '').toLowerCase().split('-')[0];
      if (known(id)) return id;
    }
    return 'en';
  }

  i18n.add = function (lang, table) {
    if (!i18n.tables[lang]) i18n.tables[lang] = {};
    var dst = i18n.tables[lang];
    Object.keys(table).forEach(function (k) {
      if (Object.prototype.hasOwnProperty.call(dst, k)) {
        if (dst[k] !== table[k]) EW.audit.add('dup', 'word ' + k + ' (' + lang + ') is given twice, differently');
        return;
      }
      dst[k] = table[k];
    });
  };

  i18n.current = function () { return i18n.forced || i18n.lang; };
  i18n.dir = function () { return i18n.current() === 'ar' ? 'rtl' : 'ltr'; };

  function lookup(lang, key) {
    var own = i18n.tables[lang];
    if (own && Object.prototype.hasOwnProperty.call(own, key)) return { s: own[key], own: true };
    if (lang !== 'en' && Object.prototype.hasOwnProperty.call(i18n.tables.en, key)) return { s: i18n.tables.en[key], own: false };
    return null;
  }

  i18n.has = function (key) {
    var lang = i18n.current();
    var hit = lookup(lang, key);
    return !!hit && hit.own;
  };

  i18n.set = function (lang) {
    i18n.lang = known(lang) ? lang : 'en';
    i18n.apply();
  };
  i18n.apply = function () {
    var root = document.documentElement;
    root.setAttribute('lang', i18n.current() === 'zh' ? 'zh-Hans' : i18n.current());
    root.setAttribute('dir', i18n.dir());
  };

  var FSI = '\u2068', LRI = '\u2066', PDI = '\u2069';

  EW.t = function (key) {
    var lang = i18n.current();
    var hit = lookup(lang, key);
    if (!hit || !hit.own) EW.audit.add('missing', key + '(' + lang + ')');
    if (!hit) return String(key);
    var s = hit.s;
    var rtl = i18n.dir() === 'rtl';
    if (arguments.length > 1) {
      var args = arguments;
      s = s.replace(/\{(\d+)\}/g, function (m, n) {
        var v = args[Number(n) + 1];
        if (v === undefined || v === null) return m;
        return (rtl && hit.own) ? FSI + v + PDI : String(v);
      });
    }
    return (rtl && !hit.own) ? LRI + s + PDI : s;
  };

  EW.tn = function (phoneKey, longKey) {
    var rest = Array.prototype.slice.call(arguments, 2);
    var key = (EW.band && EW.band() === 'phone') ? phoneKey : longKey;
    if (EW.env.selftest) {
      var other = key === phoneKey ? longKey : phoneKey;
      if (!i18n.has(other)) EW.audit.add('missing', other + '(' + i18n.current() + ')');
    }
    return EW.t.apply(null, [key].concat(rest));
  };

  EW.L = function (pair) {
    return i18n.current() === 'zh' ? pair.zh : pair.en;
  };

  i18n.lang = known(EW.env.lang) ? EW.env.lang : fromBrowser();
})(window);
