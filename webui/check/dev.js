(function (global) {
  'use strict';
  var EW = global.EW, SIM = global.EW_SIM, ENV = global.EW_ENV || {};
  SIM.shape = global.EW_SHAPE;
  EW.env.slow = ENV.slow || 1;
  if (ENV.calm) EW.env.motion = 'reduce';
  if (ENV.wallet !== false) global.ethereum = { request: function (o) { return o && o.method === 'eth_requestAccounts' ? Promise.resolve([EW.fake.addr.payout]) : Promise.reject(new Error('a sample')); } };

  /* Nothing leaves this page: where it would have gone is kept here. */
  var left = SIM.left = [];
  EW.leave = function (url) { left.push(String(url)); if (!ENV.quiet) console.info('would open ' + url); };
  EW.mayNotify = function () { return 'default'; };
  EW.askNotify = function () { return Promise.resolve('granted'); };

  var log = SIM.log = { steps: [], answers: [] };
  var make = global.EW_CORE;
  global.EW_CORE = function (ports) {
    if (ENV.trading === 'off') EW.site.own.trading = false;
    EW.site.own.market = ENV.market === 'off' ? '' : 'https://market.example';
    var core = make(ports);
    return {
      snapshot: core.snapshot,
      step: function (name, args, at) {
        log.steps.push([name, args, at && { screen: at.screen, state: at.state }]);
        var a = core.step(name, args, at);
        Promise.resolve(a).then(function (x) { log.answers.push([name, x]); }, function (e) { log.answers.push([name, { lost: String(e) }]); });
        return a;
      }
    };
  };

  /* Go to a sample state as if a key had led there: what goes on by itself from there does. */
  SIM.at = function (state, args) {
    if (!SIM.stateIndex[state]) throw new Error('no such sample state: ' + state);
    var as = SIM.screens[SIM.stateIndex[state]].states[state].as || state;
    SIM.reset();
    SIM.force = state;
    EW.router.stack.length = SIM.router.stack.length = 0;
    try { EW.router.show('=' + as, { by: 'go', args: args || {} }); } finally { SIM.force = null; }
  };
  if (ENV.at) {
    var start = setInterval(function () {
      if (!EW.host.ready() || !EW.router.cur || EW.router.cur.state === 'site-entry.ok') return;
      clearInterval(start);
      SIM.at(ENV.at);
    }, 20);
  }
})(window);
