import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { existsSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { dirname, extname, join, normalize, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { tmpdir } from 'node:os';
import { LINES, carried, wire } from './stand.js';

export const root = join(dirname(fileURLToPath(import.meta.url)), '..');
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.svg': 'image/svg+xml', '.json': 'application/json', '.txt': 'text/plain; charset=utf-8', '.wasm': 'application/wasm' };
const REAL = '<script defer src="js/ev.core.js"></script>', CORE = /<link rel="preload" href="core\.wasm"[^>]*>\n/;

/* The page with the sample core in the place of the real one. */
export function withSamples(html, still) {
  if (!html.includes(REAL)) throw new Error('index.html no longer loads js/ev.core.js');
  const order = ['setup-1', 'setup-2', 'pay-1', 'pay-2', 'pay-3', 'funds-1', 'funds-2', 'orders-1', 'orders-2', 'orders-3', 'after-1', 'after-2', 'after-3', 'msg-1', 'msg-2', 'msg-3', 'settings-1', 'settings-2', 'settings-3', 'agent-1', 'agent-2', 'ask-1'];
  const have = readdirSync(join(root, 'check/screens')).map((f) => f.replace('.js', '')).sort().join();
  if (have !== [...order].sort().join()) throw new Error('check/screens has ' + have);
  const files = ['check/words.js', 'check/env.js', 'check/fake.js', 'check/sim.js', ...order.map((f) => 'check/screens/' + f + '.js'), 'check/dev.js', ...(still ? ['check/still.js'] : [])];
  return html.replace(CORE, '').replace(REAL, files.map((f) => '<script defer src="' + f + '"></script>').join('\n'));
}

/* `extra`: files that are not in the folder, by their path. */
export function serve({ dir = root, fake = true, env = {}, port = 0, extra = {} } = {}) {
  const server = createServer((req, res) => {
    const url = new URL(req.url, 'http://x');
    const path = normalize(decodeURIComponent(url.pathname)).replace(/^[/\\]+/, '') || 'index.html';
    const file = join(dir, path);
    const give = (type, body) => { res.writeHead(200, { 'content-type': type, 'cache-control': 'no-store' }); res.end(body); };
    if (fake && path === 'check/env.js') {
      const shape = existsSync(join(root, 'core-shape.json')) ? readFileSync(join(root, 'core-shape.json'), 'utf8') : 'null';
      return give(TYPES['.js'], 'window.EW_ENV = Object.assign(' + JSON.stringify(env) + ', window.EW_ENV || {});\nnew URLSearchParams(location.search).forEach(function (v, k) { if (/^(scene|net|at|slow|quick|trading)$/.test(k)) window.EW_ENV[k] = k === "slow" ? Number(v) : v; });\nwindow.EW_SHAPE = ' + shape + ';\n');
    }
    if (Object.hasOwn(extra, path)) return give(TYPES[extname(path)] || 'application/octet-stream', extra[path]);
    if (!file.startsWith(dir + sep) || !existsSync(file) || !statSync(file).isFile()) { res.writeHead(404); res.end(); return; }
    if (fake && path === 'index.html') return give(TYPES['.html'], withSamples(readFileSync(file, 'utf8'), url.searchParams.has('still')));
    give(TYPES[extname(path)] || 'application/octet-stream', readFileSync(file));
  });
  return new Promise((ok) => server.listen(port, '127.0.0.1', () => ok({ origin: 'http://127.0.0.1:' + server.address().port, close: () => server.close() })));
}

export async function browser() {
  const paths = (process.env.PATH || '').split(':').filter(Boolean);
  const named = process.env.CHROME ? [process.env.CHROME] : paths.map((p) => join(p, 'chrome-headless-shell')).concat(process.platform === 'darwin' ? [] : ['/usr/bin/google-chrome', '/usr/bin/chromium']);
  const exe = named.find((p) => existsSync(p));
  if (!exe) { console.log('no chrome-headless-shell found; put it in PATH or name it in CHROME'); process.exit(2); }
  if (process.platform === 'darwin' && /\.app\//.test(realpathSync(exe))) { console.log(exe + ' is the application with a window. Name chrome-headless-shell in CHROME'); process.exit(2); }
  const dir = mkdtempSync(join(process.env.TMPDIR || tmpdir(), 'eravon-webui-'));
  const child = spawn(exe, ['--headless=new', '--use-mock-keychain', '--password-store=basic', '--disable-gpu', '--in-process-gpu', '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost', '--no-first-run', '--no-default-browser-check', '--disable-background-networking', '--disable-component-update', '--disable-sync', '--remote-debugging-port=0', '--user-data-dir=' + dir, 'about:blank'], { stdio: 'ignore' });
  const gone = new Promise((ok) => child.once('exit', ok));
  const clear = () => rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
  process.once('exit', () => child.kill());
  for (const sig of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.once(sig, () => { child.kill(); clear(); process.exit(2); });
  const port = join(dir, 'DevToolsActivePort');
  for (let i = 0; i < 600 && child.exitCode === null && !(existsSync(port) && readFileSync(port, 'utf8').includes('\n')); i++) await sleep(50);
  if (!existsSync(port)) { child.kill(); clear(); console.log('the browser did not start'); process.exit(2); }
  const [num, path] = readFileSync(port, 'utf8').trim().split('\n');
  const ws = new WebSocket('ws://127.0.0.1:' + num + path);
  await new Promise((ok, no) => { ws.onopen = ok; ws.onerror = no; });
  let id = 0;
  const waiting = new Map(), heard = [];
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    if (d.id) { const w = waiting.get(d.id); waiting.delete(d.id); if (d.error) w[1](new Error(w[2] + ': ' + d.error.message)); else w[0](d.result); return; }
    for (const h of heard) h(d);
  };
  let over = false;
  ws.onclose = () => { over = true; for (const w of waiting.values()) w[1](new Error(w[2] + ': the browser is gone')); waiting.clear(); };
  const send = (method, params = {}, sessionId) => new Promise((ok, no) => { if (over) { no(new Error(method + ': the browser is gone')); return; } id += 1; waiting.set(id, [ok, no, method]); ws.send(JSON.stringify({ id, method, params, sessionId })); });
  return {
    send, on: (h) => heard.push(h),
    async close() { try { await send('Browser.close'); } catch { child.kill(); } await gone; clear(); }
  };
}

/* One page of its own, or one `beside` another in the same browser. A request to any other address is stopped and kept in
   `outside`; `also` names more that may be asked. `before` runs in the page ahead of its scripts. `mail` is a relay and a
   file server on this computer: what the page asks of any of them goes there. `far` answers a request to any other https
   address here, { status, headers, body }, or null for one that fails; undefined leaves it. */
export async function tab(b, origin, { env = {}, width = 390, height = 844, lang = 'zh', dark = false, downloads, beside, before = '', also = [], mail = null, far = null } = {}) {
  const browserContextId = beside ? beside.context : (await b.send('Target.createBrowserContext')).browserContextId;
  const { targetId } = await b.send('Target.createTarget', { url: 'about:blank', browserContextId });
  const { sessionId } = await b.send('Target.attachToTarget', { targetId, flatten: true });
  const s = (m, p) => b.send(m, p, sessionId);
  const outside = [], errors = [];
  let line = null, answer;
  b.on((d) => {
    if (d.sessionId !== sessionId) return;
    if (d.method === 'Fetch.requestPaused') {
      const url = d.params.request.url;
      if (url.startsWith(origin + '/') || also.some((o) => url.startsWith(o + '/')) || /^(data|blob|about):/.test(url)) s('Fetch.continueRequest', { requestId: d.params.requestId }).catch(() => {});
      else if (far && /^https:/.test(url) && (answer = far(d.params.request)) !== undefined) {
        const requestId = d.params.requestId;
        Promise.resolve(answer).catch(() => null).then((r) => (r ? s('Fetch.fulfillRequest', { requestId, responseCode: r.status, responseHeaders: Object.entries(r.headers).map(([name, value]) => ({ name, value })), body: Buffer.from(r.body).toString('base64') }) : s('Fetch.failRequest', { requestId, errorReason: 'ConnectionRefused' }))).catch(() => {});
      } else if (mail && /^https:/.test(url)) {
        const requestId = d.params.requestId;
        line.asked.push(d.params.request.method + ' ' + url);
        carried(d.params.request, mail, line.down).catch(() => null).then((r) => (r ? s('Fetch.fulfillRequest', { requestId, responseCode: r.status, responseHeaders: r.headers.map(([name, value]) => ({ name, value })), body: r.body }) : s('Fetch.failRequest', { requestId, errorReason: 'ConnectionRefused' }))).catch(() => {});
      } else { outside.push(url); s('Fetch.failRequest', { requestId: d.params.requestId, errorReason: 'Aborted' }).catch(() => {}); }
    }
    if (d.method === 'Runtime.bindingCalled' && line) line.heard(d.params.payload);
    if (d.method === 'Runtime.exceptionThrown') errors.push(d.params.exceptionDetails.exception?.description || d.params.exceptionDetails.text);
    if (d.method === 'Log.entryAdded' && d.params.entry.level === 'error') errors.push(d.params.entry.text + ' ' + (d.params.entry.url || ''));
  });
  await s('Page.enable'); await s('Runtime.enable'); await s('DOM.enable'); await s('Log.enable');
  await s('Fetch.enable', { patterns: [{ urlPattern: '*' }] });
  await s('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 2, mobile: false });
  await s('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: dark ? 'dark' : 'light' }] });
  await s('Emulation.setFocusEmulationEnabled', { enabled: true });
  await b.send('Browser.grantPermissions', { origin, browserContextId, permissions: ['clipboardReadWrite', 'clipboardSanitizedWrite'] });
  if (downloads) await b.send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: downloads, browserContextId });
  await s('Page.addScriptToEvaluateOnNewDocument', { source: 'window.EW_ENV=' + JSON.stringify({ quiet: true, ...env }) + ';' + (mail ? LINES : '') + before });
  const run = async (fn, ...args) => {
    const expression = typeof fn === 'string' ? fn : '(' + fn.toString() + ')(' + args.map((a) => JSON.stringify(a)).join(',') + ')';
    const r = await s('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, userGesture: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  if (mail) { line = await wire(b, s, run, mail); line.asked = []; }
  return {
    s, run, outside, errors, line, width, context: browserContextId,
    async open(path = '/') {
      const u = new URL(path, origin);
      if (lang && !u.searchParams.has('lang')) u.search += (u.search ? '&' : '?') + 'lang=' + lang;
      await s('Page.navigate', { url: u.href });
      for (let i = 0; i < 200; i++) { if (await run('!!(window.EW && EW.router && EW.router.cur && EW.router.cur.state !== "site-entry.ok")').catch(() => false)) return; await sleep(30); }
      throw new Error('the page did not start: ' + errors.join(' | '));
    },
    async shot(file) { const { data } = await s('Page.captureScreenshot', { format: 'png' }); writeFileSync(file, Buffer.from(data, 'base64')); },
    async close() { await b.send(...(beside ? ['Target.closeTarget', { targetId }] : ['Target.disposeBrowserContext', { browserContextId }])); }
  };
}
