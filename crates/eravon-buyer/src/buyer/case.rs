use super::*;

pub struct Cancel {
    pub case_id: String,
    pub instance: String,
    pub deploy: Option<a1::call::Call>,
    pub cancel: a1::call::Call,
}

pub fn opened(phase: u64) -> Fault {
    Fault::Down {
        layer: "V2",
        token: E_CANCEL_OPENED.into(),
        why: format!("案已开(阶段 {phase}),撤单不成:请卖家退款(refund),或等案件自己的钟(判官未接单或交付逾期即退回)"),
    }
}

pub fn phase_of(w: &shared::Wire, instance: &str, case: a1::chain::CaseOf<'_>) -> R<u64> {
    let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    Ok(eravon_watch::poll::phase(&sw, instance, case).map_err(|(token, why)| Fault::Down { layer: "S4", token, why })?.0)
}

pub fn cancel_legs(k: &Cancel) -> Vec<crate::send::Leg<'_>> {
    use crate::send::Leg;
    match &k.deploy {
        Some(d) => vec![Leg::Call(d), Leg::Later(&k.cancel, eravon_literals::constants::CANCEL_GAS)],
        None => vec![Leg::Call(&k.cancel)],
    }
}

pub fn cancel_plan(w: &shared::Wire, who: &str, k: &Cancel, base: &crate::send::Opts) -> R<Option<crate::send::Plan>> {
    if k.deploy.is_none() {
        return Ok(None);
    }
    crate::send::plan(w, who, &cancel_legs(k), base).map(Some)
}

pub fn cancel_afford(w: &shared::Wire, p: &crate::send::Plan) -> R<()> {
    p.afford(w.chain_id)
}


pub fn cancel_funded(w: &shared::Wire, who: &str, k: &Cancel, base: &crate::send::Opts) -> R<Option<crate::send::Plan>> {
    if k.deploy.is_none() {
        return Ok(None);
    }
    let legs = cancel_legs(k);
    let calls: Vec<&a1::call::Call> = k.deploy.iter().chain([&k.cancel]).collect();
    crate::topup::planned(w, who, &calls, &|| crate::send::plan(w, who, &legs, base), &|p| cancel_afford(w, p)).map(Some)
}

pub fn cancel_calls(w: &shared::Wire, o: &a1::order::Order, logic: &str) -> R<Cancel> {
    let d = o.derive(w.chain_id, logic)?;
    let phase = phase_of(w, &d.instance, a1::chain::CaseOf::Id(&d.salt))?;
    if phase != 0 {
        return Err(opened(phase));
    }
    stage_lets_cancel(w, &o.prev)?;
    let (code, _) = eravon_chain::read::code(&w.t, &w.table, &d.instance, eravon_chain::seam::TAG_LATEST)?;
    let deploy = if code.is_empty() { Some(a1::call::deploy_instance(&d.salt, logic)?) } else { None };
    Ok(Cancel { case_id: hex(&d.salt), instance: d.instance.clone(), deploy, cancel: a1::call::cancel_at(o, &d.instance, &[], logic)? })
}

pub fn stage_lets_cancel(w: &shared::Wire, prev: &str) -> R<()> {
    if prev.eq_ignore_ascii_case(a1::order::NO_PREV) {
        return Ok(());
    }
    let got = match a1::chain::stage(&w.t, &w.table, prev) {
        Ok(r) => Ok(r.value),
        Err(e) if eravon_watch::act::unread(&e.name()) => return Err(e.into()),
        Err(e) => Err(e.detail()),
    };
    match cancel_held(prev, &got) {
        None => Ok(()),
        Some(why) => Err(a1::fault::Fault::Precheck { gate: a1::precheck::GATE_STAGE, why }.into()),
    }
}


pub fn cancel_held(prev: &str, got: &Result<a1::chain::Stage, String>) -> Option<String> {
    match got {
        Ok(s) if s.later_cancellable() => None,
        Ok(s) if !s.ended => Some(format!("StageHeld:前段 {prev} 还没结束,这一段撤不了")),
        Ok(_) => Some(format!("StageHeld:前段 {prev} 结束时买家没有份额,这一段撤不了")),
        Err(e) => Some(format!("StageHeld:前段 {prev} 读不成本标准的实例:{e}")),
    }
}

pub fn cancel_lost(w: &shared::Wire, instance: &str, case_id: &str, reverted: Fault) -> Fault {
    match phase_of(w, instance, a1::chain::CaseOf::Text(case_id)) {
        Ok(p) if p != 0 => opened(p),
        _ => reverted,
    }
}

pub const E_CANCEL_OPENED: &str = "E_CANCEL_OPENED";
