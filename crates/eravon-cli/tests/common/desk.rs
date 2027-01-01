#![allow(dead_code)]

use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Duration;

use eravon_chain::endpoints::Table;
use eravon_chain::transport::Auto;
use eravon_cli::buyer::{self, Money};
use eravon_cli::deskops::paypage as pp;
use eravon_cli::fault::Fault;
use eravon_cli::home::Source;
use eravon_cli::shared::Wire;
use eravon_literals::json::In;

use super::scenes::{page_said, Side, Stand, BEAT_MS};
use super::world::Say;

fn body_of(s: &mut std::net::TcpStream) -> Option<Vec<u8>> {
    let (mut raw, mut buf) = (Vec::new(), [0u8; 16_384]);
    loop {
        let n = s.read(&mut buf).ok().filter(|n| *n > 0)?;
        raw.extend_from_slice(&buf[..n]);
        let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
        let head = String::from_utf8_lossy(&raw[..i]).to_ascii_lowercase();
        let len: usize = head.lines().find_map(|l| l.strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
        if raw.len() >= i + 4 + len {
            return Some(raw[i + 4..].to_vec());
        }
    }
}

pub type Says = Arc<dyn Fn(&str, &[In]) -> (u64, Say) + Send + Sync>;

fn one(says: &Says, q: &In) -> Option<(u16, String)> {
    let id = q.get("id").map_or("null".into(), super::world::text);
    let method = q.get("method").and_then(In::as_str).unwrap_or_default().to_string();
    let params = q.get("params").and_then(In::as_arr).map(<[In]>::to_vec).unwrap_or_default();
    let (rank, say) = says(&method, &params);
    std::thread::sleep(Duration::from_millis(rank * BEAT_MS));
    match say {
        Say::Ok(v) => Some((200, format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{v}}}"))),
        Say::Err(e) => Some((200, format!("{{\"error\":{e},\"id\":{id},\"jsonrpc\":\"2.0\"}}"))),
        Say::Http(s) => Some((s, "no".into())),
        Say::Late => None,
    }
}

pub fn served(stand: &Arc<Stand>, node: usize, index: bool) -> String {
    let stand = stand.clone();
    answered(Arc::new(move |method, params| stand.says(node, index, method, params)))
}

pub fn answered(says: Says) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}", l.local_addr().expect("an address"));
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let says = says.clone();
            std::thread::spawn(move || {
                let mut s = s;
                let Some(body) = body_of(&mut s) else { return };
                let q = eravon_literals::json::read(&body).expect("a question in json");
                let said = if matches!(q, In::Arr(_)) { Some((400, "one at a time".to_string())) } else { one(&says, &q) };
                let Some((status, out)) = said else { return };
                let _ = s.write_all(format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
            });
        }
    });
    url
}

struct Desk {
    w: Wire,
    cw: eravon_cands::wire::Wire,
    buyer: String,
    now: u64,
    data: String,
}

pub fn root() -> &'static str {
    static AT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    AT.get_or_init(|| {
        let at = std::env::temp_dir().join(format!("eravon-buyer-scene-{}", std::process::id()));
        let data = at.join("data");
        std::fs::create_dir_all(&data).expect("a folder");
        std::fs::create_dir_all(at.join("machine")).expect("a folder");
        eravon_store::writer::machine_at(Some(at.join("machine")));
        let data = data.display().to_string();
        eravon_vault::store::open_write(&data, "scene", 1_800_000_000).unwrap_or_else(|e| panic!("a store of its own: {} {}", e.name(), e.detail()));
        eravon_store::writer::let_go(&data);
        data
    })
}

pub fn cleared() {
    let at = std::path::Path::new(root()).parent().map(std::path::Path::to_path_buf);
    let _ = at.map(std::fs::remove_dir_all);
}

