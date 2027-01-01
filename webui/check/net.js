import { createServer } from 'node:http';
import { browser, serve, sleep, tab } from './browser.js';
import { stand } from './stand.js';

/* js/ev.net.js by itself, against a server and a relay on this computer, and js/ev.purse.js, against a sample wallet. */
const got = [];
const far = createServer((req, res) => {
  const cors = { 'access-control-allow-origin': '*', 'access-control-allow-headers': 'authorization, x-sha-256, content-type', 'access-control-allow-methods': 'PUT, POST, GET, HEAD', 'access-control-expose-headers': 'x-reason' };
  if (req.method === 'OPTIONS') { res.writeHead(204, cors); res.end(); return; }
  const parts = [];
  req.on('data', (d) => parts.push(d));
  req.on('end', () => {
    got.push({ method: req.method, url: req.url, headers: req.headers, body: Buffer.concat(parts) });
    if (req.url === '/refused') { res.writeHead(413, { ...cors, 'x-reason': 'too large for this server' }); res.end('a page of words'); return; }
    if (req.url === '/says') { res.writeHead(422, { ...cors, 'x-reason': 'not this' }); res.end('{"error":{"code":"bad-receipt"}}'); return; }
    if (req.url === '/moved') { res.writeHead(302, { ...cors, location: '/bytes' }); res.end(); return; }
    if (req.url === '/never') return;
    res.writeHead(200, cors);
    if (req.url === '/slowly') { res.write('1'); return; }
    if (req.url === '/pieces') { let n = 0; const t = setInterval(() => { res.write('x'.repeat(1000)); n += 1; if (n === 5) { clearInterval(t); res.end(); } }, 120); return; }
    res.end(Buffer.from([0, 1, 2, 255]));
  });
});
await new Promise((ok) => far.listen(0, '127.0.0.1', ok));
const deaf = (await import('node:net')).createServer(() => {});
await new Promise((ok) => deaf.listen(0, '127.0.0.1', ok));
const FAR = 'http://127.0.0.1:' + far.address().port, DEAF = 'ws://127.0.0.1:' + deaf.address().port;

const st = await stand(), server = await serve({ fake: false, extra: { 'net.html': '<!doctype html><link rel="icon" href="data:,"><script>window.EW = {};</script><script src="js/ew.wallet.js"></script><script src="js/ev.purse.js"></script><script src="js/ev.net.js"></script>' } }), b = await browser();
const t = await tab(b, server.origin, { also: [FAR, 'http://127.0.0.1:1'] });
await t.s('Page.navigate', { url: server.origin + '/net.html' });
for (let i = 0; i < 100 && !await t.run('!!window.EvNet').catch(() => false); i++) await sleep(20);
await t.run(() => {
  window.SAID = [];
  window.NET = window.EvNet.open({
    answer: (n, came, status, body) => window.SAID.push(['answer', n, came, status, typeof body === 'string' ? body : Array.from(body)]),
    heard: (n, what, text) => window.SAID.push(['heard', n, what, text]),
    purse: window.EvPurse.start
  });
  /* `W` is how the wallet is; `DID` what it was asked, and its answers may be held back. */
  window.DID = []; window.W = {};
  const no = (code) => Promise.reject(Object.assign(new Error('no'), { code }));
  window.ethereum = { request: ({ method, params }) => {
    const w = window.W; window.DID.push([method, params && params[0]]);
    if (w.no && w.no[method]) return no(w.no[method]);
    if (w.hold === method) return new Promise((ok) => { window.GO = ok; });
    if (method === 'eth_requestAccounts' || method === 'eth_accounts') return Promise.resolve(w.then && method === 'eth_accounts' ? [w.then] : ['0xAbC0000000000000000000000000000000000001']);
    if (method === 'eth_chainId') return Promise.resolve(w.chain || '0x1');
    if (method === 'wallet_switchEthereumChain') { if (!w.stays) w.chain = params[0].chainId; return Promise.resolve(null); }
    if (method === 'wallet_getCapabilities') return Promise.resolve({ '0x1': { atomic: { status: 'ready' } }, '0x2105': { atomic: { status: 'supported' } }, '0xa': { atomic: { status: 'unsupported' } }, '0x0': { atomic: { status: 'ready' } } });
    if (method === 'eth_sendTransaction') return Promise.resolve(w.hash === undefined ? '0x' + '1'.repeat(64) : w.hash);
    if (method === 'wallet_sendCalls') return Promise.resolve({ id: '0x77' });
    if (method === 'wallet_getCallsStatus') { w.looked = (w.looked || 0) + 1; return Promise.resolve(w.looked < (w.after || 1) ? { status: 100 } : { status: w.status || 200, receipts: w.receipts || [{ transactionHash: '0x' + '2'.repeat(64) }, { transactionHash: '0x' + '2'.repeat(64) }] }); }
    return no(4200);
  } };
});
const out = [];
const same = (what, a, w) => { if (JSON.stringify(a) !== JSON.stringify(w)) out.push(what + ': ' + JSON.stringify(a).slice(0, 200) + ', not ' + JSON.stringify(w).slice(0, 200)); };
const said = (n) => t.run('SAID.filter((x) => x[1] === ' + n + ')');
const asks = async (a, ms = 400) => { await t.run((x) => { if (x.fill) x.bytes = new Uint8Array(x.fill); delete x.fill; window.NET.ask([x]); }, a); await sleep(ms); return said(a.ticket); };

