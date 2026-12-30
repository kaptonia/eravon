use eravon_link as k3;
use eravon_literals::json::Out;
use eravon_standard as a1;
use eravon_terms as k2;
use eravon_terms::u256::U256;

use super::said::Said;
use super::No;
use crate::fault::{Fault, R};
use crate::shared::Wire;

pub const E_SETTLE_FORM: &str = "E_P6_SETTLE_FORM";

pub fn offer_by_link(w: &Wire, link: &[u8]) -> R<k3::settle::Settle> {
    let doc = crate::buyer::posted(w, link)?;
    match k3::link::resolve(link, &doc).map_err(Fault::from)? {
        k3::link::Resolved::Settle(st) => Ok(st),
        k3::link::Resolved::Listing(_) => Err(Fault::Down { layer: "P6", token: E_SETTLE_FORM.into(), why: "这条链接指向清单,不是和解要约".into() }),
    }
}

pub struct Settlement<'a> {
    pub instance: &'a str,
    pub case_id: &'a str,
    pub buyer_key: &'a str,
    pub offer: &'a k3::settle::Settle,
    pub digest: &'a [u8; 32],
}

pub fn submit<T, E: From<No> + From<crate::fault::Fault> + From<a1::fault::Fault>>(
    w: &Wire,
    s: &Settlement<'_>,
    me: &str,
    own: bool,
    by_call: bool,
    key_for: &dyn Fn(&str) -> Result<[u8; 32], E>,
    post: impl FnOnce(&str, &a1::call::Call) -> Result<T, E>,
) -> Result<T, E> {
    if by_call && !own {
        return Err(No::new("E_P6_BY_CALL_KEY", vec![format!("{} 不是当前钥,请使用签名确认", s.buyer_key)]).into());
    }
    a1::chain::code_matches(&w.t, &w.table, s.instance, &w.logic, a1::chain::CaseOf::Text(s.case_id))?;
    let sig_buyer = if by_call {
        Vec::new()
    } else {
        let mut k = key_for(s.buyer_key)?;
        let sig = crate::shared::sign(&k, s.digest);
        for b in k.iter_mut() {
            *b = 0;
        }
        let _ = std::hint::black_box(&k);
        a1::order::bytes_of("买家签名", &sig?)?
    };
    let sig_seller = if s.offer.sig.is_empty() { Vec::new() } else { a1::order::bytes_of("卖家签名", &s.offer.sig)? };
    let from = if by_call { s.buyer_key } else { me };
    let (sig_buyer, sig_seller) = a1::precheck::settle_slots(&w.t, &w.table, &w.logic, s.instance, s.digest, &sig_buyer, &sig_seller, from)?;
    let expiry = U256::from_dec(&s.offer.expiry.to_string()).unwrap_or_else(|| U256::from_be(&[0u8; 32])).to_be();
    let buyer_bps = u16::try_from(s.offer.buyer_bps).map_err(|_| No::new(E_SETTLE_FORM, vec!["买家份额超出范围".into()]))?;
    let call = a1::call::Action::Settle { buyer_bps, expiry, sig_buyer, sig_seller }.call(s.instance)?;
    post(from, &call)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Consent {
    pub digest: [u8; 32],
    pub seller_by_call: bool,
}

pub fn consent(w: &Wire, instance: &str, pack: Option<&[u8]>, seller: &str, st: &k3::settle::Settle) -> Result<Consent, No> {
    let a1n = |f: a1::fault::Fault| No::new(&f.name(), vec![f.detail()]);
    let (b, seller, logic, case_id) = match pack.map(k3::pack::pack) {
        Some(Ok(pk)) => (k3::settle::bind_settle(&pk, st), pk.listing.order.seller_key.clone(), Some(pk.listing.logic.clone()), pk.case_id.clone()),
        _ => {
            let seller = if seller.is_empty() {
                let dw = eravon_dispute::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
                eravon_dispute::settle::opened(&dw, instance).map_err(|(n, d)| No::new(&n, vec![d]))?.1
            } else {
                seller.to_string()
            };
            (k3::settle::bind_settle_on(w.chain_id, instance, &seller, st), seller, None, String::new())
        }
    };
    let b = b.map_err(|v| No::new(v.name, vec!["和解要约与订单不匹配".into()]))?;
    let now = a1::precheck::chain_now(&w.t, &w.table).map_err(a1n)?;
    if a1::precheck::in_window(st.expiry, now).is_err() {
        return Err(No::new("E_P6_SETTLE_EXPIRED", vec![format!("和解要约已于 {} 过期(现在 {now})", st.expiry)]));
    }
    let seller_by_call = matches!(b.form, k2::sig::Form::Call);
    if seller_by_call {
        let logic = a1::chain::case_generation(&w.t, &w.table, instance, &w.logic, a1::chain::CaseOf::Text(&case_id), logic.as_deref()).map_err(a1n)?.row().logic.to_string();
        gate(w, &logic, &seller, &b.digest)?;
    }
    Ok(Consent { digest: b.digest, seller_by_call })
}

fn gate(w: &Wire, logic: &str, seller: &str, digest: &[u8; 32]) -> Result<(), No> {
    let (g, r) = a1::consent::settle_gate(&w.t, &w.table, logic, seller, digest);
    match g {
        a1::consent::SettleGate::Pass => Ok(()),
        _ => Err(No::new("E_P6_SETTLE_GATE", vec![format!("{}({})", g.say(), r.why)])),
    }
}


#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sent {
    pub buyer_bps: u64,
    pub expiry: u64,
    pub at: u64,
    pub tx: String,
    pub link: String,
    pub live: bool,
}