fn desk(s: &Arc<Stand>) -> Desk {
    eravon_chain::patience::set_waits(Some(Duration::ZERO));
    eravon_cli::seam();
    let nodes: Vec<String> = (0..s.scene.nodes).map(|i| served(s, i, false)).collect();
    let logs = if s.scene.index { vec![served(s, 0, true)] } else { Vec::new() };
    let logs: Vec<&str> = logs.iter().map(String::as_str).collect();
    let chain = s.chain();
    let table = Table::new(chain, nodes).expect("a table").with_indexes(eravon_chain::table::Indexes::written(chain, &logs));
    let registries = vec![s.facts.get("registry").to_ascii_lowercase()];
    let t = Auto::web_roots().expect("a transport");
    Desk {
        cw: eravon_cands::wire::Wire { t: t.clone(), table: table.clone(), registries: registries.clone(), now: s.now() },
        w: Wire { t, table, source: Source::Inline, chain_id: chain, logic: eravon_literals::constants::STANDARD_TABLE.logic.to_ascii_lowercase(), registries },
        buyer: s.facts.get("buyer").to_ascii_lowercase(),
        now: s.now(),
        data: root().to_string(),
    }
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

fn check(s: &Arc<Stand>, l: &str) -> String {
    let d = desk(s);
    let _one = eravon_chain::action::open(None);
    let link = link_of(s, l);
    let listing = match buyer::posted_at(&d.w, &link) {
        Ok((b, _)) => b,
        Err(f) => return format!("not read: {}", named(f)),
    };
    let c = pp::PayChain { w: &d.w, cw: &d.cw, registry: Ok(()), buyer: &d.buyer, now: d.now, data: &d.data };
    match pp::verify_listing(&link, &listing, &d.buyer, Ok(&c), &pp::PayHooks::plain(pp::PayWords::default()), &|_| {}) {
        Ok(o) => page_said(&o),
        Err(e) => format!("refused: {}", e.name),
    }
}

fn pack(s: &Stand, o: &str) -> eravon_link::pack::Pack {
    eravon_link::pack::pack(s.facts.get(&format!("{o}.pack")).as_bytes()).expect("a pack")
}

fn sw(w: &Wire) -> eravon_watch::Wire<'_> {
    eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries }
}

fn paid(s: &Arc<Stand>, o: &str) -> String {
    use eravon_watch::poll::Budget;
    let d = desk(s);
    let _one = eravon_chain::action::open(None);
    let pk = pack(s, o);
    let w = d.w.listed(&pk.listing.logic);
    match buyer::budget_at(&sw(&w), &pk.instance, &pk.listing.token, eravon_standard::chain::CaseOf::Text(&pk.case_id), &pk.listing.order.amount) {
        Ok(Budget::Opened(p)) => format!("opened {p}"),
        Ok(Budget::Holds(h)) => format!("holds {}", h.to_dec()),
        Ok(Budget::Lacks { have, .. }) => format!("lacks, has {}", have.to_dec()),
        Err(f) => format!("unread: {}", named(f)),
    }
}

fn stands(s: &Arc<Stand>, o: &str) -> String {
    let d = desk(s);
    let _one = eravon_chain::action::open(None);
    let pk = pack(s, o);
    let (p, rc) = (&pk.listing, &pk.receipt);
    let w = d.w.listed(&p.logic);
    let o = eravon_cli::shared::order_of(p.terms_text.as_bytes(), rc.candidate, &rc.buyer_key, &rc.buyer_payout, rc.open_by, &rc.prev).expect("an order");
    let r = buyer::order_payable(&w, &d.data, &rc.buyer_key, p, &pk.instance, &rc.prev).and_then(|()| buyer::stands(&sw(&w), &p.bytes, p, &rc.buyer_key, rc.candidate, &Money::Held));
    if let Err(f) = r {
        return format!("stopped: {}", named(f));
    }
    let g = buyer::pay_gate(&sw(&w), &o);
    match g.refusal() {
        Some(r) if !g.pays() => format!("stopped: {}{}", r.name, if matches!(g, buyer::Gate::DepositShort(..)) { ", the deposit" } else { "" }),
        _ => "pays".into(),
    }
}

