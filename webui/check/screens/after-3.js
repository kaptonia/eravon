(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake, util = EW.util;
  var A = SIM.after;
  var MIB = 1048576;
  function sampleFiles() {
    return [{ name: 'unboxing-video.mp4', size: Math.round(8.4 * MIB) }, { name: 'chat-screenshot.png', size: 412 * 1024 }];
  }
  var EV_PICK = ['evidence.empty', 'evidence.picked', 'evidence.name-bad', 'evidence.too-big', 'evidence.list-fail'];
  var EV_STEPS = ['WAfterEvSeal', 'WAfterEvUpload', 'WAfterEvRecord', 'WAfterEvQueue'];
  function evMem(ctx) {
    return A.mem('ev', function () {
      var e = ctx.d.evidence;
      return { files: util.clone(e.files), note: e.note || '', bad: e.bad || null };
    });
  }
  function evHead(n) { return { label: t('OrdersEvidence'), amount: t('BoFilesN', n), lines: [t('MsgEvChainOne'), t('MsgEvToJudge')] }; }
  function exFile(o, ext) { return 'eravon-' + o.number + '-' + fake.day(0) + '.' + ext; }
  function evSteps(at, fail) {
    return EV_STEPS.map(function (k, i) {
      return { word: t(k), state: i === fail ? 'fail' : (i < at ? 'done' : (i === at ? 'run' : 'wait')) };
    });
  }
  A.ACTS.commit.head = function (from) { var m = from.indexOf('evidence') === 0 ? A.peek('ev') : null; return evHead(m && m.files.length ? m.files.length : 2); };
  A.ACTS.commit.after = function () { return []; };

  SIM.screen('evidence', {
    view: function (ctx) {
      var m = evMem(ctx);
      return util.merge(ctx.d, { note: m.note, evidence: { files: m.files, bad: m.bad } });
    },
    area: 'after',
    layout: 'sheet',
    over: 'order.disputed',
    back: 'order',
    base: function () {
      return {
        order: fake.order(0),
        evidence: { files: [], note: '', bad: null, steps: null, said: null },
        feeGate: A.fee('enough', { act: 'commit' }),
        keep: A.sample().keep
      };
    },
    states: {
      'evidence.empty': {},
      'evidence.picked': { data: function () { return { evidence: { files: sampleFiles() } }; } },
      'evidence.name-bad': { data: function () { return { evidence: { files: sampleFiles().slice(0, 1), bad: EW.L({ zh: '开箱照片.jpg', en: 'photo-déballage.jpg' }) } }; } },
      'evidence.too-big': { data: function () { return { evidence: { files: sampleFiles().slice(1) } }; } },
      'evidence.list-fail': { data: function () { return { evidence: { files: sampleFiles() } }; } },
      'evidence.review': { data: function () { return { evidence: { files: sampleFiles(), note: EW.L({ zh: '开箱时外包装已破损', en: 'The outer box was damaged on arrival' }) } }; } },
      'evidence.sealing': { flying: ['bo-commit'], auto: { step: 'bo-commit', after: 1100 }, data: function () { return { evidence: { files: sampleFiles(), steps: evSteps(0) } }; } },
      'evidence.uploading': { flying: ['bo-commit'], auto: { step: 'bo-commit', after: 1400 }, data: function () { return { evidence: { files: sampleFiles(), steps: evSteps(1), sent: [64, 100] } }; } },
      'evidence.registering': { flying: ['bo-commit'], auto: { step: 'bo-commit', after: 1700 }, data: function () { return { evidence: { files: sampleFiles(), steps: evSteps(2) } }; } },
      'evidence.queued': { flying: ['bo-commit'], auto: { step: 'bo-commit', after: 900 }, data: function () { return { evidence: { files: sampleFiles(), steps: evSteps(3) } }; } },
      'evidence.done': { data: function () { return { evidence: { files: sampleFiles() } }; } },
      'evidence.done-not-queued': { data: function () { return { evidence: { files: sampleFiles() } }; } },
      'evidence.done-not-kept': { data: function () { return { evidence: { files: sampleFiles() } }; } },
      'evidence.upload-fail': { data: function () { return { evidence: { files: sampleFiles(), sent: [38, 100], steps: evSteps(-1, 1).map(function (s, i) { return i === 0 ? util.merge(s, { state: 'done' }) : s; }) } }; } }
    },
    steps: A.gateSteps({
      'ev-pick': {
        at: EV_PICK,
        to: function (a, ctx) {
          var m = evMem(ctx), res = null;
          if (a.remove !== undefined) {
            m.files.splice(a.remove, 1);
            m.bad = null;
            return m.files.length ? 'evidence.picked' : 'evidence.empty';
          }
          (a.files || []).forEach(function (f) {
            if (!/^[\x20-\x7e]+$/.test(String(f.name))) { m.bad = f.name; res = res || 'evidence.name-bad'; }
            else if (f.size > 16 * MIB) res = res || 'evidence.too-big';
            else if (!m.files.some(function (x) { return x.name === f.name; })) m.files.push({ name: f.name, size: f.size });
          });
          return res || (m.files.length ? 'evidence.picked' : 'evidence.empty');
        }
      },

      'bo-evidence-open': { at: ['evidence.picked', 'evidence.name-bad', 'evidence.too-big', 'evidence.list-fail'], wait: 800, run: function (a, ctx) { evMem(ctx).note = a.note; }, to: 'evidence.review' },
      'bo-commit': [
        { at: 'evidence.review', to: 'evidence.sealing' },
        { at: ['evidence.sealing', 'evidence.upload-fail'], to: 'evidence.uploading' },
        { at: 'evidence.uploading', to: 'evidence.registering' },
        { at: 'evidence.registering', to: 'evidence.queued' },
        { at: 'evidence.queued', to: 'evidence.done' }
      ]
    })
  });
  function outboxOf(state, why) {
    return function () {
      return { outbox: [
        { id: 'ev-2', files: 2, at: fake.at(-2), state: state, why: why ? t(why) : null },
        { id: 'ev-1', files: 3, at: fake.at(-30), state: 'received', why: null }
      ] };
    };
  }

  SIM.screen('evidence-outbox', {
    area: 'after',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    base: function () { return { order: fake.order(0), outbox: [] }; },
    states: {
      'evidence-outbox.delivered': { data: outboxOf('delivered') },
      'evidence-outbox.empty': {},
      'evidence-outbox.taking': { data: outboxOf('taking') },
      'evidence-outbox.received': { data: outboxOf('received') },
      'evidence-outbox.held': { data: outboxOf('held') },
      'evidence-outbox.not-delivered': { data: outboxOf('not-delivered', 'ErrEVDOWN') },
      'evidence-outbox.owed': { data: outboxOf('owed') },
      'evidence-outbox.redirected': { data: outboxOf('redirected') },
      'evidence-outbox.ended': { data: outboxOf('ended') },
      'evidence-outbox.originals-gone': { data: outboxOf('originals-gone') }
    }
  });

  SIM.screen('evidence-seal', {
    area: 'after',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    base: function () {
      var o = fake.order(0);
      return {
        order: o,
        dispute: { seal: { who: o.judgeLabel, sealable: true, exportLabel: t('SealExportKey'), read: null, sub: null, go: 'none', address: o.judge, nothing: null } },
        sealed: null
      };
    },
    states: {
      'evidence-seal.ready': { data: function () { return { dispute: { seal: { sub: A.join(t('JudgeRecipient'), 'age1sample…000q'), go: 'export' } } }; } },
      'evidence-seal.unread': { data: function () { return { dispute: { seal: { read: t('JudgeReadKey') } } }; } },
      'evidence-seal.reading': { auto: { step: 'bo-evidence-judge', after: 1300 } },
      'evidence-seal.auditing': { data: function () { return { dispute: { seal: { sub: t('AuditRunning'), go: 'none' } } }; } },
      'evidence-seal.nothing': { data: function () { return { dispute: { seal: { sealable: false, nothing: t('SealNothing') } } }; } },
      'evidence-seal.no-recipient': { data: function () { return { sealed: { said: { bad: true, head: t('ErrEEVIDENCENORECIPIENT'), next: t('ErrEEVIDENCENORECIPIENTNext') } } }; } },
      'evidence-seal.seats': { data: function () { return { sealed: { said: { bad: true, head: t('ErrEEVIDENCESEATS'), next: t('ErrEEVIDENCESEATSNext') } } }; } },
      'evidence-seal.changed': { data: function () { return { dispute: { seal: { go: 'export' } }, sealed: { said: { bad: true, head: t('ErrEEVIDENCECHANGED'), next: null } } }; } },
      'evidence-seal.sealed': { data: function () {
          var files = sampleFiles().map(function (f) { return f.name + '.age'; });
          return { dispute: { seal: { go: 'export' } }, sealed: { dir: '', files: files, line: t('WAfterSealed', files.length) } };
        } }
    },
    steps: {
      'bo-evidence-judge': [
        { at: 'evidence-seal.reading', to: 'evidence-seal.ready' },
        { at: ['evidence-seal.unread', 'evidence-seal.no-recipient'], via: 'evidence-seal.reading', wait: 1300, chain: true, to: 'evidence-seal.ready' }
      ],
      'bo-evidence-seal': {
        at: ['evidence-seal.ready', 'evidence-seal.sealed'], wait: 1500, to: 'evidence-seal.sealed',
        run: function (a, ctx) { SIM.save('eravon-evidence-' + ctx.d.order.number + '.zip', 'Eravon sealed evidence package (preview sample)'); }
      }
    }
  });

  SIM.screen('dispute-tab', {
    area: 'after',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    base: function () {
      var o = fake.order(0);
      return {
        order: o,
        card: { say: t('OrdersWordDisputed'), shade: 'warn' },
        ruleBy: fake.due(100),
        dispute: { rows: [[t('OrdersBuyerLf'), fake.money(2).shown], [t('BoEvidence'), '2']] },
        ruled: null
      };
    },
    states: {
      'dispute-tab.open': {},
      'dispute-tab.loading': { data: { dispute: null, loading: true }, auto: { step: 'refresh', after: 900 } },
      'dispute-tab.none': { data: function () { return { dispute: null, card: { say: t('OrdersWordAwaitConfirm'), shade: 'blue' } }; } },
      'dispute-tab.ruled': { data: function () {
          return {
            card: { say: t('OrdersWordRuled'), shade: 'blue', share: '50%', split: [[t('OrdersSplitBuyer'), fake.money(20).shown], [t('OrdersSplitSeller'), fake.money(19.6).shown]] },
            ruleBy: fake.due(-20), ruled: { at: fake.at(-22) }
          };
        } },
      'dispute-tab.judge-overdue': { data: function () { return { card: { say: t('OrdersWordJudgeOverdue'), shade: 'warn' }, ruleBy: fake.due(-4), overdue: true }; } }
    },
    defaults: { scene: { ruled: 'dispute-tab.ruled', closed: 'dispute-tab.none', confirm: 'dispute-tab.none', opened: 'dispute-tab.none', paid: 'dispute-tab.none', signed: 'dispute-tab.none', ready: 'dispute-tab.none' } },
    steps: {
      'refresh': { at: 'dispute-tab.loading', wait: 900, chain: true, to: 'dispute-tab.open' }
    }
  });
  var EX_PICKER = ['export.picker', 'export.picker-nomatch', 'export.missing'];
  var EX_MAIN = ['export.unpicked', 'export.fail', 'export.done-clean', 'export.done-diff', 'export.done-nochain', 'export.done-statement', 'export.piece-fail'];
  function exMem(ctx) {
    return A.mem('ex', function () {
      var e = ctx.d.exports, cur = SIM.router.cur;
      return { sel: (e.sel || (cur && cur.by === 'go')) ? 0 : null, tab: e.tab, q: e.q || '' };
    }, function (cur) { return EX_PICKER.indexOf(cur.state) >= 0; });
  }
  function exRows() {
    return fake.orders().map(function (o) {
      return { no: o.number, name: o.name, at: o.placed, instance: o.instance, chainId: o.chainId, missing: null, on: false };
    });
  }
  function exDone(kind) {
    return function () {
      var clean = kind === 'clean' || kind === 'piece-fail';
      var counts = { clean: [12, 0, 0], diff: [10, 1, 1], nochain: [0, 0, 12], 'piece-fail': [12, 0, 0] }[kind];
      var body = {
        title: kind === 'piece-fail' ? t('WAfterExPieceHead') : (clean ? t('ExDoneDossier') : t('ExDoneDossierDiff')), clean: kind === 'clean',
        counts: [[t('ExMatch'), counts[0]], [t('ExMismatch'), counts[1]], [t('ExUnread'), counts[2]]],
        rows: [
          { k: t('ExResTerms'), v: t('ExHas') }, { k: t('ExRows'), v: '12' }, { k: t('ExTerminal'), v: t('OrdersWordRuled') },
          { k: t('ExAttachments'), v: t('BoFilesN', 2) }, { k: t('OrdersEntryRuling'), v: t('ExHas') }, { k: t('ExCompliance'), v: t('ExResCompNone'), quiet: true }
        ],
        chain: kind === 'nochain' ? { say: t('ExUnread'), shade: 'grey', why: t('SyncNextTransport') } : (clean ? { say: t('ExMatch'), shade: 'ok', why: null } : { say: t('ExMismatch'), shade: 'warn', why: null }),
        items: kind === 'diff' ? [
          { title: t('OrdersSplitSeller'), detail: A.join(fake.money(19.6).shown, fake.money(19.4).shown), say: t('ExMismatch'), shade: 'warn' },
          { title: t('CandsQPremium'), detail: fake.short(fake.hash.tx2), say: t('ExUnread'), shade: 'grey' }
        ] : []
      };
      return {
        exports: {
          sel: true, runnable: true,
          done: { body: body, faults: [], pieces: [
            { k: t('TrPieceZip'), ext: 'zip', fail: kind === 'piece-fail' },
            { k: t('TrPieceOriginal'), ext: 'json' }
          ] }
        }
      };
    };
  }

  SIM.screen('export', {
    view: function (ctx) {
      var m = exMem(ctx), e = ctx.d.exports, o = m.sel === null ? null : fake.order(m.sel);
      var done = e.done && util.merge(e.done, { pieces: e.done.pieces.map(function (p) { return { k: p.k, fail: !!p.fail, name: p.v || exFile(o || fake.order(0), p.ext) }; }) });
      return { exports: util.merge(e, { tab: m.tab, q: m.q || e.q, order: o ? { name: o.name, number: o.number, placed: o.placed } : null, done: done || null }), chosen: null, typed: null };
    },
    area: 'after',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    base: function () {
      return {
        exports: {
          state: 'ready', tab: 'dossier',
          tabs: [{ id: 'dossier', label: t('ExTabDossier') }, { id: 'statement', label: t('ExTabStatement') }],
          picks: { rows: exRows(), noMatch: null }, sel: null, busy: false, runnable: false, done: null, said: null, q: ''
        },
        chosen: null
      };
    },
    states: {
      'export.unpicked': {},
      'export.loading': { data: { exports: { picks: { loading: true, rows: [] } } }, auto: { step: 'bo-export', after: 900 } },
      'export.none': { data: function () { return { exports: { picks: { empty: t('ExNoOrders'), rows: [] } } }; } },
      'export.read-fail': { data: function () { return { exports: { picks: { rows: [], box: { head: t('SyncReadFail'), next: t('SyncTryLater'), raw: A.sample().raw } } } }; } },
      'export.picker': { over: 'export.unpicked' },
      'export.picker-nomatch': { over: 'export.unpicked', data: function () { return { exports: { q: 'zzz', picks: { rows: [], noMatch: t('ExNoMatch') } } }; } },
      'export.missing': { over: 'export.unpicked', data: function () {
          var rows = exRows();
          rows[2].missing = t('WAfterExMissing', t('ExResTerms'));
          return { exports: { picks: { rows: rows } } };
        } },
      'export.busy': { flying: ['ex-run'], data: { exports: { sel: true, busy: true } } },
      'export.fail': { data: function () { return { exports: { sel: true, runnable: true, said: { bad: true, head: t('SyncReadFail'), next: t('SaidNext'), detail: A.sample().raw } } }; } },
      'export.done-clean': { data: exDone('clean') },
      'export.done-diff': { data: exDone('diff') },
      'export.done-nochain': { data: exDone('nochain') },
      'export.done-statement': { data: function () {
          return { exports: { tab: 'statement', runnable: true, done: { body: { title: t('ExDoneStatement'), clean: true, counts: null, rows: [], chain: null, items: [] }, faults: [], pieces: [
            { k: t('ExTabStatement'), v: 'eravon-statement-' + fake.day(0) + '.json' }, { k: t('ExCompliance'), v: 'eravon-compliance-' + fake.day(0) + '.json' }
          ] } } };
        } },
      'export.piece-fail': { data: exDone('piece-fail') }
    },
    steps: {
      'bo-export': [
        { at: 'export.loading', to: 'export.unpicked' },
        { at: 'export.read-fail', via: 'export.loading', wait: 1000, chain: true, to: 'export.unpicked' }
      ],
      'ex-tab': { at: EX_MAIN, run: function (a, ctx) { exMem(ctx).tab = a.tab; }, to: function (a, ctx) { return ctx.is('done-clean', 'done-diff', 'done-nochain', 'done-statement', 'piece-fail', 'fail') ? 'export.unpicked' : null; }, redraw: true },
      'ex-search': {
        at: EX_PICKER,
        to: function (a, ctx) {
          var m = exMem(ctx), q = String(a.q || '').trim().toLowerCase();
          m.q = q;
          var hit = exRows().some(function (r) { return !q || (r.no + ' ' + r.name).toLowerCase().indexOf(q) >= 0; });
          return hit ? 'export.picker' : 'export.picker-nomatch';
        }
      },
      'ex-pick': { at: EX_PICKER, run: function (a, ctx) { var m = exMem(ctx); m.sel = fake.orders().map(function (o) { return o.instance; }).indexOf(a.instance); m.q = ''; }, back: true },
      'ex-save': { run: function (a) { SIM.save(a.name, 'Eravon export (preview sample) · ' + a.name); } },
      'ex-run': [
        { at: ['export.unpicked', 'export.fail'], via: 'export.busy', wait: 2200, chain: true, to: function (a, ctx) { return exMem(ctx).tab === 'statement' ? 'export.done-statement' : 'export.done-clean'; } },
        { at: 'export.piece-fail', wait: 1200, to: 'export.done-clean' }
      ]
    }
  });
  var CP_FORM = ['complaint.one-guild', 'complaint.pick-guild', 'complaint.card-unread', 'complaint.card-none', 'complaint.noname', 'complaint.form',
    'complaint.fail-text', 'complaint.fail-file', 'complaint.fail-signer', 'complaint.fail-write'];
  function cpGuild(patch) {
    return util.merge({
      address: fake.addr.guild, short: fake.short(fake.addr.guild), pointer: fake.hash.doc,
      name: EW.L({ zh: '北岸判官行会', en: 'North Shore Judges Guild' }), home: 'https://guild.example/',
      note: EW.L({ zh: '受理对本会名录内判官的投诉,十个工作日内答复。', en: 'Takes complaints about judges on its roster and answers within ten working days.' }),
      unread: null
    }, patch || {});
  }
  function cpFileName(o) { return 'eravon-complaint-' + o.number + '-' + fake.day(0) + '.json'; }
  var cpFilled = function () {
    return { form: {
      text: EW.L({ zh: '判官逾期九天没有裁决,期间两次询问都没有答复。', en: 'The judge is nine days past the ruling deadline and has not answered two enquiries.' }),
      files: [{ name: 'dispatch-EV-4444.json', kind: 'dispatch' }, { name: 'chat-screenshot.png', kind: 'other' }]
    } };
  };

  SIM.screen('complaint', {
    view: function (ctx) {
      var d = ctx.d, f = d.form;
      return { complaint: d.complaint, order: d.order, form: { badFile: f.badFile }, text: f.text, files: f.files, guild: f.guild };
    },
    area: 'after',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    base: function () {
      var o = fake.order(0);
      return {
        order: o,
        complaint: {
          judge: o.judgeLabel, judgeAddress: o.judge, instance: o.instance, guilds: [cpGuild()],
          kinds: [{ word: 'dispatch', label: t('CpKindDispatch') }, { word: 'pass', label: t('CpKindPass') }, { word: 'auditInput', label: t('CpKindAuditInput') }, { word: 'other', label: t('CpKindOther') }],
          pickHint: null, toSaid: null, written: null
        },
        form: { text: '', files: [], guild: null, badFile: null }
      };
    },
    states: {
      'complaint.one-guild': {},
      'complaint.loading': { data: { complaint: null }, auto: { step: 'complaint-open', after: 1100 } },
      'complaint.pick-guild': { data: function () {
          return { complaint: { pickHint: t('CpPickGuild'), guilds: [cpGuild(), cpGuild({ address: fake.addr.other, short: fake.short(fake.addr.other), name: EW.L({ zh: '南港仲裁行会', en: 'South Harbour Arbitration Guild' }), home: 'https://guild-two.example/', note: null })] } };
        } },
      'complaint.no-guild': { data: function () { return { complaint: { guilds: [], toSaid: { head: t('ErrECOMPLAINTNOGUILD'), next: t('ErrECOMPLAINTNOGUILDNext') } } }; } },
      'complaint.guild-read-fail': { data: function () { return { complaint: { guilds: [], toSaid: { head: t('SyncReadFail'), next: t('SyncTryLater'), retry: true } } }; } },
      'complaint.card-unread': { data: function () { return { complaint: { guilds: [cpGuild({ name: null, home: null, note: null, unread: t('CpCardUnread') })] } }; } },
      'complaint.card-none': { data: function () { return { complaint: { guilds: [cpGuild({ name: null, home: null, note: null, unread: t('CpCardNone') })] } }; } },
      'complaint.noname': { data: function () { return { complaint: { guilds: [cpGuild({ name: null, unread: t('CpNoName') })] } }; } },
      'complaint.form': { data: cpFilled },
      'complaint.writing': { flying: ['complaint-write'], data: cpFilled },
      'complaint.done': { data: function () { var o = fake.order(0); return util.merge(cpFilled(), { complaint: { written: { file: cpFileName(o) } } }); } },
      'complaint.fail-text': {},
      'complaint.fail-file': { data: function () { return util.merge(cpFilled(), { form: { badFile: 1 } }); } },
      'complaint.fail-signer': { data: cpFilled },
      'complaint.fail-write': { data: cpFilled }
    },
    steps: {
      'complaint-open': [
        { at: 'complaint.loading', to: 'complaint.one-guild' },
        { at: 'complaint.guild-read-fail', via: 'complaint.loading', wait: 1100, chain: true, to: 'complaint.one-guild' }
      ],

      'complaint-write': {
        at: CP_FORM, via: 'complaint.writing', wait: 1300,
        run: function (a, ctx) {
          if (!String(a.text).trim()) return 'complaint.fail-text';
          SIM.save(cpFileName(ctx.d.order), 'Eravon complaint file (preview sample)');
          return 'complaint.done';
        }
      },
      'complaint-save': { at: 'complaint.done', run: function (a, ctx) { SIM.save(cpFileName(ctx.d.order), 'Eravon complaint file (preview sample)'); } }
    }
  });
  A.wire();
})(window.EW, window.EW_SIM);
