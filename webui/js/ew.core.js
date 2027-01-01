(function (global) {
  'use strict';

  var EW = global.EW = global.EW || {};

  var util = EW.util = {};

  util.isPlain = function (v) {
    if (v === null || typeof v !== 'object') return false;
    var proto = Object.getPrototypeOf(v);
    return proto === Object.prototype || proto === null;
  };

  util.clone = function clone(v) {
    if (Array.isArray(v)) return v.map(clone);
    if (util.isPlain(v)) {
      var out = {};
      Object.keys(v).forEach(function (k) { out[k] = clone(v[k]); });
      return out;
    }
    return v;
  };

  util.merge = function merge(base, patch) {
    if (patch === undefined) return base;
    if (!util.isPlain(patch) || !util.isPlain(base)) return util.clone(patch);
    var out = util.clone(base);
    Object.keys(patch).forEach(function (k) {
      if (patch[k] === undefined) return;
      out[k] = merge(out[k], patch[k]);
    });
    return out;
  };

  util.val = function (v, arg) {
    return typeof v === 'function' ? v(arg) : util.clone(v);
  };

  util.list = function (v) {
    if (v === undefined || v === null) return [];
    return Array.isArray(v) ? v : [v];
  };

  var uidN = 0;
  util.uid = function (p) { uidN += 1; return (p || 'ev') + '-' + uidN; };

  util.b64urlDecode = function (s) {
    try {
      var t = String(s).replace(/-/g, '+').replace(/_/g, '/');
      while (t.length % 4) t += '=';
      var bin = global.atob(t);
      var bytes = new Uint8Array(bin.length);
      for (var i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
      return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
    } catch (e) {
      return null;
    }
  };
  util.b64urlEncode = function (text) {
    var bytes = new TextEncoder().encode(String(text));
    var bin = '';
    for (var i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
    return global.btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  };

  var SVG_NS = 'http://www.w3.org/2000/svg';

  function append(el, child) {
    if (child === null || child === undefined || child === false || child === true) return;
    if (Array.isArray(child)) { child.forEach(function (c) { append(el, c); }); return; }
    if (child.nodeType) { el.appendChild(child); return; }
    el.appendChild(document.createTextNode(String(child)));
  }

  function setAttrs(el, attrs) {
    Object.keys(attrs).forEach(function (k) {
      var v = attrs[k];
      if (v === null || v === undefined || v === false) return;
      if (k === 'class') {
        String(v).split(/\s+/).forEach(function (c) { if (c) el.classList.add(c); });
      } else if (k === 'text') {
        el.textContent = String(v);
      } else if (k === 'dataset') {
        Object.keys(v).forEach(function (d) { if (v[d] !== null && v[d] !== undefined) el.dataset[d] = v[d]; });
      } else if (k.slice(0, 2) === 'on' && typeof v === 'function') {
        el.addEventListener(k.slice(2), v);
      } else if (v === true) {
        el.setAttribute(k, '');
      } else {
        el.setAttribute(k, String(v));
      }
    });
  }

  EW.h = function h(spec, attrs) {
    var parts = String(spec).split('.');
    var el = document.createElement(parts[0] || 'div');
    if (parts.length > 1) el.className = parts.slice(1).join(' ');
    var i = 1;
    if (util.isPlain(attrs)) { setAttrs(el, attrs); i = 2; }
    for (; i < arguments.length; i++) append(el, arguments[i]);
    return el;
  };
  EW.h.append = append;

  EW.svg = function (tag, attrs) {
    var el = document.createElementNS(SVG_NS, tag);
    if (attrs) Object.keys(attrs).forEach(function (k) { if (attrs[k] !== null && attrs[k] !== undefined) el.setAttribute(k, String(attrs[k])); });
    for (var i = 2; i < arguments.length; i++) append(el, arguments[i]);
    return el;
  };

  var PREFIX = EW.product.id + '.web.';
  EW.store = {
    get: function (k) { try { return global.localStorage.getItem(PREFIX + k); } catch (e) { return null; } },
    set: function (k, v) { try { global.localStorage.setItem(PREFIX + k, v); } catch (e) { return; } }
  };

  /* What the visitor came with, for as long as this tab is open: its own address, and no secret in it. */
  var ASKED = PREFIX + 'asked', LONGEST = 8192;
  EW.asked = {
    keep: function (q) { try { global.sessionStorage.setItem(ASKED, q); } catch (e) { return; } },
    drop: function () { try { global.sessionStorage.removeItem(ASKED); } catch (e) { return; } },
    read: function () { try { var q = global.sessionStorage.getItem(ASKED); return q && q.length <= LONGEST ? q : null; } catch (e) { return null; } }
  };

  /* The language an address names holds for this tab, also when the page is drawn anew. */
  var LANG = PREFIX + 'lang';
  EW.langHere = function (lang) {
    try {
      if (lang === undefined) return global.sessionStorage.getItem(LANG);
      if (lang) global.sessionStorage.setItem(LANG, lang); else global.sessionStorage.removeItem(LANG);
    } catch (e) { return null; }
    return lang;
  };

  EW.query = {};
  try {
    new URLSearchParams(global.location.search).forEach(function (v, k) { EW.query[k] = v; });
  } catch (e) { EW.query = {}; }

  EW.env = {
    lang: EW.query.lang || EW.langHere() || EW.store.get('lang') || null,
    mode: EW.store.get('mode') || 'system',
    slow: 1, motion: '', selftest: false, band: null
  };

  EW.say = function (name) {
    return EW.t.apply(null, [EW.product.words[name] || name].concat(Array.prototype.slice.call(arguments, 1)));
  };

  function two(n) { return (n < 10 ? '0' : '') + n; }
  EW.today = function (daysAgo) {
    var d = new Date();
    d.setDate(d.getDate() - (daysAgo || 0));
    return d.getFullYear() + '-' + two(d.getMonth() + 1) + '-' + two(d.getDate());
  };

  EW.audit = { at: '', lang: '', items: [], add: function () { return; } };
})(window);
