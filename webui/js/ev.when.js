/* The core writes a time in full, with its zone: "2027-01-03 12:00 UTC+1", by itself or in a sentence. Here it is said as a
   visitor reads it: today, tomorrow, a day and a month, and the year where it is another one. The zone is the core's; it is
   named where this computer's clock has another. */
(function (global) {
  'use strict';
  var EW = global.EW, t = EW.t;
  var FULL = /(\d{4})-(\d\d)-(\d\d) (\d\d):(\d\d) UTC(?:([+-])(\d{1,2})(?::(\d\d))?)?/g;
  var DAY = 86400;

  function two(n) { return (n < 10 ? '0' : '') + n; }
  function say(m, clock) {
    var shift = m[6] ? (m[6] === '-' ? -60 : 60) * (Number(m[7]) * 60 + Number(m[8] || 0)) : 0;
    var at = Date.UTC(m[1], m[2] - 1, m[3], m[4], m[5]) / 1000, now = Math.floor(Date.now() / 1000) + shift;
    var d = new Date(at * 1000), days = Math.floor(at / DAY) - Math.floor(now / DAY);
    var hour = two(d.getUTCHours()) + ':' + two(d.getUTCMinutes());
    if (shift !== -60 * new Date((at - shift) * 1000).getTimezoneOffset()) hour += ' ' + m[0].slice(17);
    if (clock && days === 0) return hour;
    var near = { '-1': 'WMsgYesterday', '0': 'DateToday', '1': 'WWhenTomorrow' }[days];
    if (near) return t('WWhenNear', t(near), hour);
    var day = t('DayOfMonth', t('MonthsShort').split(' ')[d.getUTCMonth()], d.getUTCDate());
    if (d.getUTCFullYear() !== new Date(now * 1000).getUTCFullYear()) day = t('WWhenYear', d.getUTCFullYear(), day);
    return t('WWhenDay', day, hour);
  }
  function put(s, clock) { return s.replace(FULL, function () { return say(arguments, clock); }); }

  /* What is for comparing with other records, or shows what a setting does, stays as it is; and so does what someone wrote. */
  var LEAVE = { minute: 1, now: 1, raw: 1, text: 1 }, WRITTEN = { 'pay-doc': 1, 'pay-terms': 1, 'order-docs': 1, complaint: 1 };
  function plain(v, name, over) {
    if (typeof v === 'string') return LEAVE[name] ? v : put(v, name === 'checkedAt' || (name === 'at' && over === 'sync'));
    if (!v || typeof v !== 'object' || WRITTEN[name]) return v;
    if (Array.isArray(v)) return v.map(function (x) { return plain(x, name, over); });
    /* What happened to an order: the day stands first, the minute last. */
    if (name === 'record') (v.rows || []).forEach(function (r) { if (r[3]) r[0] = r[3]; });
    Object.keys(v).forEach(function (k) { v[k] = plain(v[k], k, name); });
    return v;
  }
  global.EvWhen = { plain: plain };
})(window);