same('put', await asks({ do: 'put', ticket: 1, url: FAR + '/put', headers: [['Authorization', 'Nostr abc'], ['X-SHA-256', 'ff']], fill: [7, 0, 255], withinMs: 5000 }), [['answer', 1, 0, 200, [0, 1, 2, 255]]]);
same('what was put', [got[0]?.method, got[0]?.headers.authorization, got[0]?.headers['x-sha-256'], [...(got[0]?.body || [])]], ['PUT', 'Nostr abc', 'ff', [7, 0, 255]]);
same('no cookie and no referrer', [got[0]?.headers.cookie, got[0]?.headers.referer], [undefined, undefined]);
same('a refusal with its reason', await asks({ do: 'put', ticket: 2, url: FAR + '/refused', headers: [], fill: [1], withinMs: 5000 }), [['answer', 2, 0, 413, 'too large for this server']]);
same('get', await asks({ do: 'get', ticket: 3, url: FAR + '/bytes', headers: [], most: 4, idleMs: 5000 }), [['answer', 3, 0, 200, [0, 1, 2, 255]]]);
same('more than was asked for', await asks({ do: 'get', ticket: 4, url: FAR + '/bytes', headers: [], most: 3, idleMs: 5000 }), [['answer', 4, 2, 0, '']]);
same('nothing more comes', await asks({ do: 'get', ticket: 5, url: FAR + '/slowly', headers: [], most: 100, idleMs: 250 }, 700), [['answer', 5, 1, 0, '']]);
same('slow and steady', (await asks({ do: 'get', ticket: 6, url: FAR + '/pieces', headers: [], most: 9000, idleMs: 400 }, 1200)).map((x) => [x[2], x[3], x[4].length]), [[0, 200, 5000]]);
same('head', await asks({ do: 'head', ticket: 7, url: FAR + '/head', headers: [], withinMs: 5000 }), [['answer', 7, 0, 200, '']]);
const text = (x) => x.map((a) => [a[2], a[3], Buffer.from(a[4]).toString()]);
same('post', await asks({ do: 'post', ticket: 12, url: FAR + '/post', headers: [['Content-Type', 'application/json']], fill: [123, 125], most: 100, withinMs: 5000 }), [['answer', 12, 0, 200, [0, 1, 2, 255]]]);
same('what was posted', [got.at(-1).method, got.at(-1).headers['content-type'], [...got.at(-1).body]], ['POST', 'application/json', [123, 125]]);
same('a refusal with what it says', text(await asks({ do: 'post', ticket: 13, url: FAR + '/says', headers: [], fill: [1], most: 100, withinMs: 5000 })), [[0, 422, '{"error":{"code":"bad-receipt"}}']]);
same('a refusal that says too much', await asks({ do: 'post', ticket: 14, url: FAR + '/says', headers: [], fill: [1], most: 9, withinMs: 5000 }), [['answer', 14, 2, 0, '']]);
same('a post that begins and does not end', await asks({ do: 'post', ticket: 15, url: FAR + '/slowly', headers: [], fill: [1], most: 100, withinMs: 250 }, 700), [['answer', 15, 1, 0, '']]);
same('a redirect is not followed', await asks({ do: 'head', ticket: 8, url: FAR + '/moved', headers: [], withinMs: 5000 }), [['answer', 8, 2, 0, '']]);
same('too late', await asks({ do: 'head', ticket: 9, url: FAR + '/never', headers: [], withinMs: 250 }), [['answer', 9, 1, 0, '']]);
same('nobody there', await asks({ do: 'head', ticket: 10, url: 'http://127.0.0.1:1/', headers: [], withinMs: 5000 }), [['answer', 10, 2, 0, '']]);
await t.run((u) => { window.NET.ask([{ do: 'get', ticket: 11, url: u, headers: [], most: 9, idleMs: 200 }]); window.NET.drop([11]); }, FAR + '/slowly'); await sleep(500);
same('given up, and not heard of again', await said(11), []);
/* The wallet in the page: what it is asked, and what each of its answers comes to. */
const ONE = [{ to: '0x' + 'a'.repeat(40), value: '21000000000000', data: '' }], TWO = [{ to: '0x' + 'b'.repeat(40), value: '0', data: '0xa9059cbb' }, { to: '0x' + 'c'.repeat(40), value: '0', data: '0xa9059cbb' }];
let ticket = 100;
const purse = async (w, moves = ONE, chain = 1, ms = 150, from = null) => { ticket += 1; const n = ticket; await t.run((x, q) => { window.W = x; window.DID.length = 0; window.NET.ask([q]); }, w, { do: 'purse', ticket: n, chain, moves, whole: moves.length > 1, from }); await sleep(ms); return (await said(n)).map((x) => [x[2], x[3], x[4] && JSON.parse(x[4])]); };
const did = () => t.run('DID.map((x) => x[0]).filter((x) => /send/.test(x))'), SENT = [[0, 200, { sent: ['0x' + '1'.repeat(64)] }]], NOT = (why) => [[0, 200, { sent: [], why }]];
same('one transfer', await purse({}), SENT); same('as it is asked', await t.run('DID.find((x) => x[0] === "eth_sendTransaction")[1]'), { from: '0xAbC0000000000000000000000000000000000001', to: ONE[0].to, value: '0x1319718a5000' });
same('two at once', await purse({}, TWO), [[0, 200, { sent: ['0x' + '2'.repeat(64)] }]]); same('all or none of them', await t.run('(({ atomicRequired, chainId, calls }) => [atomicRequired, chainId, calls.length, calls[0].data])(DID.find((x) => x[0] === "wallet_sendCalls")[1])'), [true, '0x1', 2, '0xa9059cbb']);
same('not in a block at first', await purse({ after: 2 }, TWO, 1, 2400), [[0, 200, { sent: ['0x' + '2'.repeat(64)] }]]);
same('a set that was never sent', await purse({ status: 400, receipts: [] }, TWO), NOT('refused')); same('a set of which nothing is known', await purse({ status: 200, receipts: [] }, TWO), [[2, 0, '']]);
for (const [code, why] of [[4001, 'refused'], [4100, 'account'], [5750, 'refused'], [-32602, 'refused']]) same('the wallet says ' + code, await purse({ no: { eth_sendTransaction: code } }), NOT(why));
same('an error that says neither yes nor no', await purse({ no: { eth_sendTransaction: -32603 } }), [[2, 0, '']]); same('a hash that is none', await purse({ hash: 'ok' }), [[2, 0, '']]);
same('no account is given', await purse({ no: { eth_requestAccounts: 4001 } }), NOT('refused')); same('a wallet that is busy asking already', await purse({ no: { eth_requestAccounts: -32002 } }), NOT('refused')); same('sent all the same', await did(), []);
same('another account in the end', await purse({ then: '0x' + 'd'.repeat(40) }), NOT('account')); same('sent from another account', await did(), []);
same('only one account may send, and another is connected', await purse({}, ONE, 1, 150, '0x' + 'd'.repeat(40)), NOT('account')); same('sent from that other one', await did(), []); same('the one account that may send', await purse({}, ONE, 1, 150, '0xabc0000000000000000000000000000000000001'), SENT);
same('the other network first', await purse({ chain: '0xa' }), SENT); same('the network is not changed', await purse({ chain: '0xa', no: { wallet_switchEthereumChain: 4001 } }), NOT('chain')); same('it says so and stays', await purse({ chain: '0xa', stays: true }), NOT('chain')); same('sent on the other network', await did(), []);
await purse({ chain: '0xa', hold: 'wallet_switchEthereumChain' }); await t.run('NET.drop([' + ticket + ']); W.hold = null; W.chain = "0x1"; GO(null)'); await sleep(200); same('given up before it was sent', [await did(), await said(ticket)], [[], []]);
same('who pays, and where several go at once', await t.run('(async () => { window.W = {}; DID.length = 0; const f = await EvPurse.ready(); return [f, DID.map((x) => x[0])]; })()'), [{ here: true, whole: [1, 8453], who: '0xabc0000000000000000000000000000000000001' }, ['eth_requestAccounts', 'wallet_getCapabilities']]);
await purse({}); same('asked who pays once for one press', await t.run('DID.filter((x) => x[0] === "eth_requestAccounts").length'), 0);
await t.run('window.W = { no: { eth_requestAccounts: 4001 } }; EvPurse.ready()'); same('turned down once for one press', await purse({}), NOT('refused')); same('asked again after a no', await did(), []);

