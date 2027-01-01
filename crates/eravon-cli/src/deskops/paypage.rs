use eravon_link as k3;
use eravon_terms as k2;

use super::said::Said;

pub use eravon_buyer::deskops::paypage::*;

pub fn verify_listing(link: &[u8], listing: &[u8], buyer: &str, chain: Result<&PayChain, &Fail>, h: &PayHooks, land: &dyn Fn(&Opened)) -> Result<Opened, Said> {
    let p = match k3::link::resolve(link, listing).map_err(|v| Said::bad(&v.name, h.words.link_broken))? {
        k3::link::Resolved::Listing(s) => *s,
        k3::link::Resolved::Settle(_) => return Err(Said::bad(NOT_LISTING, h.words.not_pay_link)),
    };
    let mut steps: Vec<(&'static str, State)> = vec![
        (PL_STEP_PAYLOAD, State::Pass),
        (PL_STEP_TERMS, State::Pass),
        (PL_STEP_BOUND, State::Pass),
    ];
    let c = match chain {
        Ok(c) => c,
        Err(f) => {
            for s in [PL_STEP_JUDGES, PL_STEP_QUOTE, PL_STEP_STANDARD, PL_STEP_PRICE, PL_STEP_CONSENT] {
                steps.push((s, State::bad(&f.0, &f.1)));
            }
            let notes: Vec<Note> = (0..p.candidate_count()).map(|n| (n, f.0.clone(), f.1.clone(), false)).collect();
            let quotes = vec![None; p.candidate_count()];
            return Ok(page(&p, link, steps, buyer, Some((&notes, &quotes)), h));
        }
    };
    let w = c.w.listed(&p.logic);
    let c = &PayChain { w: &w, cw: c.cw, registry: c.registry.clone(), buyer: c.buyer, now: c.now, data: c.data };
    steps.push((PL_STEP_EXPIRY, expiry_step(p.order.expiry, p.order.open_window, c.now)));
    land(&page(&p, link, ordered(p.terms.series.is_some(), &steps), buyer, None, h));
    let sw = eravon_watch::Wire { t: &c.w.t, table: &c.w.table, chain_id: c.w.chain_id, logic: &c.w.logic, registries: &c.w.registries };
    #[derive(Clone, Copy)]
    struct Fns {
        candidates: fn(&PayChain, &k3::listing::Listing) -> Each,
        standard: fn(&PayChain, &k3::listing::Listing) -> Result<(), Fail>,
        price: fn(&PayChain, &k2::quote::Quote) -> Result<(), Fail>,
        begun: fn(&PayChain, &k3::listing::Listing) -> bool,
    }
    enum Got {
        Standing(crate::buyer::Standing),
        Series(crate::fault::R<String>),
        Read(Each),
        Price(Vec<(usize, Option<Result<(), Fail>>)>),
        Standard(Result<(), Fail>),
        Consent(Vec<(usize, bool, String)>),
        Names(Vec<(String, Option<Result<String, String>>)>),
        Balance(Result<Balance, Fail>),
    }
    type Job = Box<dyn FnOnce() + Send>;
    let fns = Fns { candidates: h.candidates, standard: h.standard, price: h.price, begun: h.begun };
    let held = std::sync::Arc::new((PayHeld::of(c), p.clone(), listing.to_vec(), buyer.to_string()));
    let (tx, rx) = std::sync::mpsc::channel::<Got>();
    let mut jobs: Vec<Job> = Vec::new();
    {
        let (held, tx) = (held.clone(), tx.clone());
        jobs.push(Box::new(move || {
            let c = held.0.chain();
            let sw = eravon_watch::Wire { t: &c.w.t, table: &c.w.table, chain_id: c.w.chain_id, logic: &c.w.logic, registries: &c.w.registries };
            let _ = tx.send(Got::Standing(crate::buyer::standing(&sw, &held.2, &held.1, &held.3, &crate::buyer::Money::Ask(&|| (fns.begun)(&c, &held.1)))));
        }));
    }
    if held.1.terms.series.is_some() {
        let (held, tx) = (held.clone(), tx.clone());
        jobs.push(Box::new(move || {
            let c = held.0.chain();
            let _ = tx.send(Got::Series(crate::buyer::series_prev(c.data, &held.3, &held.3, &held.1, &crate::buyer::live_on(c.w, c.now))));
        }));
    }
    {
        let (held, tx) = (held.clone(), tx.clone());
        jobs.push(Box::new(move || {
            let h = fns;
            let c = held.0.chain();
            let read = (h.candidates)(&c, &held.1);
            let quotes: Vec<(usize, Option<k2::quote::Quote>)> = read.iter().map(|(n, r)| (*n, r.as_ref().ok().and_then(|b| k2::quote::decode(b).ok()))).collect();
            let _ = tx.send(Got::Read(read));
            let held = held.clone();
            let _ = tx.send(Got::Price(eravon_chain::read::side_by_side(quotes, move |(n, q)| (n, q.as_ref().map(|q| (h.price)(&held.0.chain(), q))))));
        }));
    }
    {
        let (held, tx) = (held.clone(), tx.clone());
        jobs.push(Box::new(move || {
            let c = held.0.chain();
            let _ = tx.send(Got::Standard(standing_on(&c, &held.1, (fns.standard)(&c, &held.1), fns.begun)));
            let _ = tx.send(Got::Consent(consent(&c, &held.1)));
        }));
    }
    {
        let (held, tx) = (held.clone(), tx.clone());
        jobs.push(Box::new(move || {
            let _ = tx.send(Got::Names(names(&held.0.chain(), &held.1)));
        }));
    }
    {
        let (held, tx) = (held.clone(), tx.clone());
        jobs.push(Box::new(move || {
            let _ = tx.send(Got::Balance(balance(&held.0.chain(), &held.1.token)));
        }));
    }
    drop(tx);
    let (scope, action) = (eravon_chain::recall::scope(), eravon_chain::action::current().map(|a| a.worker()));
    let reading = std::thread::spawn(move || {
        let _on = action.map(eravon_chain::action::enter);
        eravon_chain::recall::within_all(&scope, || eravon_chain::read::side_by_side(jobs, |j: Job| j()))
    });
    let (mut standing, mut series, mut read, mut priced, mut consented, mut named, mut paid_from) = (None, None, None, None, None, None, None);
    let mut standard_said: Option<Result<(), Fail>> = None;
    for got in rx {
        match got {
            Got::Standing(s) => standing = Some(s),
            Got::Series(r) => series = Some(r),
            Got::Read(r) => read = Some(r),
            Got::Price(r) => priced = Some(r),
            Got::Standard(r) => standard_said = Some(r),
            Got::Consent(r) => consented = Some(r),
            Got::Names(r) => named = Some(r),
            Got::Balance(r) => paid_from = Some(r),
        }
        let (now, _) = checked(&p, &steps, h, standing.as_ref(), series.as_ref(), read.as_ref(), priced.as_ref(), standard_said.as_ref(), consented.as_ref());
        land(&page(&p, link, ordered(p.terms.series.is_some(), &now), buyer, None, h));
    }
    if let Err(e) = reading.join() {
        std::panic::resume_unwind(e);
    }
    let (standing, read) = (standing.unwrap_or_else(|| crate::buyer::standing(&sw, listing, &p, buyer, &crate::buyer::Money::Ask(&|| (h.begun)(c, &p)))), read.unwrap_or_default());
    let (checks, mut notes) = checked(&p, &steps, h, Some(&standing), series.as_ref(), Some(&read), priced.as_ref(), standard_said.as_ref(), consented.as_ref());
    steps = checks;
    let quotes: Vec<Option<k2::quote::Quote>> = read.iter().map(|(_, r)| r.as_ref().ok().and_then(|b| k2::quote::decode(b).ok())).collect();
    let spelled: Vec<Vec<u8>> = read.into_iter().map(|(_, r)| r.unwrap_or_default()).collect();
    let live = crate::buyer::live_on(c.w, c.now);
    let mut short: Vec<(usize, String, String)> = Vec::new();
    let mut acted: Vec<Note> = Vec::new();
    let mut unread: Vec<(usize, Vec<u64>)> = Vec::new();
    let open: Vec<usize> = (0..p.candidate_count()).filter(|n| !notes.iter().any(|(m, ..)| m == n)).collect();
    let held = std::sync::Arc::new((sw.held(), p.terms_text.clone(), buyer.to_string()));
    let gated = eravon_chain::read::side_by_side(open.clone(), move |n| {
        crate::shared::order_of(held.1.as_bytes(), n as u64, &held.2, &held.2, 0, eravon_standard::order::NO_PREV).ok().map(|ord| crate::buyer::act_gate(&held.0.wire(), &ord).0)
    });
    for (&n, gate) in open.iter().zip(gated) {
        let Some(gate) = gate else { continue };
        if !gate.unadded().is_empty() {
            unread.push((n, gate.unadded().to_vec()));
        }
        match act_note(n, &gate) {
            Some((note, true)) => {
                short.push((n, note.1.clone(), note.2.split_once(':').map_or(String::new(), |(_, w)| w.to_string())));
                notes.push(note);
            }
            Some((note, false)) => acted.push(note),
            None => {}
        }
    }
    steps.push(deposit_step(&open, &notes, h));
    let rest: Vec<usize> = open.iter().copied().filter(|n| !short.iter().any(|(m, ..)| m == n)).collect();
    notes.extend(acted);
    steps.push(act_step(&rest, &notes, h));
    land(&page(&p, link, ordered(p.terms.series.is_some(), &steps), buyer, None, h));
    let mut o = page(&p, link, steps, buyer, Some((&notes, &quotes)), h);
    o.deposit_short = short;
    for (n, chains) in unread {
        if let Some(x) = o.cands.iter_mut().find(|x| x.n == n) {
            x.unadded = chains;
        }
    }
    if o.steps.iter().any(|(n, s)| *n == PL_STEP_SERIES && matches!(s, State::Fail(..))) {
        o.series_held = crate::buyer::series_held_order(c.data, buyer, &p, &live);
    }
    let held = std::sync::Arc::new((PayHeld::of(c), p.clone(), spelled.clone()));
    let priced = eravon_chain::read::side_by_side(o.cands.iter().filter(|x| x.priced_at_open && x.choosable).map(|x| x.n).collect::<Vec<_>>(), move |n| fees(&held.0.chain(), &held.1, n, &held.2[n]));
    for (x, fees) in o.cands.iter_mut().filter(|x| x.priced_at_open && x.choosable).zip(priced) {
        match fees {
            Ok(f) => {
                x.lf = f.lf.to_dec();
                x.deposit = f.deposit.to_dec();
            }
            Err(f) => x.priced_why = f,
        }
    }
    for (x, (name, covenant)) in o.cands.iter_mut().zip(named.unwrap_or_else(|| names(c, &p))) {
        x.name = name;
        x.covenant = covenant;
    }
    if p.terms.series.as_ref().is_some_and(|s| s.stage > 1) {
        let prev = series.and_then(Result::ok);
        o.stage_waits = prev.zip(o.cands.iter().find(|x| x.choosable)).is_some_and(|(prev, x)| {
            crate::shared::order_of(p.terms_text.as_bytes(), x.n as u64, buyer, buyer, 0, &prev)
                .ok()
                .and_then(|ord| act(c, &ord).err())
                .is_some_and(|r| crate::buyer::stage_gate(&r))
        });
    }
    put_balance(&mut o, paid_from.unwrap_or_else(|| balance(c, &p.token)), h.gap, &p);
    Ok(o)
}
