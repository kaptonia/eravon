(function (EW, SIM) {
  'use strict';
  var fake = EW.fake, M = SIM.agent;
  var ACCOUNT = '0x' + new Array(21).join('89'), SITE = 'shop.example';
  function hostOf(url) { return String(url).replace(/^https?:\/\//, '').replace(/[\/?#].*$/, ''); }

  /* What the address asked for, when the page was opened with it: the sample reads it as loosely as it needs to. */
  function asked(kind) {
    var q = Object.fromEntries(new URLSearchParams((SIM.entry && SIM.entry.query) || ''));
    if (q.ask !== kind) return null;
    var back = EW.util.b64urlDecode(q.back || '') || '';
    var left = Number(q.x) - Date.now() / 1000, good = /^[0-9A-Za-z]{16,64}$/.test(q.n || '') && /^https:\/\/[^\/?#:]+([\/?#]|$)/.test(back) && left <= 3600 && (kind === 'login' || (M.good(q.a) && !!q.u));
    var to = !good ? '.bad' : left <= 0 ? '.expired' : !EW.backAllowed(back) ? '.stranger' : !SIM.scene().hasKey ? '.no-wallet'
      : kind === 'prove' && [M.KEY.buyer, M.KEY.shop].indexOf(q.a.toLowerCase()) >= 0 ? '.grok-key' : kind === 'prove' && q.a.toLowerCase() !== fake.addr.buyer ? '.not-held' : '';
    return { to: to, back: back, site: good ? hostOf(back) : SITE, account: q.u, addr: q.a, until: fake.due(Math.max(0, left) / 3600) };
  }

  function screen(kind) {
    var key = 'ask-' + kind, states = {};
    function add(sub, more) { states[key + (sub ? '.' + sub : '')] = more || {}; }
    add('');
    if (kind === 'login') add('grok', { as: key, data: { ask: { grok: true } } });
    add('signing'); add('back'); add('locked'); add('no-wallet'); add('bad'); add('expired');
    add('stranger', { data: { ask: { site: 'login.example' } } });
    add('not-held', { data: { ask: { addr: fake.addr.other } } });
    if (kind === 'prove') {
      add('grok-key', { data: function () { return { ask: { addr: M.KEY.buyer } }; } });
    }
    SIM.screen(key, {
      area: 'ask',
      layout: 'gate',
      base: function () {
        var a = asked(kind) || {};
        return { ask: { site: a.site || SITE, until: a.until || fake.due(9 / 60), account: kind === 'prove' ? a.account || ACCOUNT : null, addr: a.addr || fake.addr.buyer, grok: false } };
      },
      view: function (ctx) { return { ask: ctx.is('bad') ? null : ctx.d.ask }; },
      defaults: { get scene() { var o = {}, a = asked(kind); SIM.scenes.forEach(function (x) { o[x.id] = key + (a ? a.to : x.hasKey ? '' : '.no-wallet'); }); return o; } },
      states: states,
      steps: {
        'web-answer': { at: kind === 'login' ? [key, key + '.grok'] : key, via: key + '.signing', wait: 800, to: key + '.back' },
        'ask-return': { at: key + '.back', run: function () { EW.leave((asked(kind) || {}).back || EW.site.home); } },
        'web-back-site': { run: function () { EW.leave(EW.site.home); } }
      }
    });
  }
  screen('login');
  screen('prove');
})(window.EW, window.EW_SIM);
