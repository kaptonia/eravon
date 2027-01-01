(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake;
  var SAMPLE_PIN = 'Sample26';
  var VIEW_ONLY = 1;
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
  function pendingTarget(p) { return p.kind === 'agent' ? 'agent-make' : p.kind === 'login' || p.kind === 'prove' ? '=ask-' + p.kind : p.kind === 'order' ? 'order' : (p.kind === 'gas' ? 'fee-gate' : 'entry.opening'); }
  function keyedScenes(state) {
    var o = {};
    SIM.scenes.forEach(function (s) { if (s.hasKey) o[s.id] = state; });
    return o;
  }
  function strangeAt(words) {
    for (var i = 0; i < 12; i++) if (!/^[a-z]{3,8}$/.test(words[i] || '')) return i;
    return -1;
  }
  function sampleWords(kind) {
    var w = fake.words.slice();
    if (kind === 'strange') w[4] = 'w4ve';
    if (kind === 'invalid') w[11] = fake.words[3];
    return w;
  }

  SIM.screen('restore', {
    area: 'setup',
    layout: 'gate',
    page: 'vault',
    defaults: { scene: keyedScenes('restore.has-identity') },
    states: {
      'restore': { data: { vault: 'absent', unlocked: false, anchor: null } },
      'restore.has-identity': { data: function () { return { vault: 'open', unlocked: true, anchor: fake.addr.buyer }; } },
      'restore.merged': { data: function () { return { vault: 'open', unlocked: true, anchor: fake.addr.buyer }; } }
    }
  });
  var bad = 4;
  var WORDS_AT = ['restore-words', 'restore-words.full', 'restore-words.fail-strange', 'restore-words.fail-invalid', 'restore-words.fail-other-identity'];

  SIM.screen('restore-words', {
    area: 'setup',
    layout: 'gate',
    page: 'vault',
    base: function () { return { badWord: bad, local: { words: blank12() } }; },
    states: {
      'restore-words': {},
      'restore-words.full': { data: function () { return { local: { words: sampleWords() } }; } },
      'restore-words.fail-strange': { data: function () { return { local: { words: sampleWords('strange') } }; } },
      'restore-words.fail-invalid': { data: function () { return { local: { words: sampleWords('invalid') } }; } },
      'restore-words.busy': { data: function () { return { local: { words: sampleWords() } }; } },
      'restore-words.fail-other-identity': { data: function () { return { vault: 'locked', unlocked: false, anchor: fake.addr.buyer, local: { words: fake.wordsAlt.slice() } }; } }
    },
    steps: {
      'RecoverWords': {
        at: WORDS_AT, via: 'restore-words.busy', wait: 900,
        to: function (a, ctx) {
          var w = a.words || [];
          bad = strangeAt(w);
          if (bad >= 0) return 'restore-words.fail-strange';
          var s = w.join(' ');
          var mine = s === fake.words.join(' ');
          if (!mine && s !== fake.wordsAlt.join(' ')) return 'restore-words.fail-invalid';
          if (ctx.args.flow === 'forgot' && !mine) return 'restore-words.fail-other-identity';
          return 'passcode-set';
        },
        args: function (a, ctx) { return carry(ctx, { flow: ctx.args.flow || 'words' }); }
      }
    }
  });
  function sampleFile() { return fake.recoveryName(); }
  function fileData(name, pw) {
    return function () { return { local: { file: name || sampleFile(), pw: pw === undefined ? SAMPLE_PIN : pw } }; };
  }

  SIM.screen('restore-file', {
    area: 'setup',
    layout: 'gate',
    page: 'vault',
    base: { backupPeek: null, local: { file: null, pw: '' } },
    states: {
      'restore-file': {},
      'restore-file.picked': { data: fileData(null, '') },
      'restore-file.busy': { data: fileData() },
      'restore-file.opened': { data: function () {
          var d = fileData()();
          d.backupPeek = { created: fake.minute(-72), address: fake.addr.buyer, orders: 2, name: d.local.file };
          return d;
        } },
      'restore-file.fail-password': { data: fileData(null, '') },
      'restore-file.fail-not-ours': { data: fileData('notes-2026.txt') },
      'restore-file.fail-app-backup': { data: fileData('eravon-backup-2026-12-28') },
      'restore-file.fail-newer': { data: fileData() },
      'restore-file.fail-shape': { data: fileData() },
      'restore-file.fail-other-identity': { data: fileData('eravon-recovery-0x0000-2026-11-02.eravon') }
    },
    steps: {
      'PickBackup': {
        to: function (a, ctx) { return 'restore-file.picked'; },
        args: fwd
      },

      'PeekBackup': {
        at: ['restore-file', 'restore-file.picked', 'restore-file.fail-password', 'restore-file.fail-not-ours', 'restore-file.fail-app-backup', 'restore-file.fail-newer', 'restore-file.fail-shape', 'restore-file.fail-other-identity'],
        via: 'restore-file.busy', wait: 900, args: fwd,
        to: function (a, ctx) {
          var name = String(a.file || ''), flow = ctx.args.flow;
          if (name.indexOf('eravon-backup') === 0) return 'restore-file.fail-app-backup';
          if (!/\.eravon$/.test(name)) return 'restore-file.fail-not-ours';
          if (name.indexOf('newer') >= 0) return 'restore-file.fail-newer';
          if (name.indexOf('broken') >= 0) return 'restore-file.fail-shape';
          if (!/^[A-Za-z0-9]{8}$/.test(a.password || '')) { return 'restore-file.fail-password'; }
          if ((flow === 'locked' || flow === 'merge') && name.indexOf(fake.addr.buyer.slice(0, 6)) < 0) return 'restore-file.fail-other-identity';
          return 'restore-file.opened';
        }
      },

      'RestoreBackup': {
        at: 'restore-file.opened', via: 'restore-file.busy', wait: 1100,
        to: function (a, ctx) {
          var flow = ctx.args.flow;
          cut();
          if (flow === 'merge') return 'restore.merged';
          return SIM.screens['passcode-set'].parts.afterPin(flow === 'locked' ? 'locked' : 'file');
        },
        args: function (a, ctx) { return carry(ctx, { flow: ctx.args.flow || 'file', n: ctx.d.backupPeek ? ctx.d.backupPeek.orders : null }); }
      }
    }
  });
  function scanOf(kind) {
    var by = {
      scanning: ['agreed', 'reading', 'reading'], done: ['agreed', 'agreed', 'agreed'], none: ['agreed', 'agreed', 'agreed'],
      partial: ['agreed', 'failed', 'agreed'], single: ['agreed', 'single', 'agreed'], fail: ['failed', 'failed', 'failed']
    }[kind];
    var per = kind === 'none' ? [0, 0, 0] : [2, 1, 0];
    var found = 0;
    var chains = fake.chains.map(function (c, i) {
      var n = by[i] === 'agreed' ? per[i] : 0;
      found += n;
      return { chainId: c.chainId, name: c.name, state: by[i], found: n, from: ['index', 'nodes', 'nodes'][i] };
    });
    return { state: kind, chains: chains, found: found, viewOnly: (kind === 'done' || kind === 'partial' || kind === 'single') ? VIEW_ONLY : 0, receipts: null };
  }
  function scanState(kind, receipts) {
    return function () {
      var s = scanOf(kind);
      if (receipts) s.receipts = { state: receipts, site: EW.siteName(), got: 0 };
      return { scan: s };
    };
  }
  function walkChains(ctx) {
    var chains = ctx.d.scan.chains;
    if (ctx.net !== 'ok') return;
    chains.forEach(function (c) { c.state = 'reading'; c.found = 0; });
    [[500, 0, 2], [1050, 1, 1]].forEach(function (x) {
      SIM.later(x[0], function () { chains[x[1]].state = 'agreed'; chains[x[1]].found = x[2]; });
    });
  }
  function scanLands(a, ctx) {
    if (ctx.net === 'down') return 'restore-scan.fail';
    if (ctx.net === 'partial') return 'restore-scan.partial';
    return (ctx.args.flow === 'words' && EW.site.own.api.orders) ? 'restore-scan.receipts' : 'restore-scan.done';
  }

  SIM.screen('restore-scan', {
    area: 'setup',
    layout: 'gate',
    page: 'vault',
    base: function () { return { vault: 'open', unlocked: true, anchor: fake.addr.buyer }; },
    states: {
      'restore-scan.scanning': { data: scanState('scanning'), walk: walkChains, auto: { step: 'ScanOrders', after: 1600 } },
      'restore-scan.done': { data: scanState('done') },
      'restore-scan.none': { data: scanState('none') },
      'restore-scan.partial': { data: scanState('partial') },
      'restore-scan.single': { data: scanState('single') },
      'restore-scan.fail': { data: scanState('fail') },
      'restore-scan.receipts': { data: scanState('done', 'asking'), auto: { step: 'FetchReceipts', after: 1500 } },
      'restore-scan.receipts-fail': { data: scanState('done', 'fail') }
    },
    steps: {
      'ScanOrders': [
        { at: 'restore-scan.scanning', to: scanLands, args: fwd },
        { at: ['restore-scan.partial', 'restore-scan.single', 'restore-scan.fail'], via: 'restore-scan.scanning', wait: 1600, to: scanLands, args: fwd }
      ],
      'FetchReceipts': [
        { at: 'restore-scan.receipts', to: 'restore-scan.receipts-fail', args: fwd },
        { at: 'restore-scan.receipts-fail', via: 'restore-scan.receipts', wait: 1500, to: 'restore-scan.receipts-fail', args: fwd }
      ]
    }
  });
  function pinGood(pin) { return /^[A-Za-z0-9]{8}$/.test(pin || '') && !/^(.)\1{7}$/.test(pin); }
  function triesNow(ctx) { return ctx.d.triesLeft; }
  function triesKept() { var n = SIM.session.tries; return n === undefined ? 5 : n; }
  function quickOn() { return !!SIM.session.quick && fake.quickOk && triesKept() > 0; }
  var PIN_TRY = ['unlock', 'unlock.wrong', 'unlock.last', 'unlock.pending', 'unlock.quick-fail', 'unlock.quick-gone'];

  SIM.screen('unlock', {
    area: 'setup',
    layout: 'gate',
    page: 'vault',
    base: function () { return { vault: 'locked', unlocked: false, anchor: fake.addr.buyer, triesLeft: triesKept(), damaged: null, local: { pin: '' } }; },
    defaults: { get scene() { return triesKept() <= 0 ? keyedScenes('unlock.dead') : (quickOn() ? keyedScenes('unlock.quick') : null); } },
    states: {
      'unlock.quick': {},
      'unlock.quick-busy': {},
      'unlock.quick-fail': {},
      'unlock.quick-gone': {},
      'unlock': {},
      'unlock.busy': { data: { local: { pin: SAMPLE_PIN } } },
      'unlock.wrong': { data: { triesLeft: 3 } },
      'unlock.last': { data: { triesLeft: 1 } },
      'unlock.pending-agent': { as: 'unlock.pending', data: { pending: { kind: 'agent', title: '' } } },
      'unlock.pending': { data: function () { return { pending: { kind: 'pay', title: fake.order(0).name } }; } },
      'unlock.dead': { data: { vault: 'locked-out', triesLeft: 0 } },
      'unlock.reseal': {},
      'unlock.damaged': { data: function () { return { vault: 'damaged', damaged: { code: 'KEYBOX_SHAPE', detail: 'key store: sample (preview data)', next: t('WSetupDamaged') } }; } }
    },
    steps: {
      'Unlock': {
        at: PIN_TRY, via: 'unlock.busy', wait: 700,
        to: function (a, ctx) {
          if (pinGood(a.pin)) { var p = pendingOf(ctx); SIM.session.tries = undefined; cut(); return p ? pendingTarget(p) : 'home'; }
          var left = triesNow(ctx) - 1;
          SIM.session.tries = Math.max(0, left);
          return left <= 0 ? 'unlock.dead' : (left === 1 ? 'unlock.last' : 'unlock.wrong');
        },

        args: function (a, ctx) {
          if (pinGood(a.pin)) return {};
          var p = pendingOf(ctx), o = { left: Math.max(0, triesNow(ctx) - 1) };
          if (p) o.p = p.kind;
          return o;
        }
      },

      'QuickUnlock': {
        at: PIN_TRY.concat('unlock.quick'), via: 'unlock.quick-busy', wait: 1000,
        to: function (a, ctx) { if (!fake.quickPass) return 'unlock.quick-fail'; var p = pendingOf(ctx); cut(); return p ? pendingTarget(p) : 'home'; },
        args: function (a, ctx) { if (fake.quickPass) return {}; var o = carry(ctx); if (ctx.args.left !== undefined) o.left = ctx.args.left; return o; }
      },
      'UsePin': { at: 'unlock.quick', to: '=unlock', args: fwd },
      'Reseal': {
        at: 'unlock.reseal', via: 'unlock.busy', wait: 900,
        to: function (a) { if (!pinGood(a.pin)) return 'unlock.wrong'; cut(); return 'home'; },
        args: function (a) { return pinGood(a.pin) ? {} : { left: 4 }; }
      }
    }
  });

  SIM.screen('forgot', {
    area: 'setup',
    layout: 'gate',
    page: 'vault',
    base: function () { return { vault: 'locked', unlocked: false, anchor: fake.addr.buyer }; },
    states: {
      'forgot': {},
      'forgot.done': { data: { vault: 'open', unlocked: true } }
    }
  });
})(window.EW, window.EW_SIM);
