(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  function carry(ctx, more) {
    var a = {};
    ['flow', 'p', 'n', 'o'].forEach(function (k) { if (ctx.args[k] !== undefined && ctx.args[k] !== '') a[k] = ctx.args[k]; });
    Object.keys(more || {}).forEach(function (k) { if (more[k] === null || more[k] === undefined) delete a[k]; else a[k] = more[k]; });
    return a;
  }
  function pendingOf(ctx) {
    return ctx.vault.pending || null;
  }
  var pendingLine = EW.parts.pendingLine;
  function full(words) { return words.length === 12 && words.every(function (w) { return !!(w || '').trim(); }); }
  function otherIdentityBar(ctx, locked) {
    return ui.banner({
      tone: 'bad', head: t('WSetupOtherIdentity', ui.short(ctx.d.anchor)),
      keys: [ui.key({ small: true, danger: true, label: t('WSetupWipeTitle'), go: locked ? 'wipe.locked' : 'set-wipe' })]
    });
  }
  function recoverRows(ctx, lastTitle) {
    return ui.group({ rows: [
      ui.row({ icon: 'key', title: t('WSetupForgotWords'), go: 'restore-words', goArgs: carry(ctx, { flow: 'forgot' }) }),
      ui.row({ icon: 'file', title: t('WSetupForgotFile'), go: '=restore-file', goArgs: carry(ctx, { flow: 'locked' }) }),
      ui.row({ icon: 'trash', title: lastTitle, danger: true, go: 'wipe.locked' })
    ] });
  }

  EW.screen('restore', {
    area: 'setup',
    layout: 'gate',
    title: 'PinRecoverTitle',
    states: {
      'restore': {},
      'restore.has-identity': {},
      'restore.merged': { title: null }
    },
    render: function (ctx) {
      var v = ctx.d;
      if (ctx.is('merged')) {
        return [
          ui.result({ tone: 'ok', head: t('WSetupMerged', v.merged) }),
          ui.dock({ keys: [ui.key({ kind: 'main', label: t('WizFinish'), clear: true, go: 'settings' })] })
        ];
      }
      if (ctx.is('has-identity')) {
        return [
          ui.lead(t('WSetupHasIdentity', ui.short(v.anchor))),
          ui.group({ rows: [
            ui.row({ icon: 'file', title: t('WSetupMergeFiles'), go: '=restore-file', goArgs: carry(ctx, { flow: 'merge' }) }),

            ui.row({ icon: 'trash', title: t('WSetupSwitchIdentity'), danger: true, go: 'set-wipe' })
          ] }),
          ui.dock({ keys: [ui.key({ label: t('CfBack'), back: true })] })
        ];
      }
      return [
        pendingLine(ctx),
        ui.lead(t('WSetupStartRestoreSub')),
        ui.group({ rows: [
          ui.row({ icon: 'key', title: t('IdTabWords'), sub: t('WSetupRestoreWordsSub'), go: 'restore-words', goArgs: carry(ctx, { flow: 'words' }) }),
          ui.row({ icon: 'file', title: t('WSetupRecoveryFile'), sub: t('WSetupRestoreFileSub'), go: '=restore-file', goArgs: carry(ctx, { flow: 'file' }) })
        ] }),
        ui.dock({ keys: [ui.key({ label: t('CfBack'), back: true })] })
      ];
    }
  });

  EW.screen('restore-words', {
    area: 'setup',
    layout: 'gate',
    title: 'IdTabWords',
    local: function () { return { local: { words: ['', '', '', '', '', '', '', '', '', '', '', ''] } }; },
    states: {
      'restore-words': {},
      'restore-words.full': {},
      'restore-words.fail-strange': {},
      'restore-words.fail-invalid': {},
      'restore-words.busy': {},
      'restore-words.fail-other-identity': {}
    },
    render: function (ctx) {
      var L = ctx.d.local, busy = ctx.is('busy');
      var forgot = ctx.args.flow === 'forgot' || ctx.is('fail-other-identity');
      var odd = ctx.is('fail-strange') && ctx.d.badWord !== null ? ctx.d.badWord : -1;
      var fail = null;
      if (odd >= 0) fail = ui.banner({ tone: 'bad', head: t('WordsNotInList', odd + 1) });
      else if (ctx.is('fail-invalid')) fail = ui.banner({ tone: 'bad', head: ctx.tn('PhoneFaultWhatPhraseInvalid', 'FaultWhatPhraseInvalid'), next: t('FaultNextPhraseInvalid') });
      else if (ctx.is('fail-other-identity')) fail = otherIdentityBar(ctx, true);
      var go = ui.key({
        kind: 'main', label: t('WSetupContinue'), step: 'RecoverWords', busy: busy,
        args: function () { return { words: L.words }; }
      });

      if (!busy) go.disabled = !full(L.words);
      return [
        pendingLine(ctx),
        forgot ? ui.lead(t('WSetupForgotWords')) : null,

        fail || ui.banner({ tone: 'warn', head: t('WSetupOnlyEravon') }),
        ui.words({ input: true, values: L.words, bad: odd >= 0 ? [odd] : null, disabled: busy, oninput: function (vals) { L.words = vals; if (!busy) go.disabled = !full(vals); } }),

        ui.box({ gap: 2 },
          fail ? ui.hint(t('WSetupOnlyEravon'), { icon: 'warn' }) : null,
          forgot ? null : ui.hint(t('WSetupAppWordsToo'), { icon: 'info' }),
          forgot ? null : ui.hint(t('WSetupWordsOnlyOpened'), { icon: 'info' })),
        ui.dock({ keys: [ui.key({ label: t('WizPrev'), back: true, disabled: busy, quiet: true }), go] })
      ];
    }
  });

  EW.screen('restore-file', {
    area: 'setup',
    layout: 'gate',
    title: 'WSetupRecoveryFile',
    local: { local: { file: null, pw: '' } },
    arrive: function (d, state, was) { if (was && was !== state && state === 'restore-file.fail-password') d.local.pw = ''; },
    states: {
      'restore-file': {},
      'restore-file.picked': {},
      'restore-file.busy': {},
      'restore-file.opened': {},
      'restore-file.fail-password': {},
      'restore-file.fail-not-ours': {},
      'restore-file.fail-app-backup': {},
      'restore-file.fail-newer': {},
      'restore-file.fail-shape': {},
      'restore-file.fail-other-identity': {}
    },
    render: function (ctx) {
      var v = ctx.d, L = v.local, busy = ctx.is('busy'), opened = ctx.is('opened') && !!v.backupPeek;
      var flow = ctx.args.flow || 'file';
      var bar = null;
      if (ctx.is('fail-not-ours')) bar = ui.banner({ tone: 'bad', head: t('WSetupNotOurs') });
      else if (ctx.is('fail-app-backup')) bar = ui.banner({ tone: 'bad', head: t('WSetupAppBackup'), keys: [ui.key({ small: true, label: t('IdTabWords'), go: 'restore-words', goArgs: carry(ctx, { flow: flow === 'locked' ? 'forgot' : 'words' }) })] });
      else if (ctx.is('fail-newer')) bar = ui.banner({ tone: 'bad', head: t('WSetupFileTooNew') });
      else if (ctx.is('fail-shape')) bar = ui.banner({ tone: 'bad', head: t('WSetupFileShape') });
      else if (ctx.is('fail-other-identity')) bar = otherIdentityBar(ctx, flow !== 'merge');

      var main;
      if (opened) {
        main = ui.key({ kind: 'main', label: t('PinRecoverTitle'), step: 'RestoreBackup', args: { how: flow === 'file' ? 'first' : flow } });
      } else {
        main = ui.key({
          kind: 'main', label: t('WSetupContinue'), step: 'PeekBackup', busy: busy,
          args: function () { return { file: L.file, password: L.pw }; }
        });

        if (!busy) main.disabled = !(L.file && L.pw);
      }
      return [
        pendingLine(ctx),
        bar,
        ui.file({ label: t('WSetupRecoveryFile'), name: L.file, accept: '.eravon', onpick: function (f) { L.file = f.name; }, step: 'PickBackup' }),
        opened

          ? ui.kvs([
            [t('IdAddress'), ui.addr(v.backupPeek.address, { copy: false }), { stack: true }],
            [t('WSetupOpenedAt'), v.backupPeek.created],
            [t('NavOrders'), v.backupPeek.orders]
          ])
          : ui.card({ body: ui.field({ label: t('IdPin'), type: 'password', eye: !busy, max: 8, autocomplete: 'off', value: L.pw, disabled: busy,
            error: ctx.is('fail-password') ? t('WSetupFilePwWrong') : null,
            oninput: function (x) { L.pw = x; if (!busy) main.disabled = !(L.file && x); } }) }),
        ui.dock({ keys: [ui.key({ label: t('WizPrev'), back: true, disabled: busy, quiet: true }), main] })
      ];
    }
  });

  EW.screen('restore-scan', {
    area: 'setup',
    layout: 'gate',
    title: 'WSetupScanTitle',
    states: {
      'restore-scan.scanning': {},
      'restore-scan.done': {},
      'restore-scan.none': {},
      'restore-scan.partial': {},
      'restore-scan.single': {},
      'restore-scan.fail': {},
      'restore-scan.receipts': {},
      'restore-scan.receipts-fail': {}
    },
    render: function (ctx) {
      var s = ctx.d.scan, r = s.receipts;

      var viewOnly = s.viewOnly;
      var reading = s.state === 'scanning';
      var asking = !!r && r.state === 'asking';
      var failed = s.chains.filter(function (c) { return c.state === 'failed'; });
      var single = s.chains.filter(function (c) { return c.state === 'single'; })[0];
      function retry() { return ui.key({ small: true, label: t('FlowRetry'), step: 'ScanOrders' }); }
      /* Who said that there are none: a log index alone, or several nodes. Nothing is said where the core does not tell. */
      function from(c) { return c.from === 'index' ? t('WSetupScanIndex') : c.from === 'nodes' ? t('SyncAgreed') : null; }
      var bar = null;
      if (s.state === 'fail') bar = ui.banner({ tone: 'bad', head: t('SyncReadFail'), next: t('SyncNextTransport'), keys: [retry()] });
      else if (single) bar = ui.banner({ tone: 'bad', head: t('WSetupScanSingle'), keys: [retry(), ui.key({ small: true, label: t('NavSettings'), go: 'set-network' })] });
      else if (failed.length) bar = ui.banner({ tone: 'warn', head: t('WSetupScanPartial', failed[0].name), keys: [retry()] });
      else if (r && r.state === 'fail') bar = ui.banner({ tone: 'note', head: t('WSetupReceiptsFail'), keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'FetchReceipts' })] });

      var chains = ui.list(s.chains.map(function (c) {
        var agreed = c.state === 'agreed', wait = c.state === 'reading';

        return ui.row({ title: c.name, sub: agreed ? (s.state === 'none' ? from(c) : t('WSetupScanFound', c.found)) : t(wait ? 'SyncSyncing' : 'SyncReadFail'),
          trail: wait ? ui.spinner(18) : (agreed ? ui.text(EW.icon('check'), { tag: 'span', tone: 'ok' }) : ui.text(EW.icon('alert'), { tag: 'span', tone: c.state === 'single' ? 'warn' : 'bad' })) });
      }));

      var sum = null;
      if (reading) sum = ui.lead(t('WSetupScanLead'));
      else if (s.state !== 'fail') {
        var head = s.found > 0 ? t('WSetupScanFound', s.found) : t('OrdersNone'), sub = viewOnly > 0 ? t('WSetupScanViewOnly', viewOnly) : null;
        sum = failed.length || single ? ui.hero({ center: true, title: head, lines: sub ? [sub] : null }) : ui.result({ tone: 'ok', head: head, sub: sub });
      }

      var busy = reading || asking;
      var next = ui.key({
        kind: (bar && s.state !== 'done') ? 'plain' : 'main', label: t('WSetupContinue'),
        clear: true, go: '=backup-file', goArgs: carry(ctx, { flow: ctx.args.flow || 'file', n: Math.max(0, s.found - viewOnly), o: s.found }),
        disabled: busy, why: t('WSetupScanLead'), whyElsewhere: true
      });
      return [
        pendingLine(ctx),
        bar,
        sum,
        chains,
        viewOnly > 0 && !reading && !asking && ctx.args.flow === 'words' ? ui.hint(t('WSetupScanNeedFile'), { icon: 'info' }) : null,
        ui.dock({ note: asking ? ui.live(t('WSetupReceiptsAsking', r.site)) : null, keys: [next] })
      ];
    }
  });

  EW.screen('unlock', {
    local: { local: { pin: '' } },
    area: 'setup',
    layout: 'gate',
    states: {
      'unlock.quick': {},
      'unlock.quick-busy': {},
      'unlock.quick-fail': {},
      'unlock.quick-gone': {},
      'unlock': {},
      'unlock.busy': {},
      'unlock.wrong': {},
      'unlock.last': {},
      'unlock.pending': {},
      'unlock.dead': {},
      'unlock.reseal': {},
      'unlock.damaged': {}
    },
    render: function (ctx) {
      var v = ctx.d, L = v.local, busy = ctx.is('busy'), left = v.triesLeft, p = pendingOf(ctx);
      if (ctx.is('dead')) {
        return [
          ui.intro({ icon: 'lock', title: t('PinLockedTitle'), sub: [t('GateLockedFive'), EW.h('br'), t('FaultNextLockedOut')] }),
          recoverRows(ctx, t('WSetupWipeTitle'))
        ];
      }
      if (ctx.is('damaged')) {
        return [
          ui.intro({ icon: 'alert', title: t('VaultDamagedTitle'), sub: v.damaged.next }),
          ui.card({ body: ui.fold({ summary: t('U3RawError'), body: v.damaged.code + '\n' + v.damaged.detail }) }),
          ui.dock({ keys: [ui.key({ danger: true, label: t('WSetupWipeTitle'), go: 'wipe.locked' })] })
        ];
      }
      var step = ctx.is('reseal') ? 'Reseal' : 'Unlock';
      function send(x) { if (!busy && x.length >= 8) { L.pin = x; ctx.step(step, { pin: x }); } }
      var wrong = ctx.is('wrong', 'last');
      var asking = ctx.is('quick-busy'), quick = ctx.is('quick') || asking, missed = ctx.is('quick-fail'), on = ctx.vault.quick === 'on' && left > 0;
      var body;
      if (quick) {
        body = [
          ui.key({ kind: 'main', wide: true, icon: 'face', label: t('WSetupQuickTitle'), step: 'QuickUnlock', busy: asking }),
          asking ? ui.live(t('WSetupQuickAsking')) : ui.link({ label: t('WSetupQuickUsePin'), step: 'UsePin' })
        ];
      } else {
        body = [
          missed || ctx.is('quick-gone') ? ui.text(t(missed ? 'WSetupQuickMissed' : 'WSetupQuickGone'), { size: 'sub', tone: 'bad', center: true }) : null,

          ui.field({ aria: t('IdPin'), type: 'password', eye: true, max: 8, autocomplete: 'current-password', value: busy ? L.pin : '', disabled: busy,
            error: wrong ? t('PinWrongLeft', left) : null, oninput: send, onenter: send }),
          ctx.is('last') ? ui.text(t('FaultNextPinWrong'), { size: 'sub', tone: 'dim', center: true }) : null,

          busy ? ui.busy(t('VaultBusy')) : (on ? ui.link({ label: missed ? t('WSetupQuickAgain') : t('WSetupQuickTitle'), step: 'QuickUnlock' }) : null)
        ];
      }
      return [
        ctx.is('reseal') ? ui.banner({ tone: 'note', head: t('WSetupKdfWhat'), next: t('WSetupKdfNext') }) : null,
        ui.intro({ icon: 'lock', title: t(quick ? 'WSetupUnlockTitle' : 'PinGateTitle'), sub: p ? t('WSetupUnlockThen', p.title) : null, body: ui.box({ gap: 4, align: 'center', pad: true }, body) }),

        ui.dock({ below: ui.box({ dir: 'row', justify: 'middle' }, ui.link({ label: t('PinForgot'), go: 'forgot', goArgs: carry(ctx, { p: p ? p.kind : null }), disabled: busy || asking, why: t('VaultBusy') })) })
      ];
    }
  });

  EW.screen('forgot', {
    area: 'setup',
    layout: 'gate',
    title: 'PinRecoverTitle',
    states: {
      'forgot': {},
      'forgot.done': { title: null }
    },
    render: function (ctx) {
      if (ctx.is('done')) {
        return [
          ui.result({ tone: 'ok', head: t('SaidRecovered') }),

          ui.dock({ keys: [ui.key({ kind: 'main', label: t('WizFinish'), clear: true, go: 'backup-file.stale-passcode' })] })
        ];
      }
      return [
        ui.lead(t('WSetupStartRestoreSub')),
        recoverRows(ctx, t('WSetupForgotNeither')),
        ui.dock({ keys: [ui.key({ label: t('CfBack'), back: true })] })
      ];
    }
  });
})(window.EW);
