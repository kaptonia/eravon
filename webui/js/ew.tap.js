/* A press while the screen is changing lands on nothing, and one on a key that is drawn again gives no click.
   Here the change ends at once and the press goes to the key now at that place; a main or a dangerous key has to be
   pressed again, because nobody has read that screen yet. The second of two quick presses is not passed on. */
(function (global) {
  'use strict';
  var EW = global.EW, doc = global.document, start = doc.startViewTransition;
  if (EW.env.selftest) return;
  var KEYS = 'button, label, summary, input, textarea, select';
  var TWICE = 400, NEAR = 30, HELD = 700, STILL = 10;
  var change = null, down = null, last = { t: -TWICE, x: 0, y: 0 };

  if (typeof start === 'function') {
    doc.startViewTransition = function (paint) {
      var mine = change = start.call(doc, paint);
      function over() { if (change === mine) change = null; }
      mine.finished.then(over, over);
      return mine;
    };
  }
  function keyAt(x, y) { var el = doc.elementFromPoint(x, y); return el && el.closest(KEYS); }
  function wordOf(key) { return key.getAttribute('aria-label') || key.textContent; }
  function press(key) {
    if (!key || key.disabled) return;
    if (/^(INPUT|TEXTAREA|SELECT)$/.test(key.tagName) && key.type !== 'checkbox') key.focus(); else key.click();
  }
  function grave(key) { return !!key && /ev-key--(main|danger)\b/.test(key.className); }

  doc.addEventListener('pointerdown', function (ev) {
    var at = ev.target.closest ? ev.target.closest(KEYS) : null;
    down = ev.isPrimary && ev.button === 0 ? { x: ev.clientX, y: ev.clientY, t: ev.timeStamp, key: at, word: at && wordOf(at), change: change, done: false } : null;
    if (change) change.skipTransition();
  }, true);

  function settle(d, x, y, t) {
    if (d.done) return;
    d.done = true;
    var twice = t - last.t < TWICE && Math.hypot(x - last.x, y - last.y) < NEAR;
    last = { t: t, x: x, y: y };
    var was = d.change || change;
    if (d.key) {
      if (d.key.isConnected) return;
      var same = function () { var key = keyAt(x, y); if (key && wordOf(key) === d.word) press(key); };
      if (was) was.finished.then(same, same); else same();
    } else if (was && !twice) {
      var then = function () { var key = keyAt(x, y); if (!grave(key)) press(key); };
      was.finished.then(then, then);
    }
  }
  doc.addEventListener('click', function (ev) {
    if (!ev.isTrusted || !down) return;
    if (ev.target.closest && ev.target.closest(KEYS)) { down.done = true; last = { t: ev.timeStamp, x: ev.clientX, y: ev.clientY }; return; }
    settle(down, ev.clientX, ev.clientY, ev.timeStamp);
  }, true);
  doc.addEventListener('pointerup', function (ev) {
    var d = down, x = ev.clientX, y = ev.clientY, t = ev.timeStamp;
    if (!d || t - d.t > HELD || Math.hypot(x - d.x, y - d.y) > STILL) return;
    global.setTimeout(function () { settle(d, x, y, t); }, 0);
  }, true);
  doc.addEventListener('pointercancel', function () { down = null; }, true);
})(window);
