#![cfg_attr(feature = "ablate-k1-proof-kit", allow(dead_code, unused_imports))]

use crate::audit::{VERDICT_COUNTED, VERDICT_UNPROVEN, VERDICT_VOID};
use crate::cryptox;
use crate::hexform;
use crate::json::Value;
use crate::rlp::{self, Rlp};

pub const ANCHORED_CARRIED_SIGNATURE: &str = "Anchored(address,bytes32,bytes)";

pub enum Judgment {
    Shows(Shown),
    Nothing(&'static str),
}

pub struct Shown {
    pub chain_id: u64,
    pub block_number: u64,
    pub block_timestamp: u64,
    pub tx: [u8; 32],
    pub sender: [u8; 20],
    pub hash: [u8; 32],
    pub verdict: &'static str,
    pub block_hash: [u8; 32],
    pub parent_hash: [u8; 32],
    pub entry: Option<Vec<u8>>,
    pub emitter_code_hash: Option<[u8; 32]>,
}

struct Header {
    parent_hash: [u8; 32],
    state_root: [u8; 32],
    tx_root: [u8; 32],
    receipts_root: [u8; 32],
    number: u64,
    timestamp: u64,
    hash: [u8; 32],
}

fn h32(b: &[u8]) -> Option<[u8; 32]> {
    b.try_into().ok()
}
fn h20(b: &[u8]) -> Option<[u8; 20]> {
    b.try_into().ok()
}

fn header(raw: &[u8]) -> Option<Header> {
    let l = rlp::decode(raw)?;
    let f = l.list()?;
    if f.len() < 15 {
        return None;
    }
    Some(Header {
        parent_hash: h32(f[0].bytes()?)?,
        state_root: h32(f[3].bytes()?)?,
        tx_root: h32(f[4].bytes()?)?,
        receipts_root: h32(f[5].bytes()?)?,
        number: f[8].uint()?,
        timestamp: f[11].uint()?,
        hash: cryptox::keccak256(raw),
    })
}

fn nibbles(key: &[u8]) -> Vec<u8> {
    key.iter().flat_map(|b| [b >> 4, b & 0xf]).collect()
}

fn hex_prefix(b: &[u8]) -> Option<(Vec<u8>, bool)> {
    let first = *b.first()?;
    let flag = first >> 4;
    let leaf = flag >= 2;
    let odd = flag & 1 == 1;
    if flag > 3 || (!odd && first & 0xf != 0) {
        return None;
    }
    let mut path: Vec<u8> = Vec::new();
    if odd {
        path.push(first & 0xf);
    }
    path.extend(nibbles(&b[1..]));
    Some((path, leaf))
}

enum Next<'a> {
    Hash([u8; 32]),
    Inline(&'a [u8]),
}

fn node_of<'a>(next: &Next<'a>, proof: &'a [Vec<u8>]) -> Option<&'a [u8]> {
    match next {
        Next::Inline(b) => Some(b),
        Next::Hash(h) => proof.iter().find(|n| cryptox::keccak256(n) == *h).map(Vec::as_slice),
    }
}

fn child_ref<'a>(item: &Rlp<'a>, raw: &'a [u8]) -> Result<Option<Next<'a>>, ()> {
    match item {
        Rlp::Bytes(b) if b.is_empty() => Ok(None),
        Rlp::Bytes(b) => h32(b).map(|h| Some(Next::Hash(h))).ok_or(()),
        Rlp::List(_) => {
            let enc = rlp::encode(item);
            let start = raw.windows(enc.len()).position(|w| w == enc.as_slice()).ok_or(())?;
            Ok(Some(Next::Inline(&raw[start..start + enc.len()])))
        }
    }
}

pub fn verify_proof(root: [u8; 32], key: &[u8], proof: &[Vec<u8>]) -> Result<Option<Vec<u8>>, ()> {
    let path = nibbles(key);
    let mut pos = 0usize;
    let mut next = Next::Hash(root);
    for _ in 0..=path.len() + 1 {
        let raw = node_of(&next, proof).ok_or(())?;
        let node = rlp::decode(raw).ok_or(())?;
        let items = node.list().ok_or(())?;
        match items.len() {
            17 => {
                if pos == path.len() {
                    let v = items[16].bytes().ok_or(())?;
                    return Ok(if v.is_empty() { None } else { Some(v.to_vec()) });
                }
                match child_ref(&items[usize::from(path[pos])], raw)? {
                    None => return Ok(None),
                    Some(n) => {
                        next = n;
                        pos += 1;
                    }
                }
            }
            2 => {
                let (p, leaf) = hex_prefix(items[0].bytes().ok_or(())?).ok_or(())?;
                let rest = &path[pos..];
                if leaf {
                    return Ok(if rest == p.as_slice() { Some(items[1].bytes().ok_or(())?.to_vec()) } else { None });
                }
                if !rest.starts_with(&p) {
                    return Ok(None);
                }
                pos += p.len();
                next = child_ref(&items[1], raw)?.ok_or(())?;
            }
            _ => return Err(()),
        }
    }
    Err(())
}

struct Tx {
    chain_id: u64,
    to: Option<[u8; 20]>,
    data: Vec<u8>,
    sender: [u8; 20],
    hash: [u8; 32],
}

fn scalar32(b: &[u8]) -> Option<[u8; 32]> {
    if b.len() > 32 || (b.len() > 1 && b[0] == 0) {
        return None;
    }
    let mut out = [0u8; 32];
    out[32 - b.len()..].copy_from_slice(b);
    Some(out)
}

fn sender_of(digest: &[u8; 32], r: &[u8; 32], s: &[u8; 32], parity: u8) -> Option<[u8; 20]> {
    if !cryptox::in_range(r) || !cryptox::in_range(s) || !cryptox::is_low_s(s) || parity > 1 {
        return None;
    }
    cryptox::recover_address(digest, r, s, parity)
}

fn tx(raw: &[u8]) -> Option<Tx> {
    let first = *raw.first()?;
    let hash = cryptox::keccak256(raw);
    if first >= 0xc0 {
        let l = rlp::decode(raw)?;
        let f = l.list()?;
        if f.len() != 9 {
            return None;
        }
        let v = f[6].uint()?;
        if v < 35 {
            return None;
        }
        let chain_id = (v - 35) / 2;
        let parity = ((v - 35) % 2) as u8;
        let cid = rlp::uint_bytes(chain_id);
        let unsigned = Rlp::List(vec![
            f[0].clone(), f[1].clone(), f[2].clone(), f[3].clone(), f[4].clone(), f[5].clone(),
            Rlp::Bytes(&cid), Rlp::Bytes(&[]), Rlp::Bytes(&[]),
        ]);
        let digest = cryptox::keccak256(&rlp::encode(&unsigned));
        let sender = sender_of(&digest, &scalar32(f[7].bytes()?)?, &scalar32(f[8].bytes()?)?, parity)?;
        return Some(Tx { chain_id, to: to_of(&f[3])?, data: f[5].bytes()?.to_vec(), sender, hash });
    }
    let (to_idx, len) = match first {
        0x01 => (4, 11),
        0x02 => (5, 12),
        0x03 => (5, 14),
        0x04 => (5, 13),
        _ => return None,
    };
    let l = rlp::decode(&raw[1..])?;
    let f = l.list()?;
    if f.len() != len {
        return None;
    }
    let unsigned = Rlp::List(f[..len - 3].to_vec());
    let mut pre = vec![first];
    pre.extend_from_slice(&rlp::encode(&unsigned));
    let digest = cryptox::keccak256(&pre);
    let parity = f[len - 3].uint()?;
    if parity > 1 {
        return None;
    }
    let sender = sender_of(&digest, &scalar32(f[len - 2].bytes()?)?, &scalar32(f[len - 1].bytes()?)?, parity as u8)?;
    Some(Tx { chain_id: f[0].uint()?, to: to_of(&f[to_idx])?, data: f[to_idx + 2].bytes()?.to_vec(), sender, hash })
}

fn to_of(item: &Rlp<'_>) -> Option<Option<[u8; 20]>> {
    let b = item.bytes()?;
    if b.is_empty() { Some(None) } else { h20(b).map(Some) }
}

struct Log {
    address: [u8; 20],
    topics: Vec<[u8; 32]>,
    data: Vec<u8>,
}

fn receipt_logs(raw: &[u8]) -> Option<Vec<Log>> {
    let body = if matches!(raw.first()?, 0x01..=0x04) { &raw[1..] } else { raw };
    let l = rlp::decode(body)?;
    let f = l.list()?;
    if f.len() != 4 {
        return None;
    }
    let status = f[0].bytes()?;
    if status.len() > 1 || status != [1u8] {
        return None;
    }
    f[3].list()?.iter().map(|lg| {
        let p = lg.list()?;
        if p.len() != 3 {
            return None;
        }
        Some(Log {
            address: h20(p[0].bytes()?)?,
            topics: p[1].list()?.iter().map(|t| t.bytes().and_then(h32)).collect::<Option<_>>()?,
            data: p[2].bytes()?.to_vec(),
        })
    }).collect()
}

#[cfg(not(feature = "ablate-k1-contained"))]
pub fn contained(data: &[u8], word: &[u8; 32]) -> bool {
    (0..data.len().saturating_sub(31)).filter(|o| o % 32 == 0 || o % 32 == 4).any(|o| &data[o..o + 32] == word)
}

#[cfg(feature = "ablate-k1-contained")]
pub fn contained(data: &[u8], word: &[u8; 32]) -> bool {
    data.windows(32).any(|w| w == word)
}

#[cfg(not(feature = "ablate-k1-anchor-form-carried"))]
pub fn carried_anchor(data: &[u8], hash: &[u8; 32]) -> Option<Vec<u8>> {
    let mut offset = [0u8; 32];
    offset[31] = 32;
    if data.len() < 64 || data[..32] != offset || data[32..56].iter().any(|b| *b != 0) {
        return None;
    }
    let len = usize::try_from(u64::from_be_bytes(data[56..64].try_into().ok()?)).ok()?;
    let padded = len.checked_add(31)? / 32 * 32;
    if data.len() != 64usize.checked_add(padded)? || data[64 + len..].iter().any(|b| *b != 0) {
        return None;
    }
    let bytes = &data[64..64 + len];
    (cryptox::sha256(bytes) == *hash).then(|| bytes.to_vec())
}

#[cfg(feature = "ablate-k1-anchor-form-carried")]
pub fn carried_anchor(data: &[u8], hash: &[u8; 32]) -> Option<Vec<u8>> {
    let _ = hash;
    Some(data.to_vec())
}

#[cfg(not(feature = "ablate-k1-emitter-proof"))]
fn emitter_proof(kit: &Value, root: [u8; 32], emitter: &[u8; 20]) -> Result<Option<[u8; 32]>, ()> {
    match hex_list(kit, "emitterProof")? {
        None => Ok(None),
        Some(proof) => account_code_hash(root, emitter, &proof).map(Some).ok_or(()),
    }
}

#[cfg(feature = "ablate-k1-emitter-proof")]
fn emitter_proof(kit: &Value, root: [u8; 32], emitter: &[u8; 20]) -> Result<Option<[u8; 32]>, ()> {
    let _ = (kit, root, emitter);
    Ok(None)
}

fn account_code_hash(root: [u8; 32], address: &[u8; 20], proof: &[Vec<u8>]) -> Option<[u8; 32]> {
    match verify_proof(root, &cryptox::keccak256(address), proof).ok()? {
        None => Some(cryptox::keccak256(b"")),
        Some(acc) => {
            let l = rlp::decode(&acc)?;
            let f = l.list()?;
            if f.len() != 4 {
                return None;
            }
            h32(f[3].bytes()?)
        }
    }
}

fn account_has_code(root: [u8; 32], sender: &[u8; 20], proof: &[Vec<u8>]) -> Option<bool> {
    account_code_hash(root, sender, proof).map(|h| h != cryptox::keccak256(b""))
}

fn hex_field(v: &Value, k: &str) -> Option<Vec<u8>> {
    let s = v.get(k)?.as_str()?;
    hexform::decode_digits(s.strip_prefix("0x")?.as_bytes())
}
fn hex_list(v: &Value, k: &str) -> Result<Option<Vec<Vec<u8>>>, ()> {
    match v.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Arr(a)) => a.iter().map(|x| hexform::decode_digits(x.as_str().ok_or(())?.strip_prefix("0x").ok_or(())?.as_bytes()).ok_or(())).collect::<Result<Vec<_>, ()>>().map(Some),
        Some(_) => Err(()),
    }
}
fn int_field(v: &Value, k: &str) -> Option<u64> {
    match v.get(k)? {
        Value::Int(n) => Some(*n),
        _ => None,
    }
}

