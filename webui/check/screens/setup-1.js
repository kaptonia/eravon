(function (EW, SIM) {
  'use strict';
  var fake = EW.fake;
  var PICKS = [2, 7, 10];
  var SAMPLE_PIN = 'Sample26';
  var TRIES = 5;
  var RECOVERY_SAMPLE = 'Eravon recovery file (preview sample; holds no key)\n';
  fake.quickOk = SIM.env.quick !== 'none';
  fake.quickPass = SIM.env.quick !== 'miss' && SIM.env.quick !== 'nokey';
  var wrong = null;
  function blank12() { var a = []; for (var i = 0; i < 12; i++) a.push(''); return a; }
  function cut() { SIM.router.stack.length = 0; }
  function carry(ctx, more) {
    var a = {};
    ['flow', 'p', 'n', 'o'].forEach(function (k) { if (ctx.args[k] !== undefined && ctx.args[k] !== '') a[k] = ctx.args[k]; });
    Object.keys(more || {}).forEach(function (k) { if (more[k] === null || more[k] === undefined) delete a[k]; else a[k] = more[k]; });
    return a;
  }
  function fwd(a, ctx) { return carry(ctx); }
  function pendingOf(ctx) {
    return ctx.vault.pending;
  }
  function sampleAnswers(wrong) {
    var a = blank12();
    PICKS.forEach(function (i) { a[i] = fake.words[i]; });
    if (wrong) a[PICKS[1]] = fake.words[11];
    return a;
  }
  function tooSimple(p) {
    var same = true, up = true, down = true;
    for (var i = 1; i < p.length; i++) {
      var d = p.charCodeAt(i) - p.charCodeAt(i - 1);
      if (d !== 0) same = false;
      if (d !== 1) up = false;
      if (d !== -1) down = false;
    }
    return same || up || down;
  }
  function pinGood(pin) { return /^[A-Za-z0-9]{8}$/.test(pin || '') && !/^(.)\1{7}$/.test(pin); }
  function pinVerdict(a) {
    var p = a.pin || '', q = a.again || '';
    if (!/^[A-Za-z0-9]{8}$/.test(p)) return 'passcode-set.fail-shape';
    if (tooSimple(p)) return 'passcode-set.fail-simple';
    if (p !== q) { return 'passcode-set.fail-differ'; }
    return null;
  }
  function newIdentity(at) {
    return {
      at: at, via: 'new-words.busy', wait: 800, to: 'new-words',
      run: function () { },
      args: function (a, ctx) { var p = pendingOf(ctx); return carry(ctx, { flow: 'new', p: p ? p.kind : null, n: null }); }
    };
  }

  SIM.screen('start', {
    area: 'setup',
    layout: 'gate',
    page: 'vault',
    base: { vault: 'absent', unlocked: false, anchor: null, fatal: null },
    states: {
      'start': {},
      'start.loading': { auto: { step: 'refresh', after: 900 } },
      'start.lang': {},
      'start.pending': { data: function () { return { pending: { kind: 'pay', title: fake.order(0).name } }; } },
      'start.pending-agent': { as: 'start.pending', data: { pending: { kind: 'agent', title: '' } } },
      'start.missing': { data: function () { return { pending: { kind: 'order', title: fake.order(0).name } }; } },
      'start.fatal': { data: { fatal: { code: 'E_BOOT', detail: 'core did not start: sample (preview data)' } } },
      'start.storage-off': { data: { store: { writable: false, persisted: false } } },
      'start.unsupported': {},
      'start.a2hs': { data: { store: { iosTab: true, home: false } } },
      'start.other-tab': { data: { otherTab: true } },
      'start.dropped': {}
    },
    steps: {
      'NewIdentity': newIdentity(['start', 'start.pending', 'start.pending-agent', 'start.missing', 'start.a2hs', 'start.dropped']),

      'TakeOver': { at: 'start.other-tab', wait: 500, to: function () { return SIM.scene().hasKey ? 'unlock' : 'start'; } },
      'refresh': [
        { at: 'start.loading', to: 'start' },
        { at: 'start.fatal', via: 'start.loading', wait: 900, to: 'start' }
      ]
    }
  });

  SIM.screen('new-words', {
    area: 'setup',
    layout: 'gate',
    page: 'vault',
    base: { vault: 'absent', unlocked: false, anchor: null, wordsShown: false, shownWords: null },
    states: {
      'new-words': {},
      'new-words.busy': {},
      'new-words.shown': { data: { wordsShown: true, shownWords: fake.words } },
      'new-words.seen': {},
      'new-words.leave': { over: 'new-words.seen' },
      'new-words.fail-entropy': {}
    },
    steps: {
      'ShownWords': { at: ['new-words', 'new-words.seen'], to: 'new-words.shown', args: fwd },

      'HideWords': { at: 'new-words.shown', to: 'new-words.seen', args: fwd },

      'DropFresh': { at: ['new-words', 'new-words.leave'], replace: true, to: function () { cut(); return 'start'; }, args: function (a, ctx) { return carry(ctx, { flow: null }); } },
      'NewIdentity': newIdentity('new-words.fail-entropy')
    }
  });

  SIM.screen('new-check', {
    area: 'setup',
    layout: 'gate',
    page: 'vault',
    base: function () {
      return { vault: 'absent', unlocked: false, anchor: null, fresh: { picks: PICKS, bad: [] }, local: { answers: blank12() } };
    },
    states: {
      'new-check': {},
      'new-check.filled': { data: function () { return { local: { answers: sampleAnswers() } }; } },
      'new-check.busy': { data: function () { return { local: { answers: sampleAnswers() } }; } },
      'new-check.wrong': { data: function () { return { fresh: { bad: wrong || [PICKS[1]] }, local: { answers: sampleAnswers(true) } }; } }
    },
    steps: {
      'ConfirmIdentity': {
        at: ['new-check', 'new-check.filled', 'new-check.wrong'], via: 'new-check.busy', wait: 800, args: fwd,
        to: function (a) {
          var ok = (a.answers || []).length === PICKS.length && a.answers.every(function (p) { return p[1] === fake.words[p[0]]; });
          wrong = ok ? null : (a.answers || []).filter(function (p) { return p[1] !== fake.words[p[0]]; }).map(function (p) { return p[0]; });
          return ok ? 'passcode-set' : 'new-check.wrong';
        }
      },
      'CheckWord': { hit: function (a) { return a.word === fake.words[a.at]; } }
    }
  });
  function pastPin(flow) {
    if (flow === 'forgot' || flow === 'locked') return 'forgot.done';
    return flow === 'words' || flow === 'file' ? 'restore-scan.scanning' : '=backup-file';
  }
  function afterPin(flow) {
    SIM.session.quick = false;
    SIM.session.tries = undefined;
    return fake.quickOk ? 'quick-unlock' : pastPin(flow);
  }
  var PIN_AT = ['passcode-set', 'passcode-set.again', 'passcode-set.fail-shape', 'passcode-set.fail-simple', 'passcode-set.fail-differ', 'passcode-set.fail-store'];

  SIM.screen('passcode-set', {
    area: 'setup',
    layout: 'gate',
    page: 'vault',
    base: { local: { pin: '', again: '' } },
    states: {
      'passcode-set': {},
      'passcode-set.again': { data: function () { return { local: { pin: SAMPLE_PIN, again: '' } }; } },
      'passcode-set.fail-shape': { data: function () { return { local: { pin: 'abc12', again: 'abc12' } }; } },
      'passcode-set.fail-simple': { data: function () { return { local: { pin: '11111111', again: '11111111' } }; } },
      'passcode-set.fail-differ': { data: function () { return { local: { pin: SAMPLE_PIN, again: '' } }; } },
      'passcode-set.busy': { data: function () { return { local: { pin: SAMPLE_PIN, again: SAMPLE_PIN } }; } },
      'passcode-set.fail-store': { data: function () { return { local: { pin: SAMPLE_PIN, again: SAMPLE_PIN } }; } }
    },
    steps: {
      'SetPin': {
        at: PIN_AT, via: 'passcode-set.busy', wait: 1100, args: fwd,
        to: function (a) { var bad = pinVerdict(a); if (bad) return bad; cut(); return afterPin('new'); }
      },

      'RecoverWords': {
        at: PIN_AT, via: 'passcode-set.busy', wait: 1100, args: fwd,
        to: function (a, ctx) { var bad = pinVerdict(a); if (bad) return bad; cut(); return afterPin(ctx.args.flow || 'words'); }
      }
    }
  });
  SIM.screens['passcode-set'].parts = { afterPin: afterPin };
  function pastQuick(a, ctx) { cut(); return pastPin(ctx.args.flow || 'new'); }

  SIM.screen('quick-unlock', {
    area: 'setup',
    layout: 'gate',
    page: 'vault',
    states: {
      'quick-unlock': {},
      'quick-unlock.busy': {},
      'quick-unlock.done': {},
      'quick-unlock.fail': {}
    },
    steps: {
      'QuickEnable': {
        at: ['quick-unlock', 'quick-unlock.fail'], via: 'quick-unlock.busy', wait: 1300, args: fwd,
        to: function () { return fake.quickPass ? 'quick-unlock.done' : 'quick-unlock.fail'; },
        run: function () { SIM.session.quick = fake.quickPass; }
      },
      'QuickSkip': { at: ['quick-unlock', 'quick-unlock.fail'], args: fwd, to: pastQuick },
      'QuickNext': { at: 'quick-unlock.done', args: fwd, to: pastQuick }
    }
  });
  var verify = 'other';
  function inSetup(ctx) {
    var f = ctx.args.flow;
    return f === 'new' || f === 'words' || f === 'file' || (!f && !SIM.scene().hasKey);
  }
  var FILE_GOT = ['backup-file.made', 'backup-file.verify-ok', 'backup-file.verify-bad'];

  SIM.screen('backup-file', {
    area: 'setup',
    layout: 'gate',
    page: 'vault',
    base: function () {
      return { vault: 'open', unlocked: true, anchor: fake.addr.buyer, backupPeek: null, verify: null,
        backup: { at: null, name: fake.recoveryName(), orders: 0, ordersNow: 0, stale: false, why: null } };
    },
    defaults: { scene: { signed: 'backup-file.stale' } },
    states: {
      'backup-file': {},
      'backup-file.busy': {},
      'backup-file.made': { data: { backup: { at: fake.minute(0) } } },
      'backup-file.fail-write': {},
      'backup-file.stale': { data: { backup: { at: fake.minute(-48), orders: 1, ordersNow: 2, stale: true, why: 'order' } } },
      'backup-file.stale-passcode': { data: { backup: { at: fake.minute(-48), orders: 2, ordersNow: 2, stale: true, why: 'passcode' } } },
      'backup-file.stale-hand': { data: { backup: { at: fake.minute(-48), orders: 2, ordersNow: 2, stale: true, why: 'hand' } } },
      'backup-file.verify-ok': { data: function () { return { backup: { at: fake.minute(0) }, backupPeek: { created: fake.minute(0), address: fake.addr.buyer, orders: 0, name: fake.recoveryName() } }; } },
      'backup-file.verify-bad': { data: function () { return { backup: { at: fake.minute(0) }, verify: verify }; } }
    },
    steps: {
      'ExportBackup': {
        via: 'backup-file.busy', wait: 1200, to: 'backup-file.made',
        args: fwd,
        run: function (a, ctx) { SIM.save(ctx.d.backup.name, RECOVERY_SAMPLE); }
      },

      'PeekBackup': {
        at: FILE_GOT,
        to: function (a) {
          var name = String(a.name || '');
          var ok = name.indexOf('eravon-recovery-' + fake.addr.buyer.slice(0, 6)) === 0 && /\.eravon$/.test(name);
          return ok ? 'backup-file.verify-ok' : 'backup-file.verify-bad';
        },

        args: fwd, run: function (a) { verify = /\.eravon$/.test(String(a.name || '')) ? 'other' : 'shape'; }
      },

      'BackupStored': {
        at: FILE_GOT, args: fwd,
        to: function (a, ctx) {
          if (!inSetup(ctx)) return '<';
          cut();
          return pendingOf(ctx) ? 'setup-done.pending' : 'setup-done';
        }
      }
    }
  });

  /* What came back with the identity decides which sample orders there are. */
  function settled(ctx) {
    var sc = SIM.scene(), flow = ctx.args.flow, o = ctx.args.o;
    var restored = (flow === 'words' || flow === 'file') && o !== undefined;
    if (flow === 'new' || (restored && Number(o) === 0)) SIM.setScene('ready');
    else if (restored && Number(o) > 0 && sc.order === 'none') SIM.setScene('confirm');
    else if (!sc.hasKey) SIM.setScene('ready');
  }

  SIM.screen('setup-done', {
    leave: settled,
    area: 'setup',
    layout: 'gate',
    page: 'vault',
    base: function () {
      return { vault: 'open', unlocked: true, anchor: fake.addr.buyer, store: { writable: true, persisted: true },
        backup: { at: fake.minute(0), name: fake.recoveryName(), stale: false } };
    },
    states: {
      'setup-done': {},
      'setup-done.pending-ask': { as: 'setup-done.pending', data: { pending: { kind: 'login', title: '' } } },
      'setup-done.pending': { data: function () { return { pending: { kind: 'pay', title: fake.order(0).name } }; } },
      'setup-done.persist-no': { data: { store: { persisted: false } } }
    }
  });
  function wipeAsks(ctx) { return !!ctx.d.unlocked && !ctx.is('fail'); }
  function wipeLeft(ctx) { return ctx.args.left !== undefined ? Number(ctx.args.left) : TRIES; }
  function wipeWrong(a, ctx) { return wipeAsks(ctx) && !pinGood(a.pin); }

  SIM.screen('wipe', {
    area: 'setup',
    layout: 'gate',
    page: 'vault',
    base: function () { return { vault: 'open', unlocked: true, anchor: fake.addr.buyer, openOrders: 0, pinLeft: null, local: { ticked: false, pin: '' } }; },
    states: {
      'wipe': {},
      'wipe.locked': { data: { vault: 'locked', unlocked: false } },
      'wipe.stale': { data: { backup: { stale: true, why: 'order', orders: 1, ordersNow: 2 } } },
      'wipe.open-orders': { data: { openOrders: 2 } },
      'wipe.busy': { data: { local: { ticked: true, pin: SAMPLE_PIN } } },
      'wipe.done': { data: { vault: 'absent', unlocked: false, anchor: null } },
      'wipe.fail': { data: { local: { ticked: true } } }
    },
    steps: {
      'Wipe': {
        at: ['wipe', 'wipe.locked', 'wipe.stale', 'wipe.open-orders', 'wipe.fail'], via: 'wipe.busy', wait: 1200,

        to: function (a, ctx) {
          if (wipeWrong(a, ctx)) {
            if (wipeLeft(ctx) - 1 > 0) return '=' + ctx.state;
            cut(); return 'unlock.dead';
          }
          cut(); return 'wipe.done';
        },
        args: function (a, ctx) { return wipeWrong(a, ctx) && wipeLeft(ctx) - 1 > 0 ? { left: wipeLeft(ctx) - 1 } : {}; }
      },
      'NewIdentity': newIdentity('wipe.done')
    }
  });
})(window.EW, window.EW_SIM);
