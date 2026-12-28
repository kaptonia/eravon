mod common;

use common::board::{Shop, Signed, shop};
use common::bundle::{Cup, acts, cup, ids, import, pack, publish, rows, sign_by_hand};
use eravon_galeed::Value;
use eravon_goods::goods;
use eravon_store::{record::Kind, seam::Box_};

const OWN: &str = "0x00000000000000000000000000000000000000e5";

fn changed(r: &common::Ran, i: usize) -> Vec<String> {
    rows(r, "products")[i].member("changed").and_then(|c| c.as_arr()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

fn up(s: &Shop, r: &common::Ran, nonce: u64) -> Vec<Signed> {
    let v = ids(r).iter().enumerate().map(|(i, id)| sign_by_hand(s, id, 1, nonce + i as u64)).collect();
    let p = publish(s, &r.get("fingerprint"));
    assert!(p.code == 0 && p.text.contains("\"done\":true"), "{} {}", p.text, p.err);
    v
}

fn paid(s: &Shop, terms_hash: &str) {
    use eravon_watch::order::{self, Order, State};
    let t = |k: &str, v: &str| (k.to_string(), Value::Str(v.into()));
    let buyer = "0x00000000000000000000000000000000000000c1";
    let mut m = vec![t("v", "eravon.receipt/1"), t("termsHash", terms_hash), ("candidate".into(), Value::Int(0)), t("buyerKey", buyer), t("buyerPayout", buyer), ("openBy".into(), Value::Int(1_758_420_000)), t("prev", &format!("0x{}", "0".repeat(40))), t("sig", "")];
    m.sort_by(|a, b| a.0.cmp(&b.0));
    let receipt = eravon_galeed::canon::canonical(&Value::Obj(m)).expect("canonical");
    let none = String::new;
    let o = Order { id: "o1".into(), case_id: none(), instance: none(), buyer_key: buyer.into(), buyer_payout: buyer.into(), verdict: none(), token: none(), need: none(), open_by: 1_758_420_000, candidate: 0, expiry: 0, state: State::Ready, balance: none(), gap: none(), note: none(), notice: none(), notice_at: 0, deploy_tx: none(), expire_tx: none(), source: none(), opened: 0, extra: Vec::new() };
    order::save(s.h.data_s(), "t", 1_758_413_000, &s.h.address, &o, &[(order::part_receipt(), receipt)]).expect("the paid order is kept");
    eravon_store::writer::let_go(s.h.data_s());
}

#[test]
fn a_bundle_leaves_to_the_seller_what_is_the_sellers() {
    let s = shop();
    let me = s.h.address.clone();
    let posts = || {
        let next = s.next_posts().len();
        s.board.lock().unwrap().posts.len() - next
    };
    let load = |id: &str| goods::load(s.h.data_s(), &me, id).expect("what is on sale");
    let limited = |price: &'static str, more: &'static str| Cup { key: "red", price, more };
    const FIVE: &str = r#","limitOrders":true,"maxOrders":5"#;
    const NINE: &str = r#","limitOrders":true,"maxOrders":9"#;

    let first = import(&s, &pack(&s, "l1", "lim.example", true, &[limited("12", FIVE)]), &[]);
    let red = ids(&first).remove(0);
    let old = up(&s, &first, 30).remove(0);
    assert_eq!(posts(), 1);
    let left = s.run("seller-product-left", &["--id", &red, "--orders-left", "2"]);
    assert_eq!(left.code, 0, "{} {}", left.text, left.err);
    let again = import(&s, &pack(&s, "l2", "lim.example", true, &[limited("12", FIVE)]), &[]);
    assert_eq!((acts(&again), load(&red).cap()), (vec!["same".to_string()], 2), "victim: a seller whose sold units came back on sale because the same bundle was imported again: {}", again.text);
    let more = import(&s, &pack(&s, "l3", "lim.example", true, &[limited("12", NINE)]), &[]);
    assert_eq!((acts(&more), changed(&more, 0), load(&red).cap()), (vec!["update".to_string()], vec!["maxOrders".to_string()], 2), "{}", more.text);
    let stock = publish(&s, &more.get("fingerprint"));
    assert!(stock.code == 0 && load(&red).cap() == 9 && posts() == 1, "the orders left change here alone, with nothing to send: {} {}", stock.text, stock.err);

    {
        let st = eravon_vault::store::open_write(s.h.data_s(), "t", 1_758_413_000).expect("writable");
        let rec = st.get(&me, Box_::Products, &red).expect("the product");
        let mut d = goods::load(s.h.data_s(), &me, &red).expect("on sale");
        d.cands.push(OWN.into());
        d.auto_open = Some(false);
        st.put(&me, Kind::Product, &red, &rec.fields, &[(goods::PART_DRAFT.into(), d.seal())], 1_758_413_000).expect("the seller's own judge");
    }
    eravon_store::writer::let_go(s.h.data_s());
    let dear = import(&s, &pack(&s, "l4", "lim.example", true, &[limited("14", NINE)]), &[]);
    let kept = rows(&dear, "products")[0].member("candidatesKept").and_then(|c| c.as_arr()).map(|a| a.len());
    let edit = goods::load_edit(s.h.data_s(), &me, &red).expect("the edit draft");
    assert_eq!((acts(&dear), changed(&dear, 0), kept), (vec!["update".to_string()], vec!["price".to_string()], Some(1)), "{}", dear.text);
    assert!(edit.cands.iter().any(|c| c == OWN) && edit.cands.len() == 2 && edit.auto_open == Some(false) && edit.price == "14", "victim: a seller whose own judge and switches a website's bundle threw out: {edit:?}");

    sign_by_hand(&s, &red, 2, 40);
    paid(&s, &old.terms_hash);
    let held = publish(&s, &dear.get("fingerprint"));
    let down = |v: &Signed| s.board.lock().unwrap().revoked.contains(&v.terms_hash);
    assert!(held.code == 0 && posts() == 2 && !down(&old) && held.text.contains(&format!("\"held\":[\"{}\"]", old.terms_hash)) && held.text.contains("\"done\":false"), "victim: a buyer who had paid and whose order could then never be opened: {} {}", held.text, held.err);

    let two = import(&s, &pack(&s, "h1", "hand.example", true, &[cup("blue", "7")]), &[]);
    up(&s, &two, 50);
    let off = s.on_chain("seller-product-revoke", &["--id", &ids(&two)[0]]);
    assert_eq!(off.code, 0, "{} {}", off.text, off.err);
    let n = posts();
    let still = import(&s, &pack(&s, "h2", "hand.example", true, &[cup("blue", "7")]), &[]);
    let idle = publish(&s, &still.get("fingerprint"));
    assert!(acts(&still) == ["same"] && idle.code == 0 && posts() == n, "victim: a seller whose product taken down by hand went back on sale: {} {}", still.text, idle.text);

    let part = |key: &'static str, more: &'static str| Cup { key, price: "3", more };
    let of2 = [part("p1", r#","seriesId":"x","stage":"1","stages":"2""#), part("p2", r#","seriesId":"x","stage":"2","stages":"2""#)];
    assert_eq!(import(&s, &pack(&s, "s1", "series.example", true, &of2), &[]).code, 0);
    let of3 = [part("p1", r#","seriesId":"x","stage":"1","stages":"3""#), part("p2", r#","seriesId":"x","stage":"2","stages":"3""#), part("p3", r#","seriesId":"x","stage":"3","stages":"3""#)];
    let longer = import(&s, &pack(&s, "s2", "series.example", true, &of3), &["--dry-run", "true"]);
    assert_eq!((longer.code != 0, longer.get("downToken").as_str()), (true, eravon_goods::bundle::E_BUNDLE_DRAFT), "a series here with another number of installments is refused by name: {}", longer.text);
}
