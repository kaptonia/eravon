use super::bench::{address, case_at, CASE_ID, SELLER};
use super::bench_chain::stub::{Parties, Stub};
use super::bench_live::FLAG;
use super::door_live::{alone, alone_with, word, Door};
use eravon_store::vault::Seat;

const OTHER: &str = "0x00000000000000000000000000000000000000c2";
const NEXT: &str = "0x00000000000000000000000000000000000000c3";

fn name(test: &str) -> String {
    format!("house::post::nodes_live::{test}")
}

fn usdc() -> String {
    eravon_vault::tokens::on_chain(&eravon_vault::tokens::factory(), 1).into_iter().find(|t| t.label == "USDC").expect("shipped").address
}

fn beside(s: &Door) -> Stub {
    let case_id = eravon_standard::order::b32_of("case", &format!("0x{:0>64}", CASE_ID.trim_start_matches("0x"))).expect("a case id");
    Stub::start(Parties { seller: address(&SELLER), buyer: s.d.b.me.clone(), sender: s.d.b.me.clone(), instance: case_at().into(), case_id })
}

fn carried_args(seat: Seat, verb: &str, coin: &str) -> Vec<(&'static str, String)> {
    let of = |v: &[(&'static str, &str)]| [("chain", "1"), ("send", "false")].iter().chain(v).map(|(k, x)| (*k, x.to_string())).collect::<Vec<_>>();
    match verb {
        "wallet-send" if seat == Seat::Seller => of(&[("to", OTHER), ("to-again", OTHER), ("token", coin), ("amount", "1")]),
        "wallet-send" => of(&[("to", OTHER), ("token", coin), ("amount", "1")]),
        "withdraw-to" => of(&[("to", OTHER), ("amount", "1")]),
        "wallet-quote" => of(&[("from-token", coin), ("amount", "1")]).into_iter().filter(|(k, _)| *k != "send").collect(),
        "wallet-swap" => of(&[("from-token", coin), ("amount", "1")]),
        "wallet-wrap" | "wallet-unwrap" => of(&[("amount", "1")]),
        "wallet-allowance-revoke" => of(&[("token", coin)]),
        other => panic!("{other} is said to take the node given to it, and nothing here shows it"),
    }
}

#[test]
fn a_seller_verb_the_open_desktop_takes_a_node_for_asks_that_node_and_none_of_its_own() {
    if alone(&name("a_seller_verb_the_open_desktop_takes_a_node_for_asks_that_node_and_none_of_its_own"), FLAG) {
        carried_on(Seat::Seller);
    }
}

#[test]
fn a_buyer_verb_the_open_desktop_takes_a_node_for_asks_that_node_and_none_of_its_own() {
    if alone(&name("a_buyer_verb_the_open_desktop_takes_a_node_for_asks_that_node_and_none_of_its_own"), FLAG) {
        carried_on(Seat::Buyer);
    }
}

fn carried_on(seat: Seat) {
    let coin = usdc();
    let mut off = Vec::new();
    let mut s = Door::open("carried", seat);
    if seat == Seat::Seller {
        use eravon_vault::{identity, key::Secret, register, roles::Role};
        let row = register::change(|reg| identity::add_existing(reg, &Secret::take([0x53; 32]).expect("a key"), Role::Author, false, "")).expect("listed");
        let old = row.home(Role::Author).expect("a home");
        let data = s.d.b.data.clone();
        register::change_listed(|reg| Ok(identity::rehome(reg, &old, std::path::Path::new(&data)))).expect("the register follows");
        let me = row.address(Role::Author).expect("a key").hex().to_ascii_lowercase();
        eravon_vault::store::open_write(&data, crate::house::seam::WRITER, super::bench::NOW).expect("the store opens").init_identity(&me, super::bench::NOW).expect("the seller is in the store");
        eravon_vault::store::found_home(&data, &me, 1, false).expect("a home on chain 1");
        eravon_vault::store::write_endpoints(&data, &me, std::slice::from_ref(&s.d.chain.url)).expect("its own node");
        s.sh.desk.addr = me;
        s.sh.desk.sh.wallet = None;
    }
    let given = beside(&s);
    for verb in eravon_cli::deskport::CARRIED {
        if !eravon_cli::deskport::routed(seat, verb) {
            continue;
        }
        let own = carried_args(seat, verb, &coin);
        let mut args: Vec<(&str, &str)> = own.iter().map(|(k, v)| (*k, v.as_str())).collect();
        args.push(("endpoint", &given.url));
        s.quiet();
        let first = s.ask(verb, &args);
        s.quiet();
        s.d.chain.on(|t| t.down = true);
        let there = given.on(|t| t.asked);
        let alone = s.ask(verb, &args);
        let there = given.on(|t| t.asked) - there;
        s.quiet();
        s.d.chain.on(|t| t.down = false);
        let said = format!("{} {verb}: the one given was asked {there}; its own gone, {alone:?}; there, {first:?}", seat.word());
        eprintln!("CARRIED {said}");
        if there == 0 || alone != first || word(&alone, "token") == "E_ARGS" || word(&alone, "token") == "E_V_ARG" || word(&alone, "downToken") == "E_APP_NO_KEY" {
            off.push(said);
        }
    }
    assert!(off.is_empty(), "victim: a script that names a node for one command, answered in part by the node it meant to leave: {off:#?}");
}

#[test]
fn a_status_that_tries_the_stations_is_not_one_that_goes_out_nowhere() {
    let asks = |v: Option<&str>| eravon_cli::deskport::asks_nodes("message-status", &v.map(|v| ("check".to_string(), v.to_string())).into_iter().collect::<Vec<_>>());
    assert!(asks(Some("true")), "victim: a person trying a proxy, told the stations answer by it while the desktop used its own");
    assert!(!asks(None) && !asks(Some("false")));
}

fn quiet_args(verb: &str, more: &Quiet) -> Vec<(&'static str, String)> {
    let of = |v: &[(&'static str, &str)]| v.iter().map(|(k, x)| (*k, x.to_string())).collect::<Vec<_>>();
    match verb {
        "book-list" | "chain-list" | "self-check" | "home-measure" | "message-status" | "shipto-list" => Vec::new(),
        "book-rename" => of(&[("to", OTHER), ("label", "b")]),
        "book-readdress" => of(&[("was", OTHER), ("to", NEXT)]),
        "book-remove" => of(&[("to", NEXT)]),
        "chain-home" => of(&[("chain", "1")]),
        "face-consent" => of(&[("identity", "0x1111111111111111111111111111111111111111"), ("role", "eravon-buyer")]),
        "message-mute" => of(&[("instance", case_at()), ("on", "true")]),
        "message-read" => of(&[("instance", case_at()), ("line", "all")]),
        "settings-endpoints" => of(&[("chain", "1"), ("nodes", &more.node)]),
        "settings-log-asks" => of(&[("asks", "7")]),
        "shipto-add" => of(&[("label", "h"), ("name", "n"), ("country", "GB"), ("phone", "+44 20 7946 0000"), ("line1", "x"), ("city", "London"), ("postcode", "SW1A 1AA")]),
        "shipto-edit" => of(&[("label", "h"), ("name", "m")]),
        "shipto-show" | "shipto-remove" => of(&[("label", "h")]),
        "settings-log-index-add" | "settings-log-index-remove" => of(&[("chain", "1"), ("url", "https://index.example")]),
        "settings-rest-add" => of(&[("chain", "1"), ("base", "https://localhost:19003/v2/api"), ("rest-key-file", &more.key)]),
        "settings-rest-remove" => of(&[("chain", "1"), ("base", "https://localhost:19003/v2/api")]),
        "settings-rest-mode" => of(&[("on", "false")]),
        "settings-update-check" | "settings-update-fetch" | "settings-update-small" => of(&[("on", "true")]),
        "home-change" | "home-move" => of(&[("new-home", &more.moved)]),
        other => panic!("{other} is said to go out nowhere, and nothing here shows it"),
    }
}

struct Quiet {
    node: String,
    key: String,
    moved: String,
}

#[test]
fn a_verb_said_to_go_out_nowhere_goes_out_nowhere_whatever_node_and_proxy_it_is_given() {
    let asked = std::env::temp_dir().join(format!("eravon-asked-{}", std::process::id()));
    if !alone_with(&name("a_verb_said_to_go_out_nowhere_goes_out_nowhere_whatever_node_and_proxy_it_is_given"), FLAG, &[(eravon::asks::VAR, asked)]) {
        return;
    }
    let asked = std::path::PathBuf::from(std::env::var_os(eravon::asks::VAR).expect("given to the child"));
    crate::cli_port::asks::install();
    let mut s = Door::open("quiet", Seat::Buyer);
    let (given, way) = (beside(&s), beside(&s));
    let key = s.d.b.root.join("rest.key");
    std::fs::write(&key, "K").expect("a key file");
    let more = Quiet { node: s.d.chain.url.clone(), key: key.display().to_string(), moved: s.d.b.root.join("moved").display().to_string() };
    let added = s.ask("book-add", &[("to", OTHER), ("label", "a")]);
    assert_eq!(super::door_live::flag(&added, "ok"), Some(true), "{added:?}");
    let count = || std::fs::read_to_string(&asked).map(|t| t.lines().count()).unwrap_or(0);
    assert!(count() > 0, "what goes out is written down here");
    let mut off = Vec::new();
    let mut order = eravon_cli::deskport::QUIET.to_vec();
    order.sort_by_key(|v| match *v {
        "book-list" => 0,
        "book-rename" => 1,
        "book-readdress" => 2,
        "book-remove" => 3,
        "shipto-add" => 4,
        "shipto-remove" => 6,
        "home-move" => 9,
        "home-change" => 10,
        _ => 5,
    });
    for verb in order {
        let own = quiet_args(verb, &more);
        let mut args: Vec<(&str, &str)> = own.iter().map(|(k, v)| (*k, v.as_str())).collect();
        args.extend([("endpoint", given.url.as_str()), ("proxy", way.url.as_str())]);
        let mut last = String::new();
        let clean = (0..3).any(|_| {
            s.quiet();
            let (home, before) = (s.d.chain.on(|t| t.asked), count());
            let v = s.ask(verb, &args);
            s.quiet();
            let (home, out) = (s.d.chain.on(|t| t.asked) - home, count() - before);
            let lines = std::fs::read_to_string(&asked).unwrap_or_default().lines().skip(before).take(3).collect::<Vec<_>>().join(" ");
            last = format!("{verb}: went out {out}, its own node {home}, {v:?} {lines}");
            assert_ne!(word(&v, "token"), "E_ARGS", "{last}");
            out == 0 && home == 0
        });
        eprintln!("QUIET {last}");
        if !clean {
            off.push(last);
        }
    }
    let _ = std::fs::remove_file(&asked);
    assert_eq!((given.on(|t| t.asked), way.on(|t| t.asked)), (0, 0));
    assert!(off.is_empty(), "victim: one whose proxy is dropped with nothing said, by a verb that does go out: {off:#?}");
}
