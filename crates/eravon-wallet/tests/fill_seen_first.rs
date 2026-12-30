use eravon_cli::shared::Wire;
use eravon_literals::constants as k7;
use eravon_store::settings::Flow;
use eravon_wallet::{ahead, flows, gasless};

#[test]
fn a_fill_another_look_already_wrote_down_is_a_fill() {
    let (data, now) = (eravon_vault::testing::fresh(), 1_790_000_000);
    let mut v = eravon_vault::vault::create("48261537", eravon_store::vault::Seat::Buyer, "主钥", None, now).expect("a vault");
    v.write(&data).expect("on disk");
    let mut s = eravon_vault::session::Session::locked(&data);
    s.unlock("48261537").expect("it opens");
    let me = v.address.clone();
    let me = me.as_str();
    let st = eravon_vault::store::open_write(&data, "t", now).expect("writable");
    st.init(&eravon_store::settings::Global::default()).expect("the settings");
    st.init_identity(me, now).expect("the identity");
    drop(st);
    let mut f = Flow { id: "g1".into(), kind: k7::FLOW_GASLESS.into(), from: 8453, to: 8453, key: me.into(), ..Flow::default() };
    f.put(gasless::KEEP_ENDED, "filled");
    flows::begin(&data, me, f).expect("the record");
    let wires = |_: u64| -> Result<Wire, String> { Err("no node in this test".into()) };
    let k = eravon_wallet::tx::Keep { data: &data, writer: "t", owner: me };
    let got = ahead::turn_on(&k, &wires, &s, me, "g1", 0, &|| true).expect("looked");
    assert!(matches!(got, Some(ahead::Got::Filled(_))), "victim: a buyer whose USDC was exchanged, told it was not used, and whose step was never sent: {got:?}");
}
