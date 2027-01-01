(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake;
  function walletShown(change) {
    var shown = {
      state: 'ok',
      receive: { address: fake.addr.buyer, code: fake.code('ethereum:' + fake.addr.buyer), chains: fake.chains.length },
      chains: fake.chains.map(function (c, i) {
        return { chainId: c.chainId, name: c.name, nativeName: 'ETH', native: { have: i === 0 ? '0.0021' : '0' },
          coins: [{ name: 'USDC', have: '0', token: fake.addr.token }], unread: null, differ: false };
      })
    };
    if (change) change(shown);
    return shown;
  }
  function walletData(change) {
    return function () { return { shown: walletShown(change) }; };
  }

  SIM.screen('key-balance', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    page: 'wallet',
    base: function () { return { shown: walletShown() }; },
    defaults: {
      net: { down: 'key-balance.unread-all' },
      scene: { first: 'key-balance.empty', ready: 'key-balance.empty', signed: 'key-balance.empty', paid: 'key-balance.empty', opened: 'key-balance.empty', confirm: 'key-balance.empty' }
    },
    states: {
      'key-balance.ok': {},
      'key-balance.loading': { auto: { step: 'refresh', after: 1000 }, data: { shown: { state: 'loading' } } },
      'key-balance.unread-chain': { data: walletData(function (w) { w.chains[1].unread = t('NetSaidTimeout'); }) },
      'key-balance.unread-all': { data: walletData(function (w) { w.chains.forEach(function (c) { c.unread = t('NetSaidUnreachable'); }); }) },
      'key-balance.differ': { data: walletData(function (w) { w.chains[0].unread = t('NetSaidDiffered'); w.chains[0].differ = true; }) },
      'key-balance.empty': { data: walletData(function (w) { w.chains.forEach(function (c) { c.native.have = '0'; }); }) }
    },
    steps: {
      'refresh': [
        { at: 'key-balance.loading', to: function (a, ctx) { return ctx.net === 'down' ? 'key-balance.unread-all' : 'key-balance.ok'; } },
        { at: ['key-balance.unread-chain', 'key-balance.unread-all', 'key-balance.differ'], via: 'key-balance.loading', wait: 1000,
          to: function (a, ctx) { return ctx.net === 'down' ? 'key-balance.unread-all' : 'key-balance.ok'; } }
      ]
    }
  });

  SIM.screen('key-receive', {
    area: 'settings',
    layout: 'sheet',
    tab: 'settings',
    over: 'key-balance',
    back: 'key-balance',
    page: 'wallet',
    base: function () { return { shown: { receive: { address: fake.addr.buyer, code: fake.code('ethereum:' + fake.addr.buyer), chains: fake.chains.length } } }; },
    states: {
      'key-receive.normal': {},
      'key-receive.copied': { as: 'key-receive.normal', toast: function () { return { tone: 'ok', head: t('SaidCopiedAddress') }; } }
    },
  });
  var NEED_ETH = 0.00042;
  var MIN_ETH = 0.0005;
  var USDC_HAVE = 5;
  var SERVICE_FEE = 0.31;
  function aheadOf(cell) {
    var n = Number(cell);
    var sell = (isFinite(n) && n > 0 ? n : 0) * 2222.22 + SERVICE_FEE;
    var why = null;
    if (!isFinite(n) || n < NEED_ETH) why = t('AheadUnder', NEED_ETH + ' ETH');
    else if (n < MIN_ETH) why = t('AheadSmall', MIN_ETH + ' ETH');
    else if (sell > USDC_HAVE) why = t('AheadGap', (sell - USDC_HAVE).toFixed(2) + ' USDC');
    return {
      chain: 8453, on: true, supported: true, cell: String(cell), why: why,
      rows: [
        { label: t('AheadSell'), value: sell.toFixed(2) + ' USDC' },
        { label: t('GlServiceFee'), value: SERVICE_FEE.toFixed(2) + ' USDC' },
        { label: t('WlMinGet'), value: (isFinite(n) && n > 0 ? String(cell) : '0') + ' ETH' }
      ],
      notes: [t('WSetAheadLater'), t('GlSay')]
    };
  }
  function feeShell(o) {
    return function () {
      o = o || {};
      var chain = o.chain || fake.chains[0];
      var sg = {
        say: t('AheadGap', NEED_ETH + ' ETH'), reading: !!o.reading, going: !!o.going, ready: !!o.ready, word: o.word ? t(o.word) : null,
        ahead: o.ahead === false ? null : aheadOf(o.cell || '0.0009')
      };
      var need = '2.31';
      return { shown: { stepGas: sg, feeGate: {
        forStep: 'bo-cancel', chainId: chain.chainId, chainName: chain.name, key: fake.addr.buyer,
        state: 'short', need: '420000000000000', have: '0', gap: NEED_ETH + ' ETH', want: '0.0009 ETH',
        uri: 'ethereum:' + fake.addr.buyer + '@' + chain.chainId + '?value=900000000000000', injected: false,
        usdc: { supported: !!chain.usdcSwap, have: o.noUsdc ? '0' : USDC_HAVE.toFixed(2), gap: need + ' USDC',
          uri: 'ethereum:' + fake.addr.token + '@' + chain.chainId + '/transfer?address=' + fake.addr.buyer + '&uint256=2310000', code: fake.code('sample 2310000') },
        order: o.order ? { state: o.order, until: fake.clock(0.33) } : null,
        said: o.said ? { head: t(o.said[0]), next: o.said[1] ? t(o.said[1]) : null, detail: o.said[2] || null } : null,
        stepGas: sg
      } } };
    };
  }
  var QUOTE = ['fee-usdc.ready', 'fee-usdc.under', 'fee-usdc.small', 'fee-usdc.gap', 'fee-usdc.moved'];
  var RAW = 'HTTP 400 InsufficientLiquidity (preview sample)';

  SIM.screen('fee-usdc', {
    view: function (ctx) { return { fee: ctx.shell.shown.feeGate }; },
    area: 'settings',
    layout: 'page',
    tab: 'orders',
    back: 'fee-gate',
    states: {
      'fee-usdc.no-usdc': { shell: feeShell({ noUsdc: true, ahead: false }), auto: { step: 'fee-watch', after: 1500 } },
      'fee-usdc.usdc-waiting': { shell: feeShell({ noUsdc: true, ahead: false }), auto: { step: 'fee-watch', after: 6000 } },
      'fee-usdc.reading': { shell: feeShell({ reading: true, ahead: false }), auto: { step: 'tg-gas', after: 1200 } },
      'fee-usdc.ready': { shell: feeShell({ ready: true }) },
      'fee-usdc.under': { shell: feeShell({ cell: '0.0003' }) },
      'fee-usdc.small': { shell: feeShell({ cell: '0.00045' }) },
      'fee-usdc.gap': { shell: feeShell({ cell: '0.003' }) },
      'fee-usdc.low': { shell: feeShell({ said: ['ErrEGLLOW', 'ErrEGLLOWNext'] }) },
      'fee-usdc.fee-over': { shell: feeShell({ said: ['ErrEGLFEE', 'WSetFeeUseWallet'] }) },
      'fee-usdc.down': { shell: feeShell({ said: ['ErrEGLDOWN', 'ErrEGLDOWNNext'], ahead: false }) },
      'fee-usdc.refused': { shell: feeShell({ said: ['ErrEGLREFUSED', 'ErrEGLREFUSEDNext', RAW] }) },
      'fee-usdc.check': { shell: feeShell({ said: ['WSetGlCheck', 'ErrEGLCHECKNext'] }) },
      'fee-usdc.permit': { shell: feeShell({ said: ['ErrEGLPERMIT', 'WSetFeeUseWallet'] }) },
      'fee-usdc.code': { shell: feeShell({ said: ['ErrEGLCODE', 'WSetFeeUseWallet'] }) },
      'fee-usdc.in-flight': { shell: feeShell({ said: ['ErrESWAPINFLIGHT'], order: 'open' }) },
      'fee-usdc.signing': { shell: feeShell({ going: true }), flying: ['tg-go'] },
      'fee-usdc.moved': { shell: feeShell({ ready: true, cell: '0.00095', said: ['ErrEAHEADMOVED', 'ErrEAHEADMOVEDNext'] }) },
      'fee-usdc.uid': { shell: feeShell({ said: ['WSetGlUid', 'WSetFeeUseWallet'] }) },
      'fee-usdc.swapping': { shell: feeShell({ going: true, word: 'AheadSwapping', order: 'open' }), flying: ['tg-go'], auto: { step: 'fee-watch', after: 5000 } },
      'fee-usdc.unsubmitted': { shell: feeShell({ order: 'unsubmitted' }) },
      'fee-usdc.unconfirmed': { shell: feeShell({ going: true, order: 'unconfirmed' }) },
      'fee-usdc.swapped': { shell: feeShell({ going: true, word: 'AheadGoing', order: 'filled' }), flying: ['tg-go'], auto: { step: 'fee-watch', after: 1400 } },
      'fee-usdc.expired': { shell: feeShell({ said: ['ErrEAHEADEXPIRED', 'WSetFeeRetryOrWallet'], ahead: false }) },
      'fee-usdc.left': { shell: feeShell({ order: 'open', said: ['ErrEAHEADLEFT', 'ErrEAHEADLEFTNext'] }) },
      'fee-usdc.unsupported': { shell: feeShell({ chain: fake.chains[1], ahead: false }) }
    },
    steps: {
      'fee-watch': [
        { at: 'fee-usdc.no-usdc', to: 'fee-usdc.usdc-waiting' },
        { at: 'fee-usdc.usdc-waiting', to: 'fee-usdc.reading' },
        { at: 'fee-usdc.swapping', to: 'fee-usdc.swapped' },
        { at: 'fee-usdc.swapped', to: 'tx-run', replace: true }
      ],

      'tg-gas': [
        { at: 'fee-usdc.reading', to: 'fee-usdc.ready' },
        { at: ['fee-usdc.low', 'fee-usdc.fee-over', 'fee-usdc.down', 'fee-usdc.refused', 'fee-usdc.expired'], via: 'fee-usdc.reading', wait: 1200, to: 'fee-usdc.ready' },
        { at: QUOTE, wait: 700,
          set: function (page, a, ctx) {
            var sg = ctx.shell.shown.feeGate.stepGas;
            sg.ahead = aheadOf(a.eth);
            sg.reading = false;
            sg.ready = !sg.ahead.why;
            ctx.shell.shown.feeGate.said = null;
          } }
      ],

      'tg-go': [
        { at: QUOTE, via: 'fee-usdc.signing', wait: 1500, to: 'fee-usdc.swapping' },
        { at: 'fee-usdc.unsubmitted', wait: 900, to: 'fee-usdc.swapping' }
      ],

      'tg-close': { at: ['fee-usdc.swapping', 'fee-usdc.unsubmitted', 'fee-usdc.unconfirmed'], to: 'fee-usdc.left' },
      'refresh': { at: 'fee-usdc.unconfirmed', wait: 1000, to: 'fee-usdc.swapped' }
    }
  });
})(window.EW, window.EW_SIM);
