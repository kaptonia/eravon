(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  function red(text) { return ui.text(text, { tag: 'span', tone: 'bad' }); }
  function fileCard(ctx) {
    return ui.doc({ name: ctx.vault.backup.name || '', sub: t('WSetRecoveryLead'), icon: 'lock' });
  }
  /* A passcode that was wrong, or has been used, does not stay in its box. */
  function forget(d, state, was) { if (was && was !== state) d.pin = ''; }
  function pinCard(ctx, holder, busy) {
    return ui.card({ body: ui.field({ label: t('IdPin'), type: 'password', eye: !busy, value: holder.pin, disabled: busy, autocomplete: 'current-password',
      error: ctx.is('wrong') ? t('PinWrongLeft', ctx.vault.triesLeft) : null, oninput: function (v) { holder.pin = v; } }) });
  }

  EW.screen('set-security', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    title: 'PhoneSecSecurity',
    local: { quickAskPin: false, quickPin: '', quickWrong: false, quickAsking: false, quickMissed: null },
    states: {
      'set-security.normal': {}
    },
    render: function (ctx) {
      var v = ctx.vault;
      var mins = Math.round(v.autoLockSecs / 60);
      return [

        ui.group({ title: t('WSetUnlockGroup'), rows: [quickRow(ctx), ui.row({ icon: 'key', title: t('ChangePinTitle'), go: 'set-passcode.idle' })] }),
        quickPin(ctx),
        ui.hint(t('WSetQuickOnly')),

        ui.group({
          rows: [
            ui.toggle({ icon: 'lock', title: t('IdAutoLock'), sub: t('WSetLockOnClose'), on: !!v.autoLock, step: 'SetAutoLock' }),
            v.autoLock ? ui.row({ icon: 'clock', title: t('IdIdleFor'), trail: ui.select({ small: true, aria: t('IdIdleFor'), value: String(mins), step: 'SetAutoLock', name: 'mins',
              options: [1, 5, 15, 30, 60].map(function (m) { return { id: String(m), label: t('MinutesN', m) }; }) }) }) : null
          ]
        }),
        ui.group({
          rows: [
            ui.row({ icon: 'eye', title: t('IdWordsTitle'), go: 'set-words.ask' }),
            ui.row({ icon: 'download', title: t('WSetRecoveryGet'), go: 'set-recovery.ask' }),
            ui.row({ icon: 'external', title: t('WSetMoveApp'), go: 'set-move-app' })
          ]
        })
      ];
    }
  });
  function quickPin(ctx) {
    var d = ctx.d;
    if (!d.quickAskPin) return null;
    var go = function () {
      var pin = d.quickPin;
      d.quickAskPin = d.quickWrong = false; d.quickPin = ''; d.quickAsking = true;
      ctx.redraw();
      ctx.step('SetQuick', { on: true, pin: pin }).then(function (a) {
        var wrong = a.why === 'pin';
        EW.host.put('set-security', { quickAsking: false, quickAskPin: wrong, quickWrong: wrong, quickMissed: a.ok || wrong ? null : a.why || 'missed' });
      });
    };
    return ui.card({ body: [
      ui.field({ label: t('IdPin'), type: 'password', eye: true, max: 8, value: d.quickPin, autocomplete: 'current-password', help: t('WSetQuickPin'),
        error: d.quickWrong ? t('PinWrongLeft', ctx.vault.triesLeft) : null, oninput: function (v) { d.quickPin = v; }, onenter: go }),
      ui.foot({ keys: [
        ui.key({ label: t('CfBack'), onclick: function () { d.quickAskPin = d.quickWrong = false; d.quickPin = ''; ctx.redraw(); } }),
        ui.key({ kind: 'main', label: t('WSetQuickDo'), onclick: go })
      ] })
    ] });
  }
  function quickRow(ctx) {
    var d = ctx.d, title = t('WSetQuick');
    if (ctx.vault.quick === 'none') return ui.toggle({ icon: 'face', title: title, on: false, disabled: true, why: t(EW.host.lacks('quick-unlock') ? 'WNotOpen' : 'WSetQuickNone') });
    if (d.quickAsking) return ui.toggle({ icon: 'face', title: title, sub: t('WSetQuickAsking'), on: false, busy: true, onchange: function () {} });
    var on = ctx.vault.quick === 'on';
    var row = ui.toggle({ icon: 'face', title: title, sub: d.quickMissed ? red(t(d.quickMissed === 'no-seal' ? 'WSetQuickNone' : 'WSetQuickMissed')) : t('WSetQuickHere'), on: on, onchange: function () {
      sw.setAttribute('aria-checked', String(on)); EW.motion.was('switch:' + title, on);
      if (!on) { d.quickAskPin = !d.quickAskPin; d.quickMissed = null; d.quickWrong = false; ctx.redraw(); return; }
      EW.menu(sw, [{ icon: 'trash', label: t('WSetQuickOff'), danger: true, onclick: function () { ctx.step('DropQuick'); } }], { title: t('WSetQuickOffSay') });
    } });
    var sw = row.querySelector('[role="switch"]');
    sw.setAttribute('aria-label', title);
    return row;
  }

  EW.screen('set-passcode', {
    area: 'settings',
    layout: 'sheet',
    tab: 'settings',
    over: 'set-security.normal',
    back: 'set-security',
    title: 'ChangePinTitle',
    local: function () { return { pin: { old: '', next: '', again: '' } }; },
    arrive: function (d, state, was) { if (was && was !== state && !/busy$/.test(state)) d.pin = { old: '', next: '', again: '' }; },
    states: {
      'set-passcode.idle': {},
      'set-passcode.wrong': {},
      'set-passcode.simple': {},
      'set-passcode.mismatch': {},
      'set-passcode.busy': { locked: true },
      'set-passcode.redownload': { locked: true }
    },
    render: function (ctx) {
      var p = ctx.d.pin, busy = ctx.is('busy');
      if (ctx.is('redownload')) {
        return [
          ui.banner({ tone: 'ok', head: t('WSetPinChanged') }),
          fileCard(ctx),
          ui.foot({ keys: [ui.key({ kind: 'main', icon: 'download', label: t('WSetRecoveryGet'), step: 'recovery-download' })] })
        ];
      }
      return [
        ui.field({ label: t('PinOld'), type: 'password', eye: !busy, value: p.old, disabled: busy, autocomplete: 'current-password',
          error: ctx.is('wrong') ? t('PinWrongLeft', ctx.vault.triesLeft) : null, oninput: function (v) { p.old = v; } }),
        ui.field({ label: t('SetNewPasscode'), type: 'password', eye: !busy, value: p.next, disabled: busy, max: 8, autocomplete: 'new-password',
          help: t('PinRules'), error: ctx.is('simple') ? t('PinTooSimple') : null, oninput: function (v) { p.next = v; } }),
        ui.field({ label: t('PinAgain'), type: 'password', eye: !busy, value: p.again, disabled: busy, max: 8, autocomplete: 'new-password',
          error: ctx.is('mismatch') ? t('FaultWhatPinsDiffer') : null, oninput: function (v) { p.again = v; } }),
        ui.foot({ keys: [
          ui.key({ label: t('CfBack'), back: true, disabled: busy, quiet: true }),
          ui.key({ kind: 'main', label: t('ChangePinTitle'), step: 'ChangePin', busy: busy, args: function () { return { old: p.old, next: p.next, again: p.again }; } })
        ] })
      ];
    }
  });
  function holdWords(words) {
    var hidden = ui.words({ words: words, hidden: true });
    var shown = ui.words({ words: words });
    var slot = ui.box({ gap: 0 }, hidden);
    var key = ui.key({ kind: 'main', icon: 'eye', label: t('WSetWordsHold'), onclick: function () {  } });
    function show(on) {
      var want = on ? shown : hidden;
      if (slot.firstChild !== want) slot.replaceChild(want, slot.firstChild);
    }
    key.addEventListener('pointerdown', function () { show(true); });
    ['pointerup', 'pointerleave', 'pointercancel', 'blur'].forEach(function (ev) { key.addEventListener(ev, function () { show(false); }); });
    key.addEventListener('keydown', function (ev) { if (ev.key === ' ' || ev.key === 'Enter') show(true); });
    key.addEventListener('keyup', function () { show(false); });
    key.addEventListener('contextmenu', function (ev) { ev.preventDefault(); });
    return { board: slot, key: key };
  }

  EW.screen('set-words', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'set-security',
    title: 'IdWordsTitle',
    local: { pin: '' },
    arrive: forget,
    sel: 'set-security',
    states: {
      'set-words.ask': {},
      'set-words.wrong': {},
      'set-words.shown': {}
    },
    render: function (ctx) {
      var d = ctx.d;
      if (ctx.is('shown')) {
        var hold = holdWords(d.words);
        return [
          ui.banner({ tone: 'warn', head: t('IdWordsWarn') }),
          hold.board,
          ui.dock({ keys: [ui.key({ label: t('WizFinish'), step: 'HideWords' }), hold.key] })
        ];
      }
      return [

        ui.banner({ tone: 'warn', head: t('IdWordsWarn') }),
        pinCard(ctx, d),
        ui.dock({ keys: [ui.key({ kind: 'main', label: t('SetShow'), step: 'RevealWords', args: function () { return { pin: d.pin }; } })] })
      ];
    }
  });

  EW.screen('set-recovery', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'set-security',
    title: 'WSetRecoveryGet',
    local: { pin: '' },
    arrive: forget,
    states: {
      'set-recovery.ask': {},
      'set-recovery.wrong': {},
      'set-recovery.saved': {},
      'set-recovery.save-fail': {}
    },
    render: function (ctx) {
      var d = ctx.d;
      if (ctx.is('saved')) {
        return [
          ui.result({ tone: 'ok', head: t('WSetRecoverySaved'), extra: fileCard(ctx) }),
          ui.dock({ keys: [ui.key({ label: t('UpdateRefetch'), step: 'recovery-download' }), ui.key({ kind: 'main', label: t('WizFinish'), back: true })] })
        ];
      }
      if (ctx.is('save-fail')) {
        return [
          ui.banner({ tone: 'bad', head: t('WSetRecoveryFail') }),
          fileCard(ctx),
          ui.dock({ keys: [ui.key({ label: t('CfBack'), back: true }), ui.key({ kind: 'main', label: t('FlowRetry'), step: 'recovery-download' })] })
        ];
      }
      return [
        fileCard(ctx),
        pinCard(ctx, d),
        ui.dock({ keys: [ui.key({ kind: 'main', icon: 'download', label: t('WSetRecoveryGet'), step: 'recovery-download', args: function () { return { pin: d.pin }; } })] })
      ];
    }
  });

  EW.screen('set-move-app', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'set-security',
    title: 'WSetMoveApp',
    sel: 'set-security',
    states: {
      'set-move-app.normal': {},
      'set-move-app.no-orders': {}
    },
    render: function (ctx) {
      var m = ctx.d.move, has = m.orders > 0;
      var steps = [{ word: t('WSetMoveS1'), state: 'now' }, { word: t('WSetMoveS2', t('IdImportTitle')) }];
      if (has) steps.push({ word: t('WSetMoveS3') });
      return [
        ui.lead(t('WSetMoveLead')),
        ui.card({ body: ui.steps(steps) }),
        m.handed ? ui.banner({ tone: 'warn', head: m.handed }) : null,
        has ? ui.group({ title: t('WSetMoveFiles'), rows: m.rows.map(function (r) {
          return ui.row({ icon: 'file', title: r.name, sub: r.handed ? [r.number, t('WSetSep'), t('OrdersWordConfirmHanded')] : r.number, chevron: false, trail: EW.icon('download'), step: 'pack-save', args: { n: r.n } });
        }) }) : null,
        ui.box({ gap: 2 },
          has ? null : ui.hint(t('WSetMoveNoOrders'), { icon: 'orders' }),
          ui.hint(t('WSetMoveShip'), { icon: 'info' }),
          ui.hint(t('WSetMoveRotate'), { icon: 'key' })),
        ui.dock({
          keys: [ui.key({ kind: 'main', icon: 'download', label: t('WSetRecoveryGet'), go: 'set-recovery.ask' })],
          below: ui.box({ dir: 'row', justify: 'middle' }, ui.link({ label: t('IdWordsTitle'), go: 'set-words.ask' }))
        })
      ];
    }
  });

  EW.screen('set-data', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    title: 'WSetLocalData',
    states: {
      'set-data.normal': {},
      'set-data.measuring': {},
      'set-data.never': {}
    },
    render: function (ctx) {
      var s = ctx.d.shown;
      return [
        ui.kvs([
          [t('SetUsage'), s.data.usage ? s.data.usage : ui.busy(t('OrdersWordReading'))],
          [t('PhoneDataPlace'), t('WSetDataPlace')],
          [t('DataBackupLast'), s.backup.fileAt || t('DataBackupNever')]
        ]),
        ui.hint(t('WSetDataNote')),
        ui.group({
          rows: [
            ui.row({ icon: 'download', title: t('WSetRecoveryGet'), go: 'set-recovery.ask' }),

            ui.row({ icon: 'file', title: t('WSetupMergeFiles'), go: 'restore.has-identity' })
          ]
        }),
        ui.group({ rows: [ui.row({ icon: 'trash', title: t('WSetupWipeTitle'), danger: true, go: 'set-wipe' })] })
      ];
    }
  });

  EW.screen('set-wipe', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'set-data',
    title: 'WSetupWipeTitle',
    local: function () { return { wipe: { pin: '', ticked: false } }; },
    arrive: function (d, state, was) { if (was && was !== state && state === 'set-wipe.wrong') d.wipe.pin = ''; },
    sel: 'set-data',
    states: {
      'set-wipe.ask': {},
      'set-wipe.warn-stale': {},
      'set-wipe.warn-open': {},
      'set-wipe.wrong': {},
      'set-wipe.busy': {},
      'set-wipe.done': { layout: 'gate', title: null }
    },
    render: function (ctx) {
      if (ctx.is('done')) {
        return [
          ui.result({ tone: 'ok', head: t('WSetupWipeDone') }),
          ui.dock({ keys: [ui.key({ kind: 'main', label: t('WizFinish'), go: 'start' })] })
        ];
      }
      var d = ctx.d, w = d.wipe, b = d.shown.backup, busy = ctx.is('busy');
      var stale = b.staleOrders > 0, open = b.openOrders > 0;
      var need = stale || open;
      return [
        ui.lead(t('WSetupWipeLead')),

        need ? ui.banner({
          tone: 'bad', head: stale ? t('WSetBackupStale', b.staleOrders) : t('WSetupWipeOpen', b.openOrders),
          next: stale ? (open ? t('WSetupWipeOpen', b.openOrders) : t('WSetupWordsOnlyOpened')) : null,
          keys: stale ? [ui.key({ small: true, icon: 'download', label: t('WSetRecoveryGet'), go: 'set-recovery.ask', disabled: busy, quiet: true })] : null
        }) : null,
        ui.card({ body: [
          need ? ui.check({ label: t('WSetupWipeTick'), checked: w.ticked, disabled: busy, onchange: function (on) { w.ticked = on; ctx.redraw(); } }) : null,
          ui.field({ label: t('IdPin'), type: 'password', eye: !busy, value: w.pin, disabled: busy, autocomplete: 'current-password',
            error: ctx.is('wrong') ? t('PinWrongLeft', ctx.vault.triesLeft) : null, oninput: function (v) { w.pin = v; } })
        ] }),
        ui.dock({ keys: [
          ui.key({ label: t('CfBack'), back: true, disabled: busy, quiet: true }),

          busy ? ui.key({ kind: 'main', danger: true, label: t('WSetupWipeGo'), busy: true })
            : ui.key({ kind: 'main', danger: true, label: t('WSetupWipeGo'), step: 'wipe', args: function () { return { pin: w.pin }; }, disabled: need && !w.ticked, why: t('WSetupWipeTick'), whyElsewhere: true })
        ] })
      ];
    }
  });

  /* An address as the site's settings give it. */
  function siteRow(url) { return ui.row({ compact: true, title: url, mono: true }); }

  EW.screen('set-about', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    title: 'PageAbout',
    states: {
      'set-about.normal': {},
      'set-about.unanchored': {}
    },
    render: function (ctx) {
      var a = ctx.d.shown.about;
      return [
        ui.hero({ center: true, lead: ui.art('globe', { small: true }), title: a.site, sub: t('WSetHostedBy') }),
        ui.kvs([[t('Version'), a.version], [t('WSetCoreVersion'), a.core], [t('PhoneLicence'), a.licence]]),

        ui.kvs([
          [t('OrdersManifest'), a.manifest.hash, { mono: true, copy: true }],
          a.anchor ? [t('WSetAnchor'), a.anchor.tx, { mono: true, copy: true }] : [t('WSetAnchor'), t('WSetNoAnchor')]
        ]),
        ui.group({
          rows: [
            ui.row({ icon: 'shield', title: t('WSetVerify'), go: 'set-verify.idle' }),
            a.anchor ? ui.row({ icon: 'link', title: t('OrdersExplorer'), sub: a.anchor.chainName, trail: EW.icon('external', 16), step: 'url-open', args: { url: a.anchor.explorer }, chevron: false }) : null
          ]
        }),
        ui.group({
          rows: [
            ui.row({ icon: 'file', title: t('WSetSource'), sub: a.source, trail: EW.icon('external', 16), step: 'url-open', args: { url: a.source }, chevron: false }),
            ui.row({ icon: 'box', title: t('SetNotices'), go: 'set-licences' }),

            a.support ? ui.row({ icon: 'info', title: t('SetHelp'), sub: a.site, trail: EW.icon('external', 16), step: 'url-open', args: { url: a.support }, chevron: false }) : null
          ]
        }),
        Object.keys(ctx.site.chains).map(function (id) {
          var c = ctx.site.chains[id];
          return ui.group({ title: c.name, rows: c.rpc.map(siteRow).concat(c.logs ? ui.row({ compact: true, title: t('WSetLogIndex'), sub: c.logs }) : []) });
        }),
        ctx.site.back.length ? ui.group({ title: t('WSetBackTo'), rows: ctx.site.back.map(siteRow) }) : null
      ];
    }
  });

  EW.screen('set-verify', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'set-about',
    title: 'WSetVerify',
    sel: 'set-about',
    states: {
      'set-verify.idle': {},
      'set-verify.running': {},
      'set-verify.pass': {},
      'set-verify.mismatch': {},
      'set-verify.manifest-down': {},
      'set-verify.chain-unread': {},
      'set-verify.unanchored': {}
    },
    render: function (ctx) {
      var a = ctx.d.shown.about, v = a.verify;
      var busy = v.state === 'running', idle = v.state === 'idle';
      var again = busy ? ui.key({ kind: 'main', label: t('VaultBusy'), busy: true })
        : ui.key({ kind: idle ? 'main' : 'plain', icon: 'shield', label: idle || v.state === 'pass' ? t('WSetVerify') : t('FlowRetry'), step: 'verify-page' });

      var said = {
        running: ['blue', t('VaultBusy')], pass: ['ok', t('PlPass')], mismatch: ['bad', t('WSetVerifyFailN', v.bad.length)],
        manifestDown: ['bad', t('WSetVerifyNoManifest')], chainUnread: ['bad', t('WSetVerifyNoChain')], unanchored: ['warn', t('WSetNoAnchor')]
      }[v.state];

      function mark(kind, file) {
        if (idle || busy) return 'due';
        if (v.state === 'manifestDown') return kind === 'file' ? 'due' : 'unread';
        if (kind === 'chain') return v.state === 'pass' ? 'pass' : 'unread';
        if (kind === 'file') return v.bad.indexOf(file) >= 0 ? 'fail' : 'pass';
        return v.state === 'mismatch' ? 'fail' : 'pass';
      }
      var items = [{ title: t('OrdersManifest'), state: mark('manifest') }];
      if (v.state !== 'unanchored') items.push({ title: t('WSetAnchor'), state: mark('chain') });
      items = items.concat(v.files.map(function (f) { return { title: f, state: mark('file', f) }; }));
      return [
        ui.hero({ center: true, lead: ui.art('shield', { small: true }), title: a.version, sub: t('Version'),
          status: said ? { tone: said[0], text: said[1], live: busy } : null,
          lines: v.state === 'mismatch' ? [t('WSetVerifyBad', v.bad[0])] : null }),
        ui.card({ body: ui.checks(items, 'verify') }),
        ui.hint(t('WSetVerifyScript'), { icon: 'info' }),
        ui.dock({ keys: [again] })
      ];
    }
  });

  EW.screen('set-licences', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'set-about',
    title: 'SetNotices',
    local: function () { return { open: {} }; },
    sel: 'set-about',
    states: {
      'set-licences.normal': {},
      'set-licences.none': {}
    },
    render: function (ctx) {
      var a = ctx.d.shown.about;

      var open = ctx.d.open;
      return [
        ui.group({
          rows: [
            ui.row({ title: t('PhoneLicence'), value: a.licence }),
            ui.row({ title: t('WSetSource'), sub: a.source, trail: EW.icon('external', 16), step: 'url-open', args: { url: a.source }, chevron: false })
          ]
        }),
        a.notices.length

          ? ui.group({ title: t('SetNotices'), rows: a.notices.reduce(function (rows, n) {
            return rows.concat(
              ui.row({ title: n.name, sub: n.licence, trail: ui.caret('lic:' + n.name, !!open[n.name]), chevron: false, onclick: function () { open[n.name] = !open[n.name]; ctx.redraw(); } }),
              ui.unfold('lic:' + n.name, !!open[n.name], function () { return [ui.row({ compact: true, title: ui.text(n.text, { tag: 'span', size: 'sub', tone: 'dim' }) })]; }));
          }, []) })
          : ui.empty({ icon: 'box', text: t('WSetLicNone') })
      ];
    }
  });
})(window.EW);
