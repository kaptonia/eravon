use eravon_standard as a1;
use eravon_terms::u256::U256;

#[cfg(not(feature = "net"))]
use crate::page::eravon_vault;
use crate::shared::Wire;

pub type Why = (String, String);

pub fn a1w(f: a1::fault::Fault) -> Why {
    (f.name(), f.detail())
}

pub fn watch_wire(w: &Wire) -> eravon_watch::Wire<'_> {
    eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries }
}

pub fn refund_need(w: &Wire, instance: &str, case_id: &str) -> Result<(U256, U256, U256), Why> {
    fee_of(w, instance, case_id).map(|f| (f.lf, f.stray, f.need))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fee {
    pub lf: U256,
    pub stray: U256,
    pub need: U256,
    pub token: String,
}

pub fn fee_of(w: &Wire, instance: &str, case_id: &str) -> Result<Fee, Why> {
    let sw = watch_wire(w);
    let v = eravon_dispute::view::case_now(&sw, instance, case_id)?;
    let st = a1::chain::status(&w.t, &w.table, instance).map_err(a1w)?.value;
    let stray = eravon_watch::poll::stray(&sw, instance, &v.token, &st, &v.amount)?;
    let need = if v.lf.cmp_u(&stray) == std::cmp::Ordering::Greater { v.lf.overflowing_sub(&stray).0 } else { U256::from_be(&[0u8; 32]) };
    Ok(Fee { lf: v.lf, stray, need, token: v.token })
}

pub fn refund_fee(w: &Wire, instance: &str, case_id: &str, payer: &str) -> Result<Fee, Why> {
    let f = fee_of(w, instance, case_id)?;
    covered(w, &f, payer)?;
    Ok(f)
}

pub fn covered(w: &Wire, f: &Fee, payer: &str) -> Result<(), Why> {
    if !f.need.is_zero() {
        let have = U256::from_be(&a1::chain::erc20_balance(&w.t, &w.table, &f.token, payer).map_err(a1w)?.value);
        if f.need.cmp_u(&have) == std::cmp::Ordering::Greater {
            let short = a1::precheck::word(&w.t, &w.table, &f.token, &f.need.overflowing_sub(&have).0.to_be());
            return Err(("E_P6_SHORT".into(), format!("诉讼费不足 {short},请转入 {payer}")));
        }
    }
    Ok(())
}

pub fn pull_fee(w: &Wire, instance: &str, case_id: &str, me: &str) -> Result<(Fee, String), Why> {
    let frozen = a1::chain::stage(&w.t, &w.table, instance).map_err(a1w)?.value.buyer_key;
    let f = fee_of(w, instance, case_id)?;
    if !f.need.is_zero() && !frozen.eq_ignore_ascii_case(me) {
        return Err(("E_P6_PULL_KEY".into(), format!("拉取只从冻结的 buyerKey {frozen} 拉,{me} 不是它;请先把诉讼费转到订单,再申请退款")));
    }
    covered(w, &f, &frozen)?;
    Ok((f, frozen))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owed {
    pub token: String,
    pub payout: String,
    pub amount: String,
    pub balance: String,
}

pub fn payout_of(chain: Option<&eravon_dispute::view::CaseView>, pack: Option<&[u8]>) -> Result<String, Why> {
    if let Some(p) = chain.map(|v| v.buyer_payout.clone()).filter(|p| !p.is_empty() && p.trim_start_matches("0x").chars().any(|x| x != '0')) {
        return Ok(p);
    }
    let pk = pack.and_then(eravon_orders::table::pack_of).ok_or_else(|| ("E_P6_NO_PAYOUT".to_string(), "无法读取退款地址".to_string()))?;
    Ok(pk.receipt.buyer_payout.to_ascii_lowercase())
}

pub fn owed(w: &Wire, instance: &str, order_token: &str, chain: Option<&eravon_dispute::view::CaseView>, pack: Option<&[u8]>, token: Option<&str>) -> Result<Owed, Why> {
    let token = match token {
        Some(t) => eravon_vault::payout::accept(t.trim()).map_err(|e| (e.name().to_string(), e.detail()))?,
        None => order_token.to_string(),
    };
    let payout = payout_of(chain, pack)?;
    let balance = U256::from_be(&a1::chain::erc20_balance(&w.t, &w.table, &token, instance).map_err(a1w)?.value);
    let case_token = chain.is_some_and(|v| v.phase != 0 && v.token.eq_ignore_ascii_case(&token));
    let amount = if !case_token {
        balance
    } else {
        let owed = U256::from_be(&a1::chain::owed(&w.t, &w.table, instance, &payout, &token).map_err(a1w)?.value);
        let stray = match chain {
            Some(v) if v.phase >= 4 => {
                let st = a1::chain::status(&w.t, &w.table, instance).map_err(a1w)?.value;
                eravon_watch::poll::stray(&watch_wire(w), instance, &token, &st, &v.amount)?
            }
            _ => U256::from_be(&[0u8; 32]),
        };
        owed.overflowing_add(&stray).0
    };
    Ok(Owed { token, payout, amount: amount.to_dec(), balance: balance.to_dec() })
}

pub fn sweep_due(w: &Wire, instance: &str, order_token: &str, chain: Option<&eravon_dispute::view::CaseView>, pack: Option<&[u8]>, token: Option<&str>) -> Result<Owed, Why> {
    let o = owed(w, instance, order_token, chain, pack, token)?;
    nothing(&o)?;
    Ok(o)
}

pub fn nothing(o: &Owed) -> Result<(), Why> {
    if o.amount == "0" {
        return Err(("E_P6_NOTHING".into(), format!("没有可取回的 {}", o.token)));
    }
    Ok(())
}

