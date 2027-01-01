(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t, M = EW.parts.agent;

  /* A site asks for a sign-in, or for the proof that an address is the visitor's. The core writes the lines that are signed;
     nothing that came from outside is. Only the visitor's own key signs, and only after the key here was pressed. */
  var WORD = {
    login: { title: 'LgTitle', warn: 'LgWarn', go: 'LgOk', bad: 'LgBad', late: 'LgLate', again: 'LgAgain', done: 'WlMined' },
    prove: { title: 'PvTitle', warn: 'PvWarn', go: 'GoodsTabConfirm', bad: 'PvBad', late: 'PvLate', again: 'PvAgain', done: 'PvDone' }
  };

  function screen(kind) {
    var W = WORD[kind], key = 'ask-' + kind, states = {};
    ['', 'signing', 'back', 'locked', 'no-wallet', 'bad', 'expired', 'stranger', 'not-held'].concat(kind === 'prove' ? ['grok-key'] : []).forEach(function (s) { states[key + (s ? '.' + s : '')] = {}; });
    states[key + '.back'].auto = { step: 'ask-return', after: 1100 };

    EW.screen(key, {
      area: 'ask',
      layout: 'gate',
      does: {
        /* The core makes a wallet from its first page on; the question waits until there is one. */
        'ask-new': { run: function () { EW.host.step('NewIdentity', {}, null, 'start'); } }
      },
      title: function (ctx) { return ctx.state === key || ctx.is('signing') ? t(W.title) : ''; },
      states: states,
      render: function (ctx) {
        var a = ctx.d.ask, leave = ui.key({ kind: 'main', label: t('WBackTo', ctx.siteName), step: 'web-back-site' });
        if (ctx.is('back')) return [ui.result({ tone: 'ok', head: t(W.done), sub: t('WAskBacking', a.site) }), ui.dock({ keys: [ui.key({ kind: 'main', icon: 'external', label: t('WebReturn'), step: 'ask-return' })] })];
        if (ctx.is('locked')) {
          return [
            ui.intro({ icon: 'lock', title: t('WAgentLinkLocked'), sub: t('WAskUnlockThen') }),
            ui.dock({ keys: [ui.key({ kind: 'main', label: t('WSetupUnlockTitle'), go: '=unlock' })] })
          ];
        }
        if (ctx.is('no-wallet')) {
          var restore = { label: t('PinRecoverTitle'), go: '=restore', goArgs: { p: kind } };
          /* A new wallet cannot prove an address that is there already. */
          if (kind === 'prove') return [ui.intro({ icon: 'key', title: t('WAskRestore'), sub: t('WAskRestoreThen', ui.short(a.addr)) }), ui.dock({ keys: [ui.key(EW.util.merge(restore, { kind: 'main' }))], below: t('WSetupStartRestoreSub') })];
          return [
            ui.intro({ icon: 'key', title: t('WAgentLinkNoWallet'), sub: t('WAskCreateThen') }),
            ui.dock({ stack: true, keys: [ui.key(restore), ui.key({ kind: 'main', label: t('WAgentNewWallet'), step: 'ask-new' })], below: t('WSetupStartRestoreSub') })
          ];
        }
        if (ctx.is('bad')) return [ui.result({ tone: 'failed', head: t(W.bad), sub: t(W.again) }), ui.dock({ keys: [leave] })];
        if (ctx.is('expired')) return [ui.result({ tone: 'pending', head: t(W.late), sub: t(W.again) }), ui.dock({ keys: [leave] })];
        if (ctx.is('stranger')) return [ui.result({ tone: 'failed', head: t('WAskStranger'), sub: t('WAskStrangerNext', a.site) }), ui.dock({ keys: [leave] })];
        if (ctx.is('not-held', 'grok-key')) {
          var g = ctx.is('grok-key');
          return [
            ui.result({ tone: 'failed', head: t(g ? 'WAskNotGrokProve' : 'WAskNoKey'), sub: t(g ? 'WAskNotGrokNext' : 'PvNoKeyNext') }),
            ui.kvs([[t('Address'), ui.addr(a.addr, { copy: false }), { stack: true }]]),
            ui.dock({ keys: [leave] })
          ];
        }
        var busy = ctx.is('signing'), long = /^0x[0-9a-fA-F]{40}$/.test(a.account || '');
        return [
          ui.kvs([
            [t('WebSite'), ui.text(a.site, { tag: 'span', strong: true })],
            kind === 'prove' ? [t('WebAccount'), long ? ui.addr(a.account, { copy: false }) : a.account, { stack: long }] : null,
            [t('Address'), ui.addr(a.addr, { copy: false }), { stack: true }],
            [t('BoExpiry'), ui.due(a.until)]
          ]),
          a.grok ? M.line(t('WAskNotGrokLogin')) : null,
          ui.banner({ tone: 'warn', head: t(W.warn) }),
          ui.dock({ keys: [ui.key({ label: t('CfBack'), step: 'web-back-site', disabled: busy, quiet: true }), ui.key({ kind: 'main', label: t(W.go), step: 'web-answer', args: { v: 'go' }, busy: busy })] })
        ];
      }
    });
  }
  screen('login');
  screen('prove');
})(window.EW);
