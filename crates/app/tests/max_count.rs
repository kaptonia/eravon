#![cfg(unix)]

mod common;

use common::{Home, Ran, PHRASE, PIN};
use eravon_goods::draft::Draft;
use eravon_literals::literals as lit;

const NOW: &str = "1758412800";
const OP_USDC: &str = "0x0b2c639c533813f4aa9d7837caf62653d097ff85";

fn within<T>(h: &Home, f: impl FnOnce() -> T) -> T {
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("the vault opens in this process");
    let out = f();
    drop(s);
    eravon_store::writer::let_go(h.data_s());
    out
}

fn kept(h: &Home, id: &str) -> Draft {
    within(h, || eravon_goods::goods::load(h.data_s(), &h.address, id).expect("kept on disk"))
}

fn on_sale(h: &Home, id: &str) -> String {
    let body = format!(r#"{{"chainId":10,"hash":"0x{}","tx":"0x{}","v":"{}"}}"#, "11".repeat(32), "22".repeat(32), lit::DOC_LINK);
    let link = eravon_link::transport::encode_link(body.as_bytes());
    within(h, || {
        use eravon_store::{record::Kind, seam::Box_};
        let s = eravon_vault::store::open_write(h.data_s(), "t", 1_758_412_800).expect("the store opens");
        let rec = s.get(&h.address, Box_::Products, id).expect("the product");
        let mut fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| !["draft", "listed", "version", "pending", "linkState", "editing"].contains(&k.as_str())).cloned().collect();
        fields.extend([("draft", "false"), ("listed", "true"), ("version", "1")].map(|(k, v)| (k.to_string(), v.to_string())));
        s.put(&h.address, Kind::Product, id, &fields, &[], 1_758_412_800).expect("put on sale");
        let row = [("version", "1"), ("expiry", "1900000000"), ("link", link.as_str()), ("postedTx", "0x22"), ("postedHash", "0x11")].map(|(k, v)| (k.to_string(), v.to_string()));
        s.put(&h.address, Kind::Payload, &format!("listing-{id}-v1"), &row, &[("listing.json".into(), b"{}".to_vec())], 1_758_412_800).expect("its link kept");
        s.put(&h.address, Kind::TermsDocument, &format!("terms-{id}-v1"), &[], &[("terms.md".into(), b"{}".to_vec())], 1_758_412_800).expect("its terms kept");
    });
    link
}

fn piece<'a>(r: &'a Ran) -> &'a eravon::json::Value {
    r.out.member("group").and_then(|g| g.member("pieces")).and_then(|p| p.as_arr()).and_then(|p| p.first()).unwrap_or_else(|| panic!("a piece: {} {}", r.text, r.err))
}

#[test]
fn a_product_carries_its_own_limit_into_the_link_it_hands_out_and_one_without_is_as_it_was() {
    let mut h = Home::bare("goods-max-count");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address").to_ascii_lowercase();
    // SAFETY: this test binary holds one test; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    within(&h, || {
        eravon_vault::store::change_home(h.data_s(), &h.address, |home| {
            let c = eravon_seal::ground::Chain { nodes: vec!["http://127.0.0.1:9".to_string()], ..eravon_seal::ground::Chain::new(10, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) };
            eravon_vault::chains::put(home, c, eravon_vault::chains::Measured::default());
        })
        .expect("a chain with a node nobody answers")
    });
    let draft = h.root.join("draft.json");
    std::fs::write(&draft, format!(r#"{{"cands":[],"deliveryNote":"","description":"一件","ladder":[{{"name":"驳回","pct":"0"}},{{"name":"全额","pct":"100"}}],"name":"一人一份","price":"1","t1":"7","t2":"3","token":"{OP_USDC}","v":"eravon.goods.draft/1"}}"#)).expect("a draft");
    let draft = draft.to_str().expect("utf-8").to_string();
    let run = |verb: &str, id: &str, more: &[&str]| {
        let mut args = vec![verb, "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--id", id];
        if verb != "seller-product-show" && verb != "seller-product-qr" {
            args.extend(["--chain", "10"]);
        }
        if verb == "seller-product-new" {
            args.extend(["--draft-file", draft.as_str()]);
        }
        args.extend_from_slice(more);
        h.run(&args, |_| {})
    };

    let plain = run("seller-product-new", "p-plain", &[]);
    assert!(plain.code == 0 && !plain.text.contains("maxCount") && !plain.text.contains("\"call\""), "victim: a seller who set nothing and whose answers changed: {} {}", plain.text, plain.err);
    assert!(!String::from_utf8_lossy(&kept(&h, "p-plain").seal()).contains("maxCount"), "nothing is written for it");
    let one = run("seller-product-new", "p-one", &["--max-count", "1"]);
    assert_eq!((one.code, one.out.member("maxCount").and_then(|n| n.as_int())), (0, Some(1)), "{} {}", one.text, one.err);

    for bad in ["0", "11", "-1", "x", "", "1.5"] {
        let r = run("seller-product-edit", "p-one", &["--max-count", bad]);
        assert!(r.code != 0 && r.get("downToken") == "E_COUNT_FORM" && r.text.contains("1 to 10"), "{bad:?}: {} {}", r.text, r.err);
    }
    assert_eq!(kept(&h, "p-one").max_count, Some(1), "a refused one changes nothing");

    let link = on_sale(&h, "p-one");
    let shown = run("seller-product-show", "p-one", &[]);
    let call = format!("{}{}{}1", lit::PREFIX_LAUNCH, link.strip_prefix(lit::PREFIX_LINK_SCHEME).expect("a plain link"), lit::LAUNCH_MAX);
    let word = |r: &Ran, k: &str| piece(r).member(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    assert_eq!((word(&shown, "link"), word(&shown, "call")), (link.clone(), call.clone()), "victim: a seller whose link lets one buyer pay for ten: {}", shown.text);
    assert_eq!(piece(&shown).member("maxCount").and_then(|n| n.as_int()), Some(1));
    let split = eravon_cli::deskops::launch::split(&call);
    assert_eq!((split.link, split.max), (link.clone(), Some(Ok(1))), "the buyer's side reads it back");
    let png = h.root.join("one.png");
    let qr = run("seller-product-qr", "p-one", &["--out", png.to_str().expect("utf-8")]);
    assert_eq!((qr.code, qr.out.member("bytes").and_then(|n| n.as_int())), (0, i64::try_from(call.len()).ok().map(|n| n as _)), "the code carries the same: {} {}", qr.text, qr.err);

    let back = run("seller-product-edit", "p-one", &["--max-count", "10"]);
    assert_eq!(back.code, 0, "{} {}", back.text, back.err);
    assert!(kept(&h, "p-one").max_count.is_none() && !String::from_utf8_lossy(&kept(&h, "p-one").seal()).contains("maxCount"), "ten is as if never set");
    on_sale(&h, "p-plain");
    let shown = run("seller-product-show", "p-plain", &[]);
    assert!(word(&shown, "link") == link && !shown.text.contains("\"call\"") && !shown.text.contains("maxCount"), "{}", shown.text);
}
