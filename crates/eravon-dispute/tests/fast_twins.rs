use eravon_galeed::audit::{Record, Verdict};
use eravon_galeed::Value;
use eravon_scan::fast::Fast;
use eravon_scan::ledger::{self, Ledger, Untested};
use galeed::cryptox::{self, Privkey};
use galeed::hexform;
use galeed::json;

const INSTANCE: &str = "0x00000000000000000000000000000000000000c7";
const REGISTRY: &str = "0x00000000000000000000000000000000000000aa";

fn key(n: u8) -> Privkey {
    let mut k = [0u8; 32];
    k[31] = n;
    Privkey::from_bytes(&k).expect("a key")
}

fn addr(k: &Privkey) -> String {
    hexform::encode(&k.address())
}

fn entry(k: &Privkey, seq: u64, prev: Option<&str>, entry_type: &str, body: &str) -> Vec<u8> {
    let mut six = vec![
        ("body".to_string(), json::read(body.as_bytes()).expect("a body")),
        ("entryType".to_string(), json::Value::Str(entry_type.into())),
        ("judge".to_string(), json::Value::Str(addr(k))),
        ("prev".to_string(), prev.map_or(json::Value::Null, |p| json::Value::Str(p.into()))),
        ("seq".to_string(), json::Value::Int(seq)),
        ("spec".to_string(), json::Value::Str(galeed::LAW.into())),
    ];
    let signed = galeed::sign::sign_as(k, &json::canonical(&json::Value::Obj(six.clone())).expect("canonical"), galeed::literals::SEAT_JUDGE, galeed::LAW).expect("signed");
    six.push(("sig".to_string(), json::Value::Str(hexform::encode(&signed.sig))));
    json::canonical(&json::Value::Obj(six)).expect("canonical")
}

fn id(b: &[u8]) -> String {
    hexform::encode(&cryptox::sha256(b))
}

#[derive(Clone)]
struct Anchor {
    record: Record,
    emitter: String,
}

fn rec(n: u64, salt: u64, sender: &str, verdict: Verdict, bytes: &[u8], emitter: &str) -> Anchor {
    Anchor { record: Record { chain_id: 1, block_number: n, block_timestamp: n, tx: format!("0x{n:032x}{salt:032x}"), sender: sender.into(), hash: id(bytes), verdict, entry: Some(bytes.to_vec()) }, emitter: emitter.into() }
}

fn rec_hash(n: u64, salt: u64, sender: &str, hash: &str) -> Anchor {
    let mut a = rec(n, salt, sender, Verdict::Counted, b"", REGISTRY);
    a.record.entry = None;
    a.record.hash = hash.into();
    a
}

struct Book {
    root: String,
    basis: Value,
    anchors: Vec<Anchor>,
}

