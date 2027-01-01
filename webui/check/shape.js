import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { root } from './browser.js';

export const shape = JSON.parse(readFileSync(join(root, 'core-shape.json'), 'utf8'));
const ATOMS = {
  string: (v) => typeof v === 'string', secret: (v) => typeof v === 'string', bool: (v) => typeof v === 'boolean', object: (v) => typeof v === 'object',
  int: (v) => Number.isInteger(v), secs: (v) => Number.isInteger(v) && v > 1e9 && v < 1e11, file: (v) => v === null || typeof v === 'object',
  /* Empty while it may not be seen; the number of a case stands for an order that is not open yet. */
  address: (v) => /^(|0x([0-9a-fA-F]{40}|[0-9a-f]{64}))$/.test(v), hash: (v) => /^(sha256:|0x)?[0-9a-f]{64}$/.test(v),
  amount: (v) => typeof v === 'string' || typeof v.shown === 'string',
  row: (v) => Array.isArray(v) && v.length >= 2 && v.length <= 4 && typeof v[0] === 'string'
};
const bare = (t) => (t.endsWith('?') ? t.slice(0, -1) : t);

function value(type, v, at, out) {
  if (v === null || v === undefined) { if (!type.endsWith('?')) out.push(at + ' is ' + (v === null ? 'null' : 'missing')); return; }
  const t = bare(type);
  if (t.startsWith('[')) {
    if (!Array.isArray(v)) out.push(at + ' is not a list');
    else v.forEach((x) => value(t.slice(1, -1), x, at + '[]', out));
  } else if (t.startsWith('{')) Object.entries(v).forEach(([, x]) => value(t.slice(1, -1), x, at + '{}', out));
  else if (t.startsWith('@')) fields(shape.types[t.slice(1)], v, at, out);
  else if (t.startsWith('=')) { if (!t.slice(1).split('|').includes(v)) out.push(at + ' is ' + JSON.stringify(v)); }
  else if (!ATOMS[t](v)) out.push(at + ' is ' + JSON.stringify(v).slice(0, 60) + ', not ' + t);
}
function fields(table, v, at, out) {
  for (const [k, t] of Object.entries(table)) value(t, v[k], at + '.' + k, out);
  for (const k of Object.keys(v)) if (!(k in table)) out.push(at + '.' + k + ' is not in core-shape.json');
}

export function pageTrouble(name, page) {
  const p = shape.pages[name], out = [];
  if (!p) return [name + ' is not a page of core-shape.json'];
  const { state, ...rest } = page;
  fields(p.fields || {}, rest, name, out);
  if (p.states) {
    const sub = state === name ? '' : String(state).slice(name.length + 1);
    if (!p.states.includes(sub)) out.push(name + '.state is ' + state);
  }
  return out;
}

export function stepTrouble(name, args, at) {
  const out = [];
  if (name === 'Open') {
    const p = shape.pages[args.screen];
    if (!p) return ['Open ' + args.screen];
    for (const k of Object.keys(args.args)) if (!(k in (p.args || {}))) out.push('Open ' + args.screen + ' was given ' + k);
    return out;
  }
  const st = (at && (shape.pages[at.screen].steps || {})[name]) || shape.steps[name];
  if (!st) return [name + ' is not a step of ' + (at && at.screen)];
  const sub = at && (at.state === at.screen ? '' : at.state.slice(at.screen.length + 1));
  if (!shape.steps[name] && st.at && st.at !== '*' && !st.at.includes(sub)) out.push(name + ' was taken in ' + at.state);
  const table = st.args || {};
  for (const [k, t] of Object.entries(table)) value(t, (args || {})[k], name + '.' + k, out);
  for (const k of Object.keys(args || {})) if (!(k in table) && args[k] !== undefined) out.push(name + ' was given ' + k);
  return out;
}

export function answerTrouble(a) {
  const out = [];
  fields(shape.answer, a, 'answer', out);
  return out;
}

/* Every path the shapes allow, to hold against what the screens look at. */
export function paths(name) {
  const out = new Set();
  const walk = (type, at, depth) => {
    const t = bare(type);
    out.add(at);
    if (depth > 12) return;
    if (t.startsWith('[')) walk(t.slice(1, -1), at + '[]', depth + 1);
    else if (t.startsWith('@')) for (const [k, x] of Object.entries(shape.types[t.slice(1)])) walk(x, at + '.' + k, depth + 1);
    else if (t === 'amount') out.add(at + '.shown');
    else if (['row', 'object'].includes(t) || t.startsWith('{')) out.add(at + '*');
  };
  for (const [k, t] of Object.entries((shape.pages[name] || {}).fields || {})) walk(t, '.' + k, 0);
  return out;
}

/* What the pressed keys asked for: a step the shapes have, in a state they allow, with arguments they name. */
export function stepArgs(screen, name, used) {
  const out = [], st = ((shape.pages[screen] || {}).steps || {})[name] || shape.steps[name];
  if (!st) return [name + ' is not a step of ' + screen];
  for (const s of Object.keys(used.at)) {
    const sub = s === screen ? '' : s.slice(screen.length + 1);
    if (!shape.steps[name] && st.at && st.at !== '*' && !st.at.includes(sub)) out.push(name + ' is offered in ' + s);
  }
  for (const k of Object.keys(used.args)) if (!(k in (st.args || {}))) out.push(name + ' of ' + screen + ' is given ' + k);
  return out;
}
