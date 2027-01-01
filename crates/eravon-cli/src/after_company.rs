use eravon_link as k3;
use eravon_standard as a1;
use eravon_terms::u256::U256;
use a1::company::Item;
use a1::proposal::{Original, Plan};

use crate::shared::Wire;

pub use eravon_buyer::after_company::*;

pub struct At<'a> {
    pub instance: &'a str,
    pub case_id: &'a str,
    pub token: &'a str,
    pub window_end: u64,
}

pub struct Evidence<'a> {
    pub manifest: [u8; 32],
    pub bytes: Option<&'a [u8]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Wallet,
    Personal,
}

impl Form {
    pub fn of(s: &str) -> Option<Form> {
        match s {
            "wallet" => Some(Form::Wallet),
            "personal" => Some(Form::Personal),
            _ => None,
        }
    }
}

fn instance_call(call: &a1::call::Call, fun: a1::sol::Fun) -> Result<(a1::proposal::PCall, Original), Why> {
    Ok((a1::proposal::of_call(call).map_err(a1w)?, instance_abi(&[fun])?))
}

fn confirm_to<'a>(instance: &'a str, _logic: &'a str) -> &'a str {
    instance
}


pub fn confirm_plan(w: &Wire, at: &At<'_>) -> Result<Plan, Why> {
    a1::chain::code_matches(&w.t, &w.table, at.instance, &w.logic, a1::chain::CaseOf::Text(at.case_id)).map_err(a1w)?;
    let (pc, abi) = instance_call(&a1::call::Action::Confirm.call(confirm_to(at.instance, &w.logic)).map_err(a1w)?, a1::sol::CONFIRM)?;
    Ok(Plan { verb: "confirm", calls: vec![pc], originals: vec![abi], items: Vec::new(), face: Vec::new(), instance: at.instance.to_string() })
}

fn wallet_leg(form: Form, need: &U256) -> bool {
    form == Form::Wallet && !need.is_zero()
}


pub fn dispute_plan(w: &Wire, at: &At<'_>, form: Form, wallet: &str, first: Option<&Evidence<'_>>) -> Result<Plan, Why> {
    a1::chain::code_matches(&w.t, &w.table, at.instance, &w.logic, a1::chain::CaseOf::Text(at.case_id)).map_err(a1w)?;
    eravon_dispute::refund::dispute_open(&watch_wire(w), at.instance, at.case_id)?;
    let (_, _, need) = refund_need(w, at.instance, at.case_id)?;
    let owed = (!wallet_leg(form, &need) && !need.is_zero()).then(|| a1::precheck::word(&w.t, &w.table, at.token, &need.to_be()));
    let (calls, originals, face) = dispute_material(at, form, wallet, &need, owed.as_deref(), first)?;
    Ok(Plan { verb: "dispute", calls, originals, items: vec![Item::Deadline { name: "t2", who: String::new(), at: at.window_end }], face, instance: at.instance.to_string() })
}

fn dispute_material(at: &At<'_>, form: Form, wallet: &str, need: &U256, owed: Option<&str>, first: Option<&Evidence<'_>>) -> Result<(Vec<a1::proposal::PCall>, Vec<Original>, Vec<String>), Why> {
    let mut calls = Vec::new();
    let mut originals = Vec::new();
    let mut face = Vec::new();
    if wallet_leg(form, need) {
        let (pay, abi) = a1::proposal::wallet_pay(wallet, at.token, at.instance, &need.to_be()).map_err(a1w)?;
        calls.push(pay);
        originals.push(abi);
    } else if let Some(word) = owed {
        face.push(format!("个人垫付:执行之前先把诉讼费 {word} 转到实例 {};提案不动公司的钱。", at.instance));
    }
    let mut funs = vec![a1::sol::DISPUTE];
    calls.push(a1::proposal::of_call(&a1::call::Action::Dispute.call(at.instance).map_err(a1w)?).map_err(a1w)?);
    let mut evidence = None;
    if let Some(ev) = first {
        let case_id = a1::order::b32_of("案号", at.case_id).map_err(a1w)?;
        funs.push(a1::sol::COMMIT);
        calls.push(a1::proposal::of_call(&a1::call::Action::Commit { case_id, manifest: ev.manifest }.call(at.instance).map_err(a1w)?).map_err(a1w)?);
        evidence = ev.bytes.map(|b| Original { kind: a1::proposal::EVIDENCE_DOC_KIND.into(), name: a1::proposal::EVIDENCE_DOC_NAME.into(), bytes: b.to_vec() });
        face.push(a1::proposal::FACE_EVIDENCE.to_string());
    }
    originals.push(instance_abi(&funs)?);
    originals.extend(evidence);
    Ok((calls, originals, face))
}

fn instance_abi(funs: &[a1::sol::Fun]) -> Result<Original, Why> {
    a1::proposal::abi_doc(funs, a1::proposal::INSTANCE_ABI_NAME).map_err(a1w)
}

fn evidence_items(w: &Wire, instance: &str, case_id: &[u8; 32]) -> Result<Vec<Item>, Why> {
    Ok(vec![a1::company::evidence_item(&w.t, &w.table, instance, case_id).map_err(a1w)?])
}


