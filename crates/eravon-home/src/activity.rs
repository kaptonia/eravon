use eravon_orders::detail;
use eravon_orders::table::{self, Table};

use crate::{Why, Wire};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Act {
    pub at: u64,
    pub block: u64,
    pub tx_index: Option<u64>,
    pub pos: u64,
    pub order: String,
    pub product: String,
    pub say: String,
    pub tx: String,
    pub unread: Option<Why>,
}

fn at_block(x: &Act) -> (bool, Option<u64>, u64, &str) {
    (x.tx_index.is_some(), x.tx_index, x.pos, &x.tx)
}

impl Act {
    pub fn order_of(a: &Act, b: &Act) -> std::cmp::Ordering {
        b.unread.is_some().cmp(&a.unread.is_some()).then(b.at.cmp(&a.at)).then(b.block.cmp(&a.block)).then(at_block(b).cmp(&at_block(a)))
    }
}

fn once_a_delivery(rows: Vec<detail::Moment>, evs: &[eravon_dispute::view::Ev]) -> Vec<detail::Moment> {
    let handed = eravon_dispute::view::handed_over(evs);
    rows.into_iter().filter(|m| !evs.iter().any(|e| e.log_index == m.log_index && e.tx.eq_ignore_ascii_case(&m.tx) && handed(e))).collect()
}

fn rows_of(w: &Wire<'_>, data: &str, me: &str, r: &table::Row) -> Result<Vec<Act>, Why> {
    let o = detail::order_of(data, me, r);
    if detail::opened_at(r, o.as_ref()).is_none() {
        return local(w, r, o.as_ref());
    }
    let evs = r.chain.as_ref().map(|v| v.events.as_slice()).unwrap_or_default();
    let mut out: Vec<Act> = once_a_delivery(detail::record(w, r, o.as_ref(), 0)?, evs)
        .into_iter()
        .filter(|m| !m.tx.is_empty())
        .map(|m| Act { at: m.at, block: m.block, tx_index: m.tx_index, pos: m.log_index, order: table::name(r), product: r.product.clone(), say: m.say, tx: m.tx, unread: None })
        .collect();
    let mine: Vec<Act> = local(w, r, o.as_ref())?.into_iter().filter(|x| !out.iter().any(|y| y.tx.eq_ignore_ascii_case(&x.tx))).collect();
    out.extend(mine);
    Ok(out)
}


fn local(w: &Wire<'_>, r: &table::Row, o: Option<&eravon_watch::order::Order>) -> Result<Vec<Act>, Why> {
    let Some(o) = o else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for (say, tx) in [("部署", &o.deploy_tx), ("已过期,退回买家", &o.expire_tx)] {
        if tx.is_empty() {
            continue;
        }
        let act = |at: u64, block: u64, tx_index: Option<u64>, unread: Option<Why>| Act { at, block, tx_index, pos: 0, order: table::name(r), product: r.product.clone(), say: say.to_string(), tx: tx.clone(), unread };
        match eravon_chain::sending::receipt_kept(w.t, w.table, tx) {
            Ok(None) => {}
            Ok(Some(rc)) => out.push(act(detail::chain_time(w, rc.block)?, rc.block, rc.index, None)),
            Err(e @ eravon_chain::fault::Fault::Unconfirmed(_)) => out.push(act(0, 0, None, Some(crate::why(e.name(), e.detail())))),
            Err(e) => return Err(crate::why(e.name(), e.detail())),
        }
    }
    Ok(out)
}

fn ahead_local(w: &Wire<'_>, data: &str, me: &str, rows: &[table::Row]) {
    if !eravon_chain::read::holds_ahead(w.table) {
        return;
    }
    let txs: Vec<String> = rows
        .iter()
        .filter_map(|r| detail::order_of(data, me, r))
        .flat_map(|o| [o.deploy_tx, o.expire_tx])
        .filter(|tx| !tx.is_empty())
        .collect();
    eravon_chain::read::ahead_receipts(w.t, w.table, &txs);
    detail::ahead_stamps(w, txs.iter().filter_map(|tx| eravon_chain::sending::receipt_kept(w.t, w.table, tx).ok().flatten()).map(|rc| rc.block));
}

pub fn recent(w: &Wire<'_>, data: &str, me: &str, t: &Result<Table, Why>, n: usize) -> Result<Vec<Act>, Why> {
    crate::mark::mark(crate::mark::FEATURE);
    let t = t.as_ref().map_err(Clone::clone)?;
    let mut all: Vec<Act> = Vec::new();
    let mut unread: Vec<Act> = Vec::new();
    ahead_local(w, data, me, &t.rows);
    for r in &t.rows {
        match rows_of(w, data, me, r) {
            Ok(v) => all.extend(v),
            Err(e) => unread.push(Act { at: 0, block: 0, tx_index: None, pos: 0, order: table::name(r), product: r.product.clone(), say: String::new(), tx: String::new(), unread: Some(e) }),
        }
    }
    all.sort_by(Act::order_of);
    all.truncate(n);
    unread.extend(all);
    Ok(unread)
}
