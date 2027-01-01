use eravon_chain::endpoints::Table;
use eravon_chain::transport::Transport;

use crate::call::Call;
use crate::chain;
use crate::fault::{Fault, R};
use crate::order;
use crate::sol;

pub use eravon_standard_abi::gate::{args_of, gate_of, has_party_door, is, past_open, Gate, Roles, GATE_CURRENT};

fn case_keys<T: Transport>(t: &T, table: &Table, at: &str, roles: Roles, s: &chain::Stage) -> R<(Vec<String>, bool)> {
    let mut keys = Vec::new();
    if roles.seller {
        keys.push(s.seller_key.clone());
    }
    if roles.buyer {
        keys.push(s.buyer_key.clone());
    }
    if roles.judges {
        let st = chain::status(t, table, at)?.value;
        let seats = st.get(chain::status_col::SEATS).ok_or_else(|| Fault::Abi(format!("status 的答缺第 {} 栏", chain::status_col::SEATS)))?.small()?;
        chain::ahead_seats(t, table, &(0..seats).map(|seat| (at.to_string(), s.case_id, seat)).collect::<Vec<_>>());
        for seat in 0..seats {
            let v = chain::seat_of(t, table, at, &s.case_id, seat)?.value;
            keys.push(order::hex_of(&v.get(chain::seat_col::JUDGE).ok_or_else(|| Fault::Abi("seatOf 的答缺判官".into()))?.addr()?));
        }
    }
    Ok((keys, s.trial()))
}


pub fn sender_current<T: Transport>(t: &T, table: &Table, sender: &str, call: &Call) -> R<()> {
    let (keys, raw) = match gate_of(call)? {
        Gate::Open => return Ok(()),
        Gate::Keys(k) => (k, false),
        Gate::Raw(k) => (k, true),
        Gate::Case(roles) => {
            let s = chain::stage(t, table, &call.to)?.value;
            if s.trial() && past_open(&call.data) {
                return Ok(());
            }
            case_keys(t, table, &call.to, roles, &s)?
        }
    };
    if !raw {
        chain::ahead_current(t, table, &keys);
    }
    let mut seen = Vec::with_capacity(keys.len());
    for k in &keys {
        let now = chain::acting_key(t, table, k, raw)?;
        if now.eq_ignore_ascii_case(sender) {
            return Ok(());
        }
        seen.push(format!("{k} → {now}"));
    }
    let name = sol::ACTIONS.iter().chain(sol::REGISTRY_ACTIONS.iter()).chain(sol::EXPORTED.iter()).chain(sol::JUDGE_FACE.iter())
        .chain([sol::INIT, sol::CANCEL].iter())
        .find(|f| is(&call.data, f))
        .map_or("该交易", |f| f.name);
    Err(Fault::Precheck {
        gate: GATE_CURRENT,
        why: format!("NotCurrent:{name} 只收 {} 的现行钥,发送钥 {sender} 不是;一笔也没发", seen.join("、")),
    })
}

#[cfg(feature = "net")]
pub fn proposal_senders<T: Transport>(t: &T, table: &Table, company: &str, calls: &[crate::proposal::PCall]) -> R<()> {
    for c in calls {
        sender_current(t, table, company, &Call { to: order::hex_of(&c.to), data: c.data.clone() })?;
    }
    Ok(())
}
