use super::*;

pub fn candidate_gate(wire: Option<&shared::Wire>, p: &k3::listing::Listing) -> Vec<eravon_roster::gate::Admission> {
    use eravon_roster::gate::{self, Registration};
    let n = p.candidate_count();
    if p.by_call.is_empty() {
        return gate::gate(n, &[], &mut |_, _| Registration::Unverified);
    }
    let std_ok = eravon_literals::constants::generation_of_logic(p.chain_id, &p.logic).is_some_and(|g| !g.trial());
    let wire = if std_ok { wire } else { None };
    if let Some(w) = wire {
        let digests: Vec<[u8; 32]> = p.by_call.iter().filter_map(|(_, d)| a1::order::b32_of("要约摘要", d).ok()).collect();
        a1::consent::ahead_registered(&w.t, &w.table, &p.logic, &p.order.seller_key, &digests);
    }
    let mut read = |_: usize, d: &str| -> Registration {
        let Some(w) = wire else { return Registration::Unverified };
        let Ok(digest) = a1::order::b32_of("要约摘要", d) else { return Registration::Unverified };
        match a1::consent::registered(&w.t, &w.table, &p.logic, &p.order.seller_key, &digest).state {
            a1::consent::Registration::Held => Registration::Held,
            a1::consent::Registration::NotHeld => Registration::NotHeld,
            a1::consent::Registration::Unverified => Registration::Unverified,
        }
    };
    gate::gate(n, &p.by_call, &mut read)
}

pub fn must_pass(g: &[eravon_roster::gate::Admission], n: u64) -> R<()> {
    match g.get(n as usize) {
        Some(a) if !a.choosable() => Err(Fault::State(format!("候选 {n} 以调用同意而未放行:{}", a.note()))),
        _ => Ok(()),
    }
}


pub fn refund_after(handed: bool) -> Result<(), (String, String)> {
    eravon_orders::status::refund_open(handed)
}
