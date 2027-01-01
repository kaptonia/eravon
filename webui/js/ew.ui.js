(function (global) {
  'use strict';
  var EW = global.EW;
  var h = EW.h;
  var ui = EW.ui = {};

  function wire(el, o, isKey) {
    var pane = EW.pane;
    var disabled = !!o.disabled || !!o.busy;
    if (o.disabled) {
      if (!o.why && !o.quiet) EW.audit.add('nowhy', 'a key that is off says no reason: ' + (o.label || o.title || o.name || ''));
    } else if (o.busy) {
    } else if (o.step) {
      if (EW.host && !EW.host.canStep(o.step)) EW.audit.add('unwired', o.step);
    } else if (o.go) {
      if (EW.resolve && !EW.resolve(o.go)) EW.audit.add('dangling', 'a key leads to no screen: ' + o.go);
    } else if (!o.back && !o.onclick) {
      EW.audit.add('dead', (o.label || o.title || o.name || el.textContent || '').slice(0, 40));
    }
    if (disabled) return;
    el.addEventListener('click', function (ev) {
      if (el.getAttribute('aria-busy') === 'true') return;
      if (o.onclick) o.onclick(ev);
      if (o.step) {
        EW.motion.fly(el);
        var p = EW.host.step(o.step, typeof o.args === 'function' ? o.args() : o.args, pane);
        if (isKey && p && typeof p.then === 'function') {
          el.setAttribute('aria-busy', 'true');
          var done = function () { el.removeAttribute('aria-busy'); };
          p.then(done, done);
        }
      } else if (o.go) {
        EW.motion.fly(el);
        if (pane) EW.router.fromPane(o.go, o.goArgs); else EW.go(o.go, o.goArgs, o.clear);
      } else if (o.back) {
        EW.back();
      }
    });
  }
  ui.wire = wire;

  ui.text = function (text, o) {
    o = o || {};
    var cls = 'ev-t';
    if (o.size) cls += ' ev-t--' + o.size;
    if (o.tone) cls += ' ev-t--' + o.tone;
    if (o.strong) cls += ' ev-t--strong';
    if (o.mono) cls += ' ev-t--mono';
    if (o.center) cls += ' ev-t--center';
    if (o.pre) cls += ' ev-t--pre';
    var tag = o.tag || (o.size === 'title' ? 'h2' : 'p');
    var el = h(tag, { 'class': cls });
    if (o.mono || o.ltr) el.appendChild(h('bdi', { dir: 'ltr' }, text)); else h.append(el, text);
    return el;
  };

  ui.title = function (text) { return ui.text(text, { size: 'title', tag: 'h1' }); };

  ui.lead = function (text) { return ui.text(text, { tone: 'dim' }); };

  ui.hint = function (text, o) {
    o = o || {};
    return h('p.ev-hint', null, o.icon ? EW.icon(o.icon, 16) : null, h('span', null, text));
  };

  ui.link = function (o) {
    var el = h('button.ev-link', { type: 'button', disabled: !!o.disabled, title: o.disabled ? o.why : null }, o.label, o.icon ? EW.icon(o.icon, 16) : null);
    wire(el, o, false);
    return el;
  };

  ui.key = function (o) {
    var cls = 'ev-key ev-key--' + (o.kind || 'plain');
    if (o.danger) cls += ' ev-key--danger';
    if (o.wide) cls += ' ev-key--wide';
    if (o.small) cls += ' ev-key--small';
    var el = h('button', { type: 'button', 'class': cls, disabled: !!o.disabled || !!o.busy, 'aria-busy': o.busy ? 'true' : null, 'aria-label': o.aria || (o.kind === 'round' ? o.label : null) },
      o.icon ? EW.icon(o.icon, o.small ? 16 : (o.kind === 'round' ? 24 : 20)) : null, o.label && o.kind !== 'round' ? h('span', null, o.label) : null, o.badge ? ui.badge(o.badge) : null);
    wire(el, o, true);
    if (o.disabled && o.why && !o.whyElsewhere) {
      return h('div', { 'class': 'ev-keywrap' + (o.wide ? ' ev-keywrap--wide' : '') }, el, h('p.ev-why', null, o.why));
    }
    return el;
  };

  ui.iconKey = function (o) {
    var el = h('button.ev-ik', { type: 'button', 'aria-label': o.label, title: o.disabled && o.why ? o.why : o.label, disabled: !!o.disabled, 'aria-busy': o.busy ? 'true' : null },
      EW.icon(o.icon), o.mark ? h('i.ev-ik-mark', { dataset: { tone: o.mark } }) : null);
    wire(el, { step: o.step, args: o.args, go: o.go, goArgs: o.goArgs, back: o.back, onclick: o.onclick, disabled: o.disabled, why: o.why, label: o.label }, true);
    return el;
  };

  ui.foot = function (o) {
    var keys = EW.util.list(o.keys).filter(Boolean);
    return h('div', { 'class': 'ev-foot' + (o.stack ? ' ev-foot--stack' : '') },
      o.note ? h('p.ev-why', null, o.note) : null,
      h('div.ev-foot-keys', null, keys));
  };

  function totalBar(o, keys) {
    var why = o.why ? (o.why.onclick || o.why.go || o.why.step ? (function () { var b = h('button.ev-chip', { type: 'button' }, o.why.label, EW.icon('chevron', 16)); wire(b, o.why, false); return b; })() : h('span.ev-chip', null, o.why.label)) : null;
    return h('div.ev-dock.ev-dock--bar', null, why, h('div.ev-bill', null, h('div.ev-bill-sum', null, h('small', null, o.totalLabel), ui.amount(o.total, { small: true })), keys),
      o.below ? (o.below.nodeType ? o.below : h('p.ev-dock-note', null, o.below)) : null);
  }
  ui.dock = function (o) {
    var keys = EW.util.list(o.keys).filter(Boolean);
    if (o.total) return totalBar(o, keys);
    return h('div.ev-dock', null,
      o.note ? (o.note.nodeType ? h('div.ev-dock-note', null, o.note) : h('p.ev-dock-note', null, o.note)) : null,
      o.body || null,
      keys.length ? h('div', { 'class': 'ev-foot' + (o.stack || keys.length === 1 ? ' ev-foot--stack' : '') }, h('div.ev-foot-keys', null, keys)) : null,
      o.below ? (o.below.nodeType ? o.below : h('p.ev-dock-note', null, o.below)) : null);
  };

  var ARABIC_DIGITS = /[\u0660-\u0669\u06F0-\u06F9]/g;
  function latinDigits(s) {
    return s.replace(ARABIC_DIGITS, function (c) {
      var n = c.charCodeAt(0);
      return String(n >= 0x06F0 ? n - 0x06F0 : n - 0x0660);
    });
  }

  ui.field = function (o) {
    var id = EW.util.uid('f');
    if (o.picker) return pickerField(o, id);
    var area = o.type === 'textarea';
    var kind = o.type === 'search' ? 'search' : (o.type === 'password' ? 'password' : 'text');
    var input = h(area ? 'textarea' : 'input', {
      id: id, 'class': 'ev-input' + (o.mono ? ' ev-input--mono' : ''),
      type: area ? null : kind, name: o.name || null, placeholder: o.placeholder || null,
      disabled: !!o.disabled, readonly: !!o.readonly, rows: area ? (o.rows || 3) : null, maxlength: o.max || null,
      inputmode: o.type === 'number' ? 'decimal' : (o.inputmode || null),
      autocomplete: o.autocomplete || 'off', autocapitalize: 'off', spellcheck: 'false',
      dir: (o.mono || o.type === 'number' || o.type === 'password') ? 'ltr' : null,
      'aria-invalid': o.error ? 'true' : null, 'aria-describedby': (o.error || o.help) ? id + '-s' : null
    });
    if (o.value !== undefined && o.value !== null) input.value = o.value;
    input.addEventListener('input', function () {
      if (o.type === 'number') {
        var fixed = latinDigits(input.value);
        if (fixed !== input.value) input.value = fixed;
      }
      if (o.oninput) o.oninput(input.value);
    });
    if (o.onenter) input.addEventListener('keydown', function (ev) { if (ev.key === 'Enter' && !area) o.onenter(input.value); });
    var box = h('div', { 'class': 'ev-field-box' + (o.eye ? ' ev-field-box--trail' : '') + (kind === 'search' ? ' ev-field-box--lead' : '') + (o.action ? ' ev-field-box--act' : '') },
      kind === 'search' ? h('span.ev-field-lead', null, EW.icon('search')) : null, input, o.action || null);
    if (o.eye) {
      var shown = false;
      var eye = h('button.ev-ik.ev-field-trail', { type: 'button', 'aria-label': EW.say('show'), 'aria-pressed': 'false' }, EW.icon('eye'));
      eye.addEventListener('click', function () {
        shown = !shown;
        input.type = shown ? 'text' : 'password';
        eye.setAttribute('aria-pressed', String(shown));
        eye.replaceChild(EW.icon(shown ? 'eye-off' : 'eye'), eye.firstChild);
      });
      box.appendChild(eye);
    }
    var el = h('div', { 'class': 'ev-field' + (o.error ? ' ev-field--bad' : '') + (o.line ? ' ev-field--line' : '') },
      o.label ? h('label.ev-field-label', { 'for': id }, o.label) : null,
      box,
      o.error ? h('p.ev-field-err', { id: id + '-s', role: 'alert' }, o.error) : (o.help ? h('p.ev-field-help', { id: id + '-s' }, o.help) : null));
    if (!o.label) input.setAttribute('aria-label', o.aria || o.placeholder || '');
    el.input = input;
    return el;
  };

  function pickerField(o, id) {
    var said = (o.error || o.help) ? id + '-s' : null;
    var key = h('button.ev-input.ev-input--pick', { id: id, type: 'button', disabled: !!o.disabled, 'aria-invalid': o.error ? 'true' : null, 'aria-describedby': said },
      o.value ? h('span', null, o.value) : h('span.ev-t--faint', null, o.placeholder || ''));
    wire(key, o, true);
    var el = h('div', { 'class': 'ev-field' + (o.error ? ' ev-field--bad' : '') + (o.line ? ' ev-field--line' : '') },
      o.label ? h('label.ev-field-label', { 'for': id }, o.label) : null,
      h('div.ev-field-box', null, key, h('span.ev-select-arrow', null, EW.icon('down', 16))),
      o.error ? h('p.ev-field-err', { id: said, role: 'alert' }, o.error) : (o.help ? h('p.ev-field-help', { id: said }, o.help) : null));
    if (!o.label) key.setAttribute('aria-label', o.aria || o.placeholder || '');
    el.input = key;
    return el;
  }

  ui.select = function (o) {
    var id = EW.util.uid('s');
    var sel = h('select.ev-input', { id: id, disabled: !!o.disabled, 'aria-label': o.label ? null : (o.aria || '') });
    o.options.forEach(function (op) {
      var node = h('option', { value: op.id }, op.label);
      if (op.id === o.value) node.selected = true;
      sel.appendChild(node);
    });
    if (o.step && EW.host && !EW.host.canStep(o.step)) EW.audit.add('unwired', o.step);
    sel.addEventListener('change', function () {
      if (o.onpick) o.onpick(sel.value);
      if (o.step) { var a = {}; a[o.name || 'v'] = sel.value; EW.host.step(o.step, a); }
    });
    var el = h('div', { 'class': 'ev-field' + (o.small ? ' ev-select--small' : '') },
      o.label ? h('label.ev-field-label', { 'for': id }, o.label) : null,
      h('div.ev-field-box', null, sel, h('span.ev-select-arrow', null, EW.icon('down', 16))),
      o.help ? h('p.ev-field-help', null, o.help) : null);
    el.input = sel;
    return el;
  };

  function pickable(o, opt, a) {
    return function () {
      if (o.onpick) o.onpick(opt.id);
      if (o.step) { a = {}; a[o.name || 'v'] = opt.id; EW.host.step(o.step, a, o.pane); }
      if (opt.go) EW.router.show(opt.go, { by: 'go', replace: true, peer: true });
    };
  }
  function auditPick(o, opts) {
    o.pane = EW.pane;
    if (o.step && EW.host && !EW.host.canStep(o.step)) EW.audit.add('unwired', o.step);
    opts.forEach(function (op) { if (op.go && !EW.resolve(op.go)) EW.audit.add('dangling', 'a key leads to no screen: ' + op.go); });
    if (!o.step && !o.onpick && !opts.some(function (op) { return op.go; })) EW.audit.add('dead', 'a segment or tab does nothing');
  }

  ui.seg = function (o) {
    auditPick(o, o.options);
    var thumb = h('i.ev-seg-thumb', { 'aria-hidden': 'true' });
    var el = h('div.ev-seg', { role: 'radiogroup', 'aria-label': o.label || null }, thumb);
    el.dataset.at = o.options.map(function (x) { return x.id; }).indexOf(o.value);
    var name = 'seg:' + o.options.map(function (x) { return x.id; }).join('|');
    function settle() { EW.motion.slider(el, thumb, el.querySelector('[aria-checked="true"]'), name); }
    o.options.forEach(function (opt) {
      var b = h('button.ev-seg-opt', { type: 'button', role: 'radio', 'aria-checked': String(opt.id === o.value), disabled: !!o.disabled }, opt.label);
      b.addEventListener('click', function () {
        Array.prototype.forEach.call(el.querySelectorAll('.ev-seg-opt'), function (c) { c.setAttribute('aria-checked', String(c === b)); });
        pickable(o, opt)();
        if (el.isConnected) settle();
      });
      el.appendChild(b);
    });
    settle();
    watchOverflow(el);
    return el;
  };

  ui.pageTabs = function (o) {
    auditPick(o, o.options);
    var line = h('i.ev-pagetabs-line', { 'aria-hidden': 'true' });
    var el = h('div.ev-pagetabs', { role: 'tablist' }, line);
    var name = 'tabs:' + o.options.map(function (x) { return x.id; }).join('|');
    function settle() { EW.motion.slider(el, line, el.querySelector('[aria-selected="true"]'), name); }
    o.options.forEach(function (opt) {
      var b = h('button.ev-pagetab', { type: 'button', role: 'tab', 'aria-selected': String(opt.id === o.value) }, opt.label, opt.badge ? ui.badge(opt.badge) : null);
      b.addEventListener('click', function () {
        Array.prototype.forEach.call(el.querySelectorAll('.ev-pagetab'), function (c) { c.setAttribute('aria-selected', String(c === b)); });
        pickable(o, opt)();
        if (el.isConnected) settle();
      });
      el.appendChild(b);
    });
    settle();
    watchOverflow(el);
    return el;
  };

  function watchOverflow(el) {
    if (EW.env.selftest) return;
    function mark() {
      var max = el.scrollWidth - el.clientWidth;
      if (max <= 1) { el.removeAttribute('data-more'); return; }
      var x = Math.abs(el.scrollLeft);
      el.setAttribute('data-more', ((x > 1 ? 'start ' : '') + (x < max - 1 ? 'end' : '')).trim());
    }
    global.setTimeout(function () {
      if (!el.isConnected) return;
      var on = el.querySelector('[aria-selected="true"], [aria-checked="true"]');
      if (on && el.scrollWidth > el.clientWidth + 1) {
        var r = on.getBoundingClientRect(), box = el.getBoundingClientRect();
        if (r.right > box.right) el.scrollLeft += r.right - box.right + 32;
        else if (r.left < box.left) el.scrollLeft -= box.left - r.left + 32;
      }
      mark();
      el.addEventListener('scroll', mark, { passive: true });
      if (typeof global.ResizeObserver === 'function') new global.ResizeObserver(mark).observe(el);
    }, 0);
  }

  ui.toggle = function (o) {
    if (o.step && EW.host && !EW.host.canStep(o.step)) EW.audit.add('unwired', o.step);
    if (!o.step && !o.onchange && !o.disabled) EW.audit.add('dead', 'a switch does nothing: ' + (o.title || ''));
    if (o.disabled && !o.why) EW.audit.add('nowhy', 'a switch that is off says no reason: ' + (o.title || ''));
    var id = EW.util.uid('t');
    var sw = h('button.ev-switch', { type: 'button', role: 'switch', 'aria-checked': String(!!o.on), 'aria-labelledby': id, 'aria-busy': o.busy ? 'true' : null, disabled: !!o.disabled || !!o.busy });
    if (!EW.env.selftest) {
      var was = EW.motion.was('switch:' + (o.title || ''), !!o.on);
      if (was !== undefined && was !== !!o.on) {
        sw.setAttribute('aria-checked', String(was));
        global.requestAnimationFrame(function () { global.requestAnimationFrame(function () { sw.setAttribute('aria-checked', String(!!o.on)); }); });
      }
    }
    sw.addEventListener('click', function () {
      var next = sw.getAttribute('aria-checked') !== 'true';
      sw.setAttribute('aria-checked', String(next));
      EW.motion.was('switch:' + (o.title || ''), next);
      if (o.onchange) o.onchange(next);
      if (o.step) EW.host.step(o.step, EW.util.merge(o.args || {}, { on: next }));
    });
    return h('div', { 'class': 'ev-row' + (o.icon ? ' ev-row--lead' : '') },
      o.icon ? h('span.ev-row-lead', null, EW.icon(o.icon)) : null,
      h('div.ev-row-main', null, h('span.ev-row-title', { id: id }, o.title), (o.disabled && o.why) || o.sub ? h('span.ev-row-sub', null, (o.disabled && o.why) || o.sub) : null),
      o.busy ? ui.spinner(18) : null, sw);
  };

  ui.check = function (o) {
    var box = h('input', { type: 'checkbox', disabled: !!o.disabled });
    box.checked = !!o.checked;
    box.addEventListener('change', function () { if (o.onchange) o.onchange(box.checked); });
    var el = h('label', { 'class': 'ev-check' + (o.disabled ? ' ev-check--off' : '') }, box, h('span', null, o.label));
    el.input = box;
    return el;
  };

  ui.row = function (o) {
    var clickable = !!(o.step || o.go || o.back || o.onclick);
    var lead = o.icon ? EW.icon(o.icon) : (o.tile ? ui.tile(o.tile) : o.lead);
    var cls = 'ev-row' + (lead ? ' ev-row--lead' : '') + (o.compact ? ' ev-row--compact' : '') + (o.danger ? ' ev-row--danger' : '') + (o.clamp ? ' ev-row--clamp' : '') + (o.on ? ' ev-row--on' : '');
    var sub = (o.disabled && o.why) ? o.why : o.sub;
    var el = h(clickable || o.disabled ? 'button' : 'div', { 'class': cls, type: clickable || o.disabled ? 'button' : null, disabled: !!o.disabled },
      lead ? h('span.ev-row-lead', null, lead) : null,
      h('span.ev-row-main', null,
        h('span.ev-row-title', null, o.mono ? h('bdi', { dir: 'ltr', 'class': 'ev-t--mono' }, o.title) : o.title),
        sub ? h('span', { 'class': 'ev-row-sub' }, sub) : null),
      (o.value !== undefined && o.value !== null) || o.trail ? h('span.ev-row-trail', null, (typeof o.value === 'string' || typeof o.value === 'number') ? h('bdi', null, String(o.value)) : o.value, o.trail) : null,
      (clickable && !o.disabled && o.chevron !== false) ? h('span.ev-row-chev', null, EW.icon('chevron', 16)) : null);
    if (o.sel) el.dataset.sel = o.sel;
    if (clickable || o.disabled) wire(el, o, false);
    return el;
  };

  ui.list = function (rows) {
    return h('div.ev-list', null, EW.util.list(rows).filter(Boolean));
  };

  ui.group = function (o) {
    return h('section.ev-group', null,
      (o.title || o.note || o.action) ? h('div.ev-group-head', null, o.title ? h('h2.ev-group-title', null, o.title) : h('span'), o.action || (o.note ? h('span.ev-group-note', null, o.note) : null)) : null,
      o.rows ? ui.list(o.rows) : null,
      o.body || null);
  };

  ui.kv = function (o) {
    var isText = typeof o.v === 'string' || typeof o.v === 'number';
    var stack = o.stack !== undefined ? o.stack : (isText && String(o.v).length > 22);
    var value = isText ? (o.mono ? h('bdi.ev-t--mono', { dir: 'ltr' }, String(o.v)) : h('bdi', null, String(o.v))) : o.v;
    return h('div', { 'class': 'ev-kv' + (stack ? ' ev-kv--stack' : '') + (o.plain ? ' ev-kv--plain' : '') },
      h('span.ev-kv-k', null, o.k),
      h('span.ev-kv-v', null, value, o.copy ? ui.copyKey(o.copy === true ? String(o.v) : o.copy) : null));
  };

  ui.kvs = function (rows, o) {
    o = o || {};
    return h('div.ev-kvs', null, kvNodes(rows, o));
  };
  function kvNodes(rows, o) {
    return EW.util.list(rows).filter(Boolean).map(function (r) {
      if (r && r.nodeType) return r;
      if (!Array.isArray(r)) r = [r.k, r.v, r];
      return ui.kv(EW.util.merge({ k: r[0], v: r[1], plain: o.plain }, r[2] || {}));
    });
  }

  function settle(el, name, open) {
    if (EW.env.selftest) { if (open) el.setAttribute('data-open', ''); return; }
    var was = EW.motion.was(name, open);
    var from = was === undefined ? open : was;
    el.toggleAttribute('data-open', from);
    if (from !== open) global.requestAnimationFrame(function () { global.requestAnimationFrame(function () { el.toggleAttribute('data-open', open); }); });
  }

  ui.unfold = function (name, open, body) {
    if (EW.env.selftest && !open) return null;
    var el = h('div.ev-unfold', { inert: !open }, h('div.ev-unfold-in', null, kvNodes(body(), {})));
    settle(el, 'unfold:' + name, open);
    return el;
  };

  ui.caret = function (name, open) {
    var el = h('span.ev-caret', null, EW.icon('down', 16));
    settle(el, 'caret:' + name, open);
    return el;
  };

  ui.pick = function (o) {
    var eye = h('button.ev-ik', { type: 'button', 'aria-label': o.label, 'aria-expanded': String(!!o.open) }, ui.caret(o.name, !!o.open));
    eye.addEventListener('click', o.onopen);
    return h('div', { 'class': 'ev-kvs ev-pick' + (o.on ? ' ev-pick--on' : '') }, h('div.ev-pick-head', null, o.row, eye), kvNodes(o.fixed, {}), ui.unfold(o.name, !!o.open, o.body));
  };

  ui.stepper = function (o) {
    var was = EW.env.selftest ? undefined : EW.motion.was('step:' + o.step, o.value);
    var num = h('span.ev-stepper-n', { dataset: { way: was === undefined || was === o.value ? null : (o.value > was ? 'up' : 'down') } }, String(o.value));
    return h('span.ev-stepper', null,
      ui.iconKey({ icon: 'minus', label: o.less, step: o.step, args: { v: o.value - 1 }, disabled: o.value <= o.min, why: o.lessWhy }), num,
      ui.iconKey({ icon: 'plus', label: o.more, step: o.step, args: { v: o.value + 1 }, disabled: o.value >= o.max, why: o.moreWhy }));
  };

  ui.card = function (o) {
    return h('section.ev-card', null,
      o.title ? h('h2.ev-card-title', null, o.title) : null,
      o.body || null,
      o.foot || null);
  };

  var BANNER_ICON = { note: 'info', info: 'info', ok: 'check-circle', warn: 'warn', bad: 'alert' };

  ui.banner = function (o) {
    var tone = o.tone || 'note';
    return h('div', { 'class': 'ev-banner ev-banner--' + tone, role: tone === 'bad' ? 'alert' : 'status', dataset: { 'new': EW.env.selftest ? null : '' } },
      EW.icon(o.icon || BANNER_ICON[tone] || 'info'),
      h('div.ev-banner-body', null,
        o.head ? h('p.ev-banner-head', null, o.head) : null,
        o.next ? h('p.ev-banner-next', null, o.next) : null,
        o.detail ? ui.fold({ body: o.detail, summary: o.detailTitle }) : null,
        o.keys ? h('div.ev-banner-keys', null, o.keys) : null));
  };

  ui.said = function (said) {
    if (!said) return null;
    return ui.banner({ tone: said.bad === false ? 'info' : (said.tone || 'bad'), head: said.head, next: said.next, detail: said.detail || said.raw, detailTitle: said.rawTitle });
  };

  ui.fold = function (o) {
    var custom = !!o.summary;
    var sum = h('summary', null, custom ? o.summary : EW.say('detail'));
    var el = h('details.ev-fold', { open: !!o.open }, sum, h('div.ev-fold-body', null, o.body));
    if (!custom) el.addEventListener('toggle', function () { sum.textContent = EW.say(el.open ? 'hideDetail' : 'detail'); });
    return el;
  };

  ui.confirm = function (o) {
    return h('div.ev-confirm', null,
      o.to ? h('div.ev-confirm-to', null, h('span.ev-confirm-label', null, o.to.label), o.to.mono ? ui.addr(o.to.value, { copy: false }) : ui.text(o.to.value, { strong: true })) : null,
      o.amount ? h('div.ev-confirm-amount', null, o.amountLabel ? h('span.ev-confirm-label', null, o.amountLabel) : null, ui.amount(o.amount)) : null,
      o.big ? h('p.ev-confirm-big', null, o.big) : null,
      o.rows && o.rows.length ? ui.kvs(o.rows) : null,
      o.steps ? ui.steps(o.steps) : null,
      o.feeShort ? h('p.ev-confirm-fee.ev-confirm-fee--short', null, o.feeShort) : (o.fee ? h('p.ev-confirm-fee', null, o.fee) : null),
      o.note ? ui.text(o.note, { size: 'sub', tone: 'dim' }) : null);
  };

  ui.mark = function (tone) {
    var s = EW.svg('svg', { viewBox: '0 0 92 92', 'aria-hidden': 'true', focusable: 'false' },
      EW.svg('circle', { 'class': 'ev-mark-ring', cx: 46, cy: 46, r: 27, pathLength: 1, transform: 'rotate(-90 46 46)' }));
    if (tone === 'pending') {
      s.appendChild(EW.svg('path', { 'class': 'ev-mark-sign', d: 'M46 46l9.5 6', pathLength: 1 }));
      s.appendChild(EW.svg('g', { 'class': 'ev-mark-hand' }, EW.svg('path', { 'class': 'ev-mark-sign', d: 'M46 46V31', pathLength: 1 })));
    } else if (tone === 'failed') {
      s.appendChild(EW.svg('path', { 'class': 'ev-mark-sign', d: 'M46 34v14', pathLength: 1 }));
      s.appendChild(EW.svg('path', { 'class': 'ev-mark-sign', d: 'M46 57v.3', pathLength: 1 }));
    } else {
      s.appendChild(EW.svg('path', { 'class': 'ev-mark-sign', d: 'M34.5 47l8 8 15.5-17', pathLength: 1 }));
    }
    return h('div.ev-mark', { dataset: { tone: tone || 'ok' } }, s);
  };

  ui.result = function (o) {
    var tone = o.tone || 'ok';
    return h('div.ev-result', { dataset: { tone: tone }, role: tone === 'failed' ? 'alert' : 'status' },
      ui.mark(tone),
      h('p.ev-result-head', null, o.head),
      o.sub ? h('p.ev-result-sub', null, o.sub) : null,
      o.extra ? h('div.ev-result-extra', null, o.extra) : null,
      o.keys ? h('div.ev-result-keys', null, o.keys) : null);
  };

  ui.tile = function (o, big) {
    var name = typeof o === 'string' ? o : (o && o.name) || '';
    var first = (name.match(/[^\s"'“”‘’(（\[【]/u) || ['·'])[0].toUpperCase();
    if (o && o.img) return h('span.ev-tile.ev-tile--img', { 'aria-hidden': 'true' }, h('img', { src: o.img, alt: '', width: 42, height: 42, decoding: 'async' }));
    return h('span', { 'class': 'ev-tile' + (big || (o && o.big) ? ' ev-tile--big' : ''), 'aria-hidden': 'true' }, o && o.icon ? EW.icon(o.icon, big ? 24 : 20) : first);
  };

  ui.hero = function (o) {
    if (o.center) {
      return h('section.ev-hero.ev-hero--center', null,
        o.lead || null,
        o.title ? h('h1.ev-hero-title', null, o.title) : null,
        o.sub ? h('div.ev-hero-sub', null, o.sub) : null,
        o.amount ? ui.amount(o.amount, { hero: true }) : null,
        o.status ? h('div.ev-hero-status', { dataset: { tone: o.status.tone || 'grey' } }, h('i.ev-dot', { dataset: { tone: o.status.tone || 'grey', live: o.status.live ? '' : null } }), h('b', null, o.status.text)) : null,
        o.lines && o.lines.length ? h('div.ev-hero-lines', { dataset: { warn: o.warn ? '' : null } }, EW.util.list(o.lines).filter(Boolean).map(function (x) { return h('p', null, x); })) : null,
        o.body ? h('div.ev-hero-more', null, o.body) : null);
    }
    return h('section', { 'class': 'ev-hero' + (o.plain ? '' : ' ev-hero--card') },
      (o.title || o.tile || o.lead || o.tag) ? h('div.ev-hero-top', null,
        o.lead || (o.tile ? ui.tile(o.tile, true) : null),
        h('div.ev-hero-words', null, o.title ? h('h1.ev-hero-title', null, o.title) : null, o.sub ? h('div.ev-hero-sub', null, o.sub) : null),
        o.tag ? h('div.ev-hero-trail', null, o.tag) : null) : null,
      o.amount ? h('div.ev-hero-line', null, ui.amount(o.amount, { hero: o.big }), o.side || null) : null,
      o.body ? h('div.ev-hero-rows', null, o.body) : null);
  };

  ui.rail = function (o) {
    var n = o.words.length, was = EW.env.selftest || !o.name ? undefined : EW.motion.was('rail:' + o.name, o.at);
    var el = h('ol.ev-rail', { style: '--ev-n:' + n + ';--ev-at:' + (was === undefined ? o.at : was), dataset: { tone: o.tone || null } },
      o.words.map(function (w, i) { return h('li', { dataset: { state: i < o.at ? 'done' : (i === o.at ? 'now' : 'wait') }, 'aria-current': i === o.at ? 'step' : null }, h('i'), h('span', null, w)); }));
    if (was !== undefined && was !== o.at) global.requestAnimationFrame(function () { global.requestAnimationFrame(function () { el.style.setProperty('--ev-at', o.at); }); });
    return el;
  };

  ui.checks = function (items, name) {
    var due = items.some(function (x) { return x.state === 'due'; });
    var was = EW.env.selftest || !name ? undefined : EW.motion.was('checks:' + name, due);
    return h('ul.ev-checks', { dataset: { fresh: was === true && !due ? '' : null } }, items.map(function (x, i) {
      return h('li', { dataset: { state: x.state }, style: '--ev-n:' + i }, h('i', null, x.state === 'pass' ? EW.icon('check', 16) : (x.state === 'fail' ? EW.icon('close', 16) : (x.state === 'unread' ? EW.icon('sync', 16) : null))), h('span', null, x.title));
    }));
  };

  ui.options = function (items, label) {
    return h('div.ev-list.ev-opts', { role: 'radiogroup', 'aria-label': label || null }, items.map(function (x) {
      var pick = h('button.ev-opt-hit', { type: 'button', role: 'radio', 'aria-checked': String(!!x.on), disabled: !!x.off }, h('i.ev-radio', { 'aria-hidden': 'true' }, EW.icon('check', 16)),
        h('span.ev-opt-words', null, h('span.ev-opt-name', null, x.name), x.sub ? h('span.ev-opt-sub', null, x.sub) : null,
          x.cells && x.cells.length ? h('span.ev-opt-cells', null, x.cells.map(function (c) { return h('span', null, h('small', null, c[0]), h('b', null, c[1])); })) : null,
          x.note && !(x.note.nodeType) ? h('span.ev-opt-note', null, EW.icon('alert', 16), h('span', null, x.note)) : null));
      wire(pick, { step: x.step, args: x.args, onclick: x.onclick, disabled: x.off, why: typeof x.note === 'string' ? x.note : (x.off ? '·' : null), label: x.name }, false);
      var info = x.info ? ui.iconKey(EW.util.merge({ icon: 'info' }, x.info)) : null;
      return h('div', { 'class': 'ev-opt' + (x.on ? ' ev-opt--on' : '') + (x.off ? ' ev-opt--off' : '') }, pick, info, x.note && x.note.nodeType ? h('div.ev-opt-more', null, x.note) : null);
    }));
  };

  ui.split = function (o) {
    return h('div.ev-split', null,
      h('div.ev-split-row', null, h('span', null, o.a.label), h('span', null, o.b.label)),
      h('div.ev-split-bar', { 'aria-hidden': 'true' }, h('i', { style: 'flex-basis:' + o.share + '%' }), h('i')),
      h('div.ev-split-row.ev-split-row--big', null, h('b', null, h('bdi', { dir: 'ltr' }, o.a.value)), h('b', null, h('bdi', { dir: 'ltr' }, o.b.value))));
  };

  ui.sticky = function (node) { return h('div.ev-sticky', null, node); };

  ui.calendar = function (o) {
    var from = o.from || null, to = o.to || null, today = new Date((o.today || EW.today()) + 'T00:00:00');
    var box = h('div.ev-cal');
    var iso = function (d) { return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); };
    var loc = EW.i18n.current() === 'zh' ? 'zh-CN' : EW.i18n.current();
    function paint() {
      box.textContent = '';
      var head = h('div.ev-cal-head');
      for (var w = 0; w < 7; w++) head.appendChild(h('span', null, new Date(2026, 1, 1 + w).toLocaleDateString(loc, { weekday: 'narrow' })));
      box.appendChild(head);
      for (var m = (o.months || 3) - 1; m >= 0; m--) {
        var first = new Date(today.getFullYear(), today.getMonth() - m, 1), grid = h('div.ev-cal-grid');
        box.appendChild(h('div.ev-cal-month', null, first.toLocaleDateString(loc, { year: 'numeric', month: 'long' })));
        for (var k = 0; k < first.getDay(); k++) grid.appendChild(h('span'));
        for (var d = new Date(first); d.getMonth() === first.getMonth(); d.setDate(d.getDate() + 1)) (function (key, n, late) {
          var end = to || from, edge = key === from || key === end;
          var b = h('button', { type: 'button', disabled: late, 'aria-pressed': String(edge), dataset: { 'in': from && end && key >= from && key <= end ? '' : null, from: key === from ? '' : null, to: key === end ? '' : null } }, h('span', null, String(n)));
          b.addEventListener('click', function () {
            if (!from || to) { from = key; to = null; } else if (key < from) { to = from; from = key; } else to = key;
            paint();
            if (o.onpick) o.onpick(from, to || from);
          });
          grid.appendChild(b);
        })(iso(d), d.getDate(), d > today);
        box.appendChild(grid);
      }
    }
    paint();
    if (!EW.env.selftest) global.setTimeout(function () { var on = box.querySelector('[data-from]') || box.lastChild; if (!on || !box.isConnected) return; var up = box.parentElement; while (up && up !== document.body && up.scrollHeight <= up.clientHeight + 1) up = up.parentElement; if (up && up !== document.body && up.closest('dialog')) up.scrollTop += on.getBoundingClientRect().top - up.getBoundingClientRect().top - up.clientHeight / 2; }, 60);
    return box;
  };
  ui.art = function (icon, o) {
    return h('div', { 'class': 'ev-art' + (o && o.small ? ' ev-art--small' : ''), 'aria-hidden': 'true' }, EW.icon(icon, 24));
  };

  ui.intro = function (o) {
    return h('div.ev-intro', null, ui.art(o.icon), h('h1.ev-intro-title', null, o.title), o.sub ? h('p.ev-intro-sub', null, o.sub) : null, o.body || null);
  };

  ui.doc = function (o) {
    var tag = o.trail && o.trail.classList && o.trail.classList.contains('ev-tag') ? o.trail : null;
    return h('div.ev-doc', null, h('span.ev-doc-ic', { 'aria-hidden': 'true' }, EW.icon(o.icon || 'lock')),
      h('div.ev-doc-words', null, h(o.brief ? 'bdi.ev-doc-name.ev-doc-name--brief' : 'bdi.ev-doc-name', { dir: 'ltr' }, String(o.name).split(/(?=\d{4}-\d{2}-\d{2})/).map(function (s) { return h('span', null, s); })),
        (o.sub || tag) ? h('div.ev-doc-foot', null, tag, o.sub ? h('span.ev-doc-sub', null, o.sub) : null) : null), tag ? null : (o.trail || null));
  };

  ui.live = function (label, o) {
    o = o || {};
    return h('span.ev-busy', { role: 'status' }, h('i.ev-dot', { dataset: { tone: o.tone || 'wait', live: o.still ? null : '' } }), h('span', null, label));
  };

  ui.dueBar = function (o) {
    var share = o.total ? Math.max(0, Math.min(1, o.left / o.total)) : null;
    var bar = share === null ? null : ui.progress(share * 100);
    if (bar && share < .25) bar.dataset.tone = 'warn';
    return h('div.ev-duebar', null, h('div.ev-duebar-words', null, h('span', null, typeof o.label === 'string' ? o.label : o.label), h('span', null, ui.leftWords(o.left))), bar);
  };

  ui.timeline = function (items) {
    return h('ol.ev-timeline', null, EW.util.list(items).map(function (it) {
      if (Array.isArray(it)) it = { at: it[0], text: it[1] };
      var said = [h('span', null, it.text), it.sub ? h('span.ev-timeline-sub', null, it.sub) : null, it.at ? h('span.ev-timeline-at', null, h('bdi', { dir: 'ltr' }, it.at)) : null];
      if (!it.go && !it.step && !it.onclick) return h('li', null, said);
      var b = h('button.ev-timeline-key', { type: 'button' }, h('span.ev-timeline-main', null, said), h('span.ev-row-chev', null, EW.icon('chevron', 16)));
      wire(b, it, false);
      return h('li', null, b);
    }));
  };

  ui.steps = function (items, o) {
    o = o || {};
    return h('ol', { 'class': 'ev-steps' + (o.row ? ' ev-steps--row' : '') }, EW.util.list(items).map(function (it, i) {
      var st = it.state || 'wait';
      return h('li.ev-step', { dataset: { state: st }, 'aria-current': (st === 'run' || st === 'now') ? 'step' : null },
        h('span.ev-step-mark', { 'aria-hidden': 'true' }, st === 'done' ? EW.icon('check', 16) : (st === 'fail' ? EW.icon('close', 16) : (st === 'run' ? null : String(i + 1)))),
        h('span.ev-step-word', null, it.word, it.sub ? h('span.ev-step-sub', null, it.sub) : null));
    }));
  };

  ui.qr = function (o) {
    var rows = (o.code && o.code.rows) || [];
    var n = rows.length, d = '';
    if (!n) return null;
    for (var y = 0; y < n; y++) for (var x = 0; x < n; x++) if (rows[y].charAt(x) === '1') d += 'M' + x + ' ' + y + 'h1v1h-1z';
    var svg = EW.svg('svg', { viewBox: '0 0 ' + n + ' ' + n, role: 'img', 'aria-label': o.label || '', 'shape-rendering': 'crispEdges' }, EW.svg('path', { d: d, fill: '#000000' }));
    return h('figure.ev-qr', null, h('div.ev-qr-box', { dataset: { live: o.live ? '' : null } }, svg), o.label ? h('figcaption.ev-qr-label', null, o.label) : null);
  };

  ui.copyKey = function (text, o) {
    o = o || {};
    var key = ui.iconKey({ icon: 'copy', label: o.label || EW.say('copy'), onclick: function () { EW.copy(text, function () { ui.ticked(key); }); } });
    return key;
  };

  ui.ticked = function (key) {
    var old = key.querySelector('.ev-ic');
    if (!old || EW.env.selftest || key.dataset.ticked !== undefined) return;
    var tick = EW.icon('check', old.classList.contains('ev-ic--16') ? 16 : 20);
    tick.classList.add('ev-ic--swap');
    key.dataset.ticked = '';
    old.parentNode.replaceChild(tick, old);
    global.setTimeout(function () { if (tick.parentNode) { old.classList.add('ev-ic--swap'); tick.parentNode.replaceChild(old, tick); global.setTimeout(function () { old.classList.remove('ev-ic--swap'); }, 500); } delete key.dataset.ticked; }, EW.motion.ms(1600));
  };

  ui.addr = function (value, o) {
    o = o || {};
    var s = String(value || '');
    var text = h('bdi.ev-addr-text', { dir: 'ltr', translate: 'no' });
    if (o.group === false) {
      text.appendChild(document.createTextNode(s));
    } else {
      var head = s.slice(0, 2) === '0x' ? '0x' : '';
      var body = s.slice(head.length);

      for (var i = 0; i < body.length; i += 4) text.appendChild(h('span', o.ends ? { dataset: { end: i === 0 || i + 4 >= body.length ? '' : null } } : null, (i === 0 ? head : '') + body.slice(i, i + 4)));
    }
    var el = h('div', { 'class': 'ev-addr' + (o.big ? ' ev-addr--big' : '') + (o.block ? ' ev-addr--block' : '') + (o.ends ? ' ev-addr--ends' : '') }, text, o.copy === false ? null : ui.copyKey(s));
    return o.label ? h('div.ev-addrwrap', null, h('span.ev-addr-label', null, o.label), el) : el;
  };

  ui.short = function (value) {
    var s = String(value || '');
    return s.length > 14 ? s.slice(0, 6) + '…' + s.slice(-4) : s;
  };

  ui.amount = function (v, o) {
    o = o || {};
    var s = String(v && typeof v === 'object' ? v.shown : v);
    var cut = s.lastIndexOf(' ');
    var num = cut > 0 ? s.slice(0, cut) : s, unit = cut > 0 ? s.slice(cut + 1) : '';
    var dot = num.lastIndexOf('.');
    if (dot > 0 && (num.length - dot > 3 || /^0+$/.test(num.slice(0, dot)))) dot = -1;
    return h('bdi', { dir: 'ltr', 'class': 'ev-amount' + (o.small ? ' ev-amount--small' : (o.hero ? ' ev-amount--hero' : '')) },
      h('span.ev-amount-num', null, dot > 0 ? [num.slice(0, dot), h('span.ev-amount-cents', null, num.slice(dot))] : num), unit ? h('span.ev-amount-unit', null, unit) : null);
  };

  ui.leftWords = function (secs) {
    if (secs <= 0) return EW.say('passed');
    var m = Math.floor(secs / 60), hh = Math.floor(m / 60), d = Math.floor(hh / 24);
    if (d >= 1) return EW.say('leftDays', d, hh % 24);
    if (hh >= 1) return EW.say('leftHours', hh, m % 60);
    return EW.say('leftMinutes', Math.max(1, m));
  };

  ui.due = function (o) {
    var passed = typeof o.left === 'number' && o.left <= 0;
    return h('span', { 'class': 'ev-due' + (passed ? ' ev-due--passed' : '') },
      h('bdi.ev-due-at', { dir: 'ltr' }, o.at),
      typeof o.left === 'number' ? h('span.ev-due-left', null, ui.leftWords(o.left)) : null);
  };

  ui.words = function (o) {
    var n = 12, cells = [], inputs = [];
    var values = (o.values || []).slice();
    function emit() { if (o.oninput) o.oninput(el.values()); }
    for (var i = 0; i < n; i++) (function (i) {
      var isPick = !o.picks || o.picks.indexOf(i) >= 0;
      var bad = o.bad && o.bad.indexOf(i) >= 0;
      var cell = h('li', { 'class': 'ev-word' + (bad ? ' ev-word--bad' : ''), style: '--ev-n:' + i }, h('span.ev-word-n', { 'aria-hidden': 'true' }, String(i + 1)));
      if (o.input && isPick) {
        var inp = h('input', { type: 'text', 'aria-label': String(i + 1), autocomplete: 'off', autocapitalize: 'off', autocorrect: 'off', spellcheck: 'false', inputmode: 'text', disabled: !!o.disabled });
        inp.value = values[i] || '';
        inp.addEventListener('paste', function (ev) {
          var text = (ev.clipboardData && ev.clipboardData.getData('text')) || '';
          var parts = text.trim().toLowerCase().split(/\s+/);
          if (parts.length < 2 || o.picks) return;
          ev.preventDefault();
          parts.slice(0, n).forEach(function (w, k) { if (inputs[k]) inputs[k].value = w; });
          emit();
        });
        inp.addEventListener('input', emit);
        inputs[i] = inp;
        if (o.picks) cell.classList.add('ev-word--pick');
        cell.appendChild(inp);
      } else if (o.input) {
        cell.classList.add('ev-word--gap');
        cell.appendChild(h('span.ev-word-w', { 'aria-hidden': 'true' }, ''));
      } else {
        cell.appendChild(h('span.ev-word-w', null, o.hidden ? '\u00a0' : (o.words && o.words[i]) || ''));
      }
      cells.push(cell);
    })(i);
    var el = h('ol', { 'class': 'ev-words' + (o.hidden ? ' ev-words--hidden' : ''), dir: 'ltr', translate: 'no', dataset: { reveal: (!o.input && !o.hidden && !EW.env.selftest) ? '' : null } }, cells);
    if (o.hidden && o.cover) el.appendChild(h('li.ev-words-cover', { 'aria-hidden': 'true' }, h('span', null, EW.icon('eye', 20), o.cover)));
    el.values = function () {
      var out = [];
      for (var k = 0; k < n; k++) out.push(inputs[k] ? inputs[k].value.trim().toLowerCase() : '');
      return out;
    };
    return el;
  };

  ui.file = function (o) {
    if (o.step && EW.host && !EW.host.canStep(o.step)) EW.audit.add('unwired', o.step);
    if (!o.step && !o.onpick && !o.disabled) EW.audit.add('dead', 'a file picker does nothing: ' + (o.label || ''));
    if (o.disabled && !o.why) EW.audit.add('nowhy', 'a file picker that is off says no reason');
    var input = h('input', { type: 'file', accept: o.accept || null, disabled: !!o.disabled, multiple: !!o.multiple });
    var name = h('span.ev-file-name', null, o.disabled && o.why ? o.why : (o.name || o.hint || ''));
    var el = h('label', { 'class': 'ev-file' + (o.name ? ' ev-file--picked' : '') + (o.disabled ? ' ev-file--off' : '') },
      EW.icon('file'), h('span.ev-file-main', null, h('span', null, o.label), name), h('span.ev-file-act', null, EW.say('pickFile')), input);
    input.addEventListener('change', function () {
      var f = input.files && input.files[0];
      if (!f) return;
      name.textContent = f.name;
      el.classList.add('ev-file--picked');
      if (o.onpick) o.onpick(f, input.files);
      if (o.step) EW.host.step(o.step, Object.assign({}, o.args || {}, { name: f.name, size: f.size, file: f }));
    });
    return el;
  };

  ui.skeleton = function (o) {
    o = o || {};
    var rows = o.rows || 4, out = [], i;
    if (o.kind === 'detail') {
      out.push(h('div.ev-skel-bar.ev-skel-bar--title'));
      out.push(h('div.ev-skel-bar.ev-skel-bar--big'));
      for (i = 0; i < rows; i++) out.push(h('div.ev-box.ev-box--row.ev-box--between', null, h('div.ev-skel-bar', { style: 'inline-size:28%' }), h('div.ev-skel-bar', { style: 'inline-size:' + (30 + (i * 13) % 25) + '%' })));
    } else {
      for (i = 0; i < rows; i++) out.push(h('div.ev-skel-row', null, o.dots === false ? null : h('div.ev-skel-dot'), h('div.ev-skel-lines', null, h('div.ev-skel-bar', { style: 'inline-size:' + (48 + (i * 17) % 30) + '%' }), h('div.ev-skel-bar', { style: 'inline-size:' + (26 + (i * 11) % 20) + '%' }))));
    }
    return h('div', { 'class': 'ev-skel' + (o.kind === 'detail' ? ' ev-skel--detail' : ''), role: 'status', 'aria-busy': 'true', 'aria-label': o.label || EW.say('reading') }, out);
  };

  ui.loading = function (label) {
    return h('div.ev-loading', { role: 'status' }, h('span.ev-spin.ev-spin--40'), label ? h('span', null, label) : null);
  };

  ui.busy = function (label) {
    return h('span.ev-busy', { role: 'status' }, h('span.ev-spin.ev-spin--18'), h('span', null, label));
  };

  ui.spinner = function (size) {
    return h('span', { 'class': 'ev-spin' + (size && size !== 24 ? ' ev-spin--' + size : ''), role: 'status' });
  };

  ui.progress = function (percent, label, o) {
    o = o || {};
    var p = Math.max(0, Math.min(100, Number(percent) || 0)), name = o.name || label;
    var fill = h('i', { style: 'inline-size:' + p + '%' });
    if (name && !EW.env.selftest) {
      var was = EW.motion.was('bar:' + name, p);
      if (was !== undefined && was !== p && !EW.motion.calm()) {
        fill.style.inlineSize = was + '%';
        fill.style.animation = 'none';
        global.requestAnimationFrame(function () { global.requestAnimationFrame(function () { fill.style.inlineSize = p + '%'; }); });
      }
    }
    return h('div.ev-progress', { role: 'progressbar', 'aria-valuenow': String(p), 'aria-valuemin': '0', 'aria-valuemax': '100', 'aria-label': label || null, dataset: { tone: o.tone || null } }, fill);
  };

  ui.empty = function (o) {
    return h('div.ev-empty', null, o.icon ? ui.art(o.icon, { small: true }) : null, h('p', null, o.text), o.key || null);
  };

  ui.stale = function (body) {
    return h('div.ev-stale', { 'aria-busy': 'true' }, body);
  };

  ui.badge = function (n, o) {
    return h('span', { 'class': 'ev-badge' + (o && o.muted ? ' ev-badge--muted' : '') }, n > 99 ? '99+' : String(n));
  };

  ui.tag = function (text, shade) {
    return h('span', { 'class': 'ev-tag' + (shade ? ' ev-tag--' + shade : ' ev-tag--grey') }, shade === 'bad' ? EW.icon('alert', 16) : null, text);
  };

  ui.coin = function (name) {
    return h('span.ev-coin', { 'aria-hidden': 'true' }, String(name || '').slice(0, 4).toUpperCase());
  };

  function firstSeen(o) {
    if (EW.env.selftest) return false;
    var was = EW.motion.was('msg:' + (o.me ? 'me' : o.from || '') + ':' + (o.text || ''), Date.now());
    return was === undefined || Date.now() - was > 20000;
  }

  ui.bubble = function (o) {
    if (o.system) return h('div.ev-msg.ev-msg--system', null, o.text);
    return h('div', { 'class': 'ev-msg' + (o.me ? ' ev-msg--me' : ''), dataset: { 'new': o.fresh && firstSeen(o) ? '' : null } },
      o.from ? h('span.ev-msg-from', null, o.from) : null,
      h('div.ev-msg-body', null, o.text || null, o.body || null),
      (o.at || o.state || o.keys) ? h('div.ev-msg-meta', null, o.at ? h('span', null, o.at) : null, o.state ? h('span', null, o.state) : null, o.keys || null) : null);
  };
  ui.chat = function (bubbles) { return h('div.ev-chat', null, bubbles); };

  ui.composer = function (o) {
    var ta = h('textarea.ev-input', { rows: '1', placeholder: o.placeholder || null, 'aria-label': o.placeholder || o.sendLabel, disabled: !!o.disabled });
    if (o.value) ta.value = o.value;
    function send() {
      var text = ta.value.trim();
      if (!text) return;
      if (o.onsend) o.onsend(text);
      if (o.step) EW.host.step(o.step, EW.util.merge(o.args || {}, { text: text }));
      ta.value = '';
    }
    if (o.step && EW.host && !EW.host.canStep(o.step)) EW.audit.add('unwired', o.step);
    if (!o.step && !o.onsend && !o.disabled) EW.audit.add('dead', 'a send key does nothing');
    ta.addEventListener('keydown', function (ev) { if (ev.key === 'Enter' && !ev.shiftKey && !ev.isComposing) { ev.preventDefault(); send(); } });
    var el = h('div.ev-composer', null,
      (o.attachStep || o.onattach || o.attachWhy) ? ui.iconKey({ icon: 'attach', label: o.attachLabel, step: o.attachStep, onclick: o.onattach, disabled: !!o.disabled || !!o.attachWhy, why: o.attachWhy || o.why }) : null,
      o.tools || null,
      h('div.ev-grow', null, ta),
      o.toolsEnd || null,
      ui.iconKey({ icon: 'send', label: o.sendLabel, onclick: send, disabled: !!o.disabled, why: o.why }));
    el.addEventListener('click', function (ev) { if (ev.target === el) ta.focus(); });
    return o.disabled && o.why ? h('div.ev-box.ev-box--col.ev-box--gap-2', null, el, h('p.ev-why', null, o.why)) : el;
  };

  ui.box = function (o) {
    var cls = 'ev-box ev-box--' + (o.dir === 'row' ? 'row' : 'col') + ' ev-box--gap-' + (o.gap === undefined ? 3 : o.gap);
    if (o.align) cls += ' ev-box--' + o.align;
    if (o.justify) cls += ' ev-box--' + o.justify;
    if (o.wrap) cls += ' ev-box--wrap';
    if (o.grow) cls += ' ev-box--grow';
    if (o.pad) cls += ' ev-box--pad';
    if (o.inset) cls += ' ev-box--inset';
    var el = h('div', { 'class': cls });
    for (var i = 1; i < arguments.length; i++) h.append(el, arguments[i]);
    return el;
  };

  ui.columns = function (a, b) { return h('div.ev-columns', null, h('div.ev-column', null, a), h('div.ev-column', null, b)); };

  ui.rule = function (label) { return label ? h('div.ev-rule-word', { role: 'separator' }, h('span', null, label)) : h('hr.ev-rule'); };

  ui.face = function (o) {
    var el = h('button.ev-face', { type: 'button', 'aria-label': o.label }, o.icon ? EW.icon(o.icon, 16) : String(o.letter || '').slice(0, 1));
    wire(el, o, false);
    return el;
  };

  ui.chip = function (o) {
    var el = h('button.ev-pickoff', { type: 'button', 'aria-label': o.aria || null }, o.icon ? EW.icon(o.icon, 16) : null, h('span', null, o.label), EW.icon('close', 16));
    wire(el, o, false);
    return el;
  };

  ui.brand = function () {
    var s = EW.site;
    return h('div.ev-brand', null,
      s.logo ? h('img.ev-brand-logo.ev-brand-logo--light', { src: s.logo, alt: '' }) : null,
      (s.logoDark || s.logo) ? h('img.ev-brand-logo.ev-brand-logo--dark', { src: s.logoDark || s.logo, alt: '' }) : null,
      h('span.ev-brand-name', null, EW.siteName()));
  };

  var toastTimer = null;
  function toastBox() {
    var box = document.getElementById('ev-toasts');
    if (!box) {
      box = h('div.ev-toasts', { id: 'ev-toasts' });
      document.body.appendChild(box);
    }
    return box;
  }

  EW.toast = function (o) {
    var box = toastBox();
    EW.toast.clear();
    var tone = o.tone || 'ok';
    var el = h('div', { 'class': 'ev-toast ev-toast--' + tone, role: tone === 'bad' ? 'alert' : 'status' },
      EW.icon(tone === 'bad' ? 'alert' : 'check-circle'),
      h('div.ev-toast-body', null,
        h('p.ev-toast-head', null, o.head),
        o.next ? h('p.ev-toast-next', null, o.next) : null,
        o.detail ? ui.fold({ body: o.detail }) : null),
      ui.iconKey({ icon: 'close', label: EW.say('close'), onclick: function () { EW.toast.clear(); } }));
    box.appendChild(el);
    if (!o.stay && !EW.env.selftest) toastTimer = setTimeout(EW.toast.clear, (tone === 'bad' ? 6000 : 3500));
    return el;
  };
  EW.toast.clear = function () {
    if (toastTimer) { clearTimeout(toastTimer); toastTimer = null; }
    var box = document.getElementById('ev-toasts');
    if (!box) return;
    if (EW.motion.calm() || document.visibilityState !== 'visible') { while (box.firstChild) box.removeChild(box.firstChild); return; }
    Array.prototype.slice.call(box.children).forEach(function (el) {
      if (el.hasAttribute('data-closing')) return;
      el.setAttribute('data-closing', '');
      el.style.position = 'absolute';
      global.setTimeout(function () { if (el.parentNode) el.parentNode.removeChild(el); }, EW.motion.ms(200));
    });
  };

  var sheetNow = null;
  var leaving = null;
  var gone = function (dlg) {
    if (leaving && leaving.dlg === dlg) leaving = null;
    try { if (dlg.open && typeof dlg.close === 'function' && !dlg.classList.contains('ev-sheet-inline')) dlg.close(); } catch (e) {  }
    if (dlg.parentNode) dlg.parentNode.removeChild(dlg);
  };
  EW.sheet = {
    build: function (o) {
      var dlg = h('dialog.ev-sheet', { 'aria-labelledby': 'ev-sheet-title', tabindex: '-1' });
      var body = h('div.ev-sheet-body');
      h.append(body, o.body);
      var grip = h('div.ev-sheet-grip', { 'aria-hidden': 'true' });
      if (o.compact) dlg.classList.add('ev-sheet--compact');
      var head = h('div.ev-sheet-head', null,
        h('div.ev-sheet-heads', null, h('h2.ev-sheet-title', { id: 'ev-sheet-title' }, o.title || ''), o.sub ? h('p.ev-sheet-sub', null, o.sub) : null),
        o.locked ? null : ui.iconKey({ icon: 'close', label: EW.say('close'), onclick: function () { EW.sheet.dismiss(); } }));
      dlg.appendChild(grip);
      dlg.appendChild(head);
      dlg.appendChild(body);
      dlg.addEventListener('cancel', function (ev) { ev.preventDefault(); if (!o.locked) EW.sheet.dismiss(); });
      dlg.addEventListener('click', function (ev) { if (ev.target === dlg && !o.locked) EW.sheet.dismiss(); });
      if (!EW.env.selftest) EW.motion.dragSheet(dlg, head, !!o.locked, function () { EW.sheet.dismiss(); });
      return dlg;
    },

    open: function (o) {
      EW.sheet.close();
      var old = leaving && Date.now() - leaving.at < 120 ? leaving : null;
      var dlg = EW.sheet.build(o);
      sheetNow = { dlg: dlg, onclose: o.onclose };
      if (EW.env.selftest || o.inline || typeof dlg.showModal !== 'function') {
        dlg.classList.add('ev-sheet-inline');
        dlg.setAttribute('open', '');
        (o.mount || document.body).appendChild(dlg);
        return dlg;
      }
      if (old) {
        dlg.setAttribute('data-swap', '');
        if (o.inplace) dlg.setAttribute('data-inplace', '');
      }
      document.body.appendChild(dlg);
      dlg.showModal();
      dlg.focus();
      if (old) {
        var was = o.inplace || old.dlg.querySelector('.ev-sheet-title').textContent ? EW.motion.before(old.dlg.querySelector('.ev-sheet-body'), old.dlg) : null;
        EW.motion.after(was, dlg.querySelector('.ev-sheet-body'), dlg);
        gone(old.dlg);
        if (o.inplace) dlg.querySelector('.ev-sheet-body').scrollTop = old.y;
        EW.motion.sheetHeight(dlg, old.h);
      }
      return dlg;
    },

    dismiss: function () {
      var cur = sheetNow;
      EW.sheet.close();
      if (cur && cur.onclose) cur.onclose();
    },

    close: function () {
      if (!sheetNow) return;
      var dlg = sheetNow.dlg;
      sheetNow = null;
      if (EW.motion.calm() || dlg.classList.contains('ev-sheet-inline') || document.visibilityState !== 'visible') { gone(dlg); return; }
      leaving = { dlg: dlg, h: dlg.offsetHeight, y: (dlg.querySelector('.ev-sheet-body') || {}).scrollTop || 0, at: Date.now() };
      dlg.setAttribute('data-closing', '');
      global.setTimeout(function () { gone(dlg); }, EW.motion.ms(250));
    },

    drop: function () { if (leaving) gone(leaving.dlg); },
    isOpen: function () { return !!sheetNow; }
  };

  EW.menu = function (src, items, o) {
    o = o || {};
    var list = h('div.ev-menu-in', null, o.title ? h('p.ev-menu-title', null, o.title) : null);
    var dlg = h('dialog.ev-menu', { 'aria-label': o.title || null }, list);
    var back = null;
    function close(then) {
      if (!dlg.isConnected || dlg.hasAttribute('data-closing')) return;
      dlg.setAttribute('data-closing', '');
      src.removeAttribute('data-menu-open');
      if (then) then();
      var end = function () { try { dlg.close(); } catch (e) {  } dlg.remove(); };
      if (!back || EW.motion.calm()) { end(); return; }
      list.animate({ opacity: [1, 0] }, { duration: EW.motion.ms(110), fill: 'forwards' });
      dlg.animate([{ clipPath: 'inset(0 round 22px)', opacity: 1 }, { clipPath: back, opacity: 0 }], { duration: EW.motion.ms(220), easing: 'cubic-bezier(.3,0,.2,1)', fill: 'forwards' }).finished.then(end, end);
    }
    items.filter(Boolean).forEach(function (it) {
      var b = h('button', { type: 'button', 'class': 'ev-menu-item' + (it.danger ? ' ev-menu-item--danger' : ''), disabled: !!it.disabled }, it.icon ? EW.icon(it.icon) : null, h('span', null, it.label, it.sub ? h('small', null, it.sub) : null), it.on ? EW.icon('check', 16) : null);
      b.addEventListener('click', function () { close(function () { if (it.onclick) it.onclick(); if (it.step) EW.host.step(it.step, it.args); else if (it.go) EW.go(it.go, it.args); else if (it.back) EW.back(); }); });
      list.appendChild(b);
    });
    dlg.addEventListener('click', function (ev) { if (ev.target === dlg) close(o.oncancel); });
    dlg.addEventListener('cancel', function (ev) { ev.preventDefault(); close(o.oncancel); });
    document.body.appendChild(dlg);
    dlg.showModal();
    var s = src.getBoundingClientRect(), m = dlg.getBoundingClientRect(), vw = document.documentElement.clientWidth, vh = global.innerHeight;
    var right = s.left + s.width / 2 > vw / 2;
    var x = Math.max(10, Math.min(vw - m.width - 10, right ? s.right - m.width : s.left));
    var y = s.bottom + 8 + m.height < vh - 10 ? s.bottom + 8 : Math.max(10, s.top - 8 - m.height);
    if (o.over) y = Math.max(10, Math.min(vh - m.height - 10, s.top));
    dlg.style.left = x + 'px'; dlg.style.top = y + 'px';
    src.setAttribute('data-menu-open', '');
    if (!EW.motion.calm()) {
      var t = y > s.top, cx = Math.max(0, s.left - x), cr = Math.max(0, x + m.width - s.right);
      back = t ? 'inset(0px ' + cr + 'px ' + Math.max(0, m.height - 44) + 'px ' + cx + 'px round 22px)' : 'inset(' + Math.max(0, m.height - 44) + 'px ' + cr + 'px 0px ' + cx + 'px round 22px)';
      var soft = global.getComputedStyle(document.documentElement).getPropertyValue('--ev-ease-soft').trim();
      dlg.animate([{ clipPath: back, opacity: .4, transform: 'translateY(' + (t ? -14 : 14) + 'px) scale(.9)' }, { clipPath: 'inset(-40px -40px -60px -40px round 22px)', opacity: 1, transform: 'none' }], { duration: EW.motion.ms(420), easing: soft || 'ease' });
      list.animate({ opacity: [0, 1], filter: ['blur(6px)', 'blur(0)'] }, { duration: EW.motion.ms(260), easing: 'ease' });
    }
    var firstKey = list.querySelector('button:not(:disabled)');
    if (firstKey) firstKey.focus({ preventScroll: true });
    return { close: close };
  };

  EW.copy = function (text, then, said) {
    function ok() { if (then) then(); EW.toast({ tone: 'ok', head: said || EW.say('copied') }); }
    function fallback() {
      var ta = h('textarea', { style: 'position:fixed;opacity:0', readonly: true });
      ta.value = text;
      document.body.appendChild(ta);
      ta.select();
      var done = false;
      try { done = document.execCommand('copy'); } catch (e) { done = false; }
      document.body.removeChild(ta);
      if (done) ok(); else EW.toast({ tone: 'bad', head: EW.say('copyFail') });
    }
    if (global.navigator && navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(String(text)).then(ok, fallback);
    } else {
      fallback();
    }
  };

  EW.download = function (name, content, type) {
    var blob = new Blob([content], { type: type || 'application/octet-stream' });
    var url = URL.createObjectURL(blob);
    var a = h('a', { href: url, download: name, style: 'display:none' });
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    setTimeout(function () { URL.revokeObjectURL(url); }, 1000);
  };
})(window);
