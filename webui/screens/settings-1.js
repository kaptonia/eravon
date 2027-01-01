(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;
  function dot() {
    var parts = Array.prototype.filter.call(arguments, Boolean);
    return parts.reduce(function (a, b) { return t('WSetDot', a, b); });
  }
  function red(text) { return ui.text(text, { tag: 'span', tone: 'bad' }); }
  function warn(text) { return ui.text(text, { tag: 'span', tone: 'warn' }); }
  var SECTION = {
    ship: { icon: 'pin', go: 'ship-book' },
    display: { icon: 'eye' },
    network: { icon: 'globe' },
    stations: { icon: 'link' },
    notify: { icon: 'bell' },
    security: { icon: 'shield' },
    agent: { icon: 'key', go: 'agent-keys' },
    data: { icon: 'box' },
    about: { icon: 'info' }
  };

  EW.screen('settings', {
    area: 'settings',
    layout: 'tab',
    tab: 'settings',
    title: 'NavSettings',
    actions: function () { return [ui.iconKey({ icon: 'lock', label: t('NavLock'), step: 'Lock' })]; },
    states: {
      'settings.normal': {},
      'settings.loading': {},
      'settings.backed': {},
      'settings.stale': {}
    },
    render: function (ctx) {
      if (ctx.is('loading')) return [ui.skeleton({ kind: 'detail', rows: 2 }), ui.skeleton({ rows: 4 })];
      var d = ctx.d, b = d.shown.backup;
      var address = ctx.vault.anchor;

      var held = d.homeChains.filter(function (c) { return parseFloat(c.gasSay) > 0; })[0];
      var none = d.homeChains.length > 0 && d.homeChains.every(function (c) { return parseFloat(c.gasSay) === 0; });
      var stale = b.staleOrders > 0;

      var look = EW.env.mode === 'dark' ? 'AppearanceDark' : (EW.env.mode === 'light' ? 'AppearanceLight' : 'ZoneSystem');
      var nodes = ctx.shell.nodes;
      function shade(s) { return d.shown.net.some(function (n) { return n.shade === s; }); }
      var off = (nodes.length && nodes.every(function (n) { return n.state === 'down'; })) || shade('bad');
      var now = {
        display: t(look),
        network: off || shade('ok') ? ui.live(t(off ? 'PhoneNetOffline' : 'PhoneNetOnline'), { tone: off ? 'bad' : 'ok', still: true }) : t('WNotRead'),
        notify: d.shown.notify.bound ? t('On') : t('Off'),
        about: d.shown.version
      };

      var out = [

        ui.list([ui.row({ lead: ui.tile({ icon: 'key' }, true), title: ui.text(ui.short(address), { tag: 'span', size: 'body', strong: true }), sub: t('WlCurrent'), sel: 'key-balance', go: 'key-balance' })]),
        ui.group({ rows: [
          ui.row({ icon: 'wallet', title: t('WSetKeyBalance'), value: held || none ? ui.amount(held ? held.gasSay : '0 ETH', { small: true }) : t('WNotRead'), go: 'key-balance' }),
          ui.row({ icon: 'download', title: t('IdBackupState'), sub: stale ? red(t('WSetBackupStale', b.staleOrders)) : null, trail: stale ? null : (ctx.is('backed') ? ui.tag(t('WSetBackupDone'), 'ok') : ui.tag(t('WSetBackupNone'))), sel: 'set-recovery', go: 'set-recovery' })
        ] })
      ];
      /* A site that Grok Bot does not work with has no keys for it. */
      d.shown.sections.map(function (sec) { return sec.filter(function (it) { return it.id !== 'agent' || EW.site.own.market; }); }).forEach(function (sec) {
        out.push(ui.group({
          rows: sec.map(function (it) {
            var go = (SECTION[it.id] || {}).go || 'set-' + it.id;
            return ui.row({ icon: (SECTION[it.id] || {}).icon, title: it.id === 'agent' ? t('WAgentTitle') : it.label, value: now[it.id], sel: go, go: go });
          })
        }));
      });
      return out;
    }
  });

  EW.screen('set-display', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    title: 'WDisplay',
    states: {
      'set-display.normal': {},
      'set-display.utc': {}
    },
    render: function (ctx) {
      var d = ctx.d;
      var langs = EW.i18n.langs.filter(function (l) { return EW.site.langs.indexOf(l.id) >= 0; });
      var cur = EW.i18n.current();
      return [
        ui.group({
          title: t('SetAppearance'),
          body: ui.card({ body: ui.seg({ label: t('SetAppearance'), value: EW.env.mode, step: 'SetAppearance', name: 'look',
            options: [{ id: 'system', label: t('ZoneSystem') }, { id: 'light', label: t('AppearanceLight') }, { id: 'dark', label: t('AppearanceDark') }] }) })
        }),
        ui.group({
          title: t('SetZoneTitle'),
          body: ui.card({ body: [
            ui.seg({ label: t('SetZoneTitle'), value: d.settings.zone, step: 'SetZone', name: 'zone', options: [{ id: 'system', label: t('ZoneSystem') }, { id: 'utc', label: t('ZoneUtc') }] }),
            ui.text(t('ZoneExample', d.shown.now), { size: 'sub', tone: 'dim', center: true, ltr: true })
          ] })
        }),

        ui.group({
          title: t('Language'),
          rows: langs.map(function (l) {
            return ui.row({ compact: true, title: l.name, trail: l.id === cur ? EW.icon('check') : null, chevron: false, step: 'SetLang', args: { lang: l.id } });
          })
        })
      ];
    }
  });
  function testSaid(test) {
    if (!test || test.state === 'testing') return null;
    var height = (test.height !== undefined && test.height !== null) ? t('WSetNodeHeight', test.height) : null;
    if (test.state === 'ok') return dot(height, test.agreed ? t('SyncAgreed') : null);
    if (test.state === 'behind') return warn(dot(t('NetSaidBehind'), height));
    if (test.state === 'differ') return red(dot(t('NetSaidDiffered'), height));
    if (test.state === 'timeout') return red(t('NetSaidTimeout'));
    if (test.state === 'otherChain') return red(t('NetSaidOtherChain'));
    return red(t('NetSaidNoAnswer'));
  }
  function removeKey(o) {
    var key = ui.iconKey({ icon: 'close', label: t('KitRemove'), disabled: o.disabled, why: o.why,
      onclick: function () { EW.menu(key, [{ icon: 'trash', label: t('KitRemove'), danger: true, onclick: o.go }], { title: o.say }); } });
    return key;
  }
  function nodeRow(ctx, c, r) {
    var test = r.test;
    var testing = !!test && test.state === 'testing', ok = !!test && test.state === 'ok';
    var src = t(r.from === 'own' ? 'WSetFromOwn' : 'WSetFromSite');
    var said = testSaid(test);
    return ui.row({
      title: r.host, mono: true,
      sub: typeof said === 'string' ? dot(src, r.needed ? t('WSetTwoHosts') : null, said) : [r.needed ? dot(src, t('WSetTwoHosts')) : src, said ? [t('WSetSep'), said] : null],
      trail: ui.box({ dir: 'row', gap: 0 },
        ui.key({ small: true, kind: 'text', icon: ok ? 'check' : null, label: ok ? t('WSetNodeMs', test.ms) : t('WSetTest'), aria: t('WSetTest'), step: 'node-test', args: { chainId: c.chainId, url: r.url }, busy: testing }),
        r.from === 'own' ? removeKey({ say: t('WSetNodeDrop'), disabled: !!r.needed, why: r.needed ? t('WSetTwoHosts') : null,
          go: function () { ctx.step('SetEndpoints', { chainId: c.chainId, remove: r.url }); } }) : null)
    });
  }

  EW.screen('set-network', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    title: 'SetNetwork',
    local: function (d) { return { everyDraft: null, everyWas: d.settings.refreshEvery }; },
    arrive: function (d) { if (d.everyWas !== d.settings.refreshEvery) { d.everyWas = d.settings.refreshEvery; d.everyDraft = null; } },
    states: {
      'set-network.normal': {},
      'set-network.loading': {},
      'set-network.offline': {},
      'set-network.gas-unread': {},
      'set-network.testing': {},
      'set-network.node-ok': {},
      'set-network.node-bad': {},
      'set-network.behind': {},
      'set-network.differ': {},
      'set-network.under-two': {},
      'set-network.one-left': {},
      'set-network.manual': {}
    },
    render: function (ctx) {
      var d = ctx.d;
      var loading = ctx.is('loading');
      var every = d.settings.refreshEvery;

      var out = [ui.group({
        rows: [ui.row({
          title: loading ? t('SyncSyncing') : (ctx.shell.sync.at ? t('SyncLastAt', ctx.shell.sync.at) : t('SyncNotYet')),
          sub: dot(t('SetRefresh'), every > 0 ? t('SetEvery', every) : t('SetEveryOff')),
          trail: ui.key({ small: true, icon: 'sync', label: t('LeftRefresh'), step: 'ReadChainGas', busy: loading })
        })]
      })];

      var chains = [];
      d.homeChains.forEach(function (c, i) {
        var n = d.shown.net[i] || {};
        var rows = c.nodeRows;
        if (c.hosts < 2) chains.push(ui.banner({ tone: 'bad', head: t('WSetTwoHosts') }));
        chains.push(ui.group({
          title: c.name,
          action: ui.box({ dir: 'row', gap: 2 }, n.test ? ui.tag(t('ChainTagTest'), 'warn') : null,
            loading ? ui.live(t('OrdersWordReading')) : (n.say ? ui.live(n.say, { tone: n.shade, still: true }) : t('WNotRead'))),
          rows: [
            ui.row({ compact: true, title: t('IdGas'), sub: c.gasBad ? red(c.gasSay) : null, value: c.gasBad ? null : (parseFloat(c.gasSay) >= 0 ? ui.amount(c.gasSay, { small: true }) : c.gasSay), go: 'key-balance' }),
            ui.row({ compact: true, title: ui.text(t('NetRpcTitle'), { tag: 'span', size: 'sub', tone: 'dim' }), value: String(rows.length) })
          ].concat(rows.map(function (r) { return nodeRow(ctx, c, r); }), [
            ui.row({ compact: true, title: t('NetRpcAdd'), trail: EW.icon('plus'), go: 'set-node-add.idle', goArgs: { chain: c.chainId }, chevron: false })
          ])
        }));
      });
      if (!chains.length && !loading) out.push(ui.hint(t('WNotRead')));
      out.push(loading ? ui.stale(ui.box({ gap: 5 }, chains)) : chains);

      out.push(ui.card({
        body: [
          ui.field({ label: t('WSetEveryLabel'), type: 'number', value: d.everyDraft !== null ? d.everyDraft : String(every), error: d.everyErr ? t('U3EveryMustBeNumber') : null,
            oninput: function (v) { d.everyDraft = v; } }),
          ui.key({ wide: true, label: t('ReadNetSave'), step: 'SetRefreshEvery', args: function () { return { secs: d.everyDraft !== null ? d.everyDraft : String(every) }; } })
        ]
      }));

      out.push(ui.group({
        rows: [d.shown.logIndex
          ? ui.row({ compact: true, title: t('WSetLogIndex'), value: d.shown.logIndex })
          : ui.row({ title: t('WSetLogIndex'), sub: t('WSetLogIndexNone') })]
      }));
      return out;
    }
  });

  EW.screen('set-node-add', {
    area: 'settings',
    layout: 'sheet',
    tab: 'settings',
    over: 'set-network.normal',
    back: 'set-network',
    title: 'NetRpcAdd',
    local: { draft: null },
    states: {
      'set-node-add.idle': {},
      'set-node-add.testing': { locked: true },
      'set-node-add.ok': {},
      'set-node-add.dup': {},
      'set-node-add.space': {},
      'set-node-add.bad-url': {},
      'set-node-add.unreachable': {},
      'set-node-add.timeout': {},
      'set-node-add.other-chain': {},
      'set-node-add.blocked': {}
    },
    render: function (ctx) {
      var d = ctx.d, a = d.add;
      var chainId = a.chainId;
      var chain = EW.site.chains[chainId] || { name: String(chainId) };
      var url = d.draft !== null ? d.draft : a.url;
      var testing = ctx.is('testing'), ok = ctx.is('ok');
      var err = null;
      if (!testing) {
        if (ctx.is('dup')) err = t('NetRpcListed');
        else if (ctx.is('space')) err = t('NetRpcSpace');
        else if (ctx.is('bad-url')) err = t('TailNodeAddress', url);
        else if (ctx.is('unreachable')) err = t('NetSaidUnreachable');
        else if (ctx.is('timeout')) err = t('NetSaidTimeout');
        else if (ctx.is('other-chain')) err = t('NetSaidOtherChain');
        else if (ctx.is('blocked')) err = t('WSetNodeBlocked');
      }
      var main;
      if (ok) main = ui.key({ kind: 'main', label: t('ReadNetAdd'), step: 'SetEndpoints', args: { chainId: chainId, add: url } });
      else if (testing) main = ui.key({ kind: 'main', label: t('WSetTest'), busy: true });
      else main = ui.key({ kind: 'main', label: t('WSetTest'), step: 'node-test', args: function () { return { url: d.draft !== null ? d.draft : url, chainId: chainId }; } });
      return [
        ui.kvs([[t('SetNetwork'), chain.name]], { plain: true }),
        ui.field({ label: t('Address'), mono: true, placeholder: 'https://', value: url, error: err, disabled: testing, readonly: ok, inputmode: 'url', oninput: function (v) { d.draft = v; } }),
        ok ? ui.banner({ tone: 'ok', head: t('WSetNodeAnswer', a.tested.height, a.tested.ms) }) : null,
        ui.foot({ keys: [ui.key({ label: t('CfBack'), back: true, disabled: testing, quiet: true }), main] })
      ];
    }
  });
  function stationSaid(r) {
    if (r.state === 'unreachable' || r.live === 'unreachable') return red(t('NetSaidUnreachable'));
    if (r.state === 'mediaOnly') return red(t('MsgStationMedia'));
    if (r.state === 'refused') return red(t('MsgDFilesRefused'));
    return null;
  }
  function stationLine(r, checking) {
    if (checking) return t('MsgUnchecked');
    var bad = stationSaid(r);
    if (bad) return ui.live(bad, { tone: 'bad', still: true });
    return r.live === 'ok' ? ui.live(t('PhoneNetOnline'), { tone: 'ok', still: true }) : t('MsgUnchecked');
  }

  EW.screen('set-stations', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    title: 'WSetStations',
    states: {
      'set-stations.normal': {},
      'set-stations.checking': {},
      'set-stations.off': {},
      'set-stations.unreachable': {},
      'set-stations.media-only': {},
      'set-stations.refused': {},
      'set-stations.unread': {},
      'set-stations.relay-last': {}
    },
    render: function (ctx) {
      var d = ctx.d, post = d.shown.post;
      if (!post || post.refused) {
        return [ui.banner({ tone: 'bad', head: (post && post.said) || d.shown.postSaid, keys: [ui.key({ small: true, label: t('LeftRefresh'), step: 'msg-status' })] })];
      }
      var checking = ctx.is('checking');
      var asked = post.inbox.concat(post.files).map(function (r) { return r.checkedAt; }).filter(Boolean)[0];
      function group(kind) {
        var rows = kind === 'files' ? post.files : post.inbox;
        var last = kind === 'inbox' && rows.length <= 1;
        return ui.group({
          title: t(kind === 'files' ? 'MsgFilesTitle' : 'MsgRelays'),
          rows: rows.map(function (r) {
            return ui.row({
              title: r.url, mono: true,
              sub: last ? t('ErrEMSGSTATIONLAST') : stationLine(r, checking),
              trail: checking ? ui.spinner(18) : removeKey({ say: t(kind === 'files' ? 'WSetFilesDrop' : 'WSetInboxDrop'), disabled: last, why: last ? t('ErrEMSGSTATIONLAST') : null,
                go: function () { ctx.step(kind === 'files' ? 'set-files-remove' : 'set-inbox-remove', { url: r.url }); } })
            });
          }).concat([
            ui.row({ compact: true, title: t(kind === 'files' ? 'MsgAddFiles' : 'MsgAddRelay'), trail: EW.icon('plus'), go: 'set-station-add.idle', goArgs: { kind: kind }, chevron: false })
          ])
        });
      }
      return [

        ui.group({ rows: [
          ui.toggle({ title: t('MsgMaster'), sub: t('MsgMasterSub'), on: !!post.on, step: 'set-messages' }),
          ui.row({ compact: true, title: ui.text(asked ? t('MsgCheckedAt', asked) : t('MsgUnchecked'), { tag: 'span', size: 'sub', tone: 'dim' }),
            trail: ui.key({ small: true, icon: 'sync', label: t('LeftRefresh'), step: 'msg-status', busy: checking }) })
        ] }),
        group('inbox'),
        group('files'),
        ui.hint(t('WSetStationsFoot'), { icon: 'info' })
      ];
    }
  });

  EW.screen('set-station-add', {
    area: 'settings',
    layout: 'sheet',
    tab: 'settings',
    over: 'set-stations.normal',
    back: 'set-stations',
    local: { draft: null },
    title: function (ctx) { return t(ctx.d.stationAdd.kind === 'files' ? 'MsgAddFiles' : 'MsgAddRelay'); },
    states: {
      'set-station-add.idle': {},
      'set-station-add.dup': {},
      'set-station-add.bad': {}
    },
    render: function (ctx) {
      var d = ctx.d, kind = d.stationAdd.kind;
      var url = d.draft !== null ? d.draft : d.stationAdd.url;
      var err = ctx.is('dup') ? t('ErrEMSGSTATIONHAVE') : (ctx.is('bad') ? t('ErrEMSGSTATIONURL') : null);
      return [
        ui.field({ label: t('MsgStationAt'), mono: true, placeholder: kind === 'files' ? 'https://' : 'wss://', value: url, error: err,
          help: t('ErrEMSGSTATIONURLNext'), inputmode: 'url', oninput: function (v) { d.draft = v; } }),
        ui.foot({ keys: [
          ui.key({ label: t('CfBack'), back: true }),
          ui.key({ kind: 'main', label: t('ReadNetAdd'), step: kind === 'files' ? 'set-files-add' : 'set-inbox-add', args: function () { return { url: d.draft !== null ? d.draft : url, kind: kind }; } })
        ] })
      ];
    }
  });

  EW.screen('set-notify', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    title: 'WSetNotify',
    local: function () { return { perm: EW.mayNotify() }; },
    does: {
      'notify-perm': { run: function () { EW.askNotify().then(function (perm) { EW.host.put('set-notify', { perm: perm }); }); } }
    },
    states: {
      'set-notify.unbound': {},
      'set-notify.binding': {},
      'set-notify.bound': {},
      'set-notify.bind-fail': {},
      'set-notify.site-none': {}
    },
    render: function (ctx) {
      var d = ctx.d, n = d.shown.notify, site = ctx.siteName;
      var title = t('WSetNotifyAt', site);
      var siteRow;
      if (!d.shown.site.notifyUrl) siteRow = ui.row({ icon: 'bell', title: title, disabled: true, why: t('WSetNotifyNone') });
      else if (ctx.is('binding')) siteRow = ui.row({ icon: 'bell', title: title, sub: t('WSetNotifyBinding', site), trail: ui.spinner(18) });
      else if (n.bound) siteRow = ui.row({ icon: 'bell', title: title, sub: t('WSetNotifySub', site), trail: ui.tag(t('WSetNotifyOn'), 'ok') });
      else siteRow = ui.row({ icon: 'bell', title: title, sub: t('WSetNotifySub', site), step: 'notify-bind' });

      var name = t('WSetNotifyBrowser'), permRow;
      if (d.perm === 'granted') permRow = ui.row({ icon: 'globe', title: name, sub: t('WSetNotifyOpenOnly'), value: t('On') });
      else if (d.perm === 'denied') permRow = ui.row({ icon: 'globe', title: name, sub: red(t('WSetNotifyDenied')), value: t('Off') });
      else if (d.perm === 'unsupported') permRow = ui.row({ icon: 'globe', title: name, disabled: true, why: t('WSetNotifyUnsupported') });
      else permRow = ui.row({ icon: 'globe', title: name, sub: t('WSetNotifyOpenOnly'), value: t('Off'), step: 'notify-perm' });

      return [
        ctx.is('bind-fail') ? ui.banner({ tone: 'bad', head: t('WSetNotifyFail') }) : null,
        ui.group({ rows: [siteRow, permRow] })
      ];
    }
  });
})(window.EW);