same('a line', await asks({ do: 'open', ticket: 20, url: st.relay, withinMs: 5000 }), [['answer', 20, 0, 0, '']]);
await t.run('NET.ask([{ do: "say", line: 20, text: JSON.stringify(["REQ", "a", { limit: 1 }]) }])'); await sleep(300);
same('a frame each way', (await said(20)).slice(1).filter((x) => /EOSE/.test(x[3])).map((x) => [x[0], x[2]]), [['heard', 0]]);
same('nobody at the address', await asks({ do: 'open', ticket: 21, url: 'ws://127.0.0.1:1/', withinMs: 5000 }), [['answer', 21, 2, 0, '']]);
same('an address that is none', await asks({ do: 'open', ticket: 22, url: 'wss://', withinMs: 5000 }), [['answer', 22, 2, 0, '']]);
same('a line that never opens', await asks({ do: 'open', ticket: 23, url: DEAF, withinMs: 250 }, 700), [['answer', 23, 1, 0, '']]);
await t.run('NET.drop([20])'); await sleep(200);
same('a line that was dropped', (await said(20)).some((x) => x[0] === 'heard' && x[2] === 2), false);
await asks({ do: 'open', ticket: 24, url: st.relay, withinMs: 5000 }); st.stop(); await sleep(500);
same('the other end hangs up', (await said(24)).slice(-1), [['heard', 24, 2, '']]);
same('a question nobody knows', await t.run('(() => { try { NET.ask([{ do: "dance" }]); return "taken"; } catch (e) { return "refused"; } })()'), 'refused');
await t.run((u) => { window.NET.ask([{ do: 'get', ticket: 30, url: u, headers: [], most: 9, idleMs: 200 }]); window.NET.stop(); }, FAR + '/slowly'); await sleep(500);
same('stopped', await said(30), []);
same('asked elsewhere', t.outside, []);
await t.close(); await b.close(); server.close(); far.closeAllConnections(); far.close(); deaf.close();
console.log(out.length ? out.join('\n') : 'seven kinds of questions: whole, refused, late, broken, given up; lines open, speak, hang up');
process.exit(out.length ? 1 : 0);
