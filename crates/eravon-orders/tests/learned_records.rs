use eravon_literals::constants as k7;
use eravon_scan::scan::Side;
use eravon_store::record::Kind;
use eravon_store::vault::Seat;
use eravon_watch::order::{self, Order, State};

const NOW: u64 = 1_790_000_000;
const PIN: &str = "48261537";
const PHRASE: &str = "test test test test test test test test test test test junk";
const SELLER: &str = "0x98e503f35d0a019cb0a251ad243a4ccfcf371f46";

fn case(n: u64) -> String {
    format!("0x{n:064x}")
}

fn at(logic: &str, case_id: &str) -> String {
    eravon_standard::chain::instance_at(logic, &eravon_standard::order::b32_of("case", case_id).expect("an id")).to_ascii_lowercase()
}

fn stray(n: u8) -> String {
    format!("0x{}", format!("{n:02x}").repeat(20))
}

fn order(id: &str, case_id: &str, instance: &str, source: &str, logic: Option<&str>) -> Order {
    let none = String::new;
    let mut o = Order { id: id.into(), case_id: case_id.into(), instance: instance.into(), buyer_key: stray(0x33), buyer_payout: none(), verdict: none(), token: none(), need: "1000".into(), open_by: 0, candidate: 0, expiry: 0, state: State::Deployed, balance: none(), gap: none(), note: none(), notice: none(), notice_at: 0, deploy_tx: none(), expire_tx: none(), source: source.into(), opened: 7, extra: Vec::new() };
    o.set_chain(1);
    if let Some(l) = logic {
        o.set_extra(order::LOGIC, l);
    }
    o
}

#[test]
fn a_record_learned_from_the_chain_or_an_import_is_listed_only_at_its_cases_address() {
    let dir = std::env::temp_dir().join(format!("orders-learned-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the machine directory");
    let data = dir.display().to_string();
    eravon_store::writer::machine_at(Some(std::path::PathBuf::from(format!("{data}-machine"))));
    eravon_vault::kdf::set_light(None);
    eravon_vault::records::bind(&data).expect("the run binds its machine directory");
    eravon_vault::onboard::land(&data, eravon_vault::onboard::Mode::First, Seat::Seller, "主钥", false, eravon_vault::onboard::Source::Words(PHRASE), PIN, None, None, NOW).expect("a first run");
    let mut session = eravon_vault::session::Session::locked(&data);
    session.unlock(PIN).expect("unlocks");
    let me = SELLER.to_string();
    let (now, first, own) = (k7::STANDARD_TABLE.logic, k7::FIRST_MAINNET.logic, "0x1111111111111111111111111111111111111111");

    for o in [
        order("real", &case(1), &at(now, &case(1)), "scan", None),
        order("former", &case(2), &at(first, &case(2)), "scan", None),
        order("forged", &case(3), &stray(0x41), "scan", None),
        order("copied", &case(1), &stray(0x42), "scan", None),
        order("by-hand", &case(4), &at(own, &case(4)), "scan", Some(own)),
        order("pasted", &case(5), &stray(0x43), "paste", None),
    ] {
        order::save(&data, "eravon-test", NOW, &me, &o, &[]).expect("kept");
    }
    let listed = |side: Side| {
        let mut v: Vec<String> = eravon_orders::table::disk_cases(&data, std::slice::from_ref(&me), side).expect("the records read").into_iter().map(|c| c.instance).collect();
        v.sort();
        v
    };
    let mut want = vec![at(now, &case(1)), at(first, &case(2)), at(own, &case(4)), stray(0x43)];
    want.sort();
    assert_eq!(listed(Side::Seller), want, "victim: a seller whose list still shows, after upgrading, a sale an account that is no case put there");

    let s = eravon_vault::store::open_write(&data, "eravon-test", NOW).expect("writable");
    let f = |k: &str, v: &str| (k.to_string(), v.to_string());
    let put = |id: &str, case_id: &str, instance: &str| {
        s.put(&me, Kind::OrderFile, id, &[f("instance", instance), f("mode", "key"), f("caseId", case_id), f(order::CHAIN, "1")], &[], NOW).expect("the order file");
    };
    put("b-real", &case(6), &at(now, &case(6)));
    put("b-forged", &case(7), &stray(0x44));
    put("b-no-case", "", &stray(0x45));
    drop(s);
    assert_eq!(listed(Side::Buyer), vec![at(now, &case(6))], "victim: a buyer whose restored orders include one an account that is no case put there");
    let kept: Vec<String> = eravon_orders::table::known(&data, std::slice::from_ref(&me), Side::Buyer).expect("known").into_iter().map(|k| k.instance).collect();
    assert!(kept.contains(&stray(0x45)), "an order kept with no case id is still the holder's order: {kept:?}");
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(format!("{data}-machine")).ok();
}
