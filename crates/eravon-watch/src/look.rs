use crate::order::State;
use crate::paste::Weighed;
use crate::poll::{self, Deal};
use crate::send::{self, Seen};
use crate::{Why, Wire};

#[derive(Clone, Debug)]
pub struct Opening {
    pub deposit: eravon_terms::u256::U256,
    pub deploy: Option<eravon_standard::call::Call>,
    pub init: eravon_standard::call::Call,
    pub work: u64,
}

#[derive(Clone, Debug)]
pub struct Look {
    pub state: State,
    pub gap: String,
    pub note: String,
    pub flying: bool,
    pub paid: bool,
    pub opening: Option<Opening>,
}

impl Look {
    fn still(state: State, note: String) -> Look {
        Look { state, gap: String::new(), note, flying: false, paid: true, opening: None }
    }
}

pub fn look(data: &str, me: &str, w: &Wire<'_>, x: &Weighed, now: u64) -> Result<Look, Why> {
    crate::mark::mark(crate::mark::FEATURE);
    let o = &x.order;
    if o.state == State::Deployed {
        return Ok(Look::still(State::Deployed, String::new()));
    }
    if let Some((_, tx)) = o.pending()
        && matches!(send::seen(w, me, &tx, o.pending_at().as_ref())?, Seen::Held | Seen::Unused)
    {
        return Ok(Look { flying: true, ..Look::still(o.state, tx) });
    }
    let d = x.deal(data, me, w)?;
    let r = poll::read(w, o, &d, now)?;
    let (state, gap, note) = poll::decide(o, &r)?;
    let paid = eravon_terms::u256::U256::from_dec(&o.need).is_some_and(|n| r.balance.cmp_u(&n) != core::cmp::Ordering::Less);
    let seen = Look { state, gap, note, flying: false, paid, opening: None };
    if state != State::Ready {
        return Ok(seen);
    }
    if let Err(f) = eravon_standard::chain::listing_payable(w.chain_id, &d.logic, eravon_standard::chain::Trade::Begun) {
        return Ok(Look { state: State::Blocked, note: f.name(), ..seen });
    }
    if let Some((_, says)) = crate::limit::full(data, me, x.terms_hash()) {
        return Ok(Look { note: says.to_string(), ..seen });
    }
    let Some(Ok(passed)) = &r.act else { return Ok(seen) };
    let opening = match opening(w, &d, passed, &o.instance) {
        Ok(got) => got,
        Err((name, detail)) => return Ok(Look { state: State::Blocked, note: format!(":{name}:{detail}"), ..seen }),
    };
    Ok(Look { opening: Some(opening), ..seen })
}

fn opening(w: &Wire<'_>, d: &Deal, passed: &eravon_cands::act::Passed, instance: &str) -> Result<Opening, Why> {
    let w = &w.under(&d.logic);
    let panel = send::ready_panel(w, d)?;
    let work = match &passed.seat {
        eravon_cands::act::Seat::Guild { pool, routed, .. } => eravon_cands::gas::open_cost(*pool as u64, *routed),
        eravon_cands::act::Seat::Named { .. } => eravon_cands::gas::open_cost(1, false),
    };
    Ok(Opening {
        deposit: passed.priced.deposit,
        deploy: if send::deployed_code(w, instance)? { None } else { Some(send::deploy_call(w, d)?) },
        init: send::init_call(w, d, &passed.quote, instance, panel.as_ref())?,
        work,
    })
}
