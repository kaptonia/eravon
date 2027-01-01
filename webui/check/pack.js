import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { build } from './module.js';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const OUT = new Set(['check', 'README.md', 'core-shape.json']);

export function* files(dir) {
  for (const f of readdirSync(dir).sort()) {
    const p = join(dir, f);
    if (statSync(p).isDirectory()) yield* files(p); else yield p;
  }
}
/* What may not be in a package: sample data, the sample core, an address that is not a sample one of site.json. */
export function trouble(name, text) {
  const out = [];
  if (/\.(js|html|css)$/.test(name)) {
    const m = /EW_SIM|EW\.fake|EW_ENV|\bfake\.|legal winner|0x(\w)\1{15}/.exec(text);
    if (m) out.push(name + ' has samples: ' + m[0]);
  }
  for (const m of text.matchAll(/\b(?:https?|wss?):\/\/([^/\s'"`<>)$:;]+)/g)) {
    if (m[1] === 'www.w3.org' || (name === 'site.json' && /(^|\.)example$/.test(m[1]))) continue;
    out.push(name + ' has an address: ' + m[0]);
  }
  return out;
}
/* What may not be in the core: where it was built. */
function traces(bytes) {
  const text = bytes.toString('latin1');
  return [homedir(), resolve(root, '..'), ...['Users', 'home'].flatMap((d) => ['/', '\\'].map((s) => s + d + s))].filter((p) => text.includes(p)).map((p) => 'core.wasm has a path of this computer: ' + p);
}
export function pack(to, core = build()) {
  const out = resolve(to);
  if (existsSync(out) && readdirSync(out).length) throw new Error(out + ' is not empty');
  if ((out + sep).startsWith(root + sep)) throw new Error('the package may not go into ' + root);
  const list = [...files(root)].map((p) => relative(root, p).split(sep).join('/')).filter((f) => !OUT.has(f.split('/')[0]) && !f.split('/').some((x) => x.startsWith('.'))).concat('core.wasm').sort();
  const page = readFileSync(join(root, 'index.html'), 'utf8');
  for (const m of page.matchAll(/(?:src|href)="([^"]+)"/g)) if (!list.includes(m[1])) throw new Error('index.html loads ' + m[1] + ', which is not there');
  const bad = traces(core), lines = [], site = JSON.parse(readFileSync(join(root, 'site.json'), 'utf8')), theirs = ['site.json', site.logo, site.logoDark].filter(Boolean);
  for (const f of theirs) if (!list.includes(f)) throw new Error('site.json names ' + f + ', which is not there');
  for (const f of list) {
    const bytes = f === 'core.wasm' ? core : readFileSync(join(root, f));
    if (/\.(js|html|css|svg|json|txt)$/.test(f)) bad.push(...trouble(f, bytes.toString('utf8')));
    if (!theirs.includes(f)) lines.push(createHash('sha256').update(bytes).digest('hex') + '  ' + f);
    mkdirSync(dirname(join(out, f)), { recursive: true });
    writeFileSync(join(out, f), bytes);
  }
  if (bad.length) throw new Error(bad.join('\n'));
  /* What each site has of its own is data and pictures, and is named instead. */
  writeFileSync(join(out, 'MANIFEST.txt'), lines.join('\n') + '\n# not in this list, because each site has its own: site.json and the pictures it names\n');
  return list;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (!process.argv[2]) { console.log('node webui/check/pack.js <empty folder>'); process.exit(2); }
  try { console.log(pack(process.argv[2]).length + ' files and MANIFEST.txt in ' + resolve(process.argv[2])); } catch (e) { console.log(String(e.message)); process.exit(1); }
}
