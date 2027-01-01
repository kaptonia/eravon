(function (global) {
  'use strict';
  var EW = global.EW;
  var M = EW.motion = {};
  var root = document.documentElement;
  var mq = global.matchMedia ? global.matchMedia('(prefers-reduced-motion: reduce)') : null;

  M.calm = function () { return EW.env.selftest || EW.env.motion === 'reduce' || !!(mq && mq.matches && EW.env.motion !== 'full'); };
  M.apply = function () { if (M.calm()) root.setAttribute('data-calm', ''); else root.removeAttribute('data-calm'); };
  if (mq && mq.addEventListener) mq.addEventListener('change', M.apply);

  M.ms = function (n) { return n * (EW.env.slow || 1); };

  var running = null, held = null;
  /* A screen that draws itself anew while it is still coming waits until it has come. */
  M.page = function (kind, paint) {
    var can = !EW.env.selftest && kind !== 'none' && (kind === 'morph' || typeof document.startViewTransition === 'function') && document.visibilityState === 'visible';
    if (can && kind === 'morph' && running) { held = paint; return; }
    held = null;
    if (!can) { paint(); return; }
    if (running) { try { running.skipTransition(); } catch (e) {  } }
    if (kind === 'morph') { var was = M.before(document.querySelector('.ev-main')); paint(); M.after(was, document.querySelector('.ev-main')); return; }
    root.setAttribute('data-vt', kind);
    var vt;
    try { vt = document.startViewTransition(paint); } catch (e) { root.removeAttribute('data-vt'); paint(); return; }
    running = vt;
    var done = function () { if (running !== vt) return; running = null; root.removeAttribute('data-vt'); clearFly(); if (held) { var p = held; held = null; M.page('morph', p); } };
    vt.finished.then(done, done);
    if (vt.ready) vt.ready.catch(function () {  });
  };

  var flying = null;
  function clearFly() { Array.prototype.forEach.call(document.querySelectorAll('.ev-fly'), function (n) { n.classList.remove('ev-fly'); }); flying = null; }
  M.fly = function (el) {
    var sum = el && el.querySelector && el.querySelector('.ev-row-trail .ev-amount-num');
    clearFly();
    if (!sum || EW.env.selftest) return;
    sum.classList.add('ev-fly');
    flying = sum.textContent;
  };

  M.land = function (app) {
    if (!flying || !app) return;
    var t = app.querySelector('.ev-hero .ev-amount-num');
    if (t && t.textContent === flying) t.classList.add('ev-fly');
  };

  var last = {};
  M.slider = function (box, thumb, on, name) {
    if (!on || !thumb) return;
    function place(x, w) { thumb.style.transform = 'translateX(' + x + 'px)'; thumb.style.inlineSize = w + 'px'; }
    function measure() {
      var rtl = global.getComputedStyle(box).direction === 'rtl';
      return { x: rtl ? -(box.scrollWidth - on.offsetLeft - on.offsetWidth) : on.offsetLeft, w: on.offsetWidth };
    }
    var at = null;
    function run() {
      if (!box.isConnected) return;
      var now = measure();
      if (!now.w) return;
      at = now;
      box.setAttribute('data-live', '');
      var was = name ? last[name] : null;
      box.setAttribute('data-still', '');
      if (was && !M.calm() && (was.x !== now.x || was.w !== now.w)) {
        place(was.x, was.w);
        void thumb.offsetWidth;
        box.removeAttribute('data-still');
      }
      place(now.x, now.w);
      if (name) { last[name] = now; if (was && !M.calm()) follow(now); }
      global.requestAnimationFrame(function () { box.removeAttribute('data-still'); });
    }
    /* Notes where it is while it slides: pressed again before it has come, it goes on from there. */
    function follow(to) {
      var end = Date.now() + M.ms(700);
      (function look() {
        if (!thumb.isConnected || (last[name] && last[name].to !== to && last[name] !== to)) return;
        var css = global.getComputedStyle(thumb), x = new global.DOMMatrixReadOnly(css.transform).m41, w = parseFloat(css.inlineSize || css.width);
        if (Date.now() > end || (Math.abs(x - to.x) < .3 && Math.abs(w - to.w) < .3)) { last[name] = to; return; }
        last[name] = { x: x, w: w, to: to };
        global.requestAnimationFrame(look);
      })();
    }
    if (EW.env.selftest) return;
    box.setAttribute('data-live', '');
    if (box.isConnected) run(); else soon(run);
    if (typeof global.ResizeObserver === 'function') {
      var ro = new global.ResizeObserver(function () {
        if (!box.isConnected) { ro.disconnect(); return; }
        var now = measure();
        if (!now.w || (at && at.x === now.x && at.w === now.w)) return;
        at = now;
        box.setAttribute('data-live', ''); box.setAttribute('data-still', '');
        place(now.x, now.w); if (name) last[name] = now;
      });
      soon(function () { ro.observe(box); });
    }
  };

  var queue = [];
  function soon(fn) { queue.push(fn); if (queue.length === 1) global.setTimeout(M.flush, 0); }
  M.soon = soon;
  M.flush = function () { var q = queue; queue = []; q.forEach(function (fn) { fn(); }); };

  var kept = {};

  M.was = function (name, value) {
    var w = kept[name];
    kept[name] = value;
    return w;
  };
  M.forget = function () { last = {}; kept = {}; };

  M.count = function (el, from, to, say) {
    if (M.calm() || document.visibilityState !== 'visible' || from === to) { el.textContent = say(to); return; }
    var t0 = null, span = M.ms(900);
    el.textContent = say(from);
    function step(t) {
      if (!el.isConnected && t0 !== null) return;
      if (t0 === null) t0 = t;
      var p = Math.min(1, (t - t0) / span), k = 1 - Math.pow(1 - p, 4);
      el.textContent = say(from + (to - from) * k);
      if (p < 1) global.requestAnimationFrame(step);
    }
    global.requestAnimationFrame(step);
  };

  var KINDS = '.ev-hero, .ev-group-head, .ev-list, .ev-kvs, .ev-card, .ev-row, .ev-kv, .ev-opt, .ev-banner, .ev-seg, .ev-rail, .ev-steps:not(.ev-steps--row) > .ev-step, .ev-qr, .ev-doc, .ev-mark, .ev-hint, .ev-dock, .ev-foot, .ev-confirm-amount, .ev-t, .ev-result-head, .ev-addr--block, .ev-words, .ev-field, .ev-check, .ev-empty, .ev-msg, .ev-timeline, .ev-skel, .ev-checks, .ev-split, .ev-loading, .ev-pickoff, .ev-dock-note, .ev-dock > .ev-box, .ev-box > .ev-ik';
  var TITLE = '.ev-row-title, .ev-kv-k, .ev-group-title, .ev-opt-name, .ev-step-word, .ev-banner-head, .ev-field-label, .ev-hero-title, .ev-confirm-label';
  function kindOf(el) { return (el.getAttribute('class') || '').split(' ')[0]; }
  function nameOf(el) {
    var k = kindOf(el);
    if (k === 'ev-row' || k === 'ev-kv' || k === 'ev-opt' || k === 'ev-step' || k === 'ev-group-head' || k === 'ev-hero' || k === 'ev-field' || k === 'ev-banner') {
      var t = el.querySelector(TITLE);
      if (k === 'ev-step' && t) t = t.firstChild;
      return k + '|' + (t ? t.textContent.slice(0, 40) : '');
    }
    if (k === 'ev-list' || k === 'ev-kvs' || k === 'ev-card') {
      var g = el.closest('.ev-group'), head = g && g.querySelector('.ev-group-title'), first = el.querySelector(TITLE);
      return 'card|' + (head ? head.textContent : (first ? first.textContent.slice(0, 40) : ''));
    }
    if (k === 'ev-msg') { var b = el.querySelector('.ev-msg-body'); return k + '|' + (b || el).textContent.slice(0, 40); }
    if (k === 'ev-ik') { var by = el.parentElement.querySelector(TITLE); return k + '|' + (el.getAttribute('aria-label') || '') + '|' + (by ? by.textContent.slice(0, 40) : ''); }
    if (k === 'ev-t' || k === 'ev-hint' || k === 'ev-pickoff') return k + '|' + el.textContent.slice(0, 40);
    return k;
  }
  function survey(root, y0) {
    var map = new Map(), n = {};
    Array.prototype.forEach.call(root.querySelectorAll(KINDS), function (el) {
      var r = el.getBoundingClientRect();
      if (!r.width || !r.height) return;
      var fold = el.closest('details:not([open])');
      if (fold && !el.closest('summary')) return;
      var name = nameOf(el), i = n[name] = (n[name] || 0) + 1;
      var amount = el.querySelector(':scope .ev-amount-num');
      map.set(name + '#' + i, { el: el, x: r.left, y: r.top - y0, w: r.width, h: r.height, state: el.getAttribute('data-state'), sign: /^ev-(qr|addr)$/.test(kindOf(el)) ? el.innerHTML : null, text: valueOf(el), amount: amount ? amount.textContent : null });
    });
    return map;
  }

  var PARTS = '.ev-kv-v, .ev-row-sub, .ev-row-trail, .ev-step-sub, .ev-hero-status, .ev-hero-lines, .ev-hero-sub, .ev-hero-trail, .ev-key > span, .ev-hero .ev-amount-unit';
  function valueOf(el) { return Array.prototype.map.call(el.querySelectorAll(PARTS), function (p) { return p.textContent; }); }

  /* A chosen part changes what lies under its bar as a whole. It is put there at once and comes a little way from the
     side that was pressed; nothing fades, which would leave the place empty for a moment. */
  function segOf(root) {
    return Array.prototype.map.call(root.querySelectorAll('.ev-seg'), function (seg) {
      var opts = Array.prototype.slice.call(seg.querySelectorAll('.ev-seg-opt')), node = seg, under = [];
      function rest(n) { var out = []; while ((n = n.nextElementSibling)) if (!/ev-(dock|foot)\b/.test(n.className)) out.push(n); return out; }
      while (node !== root && !(under = rest(node)).length) node = node.parentElement;
      return { name: opts.map(function (o) { return o.textContent.replace(/[\d\s]+/g, ''); }).join('|'), at: Number(seg.dataset.at), under: under, text: under.map(function (n) { return n.textContent; }).join('\n') };
    });
  }
  M.hop = function (list, way) {
    if (EW.env.selftest || M.calm()) return;
    var css = global.getComputedStyle(document.documentElement), x = (way > 0 ? 14 : -14) * (css.direction === 'rtl' ? -1 : 1);
    list.forEach(function (n) { if (n && n.animate) n.animate({ transform: ['translateX(' + x + 'px)', 'none'] }, { duration: M.ms(320), easing: css.getPropertyValue('--ev-ease-soft').trim() || 'ease' }); });
  };
  function segMoved(was, now) {
    var hit = null;
    now.forEach(function (n) {
      var o = was.filter(function (x) { return x.name === n.name; })[0];
      if (!hit && o && o.at >= 0 && n.at >= 0 && o.at !== n.at && o.text !== n.text) hit = { was: o, now: n, way: n.at > o.at ? 1 : -1 };
    });
    return hit;
  }

  M.before = function (root, box) {
    if (!root || EW.env.selftest || M.calm() || document.visibilityState !== 'visible') return null;
    var y0 = box ? box.getBoundingClientRect().top : 0;
    return { map: survey(root, y0), y0: y0, seg: segOf(root) };
  };

  M.after = function (was, root, box) {
    if (!was || !root || !root.animate) return;
    var y0 = box ? box.getBoundingClientRect().top : 0, x0 = box ? box.getBoundingClientRect().left : 0;
    var now = survey(root, y0), css = global.getComputedStyle(document.documentElement);
    var soft = css.getPropertyValue('--ev-ease-soft').trim() || 'ease', T = M.ms(440);
    var moved = new Map(), vh = global.innerHeight, busy = false;
    var hop = segMoved(was.seg, segOf(root));
    function inside(list, el) { return list.some(function (n) { return n.contains(el); }); }
    if (hop) {
      M.hop(hop.now.under, hop.way);
      was.map.forEach(function (o, key) { if (inside(hop.was.under, o.el)) was.map.delete(key); });
      now.forEach(function (n, key) { if (inside(hop.now.under, n.el)) now.delete(key); });
    }
    now.forEach(function (n, key) {
      var o = was.map.get(key);
      if (!o) return;
      n.el.setAttribute('data-old', '');
      if (n.state !== null && n.state !== o.state) n.el.removeAttribute('data-old');
      var dy = kindOf(n.el) === 'ev-dock' ? o.y + o.h - n.y - n.h : o.y - n.y;
      moved.set(n.el, dy);
      var up = n.el.parentElement, base = 0;
      while (up && up !== root) { if (moved.has(up)) { base = moved.get(up); break; } up = up.parentElement; }
      var d = dy - base;
      if ((n.y > vh && o.y > vh) || Math.abs(d) > vh) d = 0;
      var card = /ev-(list|kvs|card|hero)\b/.test(n.el.className) && !/ev-hero--center/.test(n.el.className) && !(box && !n.el.closest('.ev-card'));
      var frames = {}, any = false;
      if (Math.abs(d) > .5) { frames.transform = ['translateY(' + d + 'px)', 'none']; any = busy = true; }
      if (card && n.h - o.h > 1) { frames.clipPath = ['inset(-20px -20px ' + (n.h - o.h) + 'px round 20px)', 'inset(-20px -20px -30px round 20px)']; any = busy = true; }
      if (any) n.el.animate(frames, { duration: T, easing: soft });

      if (card && o.h - n.h > 1 && n.y < vh) {
        busy = true; n.el.setAttribute('data-lag', '');
        n.el.animate({ blockSize: [o.h + 'px', n.h + 'px'] }, { duration: T, easing: soft, pseudoElement: '::after' }).finished.then(function () { n.el.removeAttribute('data-lag'); }, function () { n.el.removeAttribute('data-lag'); });
      }
      if (o.amount !== null && n.amount !== null && o.amount !== n.amount) {
        var num = n.el.querySelector('.ev-amount-num');
        if (num && !num.dataset.rolled) roll(num, o.amount, n.amount);
      }

      if (n.sign !== null && o.sign !== null && n.sign !== o.sign) n.el.animate({ opacity: [0, 1], filter: ['blur(8px)', 'blur(0)'] }, { duration: M.ms(420), easing: 'ease' });
      Array.prototype.forEach.call(n.el.querySelectorAll(PARTS), function (p, i) {
        if (p.querySelector('.ev-stepper')) return;
        if (p.closest('[data-blurred]') || n.text[i] === o.text[i] || (o.amount !== n.amount && p.querySelector('.ev-amount-num'))) return;
        if (innerOwner(p, n.el)) return;
        p.setAttribute('data-blurred', '');
        p.animate({ opacity: [0, 1], filter: ['blur(5px)', 'blur(0)'] }, { duration: M.ms(260), easing: 'ease' }).finished.then(function () { p.removeAttribute('data-blurred'); }, function () {  });
      });
    });

    now.forEach(function (n, key) {
      if (was.map.has(key) || n.y > vh) return;
      var up = n.el.parentElement;
      while (up && up !== root) { if (up.hasAttribute('data-came')) return; up = up.parentElement; }
      n.el.setAttribute('data-came', '');
      if (n.el.hasAttribute('data-new')) return;
      n.el.animate({ opacity: [0, 1], transform: ['translateY(8px)', 'none'] }, { duration: M.ms(320), delay: M.ms(busy ? 90 : 30), easing: 'ease-out', fill: 'backwards' });
    });

    var layer = null;
    was.map.forEach(function (o, key) {
      if (now.has(key) || o.y > vh || o.y + o.h < 0 || /ev-(dock|foot|loading|skel)\b/.test(kindOf(o.el))) return;
      var up = o.el.parentElement;
      while (up) { if (up.hasAttribute && up.hasAttribute('data-gone')) return; up = up.parentElement; }
      o.el.setAttribute('data-gone', '');
      if (!layer) { layer = document.createElement('div'); layer.className = 'ev-ghosts'; layer.setAttribute('aria-hidden', 'true'); layer.inert = true; (box || root.closest('.ev-app') || document.body).appendChild(layer); }
      var g = o.el.cloneNode(true);
      g.removeAttribute('id');
      g.style.cssText += ';position:' + (box ? 'absolute' : 'fixed') + ';margin:0;left:' + (o.x - x0) + 'px;top:' + o.y + 'px;inline-size:' + o.w + 'px;block-size:' + o.h + 'px';
      layer.appendChild(g);
    });
    if (layer) layer.animate({ opacity: [1, 0], filter: ['blur(0)', 'blur(4px)'] }, { duration: M.ms(170), easing: 'ease-out', fill: 'forwards' }).finished.then(function () { layer.remove(); }, function () { layer.remove(); });
    now.forEach(function (n) { n.el.removeAttribute('data-came'); });
  };

  function innerOwner(p, el) { var u = p.closest(KINDS); return u && u !== el; }

  function roll(el, from, to) {
    var html = el.innerHTML, num = function (s) { return parseFloat(String(s).replace(/[^\d.]/g, '')) || 0; }, up = num(to) >= num(from);
    el.dataset.rolled = '';
    var end = function () { el.innerHTML = html; delete el.dataset.rolled; };
    if (from.length !== to.length) { el.animate({ opacity: [0, 1], filter: ['blur(6px)', 'blur(0)'], transform: ['translateY(' + (up ? 10 : -10) + 'px)', 'none'] }, { duration: M.ms(320), easing: 'ease-out' }).finished.then(end, end); return; }
    var walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT), nodes = [], node, i = 0, k = 0, last = null;
    while ((node = walker.nextNode())) nodes.push(node);
    nodes.forEach(function (t) {
      var bits = document.createDocumentFragment();
      Array.prototype.forEach.call(t.nodeValue, function (ch) {
        var s = document.createElement('span'), was = from[i]; i += 1;
        s.className = 'ev-digit'; s.textContent = ch; bits.appendChild(s);
        if (ch === was) return;
        var o = document.createElement('i'); o.textContent = was; s.appendChild(o);
        s.dataset.way = up ? 'up' : 'down'; s.style.setProperty('--ev-k', k); k += 1; last = s;
      });
      t.parentNode.replaceChild(bits, t);
    });
    global.setTimeout(end, M.ms(420 + k * 24));
  }
  M.roll = roll;

  var ticking = false;
  function onScroll() {
    if (ticking) return;
    ticking = true;
    global.requestAnimationFrame(function () { ticking = false; M.scrolled(); });
  }
  M.scrolled = function () {
    var app = document.querySelector('.ev-app');
    if (!app) return;
    var y = global.scrollY || document.documentElement.scrollTop || 0;
    app.toggleAttribute('data-scrolled', y > 4);
    var head = app.querySelector('.ev-head-title');
    app.toggleAttribute('data-titled', !!head && head.getBoundingClientRect().bottom < 56);
  };
  if (!EW.env.selftest) global.addEventListener('scroll', onScroll, { passive: true });

  M.dragSheet = function (dlg, grip, locked, dismiss) {
    var from = null, y = 0, t = 0, v = 0;
    grip.addEventListener('pointerdown', function (ev) {
      if (EW.band() !== 'phone' || (ev.target.closest && ev.target.closest('button'))) return;
      from = ev.clientY; y = 0; v = 0; t = ev.timeStamp;
      try { grip.setPointerCapture(ev.pointerId); } catch (e) {  }
      dlg.setAttribute('data-drag', '');
    });
    grip.addEventListener('pointermove', function (ev) {
      if (from === null) return;
      var d = ev.clientY - from;
      var ny = d < 0 ? d * .12 : (locked ? d * .16 : d);
      if (ev.timeStamp > t) v = (ny - y) / (ev.timeStamp - t);
      y = ny; t = ev.timeStamp;
      dlg.style.transform = 'translateY(' + y + 'px)';
    });
    function up() {
      if (from === null) return;
      from = null;
      dlg.style.setProperty('--ev-drag', y + 'px');
      if (!locked && (y > Math.min(140, dlg.offsetHeight * .35) || v > .7)) { dlg.style.transform = ''; dlg.removeAttribute('data-drag'); dismiss(); return; }
      if (dlg.animate && !M.calm()) dlg.animate([{ transform: 'translateY(' + y + 'px)' }, { transform: 'none' }], { duration: M.ms(380), easing: 'cubic-bezier(.22,1,.36,1)' });
      dlg.style.transform = '';
      dlg.setAttribute('data-swap', ''); dlg.setAttribute('data-inplace', '');
      dlg.removeAttribute('data-drag');
    }
    grip.addEventListener('pointerup', up);
    grip.addEventListener('pointercancel', up);
  };

  M.sheetHeight = function (dlg, fromH) {
    if (M.calm() || !dlg.animate || !fromH) return;
    var to = dlg.offsetHeight;
    if (Math.abs(to - fromH) < 2) return;
    dlg.animate([{ blockSize: fromH + 'px' }, { blockSize: to + 'px' }], { duration: M.ms(380), easing: 'cubic-bezier(.22,1,.36,1)' });
  };
})(window);
