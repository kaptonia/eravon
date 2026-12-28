use eravon_dispute::view::CaseView;
use eravon_orders::table::{self, Row, Table};

use crate::{Why, Wire};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Income {
    pub chain: u64,
    pub token: String,
    pub decimals: Option<u64>,
    pub total: String,
    pub count: u64,
}

#[derive(Clone, Debug)]
pub struct Cards {
    pub active: Result<u64, Why>,
    pub income: Result<Vec<Income>, Why>,
    pub month: String,
    pub former: u64,
}

fn this_month(closed_at: u64, month: &str) -> bool {
    eravon_orders::day::of(closed_at).starts_with(month)
}


fn unsynced(e: &Why) -> (Result<u64, Why>, Result<Vec<Income>, Why>) {
    (Err(e.clone()), Err(e.clone()))
}


pub fn cards(w: &Wire<'_>, data: &str, me: &str, t: &Result<Table, Why>, now: u64) -> Cards {
    crate::mark::mark(crate::mark::FEATURE);
    let month = eravon_orders::day::of(now).get(..7).unwrap_or_default().to_string();
    let rows = match t {
        Ok(t) => &t.rows,
        Err(e) => {
            let (active, income) = unsynced(e);
            return Cards { active, income, month, former: 0 };
        }
    };
    let active = rows.iter().filter(|r| !table::done(r)).count() as u64;
    let former = rows.iter().filter(|r| r.on_former() && !table::done(r)).count() as u64;
    Cards { active: Ok(active), income: income(w, data, me, rows, &month), month, former }
}

fn income(w: &Wire<'_>, data: &str, me: &str, rows: &[Row], month: &str) -> Result<Vec<Income>, Why> {
    let mut income: Vec<Income> = Vec::new();
    if eravon_chain::read::holds_ahead(w.table) {
        let ended: Vec<&Row> = rows.iter().filter(|r| r.chain.as_ref().and_then(closed).is_some()).collect();
        eravon_orders::detail::ahead_stamps(w, ended.iter().filter_map(|r| Some(closed(r.chain.as_ref()?)?.block)));
        let now: Vec<String> = ended
            .iter()
            .filter(|r| r.chain.as_ref().and_then(closed).and_then(|c| eravon_orders::detail::chain_time(w, c.block).ok()).is_some_and(|at| this_month(at, month)))
            .map(|r| r.instance.clone())
            .collect();
        eravon_standard::chain::ahead_stages(w.t, w.table, &now);
    }
    for r in rows {
        let Some((at, seller)) = closed_of(w, data, me, r, month)? else { continue };
        if !this_month(at, month) {
            continue;
        }
        let Some(seller) = seller else {
            return Err(crate::why("E_HOME_SHARE_UNTOLD", format!("实例 {} 已分账,本机没有它的条款,裁决或逾期那一档的卖家份额算不出", r.instance)));
        };
        let tok = r.token.to_ascii_lowercase();
        match income.iter_mut().find(|x| x.chain == w.chain_id && x.token == tok) {
            Some(x) => {
                x.total = add(&x.total, &seller);
                x.count += 1;
            }
            None => income.push(Income { chain: w.chain_id, token: tok, decimals: r.decimals, total: seller, count: 1 }),
        }
    }
    Ok(income)
}

fn closed_of(w: &Wire<'_>, _data: &str, _me: &str, r: &Row, month: &str) -> Result<Option<(u64, Option<String>)>, Why> {
    let Some(v) = r.chain.as_ref() else { return Ok(None) };
    let Some(c) = closed(v) else { return Ok(None) };
    let at = eravon_orders::detail::chain_time(w, c.block)?;
    let seller = if this_month(at, month) { buyer_bps(w, &r.instance).and_then(|bps| seller_share(&v.amount, bps)) } else { None };
    Ok(Some((at, seller)))
}

fn buyer_bps(w: &Wire<'_>, instance: &str) -> Option<u64> {
    let s = eravon_standard::chain::stage(w.t, w.table, instance).ok()?.value;
    s.ended.then_some(u64::from(s.buyer_bps))
}

fn seller_share(amount: &eravon_terms::u256::U256, bps: u64) -> Option<String> {
    let buyer = amount.mul_div_small(bps, 10_000)?;
    Some(amount.overflowing_sub(&buyer).0.to_dec())
}

fn closed(v: &CaseView) -> Option<&eravon_dispute::view::Ev> {
    v.events.iter().rev().find(|e| e.name == "Closed")
}

fn add(a: &str, b: &str) -> String {
    let (x, y) = (eravon_terms::u256::U256::from_dec(a), eravon_terms::u256::U256::from_dec(b));
    match (x, y) {
        (Some(x), Some(y)) => x.overflowing_add(&y).0.to_dec(),
        _ => a.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ended_stage(logic: &'static str, buyer_bps: u64) -> String {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let url = format!("http://{}", l.local_addr().expect("addr"));
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let (mut raw, mut buf) = (Vec::new(), [0u8; 4096]);
                let body = loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => break String::new(),
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                    let text = String::from_utf8_lossy(&raw).to_string();
                    if let Some(i) = text.find("\r\n\r\n") {
                        let len: usize = text[..i].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                        if raw.len() >= i + 4 + len {
                            break text[i + 4..].to_string();
                        }
                    }
                };
                let word = |n: u64| format!("{n:064x}");
                let one = |q: &eravon_literals::json::In| {
                    use eravon_literals::json::In;
                    let id = q.get("id").map(|i| String::from_utf8_lossy(&eravon_literals::json::write_in(i)).into_owned()).unwrap_or_else(|| "1".into());
                    let result = match q.get("method").and_then(In::as_str).unwrap_or_default() {
                        "eth_chainId" => "\"0x1\"".to_string(),
                        "eth_blockNumber" => "\"0x64\"".to_string(),
                        "eth_getCode" => format!("\"{}\"", eravon_standard::order::hex_of(&eravon_terms::derive::runtime(logic))),
                        "eth_call" => format!("\"0x{}\"", [word(1), word(2), word(1), word(buyer_bps), word(0), "11".repeat(32)].concat()),
                        _ => "null".to_string(),
                    };
                    format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#)
                };
                let Ok(q) = eravon_literals::json::read(body.as_bytes()) else { continue };
                let out = q.as_arr().map_or_else(|| one(&q), |qs| format!("[{}]", qs.iter().map(one).collect::<Vec<_>>().join(",")));
                let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
            }
        });
        url
    }

    #[test]
    fn a_case_settled_on_the_last_contract_counts_this_months_income_by_its_own_share() {
        let logic = eravon_literals::constants::FIRST_MAINNET.logic;
        let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
        let table = eravon_chain::endpoints::Table::new(1, vec![ended_stage(logic, 2_500)]).expect("a table");
        let w = Wire { t: &t, table: &table, chain_id: 1, logic: eravon_literals::constants::STANDARD_TABLE.logic, registries: &[] };
        let bps = buyer_bps(&w, &eravon_standard::chain::instance_at(logic, &[0x11; 32]));
        assert_eq!(bps, Some(2_500), "victim: a seller whose refund of a quarter is counted as income in full");
        assert_eq!(bps.and_then(|b| seller_share(&eravon_terms::u256::U256::from_u64(1_000), b)).as_deref(), Some("750"));
    }
}
