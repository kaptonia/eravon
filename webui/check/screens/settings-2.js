(function (EW, SIM) {
  'use strict';
  var fake = EW.fake;
  var ACTIVE = ['signed', 'paid', 'opened', 'confirm', 'disputed'];
  function sceneMap(ids, state) {
    var m = {};
    ids.forEach(function (s) { m[s] = state; });
    return m;
  }
  var ALL_SCENES = ['first', 'ready', 'signed', 'paid', 'opened', 'confirm', 'disputed', 'ruled', 'closed'];
  function pinTrouble(pin) {
    var p = String(pin || '');
    if (!/^[A-Za-z0-9]{8}$/.test(p)) return true;
    if (/^(.)\1+$/.test(p)) return true;
    return ['12345678', '87654321', 'abcdefgh', 'password', 'qwertyui'].indexOf(p.toLowerCase()) >= 0;
  }
  function saveRecovery() {
    SIM.save(fake.recoveryName(), 'Eravon recovery file (preview sample)');
  }

  SIM.screen('set-security', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    page: 'settings',
    states: {
      'set-security.normal': {},
      'set-security.autolock-off': { as: 'set-security.normal', vault: { autoLock: false } },
      'set-security.quick-on': { as: 'set-security.normal', vault: { quick: 'on' } },
      'set-security.quick-unsupported': { as: 'set-security.normal', vault: { quick: 'none' } }
    },
    steps: {
      'SetQuick': {
        wait: 1200,
        run: function (a) { SIM.session.quick = !!a.on && fake.quickPass; }, ok: function (a) { return !a.on || fake.quickPass; },
        to: function (a, ctx) {
          if (ctx.is('autolock-off') || (a.on && !fake.quickPass)) return undefined;
          return a.on ? 'set-security.quick-on' : 'set-security.normal';
        }
      },
      'DropQuick': {
        run: function () { SIM.session.quick = false; },
        to: function (a, ctx) { return ctx.is('quick-on') ? 'set-security.normal' : undefined; },
        redraw: true
      },

      'SetAutoLock': {
        run: function (a, ctx) { if (ctx.is('quick-on')) SIM.session.quick = true; },
        set: function (page, a, ctx) { if (a.mins !== undefined) ctx.vault.autoLockSecs = Number(a.mins) * 60; },
        to: function (a) {
          if (a.mins !== undefined) return undefined;
          return a.on ? 'set-security.normal' : 'set-security.autolock-off';
        }
      }
    }
  });

  SIM.screen('set-passcode', {
    area: 'settings',
    layout: 'sheet',
    tab: 'settings',
    over: 'set-security.normal',
    back: 'set-security',
    page: 'settings',
    base: { pin: { old: '', next: '', again: '' } },
    states: {
      'set-passcode.idle': {},
      'set-passcode.wrong': { vault: { triesLeft: 4 } },
      'set-passcode.simple': {},
      'set-passcode.mismatch': {},
      'set-passcode.busy': {},
      'set-passcode.redownload': {}
    },
    steps: {
      'ChangePin': {
        at: ['set-passcode.idle', 'set-passcode.wrong', 'set-passcode.simple', 'set-passcode.mismatch'],
        via: 'set-passcode.busy', wait: 900,
        to: function (a) {
          if (pinTrouble(a.next)) return 'set-passcode.simple';
          if (a.next !== a.again) return 'set-passcode.mismatch';
          if (!a.old) return 'set-passcode.wrong';
          return 'set-passcode.redownload';
        }
      },

      'recovery-download': { at: 'set-passcode.redownload', wait: 700, run: saveRecovery, to: 'set-recovery.saved', replace: true }
    }
  });

  SIM.screen('set-words', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'set-security',
    page: 'settings',
    base: { pin: '' },
    view: function (ctx) { return { pin: '', words: ctx.is('shown') ? fake.words : null }; },
    states: {
      'set-words.ask': {},
      'set-words.wrong': { vault: { triesLeft: 4 } },
      'set-words.shown': { vault: { wordsShown: true } }
    },
    steps: {
      'RevealWords': { at: ['set-words.ask', 'set-words.wrong'], wait: 600, to: function (a) { return a.pin ? 'set-words.shown' : 'set-words.wrong'; } },
      'HideWords': { at: 'set-words.shown', back: true }
    }
  });

  SIM.screen('set-recovery', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'set-security',
    page: 'settings',
    base: { pin: '' },
    states: {
      'set-recovery.ask': {},
      'set-recovery.wrong': { vault: { triesLeft: 4 } },
      'set-recovery.saved': {},
      'set-recovery.save-fail': {}
    },
    steps: {
      'recovery-download': [
        { at: ['set-recovery.ask', 'set-recovery.wrong'], wait: 900,
          to: function (a) { return a.pin ? 'set-recovery.saved' : 'set-recovery.wrong'; },
          run: function (a) { if (a.pin) saveRecovery(); } },

        { at: ['set-recovery.saved', 'set-recovery.save-fail'], to: 'set-recovery.ask' }
      ]
    }
  });

  SIM.screen('set-move-app', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'set-security',
    page: 'settings',
    base: function () {
      return { move: { orders: 2, handed: null, rows: fake.orders().slice(0, 2).map(function (o, n) { return { n: n, name: o.name, number: o.number, handed: false }; }) } };
    },
    defaults: { scene: { first: 'set-move-app.no-orders', ready: 'set-move-app.no-orders' } },
    states: {
      'set-move-app.normal': {},
      'set-move-app.handed': { as: 'set-move-app.normal', data: function () {
        return { move: { handed: EW.L({ zh: '这几单已交出确认,请勿在应用里申请退款', en: 'You have already handed over the confirmation for these orders; do not ask for a refund on them in the app' }),
          rows: fake.orders().slice(0, 2).map(function (o, n) { return { n: n, name: o.name, number: o.number, handed: n === 1 }; }) } };
      } },
      'set-move-app.no-orders': { data: { move: { orders: 0, rows: [] } } }
    },
    steps: {
      'pack-save': { at: ['set-move-app.normal', 'set-move-app.handed'], run: function () { SIM.save('eravon-order-44444444.json', '{}'); } }
    }
  });
  function dataBase() {
    return { settings: { lastBackupAt: fake.minute(-48) }, shown: { data: { usage: '184 KB' }, backup: { fileAt: fake.minute(-48), staleOrders: 0, openOrders: 0 } } };
  }

  SIM.screen('set-data', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    page: 'settings',
    base: dataBase,
    defaults: { scene: sceneMap(ALL_SCENES, 'set-data.measuring') },
    states: {
      'set-data.normal': {},
      'set-data.measuring': { auto: { step: 'Measure', after: 900 }, data: { shown: { data: { usage: null } } } },
      'set-data.never': { data: { settings: { lastBackupAt: 0 }, shown: { backup: { fileAt: null } } } }
    },
    steps: {
      'Measure': { at: 'set-data.measuring', to: 'set-data.normal' }
    }
  });

  SIM.screen('set-wipe', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'set-data',
    page: 'settings',
    base: function () { var b = dataBase(); b.wipe = { pin: '', ticked: false }; return b; },
    defaults: { scene: sceneMap(ACTIVE, 'set-wipe.warn-open') },
    states: {
      'set-wipe.ask': {},
      'set-wipe.warn-stale': { data: { shown: { backup: { staleOrders: 2 } } } },
      'set-wipe.warn-open': { data: { shown: { backup: { openOrders: 2 } } } },
      'set-wipe.wrong': { vault: { triesLeft: 4 } },
      'set-wipe.busy': { flying: ['wipe'] },
      'set-wipe.done': {}
    },
    steps: {
      'wipe': {
        at: ['set-wipe.ask', 'set-wipe.warn-stale', 'set-wipe.warn-open', 'set-wipe.wrong'],
        via: 'set-wipe.busy', wait: 1200,
        to: function (a) { return a.pin ? 'set-wipe.done' : 'set-wipe.wrong'; }
      }
    }
  });
  var FILES = ['index.html', 'css/tokens.css', 'css/app.css', 'js/ew.core.js', 'js/ew.i18n.js', 'js/ew.icons.js', 'js/ew.ui.js', 'js/ew.host.js', 'js/ew.router.js', 'core.wasm', 'css/themes.css'];
  function LICENCE() { return EW.L({ zh: '(预览样例)这里是这个组件的许可全文。', en: '(Preview sample) The full licence text of this component goes here.' }); }
  function aboutBase() {
    return {
      shown: {
        version: '0.0.0-sample',
        about: {
          version: '0.0.0-sample', core: '0.1.7', site: EW.siteName(), licence: 'MIT', source: 'https://source.example/eravon-web',
          support: EW.site.support || null,
          manifest: { hash: fake.hash.manifest, url: 'manifest.json' },
          anchor: { chainId: 8453, chainName: 'Base', tx: fake.hash.tx, explorer: 'https://explorer.example/tx/' + fake.hash.tx },
          verify: { state: 'idle', done: 0, total: FILES.length, bad: [], files: FILES.slice() },
          notices: [
            { name: 'k256', licence: 'Apache-2.0 OR MIT', text: LICENCE() },
            { name: 'sha3', licence: 'MIT OR Apache-2.0', text: LICENCE() },
            { name: 'serde', licence: 'MIT OR Apache-2.0', text: LICENCE() },
            { name: 'wasm-bindgen', licence: 'MIT OR Apache-2.0', text: LICENCE() }
          ]
        }
      }
    };
  }

  SIM.screen('set-about', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    page: 'settings',
    base: aboutBase,
    states: {
      'set-about.normal': {},
      'set-about.unanchored': { data: { shown: { about: { anchor: null } } } }
    }
  });
  function verifyData(patch) {
    return function () { return { shown: { about: patch } }; };
  }

  SIM.screen('set-verify', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'set-about',
    page: 'settings',
    base: aboutBase,
    states: {
      'set-verify.idle': {},
      'set-verify.running': { data: verifyData({ verify: { state: 'running', done: 7 } }) },
      'set-verify.pass': { data: verifyData({ verify: { state: 'pass', done: FILES.length } }) },
      'set-verify.mismatch': { data: verifyData({ verify: { state: 'mismatch', done: FILES.length, bad: ['js/ew.ui.js'] } }) },
      'set-verify.manifest-down': { data: verifyData({ verify: { state: 'manifestDown' } }) },
      'set-verify.chain-unread': { data: verifyData({ verify: { state: 'chainUnread', done: FILES.length } }) },
      'set-verify.unanchored': { data: verifyData({ anchor: null, verify: { state: 'unanchored', done: FILES.length } }) }
    },
    steps: {
      'verify-page': {
        at: ['set-verify.idle', 'set-verify.pass', 'set-verify.mismatch', 'set-verify.manifest-down', 'set-verify.chain-unread', 'set-verify.unanchored'],
        via: 'set-verify.running', wait: 2200,
        to: function (a, ctx) { return ctx.net === 'down' ? 'set-verify.chain-unread' : 'set-verify.pass'; }
      }
    }
  });

  SIM.screen('set-licences', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'set-about',
    page: 'settings',
    base: aboutBase,
    states: {
      'set-licences.normal': {},
      'set-licences.none': { data: { shown: { about: { notices: [] } } } }
    }
  });
})(window.EW, window.EW_SIM);
