mod common;

use std::path::{Path, PathBuf};

use common::{Home, PIN};

const NOW: &str = "1758413000";
const OLD_ID: &str = "p1758412900";

fn record_of(dir: &Path) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(x) = record_of(&p) {
                return Some(x);
            }
        } else if p.file_name().is_some_and(|n| n == "record.product") {
            return Some(p);
        }
    }
    None
}

fn row_of(list: &common::Ran) -> eravon::json::Value {
    match list.out.member("products") {
        Some(eravon::json::Value::Arr(a)) => a.iter().find(|r| r.member("id").and_then(|x| x.as_str()) == Some(OLD_ID)).cloned().expect("the old product is listed"),
        _ => panic!("the list answers its products: {}", list.text),
    }
}

#[test]
fn a_product_the_earlier_release_wrote_reads_as_its_own_group_unchanged_and_keeps_its_cells_once_a_second_chain_lands() {
    let mut h = Home::bare("old-bytes");
    h.lay_released("tests/fixtures/earlier-home");
    h.address = "0x98e503f35d0a019cb0a251ad243a4ccfcf371f46".into();
    let record = record_of(&h.data).expect("the old product record is on disk");
    let before = std::fs::read(&record).expect("readable");
    let list = |h: &Home| h.run(&["seller-product-list", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN], |_| {});
    let first = list(&h);
    assert_eq!(first.code, 0, "{} {}", first.text, first.err);
    let row = row_of(&first);
    let cell = |r: &eravon::json::Value, k: &str| r.member(k).map(|x| x.as_str().map_or_else(|| String::from_utf8_lossy(&eravon::json::canon_bytes(x)).into_owned(), str::to_string)).unwrap_or_default();
    assert_eq!((cell(&row, "group"), cell(&row, "chainId")), (OLD_ID.to_string(), "1".to_string()), "a record from before is a group of one on the home's chain: {}", first.text);
    let live = |h: &Home| h.run(&["seller-product-live", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--id", OLD_ID], |_| {}).out;
    let old = live(&h);
    assert_eq!((cell(&old, "name"), cell(&old, "price"), cell(&old, "description")), ("旧版存下的商品".to_string(), "12.5".to_string(), "零点一版写的说明".to_string()), "the old draft's cells read back");
    let show = h.run(&["seller-product-show", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--id", OLD_ID], |_| {});
    assert_eq!(show.code, 0, "{}", show.text);
    assert_eq!(std::fs::read(&record).expect("readable"), before, "victim: an upgraded seller whose old product is rewritten by a read");
    // SAFETY: this test is the only one in its process; the in-process writes below take the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    eravon_cli::deskops::chain::stamp_first(h.data_s(), "t", 1_758_413_100, &h.address).expect("the add-chain step stamps what has no chain");
    eravon_store::writer::let_go(h.data_s());
    eravon_vault::store::change_home(h.data_s(), &h.address, |s| {
        let c = eravon_seal::ground::Chain { nodes: vec!["http://127.0.0.1:9".into()], ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_SEPOLIA) };
        eravon_vault::chains::put(s, c, eravon_vault::chains::Measured::default());
    })
    .expect("a second chain");
    eravon_store::writer::let_go(h.data_s());
    let after = row_of(&list(&h));
    assert_eq!((cell(&after, "group"), cell(&after, "chainId")), (OLD_ID.to_string(), "1".to_string()), "the old product stays a group of one on its first chain once a second lands");
    let kept = live(&h);
    for k in ["name", "price", "description", "draft", "ladder"] {
        assert_eq!(cell(&kept, k), cell(&old, k), "{k} is kept once the home has two chains");
    }
}
