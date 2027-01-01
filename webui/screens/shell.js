(function (EW) {
  'use strict';
  var ui = EW.ui, t = EW.t;

  EW.screen('site-entry', {
    area: 'shell',
    layout: 'gate',
    states: {
      'site-entry.ok': { own: true },
      'site-entry.bad-link': { own: true },
      'site-entry.config-failed': { own: true },
      'site-entry.core-missing': { own: true },
      'site-entry.framed': { own: true }
    },
    render: function (ctx) {
      var site = ctx.siteName;
      var again = ui.key({ kind: 'main', label: t('FlowRetry'), step: 'reload' });
      if (ctx.is('ok')) return ui.empty({ key: ui.loading(t('OrdersWordReading')) });
      if (ctx.is('core-missing')) {
        return [
          ui.result({ tone: 'failed', head: t('WCoreMissing'), sub: t('WCoreMissingNext'), extra: EW.trouble ? ui.box({ align: 'center' }, ui.fold({ summary: t('U3RawError'), body: EW.trouble })) : null }),
          ui.dock({ keys: [again], below: ui.box({ dir: 'row', justify: 'middle' }, ui.link({ label: t('WBackTo', site), step: 'web-back-site' })) })
        ];
      }
      if (ctx.is('framed')) {
        return [
          ui.intro({ icon: 'external', title: t('WFramed'), sub: t('WFramedNext') }),
          ui.dock({ keys: [ui.key({ kind: 'main', icon: 'external', label: t('WOpenAlone'), step: 'open-alone' })] })
        ];
      }
      if (ctx.is('bad-link')) {
        return [
          ui.result({ tone: 'failed', head: t('WLinkIncomplete', site) }),
          ui.dock({ keys: [ui.key({ kind: 'main', label: t('WBackTo', site), step: 'web-back-site' })] })
        ];
      }
      return [
        ui.result({ tone: 'failed', head: t('WSiteUnread'), sub: EW.wrongCell ? t('WSiteCell', EW.wrongCell) : t('WCoreMissingNext'), extra: ui.box({ align: 'center' }, ui.fold({ summary: t('U3RawError'), body: EW.trouble })) }),
        ui.dock({ keys: [again] })
      ];
    }
  });})(window.EW);
