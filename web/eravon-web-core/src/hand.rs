use crate::acting::At;
use crate::safe::{marks, marks_change, Lack};
use crate::say::{num_of, obj, str_of, text};
use crate::shelf::Change;
use crate::web::Web;
use eravon_after::act;
use eravon_after::fault::R;
use eravon_literals::json::{read_raw, write, Out, Raw};
use eravon_standard as a1;
use eravon_terms::derive;

pub const KIND: &str = "confirm-handed";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub case: String,
    pub chain: u64,
    pub instance: String,
    pub by: String,
    pub at: u64,
    pub sig: String,
}

impl Mark {
    pub fn read(v: &Raw) -> Option<Mark> {
        if str_of(v, "kind").as_deref() != Some(KIND) {
            return None;
        }
        Some(Mark { case: str_of(v, "case")?, chain: num_of(v, "chain")?, instance: str_of(v, "instance")?, by: str_of(v, "by")?, at: num_of(v, "at")?, sig: str_of(v, "sig")? })
    }

    fn raw(&self) -> Option<Raw> {
        let s = |x: &str| text(x);
        read_raw(&write(&obj(vec![("at", Out::N(self.at)), ("by", s(&self.by)), ("case", s(&self.case)), ("chain", Out::N(self.chain)), ("instance", s(&self.instance)), ("kind", s(KIND)), ("sig", s(&self.sig))]))).ok()
    }
}

pub fn digest(at: &At) -> R<(String, [u8; 32])> {
    let (w, c) = (at.wire(), &at.case);
    act::guard(c)?;
    act::chain(c)?;
    let logic = c.logic();
    if !a1::chain::acting_key(&w.t, &w.table, &c.buyer_key, eravon_literals::constants::trial_logic(&logic))?.eq_ignore_ascii_case(&at.me) {
        return Err(a1::fault::Fault::Precheck { gate: a1::precheck::GATE_CURRENT, why: format!("NotCurrent:本席钥 {} 不是为买家钥 {} 行事的钥", at.me, c.buyer_key) }.into());
    }
    Ok((c.case_id.clone(), derive::digest(w.chain_id, &c.instance, &derive::Action::Confirm.struct_hash())))
}

impl Web {
    fn marks_here(&self) -> Option<Vec<Raw>> {
        marks(&self.shelf, &self.open.as_ref()?.master)
    }

    pub(crate) fn hand_marks(&self) -> Vec<Mark> {
        self.marks_here().unwrap_or_default().iter().filter_map(Mark::read).collect()
    }

    pub(crate) fn handed_by(&self, case: &str, chain: u64) -> Option<String> {
        self.hand_marks().into_iter().find(|m| m.chain == chain && m.case.eq_ignore_ascii_case(case)).map(|m| m.by)
    }

    pub(crate) fn hand_change(&self, m: &Mark) -> Result<Change, Lack> {
        let master = self.open.as_ref().map(|o| o.master.clone()).ok_or(Lack::Memory)?;
        let mut all = self.marks_here().ok_or(Lack::Memory)?;
        all.retain(|x| !Mark::read(x).is_some_and(|x| x.chain == m.chain && x.case.eq_ignore_ascii_case(&m.case)));
        all.extend(m.raw());
        marks_change(&self.host, &master, &all)
    }

    pub(crate) fn hands_unfiled(&self) -> Vec<String> {
        let had = self.handed.as_ref().map(|h| h.marks.as_slice()).unwrap_or_default();
        self.hand_marks().into_iter().map(|m| m.case).filter(|c| !had.contains(c)).collect()
    }
}