pub fn judge(kit: &Value) -> Judgment {
    let Some(chain_id) = int_field(kit, "chainId") else { return Judgment::Nothing("chainId") };
    let Some(hash) = hex_field(kit, "hash").and_then(|b| h32(&b)) else { return Judgment::Nothing("hash") };
    let Some(head) = hex_field(kit, "header").as_deref().and_then(header) else { return Judgment::Nothing("header") };
    let parent = match (head.number, hex_field(kit, "parentHeader")) {
        (0, _) => None,
        (_, Some(raw)) => match header(&raw) {
            Some(p) if p.hash == head.parent_hash && p.number + 1 == head.number => Some(p),
            _ => return Judgment::Nothing("parent-header"),
        },
        (_, None) => return Judgment::Nothing("parent-header"),
    };
    let Some(index) = int_field(kit, "txIndex") else { return Judgment::Nothing("txIndex") };
    let key = rlp::encode(&Rlp::Bytes(&rlp::uint_bytes(index)));
    let Ok(Some(tx_proof)) = hex_list(kit, "txProof") else { return Judgment::Nothing("txProof") };
    let Ok(Some(rc_proof)) = hex_list(kit, "receiptProof") else { return Judgment::Nothing("receiptProof") };
    let Ok(Some(tx_raw)) = verify_proof(head.tx_root, &key, &tx_proof) else { return Judgment::Nothing("tx-inclusion") };
    let Ok(Some(rc_raw)) = verify_proof(head.receipts_root, &key, &rc_proof) else { return Judgment::Nothing("receipt-inclusion") };
    let Some(t) = tx(&tx_raw) else { return Judgment::Nothing("transaction") };
    if t.chain_id != chain_id {
        return Judgment::Nothing("chain");
    }
    let Some(logs) = receipt_logs(&rc_raw) else { return Judgment::Nothing("status") };
    let Some(emitter) = hex_field(kit, "emitter").and_then(|b| h20(&b)) else { return Judgment::Nothing("emitter") };
    if t.to.is_none() {
        return Judgment::Nothing("creation");
    }
    let topic0 = cryptox::keccak256(ANCHORED_CARRIED_SIGNATURE.as_bytes());
    let mut topic1 = [0u8; 32];
    topic1[12..].copy_from_slice(&t.sender);
    let hit = logs.iter().find(|lg| lg.address == emitter && lg.topics.len() == 3 && lg.topics[0] == topic0 && lg.topics[1] == topic1 && lg.topics[2] == hash);
    let anchored = hit.is_some() && contained(&t.data, &hash);
    let mut entry: Option<Vec<u8>> = None;
    if let (true, Some(lg), Some(named)) = (anchored, hit, hex_field(kit, "entry")) {
        match carried_anchor(&lg.data, &hash) {
            Some(bytes) if bytes == named => entry = Some(bytes),
            _ => return Judgment::Nothing("entry"),
        }
    }
    if !anchored {
        return Judgment::Nothing("not-an-anchor");
    }
    let verdict = codeless_verdict(&head, parent.as_ref(), &t.sender, kit);
    let Some(verdict) = verdict else { return Judgment::Nothing("account-proof") };
    let Ok(emitter_code_hash) = emitter_proof(kit, head.state_root, &emitter) else { return Judgment::Nothing("emitter-proof") };
    Judgment::Shows(Shown {
        chain_id,
        block_number: head.number,
        block_timestamp: head.timestamp,
        tx: t.hash,
        sender: t.sender,
        hash,
        verdict,
        block_hash: head.hash,
        parent_hash: parent.map(|p| p.hash).unwrap_or(head.parent_hash),
        entry,
        emitter_code_hash,
    })
}

