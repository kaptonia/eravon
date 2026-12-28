use std::collections::BTreeMap;
use zikaron_core::json::{self, Value};
use zikaron_core::tokens::Domain as Domain1;
use zikaron_core::v2::tokens::Domain as Domain2;
use zikaron_core::{cryptox, entry, hexfmt, v2};

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % sides
    }
    fn in_a_hundred(&mut self, n: u64) -> bool {
        self.roll(100) < n
    }
}

fn key(n: u64) -> [u8; 32] {
    let mut k = [0u8; 32];
    k[31] = n as u8;
    k
}

fn address(n: u64) -> String {
    hexfmt::encode(&cryptox::address_of_privkey(&key(n)).expect("a key"))
}

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn obj(ms: Vec<(&str, Value)>) -> Value {
    Value::Obj(ms.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn hash(n: u64) -> String {
    format!("0x{:064x}", 0xfeed_0000 + n)
}

#[derive(Clone)]
struct Made {
    bytes: Vec<u8>,
    id: String,
    seq: u64,
}

fn made(two: bool, author: u64, kind: &str, seq: u64, prev: Option<&str>, body: Value) -> Made {
    let six = obj(vec![("spec", s(if two { "zikaron/2" } else { "zikaron/1" })), ("entryType", s(kind)), ("author", s(&address(author))), ("seq", Value::Int(seq)), ("prev", prev.map(s).unwrap_or(Value::Null)), ("body", body)]);
    let domain = if two { Domain2::Entry.as_str() } else { Domain1::Entry.as_str() };
    let (_, digest) = entry::presig_and_digest(&json::canon_bytes(&six), domain);
    let (r, sg, v) = cryptox::sign_digest(&key(author), &digest).expect("signed");
    let sig = [&r[..], &sg[..], &[v]].concat();
    let Value::Obj(mut ms) = six else { unreachable!() };
    ms.push(("sig".to_string(), s(&hexfmt::encode(&sig))));
    let bytes = json::canon_bytes(&Value::Obj(ms));
    let id = hexfmt::encode(&entry::entry_id(&bytes));
    Made { bytes, id, seq }
}

fn body(two: bool, kind: &str, d: &mut Dice, held: &[Made], to: u64) -> Value {
    let some = |d: &mut Dice| held[d.roll(held.len() as u64) as usize].id.clone();
    match kind {
        "history" => obj(vec![("content", s(&hash(d.roll(9)))), ("mode", obj(vec![("mark", s("hand")), ("toolchain", s(&hash(1)))]))]),
        "grant" => obj(vec![("grantee", s(&address(to))), ("work", s(&hash(2))), ("terms", s(&hash(3)))]),
        "revocation" => obj(vec![("grant", s(&some(d)))]),
        "succession" => obj(vec![("to", s(&address(to))), ("kind", s(if two { "keyrotation" } else { "migration" })), ("effective", Value::Int(d.roll(300))), ("statement_md", s(""))]),
        "migration" => obj(vec![("spec", s("zikaron/3")), ("statement_md", s(""))]),
        "retraction" => obj(vec![("subject", s(&some(d)))]),
        "other-kind" => obj(vec![("any", Value::Int(1))]),
        _ => obj(vec![("note_md", s(&format!("note {}", d.roll(1000))))]),
    }
}

fn case(n: u64) -> Value {
    let d = &mut Dice(0x9e37_79b9_7f4a_7c15 ^ (n + 1).wrapping_mul(0x2545_f491_4f6c_dd1d));
    let mut all: Vec<Made> = Vec::new();
    let mut holder = 1;
    let two_from = if d.in_a_hundred(45) { 2 + d.roll(9) as usize } else { 0 };
    let total = two_from + 2 + d.roll(9) as usize;
    for i in 0..total {
        let two = i >= two_from;
        if i == 0 || i == two_from {
            let mut b = vec![("statement_md", s("a ledger"))];
            if i > 0 {
                let from = if d.in_a_hundred(85) { all[i - 1].id.clone() } else { hash(7) };
                b.push(("continues", obj(vec![("root", s(&address(1))), ("entry_id", s(&from))])));
            }
            all.push(made(two, holder, "genesis", 0, None, obj(b)));
            continue;
        }
        let first = if two { two_from } else { 0 };
        let prev = if d.in_a_hundred(if two { 74 } else { 45 }) { all[i - 1].clone() } else { all[first + d.roll((i - first) as u64) as usize].clone() };
        let author = if d.in_a_hundred(82) { holder } else { 1 + d.roll(5) };
        let to = 1 + d.roll(5);
        let last_of_one = !two && i + 1 == two_from;
        let kinds = ["annotation", "annotation", "history", "history", "grant", "revocation", "succession", "succession", "retraction", "migration", "other-kind"];
        let kind = if last_of_one { "succession" } else { kinds[d.roll(kinds.len() as u64) as usize] };
        let kind = if !two && matches!(kind, "retraction" | "migration" | "other-kind") { "history" } else { kind };
        let to = if last_of_one { holder } else { to };
        let b = body(two, kind, d, &all, to);
        let at = if d.in_a_hundred(4) { hash(5) } else { prev.id.clone() };
        let seq = if d.in_a_hundred(4) { d.roll(6) } else { prev.seq + 1 };
        all.push(made(two, author, kind, seq, Some(&at), b));
        if kind == "succession" && two && d.in_a_hundred(80) {
            holder = to;
        }
    }
    let mut pile: Vec<Value> = Vec::new();
    for m in &all {
        if d.in_a_hundred(7) {
            continue;
        }
        let mut bytes = m.bytes.clone();
        if d.in_a_hundred(4) {
            let at = bytes.len() - 20;
            bytes[at] = if bytes[at] == b'0' { b'1' } else { b'0' };
        }
        for _ in 0..1 + usize::from(d.in_a_hundred(10)) {
            pile.insert(d.roll(pile.len() as u64 + 1) as usize, s(&hexfmt::encode(&bytes)));
        }
    }
    let mut anchors: Vec<Value> = Vec::new();
    for i in 0..all.len() * 2 {
        if d.in_a_hundred(35) {
            continue;
        }
        let which = if i < all.len() { i } else { d.roll(all.len() as u64) as usize };
        let about = if d.in_a_hundred(5) { hash(9) } else { all[which].id.clone() };
        let block = 1 + if d.in_a_hundred(60) { which as u64 * 2 } else { d.roll(40) };
        let verdict = ["counted", "counted", "counted", "counted", "counted", "counted", "UNPROVEN", "VOID"][d.roll(8) as usize];
        anchors.push(obj(vec![
            ("chainId", Value::Int(1)),
            ("blockNumber", Value::Int(block)),
            ("blockTimestamp", Value::Int(100 + block / 3)),
            ("tx", s(&hash(if d.in_a_hundred(90) { 100 + i as u64 } else { 100 }))),
            ("sender", s(&address(if d.in_a_hundred(75) { holder.min(1 + d.roll(3)) } else { 1 + d.roll(6) }))),
            ("hash", s(&about)),
            ("verdict", s(verdict)),
        ]));
    }
    let mut senders: Vec<String> = (1..=6).filter(|_| d.in_a_hundred(92)).map(address).collect();
    senders.sort();
    let window = |from: u64, to: u64| {
        obj(vec![("chainId", Value::Int(1)), ("fromBlock", Value::Int(from)), ("toBlock", Value::Int(to)), ("registries", Value::Arr(vec![s(&format!("0x{}", "11".repeat(20)))])), ("senders", Value::Arr(senders.iter().map(|x| s(x)).collect()))])
    };
    let chains = if d.in_a_hundred(3) { vec![window(0, 9), window(5, 1000)] } else { vec![window(0, 1000)] };
    obj(vec![("root", s(&address(1))), ("pile", Value::Arr(pile)), ("anchors", Value::Arr(anchors)), ("basis", obj(vec![("chains", Value::Arr(chains))]))])
}

pub fn answers() -> Vec<String> {
    (0..600)
        .map(|n| {
            let asked = json::canon_bytes(&case(n));
            let read = json::parse_tests_1_3(&asked).expect("read back");
            let report = v2::audit::audit(&read);
            let digest = hexfmt::encode(&cryptox::sha256(&json::canon_bytes(&report)));
            let member = |k: &str| report.member(k).and_then(|v| v.as_arr()).map_or(0, |a| a.len());
            let label = report.member("label").and_then(|v| v.as_str()).unwrap_or("-");
            format!("{n} {label} {} {} {} {}", member("findings"), member("retired"), member("discarded"), &digest[2..34])
        })
        .collect()
}

const OF_THE_CORE_BEFORE: &str = include_str!("fixtures/core-answers-c07358e1.txt");

#[test]
fn the_same_records_are_judged_word_for_word_as_by_the_core_before() {
    let now = answers();
    let before: Vec<&str> = OF_THE_CORE_BEFORE.lines().collect();
    assert_eq!(now.len(), before.len());
    let apart: Vec<(&str, &str)> = before.iter().zip(&now).filter(|(b, n)| *b != n).map(|(b, n)| (*b, n.as_str())).collect();
    assert!(apart.is_empty(), "victim: whoever checks a chain of records and is told another verdict than before the core was replaced: {} of {}: {:#?}", apart.len(), before.len(), &apart[..apart.len().min(5)]);
    let mut labels: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut retired, mut found) = (0, 0);
    for l in &before {
        let cells: Vec<&str> = l.split(' ').collect();
        *labels.entry(cells[1]).or_default() += 1;
        found += usize::from(cells[2] != "0");
        retired += usize::from(cells[3] != "0");
    }
    assert!(labels.len() >= 4 && labels.values().all(|n| *n >= 5) && retired >= 50 && found >= 100, "the records reach broken chains, replays and entries signed past a key's retirement: {labels:?}, {retired} with retired entries, {found} with findings");
}
