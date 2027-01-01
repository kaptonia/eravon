#[path = "../../../crates/eravon-buyer/tests/common/scenes.rs"]
mod scenes;
#[path = "../../../crates/eravon-buyer/tests/common/world.rs"]
mod world;

use eravon_buyer::fault::Fault;
use eravon_buyer::page::check::{self, Asked, Got, On};
use eravon_buyer::page::sign::{self, Stands};
use eravon_buyer::page::{orders, Orders};
use eravon_chain_page::drive::{Reader, Reading};
use eravon_chain_page::endpoints::Table;
use eravon_chain_page::table::Indexes;
use eravon_literals::json::{self, In};
use scenes::{Side, Stand, BEAT_MS};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use world::Say;
use zikaron_webread::Came;

const INDEX: &str = "https://logs.example/a";

fn on(s: &Stand) -> On {
    let nodes = (0..s.scene.nodes).map(|i| format!("https://n{i}.example/a")).collect();
    let logs: &[&str] = if s.scene.index { &[INDEX] } else { &[] };
    let chain = s.chain();
    let table = Table::new(chain, nodes).expect("a table").with_indexes(Indexes::written(chain, logs));
    On { table, registries: vec![s.facts.get("registry").to_ascii_lowercase()] }
}

fn answered(s: &Stand, url: &str, body: &[u8]) -> (u64, Came) {
    let index = url == INDEX;
    let node = if index { 0 } else { url["https://n".len()..].split('.').next().and_then(|n| n.parse().ok()).expect("a node of the scene") };
    let q = json::read(body).expect("a question in json");
    if matches!(q, In::Arr(_)) {
        return (0, Came::Answer { status: 400, body: b"one at a time".to_vec() });
    }
    let id = q.get("id").map_or("null".into(), world::text);
    let params = q.get("params").and_then(In::as_arr).map(<[In]>::to_vec).unwrap_or_default();
    let (rank, say) = s.says(node, index, q.get("method").and_then(In::as_str).unwrap_or_default(), &params);
    let said = |status, body: String| Came::Answer { status, body: body.into_bytes() };
    let came = match say {
        Say::Ok(v) => said(200, format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{v}}}")),
        Say::Err(e) => said(200, format!("{{\"error\":{e},\"id\":{id},\"jsonrpc\":\"2.0\"}}")),
        Say::Http(status) => said(status, "no".into()),
        Say::Late => Came::Cut("cut".into()),
    };
    (rank * BEAT_MS, came)
}

fn read<T: 'static>(s: &Stand, reader: &Reader, work: impl FnMut() -> T + 'static) -> T {
    let mut r = Reading::new(reader, work);
    let (mut now, mut due, mut nth): (u64, BTreeMap<(u64, u64), (u64, Came)>, u64) = (1, BTreeMap::new(), 0);
    let mut answer = None;
    for _ in 0..200_000 {
        let b = r.beat(now, answer.take());
        if let Some(done) = b.done {
            return done.unwrap_or_else(|_| panic!("the reading never came to an end"));
        }
        due.retain(|_, (t, _)| !b.drop.contains(t));
        for q in b.ask {
            let (after, came) = answered(s, &q.url, &q.body);
            nth += 1;
            due.insert((now + after, nth), (q.ticket, came));
        }
        let first = due.first_key_value().map(|((at, _), _)| *at);
        match (first, b.wake_ms) {
            (Some(at), wake) if wake.is_none_or(|w| at <= w) => {
                now = now.max(at);
                answer = due.pop_first().map(|(_, x)| x);
            }
            (_, Some(wake)) => now = (now + 1).max(wake),
            _ => panic!("the reading waits for nothing"),
        }
    }
    panic!("the reading goes round and round at {now} in {}", s.scene.name)
}

fn named(f: Fault) -> String {
    match f {
        Fault::Down { token, .. } => token,
        Fault::Precheck { gate, .. } => format!("E_A1_PRECHECK {gate}"),
        f => f.name().to_string(),
    }
}

fn link_of(s: &Stand, l: &str) -> Vec<u8> {
    eravon_link::transport::decode_link(s.facts.get(&format!("{l}.link")).as_bytes()).expect("a link").0
}

fn buyer(s: &Stand) -> String {
    s.facts.get("buyer").to_ascii_lowercase()
}

