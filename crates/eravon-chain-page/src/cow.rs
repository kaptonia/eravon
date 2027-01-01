use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use eravon_literals::constants as k7;
use eravon_literals::json::{Out, Raw};

use crate::book;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said<T> {
    Got(T),
    Refused(String, String),
    Busy,
    Down(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quoted {
    pub sell: String,
    pub buy: String,
    pub fee: String,
    pub valid_to: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub status: String,
    pub bought: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuoteAsk {
    pub sell_token: String,
    pub buy_token: String,
    pub from: String,
    pub sell_amount: String,
    pub app_data: String,
    pub app_data_hash: String,
    pub valid_to: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub sell_token: String,
    pub buy_token: String,
    pub receiver: String,
    pub sell_amount: String,
    pub buy_amount: String,
    pub valid_to: u64,
    pub app_data: String,
    pub app_data_hash: String,
    pub from: String,
    pub signature: String,
}

thread_local! {
    static NOW: Cell<u64> = const { Cell::new(0) };
    static QUIET: RefCell<BTreeMap<String, u64>> = const { RefCell::new(BTreeMap::new()) };
}

pub(crate) fn at(now_ms: u64) {
    NOW.with(|n| n.set(now_ms));
}

fn quiet(host: &str) -> bool {
    QUIET.with(|q| q.borrow().get(host).is_some_and(|t| NOW.with(Cell::get) < *t))
}

fn hush(host: &str) {
    let until = NOW.with(Cell::get) + k7::COW_QUIET_SECS * 1_000;
    QUIET.with(|q| q.borrow_mut().insert(host.to_string(), until));
}

fn url(host: &str, net: &str, path: &str) -> String {
    format!("{}/{net}{path}", host.trim_end_matches('/'))
}

fn text(v: &Raw, k: &str) -> String {
    match v.get(k) {
        Some(Raw::Str(s)) | Some(Raw::Num(s)) => s.clone(),
        _ => String::new(),
    }
}

fn refused<T>(host: &str, status: u16, body: &[u8]) -> Said<T> {
    if status == 429 {
        hush(host);
        return Said::Busy;
    }
    let v = eravon_literals::json::read_raw(body).unwrap_or(Raw::Null);
    let kind = text(&v, "errorType");
    if (400..500).contains(&status) {
        let detail = text(&v, "description");
        return Said::Refused(if kind.is_empty() { format!("HTTP{status}") } else { kind }, detail);
    }
    Said::Down(format!("order service answered {status}"))
}

fn asked<T>(host: &str, lane: &str, gap_ms: u64, url: &str, body: Option<Vec<u8>>, read: impl FnOnce(u16, &[u8]) -> Said<T>) -> Said<T> {
    if quiet(host) {
        return Said::Busy;
    }
    match book::fetched(lane, gap_ms, k7::COW_TIMEOUT_SECS * 1_000, url, body) {
        None => Said::Down(book::WAITS.into()),
        Some(Err(why)) => Said::Down(why.into()),
        Some(Ok((_, b))) if b.len() > k7::COW_MAX_BYTES => Said::Down("the answer is too long".into()),
        Some(Ok((status, b))) => read(status, &b),
    }
}

pub fn quote_body(a: &QuoteAsk) -> Vec<u8> {
    let s = |x: &str| Out::S(x.to_string());
    eravon_literals::json::write(&Out::O(vec![
        ("appData", s(&a.app_data)),
        ("appDataHash", s(&a.app_data_hash)),
        ("buyToken", s(&a.buy_token)),
        ("from", s(&a.from)),
        ("kind", s("sell")),
        ("partiallyFillable", Out::B(false)),
        ("receiver", s(&a.from)),
        ("sellAmountBeforeFee", s(&a.sell_amount)),
        ("sellToken", s(&a.sell_token)),
        ("signingScheme", s("eip712")),
        ("validTo", Out::N(a.valid_to)),
    ]))
}

pub fn read_quote(status: u16, body: &[u8], host: &str) -> Said<Quoted> {
    if status != 200 {
        return refused(host, status, body);
    }
    let Ok(v) = eravon_literals::json::read_raw(body) else { return Said::Down("the quote answer is not JSON".into()) };
    let Some(q) = v.get("quote") else { return Said::Down("the quote answer has no quote".into()) };
    let (sell, buy, fee) = (text(q, "sellAmount"), text(q, "buyAmount"), text(q, "feeAmount"));
    let valid_to = q.get("validTo").and_then(Raw::as_u64).unwrap_or(0);
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    if !digits(&sell) || !digits(&buy) || !digits(&fee) {
        return Said::Down("the quote answer has no whole sell, buy and fee amounts".into());
    }
    Said::Got(Quoted { sell, buy, fee, valid_to })
}

pub fn quote(host: &str, net: &str, a: &QuoteAsk) -> Said<Quoted> {
    asked(host, host, k7::COW_QUOTE_GAP_MS, &url(host, net, "/api/v1/quote"), Some(quote_body(a)), |status, b| read_quote(status, b, host))
}

pub fn order_body(p: &Placed) -> Vec<u8> {
    let s = |x: &str| Out::S(x.to_string());
    eravon_literals::json::write(&Out::O(vec![
        ("appData", s(&p.app_data)),
        ("appDataHash", s(&p.app_data_hash)),
        ("buyAmount", s(&p.buy_amount)),
        ("buyToken", s(&p.buy_token)),
        ("buyTokenBalance", s("erc20")),
        ("feeAmount", s("0")),
        ("from", s(&p.from)),
        ("kind", s("sell")),
        ("partiallyFillable", Out::B(false)),
        ("receiver", s(&p.receiver)),
        ("sellAmount", s(&p.sell_amount)),
        ("sellToken", s(&p.sell_token)),
        ("sellTokenBalance", s("erc20")),
        ("signature", s(&p.signature)),
        ("signingScheme", s("eip712")),
        ("validTo", Out::N(p.valid_to)),
    ]))
}

pub fn place(host: &str, net: &str, p: &Placed) -> Said<String> {
    asked(host, &format!("{host}#orders"), 0, &url(host, net, "/api/v1/orders"), Some(order_body(p)), |status, b| match status {
        200 | 201 => match eravon_literals::json::read_raw(b) {
            Ok(Raw::Str(uid)) => Said::Got(uid.to_ascii_lowercase()),
            _ => Said::Down("the order answer is not the order's id".into()),
        },
        _ => refused(host, status, b),
    })
}

pub fn status(host: &str, net: &str, uid: &str) -> Said<Status> {
    asked(host, &format!("{host}#{uid}"), k7::COW_STATUS_GAP_MS, &url(host, net, &format!("/api/v1/orders/{uid}")), None, |status, b| match status {
        200 => match eravon_literals::json::read_raw(b) {
            Ok(v) => Said::Got(Status { status: text(&v, "status"), bought: text(&v, "executedBuyAmount") }),
            Err(_) => Said::Down("the order answer is not JSON".into()),
        },
        _ => refused(host, status, b),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use eravon_chain::cow as app;

    #[test]
    fn a_quote_and_an_order_are_asked_for_in_the_apps_own_bytes() {
        let s = |x: &str| x.to_string();
        let q = QuoteAsk { sell_token: s("0xa0"), buy_token: s(k7::COW_BUY_ETH), from: s("0xb0"), sell_amount: s("1500000"), app_data: s("{\"v\":1}"), app_data_hash: s("0xc0"), valid_to: 1_900_000_000 };
        let theirs = app::QuoteAsk { sell_token: q.sell_token.clone(), buy_token: q.buy_token.clone(), from: q.from.clone(), sell_amount: q.sell_amount.clone(), app_data: q.app_data.clone(), app_data_hash: q.app_data_hash.clone(), valid_to: q.valid_to };
        assert_eq!(quote_body(&q), app::quote_body(&theirs));
        let p = Placed { sell_token: s("0xa0"), buy_token: s(k7::COW_BUY_ETH), receiver: s("0xb0"), sell_amount: s("1"), buy_amount: s("2"), valid_to: 3, app_data: s("{}"), app_data_hash: s("0xc0"), from: s("0xb0"), signature: s("0xd0") };
        let theirs = app::Placed { sell_token: p.sell_token.clone(), buy_token: p.buy_token.clone(), receiver: p.receiver.clone(), sell_amount: p.sell_amount.clone(), buy_amount: p.buy_amount.clone(), valid_to: p.valid_to, app_data: p.app_data.clone(), app_data_hash: p.app_data_hash.clone(), from: p.from.clone(), signature: p.signature.clone() };
        assert_eq!(order_body(&p), app::order_body(&theirs), "victim: a buyer whose order is refused, or filled at terms they did not sign");
        for (status, b) in [(200, &br#"{"quote":{"sellAmount":"9","buyAmount":"3","feeAmount":"1","validTo":7}}"#[..]), (200, b"[]"), (400, br#"{"errorType":"NoLiquidity","description":"x"}"#), (503, b"")] {
            let same = match (read_quote(status, b, "h"), app::read_quote(status, b, "h")) {
                (Said::Got(a), app::Said::Got(z)) => (a.sell, a.buy, a.fee, a.valid_to) == (z.sell, z.buy, z.fee, z.valid_to),
                (Said::Refused(a, b), app::Said::Refused(y, z)) => (a, b) == (y, z),
                (Said::Down(a), app::Said::Down(z)) => a == z,
                _ => false,
            };
            assert!(same, "{status}");
        }
    }
}