fn book(root: &str, anchors: Vec<Anchor>, senders: &[String]) -> Book {
    let mut s: Vec<String> = senders.to_vec();
    s.sort();
    s.dedup();
    let list = s.iter().map(|a| format!("\"{a}\"")).collect::<Vec<_>>().join(",");
    let basis = json::read_open(format!(r#"{{"chains":[{{"chainId":1,"fromBlock":0,"toBlock":200,"registries":["{REGISTRY}"],"senders":[{list}]}}]}}"#).as_bytes()).expect("a basis");
    Book { root: root.into(), basis, anchors }
}

fn seen(a: &Anchor) -> Untested {
    let r = &a.record;
    Untested { chain_id: r.chain_id, block_number: r.block_number, block_hash: format!("0x{:064x}", r.block_number), tx: r.tx.clone(), log_index: 0, emitter: a.emitter.clone(), sender: r.sender.clone(), hash: r.hash.clone(), bytes: r.entry.clone() }
}

fn ledger_of(b: &Book, tested: &[Anchor], left: Vec<Untested>) -> Ledger {
    let mut l = ledger::audited(&b.root, b.basis.clone(), Vec::new(), tested.iter().map(|a| a.record.clone()).collect(), Vec::new());
    l.emitters = tested.iter().map(|a| (a.record.tx.clone(), a.emitter.clone())).collect();
    l.untested = left;
    l
}

fn whole(b: &Book) -> Fast {
    Fast::Read(ledger_of(b, &b.anchors, Vec::new()))
}

fn fast(b: &Book, wants: &dyn Fn(&Untested) -> bool) -> (Fast, usize) {
    let mut most = 0;
    let f = eravon_scan::fast::settle(
        &mut |pick| {
            let (tested, left): (Vec<Anchor>, Vec<Anchor>) = b.anchors.iter().cloned().partition(|a| pick(&seen(a)));
            most = most.max(tested.len());
            Ok(ledger_of(b, &tested, left.iter().map(seen).collect()))
        },
        wants,
    )
    .expect("read");
    (f, most)
}

fn gate(f: &Fast, judge: &str, want: &str) -> String {
    let s = eravon_cands::judge::LedgerState::of(f, judge, want);
    format!("lineage={} found={} discarded={} broken={} gate={:?}", s.in_lineage, s.amanah_found, s.amanah_discarded, s.broken, s.gate(judge, want).map_err(|e| e.0))
}

fn detail(f: &Fast) -> String {
    let mut lineage: Vec<String> = f.ledger().lineage.iter().cloned().collect();
    lineage.sort();
    let rows: Vec<String> = eravon_cands::judge::record_rows(f.ledger()).iter().map(|r| format!("{}:{}", r.record.tx, r.record.label)).collect();
    format!("lineage={lineage:?} rows={rows:?}")
}

fn dispute(f: &Fast, judge: &str) -> String {
    let rows = eravon_dispute::entries::rows_of(&[(judge.to_string(), f.ledger().clone())], INSTANCE, 0, &[judge.to_string()], false);
    let mut out: Vec<String> = rows.iter().map(|(v, _)| format!("{}:{}:{}", v.word, if v.red.is_some() { "not" } else if v.undecided.is_some() { "undecided" } else { "counts" }, v.signer)).collect();
    out.sort();
    out.join(",")
}

fn twins(scene: &str, b: &Book, judge: &str, want: &str) -> Vec<String> {
    let all = b.anchors.len();
    let whole = whole(b);
    let mut words = Vec::new();
    let mut line = |reader: &str, n: usize, a: String, w: String| {
        println!("TWINS scene={scene} reader={reader} whole_tested={all} fast_tested={n}");
        assert_eq!(a, w, "{scene} · {reader}: the two reads judge apart");
        words.push(a);
    };
    let wants = eravon_scan::fast::wants_entry(want);
    let (f, n) = fast(b, &wants);
    assert!(f.undecided().is_none(), "{scene}: proving always grows: {:?}", f.undecided());
    line("act", n, gate(&f, judge, want), gate(&whole, judge, want));
    line("detail", n, detail(&f), detail(&whole));
    let (f, n) = fast(b, &|u: &Untested| u.emitter.eq_ignore_ascii_case(INSTANCE));
    assert!(f.undecided().is_none(), "{scene}: proving always grows");
    line("dispute", n, dispute(&f, judge), dispute(&whole, judge));
    words
}

fn line_of(k: &Privkey, n: u64, amanah_at: Option<u64>) -> Vec<Vec<u8>> {
    let mut out = vec![entry(k, 0, None, "genesis", r#"{"statement_md":"g"}"#)];
    for s in 1..=n {
        let prev = id(out.last().expect("one"));
        let b = if Some(s) == amanah_at { entry(k, s, Some(&prev), "amanah", r#"{"text_md":"本判约法","version":1}"#) } else { entry(k, s, Some(&prev), "annotation", &format!(r#"{{"note_md":"{s}"}}"#)) };
        out.push(b);
    }
    out
}

fn emitter_at(i: usize) -> &'static str {
    if i == 4 { INSTANCE } else { REGISTRY }
}

fn counted(l: &[Vec<u8>], j: &str) -> Vec<Anchor> {
    l.iter().enumerate().map(|(i, b)| rec(10 + i as u64, 0, j, Verdict::Counted, b, emitter_at(i))).collect()
}

#[test]
fn a_clean_ledger_reads_the_same_both_ways() {
    let a = key(1);
    let j = addr(&a);
    let l = line_of(&a, 12, Some(6));
    let words = twins("clean", &book(&j, counted(&l, &j), &[j.clone()]), &j, &id(&l[6]));
    assert!(words[0].ends_with("gate=Ok(())"), "{}", words[0]);
}

#[test]
fn a_hand_off_reads_the_same_both_ways() {
    let (a, b) = (key(1), key(2));
    let (ja, jb) = (addr(&a), addr(&b));
    let mut l = line_of(&a, 5, None);
    l.push(entry(&a, 6, Some(&id(&l[5])), "succession", &format!(r#"{{"to":"{jb}","kind":"handover","effective":0,"statement_md":""}}"#)));
    let prev = id(l.last().expect("one"));
    l.push(entry(&b, 7, Some(&prev), "amanah", r#"{"text_md":"本判约法","version":2}"#));
    for s in 8..12 {
        let prev = id(l.last().expect("one"));
        l.push(entry(&b, s, Some(&prev), "annotation", &format!(r#"{{"note_md":"{s}"}}"#)));
    }
    let recs: Vec<Anchor> = l.iter().enumerate().map(|(i, x)| rec(10 + i as u64, 0, if i < 7 { &ja } else { &jb }, Verdict::Counted, x, emitter_at(i))).collect();
    twins("hand-off", &book(&ja, recs, &[ja.clone(), jb.clone()]), &jb, &id(&l[7]));
}

#[test]
fn a_late_succession_admits_nobody_both_ways() {
    let (a, b, k) = (key(1), key(2), key(3));
    let (ja, jb, jk) = (addr(&a), addr(&b), addr(&k));
    let mut l = line_of(&a, 4, None);
    l.push(entry(&a, 5, Some(&id(&l[4])), "succession", &format!(r#"{{"to":"{jb}","kind":"handover","effective":0,"statement_md":""}}"#)));
    for s in 6..10 {
        let prev = id(l.last().expect("one"));
        l.push(entry(&b, s, Some(&prev), "annotation", &format!(r#"{{"note_md":"{s}"}}"#)));
    }
    let mut recs: Vec<Anchor> = l.iter().enumerate().map(|(i, x)| rec(10 + i as u64, 0, if i < 6 { &ja } else { &jb }, Verdict::Counted, x, emitter_at(i))).collect();
    let late = entry(&a, 7, Some(&hexform::encode(&[0x55u8; 32])), "succession", &format!(r#"{{"to":"{jk}","kind":"handover","effective":0,"statement_md":""}}"#));
    recs.push(rec(70, 4, &ja, Verdict::Counted, &late, REGISTRY));
    let ks = entry(&k, 12, Some(&hexform::encode(&[0x66u8; 32])), "amanah", r#"{"text_md":"本判约法","version":3}"#);
    recs.push(rec(71, 5, &jb, Verdict::Counted, &ks, REGISTRY));
    let words = twins("late-succession", &book(&ja, recs, &[ja.clone(), jb.clone(), jk.clone()]), &jk, &id(&ks));
    assert!(!words[0].contains("gate=Ok"), "the third key is admitted by neither read: {}", words[0]);
}

#[test]
fn a_succession_carried_only_by_a_void_record_reads_the_same_both_ways() {
    let (a, b) = (key(1), key(2));
    let (ja, jb) = (addr(&a), addr(&b));
    let mut l = line_of(&a, 5, None);
    l.push(entry(&a, 6, Some(&id(&l[5])), "succession", &format!(r#"{{"to":"{jb}","kind":"handover","effective":0,"statement_md":""}}"#)));
    let prev = id(l.last().expect("one"));
    l.push(entry(&b, 7, Some(&prev), "amanah", r#"{"text_md":"本判约法","version":2}"#));
    let recs: Vec<Anchor> = l.iter().enumerate().map(|(i, x)| rec(10 + i as u64, 0, if i < 7 { &ja } else { &jb }, if i == 6 { Verdict::Void } else { Verdict::Counted }, x, emitter_at(i))).collect();
    twins("succession-void", &book(&ja, recs, &[ja.clone(), jb.clone()]), &jb, &id(&l[7]));
}

#[test]
fn a_re_signing_at_the_deciding_entry_reads_the_same_both_ways() {
    let a = key(1);
    let j = addr(&a);
    let l = line_of(&a, 12, Some(6));
    let mut recs = counted(&l, &j);
    let twin = entry(&a, 6, Some(&id(&l[5])), "annotation", r#"{"note_md":"twin"}"#);
    recs.push(rec(95, 3, &j, Verdict::Counted, &twin, REGISTRY));
    let b = book(&j, recs, &[j.clone()]);
    assert!(whole(&b).ledger().broken(), "the scene: the whole ledger is broken");
    let words = twins("re-signed-deciding", &b, &j, &id(&l[6]));
    assert!(words[0].contains("E_ACT_LEDGER_BROKEN"), "a broken ledger does not pass: {}", words[0]);
}

#[test]
fn bytes_outside_the_lineage_read_the_same_both_ways() {
    let (a, x) = (key(1), key(9));
    let j = addr(&a);
    let l = line_of(&a, 10, Some(6));
    let mut recs = counted(&l, &j);
    let stranger = entry(&x, 3, Some(&hexform::encode(&[0x44u8; 32])), "amanah", r#"{"text_md":"旁人","version":1}"#);
    recs.push(rec(50, 2, &j, Verdict::Counted, &stranger, INSTANCE));
    twins("foreign", &book(&j, recs, &[j.clone()]), &j, &id(&l[6]));
}

#[test]
fn hash_only_anchors_read_the_same_both_ways() {
    let a = key(1);
    let j = addr(&a);
    let l = line_of(&a, 12, Some(6));
    let mut recs = counted(&l, &j);
    recs.push(rec_hash(99, 7, &j, &id(&l[6])));
    recs.push(rec_hash(5, 8, &j, &id(&l[3])));
    recs.push(rec_hash(80, 9, &j, &hexform::encode(&[0x77u8; 32])));
    twins("hash-only", &book(&j, recs, &[j.clone()]), &j, &id(&l[6]));
}

#[test]
fn a_ledger_without_the_deciding_entry_reads_the_same_facts_and_the_gate_says_undecided() {
    let a = key(1);
    let j = addr(&a);
    let l = line_of(&a, 8, None);
    let words = twins("absent", &book(&j, counted(&l, &j), &[j.clone()]), &j, &hexform::encode(&[0x33u8; 32]));
    assert!(words[0].contains("found=false") && words[0].contains("E_ACT_LEDGER_UNDECIDED"), "the entry the judge offers is nowhere: the whole read once answered not in the ledger, the fast read answers undecided, and absence never convicts: {}", words[0]);
}

#[test]
fn anchors_that_do_not_count_read_the_same_both_ways() {
    let a = key(1);
    let j = addr(&a);
    let l = line_of(&a, 12, Some(6));
    let mut recs: Vec<Anchor> = l.iter().enumerate().map(|(i, b)| rec(10 + i as u64, 0, &j, match i {
        8 => Verdict::Void,
        9 => Verdict::Unproven,
        _ => Verdict::Counted,
    }, b, if (8..=9).contains(&i) || i == 4 { INSTANCE } else { REGISTRY })).collect();
    recs.push(rec(60, 2, &j, Verdict::Unproven, &l[6], REGISTRY));
    let words = twins("not-counted", &book(&j, recs, &[j.clone()]), &j, &id(&l[6]));
    assert!(words[2].contains(":not:"), "the anchors that do not count say so on the dispute tab: {}", words[2]);
}