fn posted(s: &Stand, reader: &Reader, on: &On, link: &[u8]) -> Result<Vec<u8>, String> {
    let (on, link) = (on.clone(), link.to_vec());
    read(s, reader, move || check::posted(&on, &link)).map(|(b, _)| b).map_err(named)
}

fn checked(s: &Arc<Stand>, l: &str) -> String {
    let (reader, on, link) = (Reader::default(), on(s), link_of(s, l));
    let listing = match posted(s, &reader, &on, &link) {
        Ok(b) => b,
        Err(n) => return format!("not read: {n}"),
    };
    let p = match check::listed(&link, &listing) {
        Ok(p) => p,
        Err(f) => return format!("refused: {}", named(f)),
    };
    let asked = Rc::new(Asked { on, link, listing, p, buyer: buyer(s), now: s.now(), orders: Orders::default() });
    let got: Rc<RefCell<Got>> = Rc::default();
    let (a, g) = (asked.clone(), got.clone());
    read(s, &reader, move || a.go(&mut g.borrow_mut()));
    let said = asked.opened(&got.borrow());
    scenes::page_said(&said)
}

fn pack(s: &Stand, o: &str) -> eravon_link::pack::Pack {
    eravon_link::pack::pack(s.facts.get(&format!("{o}.pack")).as_bytes()).expect("a pack")
}

fn paid(s: &Arc<Stand>, o: &str) -> String {
    let (on, pk) = (on(s), pack(s, o));
    match read(s, &Reader::default(), move || sign::arrived(&on, &pk)) {
        Ok(Stands::Opened(p) | Stands::Ended(p)) => format!("opened {p}"),
        Ok(Stands::Paid { have }) => format!("holds {have}"),
        Ok(Stands::Owes { have, .. }) => format!("lacks, has {have}"),
        Ok(x) => format!("{x:?}"),
        Err(e) => format!("unread: {}", e.name),
    }
}

fn stands(s: &Arc<Stand>, o: &str) -> String {
    let (on, pk, now) = (on(s), pack(s, o), s.now());
    match read(s, &Reader::default(), move || sign::stands(&on, &pk, now, &Orders::default())) {
        Ok(Stands::Owes { .. } | Stands::Paid { .. }) => "pays".into(),
        Ok(Stands::Stopped { short, said, .. }) => format!("stopped: {}{}", said.name, if short { ", the deposit" } else { "" }),
        Ok(x) => format!("{x:?}"),
        Err(e) => format!("stopped: {}", e.name),
    }
}

fn ready(s: &Arc<Stand>, l: &str) -> String {
    let (reader, on, link) = (Reader::default(), on(s), link_of(s, l));
    let listing = posted(s, &reader, &on, &link).expect("the listing is posted");
    let p = check::listed(&link, &listing).expect("it resolves");
    let (me, now) = (buyer(s), s.now());
    let said = read(s, &reader, move || sign::ready(&sign::Asked { on: &on, listing: &listing, p: &p, buyer: &me, payout: &me, candidate: 0, now }, &Orders::default()));
    match said {
        Ok(r) => format!("signs open-by={} prev={} begun={} seq={:?} at={} short={:?}", r.open_by, r.prev, r.begun, r.seq, r.instance.to_ascii_lowercase(), r.short.map(|s| s.name)),
        Err(e) => format!("stopped: {}", e.said().name),
    }
}

fn rows(s: &Arc<Stand>) -> String {
    let (on, me) = (on(s), buyer(s));
    match read(s, &Reader::default(), move || orders::rows(&on, &me, &[], &Orders::default(), None)) {
        Ok(l) => {
            let rows: Vec<eravon_orders::table::Row> = l.rows.into_iter().map(|r| r.row).collect();
            scenes::rows_said(&rows, l.unscanned.as_ref().map(|s| s.name.as_str()))
        }
        Err(e) => format!("unread: {}", e.name),
    }
}

const SIDE: Side = Side { check: checked, paid, stands, ready, rows };

#[test]
fn the_page_says_what_the_desktop_says_in_every_scene() {
    let (count, off) = scenes::off(include_bytes!("../../../crates/eravon-buyer/tests/fixtures/worlds.json"), include_str!("../../../crates/eravon-buyer/tests/fixtures/scenes.json"), &SIDE);
    assert!(count > 40, "{count}");
    assert!(off.is_empty(), "victim: a buyer told on one of the two sides what the other does not say:\n{}", off.join("\n"));
}
