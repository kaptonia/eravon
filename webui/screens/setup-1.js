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
  /* What the visitor came for, and goes on with once there is a wallet: a payment, or what another page asked for. */
  var ERRAND = { agent: { line: 'WAgentPending', to: 'agent-link' }, login: { line: 'WAskPending', to: 'ask-login' }, prove: { line: 'WAskPending', to: 'ask-prove' } };
  function lineOf(p) { return t((ERRAND[p.kind] || { line: 'WSetupPending' }).line); }
  EW.parts.pendingLine = pendingLine;
  function pendingLine(ctx) {
    var p = pendingOf(ctx);
    return p ? ui.hint(lineOf(p), { icon: 'info' }) : null;
  }
  function pendingRow(p) {
    return ui.list([ui.row({ icon: ERRAND[p.kind] ? 'key' : 'orders', title: lineOf(p) })]);
  }
  function pendingTarget(p) { return ERRAND[p.kind] ? ERRAND[p.kind].to : p.kind === 'order' ? 'order' : (p.kind === 'gas' ? 'fee-gate' : 'entry.opening'); }
  function filled(answers, picks) { return picks.every(function (i) { return !!(answers[i] || '').trim(); }); }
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
  function startBody(ctx, o) {
    o = o || {};
    var p = pendingOf(ctx);
    var create = ui.key({ kind: o.restoreFirst ? 'plain' : 'main', wide: true, label: t('WSetupNew'), step: 'NewIdentity', disabled: !!o.off, why: o.off, whyElsewhere: true });
    var restore = ui.key({ kind: o.restoreFirst ? 'main' : 'plain', wide: true, label: t('PinRecoverTitle'), go: '=restore', goArgs: carry(ctx, { flow: null, n: null, p: p ? p.kind : null }), disabled: !!o.off, why: o.off, whyElsewhere: true });
    return [
      o.banner || null,
      ui.intro({ icon: 'key', title: t('WSetupStartTitle'), sub: t('WSetupStartLead') }),
    ].concat(o.tail || [], [
      ui.dock({ stack: true, keys: o.restoreFirst ? [create, restore] : [restore, create], below: t('WSetupStartRestoreSub') })
    ]);
  }
  EW.strip('setup', ['WSetupStripWords', 'WSetupStripCheck', 'WSetupStripPin', 'WSetupStripFile']);
  function stepOf(n) { return function (ctx) { return ctx.args.flow === 'new' ? ['setup', n] : null; }; }

  EW.screen('start', {
    area: 'setup',
    layout: 'gate',
    states: {
      'start': {},
      'start.loading': { title: null },
      'start.lang': { title: 'Language' },
      'start.pending': {},
      'start.missing': {},
      'start.fatal': { title: null },
      'start.storage-off': {},
      'start.unsupported': {},
      'start.a2hs': {},
      'start.other-tab': { title: null },
      'start.dropped': {}
    },
    render: function (ctx) {
      var v = ctx.d;
      if (ctx.is('loading')) return ui.loading(t('OrdersWordReading'));
      if (ctx.is('fatal')) {
        var raw = v.fatal.code + '\n' + v.fatal.detail;
        return [
          ui.result({
            tone: 'failed', head: t('WSetupFatal'),
            extra: ui.card({ body: ui.fold({ summary: t('U3RawError'), body: ui.box({ gap: 2, align: 'start' },
              ui.text(raw, { mono: true, pre: true, size: 'sub' }),
              ui.key({ small: true, icon: 'copy', label: t('OrdersCopy'), onclick: function () { EW.copy(raw); } })) }) })
          }),
          ui.dock({ keys: [ui.key({ kind: 'main', label: t('FlowRetry'), step: 'refresh' })] })
        ];
      }
      if (ctx.is('other-tab')) {
        return [
          ui.intro({ icon: 'external', title: t('WSetupOtherTab') }),
          ui.dock({ keys: [ui.key({ kind: 'main', label: t('WSetupTakeOver'), step: 'TakeOver' })] })
        ];
      }
      if (ctx.is('lang')) {
        return [
          ui.group({
            rows: EW.i18n.langs.filter(function (l) { return ctx.site.langs.indexOf(l.id) >= 0; }).map(function (l) {
              return ui.row({ title: l.name, on: l.id === EW.i18n.lang, chevron: false, trail: l.id === EW.i18n.lang ? EW.icon('check', 20) : null, onclick: function () { EW.setLang(l.id); EW.back(); } });
            })
          }),
          ui.dock({ keys: [ui.key({ label: t('CfBack'), back: true })] })
        ];
      }
      if (ctx.is('storage-off')) return startBody(ctx, { off: t('WSetupStorageOff'), banner: ui.banner({ tone: 'bad', head: t('WSetupStorageOff') }) });
      if (ctx.is('unsupported')) return startBody(ctx, { off: t('WSetupUnsupported'), banner: ui.banner({ tone: 'bad', head: t('WSetupUnsupported') }) });
      if (ctx.is('missing')) return startBody(ctx, { restoreFirst: true, banner: ui.banner({ tone: 'warn', head: t('WSetupMissing') }) });
      if (ctx.is('dropped')) return startBody(ctx, { banner: ui.banner({ tone: 'note', head: t('WSetupDropped') }) });
      var p = pendingOf(ctx);
      return startBody(ctx, {
        tail: [
          p ? pendingRow(p) : null,
          (v.store && v.store.iosTab) ? ui.banner({ tone: 'note', head: t('WSetupA2hs') }) : null
        ]
      });
    }
  });
  function board(node, step, label, asKey) {
    ui.wire(node, { step: step, label: label }, false);
    if (asKey) {
      node.setAttribute('role', 'button'); node.setAttribute('tabindex', '0'); node.setAttribute('aria-label', label);
      node.addEventListener('keydown', function (ev) { if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); node.click(); } });
    }
    return node;
  }

  EW.screen('new-words', {
    area: 'setup',
    layout: 'gate',
    strip: ['setup', 0],
    title: 'IdTabWords',
    states: {
      'new-words': {},
      'new-words.busy': { title: null },
      'new-words.shown': {},
      'new-words.seen': {},
      'new-words.leave': { layout: 'sheet', over: 'new-words.seen', title: 'WSetupLeaveTitle' },
      'new-words.fail-entropy': { title: null }
    },
    render: function (ctx) {
      var v = ctx.d;
      if (ctx.is('busy')) return ui.loading(t('WSetupGenerating'));
      if (ctx.is('fail-entropy')) return startBody(ctx, { banner: ui.banner({ tone: 'bad', head: t('FaultWhatEntropy'), next: t('FaultNextEntropy') }) });
      if (ctx.is('leave')) {
        return ui.foot({ keys: [
          ui.key({ label: t('WSetupLeaveKeep'), back: true }),
          ui.key({ kind: 'main', danger: true, label: t('WSetupLeaveDrop'), step: 'DropFresh' })
        ] });
      }
      var shown = !!v.wordsShown;
      var seen = shown || ctx.is('seen', 'leave');
      var args = carry(ctx);
      return [
        pendingLine(ctx),
        ui.lead(t('WSetupWordsPaper')),
        ui.banner({ tone: 'warn', head: t('IdWordsWarn') }),

        ui.box({ gap: 3 },
          shown ? board(ui.words({ words: v.shownWords }), 'HideWords', t('IdHideNewWords')) : board(ui.words({ hidden: true, cover: t('IdShowNewWords') }), 'ShownWords', t('IdShowNewWords'), true),
          shown ? ui.box({ dir: 'row', justify: 'middle' }, ui.key({ small: true, icon: 'eye-off', label: t('IdHideNewWords'), step: 'HideWords' })) : null),

        ui.dock({ stack: ctx.narrow && t('IdDoCopied').length > 12, keys: [

          seen ? ui.key({ label: t('WizPrev'), go: 'new-words.leave', goArgs: args }) : ui.key({ label: t('WizPrev'), step: 'DropFresh' }),

          ui.key({ kind: 'main', label: t('IdDoCopied'), go: 'new-check', goArgs: args, disabled: !seen, why: t('IdShowNewWords'), whyElsewhere: true })
        ] })
      ];
    }
  });
  function markRight(ctx, words, picks, values) {
    picks.forEach(function (i) {
      var cell = words.children[i], word = values[i] || '';
      if (cell.dataset.asked === word || (!word && cell.dataset.asked === undefined)) return;
      cell.dataset.asked = word;
      ctx.step('CheckWord', { at: i, word: word }).then(function (a) {
        if (cell.dataset.asked !== word) return;
        var had = cell.querySelector('.ev-ic'), right = !!(a && a.hit);
        if (right && !had) cell.appendChild(ui.text(EW.icon('check', 16), { tag: 'span', tone: 'ok' }));
        if (!right && had) cell.removeChild(had.parentNode);
      });
    });
    return words;
  }

  EW.screen('new-check', {
    area: 'setup',
    layout: 'gate',
    strip: ['setup', 1],
    title: 'FirstVerify',
    local: function () { return { local: { answers: ['', '', '', '', '', '', '', '', '', '', '', ''] } }; },
    states: {
      'new-check': {},
      'new-check.filled': {},
      'new-check.busy': {},
      'new-check.wrong': {}
    },
    render: function (ctx) {
      var v = ctx.d, L = v.local, picks = v.fresh.picks, busy = ctx.is('busy');
      var go = ui.key({
        kind: 'main', label: t('WSetupContinue'), step: 'ConfirmIdentity', busy: busy,
        args: function () { return { answers: picks.map(function (i) { return [i, L.answers[i] || '']; }) }; }
      });

      if (!busy) go.disabled = !filled(L.answers, picks);
      var words = ui.words({ input: true, picks: picks, values: L.answers, disabled: busy,
        bad: ctx.is('wrong') ? v.fresh.bad : null,
        oninput: function (vals) { L.answers = vals; go.disabled = !filled(vals, picks); markRight(ctx, words, picks, vals); } });
      return [
        pendingLine(ctx),
        ctx.is('wrong') ? ui.banner({ tone: 'bad', head: t('FaultWhatPhraseConfirm'), next: t('FaultNextPhraseConfirm') }) : null,
        ui.lead(t('WSetupCheckLead', picks[0] + 1, picks[1] + 1, picks[2] + 1)),
        markRight(ctx, words, picks, L.answers),
        ui.dock({ keys: [ui.key({ label: t('WizPrev'), back: true, disabled: busy, quiet: true }), go] })
      ];
    }
  });
  function pinSays(L) {
    var p = L.pin || '', q = L.again || '';
    var shape = /^[A-Za-z0-9]{8}$/.test(p);
    return [
      { title: shape && tooSimple(p) ? t('PhonePinTooSimple') : t('WSetupPinFull'), state: shape ? (tooSimple(p) ? 'fail' : 'pass') : (p.length >= 8 ? 'fail' : 'due') },
      { title: t('WSetupPinSame'), state: q && p === q ? 'pass' : (q.length >= 8 || (q && q.length >= p.length) ? 'fail' : 'due') }
    ];
  }
  function pinChecks(L) {
    var last = pinSays(L), el = ui.checks(last);
    el.dataset.fresh = '';
    return { el: el, update: function () {
      var now = pinSays(L), fresh = ui.checks(now);
      Array.prototype.slice.call(fresh.children).forEach(function (li, i) {
        if (now[i].state !== last[i].state || now[i].title !== last[i].title) el.replaceChild(li, el.children[i]);
      });
      last = now;
    } };
  }

  EW.screen('passcode-set', {
    area: 'setup',
    layout: 'gate',
    strip: stepOf(2),
    title: 'WizPinTitle',
    local: { local: { pin: '', again: '' } },
    arrive: function (d, state, was) { if (was && was !== state && state === 'passcode-set.fail-differ') d.local.again = ''; },
    states: {
      'passcode-set': {},
      'passcode-set.again': {},
      'passcode-set.fail-shape': {},
      'passcode-set.fail-simple': {},
      'passcode-set.fail-differ': {},
      'passcode-set.busy': {},
      'passcode-set.fail-store': {}
    },
    render: function (ctx) {
      var L = ctx.d.local, busy = ctx.is('busy'), checks = pinChecks(L);
      var step = (ctx.args.flow === 'words' || ctx.args.flow === 'forgot') ? 'RecoverWords' : 'SetPin';
      function send() { return { pin: L.pin, again: L.again }; }
      var firstErr = ctx.is('fail-shape') ? t('PinRules') : (ctx.is('fail-simple') ? ctx.tn('PhonePinTooSimple', 'PinTooSimple') : null);
      return [
        pendingLine(ctx),
        ctx.is('fail-store') ? ui.banner({ tone: 'bad', head: t('WSetupStoreFail') }) : null,
        ui.lead(t('WSetupPinLead')),
        ui.card({ body: [
          ui.field({ label: t('IdPin'), type: 'password', eye: !busy, max: 8, autocomplete: 'new-password', value: L.pin, disabled: busy, help: t('PinRules'), error: firstErr, oninput: function (x) { L.pin = x; checks.update(); } }),
          ui.field({ label: t('PinAgain'), type: 'password', eye: !busy, max: 8, autocomplete: 'new-password', value: L.again, disabled: busy, error: ctx.is('fail-differ') ? t('FaultWhatPinsDiffer') : null, oninput: function (x) { L.again = x; checks.update(); }, onenter: function () { ctx.step(step, send()); } }),
          checks.el
        ] }),
        ui.dock({ keys: [
          ui.key({ label: t('WizPrev'), back: true, disabled: busy, quiet: true }),
          ui.key({ kind: 'main', label: busy ? t('WSetupSealing') : (ctx.is('fail-store') ? t('FlowRetry') : t('WSetupContinue')), step: step, args: send, busy: busy })
        ] })
      ];
    }
  });

  EW.screen('quick-unlock', {
    area: 'setup',
    layout: 'gate',
    strip: stepOf(2),
    states: {
      'quick-unlock': {},
      'quick-unlock.busy': {},
      'quick-unlock.done': { auto: { step: 'QuickNext', after: 1700 } },
      'quick-unlock.fail': {}
    },
    render: function (ctx) {
      var busy = ctx.is('busy'), failed = ctx.is('fail');
      if (ctx.is('done')) {
        return [
          ui.result({ tone: 'ok', head: t('WSetupQuickOn'), sub: t('WSetupQuickOnSub') }),
          ui.dock({ keys: [ui.key({ kind: 'main', label: t('WSetupContinue'), step: 'QuickNext' })] })
        ];
      }
      return [
        pendingLine(ctx),
        failed ? ui.intro({ icon: 'alert', title: t('WSetupQuickFail'), sub: t('WSetupQuickFailNext') }) : ui.intro({ icon: 'face', title: t('WSetupQuickTitle'), sub: t('WSetupQuickLead') }),
        ui.list([
          ui.row({ icon: 'user', title: t('WSetupQuickWho') }),
          ui.row({ icon: 'globe', title: t('WSetupQuickHere'), sub: t('WSetupQuickHereSub') }),
          ui.row({ icon: 'sync', title: t('WSetupQuickSync'), sub: t('WSetupQuickSyncSub') }),
          ui.row({ icon: 'trash', title: t('WSetupQuickClear') })
        ]),
        ui.dock({
          note: busy ? ui.live(t('WSetupQuickAsking')) : null,
          keys: [ui.key({ kind: 'main', label: failed ? t('FlowRetry') : t('WSetupQuickDo'), step: 'QuickEnable', busy: busy })],
          below: ui.box({ dir: 'row', justify: 'middle' }, ui.link({ label: failed ? t('WSetupQuickPinOnly') : t('WSetupQuickLater'), step: 'QuickSkip', disabled: busy, why: t('WSetupQuickAsking') }))
        })
      ];
    }
  });

  EW.screen('backup-file', {
    area: 'setup',
    layout: 'gate',
    strip: stepOf(3),
    title: 'WSetupFileTitle',
    states: {
      'backup-file': {},
      'backup-file.busy': {},
      'backup-file.made': { title: null },
      'backup-file.fail-write': {},
      'backup-file.stale': {},
      'backup-file.stale-passcode': {},
      'backup-file.stale-hand': {},
      'backup-file.verify-ok': { title: null },
      'backup-file.verify-bad': { title: null }
    },
    render: function (ctx) {
      var v = ctx.d, b = v.backup, busy = ctx.is('busy'), failed = ctx.is('fail-write');
      var got = ctx.is('made', 'verify-ok', 'verify-bad');
      var n = b.ordersNow;
      var bar = null;
      if (failed) bar = ui.banner({ tone: 'bad', head: t('WSetupFileFail') });
      else if (ctx.is('verify-ok')) bar = ui.banner({ tone: 'ok', head: t('WSetupVerifyOk', ui.short(v.backupPeek.address), n) });
      else if (ctx.is('verify-bad')) bar = ui.banner({ tone: 'bad', head: t(v.verify === 'shape' ? 'WSetupNotOurs' : 'WSetupVerifyOther') });
      else if (!got && b.stale && ctx.args.flow !== 'words') bar = ui.banner({ tone: 'warn', head: t(b.why === 'passcode' ? 'WSetupFileStalePin' : b.why === 'hand' ? 'WSetupFileStaleHand' : 'WSetupFileStale') });

      var doc = ui.doc({ name: b.name, sub: t('WSetupFileContents', n) });
      if (got) {
        return [
          ui.result({ tone: 'ok', head: t('WSetupFileGot'), sub: t('WSetupFileHanded') }),
          bar,
          doc,
          ui.file({ label: t('WSetupVerify'), accept: '.eravon', step: 'PeekBackup' }),
          ui.dock({
            keys: [ui.key({ kind: 'main', label: t('WSetupContinue'), step: 'BackupStored' })],
            below: ui.box({ dir: 'row', justify: 'middle' }, ui.link({ label: t('WSetupFileAgain'), step: 'ExportBackup' }))
          })
        ];
      }
      return [
        /* Downloaded again later on: nothing waits for a wallet to be set up. */
        b.stale && ctx.args.flow !== 'words' ? null : pendingLine(ctx),
        bar,
        b.stale && ctx.args.flow !== 'words' ? null : ui.lead(t('WSetupFileLead')),
        doc,
        ui.dock({ keys: [ui.key({ kind: 'main', icon: failed ? null : 'download', label: failed ? t('FlowRetry') : t('WSetupFileGet'), step: 'ExportBackup', busy: busy })] })
      ];
    }
  });

  EW.screen('setup-done', {
    area: 'setup',
    layout: 'gate',
    states: {
      'setup-done': {},
      'setup-done.pending': {},
      'setup-done.persist-no': {}
    },
    render: function (ctx) {
      var v = ctx.d, p = pendingOf(ctx);
      var persisted = v.store ? v.store.persisted : null;

      var finish = ui.key({ kind: p ? 'plain' : 'main', label: t('WizFinish'), clear: true, go: 'home' });
      return [
        ui.result({
          tone: 'ok', head: t('FirstDone'),
          extra: [
            ui.kvs([[t('IdAddress'), ui.addr(v.anchor), { stack: true }]]),
            persisted === true ? ui.hint(t('WSetupPersistYes'), { icon: 'check' }) : null,
            persisted === false ? ui.banner({ tone: 'warn', head: t('WSetupPersistNo') }) : null
          ]
        }),
        ui.dock({ stack: true, keys: p ? [finish, ui.key({ kind: 'main', label: t('WSetupContinue'), clear: true, go: pendingTarget(p) })] : [finish] })
      ];
    }
  });
  function wipeAsks(ctx) { return !!ctx.d.unlocked && !ctx.is('fail'); }

  EW.screen('wipe', {
    area: 'setup',
    layout: 'gate',
    title: 'WSetupWipeTitle',
    local: { local: { ticked: false, pin: '' } },
    states: {
      'wipe': {},
      'wipe.locked': {},
      'wipe.stale': {},
      'wipe.open-orders': {},
      'wipe.busy': {},
      'wipe.done': { title: null },
      'wipe.fail': {}
    },
    render: function (ctx) {
      var v = ctx.d, L = v.local, busy = ctx.is('busy');
      if (ctx.is('done')) return startBody(ctx, { banner: ui.banner({ tone: 'ok', head: t('WSetupWipeDone') }) });

      var asks = wipeAsks(ctx);
      var bar = null;
      if (ctx.is('fail')) bar = ui.banner({ tone: 'bad', head: t('WSetupWipeFail') });
      else if (v.backup && v.backup.stale) bar = ui.banner({ tone: 'warn', head: t('WSetupFileStale'), keys: [ui.key({ small: true, icon: 'download', label: t('WSetupFileGet'), go: 'backup-file.stale' })] });
      else if (v.openOrders > 0) bar = ui.banner({ tone: 'warn', head: t('WSetupWipeOpen', v.openOrders) });
      return [
        bar,
        ui.lead(t('WSetupWipeLead')),
        ui.card({ body: [
          ui.check({ label: t('WSetupWipeTick'), checked: L.ticked, disabled: busy, onchange: function (on) { L.ticked = on; ctx.redraw(); } }),
          asks ? ui.field({ label: t('IdPin'), type: 'password', eye: !busy, max: 8, autocomplete: 'current-password', value: L.pin, disabled: busy,
            error: (!busy && v.pinLeft !== null) ? t('PinWrongLeft', v.pinLeft) : null, oninput: function (x) { L.pin = x; } }) : null
        ] }),
        ui.dock({ keys: [
          ui.key({ label: t('CfBack'), back: true, disabled: busy, quiet: true }),

          ui.key({ kind: 'main', danger: true, label: ctx.is('fail') ? t('FlowRetry') : t('WSetupWipeGo'), step: 'Wipe', busy: busy, disabled: !L.ticked, why: t('WSetupWipeTick'), whyElsewhere: true,
            args: function () { return { pin: L.pin }; } })
        ] })
      ];
    }
  });
})(window.EW);
