use eravon_link as k3;
use eravon_literals::json::Out;
use eravon_standard as a1;

pub use eravon_buyer::deskops::settle::*;

use super::said::Said;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sent {
    pub buyer_bps: u64,
    pub expiry: u64,
    pub at: u64,
    pub tx: String,
    pub link: String,
    pub live: bool,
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
