#[path = "../../../crates/eravon-buyer/tests/common/scenes.rs"]
mod scenes;
#[path = "../../../crates/eravon-buyer/tests/common/sends.rs"]
mod sends;
#[path = "../../../crates/eravon-buyer/tests/common/world.rs"]
mod world;

use eravon_buyer::fault::Fault;
use eravon_buyer::page::check::On;
use eravon_buyer::page::out::{Leg, Went};
use eravon_buyer::page::send::{self, Ask, Ended, Key, Sending, Try};
use eravon_buyer::send::{self as cost, Opts};
use eravon_chain_page::drive::{Reader, Reading};
use eravon_chain_page::endpoints::Table;
use eravon_literals::json::{self, In};
use eravon_standard::call::Call;
use sends::{Hands, Net, Step, Who};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use world::Say;
use zikaron_webread::Came;

#[derive(Default)]
struct Page {
    net: Option<Arc<Net>>,
    on: Option<On>,
    reader: Reader,
    now: Cell<u64>,
    kept: Rc<RefCell<BTreeMap<String, Vec<Try>>>>,
    full: bool,
}

fn on(net: &Net) -> On {
    let s = net.now();
    On { table: Table::new(s.chain, (0..s.nodes).map(|i| format!("https://n{i}.example/a")).collect()).expect("a table"), registries: Vec::new() }
}

fn answered(net: &Net, url: &str, body: &[u8]) -> Came {
    let node = url["https://n".len()..].split('.').next().and_then(|n| n.parse().ok()).expect("a node");
    let q = json::read(body).expect("a question in json");
    let id = q.get("id").map_or("null".into(), world::text);
    let params = q.get("params").and_then(In::as_arr).map(<[In]>::to_vec).unwrap_or_default();
    let said = |status, body: String| Came::Answer { status, body: body.into_bytes() };
    match net.says(node, q.get("method").and_then(In::as_str).unwrap_or_default(), &params) {
        Say::Ok(v) => said(200, format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{v}}}")),
        Say::Err(e) => said(200, format!("{{\"error\":{e},\"id\":{id},\"jsonrpc\":\"2.0\"}}")),
        Say::Http(status) => said(status, "no".into()),
        Say::Late => Came::Cut("cut".into()),
    }
}

impl Page {
    fn read<T: 'static>(&self, work: impl FnMut() -> T + 'static) -> T {
        let net = self.net.as_ref().expect("a net");
        let mut r = Reading::new(&self.reader, work);
        let mut due: VecDeque<(u64, Came)> = VecDeque::new();
        let mut answer = None;
        for _ in 0..200_000 {
            let b = r.beat(self.now.get(), answer.take());
            if let Some(done) = b.done {
                return done.unwrap_or_else(|_| panic!("the reading never came to an end"));
            }
            for q in &b.ask {
                due.push_back((q.ticket, answered(net, &q.url, &q.body)));
            }
            due.retain(|(t, _)| !b.drop.contains(t));
            match (due.pop_front(), b.wake_ms) {
                (Some(x), _) => answer = Some(x),
                (None, Some(wake)) => self.now.set((self.now.get() + 1).max(wake)),
                _ => panic!("the reading waits for nothing"),
            }
        }
        panic!("the reading goes round and round")
    }

    fn sends(&self, who: &Who, call: &Call, opts: Opts, wait: Option<u64>) -> Ended {
        let on = self.on.clone().expect("the nodes");
        let name = send::name_of(on.table.on, &who.at, call, "0").expect("a name");
        let (kept, leg) = (self.kept.clone(), Leg { from: who.at.clone(), call: call.clone(), value: "0".into(), opts, tag: None });
        let own = move || kept.borrow().values().flatten().map(|t| (t.nonce, t.tx.clone())).collect();
        let tries = self.kept.borrow().get(&name).cloned().unwrap_or_default();
        let mut s = Sending::new(on, leg, Key::new(who.key), tries, wait, Rc::new(own));
        let mut ask = s.first();
        loop {
            ask = match ask {
                Ask::Read(work) => {
                    let said = self.read(work);
                    s.said(said)
                }
                Ask::Save(all) => {
                    if !self.full {
                        self.kept.borrow_mut().insert(name.clone(), all);
                    }
                    s.saved(!self.full)
                }
                Ask::Done(e) => return e,
            };
        }
    }
}

fn refused(f: &Fault) -> String {
    let gap = cost::fee_gap(&f.detail());
    let name = match f {
        Fault::Down { token, .. } => token.clone(),
        f => f.name().to_string(),
    };
    format!("{name}{}", gap.map(|g| format!(" short {} has {}", g.wei, g.have)).unwrap_or_default())
}

