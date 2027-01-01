use eravon_link as k3;
use eravon_store::vault::Seat;

use crate::shared::link_chain;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Subject {
    pub product: Option<String>,
    pub order: Option<String>,
    pub chains: Vec<u64>,
}

const PRODUCT_IDS: [&str; 6] = ["offer-sign", "product-post", "product-publish", "product-refresh", "product-resign", "product-revoke"];

pub fn of(data: &str, seat: Seat, verb: &str, args: &[(String, String)]) -> Subject {
    let arg = |k: &str| args.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let whole = |k: &str| arg(k).and_then(|c| c.parse::<u64>().ok());
    let mut out = Subject { chains: whole("chain").map_or_else(|| [whole("from-chain"), whole("to-chain")].into_iter().flatten().collect(), |c| vec![c]), ..Subject::default() };
    let me = match arg("address") {
        Some(a) => a.to_string(),
        None => match eravon_vault::accounts::active(data, seat) {
            Ok(Some(a)) => a,
            _ => return out,
        },
    };
    if PRODUCT_IDS.contains(&verb) {
        let Some(id) = arg("id") else {
            if out.chains.is_empty() {
                out.chains.extend(arg("link").into_iter().flat_map(str::split_whitespace).filter_map(|l| link_chain(l).ok()));
                out.chains.dedup();
            }
            return out;
        };
        let mut rows = eravon_goods::goods::list(data, &me, "").unwrap_or_default();
        if let Some(i) = rows.iter().position(|r| r.id == id) {
            let r = rows.swap_remove(i);
            out.product = Some(r.name).filter(|n| !n.trim().is_empty());
            if out.chains.is_empty() {
                out.chains.push(r.chain);
            }
        }
        return out;
    }
    let settle = arg("settle").and_then(|text| crate::home::read_bounded(text).ok()).and_then(|b| k3::settle::settle(&b).ok());
    let instance = arg("instance").map(str::to_string).or_else(|| settle.map(|s| s.instance));
    if instance.is_some() || arg("id").is_some() {
        let side = match seat {
            Seat::Seller => eravon_scan::scan::Side::Seller,
            Seat::Buyer => eravon_scan::scan::Side::Buyer,
        };
        let owners = eravon_vault::store::archive_of(data, &me).unwrap_or_else(|_| vec![me.clone()]);
        let mut found = eravon_orders::table::known(data, &owners, side).unwrap_or_default();
        found.retain(|k| match &instance {
            Some(i) => k.instance.eq_ignore_ascii_case(i),
            None => arg("id") == Some(k.record.as_str()),
        });
        found.retain(|k| out.chains.is_empty() || out.chains.contains(&k.chain));
        found.dedup_by_key(|k| k.chain);
        if let [one] = found.as_slice() {
            out.product = Some(one.product.clone()).filter(|n| !n.trim().is_empty());
            out.order = Some(one.instance.clone()).filter(|i| !i.is_empty()).map(|i| eravon_literals::constants::order_number(one.chain, &i));
            out.chains = vec![one.chain];
        }
        return out;
    }
    if out.chains.is_empty() {
        out.chains.extend(arg("link").or_else(|| arg("settle")).and_then(|text| link_chain(text).ok()));
    }
    out
}

#[cfg(test)]
mod tests {
    use eravon_store::record::Kind;
    use eravon_store::vault::Seat;

    const NOW: u64 = 1_758_412_800;
    const INSTANCE: &str = "0x00000000000000000000000000000000000000c1";

    fn args(me: &str, v: &[(&str, &str)]) -> Vec<(String, String)> {
        std::iter::once(("address", me)).chain(v.iter().copied()).map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn a_request_to_sign_names_the_product_the_order_and_the_chain_this_machine_knows_it_by() {
        let data = eravon_vault::testing::fresh();
        let words = eravon_vault::onboard::Source::Words("test test test test test test test test test test test junk");
        let me = eravon_vault::onboard::land(&data, eravon_vault::onboard::Mode::First, Seat::Seller, "k", false, words, "27618394", None, None, NOW).expect("a seller").address;
        let mut open = eravon_vault::session::Session::locked(&data);
        open.unlock("27618394").expect("opens");
        let terms = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/terms-corpus/docs/d001_ok_full.md")).expect("terms");
        let title = eravon_terms::doc::terms(&terms).ok().and_then(|t| eravon_goods::terms::goods_of(&t.block, None)).map(|g| eravon_goods::terms::name_of(&g)).expect("a product in the open");
        let order = eravon_watch::order::Order { id: "o1".into(), case_id: "0x01".into(), instance: INSTANCE.into(), buyer_key: "0x00000000000000000000000000000000000000b1".into(), buyer_payout: String::new(), verdict: "ok".into(), token: "0x00000000000000000000000000000000000000d1".into(), need: "1".into(), open_by: NOW + 9, candidate: 0, expiry: NOW + 9, state: eravon_watch::order::State::Awaiting, balance: "0".into(), gap: "1".into(), note: String::new(), notice: String::new(), notice_at: 0, deploy_tx: String::new(), expire_tx: String::new(), source: String::new(), opened: 0, extra: vec![(eravon_watch::order::CHAIN.to_string(), "10".to_string())] };
        eravon_watch::order::save(&data, "t", NOW, &me, &order, &[(eravon_watch::order::part_terms(), terms)]).expect("an order");
        let s = eravon_vault::store::open_write(&data, "t", NOW).expect("writable");
        let draft = eravon_goods::draft::Draft { name: "台灯".into(), ..Default::default() };
        s.put(&me, Kind::Product, "p1", &[("draft".to_string(), "false".into()), ("version".to_string(), "1".into()), ("chainId".to_string(), "8453".into())], &[(eravon_goods::goods::PART_DRAFT.to_string(), draft.seal())], NOW).expect("a product");
        drop(s);
        let number = eravon_literals::constants::order_number(10, INSTANCE);
        for (verb, a) in [("refund", args(&me, &[("instance", INSTANCE)])), ("deploy", args(&me, &[("id", "o1")]))] {
            let got = super::of(&data, Seat::Seller, verb, &a);
            assert_eq!((got.product.as_deref(), got.order.as_deref(), got.chains.as_slice()), (Some(title.as_str()), Some(number.as_str()), [10].as_slice()), "victim: a person approving a refund without seeing on which order: {verb}");
        }
        let p = super::of(&data, Seat::Seller, "product-revoke", &args(&me, &[("id", "p1")]));
        assert_eq!((p.product.as_deref(), p.order, p.chains), (Some("台灯"), None, vec![8453]));
        let moved = super::of(&data, Seat::Buyer, "wallet-bridge", &args(&me, &[("from-chain", "1"), ("to-chain", "10")]));
        assert_eq!((moved.product, moved.order, moved.chains), (None, None, vec![1, 10]));
        let strange = super::of(&data, Seat::Buyer, "confirm", &args(&me, &[("instance", INSTANCE)]));
        assert_eq!(strange, super::Subject::default(), "the other seat has no such order: nothing is guessed");
    }
}