#[cfg(not(feature = "ablate-k1-proof-kit"))]
fn codeless_verdict(head: &Header, parent: Option<&Header>, sender: &[u8; 20], kit: &Value) -> Option<&'static str> {
    let before = match parent {
        None => Some(false),
        Some(p) => match hex_list(kit, "accountProofBefore").ok()? {
            None => None,
            Some(proof) => Some(account_has_code(p.state_root, sender, &proof)?),
        },
    };
    let after = match hex_list(kit, "accountProofAfter").ok()? {
        None => None,
        Some(proof) => Some(account_has_code(head.state_root, sender, &proof)?),
    };
    Some(match (before, after) {
        (Some(false), Some(false)) => VERDICT_COUNTED,
        (Some(_), Some(_)) => VERDICT_VOID,
        _ => VERDICT_UNPROVEN,
    })
}

#[cfg(feature = "ablate-k1-proof-kit")]
fn codeless_verdict(head: &Header, parent: Option<&Header>, sender: &[u8; 20], kit: &Value) -> Option<&'static str> {
    let _ = (head, parent, sender, kit);
    Some(VERDICT_COUNTED)
}

pub fn judgment_value(j: &Judgment) -> Value {
    let s = |x: &str| Value::Str(x.to_string());
    match j {
        Judgment::Nothing(why) => Value::Obj(vec![("ok".into(), Value::Bool(false)), ("reason".into(), s(why))]),
        Judgment::Shows(k) => {
            let mut m = vec![
            ("ok".into(), Value::Bool(true)),
            ("chainId".into(), Value::Int(k.chain_id)),
            ("blockNumber".into(), Value::Int(k.block_number)),
            ("blockTimestamp".into(), Value::Int(k.block_timestamp)),
            ("tx".into(), s(&hexform::encode(&k.tx))),
            ("sender".into(), s(&hexform::encode(&k.sender))),
            ("hash".into(), s(&hexform::encode(&k.hash))),
            ("verdict".into(), s(k.verdict)),
            ("blockHash".into(), s(&hexform::encode(&k.block_hash))),
            ("parentHash".into(), s(&hexform::encode(&k.parent_hash))),
            ];
            if let Some(e) = &k.entry {
                m.push(("entry".into(), s(&hexform::encode(e))));
            }
            if let Some(h) = &k.emitter_code_hash {
                m.push(("emitterCodeHash".into(), s(&hexform::encode(h))));
            }
            Value::Obj(m)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cryptox::Privkey;
    use crate::json;

    enum Node {
        Empty,
        Leaf(Vec<u8>, Vec<u8>),
        Ext(Vec<u8>, Box<Node>),
        Branch(Vec<Node>, Option<Vec<u8>>),
    }

    fn branch() -> Node {
        Node::Branch((0..16).map(|_| Node::Empty).collect(), None)
    }

    fn insert(node: Node, path: &[u8], value: Vec<u8>) -> Node {
        match node {
            Node::Empty => Node::Leaf(path.to_vec(), value),
            Node::Leaf(p, v) => {
                if p == path {
                    return Node::Leaf(p, value);
                }
                let common = p.iter().zip(path).take_while(|(a, b)| a == b).count();
                let mut b = branch();
                b = insert(b, &p[common..], v);
                b = insert(b, &path[common..], value);
                if common == 0 { b } else { Node::Ext(p[..common].to_vec(), Box::new(b)) }
            }
            Node::Ext(p, child) => {
                let common = p.iter().zip(path).take_while(|(a, b)| a == b).count();
                if common == p.len() {
                    return Node::Ext(p, Box::new(insert(*child, &path[common..], value)));
                }
                let mut b = branch();
                let rest = p[common..].to_vec();
                let sub = if rest.len() == 1 { *child } else { Node::Ext(rest[1..].to_vec(), child) };
                if let Node::Branch(ref mut kids, _) = b {
                    kids[usize::from(rest[0])] = sub;
                }
                b = insert(b, &path[common..], value);
                if common == 0 { b } else { Node::Ext(p[..common].to_vec(), Box::new(b)) }
            }
            Node::Branch(mut kids, v) => {
                if path.is_empty() {
                    return Node::Branch(kids, Some(value));
                }
                let i = usize::from(path[0]);
                let old = std::mem::replace(&mut kids[i], Node::Empty);
                kids[i] = insert(old, &path[1..], value);
                Node::Branch(kids, v)
            }
        }
    }

    fn hp(path: &[u8], leaf: bool) -> Vec<u8> {
        let flag = if leaf { 2 } else { 0 } + (path.len() % 2) as u8;
        let mut out = Vec::new();
        let mut it = path.iter();
        if path.len() % 2 == 1 {
            out.push((flag << 4) | it.next().unwrap());
        } else {
            out.push(flag << 4);
        }
        let rest: Vec<u8> = it.copied().collect();
        for pair in rest.chunks(2) {
            out.push((pair[0] << 4) | pair[1]);
        }
        out
    }

    fn list(items: Vec<Vec<u8>>) -> Vec<u8> {
        let decoded: Vec<Rlp<'_>> = items.iter().map(|x| rlp::decode(x).unwrap()).collect();
        rlp::encode(&Rlp::List(decoded))
    }
    fn bstr(b: &[u8]) -> Vec<u8> {
        rlp::encode(&Rlp::Bytes(b))
    }

    fn enc(node: &Node, proof: &mut Vec<Vec<u8>>) -> Vec<u8> {
        let raw = match node {
            Node::Empty => bstr(&[]),
            Node::Leaf(p, v) => list(vec![bstr(&hp(p, true)), bstr(v)]),
            Node::Ext(p, c) => list(vec![bstr(&hp(p, false)), child(c, proof)]),
            Node::Branch(kids, v) => {
                let mut items: Vec<Vec<u8>> = kids.iter().map(|k| child(k, proof)).collect();
                items.push(bstr(v.as_deref().unwrap_or(&[])));
                list(items)
            }
        };
        raw
    }
    fn child(node: &Node, proof: &mut Vec<Vec<u8>>) -> Vec<u8> {
        if matches!(node, Node::Empty) {
            return bstr(&[]);
        }
        let raw = enc(node, proof);
        if raw.len() >= 32 {
            proof.push(raw.clone());
            bstr(&cryptox::keccak256(&raw))
        } else {
            raw
        }
    }
    fn trie(pairs: &[(Vec<u8>, Vec<u8>)]) -> ([u8; 32], Vec<Vec<u8>>) {
        let mut root = Node::Empty;
        for (k, v) in pairs {
            root = insert(root, &nibbles(k), v.clone());
        }
        let mut proof = Vec::new();
        let raw = enc(&root, &mut proof);
        proof.push(raw.clone());
        (cryptox::keccak256(&raw), proof)
    }

    fn u(n: u64) -> Vec<u8> {
        bstr(&rlp::uint_bytes(n))
    }
    fn strip(b: &[u8; 32]) -> Vec<u8> {
        rlp::uint_bytes_of(b)
    }

    fn header_raw(parent: [u8; 32], number: u64, ts: u64, state: [u8; 32], txs: [u8; 32], rcs: [u8; 32]) -> Vec<u8> {
        list(vec![
            bstr(&parent), bstr(&[0u8; 32]), bstr(&[0u8; 20]), bstr(&state), bstr(&txs), bstr(&rcs), bstr(&[0u8; 256]),
            u(0), u(number), u(30_000_000), u(50_000), u(ts), bstr(b""), bstr(&[0u8; 32]), bstr(&[0u8; 8]), u(7),
        ])
    }

    struct Chain {
        header: Vec<u8>,
        parent: Vec<u8>,
        tx_proof: Vec<Vec<u8>>,
        rc_proof: Vec<Vec<u8>>,
        before: Vec<Vec<u8>>,
        after: Vec<Vec<u8>>,
        registry: [u8; 20],
        hash: [u8; 32],
        sender: [u8; 20],
        entry: Vec<u8>,
    }

    fn abi_bytes(b: &[u8]) -> Vec<u8> {
        let mut out = vec![0u8; 32];
        out[31] = 32;
        let mut len = [0u8; 32];
        len[24..].copy_from_slice(&(b.len() as u64).to_be_bytes());
        out.extend_from_slice(&len);
        out.extend_from_slice(b);
        out.extend(std::iter::repeat_n(0u8, (32 - b.len() % 32) % 32));
        out
    }

    const CHAIN_ID: u64 = 7;

    const TWO_TOPIC_SIGNATURE: &str = "Anchored(address,bytes32)";

    fn build(code_after: bool) -> Chain {
        let mut kb = [0u8; 32];
        kb[31] = 1;
        let key = Privkey::from_bytes(&kb).unwrap();
        let sender = key.address();
        let hash = cryptox::sha256(b"entry");
        let registry = [0xabu8; 20];
        let unsigned0 = list(vec![u(0), u(1), u(21_000), bstr(&sender), u(0), bstr(&hash), u(CHAIN_ID), bstr(b""), bstr(b"")]);
        let sig0 = key.sign(&cryptox::keccak256(&unsigned0));
        let v0 = CHAIN_ID * 2 + 35 + u64::from(sig0.v - 27);
        let tx0 = list(vec![u(0), u(1), u(21_000), bstr(&sender), u(0), bstr(&hash), u(v0), bstr(&strip(&sig0.r)), bstr(&strip(&sig0.s))]);
        let type2 = |nonce: u64, data: Vec<u8>| -> Vec<u8> {
            let fields = vec![u(CHAIN_ID), u(nonce), u(1), u(2), u(100_000), bstr(&registry), u(0), bstr(&data), list(vec![])];
            let mut pre = vec![0x02];
            pre.extend_from_slice(&list(fields.clone()));
            let sig = key.sign(&cryptox::keccak256(&pre));
            let mut all = fields;
            all.extend([u(u64::from(sig.v - 27)), bstr(&strip(&sig.r)), bstr(&strip(&sig.s))]);
            let mut tx = vec![0x02];
            tx.extend_from_slice(&list(all));
            tx
        };
        let call = |selector: [u8; 4], tail: &[u8]| -> Vec<u8> {
            let mut data = selector.to_vec();
            data.extend_from_slice(&hash);
            data.extend_from_slice(tail);
            data
        };
        let entry = b"entry".to_vec();
        let tx1 = type2(1, call([0x11, 0x22, 0x33, 0x44], &[]));
        let tx2 = type2(2, call([0x55, 0x66, 0x77, 0x88], &abi_bytes(&entry)));
        let tx3 = type2(3, call([0x55, 0x66, 0x77, 0x88], b"not-an-abi-bytes-value"));
        let tx4 = type2(4, call([0x11, 0x22, 0x33, 0x44], &[]));
        let rc0 = list(vec![u(1), u(21_000), bstr(&[0u8; 256]), list(vec![])]);
        let topic0 = cryptox::keccak256(TWO_TOPIC_SIGNATURE.as_bytes());
        let carried0 = cryptox::keccak256(ANCHORED_CARRIED_SIGNATURE.as_bytes());
        let mut topic1 = [0u8; 32];
        topic1[12..].copy_from_slice(&sender);
        let anchored_log = |t0: &[u8; 32], data: &[u8]| list(vec![bstr(&registry), list(vec![bstr(t0), bstr(&topic1), bstr(&hash)]), bstr(data)]);
        let receipt2 = |log: Vec<u8>| {
            let mut rc = vec![0x02];
            rc.extend_from_slice(&list(vec![u(1), u(50_000), bstr(&[0u8; 256]), list(vec![log])]));
            rc
        };
        let rc1 = receipt2(anchored_log(&topic0, b""));
        let rc2 = receipt2(anchored_log(&carried0, &abi_bytes(&entry)));
        let rc3 = receipt2(anchored_log(&carried0, b"not-an-abi-bytes-value"));
        let rc4 = receipt2(anchored_log(&topic0, &[0u8; 32]));
        let txs = vec![(bstr(&[]), tx0), (vec![0x01], tx1), (vec![0x02], tx2), (vec![0x03], tx3), (vec![0x04], tx4)];
        let rcs = vec![(bstr(&[]), rc0), (vec![0x01], rc1), (vec![0x02], rc2), (vec![0x03], rc3), (vec![0x04], rc4)];
        let (tx_root, tx_proof) = trie(&txs);
        let (rc_root, rc_proof) = trie(&rcs);
        let empty_root = cryptox::keccak256(&bstr(&[]));
        let account = |code: bool| list(vec![u(1), u(1_000_000), bstr(&empty_root), bstr(&if code { cryptox::keccak256(b"code") } else { cryptox::keccak256(b"") })]);
        let other = cryptox::keccak256(b"someone-else");
        let (state_before, before) = trie(&[(cryptox::keccak256(&sender).to_vec(), account(false)), (other.to_vec(), account(true))]);
        let (state_after, after) = trie(&[(cryptox::keccak256(&sender).to_vec(), account(code_after)), (other.to_vec(), account(true)), (cryptox::keccak256(&registry).to_vec(), account(true))]);
        let parent = header_raw([0x55u8; 32], 9, 1000, state_before, empty_root, empty_root);
        let header = header_raw(cryptox::keccak256(&parent), 10, 1010, state_after, tx_root, rc_root);
        Chain { header, parent, tx_proof, rc_proof, before, after, registry, hash, sender, entry }
    }

    fn hexs(b: &[u8]) -> Value {
        Value::Str(hexform::encode(b))
    }
    fn hexl(l: &[Vec<u8>]) -> Value {
        Value::Arr(l.iter().map(|x| hexs(x)).collect())
    }

    fn kit(c: &Chain, index: u64, hash: &[u8; 32], with_before: bool, parent_ok: bool) -> Value {
        let mut m: Vec<(String, Value)> = vec![
            ("chainId".into(), Value::Int(CHAIN_ID)),
            ("hash".into(), hexs(hash)),
            ("emitter".into(), hexs(&c.registry)),
            ("header".into(), hexs(&c.header)),
            ("txIndex".into(), Value::Int(index)),
            ("txProof".into(), hexl(&c.tx_proof)),
            ("receiptProof".into(), hexl(&c.rc_proof)),
            ("accountProofAfter".into(), hexl(&c.after)),
        ];
        let mut parent = c.parent.clone();
        if !parent_ok {
            parent[100] ^= 1;
        }
        m.push(("parentHeader".into(), hexs(&parent)));
        if with_before {
            m.push(("accountProofBefore".into(), hexl(&c.before)));
        }
        Value::Obj(m)
    }

    fn naming(k: &Value, bytes: &[u8]) -> Value {
        let mut m: Vec<(String, Value)> = k.as_obj().unwrap().to_vec();
        m.push(("entry".to_string(), hexs(bytes)));
        Value::Obj(m)
    }

    fn entry_of(k: &Value) -> Option<Vec<u8>> {
        match judge(k) {
            Judgment::Shows(s) => s.entry,
            Judgment::Nothing(_) => None,
        }
    }

    fn verdict_of(k: &Value) -> Result<&'static str, &'static str> {
        match judge(k) {
            Judgment::Shows(s) => Ok(s.verdict),
            Judgment::Nothing(why) => Err(why),
        }
    }

    #[test]
    fn kits() {
        let clean = build(false);
        let coded = build(true);
        let counted = kit(&clean, 2, &clean.hash, true, true);
        let named = naming(&counted, &clean.entry);
        let void = kit(&coded, 2, &coded.hash, true, true);
        let unproven = kit(&clean, 2, &clean.hash, false, true);
        let wrong_hash = kit(&clean, 2, &cryptox::sha256(b"other"), true, true);
        let bad_parent = kit(&clean, 2, &clean.hash, true, false);
        assert_eq!(verdict_of(&counted), Ok(VERDICT_COUNTED), "§9.1 的那一形是锚");
        assert_eq!(entry_of(&counted), None, "不点名字节的包只立锚,不携带字节");
        assert_eq!(verdict_of(&named), Ok(VERDICT_COUNTED));
        assert_eq!(entry_of(&named), Some(clean.entry.clone()), "点名的字节经解码与 sha256 立住");
        assert_eq!(verdict_of(&void), Ok(VERDICT_VOID), "锚块末发送者带码");
        assert_eq!(verdict_of(&unproven), Ok(VERDICT_UNPROVEN), "前一块的边界没问");
        assert_eq!(verdict_of(&wrong_hash), Err("not-an-anchor"));
        assert_eq!(verdict_of(&bad_parent), Err("parent-header"));
        assert_eq!(verdict_of(&kit(&clean, 0, &clean.hash, true, true)), Err("not-an-anchor"), "无日志的交易不是锚");
        assert_eq!(verdict_of(&kit(&clean, 1, &clean.hash, true, true)), Err("not-an-anchor"), "两 topic 签名的日志不是锚");
        assert_eq!(verdict_of(&kit(&clean, 4, &clean.hash, true, true)), Err("not-an-anchor"));
        let mut with_form = named.as_obj().unwrap().to_vec();
        with_form.push(("form".into(), Value::Str("bare".into())));
        assert_eq!(verdict_of(&Value::Obj(with_form)), Ok(VERDICT_COUNTED));
        let mut malformed = void.clone();
        if let Value::Obj(m) = &mut malformed {
            for (k, v) in m.iter_mut() {
                if k == "accountProofBefore" {
                    *v = Value::Arr(vec![Value::Str("0xZZ".into())]);
                }
            }
        }
        assert_eq!(verdict_of(&malformed), Err("account-proof"));
        let code_hash_of = |k: &Value| match judge(k) {
            Judgment::Shows(s) => Ok(s.emitter_code_hash),
            Judgment::Nothing(why) => Err(why),
        };
        let with_emitter = |k: &Value, proof: Value| {
            let mut m = k.as_obj().unwrap().to_vec();
            m.push(("emitterProof".into(), proof));
            Value::Obj(m)
        };
        assert_eq!(code_hash_of(&named), Ok(None), "不带发出者账户证明即不答码哈希");
        let classed = with_emitter(&named, hexl(&clean.after));
        assert_eq!(code_hash_of(&classed), Ok(Some(cryptox::keccak256(b"code"))), "发出者账户证明立住其码哈希");
        assert_eq!(judgment_value(&judge(&classed)).get("emitterCodeHash").and_then(Value::as_str), Some(hexform::encode(&cryptox::keccak256(b"code")).as_str()));
        assert_eq!(code_hash_of(&with_emitter(&named, hexl(&clean.before))), Err("emitter-proof"), "证明对不上锚块的状态根即什么也不立");
        assert_eq!(code_hash_of(&with_emitter(&named, Value::Str("0x00".into()))), Err("emitter-proof"), "形不合的证明不是没问");
        if let Judgment::Shows(s) = judge(&named) {
            assert_eq!(s.sender, clean.sender);
            assert_eq!(s.block_number, 10);
            assert_eq!(s.block_timestamp, 1010);
            assert_eq!(s.chain_id, CHAIN_ID);
        }
        let unframed = kit(&clean, 3, &clean.hash, true, true);
        let unframed_named = naming(&unframed, &clean.entry);
        let other_bytes = naming(&counted, b"other");
        assert_eq!(verdict_of(&unframed_named), Err("entry"), "data 不是一个 bytes 值的编码:立锚而不携带字节");
        assert_eq!(verdict_of(&unframed), Ok(VERDICT_COUNTED), "同一笔,不点名字节即只立锚");
        assert_eq!(verdict_of(&other_bytes), Err("entry"), "点名的字节不是 data 里那一份");
        if let Ok(dir) = std::env::var("K1_KIT_FIXTURE_OUT") {
            for (name, k) in [
                ("kit-void", &void),
                ("kit-unproven", &unproven),
                ("kit-nothing", &wrong_hash),
                ("kit-malformed-proof", &malformed),
                ("kit-carried-counted", &named),
                ("kit-carried-no-bytes", &counted),
                ("kit-carried-data-unframed", &unframed_named),
                ("kit-carried-data-unframed-no-bytes", &unframed),
                ("kit-no-log-not-anchor", &kit(&clean, 0, &clean.hash, true, true)),
                ("kit-two-topic-log-not-anchor", &kit(&clean, 1, &clean.hash, true, true)),
            ] {
                std::fs::write(format!("{dir}/{name}.json"), json::canonical(k).unwrap()).unwrap();
            }
        }
        let framed = abi_bytes(&clean.entry);
        assert_eq!(carried_anchor(&framed, &clean.hash), Some(clean.entry.clone()));
        let mut bad_offset = framed.clone();
        bad_offset[31] = 33;
        assert_eq!(carried_anchor(&bad_offset, &clean.hash), None, "偏移字非 32");
        let mut bad_len = framed.clone();
        bad_len[63] += 1;
        assert_eq!(carried_anchor(&bad_len, &clean.hash), None, "长度字与字节不符");
        let mut bad_pad = framed.clone();
        *bad_pad.last_mut().unwrap() = 1;
        assert_eq!(carried_anchor(&bad_pad, &clean.hash), None, "补零非零");
        let mut long = framed.clone();
        long.push(0);
        assert_eq!(carried_anchor(&long, &clean.hash), None, "尾多一字节");
        assert_eq!(carried_anchor(&framed, &cryptox::sha256(b"other")), None, "sha256 不等于 topic 2");
        let empty = abi_bytes(b"");
        assert_eq!(carried_anchor(&empty, &cryptox::sha256(b"")), Some(Vec::new()), "恰空字节串");
    }

    #[test]
    fn proof_walls() {
        let (root, proof) = trie(&[(b"abc".to_vec(), b"v1".to_vec()), (b"abd".to_vec(), b"v2".to_vec()), (b"xyz".to_vec(), vec![9u8; 40])]);
        assert_eq!(verify_proof(root, b"abc", &proof), Ok(Some(b"v1".to_vec())));
        assert_eq!(verify_proof(root, b"xyz", &proof), Ok(Some(vec![9u8; 40])));
        assert_eq!(verify_proof(root, b"abe", &proof), Ok(None), "排除证明");
        assert_eq!(verify_proof(root, b"q", &proof), Ok(None));
        assert_eq!(verify_proof([1u8; 32], b"abc", &proof), Err(()), "根不对");
        let mut tampered = proof.clone();
        tampered.iter_mut().for_each(|n| n.push(0));
        assert_eq!(verify_proof(root, b"abc", &tampered), Err(()));
    }
}
