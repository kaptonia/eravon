import { createECDH, createHmac, pbkdf2Sync } from 'node:crypto';

/* The buyer's key and address from the twelve words, worked out here and not by the core: BIP 39, BIP 32, Keccak-256. */
const N = 0xfffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364141n;
const big = (b) => BigInt('0x' + Buffer.from(b).toString('hex')), bytes = (n) => Buffer.from(n.toString(16).padStart(64, '0'), 'hex');
const point = (key, form) => { const e = createECDH('secp256k1'); e.setPrivateKey(key); return e.getPublicKey(null, form); };

function keccak(data) {
  const M = (1n << 64n) - 1n, s = Array(25).fill(0n), rol = (x, n) => (n ? ((x << BigInt(n)) | (x >> BigInt(64 - n))) & M : x);
  const block = Buffer.alloc(136 * (Math.floor(data.length / 136) + 1));
  data.copy(block); block[data.length] ^= 1; block[block.length - 1] ^= 0x80;
  for (let at = 0; at < block.length; at += 136) {
    for (let i = 0; i < 17; i++) s[i] ^= block.readBigUInt64LE(at + i * 8);
    for (let round = 0, r = 1; round < 24; round++) {
      const c = [0, 1, 2, 3, 4].map((x) => s[x] ^ s[x + 5] ^ s[x + 10] ^ s[x + 15] ^ s[x + 20]);
      for (let i = 0; i < 25; i++) s[i] ^= c[(i + 4) % 5] ^ rol(c[(i + 1) % 5], 1);
      let [x, y, t] = [1, 0, s[1]];
      for (let i = 0; i < 24; i++) { [x, y] = [y, (2 * x + 3 * y) % 5]; const k = x + 5 * y, was = s[k]; s[k] = rol(t, ((i + 1) * (i + 2) / 2) % 64); t = was; }
      for (let k = 0; k < 25; k += 5) { const row = s.slice(k, k + 5); for (let i = 0; i < 5; i++) s[k + i] = row[i] ^ (~row[(i + 1) % 5] & M & row[(i + 2) % 5]); }
      for (let j = 0; j < 7; j++) { r = ((r << 1) ^ ((r >> 7) * 0x71)) % 256; if (r & 2) s[0] ^= 1n << ((1n << BigInt(j)) - 1n); }
    }
  }
  const out = Buffer.alloc(32); for (let i = 0; i < 4; i++) out.writeBigUInt64LE(s[i], i * 8);
  return out;
}
export function identityOf(words, path) {
  const seed = pbkdf2Sync(words.join(' '), 'mnemonic', 2048, 64, 'sha512');
  const mac = (k, d) => { const h = createHmac('sha512', k).update(d).digest(); return [h.subarray(0, 32), h.subarray(32)]; };
  let [key, chain] = mac('Bitcoin seed', seed);
  for (const part of path.split('/').slice(1)) {
    const hard = part.endsWith("'"), i = Buffer.alloc(4);
    i.writeUInt32BE(parseInt(part, 10) + (hard ? 0x80000000 : 0));
    const [add, next] = mac(chain, Buffer.concat([hard ? Buffer.concat([Buffer.alloc(1), key]) : point(key, 'compressed'), i]));
    key = bytes((big(add) + big(key)) % N); chain = next;
  }
  return { seed, key, address: '0x' + keccak(point(key, 'uncompressed').subarray(1)).subarray(12).toString('hex') };
}