pub fn case_of(r: &eravon_orders::table::Row) -> Option<(eravon_scan::board::OfCase, u64)> {
    let open = r.status.as_ref().is_ok_and(|s| s.word.case_open());
    let v = r.chain.as_ref().filter(|_| open)?;
    let case_id = a1::order::b32_of("案号", &r.case_id).ok()?;
    let (at, seller) = v.events.iter().find(|e| e.name == "Opened").and_then(|e| Some((e.block, e.args.get(1)?.clone())))?;
    Some((eravon_scan::board::OfCase { case_id, instance: r.instance.clone(), seller }, at))
}

pub fn sent_on(w: &eravon_watch::Wire<'_>, cases: &[eravon_scan::board::OfCase], from: u64) -> Result<Vec<Vec<Sent>>, Said> {
    let bad = |f: a1::fault::Fault| Said::bad(&f.name(), f.detail());
    let got = eravon_scan::board::settles_by_cases(w.t, w.table, cases, w.chain_id, from).map_err(|f| Said::bad(&f.name(), f.detail()))?;
    if got.iter().all(Vec::is_empty) {
        return Ok(got.into_iter().map(|_| Vec::new()).collect());
    }
    let now = a1::precheck::chain_now(w.t, w.table).map_err(bad)?;
    eravon_orders::detail::ahead_stamps(w, got.iter().flatten().map(|(p, _)| p.block));
    let one = |(p, st): (eravon_scan::board::Post, k3::settle::Settle)| Sent {
        buyer_bps: st.buyer_bps,
        expiry: st.expiry,
        at: eravon_orders::detail::chain_time(w, p.block).unwrap_or(0),
        link: eravon_goods::link::link_of(w.chain_id, &p.tx, &p.document).unwrap_or_default(),
        live: a1::precheck::in_window(st.expiry, now).is_ok(),
        tx: p.tx,
    };
    Ok(got.into_iter().map(|v| v.into_iter().rev().map(one).collect()).collect())
}

pub fn sent_of(w: &eravon_watch::Wire<'_>, r: &eravon_orders::table::Row) -> Option<Result<Vec<Sent>, Said>> {
    let (of, from) = case_of(r)?;
    Some(sent_on(w, &[of], from).map(|mut v| v.pop().unwrap_or_default()))
}

pub fn sent_out(got: Option<&Result<Vec<Sent>, Said>>) -> Out {
    let list = match got {
        None => return Out::Null,
        Some(Ok(l)) => l,
        Some(Err(why)) => {
            let say = crate::out::say("这一回没有读到公告板,不能断定没有发过和解:先别再发,过一会儿再查", "The board was not read this time, so whether an offer was sent is not known: do not send one yet, look again shortly");
            return Out::O(vec![("list", Out::A(Vec::new())), ("say", Out::S(say.to_string())), ("unread", why.out()), ("waiting", Out::Null)]);
        }
    };
    let waiting = list.iter().filter(|x| x.live).count();
    let say = match (waiting, list.is_empty()) {
        (0, true) => crate::out::say("这一单还没有发出过和解", "No settlement offer was sent on this order").to_string(),
        (0, false) => crate::out::say("先前发出的和解都已到期,买家不能再同意;要和解得再发一份", "Every offer sent has expired and the buyer can accept none; to settle, send another").to_string(),
        (n, _) => crate::out::pick(
            format!("已发出 {n} 份和解,在等买家同意,不用再发。发出的撤不回,到期才失效;再发一份,买家可以同意其中任何一份"),
            format!("{n} settlement offer(s) sent and waiting for the buyer: no need to send again. One sent cannot be taken back and lapses only when it expires; if you send another, the buyer can accept any of them"),
        ),
    };
    let one = |x: &Sent| {
        Out::O(vec![
            ("at", Out::N(x.at)),
            ("buyerBps", Out::N(x.buyer_bps)),
            ("expiry", Out::N(x.expiry)),
            ("link", Out::S(x.link.clone())),
            ("live", Out::B(x.live)),
            ("tx", Out::S(x.tx.clone())),
        ])
    };
    Out::O(vec![("list", Out::A(list.iter().map(one).collect())), ("say", Out::S(say)), ("waiting", Out::N(waiting as u64))])
}

