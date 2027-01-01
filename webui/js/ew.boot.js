(function (global) {
  'use strict';
  function start() { global.EW.boot(); }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start); else start();
})(window);
