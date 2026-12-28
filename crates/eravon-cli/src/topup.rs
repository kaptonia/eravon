use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

use eravon_literals::json::Out;
use eravon_standard as a1;

use crate::fault::{Fault, R};
use crate::send::Plan;
use crate::shared::{Flags, Wire};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Short {
    pub chain: u64,
    pub who: String,
    pub have: String,
    pub need: String,
    pub moves: Vec<(String, String)>,
}

impl Short {
    fn of(w: &Wire, who: &str, have: &str, need: &str, calls: &[&a1::call::Call]) -> Short {
        Short { chain: w.chain_id, who: who.to_ascii_lowercase(), have: have.to_string(), need: need.to_string(), moves: calls.iter().filter_map(|c| moved(c)).collect() }
    }

    pub fn fault(&self) -> Fault {
        crate::send::fee_short(self.chain, &self.have, &self.need)
    }
}

fn moved(c: &a1::call::Call) -> Option<(String, String)> {
    let args = c.data.strip_prefix(&a1::sol::ERC20_TRANSFER.selector()[..])?;
    let amount: [u8; 32] = args.get(32..64)?.try_into().ok()?;
    Some((c.to.to_ascii_lowercase(), eravon_terms::u256::U256::from_be(&amount).to_dec()))
}

pub trait Fill {
    fn fill(&self, w: &Wire, s: &Short) -> R<()>;
    fn told(&self) -> Option<Out>;
}

pub trait Port: Sync {
    fn by_flag(&self, c: &crate::home::Ctx) -> R<Rc<dyn Fill>>;
}

static PORT: OnceLock<&'static dyn Port> = OnceLock::new();

pub fn install(p: &'static dyn Port) {
    let _ = PORT.set(p);
}

thread_local! {
    static HERE: RefCell<Option<Rc<dyn Fill>>> = const { RefCell::new(None) };
    static LEFT: RefCell<Option<Short>> = const { RefCell::new(None) };
}

pub fn under<T>(fill: Option<Rc<dyn Fill>>, f: impl FnOnce() -> T) -> (T, Option<Short>) {
    struct Back(Option<Rc<dyn Fill>>, Option<Short>);
    impl Drop for Back {
        fn drop(&mut self) {
            HERE.with(|h| *h.borrow_mut() = self.0.take());
            LEFT.with(|l| *l.borrow_mut() = self.1.take());
        }
    }
    let _back = Back(HERE.with(|h| std::mem::replace(&mut *h.borrow_mut(), fill)), LEFT.with(|l| l.borrow_mut().take()));
    let got = f();
    (got, LEFT.with(|l| l.borrow_mut().take()))
}

pub(crate) fn met() {
    LEFT.with(|l| l.borrow_mut().take());
}

pub(crate) fn left(w: &Wire, who: &str, have: &str, need: &str, calls: &[&a1::call::Call]) -> Fault {
    let s = Short::of(w, who, have, need, calls);
    let f = s.fault();
    LEFT.with(|l| *l.borrow_mut() = Some(s));
    f
}

pub(crate) fn short(w: &Wire, who: &str, have: &str, need: &str, calls: &[&a1::call::Call]) -> R<()> {
    let said = left(w, who, have, need, calls);
    let Some(fill) = HERE.with(|h| h.borrow().clone()) else { return Err(said) };
    fill.fill(w, &Short::of(w, who, have, need, calls))?;
    met();
    Ok(())
}

pub fn planned(w: &Wire, who: &str, calls: &[&a1::call::Call], make: &dyn Fn() -> R<Plan>, covers: &dyn Fn(&Plan) -> R<()>) -> R<Plan> {
    let p = make()?;
    let Err(f) = covers(&p) else {
        met();
        return Ok(p);
    };
    if p.cost.covered() {
        return Err(f);
    }
    short(w, who, &p.cost.balance, &p.cost.need, calls)?;
    let p = make()?;
    covers(&p).map_err(|f| if p.cost.covered() { f } else { left(w, who, &p.cost.balance, &p.cost.need, calls) })?;
    Ok(p)
}

pub const FLAG: &str = "--gasless";
pub const MEMBER: &str = "gasless";

pub(crate) fn by_flag(c: &crate::home::Ctx, f: &Flags, refuse: &dyn Fn(Fault) -> Out, g: impl FnOnce() -> R<Out>) -> Out {
    let on = f.one(FLAG) == Some("true") && crate::send::asked(f);
    let Some(p) = PORT.get().filter(|_| on) else { return g().unwrap_or_else(refuse) };
    let fill = match p.by_flag(c) {
        Ok(x) => x,
        Err(e) => return refuse(e),
    };
    let (got, _) = under(Some(fill.clone()), g);
    let mut out = got.unwrap_or_else(refuse);
    if let (Out::O(m), Some(told)) = (&mut out, fill.told()) {
        m.retain(|(k, _)| *k != MEMBER);
        m.push((MEMBER, told));
        m.sort_by(|a, b| a.0.cmp(b.0));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Once(std::cell::Cell<u32>, bool);

    impl Fill for Once {
        fn fill(&self, _w: &Wire, s: &Short) -> R<()> {
            self.0.set(self.0.get() + 1);
            if self.1 { Ok(()) } else { Err(s.fault()) }
        }

        fn told(&self) -> Option<Out> {
            None
        }
    }

    fn wire() -> Wire {
        let table = eravon_chain::endpoints::Table::new(8453, vec!["http://127.0.0.1:9".to_string()]).expect("a table");
        Wire { t: eravon_chain::transport::Auto::web_roots().expect("roots"), table, source: crate::home::Source::Inline, chain_id: 8453, logic: String::new(), registries: Vec::new() }
    }

    #[test]
    fn a_shortage_is_handed_back_unless_the_person_brought_a_way_to_fill_it() {
        let w = wire();
        let pay = a1::call::erc20_transfer("0x00000000000000000000000000000000000000c0", "0x00000000000000000000000000000000000000b0", &eravon_terms::u256::U256::from_u64(10_000_000).to_be()).expect("a call");
        let (got, seen) = under(None, || short(&w, "0xAB", "1", "9", &[&pay]));
        assert!(got.is_err_and(|f| crate::send::fee_gap(&f.detail()).is_some()), "with nothing brought it is refused as before");
        let seen = seen.expect("victim: a person told a step costs too much and never offered to pay with USDC");
        assert_eq!((seen.chain, seen.who.as_str(), seen.need.as_str()), (8453, "0xab", "9"));
        assert_eq!(seen.moves, vec![("0x00000000000000000000000000000000000000c0".to_string(), "10000000".to_string())], "victim: a buyer whose USDC is swapped away and who then cannot pay the order");
        let fill = Rc::new(Once(Default::default(), true));
        let (got, seen) = under(Some(fill.clone()), || short(&w, "0xAB", "1", "9", &[]));
        assert!(got.is_ok() && seen.is_none() && fill.0.get() == 1);
        assert!(under(None, || short(&w, "0xAB", "1", "9", &[])).0.is_err(), "victim: a seller whose next step swaps by itself with what an earlier press agreed to");
        let (got, seen) = under(Some(Rc::new(Once(Default::default(), false))), || short(&w, "0xAB", "1", "9", &[]));
        assert!(got.is_err() && seen.is_some(), "not filled: asked again, not sent");
    }
}