#[cfg(test)]
mod sent_tests {
    use super::*;

    const SELLER: &str = "0x5151515151515151515151515151515151515151";
    const ORDER: &str = "0x0101010101010101010101010101010101010101";
    const NOW: u64 = 1_790_000_000;

    fn posted(bps: u64, expiry: u64, block: u64) -> String {
        let hex = a1::order::hex_of;
        let doc = format!(r#"{{"buyerBps":{bps},"chainId":1,"expiry":{expiry},"instance":"{ORDER}","sig":"","v":"eravon.settle/1"}}"#).into_bytes();
        let topics = [hex(&a1::sol::POSTED.topic0()), format!("0x{}{}", "0".repeat(24), &SELLER[2..]), hex(&[0x0a; 32]), hex(&eravon_galeed::hash::sha256(&doc))].map(|t| format!("\"{t}\"")).join(",");
        let data = hex(&a1::abi::encode(&[a1::abi::Val::Bytes(doc)]));
        let board = eravon_literals::constants::BOARD.to_ascii_lowercase();
        format!(r#"{{"address":"{board}","topics":[{topics}],"data":"{data}","blockNumber":"0x{block:x}","logIndex":"0x{bps:x}","transactionIndex":"0x0","transactionHash":"0x{block:064x}","blockHash":"0x{block:064x}"}}"#)
    }

    fn read(rows: Vec<String>) -> Result<Vec<Sent>, Said> {
        let logs = format!("[{}]", rows.join(","));
        let url = crate::standin::node(move |method| match method {
            "eth_chainId" => "\"0x1\"".to_string(),
            "eth_blockNumber" => "\"0x64\"".to_string(),
            "eth_getLogs" => logs.clone(),
            "eth_getBlockByNumber" => format!(r#"{{"number":"0x64","hash":"0x{:064x}","timestamp":"0x{NOW:x}"}}"#, 100),
            _ => "null".to_string(),
        });
        let (t, table) = (eravon_chain::transport::Auto::web_roots().expect("a transport"), eravon_chain::endpoints::Table::new(1, vec![url]).expect("a table"));
        let w = eravon_watch::Wire { t: &t, table: &table, chain_id: 1, logic: eravon_literals::constants::STANDARD_TABLE.logic, registries: &[] };
        let of = eravon_scan::board::OfCase { case_id: [0x0a; 32], instance: ORDER.into(), seller: SELLER.into() };
        sent_on(&w, &[of], 1).map(|mut v| v.pop().unwrap_or_default())
    }

    fn told(got: &Result<Vec<Sent>, Said>) -> String {
        String::from_utf8(eravon_literals::json::write(&sent_out(Some(got)))).expect("utf8")
    }

    fn either(said: &str, zh: &str, en: &str) -> bool {
        said.contains(zh) || said.contains(en)
    }

    #[test]
    fn a_seller_reads_the_offers_already_sent_off_the_board_and_is_told_what_another_would_do() {
        let got = read(vec![posted(3_000, NOW - 9, 5), posted(4_000, NOW + 900, 6), posted(5_000, NOW + 900, 7)]);
        let list = got.as_ref().expect("read");
        assert_eq!(list.iter().map(|x| (x.buyer_bps, x.live, x.at)).collect::<Vec<_>>(), vec![(5_000, true, NOW), (4_000, true, NOW), (3_000, false, NOW)], "the last one first, each with when it was sent");
        assert!(list.iter().all(|x| x.link.starts_with("eravon://open?e=")), "victim: a seller on another computer with no link to hand the buyer: {list:?}");
        let said = told(&got);
        assert!(said.contains("\"waiting\":2") && either(&said, "撤不回", "cannot be taken back") && either(&said, "任何一份", "any of them"), "victim: a seller whose agent reads the order, sees no offer and sends a second one: {said}");
        let lapsed = told(&read(vec![posted(3_000, NOW - 9, 5)]));
        assert!(lapsed.contains("\"waiting\":0") && either(&lapsed, "都已到期", "has expired"), "{lapsed}");
        assert!(either(&told(&read(Vec::new())), "还没有发出过", "No settlement offer was sent"));
    }

    #[test]
    fn a_board_not_read_is_never_said_to_hold_no_offer() {
        let said = told(&Err(Said::bad("E_NODE", "no node answered")));
        assert!(said.contains("\"waiting\":null") && said.contains("E_NODE") && either(&said, "先别再发", "do not send one yet"), "victim: a seller told nothing was sent while the nodes were out, who sends it twice: {said}");
        assert!(matches!(sent_out(None), Out::Null), "an order with no open case has none");
    }
}
