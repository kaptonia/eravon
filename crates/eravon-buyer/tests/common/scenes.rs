#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use eravon_buyer::deskops::paypage::{Opened, State};
use eravon_literals::json::{read, In};

use super::world::{Say, World};

pub const BEAT_MS: u64 = 20;

#[derive(Clone, Debug, Default)]
pub struct Facts(pub BTreeMap<String, String>);

impl Facts {
    pub fn get(&self, k: &str) -> String {
        self.0.get(k).cloned().unwrap_or_else(|| panic!("the world names no {k}"))
    }
}

#[derive(Clone)]
pub struct View {
    pub nodes: Vec<usize>,
    pub to: String,
    pub data: String,
    pub out: String,
}

pub struct Asked<'a> {
    pub node: usize,
    pub index: bool,
    pub method: &'a str,
    pub params: &'a [In],
    pub nth: usize,
    pub head: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Check(&'static str),
    Paid(&'static str),
    Stands(&'static str),
    Ready(&'static str),
    Rows,
}

#[derive(Clone)]
pub struct Scene {
    pub name: &'static str,
    pub world: &'static str,
    pub nodes: usize,
    pub index: bool,
    pub what: What,
    pub views: fn(&Facts) -> Vec<View>,
    pub twist: fn(&Facts, &Asked<'_>, Say) -> (u64, Say),
}

fn plain(_: &Facts, _: &Asked<'_>, s: Say) -> (u64, Say) {
    (0, s)
}

fn none(_: &Facts) -> Vec<View> {
    Vec::new()
}

const BASE: Scene = Scene { name: "", world: "judge", nodes: 3, index: false, what: What::Check("plain"), views: none, twist: plain };

fn sel(sig: &str) -> String {
    let h = eravon_terms::derive::keccak(sig.as_bytes());
    format!("0x{}", h[..4].iter().map(|b| format!("{b:02x}")).collect::<String>())
}

fn num(n: u64) -> String {
    format!("{n:064x}")
}

fn addr(a: &str) -> String {
    format!("{:0>64}", a.trim_start_matches("0x").to_ascii_lowercase())
}

const ALL: [usize; 0] = [];

fn view(nodes: &[usize], to: String, data: String, out: String) -> View {
    View { nodes: nodes.to_vec(), to: to.to_ascii_lowercase(), data, out }
}

fn revoked(f: &Facts, nodes: &[usize], yes: bool) -> View {
    view(nodes, f.get("logic"), sel("revoked(address,bytes32)"), num(u64::from(yes)))
}

fn consented(f: &Facts, nodes: &[usize]) -> View {
    view(nodes, f.get("logic"), sel("consented(address,bytes32)"), num(1))
}

fn seller_now(f: &Facts, now: &str) -> View {
    view(&ALL, eravon_literals::constants::SUCCESSION_BOOK.into(), format!("{}{}", sel("current(address)"), addr(&f.get("seller"))), addr(now))
}

fn balance(f: &Facts, nodes: &[usize], of: &str, n: u64) -> View {
    view(nodes, f.get("token"), format!("{}{}", sel("balanceOf(address)"), addr(of)), num(n))
}

fn down(s: Say) -> (u64, Say) {
    drop(s);
    (0, Say::Http(503))
}

fn is_logs(a: &Asked<'_>) -> bool {
    a.method == "eth_getLogs"
}

fn over() -> Say {
    Say::Err("{\"code\":-32000,\"message\":\"query exceeds max block range 100\"}".into())
}

pub fn all() -> Vec<Scene> {
    let s = |name, x: Scene| Scene { name, ..x };
    vec![
        s("a_judges_link_passes", BASE),
        s("a_guilds_link_passes", Scene { world: "guild", ..BASE }),
        s("one_node_lying_about_a_revocation_is_outvoted", Scene { views: |f| vec![revoked(f, &[1], true)], ..BASE }),
        s("one_against_one_is_no_answer", Scene { nodes: 2, views: |f| vec![revoked(f, &[1], true)], ..BASE }),
        s("a_node_behind_is_read_around", Scene {
            twist: |_, a, x| if a.node == 0 && a.method == "eth_blockNumber" { (0, Say::Ok(format!("\"0x{:x}\"", a.head - 2))) } else { (u64::from(a.node == 0), x) },
            ..BASE
        }),
        s("a_node_too_far_behind_is_refused", Scene {
            nodes: 2,
            twist: |_, a, x| if a.node == 0 && a.method == "eth_blockNumber" { (0, Say::Ok(format!("\"0x{:x}\"", a.head - 100_000))) } else { (0, x) },
            ..BASE
        }),
        s("one_node_alone_reads_and_says_so", Scene { twist: |_, a, x| if a.node > 0 { down(x) } else { (0, x) }, ..BASE }),
        s("one_node_alone_does_not_make_a_registration", Scene { what: What::Check("bycall"), views: |f| vec![consented(f, &ALL)], twist: |_, a, x| if a.node > 0 { down(x) } else { (0, x) }, ..BASE }),
        s("a_registration_read_by_two_is_a_registration", Scene { what: What::Check("bycall"), views: |f| vec![consented(f, &ALL)], ..BASE }),
        s("a_registration_the_nodes_part_on", Scene { what: What::Check("bycall"), nodes: 2, views: |f| vec![consented(f, &[1])], ..BASE }),
        s("an_offer_never_registered", Scene { what: What::Check("bycall"), ..BASE }),
        s("no_node_answers", Scene { twist: |_, _, x| down(x), ..BASE }),
        s("nothing_is_heard_from_any_node", Scene { twist: |_, _, _| (0, Say::Late), ..BASE }),
        s("a_limited_node_is_no_vote", Scene { twist: |_, a, x| if a.node == 2 { (0, Say::Http(429)) } else { (0, x) }, ..BASE }),
        s("a_revoked_listing_is_refused", Scene { views: |f| vec![revoked(f, &ALL, true)], ..BASE }),
        s("a_link_signed_by_a_key_since_changed", Scene { views: |f| vec![seller_now(f, "0x00000000000000000000000000000000000000d7")], ..BASE }),
        s("a_listing_another_put_up", Scene {
            twist: |f, a, x| match x {
                Say::Ok(v) if a.method == "eth_getLogs" => (0, Say::Ok(v.replace(&addr(&f.get("seller")), &addr("0x00000000000000000000000000000000000000e8")))),
                x => (0, x),
            },
            ..BASE
        }),
        s("a_deposit_short", Scene { views: |f| vec![balance(f, &ALL, &f.get("fund"), 1)], ..BASE }),
        s("an_allowance_short", Scene { views: |f| vec![view(&ALL, f.get("token"), sel("allowance(address,address)"), num(0))], ..BASE }),
        s("a_fresh_price", Scene { what: What::Check("feed"), ..BASE }),
        s("a_stale_price", Scene { what: What::Check("stale"), ..BASE }),
        s("a_judge_who_paused", Scene { what: What::Check("paused"), ..BASE }),
        s("a_judge_with_no_document", Scene {
            twist: |f, a, x| {
                if !is_logs(a) {
                    return (0, x);
                }
                let of = |x: &In| x.get("topics").and_then(In::as_arr).is_some_and(|t| t.iter().any(|t| t.as_str().is_some_and(|t| t.ends_with(&f.get("judge")[2..]))));
                let Say::Ok(v) = &x else { return (0, x) };
                let kept: Vec<String> = read(v.as_bytes()).ok().and_then(|v| v.as_arr().map(<[In]>::to_vec)).unwrap_or_default().iter().filter(|l| !of(l)).map(super::world::text).collect();
                (0, Say::Ok(format!("[{}]", kept.join(","))))
            },
            ..BASE
        }),
        s("the_nodes_part_on_the_judges_records", Scene {
            nodes: 2,
            twist: |f, a, x| if a.node == 1 && is_logs(a) && super::world::text(&a.params[0]).contains(&f.get("judge")[2..]) { (0, Say::Ok("[]".into())) } else { (0, x) },
            ..BASE
        }),
        s("an_index_behind_is_finished_by_the_nodes", Scene {
            index: true,
            twist: |_, a, x| match (a.index, a.method) {
                (true, "eth_blockNumber") => (0, Say::Ok(format!("\"0x{:x}\"", a.head - 5))),
                (false, "eth_getLogs") if a.params.first().and_then(|f| f.get("fromBlock")).and_then(In::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()).is_some_and(|n| n + 200 < a.head) => (0, over()),
                _ => (0, x),
            },
            ..BASE
        }),
        s("an_index_down_falls_to_nodes", Scene { index: true, twist: |_, a, x| if a.index { down(x) } else { (0, x) }, ..BASE }),
        s("too_little_in_the_buyers_wallet", Scene { views: |f| vec![balance(f, &ALL, &f.get("buyer"), 5_000_000_000_000_000_000)], ..BASE }),
        s("the_answers_come_in_another_order", Scene { twist: |_, a, x| (((a.node + 1) % 3) as u64, x), ..BASE }),
        s("a_link_that_can_be_signed", Scene { what: What::Ready("plain"), ..BASE }),
        s("a_guilds_link_signs_with_its_panels_number", Scene { world: "guild", what: What::Ready("plain"), ..BASE }),
        s("a_deposit_short_still_signs", Scene { what: What::Ready("plain"), views: |f| vec![balance(f, &ALL, &f.get("fund"), 1)], ..BASE }),
        s("a_revoked_listing_is_not_signed", Scene { what: What::Ready("plain"), views: |f| vec![revoked(f, &ALL, true)], ..BASE }),
        s("a_stale_price_is_not_signed", Scene { what: What::Ready("stale"), ..BASE }),
        s("a_changed_key_is_not_signed", Scene { what: What::Ready("plain"), views: |f| vec![seller_now(f, "0x00000000000000000000000000000000000000d7")], ..BASE }),
        s("nothing_is_signed_on_one_nodes_word_against_another", Scene { what: What::Ready("plain"), nodes: 2, views: |f| vec![revoked(f, &[1], true)], ..BASE }),
        s("money_not_there_yet", Scene { world: "orders", what: What::Paid("unpaid"), ..BASE }),
        s("money_not_there_by_one_node_alone_is_unread", Scene { world: "orders", what: What::Paid("unpaid"), twist: |_, a, x| if a.node > 0 { down(x) } else { (0, x) }, ..BASE }),
        s("money_part_there", Scene { world: "orders", what: What::Paid("unpaid"), views: |f| vec![balance(f, &ALL, &f.get("unpaid.instance"), 5_000_000_000_000_000_000)], ..BASE }),
        s("money_there", Scene { world: "orders", what: What::Paid("unpaid"), views: |f| vec![balance(f, &ALL, &f.get("unpaid.instance"), 12_500_000_000_000_000_000)], ..BASE }),
        s("money_over", Scene { world: "orders", what: What::Paid("unpaid"), views: |f| vec![balance(f, &ALL, &f.get("unpaid.instance"), 17_000_000_000_000_000_000)], ..BASE }),
        s("the_nodes_part_on_the_money", Scene { world: "orders", what: What::Paid("unpaid"), nodes: 2, views: |f| vec![balance(f, &[1], &f.get("unpaid.instance"), 12_500_000_000_000_000_000)], ..BASE }),
        s("a_case_opened_is_never_paid_again", Scene { world: "orders", what: What::Paid("opened"), ..BASE }),
        s("a_case_ended_is_never_paid_again", Scene { world: "orders", what: What::Paid("ended"), ..BASE }),
        s("an_unpaid_order_can_be_paid", Scene { world: "orders", what: What::Stands("unpaid"), ..BASE }),
        s("an_order_taken_down_after_signing_is_not_paid", Scene { world: "orders", what: What::Stands("unpaid"), views: |f| vec![revoked(f, &ALL, true)], ..BASE }),
        s("an_order_whose_deposit_ran_short_is_not_paid", Scene { world: "orders", what: What::Stands("unpaid"), views: |f| vec![balance(f, &ALL, &f.get("fund"), 1)], ..BASE }),
        s("orders_found_by_the_key", Scene { world: "orders", what: What::Rows, ..BASE }),
        s("orders_read_by_one_node_of_three", Scene { world: "orders", what: What::Rows, twist: |_, a, x| if a.node > 0 { down(x) } else { (0, x) }, ..BASE }),
        s("orders_no_node_reads", Scene { world: "orders", what: What::Rows, twist: |_, _, x| down(x), ..BASE }),
    ]
}

pub struct Stand {
    pub scene: Scene,
    pub facts: Facts,
    pub world: Mutex<World>,
    views: Vec<View>,
    asked: Mutex<BTreeMap<(usize, bool, String), usize>>,
    miss: Miss,
}

pub type Miss = Arc<dyn Fn(&str, &[In]) -> Result<String, String> + Send + Sync>;

pub fn never() -> Miss {
    Arc::new(super::world::never)
}

pub type Worlds = BTreeMap<String, (World, Facts)>;

pub fn worlds(file: &[u8]) -> Worlds {
    let In::Obj(all) = read(file).expect("the worlds read") else { panic!("the worlds are one object") };
    all.into_iter()
        .map(|(name, v)| {
            let facts = match v.get("facts") {
                Some(In::Obj(m)) => m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())).collect(),
                _ => BTreeMap::new(),
            };
            (name, (World::read(v.get("world").expect("a world")), Facts(facts)))
        })
        .collect()
}

impl Stand {
    pub fn of(scene: &Scene, worlds: &Worlds, miss: Miss) -> Stand {
        let (world, facts) = worlds.get(scene.world).unwrap_or_else(|| panic!("no world {}", scene.world)).clone();
        Stand { views: (scene.views)(&facts), scene: scene.clone(), facts, world: Mutex::new(world), asked: Mutex::default(), miss }
    }

    pub fn chain(&self) -> u64 {
        self.world.lock().unwrap().chain
    }

    pub fn now(&self) -> u64 {
        self.world.lock().unwrap().now
    }

    pub fn says(&self, node: usize, index: bool, method: &str, params: &[In]) -> (u64, Say) {
        let nth = {
            let mut a = self.asked.lock().unwrap();
            let n = a.entry((node, index, method.to_string())).or_insert(0);
            *n += 1;
            *n - 1
        };
        let mut w = self.world.lock().unwrap();
        w.over = self.views.iter().filter(|v| v.nodes.is_empty() || v.nodes.contains(&node)).map(|v| (v.to.clone(), v.data.clone(), v.out.clone())).collect();
        let head = w.head;
        let said = w.answer(method, params, &*self.miss);
        (self.scene.twist)(&self.facts, &Asked { node, index, method, params, nth, head }, said)
    }
}

pub struct Side {
    pub check: fn(&Arc<Stand>, &str) -> String,
    pub paid: fn(&Arc<Stand>, &str) -> String,
    pub stands: fn(&Arc<Stand>, &str) -> String,
    pub ready: fn(&Arc<Stand>, &str) -> String,
    pub rows: fn(&Arc<Stand>) -> String,
}

pub fn run(scene: &Scene, worlds: &Worlds, side: &Side) -> String {
    played(&Arc::new(Stand::of(scene, worlds, never())), side)
}

pub fn played(stand: &Arc<Stand>, side: &Side) -> String {
    match stand.scene.what {
        What::Check(l) => (side.check)(stand, l),
        What::Paid(o) => (side.paid)(stand, o),
        What::Stands(o) => (side.stands)(stand, o),
        What::Ready(l) => (side.ready)(stand, l),
        What::Rows => (side.rows)(stand),
    }
}

pub fn page_said(o: &Opened) -> String {
    let steps: Vec<String> = o
        .steps
        .iter()
        .map(|(n, s)| match s {
            State::Fail(t, _) | State::Unread(t, _) => format!("{n}={}({t})", s.word()),
            _ => format!("{n}={}", s.word()),
        })
        .collect();
    let cands: Vec<String> = o
        .cands
        .iter()
        .map(|c| {
            let law = match &c.covenant {
                None => "-",
                Some(Ok(_)) => "read",
                Some(Err(_)) => "unread",
            };
            format!("{} {} {} choosable={} refusal={} premium={} lf={} deposit={} at-open={} window={} name={} law={law} unadded={:?}", c.n, c.kind, c.address.to_ascii_lowercase(), c.choosable, c.refusal, c.premium, c.lf, c.deposit, c.priced_at_open, c.ruling_window, c.name, c.unadded)
        })
        .collect();
    let short: Vec<String> = o.deposit_short.iter().map(|(n, name, _)| format!("{n}:{name}")).collect();
    format!("{} | {} | {} {} t1={} t2={} | balance={:?} gap={:?} short={short:?} waits={}", steps.join(" "), cands.join(" ; "), o.title, o.amount, o.t1, o.t2, o.balance, o.gap, o.stage_waits)
}

pub fn expected(file: &str) -> BTreeMap<String, String> {
    match read(file.as_bytes()) {
        Ok(In::Obj(m)) => m.into_iter().map(|(k, v)| (k, v.as_str().unwrap_or_default().to_string())).collect(),
        _ => BTreeMap::new(),
    }
}

pub fn frozen(said: &BTreeMap<String, String>) -> String {
    let quote = |s: &str| super::world::text(&In::Str(s.to_string()));
    format!("{{\n{}\n}}\n", said.iter().map(|(k, v)| format!("{}: {}", quote(k), quote(v))).collect::<Vec<_>>().join(",\n"))
}

pub fn off(worlds: &[u8], frozen: &str, side: &Side) -> (usize, Vec<String>) {
    let (worlds, want) = (self::worlds(worlds), expected(frozen));
    let all = all();
    assert_eq!(all.iter().map(|s| s.name.to_string()).collect::<std::collections::BTreeSet<_>>(), want.keys().cloned().collect(), "the frozen file holds these scenes and no other");
    let off = all.iter().filter_map(|s| {
        let got = run(s, &worlds, side);
        (got != want[s.name]).then(|| format!("{}\n  said   {got}\n  frozen {}", s.name, want[s.name]))
    });
    (want.len(), off.collect())
}

pub fn rows_said(rows: &[eravon_orders::table::Row], unscanned: Option<&str>) -> String {
    let mut all: Vec<String> = rows
        .iter()
        .map(|r| {
            let state = r.status.as_ref().map_or_else(|(n, _)| n.clone(), |s| s.word.word().to_string());
            let acts = r.status.as_ref().map(|s| s.buyer_acts(false).join("+")).unwrap_or_default();
            format!("{} {state} amount={} acts={acts} deadline={} placed={}", r.instance.to_ascii_lowercase(), r.amount, r.deadline, r.placed)
        })
        .collect();
    all.sort();
    format!("{} | unscanned={}", all.join(" ; "), unscanned.unwrap_or("-"))
}
