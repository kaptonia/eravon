(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t, merge = EW.util.merge;
  function seatWord(seat) { return t(seat === 'buyer' ? 'IdSeatGrantee' : (seat === 'seller' ? 'IdSeatAuthor' : 'PlCands')); }
  function nameSeat(p) {
    var seat = seatWord(p.seat);
    if (p.me) return t('MsgMe');
    if (!p.label) return p.address ? t('WMsgDot', ui.short(p.address), seat) : seat;
    return p.label.indexOf(seat.replace(/[\u2066-\u2069]/g, '')) >= 0 ? p.label : t('WMsgDot', p.label, seat);
  }
  function seatName(p) {
    var seat = seatWord(p.seat), bare = String(p.label || '').replace(seat.replace(/[\u2066-\u2069]/g, ''), '').replace(/^[\s·]+/, '');
    return bare ? t('WMsgSeatName', seat, bare) : seat;
  }
  function two(n) { return (n < 10 ? '0' : '') + n; }
  function clock(secs) { var d = new Date(secs * 1000); return two(d.getHours()) + ':' + two(d.getMinutes()); }
  function dayOf(secs) { var d = new Date(secs * 1000); return d.getFullYear() + '-' + two(d.getMonth() + 1) + '-' + two(d.getDate()); }
  function dayWord(h) {
    var d = dayOf(h);
    if (d === EW.today()) return t('DateToday');
    if (d === EW.today(1)) return t('WMsgYesterday');
    return t('MsgDay', Number(d.slice(5, 7)), Number(d.slice(8)));
  }
  function sizeWord(bytes) {
    return bytes >= 1048576 ? (bytes / 1048576).toFixed(1) + ' MiB' : Math.max(1, Math.ceil(bytes / 1024)) + ' KiB';
  }
  function relayDown(s) {
    var list = (s.status && s.status.inbox) || [];
    return list.length > 0 && list.every(function (x) { return x.live === 'unreachable'; });
  }
  function relayConnecting(s) {
    var list = (s.status && s.status.inbox) || [];
    return list.length > 0 && !list.some(function (x) { return x.live === 'ok'; }) && list.some(function (x) { return x.live === 'connecting'; });
  }
  function inboxRow(c) {
    var last = c.last, hot = !!c.unread;
    var who = last.from.me ? t('MsgMe') : last.from.label;
    var name = ui.text(c.title || t('BoUntitled'), { strong: hot, tag: 'span' });
    var line = ui.text(t('WMsgAfterDot', t(c.line === 'judge' ? 'PlCands' : 'MsgLineAll')), { tone: 'faint', tag: 'span' });
    return ui.row({
      tile: c.line === 'judge' ? { icon: 'scale' } : c.face,
      title: [name, line],
      sub: ui.text(who ? t('WMsgDot', who, last.say) : last.say, { strong: hot, tag: 'span' }),

      trail: ui.box({ gap: 1, align: 'end' }, ui.text(dayOf(last.at) === EW.today() ? clock(last.at) : dayWord(last.at), { size: 'cap', tone: hot && !c.muted ? 'accent' : 'dim', tag: 'span' }),
        hot ? ui.badge(c.unread, { muted: c.muted }) : ui.text('\u00a0', { size: 'cap', tag: 'span' })),
      chevron: false, clamp: true, sel: 'chat:' + c.instance + ':' + c.line,
      step: 'home-order', args: { instance: c.instance, line: c.line }
    });
  }

  EW.screen('msg-inbox', {
    area: 'msg',
    layout: 'tab',
    tab: 'messages',
    title: 'BoTabMessages',
    states: {
      'msg-inbox.ok': {},
      'msg-inbox.unread': {},
      'msg-inbox.muted': {},
      'msg-inbox.loading': {},
      'msg-inbox.receiving': {},
      'msg-inbox.empty': {},
      'msg-inbox.fail': {},
      'msg-inbox.not-set-up': {},
      'msg-inbox.master-off': {},
      'msg-inbox.relay-down': {}
    },
    render: function (ctx) {
      var s = ctx.d.shown, box = s.inbox, out = [];
      if (!box) return ui.skeleton({ rows: 3 });
      if (box.refused) return ui.banner({ tone: 'bad', head: box.said, keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'msg-inbox' })] });
      if (relayDown(s)) {
        out.push(ui.banner({ tone: 'bad', head: t('WMsgRelayDown'), keys: [
          ui.key({ small: true, label: t('FlowRetry'), step: 'msg-status' }),
          ui.key({ small: true, label: t('MsgRelays'), go: 'set-stations' })] }));
      } else if (!box.setUp) {
        out.push(ui.banner({ tone: 'note', head: t('MsgSetUpTitle'), next: t('MsgSetUpSub'), keys: [ui.key({ small: true, label: t('MsgSetUpKey'), step: 'set-messages' })] }));
      } else if (s.status && s.status.on === false) {
        out.push(ui.banner({ tone: 'note', head: t('MsgMasterOffTitle'), next: t('MsgMasterOffSub'), keys: [ui.key({ small: true, label: t('PhoneAllowGo'), go: 'set-stations' })] }));
      }
      if (s.pulling) out.push(ui.box({ dir: 'row', justify: 'middle' }, ui.live(t('WMsgFetching'))));
      var rows = (box.conversations || []).map(inboxRow);
      out.push(rows.length ? ui.group({ rows: rows }) : ui.empty({ icon: 'messages', text: t('MsgEmpty') }));

      out.push(ui.text(t('WMsgOpenOnly'), { size: 'cap', tone: 'dim', center: true }));
      return out;
    }
  });
  function systemWord(m) {
    var e = m.system, who = e.seat ? seatWord(e.seat) : '';
    if (e.event === 'setUpDone') return t('MsgSetUpDone');
    if (e.event === 'judgeOn') return t('MsgJudgeOn');
    if (e.event === 'judgeSwap') return t('MsgJudgeSwap');
    if (e.event === 'selfClosed') return t('MsgSelfClosed');
    if (e.event === 'selfReopened') return t('MsgSelfReopened');
    if (e.event === 'memberClosed') return t('MsgMemberClosed', who);
    if (e.event === 'memberReopened') return t('MsgMemberReopened', who);
    if (e.event === 'evSent') return t('MsgEvSentSys', who);
    return t('WMsgAway', e.n);
  }
  function withAway(s, list) {
    var lock = s.lock;
    if (!lock || lock.length !== 2) return list;
    var n = list.filter(function (m) { return !m.from.me && m.kind !== 'system' && m.at >= lock[0] && m.at <= lock[1]; }).length;
    return n ? list.concat([{ id: 'lock', at: lock[1], kind: 'system', system: { event: 'lockCatch', n: n }, from: {} }]) : list;
  }
  function sheetFor(m) {
    var bad = m.delivery.to.filter(function (x) { return x.said; })[0];
    if (!bad) return 'chat-delivery.ok';
    return bad.settings ? 'chat-delivery.files' : 'chat-delivery.failed';
  }
  function deliveryNode(m) {
    var dl = m.delivery, to = dl.to;
    if (dl.sending) return ui.live(ui.text(t('MsgSending'), { size: 'cap', tag: 'span' }));
    var bad = to.filter(function (x) { return x.said; })[0], waits = to.some(function (x) { return x.state === 'waiting'; });
    var got = !bad && !waits && to.every(function (x) { return x.state === 'received'; });
    var word = bad ? bad.said : t(waits ? 'HideWaitsSeller' : (got ? 'MsgGot' : 'MsgDelivered'));
    var el = ui.link({ label: ui.box({ dir: 'row', gap: 1 }, got ? null : ui.text(word, { size: 'cap', tone: bad && bad.hard ? 'bad' : 'dim', tag: 'span' }), bad ? null : ui.text(EW.icon('check', 16), { tone: got ? 'dim' : 'faint', tag: 'span' })),
      go: sheetFor(m), goArgs: { m: m.id } });
    el.setAttribute('aria-label', t('WMsgDot', t('MsgDeliveryTitle'), word));
    return el;
  }
  function fileBody(m, s) {
    var f = m.file, size = sizeWord(f.bytes), sub = size, trail = null, extra = null;
    var mv = (s.moving || []).filter(function (x) { return x.id === m.id; })[0];
    if (mv) {
      sub = t('MsgMovedShare', mv.percent, size);
      extra = ui.progress(mv.percent, t('MsgUploading'));
    } else if (s.fetching === m.id) {
      sub = t('MsgDownloading'); trail = ui.spinner(18);
    } else if (f.state === 'new' || f.state === 'fetched') {
      if (f.state === 'fetched') sub = t('MsgSaved', size);
      trail = ui.iconKey({ icon: 'download', label: t('MsgDownload'), step: 'msg-fetch', args: { id: m.id } });
    } else if (f.state === 'bad') {
      extra = ui.text(t('MsgFileBad'), { size: 'sub', tone: 'bad' });
    } else if (f.state === 'gone') {
      extra = ui.text(t('MsgFileGone'), { size: 'sub', tone: 'dim' });
    }
    return ui.box({ gap: 2 }, ui.row({ icon: 'file', title: f.name, sub: EW.h('bdi', null, sub), trail: trail, compact: true }), extra);
  }
  function cardHead(icon, word, trail) {
    return ui.box({ dir: 'row', gap: 2, justify: trail ? 'between' : null }, ui.box({ dir: 'row', gap: 2 }, EW.icon(icon, 16), ui.text(word, { strong: true })), trail);
  }
  function shipBody(m) {
    var st = m.shipTo;
    function val(field) { var r = st.rows.filter(function (x) { return x.field === field; })[0]; return r ? r.value : ''; }
    if (!st.current) {
      return ui.box({ gap: 1 },
        cardHead('pin', t('ShipOne'), ui.text(t('ShipOld'), { size: 'cap', tone: 'dim' })),
        ui.text(t('WMsgDot', t('WMsgDot', val('name'), val('city')), val('line1')), { size: 'sub', tone: 'dim' }));
    }
    return ui.box({ gap: 2 },
      cardHead('pin', t('ShipOne'), m.from.me ? null : ui.key({ kind: 'text', small: true, label: t('ShipCopyAll'), onclick: function () { EW.copy(st.formatted); } })),
      st.rows.map(function (r) { return ui.box({ dir: 'row', gap: 4, justify: 'between', align: 'baseline' }, ui.text(r.label, { size: 'sub', tone: 'dim', tag: 'span' }), ui.text(EW.h('bdi', null, r.value), { size: 'sub', tag: 'span' })); }));
  }
  function evBody(m) {
    var ev = m.evidence;
    return ui.box({ gap: 1 },
      cardHead('shield', t('OrdersEvidence')),
      ui.text(ev.files ? t('MsgEvNF', ev.messages, ev.files) : t('MsgEvN', ev.messages), { size: 'sub', tone: 'dim' }));
  }
  function isAlone(m) { return !!m.hidden && m.hidden.content === false; }
  function pickable(m) { return !isAlone(m) && !m.shipTo && (m.kind === 'text' || m.kind === 'file'); }
  function bubbleOf(m, ctx, s, named, timed) {
    if (m.kind === 'system') return ui.bubble({ system: true, text: systemWord(m) });
    var me = m.from.me, o = { me: me, at: timed ? clock(m.at) : null, fresh: !!m.fresh }, picks = s.picking && pickable(m);

    if (named) {
      o.from = m.from.former ? ui.box({ dir: 'row', gap: 2 }, ui.text(nameSeat(m.from), { size: 'cap', tone: 'dim' }), ui.tag(t('MsgFormerJudge'))) : nameSeat(m.from);
    }
    if (isAlone(m)) {
      o.body = ui.box({ gap: 1 },
        ui.text(t(m.hidden.of === 'file' ? 'HideSentFile' : (m.hidden.of === 'address' ? 'HideSentAddress' : 'HideSentText'))),
        ui.text(t('HideNotCome'), { size: 'sub', tone: 'dim' }));
    } else if (m.shipTo) o.body = shipBody(m);
    else if (m.kind === 'file') o.body = fileBody(m, s);
    else if (m.kind === 'evidence') o.body = evBody(m);
    else o.text = EW.h('bdi', null, m.text);

    if (!s.picking) {
      if (m.kind === 'evidence') o.state = m.evidence.chained ? t('MsgEvOnChain') : ui.live(ui.text(t('QueueWaiting'), { size: 'cap', tag: 'span' }));
      else if (me && m.delivery) o.state = deliveryNode(m);
    }

    if (m.hidden && !isAlone(m)) {
      o.state = ui.box({ dir: 'row', gap: 2, wrap: true, justify: me ? 'tail' : null }, o.state,
        ui.box({ dir: 'row', gap: 1 }, EW.icon('eye-off', 16), ui.text(t('HideMark'), { size: 'cap', tone: 'dim', tag: 'span' })));
    }
    if (!picks) return ui.bubble(o);

    var tick = ui.check({ label: '', checked: s.picked.indexOf(m.id) >= 0, onchange: function () { ctx.step('msg-pick', { id: m.id }); } });
    tick.input.setAttribute('aria-label', t('WMsgDot', clock(m.at), m.kind === 'file' ? m.file.name : m.text));
    return ui.box({ dir: 'row', gap: 1, align: 'center', justify: me ? 'between' : null }, tick, ui.bubble(o));
  }
  function face(m) {
    return ui.face({ icon: m.from.seat === 'judge' ? 'scale' : 'store', label: nameSeat(m.from), go: 'chat-member.ok', goArgs: { seat: m.from.seat } });
  }
  var NEAR = 720;
  function bubbles(ctx, s) {
    var out = [], day = null, lined = false, run = null;
    function close() {
      if (!run) return;
      var r = run; run = null;
      var nodes = r.list.map(function (m, i) {
        var next = r.list[i + 1];
        return bubbleOf(m, ctx, s, r.faced && i === 0, !next || next.at - m.at > NEAR);
      });
      if (r.faced && !s.picking) out.push(ui.box({ dir: 'row', gap: 2, align: 'end' }, face(r.list[0]), ui.chat(nodes)));
      else out = out.concat(nodes);
    }

    withAway(s, s.list.messages).slice().sort(function (a, b) { return a.at - b.at; }).forEach(function (m) {
      if (dayOf(m.at) !== day) { close(); day = dayOf(m.at); out.push(ui.bubble({ system: true, text: dayWord(m.at) })); }
      if (m.unread && !m.from.me && !lined) {
        close(); lined = true;
        out.push(ui.rule(t('MsgRemind')));
      }
      if (m.kind === 'system') { close(); out.push(bubbleOf(m, ctx, s)); return; }
      var who = m.from.address + (m.from.former ? ':former' : '');
      if (run && run.who !== who) close();
      if (!run) run = { who: who, faced: !m.from.me && s.line === 'all', list: [] };
      run.list.push(m);
    });
    close();
    return out;
  }
  function takeFile(f, max, words) {
    EW.host.pages.chat.words = words;
    EW.host.pages.chat.local.tried = false;
    setLocal({ file: { name: f.name, bytes: f.size, why: f.size > max ? 'over' : '', data: f } });
  }
  function setLocal(more) { EW.host.put('chat', { local: merge(EW.host.pages.chat.local, more) }); }
  function askFile(max, words) {
    var inp = EW.h('input', { type: 'file' });
    inp.addEventListener('change', function () { if (inp.files && inp.files[0]) takeFile(inp.files[0], max, words()); });
    inp.click();
  }
  function dockOf(ctx, d) {
    var s = d.shown, loc = d.local, lines = s.lines, out = [], comp = null;
    if (s.picking) {
      return ui.dock({ keys: [
        ui.key({ label: t('CfBack'), onclick: function () { ctx.step('msg-pick', { off: true }); } }),
        ui.key({ label: t('MsgEvShort'), disabled: !s.picked.length, why: t('MsgSelHint'), whyElsewhere: true, go: 'chat-evidence.quoting' })
      ] });
    }
    if (!lines.receiving) return ui.dock({ note: t('MsgStateClosed'), keys: [ui.key({ label: t('DoCliAloneOn'), step: 'msg-receiving', args: { on: true } })] });

    if (s.below) out.push(ui.box({ dir: 'row', justify: 'middle' }, ui.key({ small: true, icon: 'down', label: t('MsgBelow', s.below), step: 'msg-read' })));
    if (relayDown(s)) {
      out.push(ui.banner({ tone: 'bad', head: t('WMsgRelayDown'), keys: [
        ui.key({ small: true, label: t('FlowRetry'), step: 'msg-status' }),
        ui.key({ small: true, label: t('MsgRelays'), go: 'set-stations' })] }));
    } else if (relayConnecting(s)) {
      out.push(ui.box({ dir: 'row', justify: 'middle' }, ui.live(t('OrdersWordReading'))));
    }

    var f = loc.file;
    if (f) {
      var noServer = ctx.is('file-no-server');
      var err = f.why === 'over' ? t('ErrEMSGTOOLARGE') : (f.why === 'unreadable' ? t('MsgPickFailed') : '');
      if (noServer) out.push(ui.banner({ tone: 'bad', head: t('ErrEMSGNOFILES'), keys: [ui.key({ small: true, label: t('PhoneAllowGo'), go: 'set-stations' })] }));
      out.push(ui.doc({ icon: 'file', name: f.name, sub: err ? ui.text(err, { size: 'sub', tone: 'bad', tag: 'span' }) : sizeWord(f.bytes),
        trail: ui.iconKey({ icon: 'close', label: t('KitRemove'), onclick: function () { setLocal({ file: null, tried: false }); } }) }));
      return ui.dock({ body: out, keys: [ui.key({ kind: 'main', label: t('MsgSend'), step: 'msg-send-file', args: function () { return { name: f.name, size: f.bytes, file: f.data }; }, disabled: !!err, why: err, whyElsewhere: true })] });
    }

    var unsent = s.unsentSaid ? ui.text(s.unsentSaid, { size: 'sub', tone: 'bad', center: true }) : null;
    if (unsent) out.push(unsent);
    if (loc.hideAsked && !lines.judgeAccepted) out.push(ui.text(t('HideAfterAccept'), { size: 'sub', tone: 'dim', center: true }));
    if (loc.hide) out.push(ui.box({ dir: 'row', justify: 'middle' }, ui.hint(t('HideMark'), { icon: 'eye-off' })));

    function typed() { return comp.querySelector('textarea').value; }

    var noJudgeEver = s.ended && !lines.judgeAccepted, canShip = !noJudgeEver && !s.noShip && s.line === 'all';
    function pickFile() { askFile(s.fileMax, typed); }
    var more = canShip
      ? ui.iconKey({ icon: 'plus', label: t('WMsgAdd'), onclick: function (ev) {
          EW.menu(ev.currentTarget, [
            { icon: 'attach', label: t('WMsgFile'), onclick: pickFile },
            { icon: 'pin', label: t('ShipOne'), sub: lines.judgeAccepted ? null : t('ShipAfterAccept'), disabled: !lines.judgeAccepted, onclick: function () { d.words = typed(); }, go: 'ship-send' }
          ]);
        } })
      : ui.iconKey({ icon: 'attach', label: t('MsgAttach'), onclick: pickFile });
    comp = ui.composer({
      placeholder: t('MsgHint'), sendLabel: t('MsgSend'), value: d.words || s.unsent, step: 'msg-send', args: { hidden: !!loc.hide }, tools: more, onsend: function () { d.words = ''; }
    });
    comp.querySelector('textarea').addEventListener('input', function (ev) { d.words = ev.target.value; });
    if (unsent) {
      comp.querySelector('textarea').addEventListener('input', function () { if (unsent.parentNode) unsent.parentNode.removeChild(unsent); });
    }

    if (!noJudgeEver && s.line === 'all') {
      comp.insertBefore(ui.iconKey({ icon: loc.hide ? 'eye-off' : 'eye', label: t('HideOn'), mark: loc.hide ? 'warn' : null,
        onclick: function () {
          d.words = typed();
          if (loc.hide) setLocal({ hide: false, hideAsked: !lines.judgeAccepted });
          else setLocal({ hide: !!lines.judgeAccepted, hideAsked: !lines.judgeAccepted });
        } }), comp.lastChild);
    }
    out.push(comp);

    var area = ui.dock({ body: out });

    area.addEventListener('dragover', function (ev) { ev.preventDefault(); });
    area.addEventListener('drop', function (ev) {
      ev.preventDefault();
      var list = ev.dataTransfer && ev.dataTransfer.files;
      if (list && list[0]) takeFile(list[0], s.fileMax, typed());
    });
    return area;
  }
  function openMore(ctx, src) {
    var lines = ctx.d.shown.lines;
    EW.menu(src, [
      { icon: 'bell', label: t('MsgMute'), on: !!lines.muted, step: 'msg-mute', args: { on: !lines.muted } },
      { icon: 'scale', label: t('MsgMoreEvidence'), step: 'msg-pick' },
      lines.receiving === false ? null : { icon: 'close', label: t('MsgMoreClose'), danger: true, go: 'chat-close.ask' }
    ]);
  }
  function convTitle(s) {
    var c = ((s.inbox && s.inbox.conversations) || []).filter(function (x) { return x.instance === s.instance; })[0];
    return (c && c.title) || s.title || t('BoUntitled');
  }
  function peersOf(s) { return s.lines.members.filter(function (m) { return !m.me && m.lines.indexOf(s.line) >= 0; }); }
  function peersLine(s) {
    var nodes = [];
    peersOf(s).forEach(function (m, i) {
      if (i) nodes.push(ui.text(t('WMsgMid'), { size: 'cap', tone: 'faint', tag: 'span' }));
      nodes.push(ui.link({ label: ui.text(seatName(m), { size: 'cap', tone: 'faint', tag: 'span' }), go: 'chat-member.ok', goArgs: { seat: m.seat } }));
    });
    return ui.box({ dir: 'row', gap: 1 }, nodes);
  }
  function offLines(s) {
    var out = peersOf(s).filter(function (m) { return m.state === 'none' || m.state === 'closed'; }).map(function (m) {
      return ui.text(t('WMsgDot', seatName(m), t(m.state === 'none' ? 'MsgStateNone' : 'MsgStateClosed')), { size: 'cap', tone: 'warn', center: true });
    });
    if (s.lines.muted) out.push(ui.text(t('WMsgMuted'), { size: 'cap', tone: 'dim', center: true }));
    return out.length ? ui.box({ gap: 0 }, out) : null;
  }
  var ONE_MORE = /^chat\.(msg-(sending|delivered|received|hidden|hidden-waiting)|file-(uploading|sent)|ev-card-(waiting|chained)|ship-card)$/;

  EW.screen('chat', {
    area: 'msg',
    layout: 'page',
    tail: true,
    get inplace() { var c = EW.router.cur; return !!c && ONE_MORE.test(c.state); },
    tab: 'messages',
    back: 'msg-inbox',
    local: function () { return { words: '', local: { file: null, hide: false, hideAsked: false } }; },
    arrive: function (d, state) { if (/file-(uploading|sent)$/.test(state)) d.local.file = null; if (/msg-hidden/.test(state)) d.local.hide = false; },
    title: function (ctx) {
      var s = ctx.d.shown;
      if (s.picking) return s.picked.length ? t('MsgSelN', s.picked.length) : t('MsgSelHint');

      var talk = s.lines && !s.lines.refused && s.lines.setUp && s.lines.on;
      return ctx.narrow || !talk ? convTitle(s) : [convTitle(s), peersLine(s)];
    },
    sub: function (ctx) {
      var s = ctx.d.shown;
      return ctx.narrow && !s.picking && s.lines && !s.lines.refused && s.lines.setUp && s.lines.on ? peersLine(s) : null;
    },
    sel: function (ctx) { return 'chat:' + ctx.d.shown.instance + ':' + ctx.d.shown.line; },
    actions: function (ctx) {
      var s = ctx.d.shown, lines = s.lines;
      if (!lines || lines.refused || !lines.setUp || !lines.on || s.picking) return [];
      return [ui.iconKey({ icon: 'more', label: t('PhoneMore'), onclick: function (ev) { openMore(ctx, ev.currentTarget); } })];
    },
    states: {
      'chat.all': {},
      'chat.judge': {},
      'chat.loading': {},
      'chat.receiving': {},
      'chat.fail-no-case': {},
      'chat.fail-chain-unread': {},
      'chat.fail-not-member': {},
      'chat.not-set-up': {},
      'chat.setting-up': {},
      'chat.set-up-fail': {},
      'chat.master-off': {},
      'chat.members': {},
      'chat.empty': {},
      'chat.list-fail': {},
      'chat.new-line': {},
      'chat.below': {},
      'chat.msg-text': {},
      'chat.msg-former-judge': {},
      'chat.msg-sending': {},
      'chat.msg-delivered': {},
      'chat.msg-received': {},
      'chat.msg-failed': {},
      'chat.msg-peer-none': {},
      'chat.msg-peer-closed': {},
      'chat.msg-unsent': {},
      'chat.ended': {},
      'chat.msg-hidden': {},
      'chat.msg-hidden-waiting': {},
      'chat.msg-alone': {},
      'chat.file-uploading': {},
      'chat.file-sent': {},
      'chat.file-no-server': {},
      'chat.file-new': {},
      'chat.file-downloading': {},
      'chat.file-fetched': {},
      'chat.file-bad': {},
      'chat.file-gone': {},
      'chat.msg-system': {},
      'chat.msg-away': {},
      'chat.ship-card': {},
      'chat.ship-card-old': {},
      'chat.ev-card-waiting': {},
      'chat.ev-card-chained': {},
      'chat.muted': {},
      'chat.closed': {},
      'chat.picking': {},
      'chat.relay-down': {},
      'chat.relay-connecting': {}
    },
    render: function (ctx) {
      var d = ctx.d, s = d.shown, loc = d.local, lines = s.lines, out = [];
      if (!lines) return ui.loading(t('OrdersWordReading'));

      if (lines.refused) {
        return [ui.intro({ icon: 'messages', title: lines.said, sub: lines.next }), ui.dock({ keys: [ui.key({ label: t('FlowRetry'), step: 'msg-list' })] })];
      }

      if (!lines.setUp) {
        return [
          ui.intro({ icon: 'messages', title: t('MsgSetUpTitle'), sub: t('MsgSetUpSub') }),
          ui.dock({ keys: [ui.key({ kind: 'main', label: t(s.settingUp ? 'MsgSettingUp' : 'MsgSetUpKey'), step: 'set-messages', busy: s.settingUp })],
            below: s.setUpSaid ? ui.text(s.setUpSaid, { size: 'sub', tone: 'bad', center: true }) : null })
        ];
      }
      if (!lines.on) {
        return [ui.intro({ icon: 'bell', title: t('MsgMasterOffTitle'), sub: t('MsgMasterOffSub') }), ui.dock({ keys: [ui.key({ label: t('PhoneAllowGo'), go: 'set-stations' })] })];
      }

      if (lines.lines.length > 1) {
        out.push(ui.sticky(ui.seg({ value: s.line, step: 'msg-line', name: 'line', options: lines.lines.map(function (l) {
          return { id: l.line, label: ui.box({ dir: 'row', gap: 1 }, t(l.line === 'judge' ? 'PlCands' : 'MsgLineAll'), l.unread ? ui.badge(l.unread) : null) };
        }) })));
      }

      out.push(offLines(s));
      if (s.pulling) out.push(ui.box({ dir: 'row', justify: 'middle' }, ui.live(t('WMsgFetching'))));
      var list = s.list;
      if (!list) out.push(ui.loading(t('OrdersWordReading')));
      else if (list.refused) out.push(ui.banner({ tone: 'bad', head: list.said, keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'msg-list' })] }));
      else if (!list.messages.length) out.push(ui.empty({ icon: 'messages', text: t('MsgEmpty') }));
      else out.push(ui.chat(bubbles(ctx, s)));
      if (!list || !list.refused) out.push(dockOf(ctx, d));
      return out;
    }
  });

  EW.screen('chat-member', {
    area: 'msg',
    layout: 'sheet',
    over: 'chat.all',
    back: 'chat.all',
    title: 'CandsRename',
    local: { draft: null },
    states: {
      'chat-member.ok': {},
      'chat-member.saving': { locked: true }
    },
    render: function (ctx) {
      var d = ctx.d, s = d.shown, seat = ctx.args.seat || 'seller';
      var m = ((s.lines && s.lines.members) || []).filter(function (x) { return x.seat === seat; })[0];
      if (!m) return ui.empty({ text: t('HomeNone') });
      var val = d.draft !== null ? d.draft : m.label;
      function helpWord(v) { return t(String(v).trim() ? (m.inBook ? 'BookInBook' : 'BookWillSave') : (m.inBook ? 'BookWillRemove' : 'BookWillSave')); }
      var help = ui.text(helpWord(val), { size: 'sub', tone: 'dim' });
      var seatOf = seatWord(m.seat), whole = m.label && nameSeat(m) === m.label;
      return [
        ui.row({ tile: m.label || seatOf, title: m.label || seatOf, sub: m.label && !whole ? seatOf : null }),
        ui.addr(m.address, { block: true }),
        ui.box({ gap: 2 },
          ui.field({ label: t('BookColName'), value: val, disabled: !!s.busy, oninput: function (v) { d.draft = v; help.textContent = helpWord(v); } }),
          help),
        ui.foot({ keys: [
          ui.key({ label: t('CfBack'), back: true, disabled: !!s.busy, quiet: true }),
          ui.key({ kind: 'main', label: t('ReadNetSave'), step: 'order-label', busy: !!s.busy,
            args: function () { return { seat: seat, label: d.draft !== null ? d.draft : m.label }; } })
        ] })
      ];
    }
  });
  function deliveryOf(s, id) {
    var list = ((s.list && s.list.messages) || []).filter(function (m) { return m.from.me && m.delivery; });
    return list.filter(function (m) { return m.id === id; })[0] || list[list.length - 1] || null;
  }

  EW.screen('chat-delivery', {
    area: 'msg',
    layout: 'sheet',
    over: 'chat.all',
    back: 'chat.all',
    title: 'MsgDeliveryTitle',
    states: {
      'chat-delivery.ok': {},
      'chat-delivery.failed': {},
      'chat-delivery.resending': {},
      'chat-delivery.files': {}
    },
    render: function (ctx) {
      var s = ctx.d.shown, m = deliveryOf(s, ctx.args.m);
      if (!m) return ui.empty({ text: t('MsgEmpty') });
      var rows = m.delivery.to.map(function (x) {
        var word = x.state === 'waiting' ? t('HideWaitsSeller') : (x.said || t(x.state === 'received' ? 'MsgGot' : (x.state === 'delivered' ? 'MsgDelivered' : 'MsgSending')));
        var resending = s.resending && s.resending.to === x.address;
        var keys = [];
        if (resending) keys.push(ui.busy(t('MsgResending')));
        else {
          if (x.resend) keys.push(ui.key({ small: true, label: t('MsgResend'), step: 'msg-resend', args: { message: m.id, to: x.address },
            disabled: !!s.resending, why: t('MsgResending'), whyElsewhere: true }));
        }
        return ui.row({ tile: x.label || seatWord(x.seat), title: nameSeat(x), sub: x.hard && !resending ? ui.text(word, { size: 'sub', tone: 'bad' }) : word,
          trail: keys.length ? ui.box({ dir: 'row', gap: 2 }, keys) : null });
      });

      return [ui.list(rows), ui.hint(t('MsgDeliveryNote'), { icon: 'info' }),
        m.delivery.to.some(function (x) { return x.settings; }) ? ui.foot({ stack: true, keys: [ui.key({ label: t('PhoneAllowGo'), go: 'set-stations' })] }) : null];
    }
  });

  EW.screen('chat-close', {
    area: 'msg',
    layout: 'sheet',
    over: 'chat.all',
    back: 'chat.all',
    title: 'MsgCloseQ',
    states: {
      'chat-close.ask': {}
    },
    render: function () {
      return [
        ui.text(t('MsgCloseSub')),
        ui.foot({ keys: [
          ui.key({ label: t('CfBack'), back: true }),
          ui.key({ kind: 'main', danger: true, label: t('MsgCloseKey'), step: 'msg-receiving', args: { on: false } })
        ] })
      ];
    }
  });

  EW.screen('chat-evidence', {
    area: 'msg',
    layout: 'sheet',
    over: 'chat.picking',
    back: 'chat.all',
    title: function (ctx) {
      var n = ctx.d.shown.picked.length;
      return t('MsgEvT', n || 2);
    },
    states: {
      'chat-evidence.quoting': {},
      'chat-evidence.ready': {},
      'chat-evidence.fee-short': {},
      'chat-evidence.refused': {},
      'chat-evidence.sending': { locked: true }
    },
    render: function (ctx) {
      var s = ctx.d.shown, q = s.quote, busy = !!s.busy;
      var refused = q && q.refused ? q : null;
      var fee = q && !refused ? q.fee : null;
      var short = fee && fee.short ? fee.short : '';
      var files = q && q.files ? Math.max(0, q.files.length - 1) : 0;
      var content = (!q || refused) ? t('MsgEvTaking') : (files ? t('WMsgSemi', t('MsgEvPaper'), t('MsgEvFiles', files)) : t('MsgEvPaper'));
      var picked = s.picked;
      var anyHidden = ((s.list && s.list.messages) || []).some(function (m) { return picked.indexOf(m.id) >= 0 && m.hidden; });
      var main;
      if (short) main = ui.key({ kind: 'main', label: t('WMsgFeeTopUp'), go: 'fee-gate' });
      else main = ui.key({ kind: 'main', label: t('OrdersEvidenceKey'), step: 'msg-evidence', args: { send: true }, busy: busy,
        disabled: !q || !!refused, why: refused ? refused.said : t('MsgEvFeeReading'), whyElsewhere: true });
      return [
        refused ? ui.banner({ tone: 'bad', head: refused.said, next: refused.next, keys: [ui.key({ small: true, label: t('FlowRetry'), step: 'msg-evidence' })] }) : null,
        ui.confirm({
          rows: [
            [t('DataContent'), content],
            [t('MsgEvTo'), t('MsgEvToJudge')],
            [t('SetTokensFromChain'), t('MsgEvChainOne')],
            [t('WlFee'), refused ? null : (fee ? (fee.fee || fee.unread) : ui.busy(t('MsgEvFeeReading')))]
          ].filter(function (r) { return r[1] !== null; }),
          feeShort: short || null,
          note: anyHidden ? t('HideWillShow') : null
        }),
        busy ? ui.busy(t('MsgEvTaking')) : null,
        ui.foot({ stack: !!short, keys: [ui.key({ label: t('CfBack'), back: true, disabled: busy, quiet: true }), main] })
      ];
    }
  });
})(window.EW);