fn ready(s: &Arc<Stand>, l: &str) -> String {
    let d = desk(s);
    let _one = eravon_chain::action::open(None);
    let link = link_of(s, l);
    let (listing, _) = buyer::posted_at(&d.w, &link).expect("the listing is posted");
    let p = match eravon_link::link::resolve(&link, &listing).expect("it resolves") {
        eravon_link::link::Resolved::Listing(p) => *p,
        _ => panic!("a listing"),
    };
    let w = d.w.listed(&p.logic);
    let session = eravon_vault::session::Session::locked(&d.data);
    let go = || -> Result<String, Fault> {
        let open_by = eravon_cli::shared::open_by_at(p.order.expiry, p.order.open_window, d.now)?;
        let (trade, prev) = buyer::signing(&w, &d.data, &d.buyer, &p, buyer::series_prev(&d.data, &d.buyer, &d.buyer, &p, &buyer::live_on(&w, d.now)))?;
        let pick = buyer::key_pick(&session, &d.buyer, &w, &p, 0, &d.buyer, open_by, Some(d.now), &prev)?;
        buyer::sign_gate(&w, &listing, &p, &pick.address, 0)?;
        let o = eravon_cli::shared::order_of(p.terms_text.as_bytes(), 0, &pick.address, &d.buyer, pick.open_by, &prev)?;
        let g = buyer::pay_gate(&sw(&w), &o);
        if !g.signs() {
            let r = g.refusal().expect("a refusal");
            return Ok(format!("stopped: {}", r.name));
        }
        let short = g.refusal().filter(|_| !g.pays()).map(|r| r.name.clone());
        let seq = buyer::pool_seq_on(&w, &p, 0)?;
        Ok(format!("signs open-by={} prev={prev} begun={} seq={seq:?} at={} short={short:?}", pick.open_by, trade == eravon_standard::chain::Trade::Begun, pick.instance.to_ascii_lowercase()))
    };
    go().unwrap_or_else(|f| format!("stopped: {}", named(f)))
}

fn rows(s: &Arc<Stand>) -> String {
    let d = desk(s);
    let _one = eravon_chain::action::open(None);
    let me = d.buyer.clone();
    match eravon_orders::table::table_for(&d.data, &[me.clone()], &[me.clone()], eravon_scan::scan::Side::Buyer, &sw(&d.w), None) {
        Ok(t) => super::scenes::rows_said(&t.rows, t.unscanned.as_ref().map(|(n, _)| n.as_str())),
        Err((n, _)) => format!("unread: {n}"),
    }
}

pub const SIDE: Side = Side { check, paid, stands, ready, rows };

pub fn more(s: &Arc<Stand>) {
    let d = desk(s);
    let _one = eravon_chain::action::open(None);
    let (seller, buyer) = (s.facts.get("seller").to_ascii_lowercase(), d.buyer.clone());
    for who in [&seller, &buyer] {
        let _ = eravon_standard::chain::current(&d.w.t, &d.w.table, who);
        let _ = eravon_chain::read::balance(&d.w.t, &d.w.table, who, eravon_chain::seam::TAG_LATEST);
    }
    let head = eravon_chain::read::height(&d.w.t, &d.w.table).expect("a height").0;
    for n in head.saturating_sub(40)..=head {
        let _ = eravon_scan::scan::block_stamp(&d.w.t, &d.w.table, n);
    }
    let read = |listing: &eravon_link::listing::Listing| {
        let w = d.w.listed(&listing.logic);
        let c = pp::PayChain { w: &w, cw: &d.cw, registry: Ok(()), buyer: &d.buyer, now: d.now, data: &d.data };
        let _ = pp::candidates(&c, listing);
        for (who, word) in listing.judges.iter().map(|j| (&j.judge, &j.amanah_hash)) {
            let logs = eravon_cands::registry::logs_of(&d.cw, &[who.to_ascii_lowercase()]).expect("the records");
            let _ = eravon_cands::judge::in_case(&d.cw, &logs, who, word);
        }
        for who in listing.guilds.iter().map(|g| &g.address) {
            let logs = eravon_cands::registry::logs_of(&d.cw, &[who.to_ascii_lowercase()]).expect("the records");
            let _ = eravon_cands::guild::open(&d.cw, &logs, who);
        }
    };
    for o in ["ended", "opened", "unpaid"].iter().filter(|o| s.facts.0.contains_key(&format!("{o}.pack"))) {
        let pk = pack(s, o);
        read(&pk.listing);
        let w = d.w.listed(&pk.listing.logic);
        eravon_dispute::view::post_read(&sw(&w), &pk.instance, &pk.case_id).expect("a case read");
    }
    if s.facts.0.contains_key("plain.link") {
        let (b, _) = buyer::posted_at(&d.w, &link_of(s, "plain")).expect("posted");
        read(&eravon_link::listing::listing(&b).expect("a listing"));
    }
}
