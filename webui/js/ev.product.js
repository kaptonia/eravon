(function (global) {
  'use strict';
  var EW = global.EW = {};

  function httpsHome() { return (EW.entry && EW.entry.back) || EW.site.home; }

  var product = EW.product = {
    id: 'eravon',
    name: 'Eravon',
    siteVersion: 'eravon.web.site/1',
    linkVersion: 'eravon.link/1',

    /* The product's own cells of site.json, under its name. */
    siteCells: function (is) {
      return is.cells({
        trading: is.flag, relays: is.list(is.wss), fileHosts: is.list(is.https),
        api: is.cells({ receipts: is.maybe(is.https), orders: is.maybe(is.https), notifyBind: is.maybe(is.https) })
      }, { market: is.maybe(is.origin) });
    },
    /* What the core is told of the site. */
    coreSite: function (site) {
      return { v: site.v, chains: site.chains, home: site.home, back: site.back, relays: site.own.relays, fileHosts: site.own.fileHosts, api: site.own.api, trading: site.own.trading, market: site.own.market || '' };
    },
    themes: { 'default': {}, green: { brand: { light: '#2c6a53', dark: '#a5d3bf' }, corner: '13px' } },

    areas: ['setup', 'pay', 'funds', 'orders', 'after', 'msg', 'settings', 'agent', 'ask', 'shell'],
    nav: [
      { id: 'home', icon: 'home', label: 'NavHome', screen: 'home' },
      { id: 'orders', icon: 'orders', label: 'NavOrders', screen: 'orders' },
      { id: 'messages', icon: 'messages', label: 'BoTabMessages', screen: 'msg-inbox', unread: function (shell) { return shell.messages; } },
      { id: 'settings', icon: 'settings', label: 'NavSettings', screen: 'settings' }
    ],
    panes: {
      orders: { root: 'orders', icon: 'orders', say: 'WPickOrder' },
      messages: { root: 'msg-inbox', icon: 'messages', say: 'WPickChat' },
      settings: { root: 'settings', icon: 'settings', say: 'WPickSetting' }
    },

    langs: [
      { id: 'zh', name: '中文', short: '中文' },
      { id: 'en', name: 'English', short: 'EN' },
      { id: 'es', name: 'Español', short: 'ES' },
      { id: 'ar', name: 'العربية', short: 'AR' },
      { id: 'fr', name: 'Français', short: 'FR' },
      { id: 'id', name: 'Bahasa Indonesia', short: 'ID' }
    ],

    words: {
      back: 'ModeBack', cancel: 'CfBack', sync: 'NavRefresh', language: 'Language', backTo: 'WBackTo', skip: 'WSkip',
      copy: 'OrdersCopy', copied: 'SaidCopied', copyFail: 'WCopyFail', reading: 'OrdersWordReading', pickFile: 'PickFile', show: 'SetShow',
      close: 'ToastClose', detail: 'ToastDetail', hideDetail: 'ToastHideDetail',
      passed: 'WDuePassed', leftDays: 'WLeftDH', leftHours: 'WLeftHM', leftMinutes: 'WLeftM', stepFailed: 'WStepFailed',
      broken: 'WBroken', brokenNext: 'WBrokenNext', reload: 'LeftRefresh', notOpen: 'WNotOpen'
    },

    /* What went wrong in the browser: what to say, and what to do next. */
    faults: {
      E_WEB_MEMORY: ['WFaultMemory', 'WFaultMemoryNext'],
      E_WEB_STORE: ['WFaultStore', 'WFaultStoreNext'],
      E_WEB_RANDOM: ['FaultWhatEntropy', 'WFaultRandomNext'],
      E_WEB_FILE: ['WFaultFile', 'WFaultFileNext'],
      E_WEB_ASKED: ['WFaultAsked', 'WFaultAskedNext']
    },

    title: function () { return EW.siteName() || product.name; },

    root: function (vault) { return vault && vault.anchor ? 'home' : 'start'; },

    sync: function (shell) {
      var nodes = shell.nodes || [], s = shell.sync || {}, t = EW.t;
      function first(state) { return nodes.filter(function (n) { return n.state === state; })[0]; }
      var partial = first('partial');
      if (s.state === 'never') return { tone: 'grey', head: t('SyncNotYet'), sub: '' };
      if (s.state === 'syncing') return { tone: '', busy: true, head: t('SyncSyncing'), sub: '' };
      if (nodes.length && nodes.every(function (n) { return n.state === 'down'; })) return { tone: 'bad', head: t('SyncNextTransport'), sub: t('WNeedTwoNodes') };
      if (first('disagree')) return { tone: 'bad', head: t('SyncNextDisagree'), sub: '' };
      if (s.state === 'failed') return { tone: 'bad', head: t('SyncFailed'), sub: t('SyncTryLater') };
      if (partial) return { tone: 'warn', head: t('SyncLastAt', s.at), sub: t('WNodeOneSilent', partial.name) };
      return { tone: '', head: t('SyncLastAt', s.at), sub: nodes.length ? t('SyncAgreed') : '' };
    },

    readEntry: function (q, text) {
      var util = EW.util;
      var entry = { state: 'none', count: 1, max: null, ship: null, back: null, backRefused: false, countBad: false, pointer: null };
      /* A site asks for a sign-in or a proof, Grok Bot for a key or for a fee, a page for what a wallet has to do: the core reads
         it as it came. `notify` is what the site says when the visitor comes back from turning its notifications on. */
      if (q.ask === 'login' || q.ask === 'prove') { entry.query = text; return entry; }
      if (q.pair !== undefined) { entry.pair = text; return entry; }
      if (q.topup !== undefined) { entry.topup = text; return entry; }
      if (q.wallet !== undefined) { entry.wallet = q.wallet; return entry; }
      if (q.notify !== undefined) { entry.notify = { says: q.notify, state: q.state || '' }; return entry; }
      if (q.e === undefined && q.back === undefined && q.n === undefined) return entry;
      entry.state = 'ok';
      entry.query = text;
      var pointer = null;
      try { pointer = JSON.parse(util.b64urlDecode(q.e || '') || 'null'); } catch (e) { pointer = null; }
      if (!pointer || pointer.v !== product.linkVersion || !pointer.chainId || !pointer.hash) entry.state = 'bad-link';
      else entry.pointer = pointer;
      var max = Number(q.max), n = Number(q.n);
      if (Number.isInteger(max) && max >= 1 && max <= 10) entry.max = max;
      if (q.n !== undefined && Number.isInteger(n) && n >= 1 && n <= 10 && !(entry.max && n > entry.max)) entry.count = n;
      else if (q.n !== undefined) entry.countBad = true;
      if (q.gas !== undefined) entry.gas = q.gas;
      if (q.ship === '1') entry.ship = true; else if (q.ship === '0') entry.ship = false;
      if (q.back !== undefined) {
        var url = util.b64urlDecode(q.back);
        if (url && EW.backAllowed(url)) entry.back = url;
        else { entry.backRefused = true; if (entry.state === 'ok') entry.state = 'back-refused'; }
      }
      return entry;
    },
    entryKeys: ['e', 'n', 'max', 'ship', 'back', 'gas', 'lang', 'ask', 'x', 'a', 'u', 'notify', 'state'],
    /* What stands behind the # is not sent to the site: these begin a request, and are not the name of a screen. */
    entryTail: /^(pair|wallet|topup)=/,
    entryScreen: function (entry) {
      if (entry.query && entry.state === 'none') return 'ask-' + new URLSearchParams(entry.query).get('ask');
      if (entry.pair) return 'agent-link';
      if (entry.topup) return 'agent-topup';
      if (entry.wallet) return 'agent-wallet';
      if (entry.notify) return 'set-notify';
      return entry.state === 'none' ? null : 'entry';
    },
    entryStops: ['bad-link'],
    /* The screen that ends what the visitor came for. */
    entryEnds: function (state) {
      var e = EW.entry || {};
      return /^(pay-sign\.signed|ask-(login|prove)\.back$|agent-(done|stopped)\b|agent-wallet\.done$|agent-topup\.arrived$)/.test(state) || (!!(e.pair || e.topup) && /^agent-keys\b/.test(state)) || (!!e.notify && /^set-notify\b/.test(state));
    },
    lock: 'unlock',

    /* Which order a screen is about: `n`, and no `n` is the first. From one of them to another it stays the same order. */
    carry: function (from, args, to) {
      var of = /^(order|order-(no|judge|docs|history|lapse|ship)|confirm-(hand|send)|cancel|expire|refund|settle|advance|sweep|outcome|evidence(-outbox|-seal)?|dispute-tab|export|complaint|chat|chat-(evidence|close|member|delivery)|ship-send)$/;
      return args.n !== undefined && of.test(from) && of.test(to) ? { n: args.n } : null;
    },

    steps: {
      /* A question a site asked is given up in the core as well. */
      'web-back-site': { run: function (a, ctx) {
        EW.asked.drop();
        if (ctx && /^ask-/.test(ctx.key)) EW.host.step('web-back-site', {}, null, ctx.key); else EW.leave(httpsHome());
      } },
      /* From the pages of a payment to what can be done with its order: the core says which one that is. */
      'pay-take-back': { run: function (a) {
        EW.host.step('pay-later', {}).then(function (x) { if (x && x.ok && x['goto']) EW.go(a.to, x.args); });
      } }
    }
  };
})(window);
