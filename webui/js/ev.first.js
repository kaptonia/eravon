/* The first thing there is to see: that the page is on its way, in the visitor's language. The rest of the scripts come side
   by side and take its place. */
(function (global) {
  'use strict';
  var WORDS = { zh: '正在载入', en: 'Loading', es: 'Cargando', fr: 'Chargement', ar: 'جارٍ التحميل', id: 'Memuat' }, lang = null;
  function kept(store) { try { return global[store].getItem('eravon.web.lang'); } catch (e) { return null; } }
  [/[?&]lang=([a-z]+)/.test(global.location.search) ? RegExp.$1 : null, kept('sessionStorage'), kept('localStorage'), String(global.navigator.language || '').slice(0, 2)].forEach(function (l) { if (!lang && WORDS[l]) lang = l; });
  var at = global.document.getElementById('ev-first');
  at.textContent = WORDS[lang || 'en'];
  at.lang = lang || 'en';
  if (lang === 'ar') at.dir = 'rtl';
})(window);
