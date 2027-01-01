(function (EW, SIM) {
  'use strict';
  var t = EW.t, fake = EW.fake;
  function hostOf(url) {
    return String(url).replace(/^[a-z]+:\/\//i, '').replace(/[\/?#].*$/, '');
  }
  function chainList() {
    var conf = EW.site.chains;
    var ids = fake.chains.map(function (c) { return c.chainId; }).filter(function (id) { return conf[id]; });
    Object.keys(conf).forEach(function (k) { if (ids.indexOf(Number(k)) < 0) ids.push(Number(k)); });
    return ids.map(function (id) { return { chainId: id, name: conf[id].name, rpc: (conf[id].rpc || []).slice() }; });
  }
  var OWN_NODE = 'https://base.my-node.example';
  var HEIGHT = { 8453: 23456789, 10: 130456789, 1: 21456789 };
  function answered(chainId, url) {
    return { state: 'ok', height: HEIGHT[chainId] || 1234567, ms: 60 + (String(url).length * 7) % 90, agreed: true, at: fake.clock(0) };
  }
  function gasLeft() {
    return ['disputed', 'ruled', 'closed'].indexOf(SIM.scene().order) >= 0 ? '0.0021 ETH' : '0 ETH';
  }
  function homeChains(change) {
    var list = chainList().map(function (c, i) {
      var rows = c.rpc.map(function (u) { return { url: u, host: hostOf(u), from: 'site', test: null }; });
      if (i === 0) rows.push({ url: OWN_NODE, host: hostOf(OWN_NODE), from: 'own', test: null });
      return {
        chainId: c.chainId, name: c.name, nodes: rows.map(function (r) { return r.url; }),
        gasSay: i === 0 ? gasLeft() : '0 ETH', gasBad: false, tags: [],
        nodeRows: rows, hosts: rows.length
      };
    });
    if (change) change(list);
    return list;
  }
  function netList(change) {
    var list = chainList().map(function (c) { return { chainId: c.chainId, name: c.name, say: t('PhoneNetOnline'), shade: 'ok', test: false }; });
    if (change) change(list);
    return list;
  }
  function stations(urls) {
    return urls.map(function (u) { return { url: u, state: 'ok', live: 'ok', checkedAt: fake.clock(0) }; });
  }
  function base(lite) {
    var active = ['signed', 'paid', 'opened', 'confirm', 'disputed'].indexOf(lite.scene.order) >= 0;
    return {
      settings: { refreshEvery: 60, zone: 'system', lastBackupAt: fake.minute(-48), changedSinceBackup: '' },
      shown: {
        sections: [
          [{ id: 'display', label: t('WDisplay') }, { id: 'network', label: t('SetNetwork') }, { id: 'stations', label: t('MsgRelays') }, { id: 'ship', label: t('ShipOne') }, { id: 'notify', label: t('WSetNotify') }],
          [{ id: 'security', label: t('PhoneSecSecurity') }, { id: 'agent', label: t('WAgentTitle') }, { id: 'data', label: t('WSetLocalData') }, { id: 'about', label: t('PageAbout') }]
        ],
        version: '0.0.0-sample', now: fake.minute(0),
        net: netList(),
        post: { setUp: true, on: true, live: true, inbox: stations(EW.site.own.relays), files: stations(EW.site.own.fileHosts) },
        postSaid: '',
        site: { name: EW.siteName(), notifyUrl: EW.site.own.api.notifyBind || null },
        logIndex: hostOf(EW.site.chains[8453].logs),
        notify: { bound: false, perm: 'default' },
        backup: { fileAt: fake.minute(-48), staleOrders: 0, openOrders: active ? 1 : 0 }
      },
      homeChains: homeChains()
    };
  }
  SIM.screen('settings', {
    area: 'settings',
    layout: 'tab',
    tab: 'settings',
    page: 'settings',
    base: base,
    states: {
      'settings.normal': {},
      'settings.loading': { auto: { step: 'refresh', after: 900 } },
      'settings.backed': {},
      'settings.stale': { data: { settings: { changedSinceBackup: '2' }, shown: { backup: { staleOrders: 2 } } } }
    },
    steps: {

      'Lock': { to: 'unlock' },
      'refresh': { at: 'settings.loading', to: 'settings.normal' }
    }
  });

  SIM.screen('set-display', {
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    page: 'settings',
    base: base,
    states: {
      'set-display.normal': {},
      'set-display.utc': { data: function () { return { settings: { zone: 'utc' }, shown: { now: t('WSetDot', fake.minute(-8), t('ZoneUtc')) } }; } }
    },
    steps: {
      'SetZone': { to: function (a) { return a.zone === 'utc' ? 'set-display.utc' : 'set-display.normal'; } }
    }
  });
  function nodeRowsOf(ctx, c) {
    var d = ctx.d, removed = d.removed || {};
    var rows = c.nodeRows.slice();
    var a = ctx.args || {};
    if (a.added && Number(a.chain) === c.chainId && !rows.some(function (r) { return r.url === a.added; })) {
      rows.push({ url: a.added, host: hostOf(a.added), from: 'own', test: null });
    }
    return rows.filter(function (r) { return !removed[r.url]; });
  }
  function networkView(ctx) {
    var d = ctx.d, a = ctx.args;
    return EW.util.merge(d, {
      everyErr: !!d.everyErr,
      settings: { refreshEvery: !d.everySet && a.every !== undefined ? Number(a.every) || 0 : d.settings.refreshEvery },
      homeChains: d.homeChains.map(function (c) {
        return EW.util.merge(c, { nodeRows: nodeRowsOf(ctx, c).map(function (r) { return EW.util.merge(r, { test: (d.tests && d.tests[r.url]) || r.test }); }) });
      })
    });
  }
  function stationRowsOf(ctx, kind) {
    var d = ctx.d, removed = d.removed || {}, a = ctx.args, rows = ((kind === 'files' ? d.shown.post.files : d.shown.post.inbox) || []).slice();
    if (a.added && (a.kind || 'inbox') === kind && !rows.some(function (r) { return r.url === a.added; })) rows.push({ url: a.added, state: '', live: null, checkedAt: null });
    return rows.filter(function (r) { return !removed[r.url]; });
  }
  function stationsView(ctx) {
    return EW.util.merge(ctx.d, { shown: { post: { inbox: stationRowsOf(ctx, 'inbox'), files: stationRowsOf(ctx, 'files') } } });
  }
  function addView(ctx) {
    var a = ctx.args, d = ctx.d, out = {};
    if (d.add) out.add = EW.util.merge(d.add, { chainId: Number(a.chain || d.add.chainId), url: a.url !== undefined ? a.url : d.add.url });
    if (d.stationAdd) out.stationAdd = { kind: a.kind || d.stationAdd.kind, url: a.url !== undefined ? a.url : d.stationAdd.url };
    return out;
  }
  function wholeSecs(v) {
    var s = String(v === undefined || v === null ? '' : v).trim();
    return /^\d{1,5}$/.test(s) ? Number(s) : null;
  }

  SIM.screen('set-network', {
    view: networkView,
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    page: 'settings',
    base: base,
    defaults: { net: { down: 'set-network.offline' } },
    states: {
      'set-network.normal': {},
      'set-network.loading': { shell: { sync: { state: 'syncing' } } },
      'set-network.offline': { data: function () {
          return {
            shown: { net: netList(function (ns) { ns[0].say = t('PhoneNetOffline'); ns[0].shade = 'bad'; }) },
            homeChains: homeChains(function (cs) { cs[0].hosts = 0; cs[0].gasSay = t('SetNotRead'); })
          };
        } },
      'set-network.gas-unread': { data: function () {
          return { homeChains: homeChains(function (cs) {
            cs[0].gasSay = t('SetNotRead');
            if (cs[1]) { cs[1].gasSay = t('SetReadFailedNow', t('NetSaidTimeout')); cs[1].gasBad = true; }
          }) };
        } },
      'set-network.testing': { data: function () { return { homeChains: homeChains(function (cs) { cs[0].nodeRows[1].test = { state: 'testing' }; }) }; } },
      'set-network.node-ok': { data: function () { return { homeChains: homeChains(function (cs) { cs[0].nodeRows[1].test = answered(cs[0].chainId, cs[0].nodeRows[1].url); }) }; } },
      'set-network.node-bad': { data: function () { return { homeChains: homeChains(function (cs) { cs[0].nodeRows[1].test = { state: 'unreachable' }; cs[0].hosts = 3; }) }; } },
      'set-network.behind': { data: function () { return { homeChains: homeChains(function (cs) { var a = answered(cs[0].chainId, cs[0].nodeRows[1].url); cs[0].nodeRows[1].test = { state: 'behind', height: a.height - 412, ms: a.ms }; }) }; } },
      'set-network.differ': { data: function () { return { homeChains: homeChains(function (cs) { var a = answered(cs[0].chainId, cs[0].nodeRows[1].url); cs[0].nodeRows[1].test = { state: 'differ', height: a.height, ms: a.ms }; }) }; } },
      'set-network.under-two': { data: function () {
          return {
            shown: { net: netList(function (ns) { ns[0].say = t('PhoneNetOffline'); ns[0].shade = 'bad'; }) },
            homeChains: homeChains(function (cs) {
              var rows = cs[0].nodeRows.filter(function (r) { return r.from === 'site'; });
              rows[0].test = answered(cs[0].chainId, rows[0].url); rows[0].test.agreed = false;
              rows[1].test = { state: 'unreachable' };
              if (rows[2]) rows[2].test = { state: 'timeout' };
              cs[0].nodeRows = rows; cs[0].nodes = rows.map(function (r) { return r.url; }); cs[0].hosts = 1;
              cs[0].gasSay = t('SetNotRead');
            })
          };
        } },
      'set-network.one-left': { data: function () {
          return { homeChains: homeChains(function (cs) {
            var rows = cs[0].nodeRows;
            rows[0].test = answered(cs[0].chainId, rows[0].url);
            rows[1].test = { state: 'unreachable' };
            if (rows[2] && rows[2].from === 'site') rows[2].test = { state: 'unreachable' };
            rows[rows.length - 1].needed = true;
            cs[0].hosts = 2;
          }) };
        } },
      'set-network.manual': { data: { settings: { refreshEvery: 0 } } }
    },
    steps: {
      'ReadChainGas': { via: 'set-network.loading', wait: 1100, to: function (a, ctx) { return ctx.net === 'down' ? 'set-network.offline' : 'set-network.normal'; } },
      'refresh': { via: 'set-network.loading', wait: 1100, to: function (a, ctx) { return ctx.net === 'down' ? 'set-network.offline' : 'set-network.normal'; } },

      'node-test': {
        first: function (a, ctx) { ctx.d.tests = ctx.d.tests || {}; ctx.d.tests[a.url] = { state: 'testing' }; return true; },
        wait: 800,
        set: function (page, a, ctx) {
          page.tests = page.tests || {};
          page.tests[a.url] = ctx.net === 'down' ? { state: 'unreachable' } : answered(a.chainId, a.url);
        }
      },

      'SetEndpoints': {
        set: function (page, a, ctx) {
          page.removed = page.removed || {};
          page.removed[a.remove] = true;
          var c = page.homeChains.filter(function (x) { return x.chainId === a.chainId; })[0];
          page.savedCount = c ? nodeRowsOf(ctx, c).length : 0;
        },
        toast: function (ctx) { return { tone: 'ok', head: t('EndpointsSaid', ctx.d.savedCount) }; }
      },

      'SetRefreshEvery': {
        wait: 300,
        set: function (page, a) {
          var n = wholeSecs(a.secs);
          page.everyErr = n === null;
          if (n !== null) { page.settings.refreshEvery = n; page.everySet = true; }
        },
        to: function (a, ctx) {
          var n = wholeSecs(a.secs);
          if (n === null) return undefined;
          if (n === 0 && ctx.state !== 'set-network.manual') return 'set-network.manual';
          if (n > 0 && ctx.state === 'set-network.manual') return 'set-network.normal';
          return undefined;
        },
        args: function (a) { var n = wholeSecs(a.secs); return n ? { every: n } : {}; }
      }
    }
  });
  function judgeNode(url, chainId, d, net) {
    var u = String(url || '').trim();
    if (/\s/.test(u)) return 'space';
    if (!/^https:\/\/[A-Za-z0-9.-]+\.[A-Za-z]{2,}(:\d+)?([\/?#]\S*)?$/.test(u)) return 'bad-url';
    var mine = false, others = false;
    var conf = EW.site.chains;
    Object.keys(conf).forEach(function (id) {
      if ((conf[id].rpc || []).indexOf(u) >= 0) { if (Number(id) === chainId) mine = true; else others = true; }
    });
    ((d && d.homeChains) || []).forEach(function (c) {
      if (c.nodes.indexOf(u) >= 0) { if (c.chainId === chainId) mine = true; else others = true; }
    });
    if (mine) return 'dup';
    if (net === 'down') return 'unreachable';
    if (others) return 'other-chain';
    return 'ok';
  }

  SIM.screen('set-node-add', {
    view: addView,
    area: 'settings',
    layout: 'sheet',
    tab: 'settings',
    over: 'set-network.normal',
    back: 'set-network',
    page: 'settings',
    base: { add: { chainId: 8453, url: '', testing: false, tested: null } },
    states: {
      'set-node-add.idle': {},
      'set-node-add.testing': { data: { add: { url: 'https://base.second-node.example', testing: true } } },
      'set-node-add.ok': { data: function () { return { add: { url: 'https://base.second-node.example', tested: answered(8453, 'https://base.second-node.example') } }; } },
      'set-node-add.dup': { data: { add: { url: 'https://base-a.rpc.example' } } },
      'set-node-add.space': { data: { add: { url: 'https://base second-node.example' } } },
      'set-node-add.bad-url': { data: { add: { url: 'second-node' } } },
      'set-node-add.unreachable': { data: { add: { url: 'https://gone.rpc.example' } } },
      'set-node-add.timeout': { data: { add: { url: 'https://slow.rpc.example' } } },
      'set-node-add.other-chain': { data: { add: { url: 'https://op-a.rpc.example' } } },
      'set-node-add.blocked': { data: { add: { url: 'https://base.second-node.example' } } }
    },
    steps: {
      'node-test': {
        at: ['set-node-add.idle', 'set-node-add.dup', 'set-node-add.space', 'set-node-add.bad-url', 'set-node-add.unreachable', 'set-node-add.timeout', 'set-node-add.other-chain', 'set-node-add.blocked'],
        via: 'set-node-add.testing', wait: 900,
        to: function (a, ctx) { return 'set-node-add.' + judgeNode(a.url, a.chainId, ctx.d, ctx.net); },
        args: function (a) { return { url: String(a.url || '').trim(), chain: a.chainId }; }
      },

      'SetEndpoints': {
        at: 'set-node-add.ok',
        to: 'set-network.normal', replace: true,
        args: function (a) { return { added: a.add, chain: a.chainId }; },
        toast: function (ctx) {
          var id = Number((ctx.args && ctx.args.chain) || ctx.d.add.chainId);
          var c = ((ctx.d.homeChains) || []).filter(function (x) { return x.chainId === id; })[0];
          return { tone: 'ok', head: t('EndpointsSaid', (c ? c.nodes.length : 0) + 1) };
        }
      }
    }
  });
  var ALL_SCENES = ['first', 'ready', 'signed', 'paid', 'opened', 'confirm', 'disputed', 'ruled', 'closed'];
  function everyScene(state) {
    var m = {};
    ALL_SCENES.forEach(function (s) { m[s] = state; });
    return m;
  }

  SIM.screen('set-stations', {
    view: stationsView,
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    page: 'settings',
    base: base,
    defaults: { scene: everyScene('set-stations.checking') },
    states: {
      'set-stations.normal': {},
      'set-stations.checking': { auto: { step: 'msg-status', after: 1100 }, data: function () {
          function un(rows) { return rows.map(function (r) { r.checkedAt = null; r.live = null; return r; }); }
          return { shown: { post: { inbox: un(stations(EW.site.own.relays)), files: un(stations(EW.site.own.fileHosts)) } } };
        } },
      'set-stations.off': { data: { shown: { post: { on: false, live: false } } } },
      'set-stations.unreachable': { data: function () { var rows = stations(EW.site.own.relays); if (rows[1]) { rows[1].state = 'unreachable'; rows[1].live = 'unreachable'; } return { shown: { post: { inbox: rows } } }; } },
      'set-stations.media-only': { data: function () { var rows = stations(EW.site.own.fileHosts); if (rows[1]) rows[1].state = 'mediaOnly'; return { shown: { post: { files: rows } } }; } },
      'set-stations.refused': { data: function () { var rows = stations(EW.site.own.fileHosts); if (rows[0]) rows[0].state = 'refused'; return { shown: { post: { files: rows } } }; } },
      'set-stations.unread': { data: function () { return { shown: { post: { refused: true, said: t('SyncSettingsUnread') }, postSaid: t('SyncSettingsUnread') } }; } },
      'set-stations.relay-last': { data: function () { return { shown: { post: { inbox: stations((EW.site.own.relays).slice(0, 1)) } } }; } }
    },
    steps: {
      'msg-status': [
        { at: 'set-stations.checking', to: 'set-stations.normal' },
        { via: 'set-stations.checking', wait: 1100, to: 'set-stations.normal' }
      ],
      'refresh': { via: 'set-stations.checking', wait: 1100, to: 'set-stations.normal' },
      'set-messages': [
        { at: 'set-stations.off', to: 'set-stations.normal' },
        { to: 'set-stations.off' }
      ],
      'set-inbox-remove': { set: function (page, a) { page.removed = page.removed || {}; page.removed[a.url] = true; } },
      'set-files-remove': { set: function (page, a) { page.removed = page.removed || {}; page.removed[a.url] = true; } }
    }
  });
  function judgeStation(url, kind, d) {
    var u = String(url || '').trim();
    var shape = kind === 'files' ? /^https:\/\/[A-Za-z0-9.-]+\.[A-Za-z]{2,}(:\d+)?(\/\S*)?$/ : /^wss:\/\/[A-Za-z0-9.-]+\.[A-Za-z]{2,}(:\d+)?(\/\S*)?$/;
    if (!shape.test(u)) return 'bad';
    var post = (d && d.shown && d.shown.post) || {};
    var have = ((kind === 'files' ? post.files : post.inbox) || []).some(function (r) { return r.url === u; });
    return have ? 'dup' : 'ok';
  }
  var stationAddRule = {
    wait: 500, replace: true,
    to: function (a, ctx) {
      var verdict = judgeStation(a.url, a.kind, ctx.d);
      return verdict === 'ok' ? 'set-stations.normal' : 'set-station-add.' + verdict;
    },
    args: function (a, ctx) {
      var u = String(a.url || '').trim();
      return judgeStation(a.url, a.kind, ctx.d) === 'ok' ? { added: u, kind: a.kind } : { url: u, kind: a.kind };
    }
  };

  SIM.screen('set-station-add', {
    view: addView,
    area: 'settings',
    layout: 'sheet',
    tab: 'settings',
    over: 'set-stations.normal',
    back: 'set-stations',
    page: 'settings',
    base: { stationAdd: { kind: 'inbox', url: '' } },
    states: {
      'set-station-add.idle': {},
      'set-station-add.dup': { data: { stationAdd: { url: 'wss://relay-a.example' } } },
      'set-station-add.bad': { data: { stationAdd: { url: 'relay-d' } } }
    },
    steps: {
      'set-inbox-add': stationAddRule,
      'set-files-add': stationAddRule
    }
  });

  SIM.screen('set-notify', {
    view: function (ctx) { return { shown: ctx.d.shown, perm: ctx.d.shown.notify.perm }; },
    area: 'settings',
    layout: 'page',
    tab: 'settings',
    back: 'settings',
    page: 'settings',
    base: base,
    states: {
      'set-notify.unbound': {},
      'set-notify.binding': { flying: ['notify-bind'] },
      'set-notify.bound': { data: { shown: { notify: { bound: true } } } },
      'set-notify.bind-fail': { data: { shown: { notify: { bound: false } } } },
      'set-notify.site-none': { data: { shown: { site: { notifyUrl: null }, notify: { bound: null } } } },
      'set-notify.perm-default': { as: 'set-notify.unbound', data: { shown: { notify: { perm: 'default' } } } },
      'set-notify.perm-granted': { as: 'set-notify.unbound', data: { shown: { notify: { perm: 'granted' } } } },
      'set-notify.perm-denied': { as: 'set-notify.unbound', data: { shown: { notify: { perm: 'denied' } } } },
      'set-notify.perm-unsupported': { as: 'set-notify.unbound', data: { shown: { notify: { perm: 'unsupported' } } } }
    },
    steps: {
      'notify-bind': [
        { at: ['set-notify.unbound', 'set-notify.bind-fail'], via: 'set-notify.binding', wait: 1600, to: 'set-notify.bound' },
        { wait: 1200, set: function (page) { page.shown.notify.bound = true; } }
      ]

    }
  });
})(window.EW, window.EW_SIM);
