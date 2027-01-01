(function (global) {
  'use strict';
  var EW = global.EW;
  /* A wallet this page can speak to: an extension of a browser on a computer, or the browser inside a wallet on a phone. */
  var wallets = [], told = null;
  global.addEventListener('eip6963:announceProvider', function (e) {
    var p = e.detail && e.detail.provider;
    if (!p || typeof p.request !== 'function' || wallets.indexOf(p) >= 0) return;
    wallets.push(p);
    if (told) told();
  });
  global.dispatchEvent(new Event('eip6963:requestProvider'));
  EW.wallet = function () { return wallets[0] || (global.ethereum && typeof global.ethereum.request === 'function' ? global.ethereum : null); };
  /* Calls back when a wallet says it is there. */
  EW.walletTold = function (then) { told = then; };
  /* The wallet asks its owner, and gives the address they chose. */
  EW.walletAddress = function () {
    return EW.wallet().request({ method: 'eth_requestAccounts' }).then(function (all) { return String((all && all[0]) || ''); });
  };
  EW.walletHere = function () { return !!EW.wallet(); };
})(window);
