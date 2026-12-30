mod common;

use common::*;
use eravon_cli::fault::Fault;
use eravon_wallet::send::{Ask, Held};

const TO: &str = "0x00000000000000000000000000000000000000b0";
const ORACLE: &str = "0x420000000000000000000000000000000000000f";
const HAD: u128 = 5_000_000_000_000_000;
const L1: u128 = 1_000_000_000_000;

fn scene(h: &Home, chain: u64) -> Scene {
    Scene { chain: Some(chain), natives: vec![(h.address.to_ascii_lowercase(), format!("\"0x{HAD:x}\""))], call: Some(format!("{L1:064x}")), codes: vec![ORACLE.into()], ..Scene::default() }
}

fn wire(chain: u64, nodes: &[&Node]) -> eravon_cli::shared::Wire {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    eravon_cli::shared::Wire {
        t: eravon_chain::transport::Auto::web_roots().expect("a transport"),
        table: eravon_chain::table::Table::new(chain, nodes.iter().map(|n| n.url.clone()).collect()).expect("a table"),
        source: eravon_cli::home::Source::Inline,
        chain_id: chain,
        logic: String::new(),
        registries: Vec::new(),
    }
}

fn all_of_the_ether(h: &Home, n: &Node) -> Ran {
    h.run(&["buyer-wallet-send", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--endpoint", &n.url, "--chain", "10", "--to", TO, "--send", "true", "--wait", "0", "--passcode", PIN], |_| {})
}

fn token_send(h: &Home, w: &eravon_cli::shared::Wire, s: &eravon_vault::session::Session, amount: Option<&str>, held: &dyn Fn(&str) -> eravon_cli::fault::R<Held>) -> Result<eravon::json::Value, Fault> {
    let mut args = vec![("to", TO), ("token", TOKEN)];
    args.extend(amount.map(|a| ("amount", a)));
    let f = eravon_cli::shared::Flags::named(&args);
    let k = eravon_wallet::tx::Keep { data: h.data_s(), writer: "t", owner: &h.address };
    let again = || Ok(eravon_cli::shared::Wire { t: w.t.clone(), table: w.table.clone(), source: eravon_cli::home::Source::Inline, chain_id: w.chain_id, logic: String::new(), registries: Vec::new() });
    eravon_wallet::send::send_out(&k, &again, s, &h.address, &Ask { flags: &f, seller: false, vouched: true, held, all_shown: false }, &|| true).map(|d| answer(&eravon_literals::json::write(&eravon_cli::answer::ok(d.rows))))
}

#[test]
fn all_leaves_what_is_owed_to_paid_orders_and_a_short_fee_is_said_as_one() {
    let h = Home::new("send-all");
    let n = node();
    n.set(scene(&h, 10));
    let r = all_of_the_ether(&h, &n);
    assert_eq!((r.code, n.broadcasts()), (0, 1), "{} {}", r.text, r.err);
    let amount: u128 = r.get("amount").parse().expect("an amount");
    let fees = eravon_chain::send::Fees::of_raw(&n.raws.lock().unwrap()[0]).expect("fees");
    assert_eq!(HAD - amount, fees.with_data(L1).emptying().cap_wei(), "victim: a person moving all their ETH out who is turned away, or left with a transaction that hangs, because the layer fee rose");

    let short = "insufficient funds for gas * price + value: address 0x00000000000000000000000000000000000000a1 have 5 want 9";
    let h = Home::new("send-all-short");
    let n = node();
    n.set(Scene { refuse: true, refused_with: Some(short.into()), ..scene(&h, 10) });
    let r = all_of_the_ether(&h, &n);
    assert_eq!(n.broadcasts(), 1, "{}", r.text);
    assert!(r.code != 0 && r.get("reason") != "E_UNREACHABLE" && r.get("detail").contains('5') && r.get("detail").contains('9'), "victim: a person whose balance is short, told that no node answers: {} {}", r.text, r.err);

    let n = node();
    n.set(Scene { refuse: true, codes: Vec::new(), ..scene(&h, 10) });
    let r = all_of_the_ether(&h, &n);
    assert_eq!(n.broadcasts(), 1, "with no layer fee there is nothing to leave more of: {}", r.text);
    assert_eq!(r.get("detail").contains("insufficient funds"), false, "said as a short balance though the node gave no numbers: {}", r.text);

    let (a, b) = (node(), node());
    a.set(Scene { refuse: true, refused_with: Some(short.into()), ..scene(&h, 10) });
    b.set(Scene { refuse: true, refused_with: Some("daily request limit exceeded".into()), ..scene(&h, 10) });
    let w = wire(10, &[&a, &b]);
    let got = eravon_chain::sending::send_everywhere_said(&w.t, &w.table, &[1, 2, 3], &format!("0x{:064x}", 7));
    assert!(matches!(&got, Err(eravon_chain::sending::Unsent::Refused(each)) if each.iter().any(|(_, f)| f.detail().contains("insufficient funds"))), "a node over its limit took nothing either: {got:?}");
    b.set(Scene { fail: vec!["eth_sendRawTransaction"], ..scene(&h, 10) });
    let got = eravon_chain::sending::send_everywhere_said(&w.t, &w.table, &[1, 2, 3], &format!("0x{:064x}", 7));
    assert!(matches!(got, Err(eravon_chain::sending::Unsent::Failed(_))), "victim: a person told nothing was sent while a node that broke off may hold it: {got:?}");

    // SAFETY: this test is the only one in its process; every read below takes the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    let s = eravon_vault::session::Session::locked(h.data_s());
    let n = node();
    n.set(Scene { call: Some(format!("{:064x}", 1000)), ..scene(&h, 31_337) });
    let w = wire(31_337, &[&n]);
    let two = |_: &str| Ok(Held { sum: eravon_terms::u256::U256::from_u64(300), orders: vec!["o-1".into(), "o-2".into()] });
    let says = |v: &eravon::json::Value, k: &str| v.member(k).and_then(|x| x.as_str().map(str::to_string));
    let all = token_send(&h, &w, &s, None, &two).expect("all");
    assert_eq!((says(&all, "amount").as_deref(), says(&all, "depositsKept").as_deref()), (Some("700"), Some("300")), "victim: a seller whose move-out takes the deposits two paid orders still wait for: {all:?}");
    assert!(all.member("depositsMoved").is_none());
    let held = two("").expect("held").sum;
    let everywhere = [
        eravon_wallet::send::sendable(&w, &h.address, Some(TOKEN), TO, &held).expect("the window's all"),
        eravon_wallet::swap::all_of(&w, &h.address, Some(TOKEN), None, &held).expect("the swap's all"),
        eravon_wallet::cross::available(&w, &h.address, TOKEN, &held).expect("the bridge's all").0,
    ];
    assert!(everywhere.iter().all(|x| x.to_dec() == "700"), "one amount in the window, a command, a swap and a bridge: {everywhere:?}");
    let whole = |_: &str| Ok(Held { sum: eravon_terms::u256::U256::from_u64(1000), orders: vec!["o-1".into()] });
    let none = token_send(&h, &w, &s, None, &whole).expect_err("nothing beside the deposits");
    assert!(matches!(&none, Fault::Down { token, .. } if token == eravon_wallet::send::E_P7_DEPOSITS_ONLY), "victim: a seller told to send coins to an address that holds them: {none:?}");
    let within = token_send(&h, &w, &s, Some("700"), &two).expect("within");
    assert!(within.member("depositsMoved").is_none(), "{within:?}");
    let into = token_send(&h, &w, &s, Some("701"), &two).expect("an amount written out is the person's to choose");
    let said = format!("{:?}", into.member("depositsMoved"));
    assert!(said.contains("o-1") && said.contains("o-2"), "and the orders whose deposit it takes are named: {into:?}");
    let unread = |_: &str| Err(Fault::Io("no node".into()));
    assert!(token_send(&h, &w, &s, None, &unread).is_err(), "all of an unknown rest is not guessed");
    let small = token_send(&h, &w, &s, Some("5"), &unread).expect("victim: a person whose written amount waits on a read it does not need");
    assert!(says(&small, "depositsUnread").is_some_and(|d| d.contains("no node")), "and it is said that nobody could tell whose deposit it takes: {small:?}");
    n.set(Scene { chain: Some(1), call: Some(format!("{:064x}", 1000)), ..scene(&h, 1) });
    let main = wire(1, &[&n]);
    let unwrapped = |amount: Option<&str>, held: &dyn Fn(&str) -> eravon_cli::fault::R<Held>| {
        let args: Vec<(&str, &str)> = amount.map(|a| ("amount", a)).into_iter().collect();
        let f = eravon_cli::shared::Flags::named(&args);
        let k = eravon_wallet::tx::Keep { data: h.data_s(), writer: "t", owner: &h.address };
        eravon_wallet::swap::wrap_out(&k, &main, &s, &h.address, &f, true, held, &|| true).map(|d| answer(&eravon_literals::json::write(&eravon_cli::answer::ok(d.rows))))
    };
    let all = unwrapped(None, &two).expect("all");
    assert_eq!((says(&all, "amount").as_deref(), says(&all, "depositsKept").as_deref()), (Some("700"), Some("300")), "victim: a seller paid in WETH who unwraps it all and whose paid orders can no longer open: {all:?}");
    let into = unwrapped(Some("701"), &two).expect("written out");
    assert!(format!("{:?}", into.member("depositsMoved")).contains("o-2"), "{into:?}");
    assert!(unwrapped(None, &unread).is_err() && unwrapped(Some("5"), &unread).is_ok());
    ether_shown_as_all(&h);
}

fn ether_shown_as_all(h: &Home) {
    const NEW: &str = "0x00000000000000000000000000000000000000b8";
    let n = node();
    n.set(scene(h, 10));
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let s = eravon_vault::session::Session::borrowed(h.data_s()).expect("open");
    let w = wire(10, &[&n]);
    let room = eravon_wallet::send::room(&w, &h.address, None, NEW, &eravon_terms::u256::U256::ZERO).expect("all");
    let have = eravon_terms::u256::U256::from_dec(&eravon_chain::read::balance(&w.t, &w.table, &h.address, "latest").expect("a balance").0).expect("a figure");
    assert_eq!((room.all.overflowing_add(&room.kept), room.kept.is_zero()), ((have, false), false), "victim: a person sending again right after a send, shown a fee of 180 septillion dollars from a balance and an All read at two moments");
    let shown = room.all.to_dec();
    let send = |amount: &str, all_shown: bool| {
        let f = eravon_cli::shared::Flags::named(&[("to", NEW), ("amount", amount), ("send", "true"), ("wait", "0")]);
        let k = eravon_wallet::tx::Keep { data: h.data_s(), writer: "t", owner: &h.address };
        let again = || Ok(eravon_cli::shared::Wire { t: w.t.clone(), table: w.table.clone(), source: eravon_cli::home::Source::Inline, chain_id: w.chain_id, logic: String::new(), registries: Vec::new() });
        eravon_wallet::send::send_out(&k, &again, &s, &h.address, &Ask { flags: &f, seller: false, vouched: true, held: &|_| Ok(Held::default()), all_shown }, &|| true)
    };
    n.set(Scene { call: Some(format!("{:064x}", L1 * 11 / 10)), ..scene(h, 10) });
    let went = send(&shown, true).unwrap_or_else(|e| panic!("victim: a person who pressed All in the window and is turned away for a hair of a layer fee: {e:?}")).sent.expect("sent");
    let (went, shown): (u128, u128) = (went.amount.parse().expect("an amount"), shown.parse().expect("an amount"));
    assert!(went < shown && shown - went < shown / 100, "never more than was shown, and hardly less: {went} of {shown}");
    n.set(Scene { refuse: true, ..scene(h, 10) });
    let before = n.broadcasts();
    assert!(send("5", false).is_err());
    assert_eq!(n.broadcasts() - before, 1, "an amount a person wrote is never changed for them");
}