pub fn commit_plan(w: &Wire, at: &At<'_>, ev: &Evidence<'_>) -> Result<Plan, Why> {
    a1::chain::code_matches(&w.t, &w.table, at.instance, &w.logic, a1::chain::CaseOf::Text(at.case_id)).map_err(a1w)?;
    let case_id = a1::order::b32_of("案号", at.case_id).map_err(a1w)?;
    let (pc, abi) = instance_call(&a1::call::Action::Commit { case_id, manifest: ev.manifest }.call(at.instance).map_err(a1w)?, a1::sol::COMMIT)?;
    let mut originals = vec![abi];
    if let Some(b) = ev.bytes {
        originals.push(Original { kind: a1::proposal::EVIDENCE_DOC_KIND.into(), name: a1::proposal::EVIDENCE_DOC_NAME.into(), bytes: b.to_vec() });
    }
    Ok(Plan { verb: "commit", calls: vec![pc], originals, items: evidence_items(w, at.instance, &case_id)?, face: vec![a1::proposal::FACE_EVIDENCE.to_string()], instance: at.instance.to_string() })
}

fn settle_extra(_w: &Wire, _company: &str, _digest: &[u8; 32]) -> Result<Vec<(a1::proposal::PCall, Vec<Original>)>, Why> {
    Ok(Vec::new())
}


pub fn settle_plan(w: &Wire, company: &str, instance: &str, case_id: &str, st: &k3::settle::Settle, digest: &[u8; 32]) -> Result<Plan, Why> {
    a1::chain::code_matches(&w.t, &w.table, instance, &w.logic, a1::chain::CaseOf::Text(case_id)).map_err(a1w)?;
    let sig_seller = if st.sig.is_empty() { Vec::new() } else { a1::order::bytes_of("卖家签名", &st.sig).map_err(a1w)? };
    let expiry = U256::from_dec(&st.expiry.to_string()).unwrap_or_else(|| U256::from_be(&[0u8; 32])).to_be();
    let buyer_bps = u16::try_from(st.buyer_bps).map_err(|_| ("E_P6_SETTLE_FORM".to_string(), "买家份额超界".to_string()))?;
    let mut calls = Vec::new();
    let mut originals = Vec::new();
    for (pc, docs) in settle_extra(w, company, digest)? {
        calls.push(pc);
        originals.extend(docs);
    }
    let (pc, abi) = instance_call(&a1::call::Action::Settle { buyer_bps, expiry, sig_buyer: Vec::new(), sig_seller }.call(instance).map_err(a1w)?, a1::sol::SETTLE)?;
    calls.push(pc);
    originals.push(abi);
    Ok(Plan { verb: "settle", calls, originals, items: vec![Item::Deadline { name: "settleExpiry", who: String::new(), at: st.expiry }], face: Vec::new(), instance: instance.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_originals_of_a_proposal_share_a_name() {
        let (instance, token, wallet) = (format!("0x{}", "11".repeat(20)), format!("0x{}", "22".repeat(20)), format!("0x{}", "33".repeat(20)));
        let case_id = format!("0x{}", "44".repeat(32));
        let at = At { instance: &instance, case_id: &case_id, token: &token, window_end: 1 };
        let manifest = [7u8; 32];
        let bytes = b"{\"manifest\":1}".to_vec();
        let firsts = [None, Some(Evidence { manifest, bytes: Some(&bytes) }), Some(Evidence { manifest, bytes: None })];
        let owed = U256::from_dec("5").expect("five");
        let none = U256::from_dec("0").expect("zero");
        let to = a1::order::addr_of("实例", &instance).expect("an address");
        for (form, need, word) in [(Form::Wallet, &owed, None), (Form::Wallet, &none, None), (Form::Personal, &owed, Some("5"))] {
            for first in &firsts {
                let (calls, originals, _) = dispute_material(&at, form, &wallet, need, word, first.as_ref()).expect("the material");
                let mut names: Vec<&str> = originals.iter().map(|o| o.name.as_str()).collect();
                names.sort();
                let n = names.len();
                names.dedup();
                assert_eq!(names.len(), n, "{form:?} need {} first {}: {names:?}", need.to_dec(), first.is_some());
                let abi = originals.iter().find(|o| o.name == a1::proposal::INSTANCE_ABI_NAME).expect("the instance abi");
                let listed = String::from_utf8(abi.bytes.clone()).expect("text");
                for c in calls.iter().filter(|c| c.to == to) {
                    let f = [a1::sol::DISPUTE, a1::sol::COMMIT].into_iter().find(|f| c.data.starts_with(&f.selector())).expect("an instance function");
                    assert!(listed.contains(&format!("\"name\":\"{}\"", f.name)), "{} listed in the one abi: {listed}", f.name);
                }
                assert_eq!(calls.iter().filter(|c| c.to == to).count(), 1 + first.is_some() as usize);
            }
        }
        let mut own = [a1::proposal::INSTANCE_ABI_NAME, a1::proposal::LOGIC_ABI_NAME, a1::proposal::WALLET_ABI_NAME, a1::proposal::EVIDENCE_DOC_NAME, "settle-offer.json"];
        own.sort();
        assert!(own.windows(2).all(|w| w[0] != w[1]), "{own:?}");
    }
}
