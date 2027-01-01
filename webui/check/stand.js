import { spawn, spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { join } from 'node:path';
import { cargo, repo } from './module.js';

const MEMBER = '77'.repeat(32);

/* A relay and a file server on this computer, of the crate `eravon-casepost-stand`. STAND names one built already. */
export function built() {
  if (process.env.STAND) return process.env.STAND;
  cargo(['build', '--release', '--locked', '-p', 'eravon-casepost-stand'], repo, 'the relay for the checks');
  const at = join(process.env.CARGO_TARGET_DIR || join(repo, 'target'), 'release/casepost-stand');
  if (!existsSync(at)) throw new Error(at + ' is not there');
  return at;
}
export async function stand() {
  const exe = built(), child = spawn(exe, ['serve'], { stdio: ['pipe', 'pipe', 'inherit'] });
  process.once('exit', () => child.kill());
  const [relay, files] = await new Promise((ok, no) => {
    const got = [];
    createInterface({ input: child.stdout }).on('line', (l) => { got.push(l.split(' ')[1]); if (got.length === 2) ok(got); });
    child.once('exit', () => no(new Error('the relay for the checks ended')));
  });
  return {
    relay, files,
    /* What another member finds out about this address in the directory. */
    find: (address) => spawnSync(exe, ['judge', 'find', '--identity', MEMBER, '--directory', relay, '--inbox', relay, '--files', files, '--address', address], { encoding: 'utf8' }).stdout,
    stop: () => { child.stdin.end(); child.kill(); }
  };
}

/* In the page: every WebSocket goes over to the checks, whatever address it names, so that none leaves this computer. */
export const LINES = `(function () {
  var all = {}, n = 0, tell = window.WIRE;
  function Line(url) { n += 1; this.id = n; this.url = url; this.readyState = 0; all[n] = this; tell(JSON.stringify({ id: n, what: 'open', url: url })); }
  Line.prototype.send = function (text) { tell(JSON.stringify({ id: this.id, what: 'say', text: text })); };
  Line.prototype.close = function () { this.readyState = 3; delete all[this.id]; tell(JSON.stringify({ id: this.id, what: 'close' })); };
  window.WebSocket = Line;
  window.WIRED = function (id, what, data) {
    var l = all[id]; if (!l) return;
    if (what === 'open') { l.readyState = 1; if (l.onopen) l.onopen(); }
    if (what === 'text' && l.onmessage) l.onmessage({ data: data });
    if (what === 'gone') { l.readyState = 3; delete all[id]; if (l.onclose) l.onclose(); }
  };
})();`;

/* The other end of LINES for one page. `down` is a network that is not there. */
export async function wire(b, s, run, st) {
  const lines = new Map(), w = { down: false, opened: 0, said: 0, urls: new Set(), open: () => lines.size, cut() { for (const [id, l] of [...lines]) { lines.delete(id); l.close(); tell(id, 'gone'); } } };
  const tell = (id, what, data) => run('window.WIRED && WIRED(' + id + ',' + JSON.stringify(what) + ',' + JSON.stringify(data ?? null) + ')').catch(() => {});
  await s('Runtime.addBinding', { name: 'WIRE' });
  w.heard = (text) => {
    const m = JSON.parse(text), l = lines.get(m.id);
    if (m.what === 'say') { w.said += 1; if (l?.readyState === 1) l.send(m.text); return; }
    if (m.what === 'close') { lines.delete(m.id); l?.close(); return; }
    w.urls.add(m.url);
    if (w.down) { setTimeout(() => tell(m.id, 'gone'), 20); return; }
    w.opened += 1;
    const ws = new WebSocket(st.relay);
    lines.set(m.id, ws);
    ws.onopen = () => tell(m.id, 'open');
    ws.onmessage = (e) => tell(m.id, 'text', String(e.data));
    ws.onclose = ws.onerror = () => { if (lines.delete(m.id)) tell(m.id, 'gone'); };
  };
  return w;
}
/* A request to a file server, sent to the one on this computer. */
export async function carried(request, st, down) {
  const cors = [['access-control-allow-origin', '*'], ['access-control-allow-headers', '*, authorization, x-sha-256, x-content-length, x-content-type, content-type'], ['access-control-allow-methods', '*'], ['access-control-expose-headers', 'x-reason']];
  if (down) return null;
  if (request.method === 'OPTIONS') return { status: 204, headers: cors, body: '' };
  const u = new URL(request.url), body = request.postDataEntries ? Buffer.concat(request.postDataEntries.map((e) => Buffer.from(e.bytes, 'base64'))) : undefined;
  const r = await fetch(st.files + u.pathname + u.search, { method: request.method, headers: Object.fromEntries(Object.entries(request.headers).filter(([k]) => /^(authorization|x-|content-type)/i.test(k))), body });
  const reason = r.headers.get('x-reason');
  return { status: r.status, headers: reason ? cors.concat([['x-reason', reason]]) : cors, body: Buffer.from(await r.arrayBuffer()).toString('base64') };
}
