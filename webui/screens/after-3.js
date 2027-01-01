(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t, util = EW.util;
  var A = EW.after;
  var MIB = 1048576;
  function sizeWords(n) {
    return n >= MIB ? (n / MIB).toFixed(1) + ' MiB' : Math.max(1, Math.round(n / 1024)) + ' KiB';
  }
  function named(s) {
    return String(s).replace(/⟦([A-Za-z0-9]+)⟧/g, function (m, k) { return t(k); });
  }
  function orderHead(it, word, shade, o) {
    o = o || {};
    return ui.hero({ center: true, title: it.name, sub: o.amount ? null : it.number, amount: o.amount ? it.amount : null, status: { text: word, tone: shade }, lines: [o.line].filter(Boolean), warn: o.warn });
  }

  EW.screen('evidence', {
    area: 'after',
    layout: 'sheet',
    over: 'order.disputed',
    back: 'order',
    title: 'OrdersEvidenceKey',
    local: { note: '' },
    states: {
      'evidence.empty': {},
      'evidence.picked': {},
      'evidence.name-bad': {},
      'evidence.too-big': {},
      'evidence.list-fail': {},
      'evidence.review': {},
      'evidence.sealing': { locked: true },
      'evidence.uploading': { locked: true },
      'evidence.registering': { locked: true },
      'evidence.queued': { locked: true },
      'evidence.done': {},
      'evidence.done-not-queued': {},
      'evidence.done-not-kept': {},
      'evidence.upload-fail': {}
    },
    render: function (ctx) {
      var d = ctx.d, e = d.evidence;
      var toOutbox = ui.key({ label: t('SealSection'), go: 'evidence-outbox' });

      var rowOf = function (f, i, o) {
        var size = ui.text(sizeWords(f.size), { ltr: true }), pct = o.sent ? o.sent[i] : null;
        var sending = typeof pct === 'number' && pct < 100;
        return ui.row({
          icon: 'file', title: f.name, mono: true, compact: true,
          sub: !sending ? size : ui.box({ gap: 1 }, ui.text(A.join(sizeWords(f.size), pct + '%'), { ltr: true }), ui.progress(pct, f.name)),
          trail: o.pick ? ui.iconKey({ icon: 'close', label: t('KitRemove'), step: 'ev-pick', args: { remove: i } }) : (pct === 100 || o.all ? EW.icon('check', 16) : null)
        });
      };
      var rowsOf = function (o) { return e.files.map(function (f, i) { return rowOf(f, i, o); }); };
      var head = d.act ? d.act.head : null;

      if (ctx.is('done', 'done-not-queued', 'done-not-kept')) {
        var lost = ctx.is('done-not-queued'), kept = !ctx.is('done-not-kept');
        return A.done(d.act, {
          mid: ui.list(rowsOf({ all: true })),
          half: lost ? named(t('MsgOutboxFailed')) : (kept ? null : t('WAfterNotArchived')), raw: kept ? null : d.keep,
          keys: lost ? ui.key({ label: t('SealExportKey'), go: 'evidence-seal' }) : toOutbox
        });
      }

      if (e.steps) {
        var up = ctx.is('registering', 'queued');
        if (!ctx.is('upload-fail')) return A.running(d.act, { mid: ui.list(rowsOf({ sent: e.sent, all: up })), steps: e.steps, label: t('OrdersEvidenceKey') });
        return [
          A.hero(head),
          ui.banner({ tone: 'bad', head: t('WAfterUploadFail') }),
          ui.list(rowsOf({ sent: e.sent })),
          ui.steps(e.steps),
          A.keys({ close: true, main: ui.key({ kind: 'main', label: t('FlowRetry'), step: 'bo-commit' }) })
        ];
      }

      if (ctx.is('review')) {
        return [
          A.hero(head),
          ui.list(rowsOf({})),
          ui.kvs((d.note ? [[t('BoNote'), d.note]] : []).concat(A.feeRows(d.feeGate)))
        ].concat(A.feeSeg(d.feeGate), [
          A.keys({ note: t('WAfterEvFinal'), main: A.mainKey(d.act, { fee: d.feeGate }) })
        ]);
      }

      var none = !e.files.length;
      return [
        ctx.is('name-bad') ? ui.banner({ tone: 'bad', head: t('PhoneEvidenceNameCharset', e.bad || '') }) : null,
        ctx.is('too-big') ? ui.banner({ tone: 'bad', head: t('ErrEMSGTOOLARGE'), next: t('ErrEMSGTOOLARGENext') }) : null,
        ctx.is('list-fail') ? ui.banner({ tone: 'bad', head: t('ErrEDISPUTELIST'), next: t('ErrEDISPUTELISTNext') }) : null,
        ui.box({ gap: 2 },
          none ? null : ui.list(rowsOf({ pick: true })),
          ui.file({
            label: t('OrdersEvidence'), multiple: true, hint: none ? null : t('BoFilesN', e.files.length),
            onpick: function (f, all) { ctx.step('ev-pick', { files: Array.prototype.map.call(all, function (x) { return { name: x.name, size: x.size, file: x }; }) }); }
          })),
        ui.hint(t('OrdersEvidenceSub'), { icon: 'info' }),
        ui.field({ label: t('BoNote'), type: 'textarea', rows: 2, value: d.note, oninput: function (v) { d.note = v; } }),
        A.keys({ note: none ? t('WAfterEvPickFirst') : null, main: ui.key({ label: t('WizardNext'), step: 'bo-evidence-open', args: function () { return { note: d.note }; }, disabled: none, why: t('WAfterEvPickFirst'), whyElsewhere: true }) })
      ];
    }
  });
  var OUTBOX = {
    'taking': ['MsgEvTaking'],
    'delivered': ['MsgEvDelivered'],
    'received': ['MsgEvReceived'],
    'held': ['MsgEvHeld'],
    'not-delivered': ['MsgEvOn'],
    'owed': ['MsgEvOwed'],
    'redirected': ['MsgEvRedirected'],
    'ended': ['MsgEvEnded'],
    'originals-gone': ['WAfterOriginalsGone']
  };

  EW.screen('evidence-outbox', {
    area: 'after',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    title: 'OrdersEvidence',
    states: {
      'evidence-outbox.delivered': {},
      'evidence-outbox.empty': {},
      'evidence-outbox.taking': {},
      'evidence-outbox.received': {},
      'evidence-outbox.held': {},
      'evidence-outbox.not-delivered': {},
      'evidence-outbox.owed': {},
      'evidence-outbox.redirected': {},
      'evidence-outbox.ended': {},
      'evidence-outbox.originals-gone': {}
    },
    render: function (ctx) {
      var d = ctx.d;
      var head = orderHead(d.order, t('OrdersWordDisputed'), 'warn');
      var dock = ui.dock({ keys: [ui.key({ icon: 'upload', label: t('OrdersEvidenceKey'), go: 'evidence.empty' })] });
      if (!d.outbox.length) return [head, ui.empty({ icon: 'file', text: t('WAfterOutboxEmpty') }), dock];
      return [
        head,

        ui.list(d.outbox.map(function (it) {
          var w = OUTBOX[it.state], say = it.why ? t(w[0], it.why) : t(w[0]);
          var what = A.join(t('BoFilesN', it.files), it.at), trail = null, act = null;
          if (it.state === 'owed') act = ui.key({ small: true, label: t('SealExportKey'), go: 'evidence-seal' });
          if (it.state === 'originals-gone') act = ui.key({ small: true, label: t('PickFile'), go: 'evidence.empty' });
          if (it.state === 'received') trail = EW.icon('check', 16);
          return ui.row({
            icon: 'file', title: it.state === 'taking' ? ui.live(say) : say,
            sub: act ? ui.box({ gap: 2 }, ui.text(what), ui.box({ dir: 'row' }, act)) : what, trail: trail
          });
        })),
        dock
      ];
    }
  });

  EW.screen('evidence-seal', {
    area: 'after',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    title: 'SealSection',
    states: {
      'evidence-seal.ready': {},
      'evidence-seal.unread': {},
      'evidence-seal.reading': {},
      'evidence-seal.auditing': {},
      'evidence-seal.nothing': {},
      'evidence-seal.no-recipient': {},
      'evidence-seal.seats': {},
      'evidence-seal.changed': {},
      'evidence-seal.sealed': {}
    },
    render: function (ctx) {
      var d = ctx.d, s = d.dispute.seal, x = d.sealed;
      var reading = ctx.is('reading'), auditing = ctx.is('auditing');
      var said = x && x.said;
      var can = s.sealable && s.go === 'export' && !said;

      var why = null, elsewhere = false;
      if (!can) {
        if (said) { why = said.head; elsewhere = true; }
        else if (s.nothing) why = s.nothing;
        else if (s.read) why = t('WAfterSealReadFirst');
        else if (reading) { why = t('OrdersWordReading'); elsewhere = true; }
        else { why = s.sub || t('JudgeReadKey'); elsewhere = !!s.sub; }
      }
      return [
        orderHead(d.order, t('OrdersWordDisputed'), 'warn'),
        said ? ui.banner({ tone: 'bad', head: said.head, next: said.next, keys: ctx.is('changed') ? [ui.key({ small: true, label: t('PickFile'), go: 'evidence.empty' })] : (ctx.is('no-recipient') ? [ui.key({ small: true, label: t('FlowRetry'), step: 'bo-evidence-judge' })] : null) }) : null,
        x && x.line ? ui.banner({ tone: 'ok', head: x.line }) : null,
        ui.list([
          ui.row({ icon: 'scale', title: s.who, sub: reading ? t('OrdersWordReading') : (auditing ? ui.live(s.sub) : s.sub), trail: reading ? ui.spinner(18) : null }),
          s.read ? ui.row({ icon: 'key', title: s.read, step: 'bo-evidence-judge' }) : null
        ]),
        x && x.files ? ui.list(x.files.map(function (f) { return ui.row({ icon: 'lock', title: f, mono: true, compact: true }); })) : null,
        ui.dock({
          note: (!can && !elsewhere) ? why : null,
          keys: [ui.key({ icon: 'download', label: s.exportLabel, step: 'bo-evidence-seal', disabled: !can, why: why, whyElsewhere: true })]
        })
      ];
    }
  });

  EW.screen('dispute-tab', {
    area: 'after',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    title: 'BoTabDispute',
    states: {
      'dispute-tab.open': {},
      'dispute-tab.loading': {},
      'dispute-tab.none': {},
      'dispute-tab.ruled': {},
      'dispute-tab.judge-overdue': {}
    },
    render: function (ctx) {
      var d = ctx.d, c = d.card;
      if (d.loading) return [ui.skeleton({ kind: 'detail', rows: 3 })];
      if (!d.dispute) return [orderHead(d.order, c.say, c.shade, { amount: true }), ui.empty({ icon: 'scale', text: t('BoNoDispute') })];
      var claim = ui.group({ title: t('OrdersClaimSection'), body: ui.kvs((d.ruled || d.overdue ? [[t('BoRuleBy'), ui.due(d.ruleBy)]] : []).concat(d.dispute.rows)) });
      if (d.ruled) {
        return [
          orderHead(d.order, c.say, c.shade, { amount: true, line: d.ruled.at }),
          A.splitOf(c.split, c.share),
          ui.list([
            ui.row({ icon: 'scale', title: t('OrdersResult'), value: A.pair(t('PlToBuyer'), c.share), go: 'outcome.ruled' }),
            ui.row({ icon: 'file', title: t('OrdersEntryRuling'), value: t('ExTabDossier'), go: 'export' }),
            ui.row({ icon: 'shield', title: t('OrdersComplain'), go: 'complaint' })
          ]),
          claim
        ];
      }
      return [

        orderHead(d.order, c.say, c.shade, { amount: true, line: d.overdue ? null : A.dueLine('BoRuleBy', d.ruleBy) }),
        d.overdue ? ui.banner({ tone: 'note', head: t('PhoneNoteJudgeOverdue'), keys: [ui.key({ small: true, label: t('BoActAdvance'), go: 'advance.judge-overdue' })] }) : null,
        claim,
        ui.list([
          ui.row({ icon: 'file', title: t('OrdersEvidence'), go: 'evidence-outbox' }),
          ui.row({ icon: 'lock', title: t('SealSection'), go: 'evidence-seal' })
        ]),
        ui.dock({ keys: [ui.key({ label: t('BoActSettle'), go: 'settle' }), ui.key({ label: t('OrdersEvidenceKey'), go: 'evidence.empty' })] })
      ];
    }
  });

  var EX_PICKER = ['export.picker', 'export.picker-nomatch', 'export.missing'];

  EW.screen('export', {
    area: 'after',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    title: 'IdExportGroup',
    local: { chosen: null, typed: null },
    arrive: function (d, state, was) { if (EX_PICKER.indexOf(state) >= 0 && EX_PICKER.indexOf(was) < 0 && was) { d.chosen = null; d.typed = null; } },
    states: {
      'export.unpicked': {},
      'export.loading': {},
      'export.none': {},
      'export.read-fail': {},
      'export.picker': { layout: 'sheet', title: 'ExPickTitle', over: 'export.unpicked' },
      'export.picker-nomatch': { layout: 'sheet', title: 'ExPickTitle', over: 'export.unpicked' },
      'export.missing': { layout: 'sheet', title: 'ExPickTitle', over: 'export.unpicked' },
      'export.busy': {},
      'export.fail': {},
      'export.done-clean': {},
      'export.done-diff': {},
      'export.done-nochain': {},
      'export.done-statement': {},
      'export.piece-fail': {}
    },
    render: function (ctx) {
      var d = ctx.d, e = d.exports;

      if (ctx.is('picker', 'picker-nomatch', 'missing')) {
        var q = d.typed !== null ? d.typed : e.q;
        var unchosen = d.chosen === null;

        var list = function (word) {
          var rows = e.picks.rows.filter(function (r) { return !word || (r.no + ' ' + r.name).toLowerCase().indexOf(word) >= 0; });
          if (!rows.length) return ui.empty({ icon: 'search', text: e.picks.noMatch || t('ExNoMatch') });
          return ui.list(rows.map(function (r) {
            var on = d.chosen === r.instance;
            return ui.row({
              tile: r.name, title: r.name, sub: A.join(r.no, r.at), on: on, chevron: false, trail: on ? EW.icon('check') : null,
              disabled: !!r.missing, why: r.missing,
              onclick: function () { d.chosen = r.instance; ctx.redraw(); }
            });
          }));
        };
        var shown = list(q);
        return [
          ui.field({
            type: 'search', placeholder: t('OrdersSearch'), value: q,
            oninput: function (v) {
              d.typed = String(v || '').trim().toLowerCase();
              var next = list(d.typed);
              if (shown.parentNode) shown.parentNode.replaceChild(next, shown);
              shown = next;
            },
            onenter: function (v) { ctx.step('ex-search', { q: v }); }
          }),
          shown,
          A.keys({
            note: unchosen ? t('ExNoPick') : null,
            main: ui.key({ label: t('ExPickKey'), step: 'ex-pick', args: function () { return { instance: d.chosen }; }, disabled: unchosen, why: t('ExNoPick'), whyElsewhere: true })
          })
        ];
      }

      if (e.picks.loading) return [ui.skeleton({ rows: 3 })];
      if (e.picks.empty) return [ui.empty({ icon: 'orders', text: e.picks.empty })];
      if (e.picks.box) return [ui.banner({ tone: 'bad', head: e.picks.box.head, next: e.picks.box.next, detail: e.picks.box.raw, detailTitle: t('U3RawError'), keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'bo-export' })] })];

      var tab = e.tab;
      var statement = tab === 'statement';
      var so = e.order;
      var busy = !!e.busy;
      var out = [];
      out.push(ui.seg({ label: t('IdExportGroup'), value: tab, step: busy ? null : 'ex-tab', onpick: busy ? function () {} : null, name: 'tab', options: e.tabs, disabled: busy }));
      if (e.said) out.push(ui.said(util.merge(e.said, { rawTitle: t('U3RawError') })));
      var can = statement || !!so;
      var which = !statement && so ? ui.group({
        title: t('OrdersOrder'),
        rows: [ui.row({ tile: so.name, title: so.name, sub: A.join(so.number, so.placed), trail: ui.key({ small: true, label: t('ExChange'), go: 'export.picker', disabled: busy, quiet: true }) })]
      }) : null;

      var done = e.done;

      if (done) {
        var b = done.body;
        var save = function (p) { return function () { ctx.step('ex-save', { name: p.name }); }; };

        out.push(which);
        out.push(ui.result({ tone: b.clean ? 'ok' : 'failed', head: b.title }));
        out.push(ui.group({
          title: t('ExWrote'),
          rows: done.pieces.map(function (p) {
            return p.fail
              ? ui.row({ icon: 'file', title: p.k, sub: t('WAfterPieceFail'), trail: ui.key({ small: true, label: t('FlowRetry'), step: 'ex-run' }) })
              : ui.row({ icon: 'file', title: p.k, sub: p.name, chevron: false, trail: EW.icon('download'), onclick: save(p) });
          })
        }));
        if (b.counts) {
          var tally = ui.box({ dir: 'row', gap: 2, grow: true }, b.counts.map(function (c) {
            return ui.box({ gap: 0 }, ui.text(String(c[1]), { size: 'title', tone: c[1] && c[0] !== t('ExMatch') ? 'warn' : null }), ui.text(c[0], { size: 'cap', tone: 'dim' }));
          }));
          out.push(ui.group({
            title: t('ExChain'), action: ui.tag(b.chain.say, b.chain.shade),
            rows: [ui.row({ title: tally })].concat(b.items.map(function (it) { return ui.row({ title: it.title, sub: it.detail, trail: ui.tag(it.say, it.shade) }); }))
          }));
          if (b.chain.why) out.push(ui.hint(b.chain.why, { icon: 'info' }));
        }
        if (b.rows.length) {
          out.push(ui.group({ title: t('ExResultDossier'), body: ui.kvs(b.rows.map(function (r) { return [r.k, r.quiet ? ui.text(r.v, { size: 'sub', tone: 'dim' }) : r.v]; })) }));
        }
        out.push(ui.dock({ keys: [ui.key({ icon: 'download', label: t('WAfterDownloadAll'), onclick: function () { done.pieces.forEach(function (p) { if (!p.fail) save(p)(); }); } })] }));
        return out;
      }

      out.push(which);

      if (!can) {
        out.push(ui.empty({ icon: 'orders', text: t('ExNoPick'), key: ui.key({ label: t('ExChoose'), go: 'export.picker' }) }));
      } else {
        out.push(ui.group({
          title: t('ExWrote'),
          rows: (statement ? ['ExTabStatement'] : ['TrPieceZip', 'TrPieceOriginal']).map(function (k) {
            return ui.row({ icon: 'file', title: t(k), trail: busy ? ui.spinner(18) : null });
          })
        }));
      }
      out.push(ui.dock({
        note: busy ? ui.live(t('DoingExport')) : null,
        keys: [ui.key({ icon: 'download', label: t('IdExportGroup'), step: 'ex-run', busy: busy, disabled: !can, why: t('ExNoPick'), whyElsewhere: true })],
        below: busy ? t('WBusyLeave') : null
      }));
      return out;
    }
  });

  EW.screen('complaint', {
    area: 'after',
    layout: 'page',
    tab: 'orders',
    back: 'order',
    title: 'OrdersComplain',
    local: function () { return { text: '', files: [], guild: null }; },
    states: {
      'complaint.one-guild': {},
      'complaint.loading': {},
      'complaint.pick-guild': {},
      'complaint.no-guild': {},
      'complaint.guild-read-fail': {},
      'complaint.card-unread': {},
      'complaint.card-none': {},
      'complaint.noname': {},
      'complaint.form': {},
      'complaint.writing': {},
      'complaint.done': {},
      'complaint.fail-text': {},
      'complaint.fail-file': {},
      'complaint.fail-signer': {},
      'complaint.fail-write': {}
    },
    render: function (ctx) {
      var d = ctx.d, c = d.complaint;
      if (!c) return [ui.skeleton({ kind: 'detail', rows: 3 })];
      var out = [], written = c.written;
      if (written) {
        out.push(ui.result({ tone: 'ok', head: t('WAfterCpDone'), sub: t('WAfterCpSendSelf') }));
        out.push(ui.doc({ name: written.file, icon: 'file', sub: t('OrdersComplain') }));
      }
      var judge = ui.kvs([[t('CpJudge'), c.judge], [t('Address'), ui.addr(c.judgeAddress), { stack: true }]]);
      if (!written) out.push(judge);

      if (c.toSaid) {
        out.push(ui.group({ title: t('CpTo'), body: ui.banner({ tone: 'bad', head: c.toSaid.head, next: c.toSaid.next, keys: c.toSaid.retry ? [ui.key({ small: true, label: t('FlowRetry'), step: 'complaint-open' })] : null }) }));
        return out;
      }
      var multi = c.guilds.length > 1;
      if (multi) {
        out.push(ui.group({
          title: t('CpTo'),
          rows: c.guilds.map(function (g, i) {
            var on = d.guild === i;
            return ui.row({ icon: 'shield', title: g.name || g.short, sub: g.short, on: on, chevron: false, trail: on ? EW.icon('check') : null, onclick: function () { d.guild = i; ctx.redraw(); } });
          })
        }));
      }
      var g = c.guilds[multi ? d.guild : 0];
      if (g && !multi) {
        out.push(ui.group({
          title: t('CpTo'),
          body: ui.box({ gap: 2 },
            ui.list([
              ui.row({ icon: 'shield', title: g.name || g.short, sub: g.unread || g.short }),
              g.home ? ui.row({ icon: 'external', title: t('CandsHome'), sub: ui.text(g.home, { ltr: true }), step: 'url-open', args: { url: g.home } }) : null
            ]),
            g.note ? ui.hint(g.note) : null)
        }));
      }

      if (written) {
        out.push(judge);
        out.push(ui.dock({ keys: [ui.key({ icon: 'download', label: t('MsgDownload'), step: 'complaint-save' }), ui.key({ label: t('WizFinish'), back: true })] }));
        return out;
      }

      var writing = ctx.is('writing');
      if (ctx.is('fail-signer')) out.unshift(ui.banner({ tone: 'bad', head: t('ErrECOMPLAINTSIGNER'), next: t('ErrECOMPLAINTSIGNERNext') }));
      if (ctx.is('fail-write')) out.unshift(ui.banner({ tone: 'bad', head: t('ErrECOMPLAINTWRITE'), next: t('WAfterCpWriteNext') }));
      if (ctx.is('fail-file')) out.unshift(ui.banner({ tone: 'bad', head: t('ErrECOMPLAINTFILE'), next: t('ErrECOMPLAINTFILENext') }));
      out.push(ui.card({ body: ui.field({
        label: t('CpText'), type: 'textarea', rows: 4, value: d.text, disabled: writing,
        error: ctx.is('fail-text') ? A.join(t('ErrECOMPLAINTTEXT'), t('ErrECOMPLAINTTEXTNext')) : null,
        oninput: function (v) { d.text = v; }
      }) }));

      var kindOf = function (f) { return (c.kinds.filter(function (k) { return k.word === f.kind; })[0] || c.kinds[c.kinds.length - 1]).label; };
      var files = d.files.map(function (f, i) {
        var bad = d.form.badFile === i;
        return ui.row({
          icon: bad ? 'alert' : 'file', title: f.name, mono: true, danger: bad,
          sub: ui.box({ dir: 'row' }, ui.link({
            label: kindOf(f), icon: 'down', disabled: writing, quiet: true,
            onclick: function (ev) { EW.menu(ev.currentTarget, c.kinds.map(function (k) { return { label: k.label, on: k.word === f.kind, onclick: function () { f.kind = k.word; ctx.redraw(); } }; }), { title: t('CpFiles') }); }
          })),
          trail: writing ? null : ui.iconKey({ icon: 'close', label: t('KitRemove'), onclick: function () { d.files.splice(i, 1); ctx.redraw(); } })
        });
      });
      out.push(ui.group({
        title: t('CpFiles'),
        body: ui.box({ gap: 3 },
          files.length ? ui.list(files) : null,
          writing ? null : ui.file({ label: t('CpAddFile'), hint: files.length ? null : t('CpFilesNone'), onpick: function (f) { d.files.push({ name: f.name, kind: 'other', file: f }); ctx.redraw(); } }))
      }));
      var unpicked = multi && (d.guild === null || d.guild === undefined);
      out.push(ui.dock({
        note: unpicked ? c.pickHint : null,
        keys: [ui.key({ kind: 'main', label: t('CpWrite'), step: 'complaint-write', args: function () { return { text: d.text, files: d.files, guild: d.guild }; }, busy: writing, disabled: unpicked, why: unpicked ? c.pickHint : null, whyElsewhere: true })]
      }));
      return out;
    }
  });
})(window.EW);
