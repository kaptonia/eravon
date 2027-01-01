use std::rc::Rc;
use std::sync::OnceLock;

use eravon_literals::json::Out;

use crate::fault::{Fault, R};
use crate::shared::Flags;

pub use eravon_buyer::topup::*;

pub trait Port: Sync {
    fn by_flag(&self, c: &crate::home::Ctx) -> R<Rc<dyn Fill>>;
}

static PORT: OnceLock<&'static dyn Port> = OnceLock::new();

pub fn install(p: &'static dyn Port) {
    let _ = PORT.set(p);
}

pub const FLAG: &str = "--gasless";
pub const MEMBER: &str = "gasless";

pub const SHORT: &str = "topup";

fn short_row(what: eravon_buyer::agent::Top, chain: u64, need: &str, have: &str, to: &str, token: Option<&str>, link: String) -> Out {
    let s = |x: &str| Out::S(x.to_string());
    Out::O(vec![("chain", Out::N(chain)), ("have", s(have)), ("link", Out::S(link)), ("need", s(need)), ("to", s(to)), ("token", token.map_or(Out::Null, s)), ("what", s(what.word()))])
}

pub fn lf_short(c: &crate::home::Ctx, w: &crate::shared::Wire, who: &str, instance: &str, token: &str, need: &str, have: &str) -> R<Option<Out>> {
    use eravon_buyer::agent::{Top, Topup};
    let Some(b) = eravon_vault::bound::of(&c.data, who).map_err(crate::home::down)? else { return Ok(None) };
    let to = instance.to_ascii_lowercase();
    let link = Topup { what: Top::Lf, chain: w.chain_id, key: who.to_ascii_lowercase(), order: Some(to.clone()) }.link(&b.wallet);
    Ok(Some(short_row(Top::Lf, w.chain_id, need, have, &to, Some(token), link)))
}

fn fee_short(b: &eravon_vault::bound::Bound, s: &Short, order: Option<&str>) -> Out {
    use eravon_buyer::agent::{is_address, Top, Topup};
    let link = Topup { what: Top::Fee, chain: s.chain, key: s.who.clone(), order: order.map(str::to_ascii_lowercase).filter(|o| is_address(o)) }.link(&b.wallet);
    short_row(Top::Fee, s.chain, &s.need, &s.have, &s.who, None, link)
}

fn with_short(out: &mut Out, row: Out) {
    let Out::O(m) = out else { return };
    match m.iter_mut().find(|(k, _)| *k == SHORT) {
        Some((_, Out::A(all))) => all.push(row),
        _ => m.push((SHORT, Out::A(vec![row]))),
    }
    m.sort_by(|a, b| a.0.cmp(b.0));
}

fn swaps_itself(f: &Flags) -> bool {
    ["wallet-swap", "wallet-quote", "wallet-wrap", "wallet-unwrap", "wallet-bridge"].iter().any(|v| f.verb.starts_with(v))
}

pub(crate) fn by_flag(c: &crate::home::Ctx, f: &Flags, refuse: &dyn Fn(Fault) -> Out, g: impl FnOnce() -> R<Out>) -> Out {
    let kept = crate::bound::of(c, f).ok().flatten().map(|(_, b)| b);
    let on = crate::send::asked(f) && (f.one(FLAG) == Some("true") || (kept.is_some() && f.one(FLAG).is_none() && !swaps_itself(f)));
    let fill = match PORT.get().filter(|_| on).map(|p| p.by_flag(c)).transpose() {
        Ok(x) => x,
        Err(e) => return refuse(e),
    };
    if fill.is_none() && kept.is_none() {
        return g().unwrap_or_else(refuse);
    }
    let (got, short) = under(fill.clone(), g);
    let mut out = got.unwrap_or_else(refuse);
    if let (Some(b), Some(s)) = (&kept, &short) {
        with_short(&mut out, fee_short(b, s, f.one("--instance")));
    }
    let Some(fill) = fill else { return out };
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
    use crate::shared::Wire;
    use eravon_standard as a1;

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
