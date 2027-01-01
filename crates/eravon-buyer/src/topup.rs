use std::cell::RefCell;
use std::rc::Rc;

use eravon_literals::json::Out;
use eravon_standard as a1;

use crate::fault::{Fault, R};
use crate::send::Plan;
use crate::shared::Wire;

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

pub fn moved(c: &a1::call::Call) -> Option<(String, String)> {
    let args = c.data.strip_prefix(&a1::sol::ERC20_TRANSFER.selector()[..])?;
    let amount: [u8; 32] = args.get(32..64)?.try_into().ok()?;
    Some((c.to.to_ascii_lowercase(), eravon_terms::u256::U256::from_be(&amount).to_dec()))
}

pub trait Fill {
    fn fill(&self, w: &Wire, s: &Short) -> R<()>;
    fn told(&self) -> Option<Out>;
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

pub fn met() {
    LEFT.with(|l| l.borrow_mut().take());
}

pub fn left(w: &Wire, who: &str, have: &str, need: &str, calls: &[&a1::call::Call]) -> Fault {
    let s = Short::of(w, who, have, need, calls);
    let f = s.fault();
    LEFT.with(|l| *l.borrow_mut() = Some(s));
    f
}

pub fn short(w: &Wire, who: &str, have: &str, need: &str, calls: &[&a1::call::Call]) -> R<()> {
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