fn told(e: &Ended) -> String {
    let at = |said: String| match &e.this {
        Some(t) => format!("{said} nonce={} gas={} max={} tip={}", t.nonce, t.gas_limit, t.max_fee, t.priority_fee),
        None => said,
    };
    match &e.went {
        Went::Mined(tx) => at(format!("mined {tx}")),
        Went::Reverted(tx) => at(format!("E_V_REVERTED {tx}")),
        Went::Unknown { tx, .. } => at(format!("E_V_UNCONFIRMED {tx}")),
        Went::Not(f) => refused(f),
    }
}

impl Hands for Page {
    fn on(&mut self, net: &Arc<Net>) {
        *self = Page { net: Some(net.clone()), on: Some(on(net)), now: Cell::new(1), ..Page::default() };
    }

    fn send(&mut self, who: &Who, call: &Call, wait: Option<u64>) -> String {
        told(&self.sends(who, call, Opts::default(), wait))
    }

    fn plan(&mut self, who: &Who, legs: &[Step]) -> String {
        let (on, at) = (self.on.clone().expect("the nodes"), who.at.clone());
        let legs: Vec<(Call, Option<u64>)> = legs.iter().map(|s| match s {
            Step::Sure(c) => (c.clone(), None),
            Step::Later(c, work) => (c.clone(), Some(*work)),
        }).collect();
        let said = self.read(move || {
            let of = |(c, work): &(Call, Option<u64>)| (c.clone(), *work);
            let all: Vec<(Call, Option<u64>)> = legs.iter().map(of).collect();
            let legs: Vec<cost::Leg<'_>> = all.iter().map(|(c, work)| work.map_or(cost::Leg::Call(c), |w| cost::Leg::Later(c, w))).collect();
            cost::plan(&on.wire(), &at, &legs, &Opts::default())
        });
        match said {
            Ok(p) => {
                let each: Vec<String> = p.legs.iter().map(|o| format!("{:?}/{:?}/{:?}", o.gas_limit, o.fees, o.l1_fee)).collect();
                let short = p.afford(self.on.as_ref().expect("the nodes").table.on).err().map(|f| refused(&f)).unwrap_or_default();
                format!("need={} gas={} {} {} {short} | {}", p.cost.need, p.cost.gas_limit, p.cost.fee_source, p.cost.gas_source, each.join(" "))
            }
            Err(f) => refused(&f),
        }
    }
}

#[test]
fn a_page_sends_what_the_app_sends_byte_for_byte() {
    let off = sends::off(include_str!("../../../crates/eravon-buyer/tests/fixtures/sends.json"), &mut Page::default());
    assert!(off.is_empty(), "victim: a buyer whose transaction goes out of a page otherwise than out of the app:\n{}", off.join("\n"));
}

fn one(net: &Arc<Net>) -> (Page, Who, Call) {
    let mut page = Page::default();
    page.on(net);
    let key = [0x77; 32];
    let who = Who { key, at: eravon_order_form::order::address_of(&key).expect("a key") };
    let call = eravon_standard::call::Action::Advance { case_id: [0x31; 32], seat: 0 }.call(&format!("0x{}", "31".repeat(20))).expect("a call");
    (page, who, call)
}

fn net(chain: u64) -> Arc<Net> {
    Arc::new(Net(std::sync::Mutex::new(sends::State::on(chain))))
}

#[test]
fn what_cannot_be_kept_is_not_handed_over() {
    let net = net(1);
    let (mut page, who, call) = one(&net);
    page.full = true;
    let e = page.sends(&who, &call, Opts::default(), None);
    assert!(matches!(&e.went, Went::Not(f) if f.name() == send::E_UNKEPT), "{:?}", e.went);
    assert!(net.now().sent.is_empty(), "victim: a buyer whose transaction went out with no record of it, and who sends it again");
}

#[test]
fn a_node_of_another_chain_is_neither_signed_for_nor_sent_to() {
    let net = net(1);
    net.is(|s| s.claims = [(1, 8_453)].into());
    let (page, who, call) = one(&net);
    let e = page.sends(&who, &call, Opts::default(), None);
    assert!(matches!(e.went, Went::Mined(_)), "the two nodes of this chain are enough: {:?}", e.went);
    let sent = net.now().sent;
    assert!(sent.iter().all(|(n, raw)| *n != 1 && raw.starts_with("0x02f8") && raw[8..].starts_with("01")), "victim: a buyer who signs for the chain a node claims instead of the order's own: {sent:?}");
    net.is(|s| {
        s.sent.clear();
        s.claims = (0..3).map(|n| (n, 8_453)).collect();
    });
    let (page, who, call) = one(&net);
    assert!(matches!(page.sends(&who, &call, Opts::default(), None).went, Went::Not(_)) && net.now().sent.is_empty(), "no node of this chain: nothing is signed or sent");
}
