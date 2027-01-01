/* site.json, which a site fills in: data and nothing else. A cell that is not known, is missing or has another form is
   named, and the page goes no further. README.md, "Your site", says what each cell does. */
(function (global) {
  'use strict';
  var EW = global.EW, util = EW.util, product = EW.product;
  var FILE = 'site.json';

  /* A form takes a value and its name, and returns the name of the first cell that is wrong, or null. */
  var is = {};
  function when(test) { return function (v, at) { return test(v) ? null : at; }; }
  is.flag = when(function (v) { return typeof v === 'boolean'; });
  is.word = when(function (v) { return typeof v === 'string' && v.trim() !== '' && v.length <= 80 && !/[\u0000-\u001f\u007f\u202a-\u202e\u2066-\u2069]/.test(v); });
  is.version = function (want) { return when(function (v) { return v === want; }); };
  function address(kind) {
    return function (v) {
      var u;
      if (typeof v !== 'string' || v.length > 2048 || /\s/.test(v)) return false;
      try { u = new URL(v); } catch (e) { return false; }
      return u.protocol === kind && !u.username && !u.password && !u.hash;
    };
  }
  is.https = when(address('https:'));
  is.wss = when(address('wss:'));
  is.origin = when(function (v) { return address('https:')(v) && new URL(v).origin === v; });
  is.domain = when(function (v) { return typeof v === 'string' && v.length <= 253 && /^([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]([a-z0-9-]{0,61}[a-z0-9])?$/.test(v); });
  is.maybe = function (form) { return function (v, at) { return v === '' ? null : form(v, at); }; };
  is.picture = when(function (v) { return typeof v === 'string' && /^[A-Za-z0-9_-][A-Za-z0-9_./-]*\.(svg|png|webp|jpg|jpeg|gif|ico)$/.test(v) && v.indexOf('..') < 0 && v.indexOf('//') < 0; });
  is.list = function (form, least) {
    return function (v, at) {
      if (!Array.isArray(v) || v.length < (least || 0)) return at;
      for (var i = 0; i < v.length; i++) { var bad = v.indexOf(v[i]) < i ? at + '[' + i + ']' : form(v[i], at + '[' + i + ']'); if (bad) return bad; }
      return null;
    };
  };
  is.map = function (key, form, least) {
    return function (v, at) {
      if (!util.isPlain(v) || Object.keys(v).length < (least || 0)) return at;
      return first(Object.keys(v), function (k) { return key(k) ? form(v[k], at + '.' + k) : at + '.' + k; });
    };
  };
  is.either = function (test, one, other) { return function (v, at) { return (test(v) ? one : other)(v, at); }; };
  /* `must` and `may`: the cells that have to be there, and those that may be left out. */
  is.cells = function (must, may) {
    may = may || {};
    return function (v, at) {
      var dot = at ? at + '.' : '';
      if (!util.isPlain(v)) return at || FILE;
      return first(Object.keys(v), function (k) { var form = own(must, k) || own(may, k); return form ? form(v[k], dot + k) : dot + k; }) ||
        first(Object.keys(must), function (k) { return own(v, k) === undefined ? dot + k : null; });
    };
  };
  function own(o, k) { return Object.prototype.hasOwnProperty.call(o, k) ? o[k] : undefined; }
  function first(keys, look) { for (var i = 0; i < keys.length; i++) { var bad = look(keys[i]); if (bad) return bad; } return null; }
  EW.siteForms = is;

  function known(lang) { return product.langs.some(function (l) { return l.id === lang; }); }
  function text(v) { return typeof v === 'string'; }
  var colour = when(function (v) { return text(v) && /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.test(v); });
  var corner = when(function (v) { return text(v) && /^([0-9]|1[0-9]|2[0-4])px$/.test(v); });
  /* A theme is a colour and a corner. What is written on the colour, and every other colour, is the program's. */
  var look = is.cells({}, { brand: is.cells({ light: colour, dark: colour }), corner: corner });
  function theme(v, at) { return text(v) ? (own(product.themes, v) ? null : at) : look(v, at); }

  function form() {
    var lang = when(function (v) { return text(v) && known(v); }), must = {
      v: is.version(product.siteVersion),
      name: is.either(text, is.word, is.map(known, is.word, 1)),
      logo: is.picture, home: is.https, back: is.list(is.https), langs: is.list(lang, 1),
      chains: is.map(function (k) { return /^[1-9]\d{0,14}$/.test(k); }, is.cells({ name: is.word, rpc: is.list(is.https, 1) }, { logs: is.maybe(is.https), sells: is.flag }), 1),
      theme: theme
    };
    must[product.id] = product.siteCells(is);
    return is.cells(must, { logoDark: is.picture, support: is.https, domain: is.maybe(is.domain), defaultLang: lang });
  }

  EW.site = { v: '', name: '', logo: '', home: '', back: [], langs: [], chains: {}, theme: 'default', own: {} };

  function wrong(cell, why) { var e = new Error(FILE + ': ' + why); e.cell = cell; return e; }
  EW.readSite = function (raw) {
    var v;
    try { v = JSON.parse(raw); } catch (e) { throw wrong(null, e.message); }
    var bad = form()(v, '');
    if (bad) throw wrong(bad, bad);
    var site = {};
    Object.keys(v).forEach(function (k) { site[k === product.id ? 'own' : k] = v[k]; });
    return site;
  };
  EW.loadSite = function () {
    return global.fetch(FILE, { cache: 'no-store', redirect: 'error' }).then(function (r) {
      if (!r.ok) throw wrong(null, String(r.status));
      return r.text();
    }).then(function (raw) { EW.site = EW.readSite(raw); });
  };

  EW.siteName = function () {
    var n = EW.site.name;
    if (typeof n === 'string') return n;
    return n[EW.i18n.current()] || n.en || n[Object.keys(n)[0]] || '';
  };

  EW.backAllowed = function (url) {
    if (!address('https:')(String(url).replace(/#.*$/, ''))) return false;
    var u = new URL(url);
    return EW.site.back.some(function (entry) {
      var a = new URL(entry);
      if (a.origin !== u.origin) return false;
      var dir = a.pathname.charAt(a.pathname.length - 1) === '/' ? a.pathname : a.pathname + '/';
      return u.pathname === a.pathname || u.pathname.indexOf(dir) === 0;
    });
  };

  /* Black or white, whichever is read better on this colour. */
  function on(c) {
    var h = c.length === 4 ? c.replace(/[0-9a-f]/gi, '$&$&') : c;
    var l = [1, 3, 5].map(function (i) { var x = parseInt(h.slice(i, i + 2), 16) / 255; return x <= .04045 ? x / 12.92 : Math.pow((x + .055) / 1.055, 2.4); });
    var y = .2126 * l[0] + .7152 * l[1] + .0722 * l[2];
    return 1.05 / (y + .05) >= (y + .05) / .05 ? '#ffffff' : '#000000';
  }
  var CORNERS = { s: 10 / 14, m: 1, l: 20 / 14, xl: 2 };
  var set = [];
  EW.applyTheme = function () {
    var root = document.documentElement.style, theme = EW.site.theme;
    if (typeof theme === 'string') theme = own(product.themes, theme) || {};
    set.forEach(function (k) { root.removeProperty(k); });
    set = [];
    function put(k, v) { root.setProperty('--ev-' + k, v); set.push('--ev-' + k); }
    if (theme.brand) ['light', 'dark'].forEach(function (m) { put(m + '-key', theme.brand[m]); put(m + '-on-key', on(theme.brand[m])); });
    if (theme.corner) Object.keys(CORNERS).forEach(function (k) { put('r-' + k, Math.round(parseInt(theme.corner, 10) * CORNERS[k]) + 'px'); });
  };
})(window);
