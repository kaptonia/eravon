use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

use eravon_cli::fault::{Fault as Cf, R};
use eravon_cli::shared::Wire;
use eravon_cli::topup::{self as tu, Short};
use eravon_literals::json::Out;
use eravon_terms::u256::U256;
use eravon_wallet::ahead as wa;
use eravon_wallet::gasless as gl;

use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::ahead::{self as ah, Fuel, Need};
use crate::house::desk::Site;
use crate::house::flow::Ask;
use crate::house::landed::Landed;
use crate::house::seller::Said;
use crate::house::shell::Seat;
use crate::shell::Shell;
use crate::task::Kind;

pub const SHEET: &str = "step-gas";
const ROUNDS: usize = 3;

fn dec(s: &str) -> U256 {
    U256::from_dec(s).unwrap_or(U256::ZERO)
}

fn cf(s: Said) -> Cf {
    Cf::Down { layer: "P9", token: s.name, why: s.detail }
}

fn moved(s: &Short, coin: &str) -> U256 {
    s.moves.iter().filter(|(t, _)| t.eq_ignore_ascii_case(coin)).fold(U256::ZERO, |sum, (_, a)| sum.overflowing_add(&dec(a)).0)
}

pub fn need_of(s: &Short, path: U256) -> Need {
    Need { chain: s.chain, need: dec(&s.need), have: dec(&s.have), path, goods: gl::usdc_on(s.chain).map_or(U256::ZERO, |u| moved(s, u)), deposit: None }
}

fn path_on(w: &Wire, s: &Short) -> U256 {
    let need = dec(&s.need);
    wa::price_on(w).map_or(need, |p| wa::wanted(&p, wa::LATER_GAS, &need, &need))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Swapped {
    pub chain: u64,
    pub flow: String,
    pub sell: String,
    pub least: String,
    pub state: &'static str,
}

impl Swapped {
    fn out(&self) -> Out {
        let s = |x: &str| Out::S(x.to_string());
        Out::O(vec![("chainId", Out::N(self.chain)), ("flow", s(&self.flow)), ("least", s(&self.least)), ("sell", s(&self.sell)), ("state", s(self.state))])
    }
}

pub fn told(all: &[Swapped]) -> Option<Out> {
    (!all.is_empty()).then(|| Out::A(all.iter().map(Swapped::out).collect()))
}

pub fn with_swaps(v: Out, done: &Mutex<Vec<Swapped>>) -> Out {
    match (v, told(&done.lock().unwrap_or_else(|e| e.into_inner()))) {
        (Out::O(mut m), Some(t)) => {
            m.push((tu::MEMBER, t));
            m.sort_by(|a, b| a.0.cmp(b.0));
            Out::O(m)
        }
        (v, _) => v,
    }
}

pub trait Till {
    fn quote(&self, w: &Wire, s: &Short, want: Option<&U256>) -> Fuel;
    fn begin(&self, w: &Wire, s: &Short, f: &Fuel) -> Result<String, Said>;
    fn turn(&self, s: &Short, id: &str) -> Result<bool, Said>;
    fn nap(&self);
}

pub struct Live {
    pub s: eravon_vault::session::Session,
    pub data: String,
    pub seller: bool,
    pub still: Box<dyn Fn() -> bool>,
}

impl Live {
    fn held(&self, s: &Short) -> Result<U256, Said> {
        crate::house::swap::held_on(&self.data, &s.who, s.chain, gl::usdc_on(s.chain), self.seller)
    }

    fn with<T>(&self, s: &Short, f: impl FnOnce(&ah::Ctx<'_>) -> T) -> T {
        f(&ah::Ctx { s: &self.s, data: &self.data, me: &s.who, still: &*self.still })
    }
}

impl Till for Live {
    fn quote(&self, w: &Wire, s: &Short, want: Option<&U256>) -> Fuel {
        let n = need_of(s, want.copied().unwrap_or_else(|| path_on(w, s)));
        match self.held(s) {
            Ok(h) => ah::read(w, &s.who, &n, &h, None, true),
            Err(e) => ah::unread(&n, None, true, e),
        }
    }

    fn begin(&self, _w: &Wire, s: &Short, f: &Fuel) -> Result<String, Said> {
        let held = self.held(s)?;
        self.with(s, |c| ah::begin_for(c, f, held, None))
    }

    fn turn(&self, s: &Short, id: &str) -> Result<bool, Said> {
        self.with(s, |c| ah::turn(c, id))
    }

    fn nap(&self) {
        ah::nap();
    }
}

pub struct Filler<T: Till> {
    pub till: T,
    pub agreed: Option<Fuel>,
    pub stage: Arc<AtomicU64>,
    pub done: Arc<Mutex<Vec<Swapped>>>,
}

impl<T: Till> Filler<T> {
    fn all(&self) -> std::sync::MutexGuard<'_, Vec<Swapped>> {
        self.done.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn fuel(&self, w: &Wire, s: &Short) -> R<Fuel> {
        let before = self.all().len();
        let f = match &self.agreed {
            Some(f) if before == 0 && f.chain == s.chain => Fuel { need: dec(&s.need), have: dec(&s.have), goods: need_of(s, U256::ZERO).goods, ..f.clone() },
            Some(_) => return Err(s.fault()),
            None if gl::usdc_on(s.chain).is_none() => return Err(Cf::Down { layer: "P9", token: gl::E_GL_CHAIN.into(), why: format!("--gasless works on Ethereum and Base only, not on chain {}: this step needs up to {} wei of its native coin for the fee and the key has {}; send some there first, nothing was signed", s.chain, s.need, s.have) }),
            None if before >= ROUNDS => return Err(s.fault()),
            None => {
                let first = self.till.quote(w, s, None);
                match before {
                    0 if first.gap().is_some() => {
                        let least = self.till.quote(w, s, Some(&first.floor().mul_div_small(3, 2).unwrap_or(first.want)));
                        if least.got.is_ok() && least.gap().is_none() { least } else { first }
                    }
                    0 => first,
                    n => self.till.quote(w, s, Some(&first.want.mul_div_small(1 << n, 1).unwrap_or(first.want))),
                }
            }
        };
        let least = f.got.as_ref().map_err(|e| cf(e.clone()))?.least;
        if f.floor().cmp_u(&least) == std::cmp::Ordering::Greater {
            return Err(s.fault());
        }
        match f.gap() {
            Some(g) => Err(Cf::Down { layer: "P9", token: eravon_wallet::swap::E_SWAP_OVER.into(), why: format!("{} more USDC units are needed for the step and its fees; nothing was signed", g.to_dec()) }),
            None => Ok(f),
        }
    }
}

impl<T: Till> tu::Fill for Filler<T> {
    fn fill(&self, w: &Wire, s: &Short) -> R<()> {
        let f = self.fuel(w, s)?;
        self.stage.store(ah::STAGE_SWAP, SeqCst);
        let id = self.till.begin(w, s, &f).map_err(cf)?;
        let (sell, least) = f.got.as_ref().map_or_else(|_| Default::default(), |o| (o.sell.to_dec(), o.least.to_dec()));
        self.all().push(Swapped { chain: s.chain, flow: id.clone(), sell, least, state: "open" });
        let end = |state: &'static str| {
            if let Some(x) = self.all().last_mut() {
                x.state = state;
            }
        };
        loop {
            match self.till.turn(s, &id) {
                Ok(true) => break,
                Ok(false) => self.till.nap(),
                Err(e) => {
                    end(match e.name.as_str() {
                        wa::E_AHEAD_EXPIRED => "expired",
                        gl::E_GL_REFUSED => "refused",
                        _ => "open",
                    });
                    self.stage.store(ah::STAGE_NONE, SeqCst);
                    return Err(cf(if e.name == wa::E_AHEAD_STOPPED { Said::bad(wa::E_AHEAD_LEFT, String::new()) } else { e }));
                }
            }
        }
        end("filled");
        self.stage.store(ah::STAGE_SWAPPED, SeqCst);
        Ok(())
    }

    fn told(&self) -> Option<Out> {
        told(&self.all())
    }
}

struct Port;

impl tu::Port for Port {
    fn by_flag(&self, c: &eravon_cli::home::Ctx) -> R<Rc<dyn tu::Fill>> {
        let s = c.session(None)?.fork().map_err(eravon_cli::home::down)?;
        let till = Live { s, data: c.data.clone(), seller: c.seat == eravon_store::vault::Seat::Seller, still: Box::new(|| true) };
        Ok(Rc::new(Filler { till, agreed: None, stage: Default::default(), done: Default::default() }))
    }
}

pub fn install() {
    static P: Port = Port;
    tu::install(&P);
}

#[derive(Clone, Debug)]
pub enum Go {
    Agreed(Fuel),
    Auto,
}

#[derive(Clone, Debug)]
pub struct Asking {
    pub kind: Kind,
    pub act: Act,
    pub short: Short,
    pub fuel: Option<Fuel>,
    pub reading: bool,
    pub going: bool,
}

pub type Seen = Arc<Mutex<Option<(Kind, Short)>>>;

const NOT_OFFERED: [Step; 9] = [Step::WlSwap, Step::WlSwapCancel, Step::FlowDeposit, Step::FlowNext, Step::PlPay, Step::PePublishSend, Step::OrderScan, Step::OrderPoll, Step::OrderPaste];

fn offered(step: Step) -> bool {
    use crate::house::action::Cli;
    step.needs_key() && matches!(step.cli(), Cli::Both(_) | Cli::Seller(_) | Cli::Buyer(_)) && !NOT_OFFERED.contains(&step)
}

pub(crate) struct Run {
    go: Option<Go>,
    s: Option<eravon_vault::session::Session>,
    data: String,
    seller: bool,
    stage: Arc<AtomicU64>,
    done: Arc<Mutex<Vec<Swapped>>>,
    seen: Seen,
    kind: Kind,
    left: Arc<std::sync::atomic::AtomicBool>,
}

pub(crate) fn run(sh: &mut Shell, kind: Kind, act: bool) -> Run {
    let go = if act { sh.desk.topup_go.take() } else { None };
    let s = go.as_ref().and_then(|_| sh.desk.session.fork().ok());
    if go.is_some() {
        sh.desk.ahead_stage.store(ah::STAGE_NONE, SeqCst);
        sh.desk.topup_done = Default::default();
        sh.desk.topup_left = Default::default();
    }
    if act {
        let pressed = sh.desk.pressed.clone().filter(|a| !sh.desk.quiet && offered(a.step));
        sh.desk.topup_act = pressed.map(|a| (kind, a)).or(sh.desk.topup_act.take().filter(|(k, _)| *k != kind));
    }
    Run { go, s, data: sh.desk.data.clone(), seller: sh.desk.seat() == Seat::Seller, stage: sh.desk.ahead_stage.clone(), done: sh.desk.topup_done.clone(), seen: sh.desk.topup_seen.clone(), kind, left: sh.desk.topup_left.clone() }
}

impl Run {
    pub(crate) fn under<T>(self, act: bool, stop: Arc<eravon_cli::stop::Stop>, f: impl FnOnce() -> T) -> T {
        let fill = self.go.zip(self.s).map(|(go, s)| {
            let left = self.left;
            let still = Box::new(move || crate::house::Ticket::standing().live() && !stop.stopped() && !left.load(SeqCst));
            let agreed = match go {
                Go::Agreed(f) => Some(f),
                Go::Auto => None,
            };
            Rc::new(Filler { till: Live { s, data: self.data, seller: self.seller, still }, agreed, stage: self.stage, done: self.done }) as Rc<dyn tu::Fill>
        });
        let (got, short) = tu::under(fill, f);
        if act {
            *self.seen.lock().unwrap_or_else(|e| e.into_inner()) = short.map(|s| (self.kind, s));
        }
        got
    }
}

pub(crate) fn landed(sh: &mut Shell, kind: Kind, act: bool, stale: bool) {
    if !act {
        return;
    }
    let seen = sh.desk.topup_seen.lock().unwrap_or_else(|e| e.into_inner()).take_if(|(k, _)| *k == kind);
    if sh.desk.topup.as_ref().is_some_and(|a| a.kind == kind) {
        sh.desk.topup = None;
    }
    let Some((_, short)) = seen.filter(|_| !stale) else { return };
    let Some((_, act)) = sh.desk.topup_act.take_if(|(k, _)| *k == kind) else { return };
    let mine = crate::house::shell::current_key(&sh.desk.data, sh.desk.seat()).is_ok_and(|me| me.eq_ignore_ascii_case(&short.who));
    if gl::usdc_on(short.chain).is_none() || !mine {
        return;
    }
    sh.desk.topup = Some(Asking { kind, act, short, fuel: None, reading: false, going: false });
}

pub(crate) fn step(sh: &mut Shell, a: &Act) -> Option<crate::house::act::Said> {
    let got = match a.step {
        Step::TgGas => {
            read(sh, a.opt("eth").map(|v| v.trim().to_string()).filter(|v| !v.is_empty()))
        }
        Step::TgGo => go(sh),
        Step::TgClose => close(sh),
        _ => return None,
    };
    sh.desk.tr.push(a.step, eravon_wallet::mark::FEATURE, String::new());
    Some(got)
}

pub(crate) fn turn(sh: &mut Shell) {
    if sh.desk.topup.as_ref().is_some_and(|a| a.fuel.is_none() && !a.reading) {
        let _ = read(sh, None);
    }
}

pub(crate) fn read(sh: &mut Shell, typed: Option<String>) -> Result<String, String> {
    let Some(a) = sh.desk.topup.clone().filter(|a| !a.going) else { return Err("no step is waiting for its fee".to_string()) };
    let (data, seller) = (sh.desk.data.clone(), sh.desk.seat() == Seat::Seller);
    let session = sh.desk.session.fork().map_err(|e| format!("{}: {}", e.name(), e.detail()))?;
    let short = a.short.clone();
    let quiet = std::mem::replace(&mut sh.desk.quiet, true);
    let was = sh.desk.acting.replace(Step::TgGas);
    let go = sh.house_spawn(Kind::Wallet, Site::Page, Ask::Asked, move |_| {
        let till = Live { s: session, data, seller, still: Box::new(|| true) };
        let fuel = crate::house::orders::wire_on(&till.data, &short.who, short.chain).map(|w| {
            let n = need_of(&short, path_on(&w, &short));
            match till.held(&short) {
                Ok(h) => ah::read(&w, &short.who, &n, &h, typed.as_deref(), true),
                Err(e) => ah::unread(&n, typed.as_deref(), true, e),
            }
        });
        let fuel = fuel.unwrap_or_else(|e| ah::unread(&need_of(&short, U256::ZERO), typed.as_deref(), true, e));
        Landed::StepFuel(Box::new((short, fuel)))
    });
    (sh.desk.quiet, sh.desk.acting) = (quiet, was);
    if let Some(a) = sh.desk.topup.as_mut() {
        a.reading = go;
    }
    if go { Ok(SHEET.into()) } else { Err(format!("E_IN_FLIGHT: {}", Kind::StepGas.as_str())) }
}

pub(crate) fn land_read(sh: &mut Shell, short: &Short, fuel: Fuel) {
    if let Some(a) = sh.desk.topup.as_mut().filter(|a| a.short == *short) {
        (a.fuel, a.reading) = (Some(fuel), false);
    }
}

pub(crate) fn go(sh: &mut Shell) -> Result<String, String> {
    let Some(a) = sh.desk.topup.as_ref().filter(|a| !a.going && !a.reading) else { return Err("no step is waiting for its fee".to_string()) };
    let Some(f) = a.fuel.clone().filter(Fuel::ready) else { return Err("E_AHEAD_UNDER: the amounts are not ready".to_string()) };
    let act = a.act.clone();
    let kept = sh.desk.topup.clone();
    sh.desk.topup_go = Some(Go::Agreed(f));
    let got = crate::house::act::apply(sh, act);
    let taken = sh.desk.topup_go.take().is_none();
    sh.desk.topup = kept.filter(|_| taken && got.is_ok()).map(|a| Asking { going: true, ..a });
    got
}

pub(crate) fn close(sh: &mut Shell) -> Result<String, String> {
    if sh.desk.topup.as_ref().is_some_and(|a| a.going) && sh.desk.ahead_stage.load(SeqCst) != ah::STAGE_SWAPPED {
        sh.desk.topup_left.store(true, SeqCst);
    }
    sh.desk.topup = None;
    Ok(SHEET.into())
}

pub struct Shown {
    pub say: String,
    pub fuel: Option<Fuel>,
    pub reading: bool,
    pub going: bool,
    pub ready: bool,
    pub word: Option<String>,
}

pub fn shown(sh: &Shell) -> Option<Shown> {
    let a = sh.desk.topup.as_ref()?;
    let lang = crate::lang::lang();
    let gap = need_of(&a.short, U256::ZERO).floor();
    let say = crate::house::i18n::filln_in(lang, crate::house::i18n::Key::AheadGap, &[&crate::house::coin::native_shown(a.short.chain, lang, &gap.to_dec())]);
    let ready = !a.reading && !a.going && a.fuel.as_ref().is_some_and(Fuel::ready);
    let word = a.going.then(|| crate::house::i18n::get(lang, ah::step_word(sh.desk.ahead_stage.load(SeqCst))).0);
    Some(Shown { say, fuel: a.fuel.clone(), reading: a.reading || a.fuel.is_none(), going: a.going, ready, word })
}

pub fn out(sh: &Shell) -> Out {
    let Some(x) = shown(sh) else { return Out::Null };
    let lang = crate::lang::lang();
    let ahead = x.fuel.as_ref().map_or(Out::Null, |f| {
        let v = ah::view(f, true, lang);
        let Out::O(mut m) = v.out() else { return Out::Null };
        if let Some((_, Out::A(n))) = m.iter_mut().find(|(k, _)| *k == "notes") {
            n.extend(ah::common_notes(sh.desk.seat() == Seat::Buyer, lang).map(Out::S));
        }
        Out::O(m)
    });
    Out::O(vec![
        ("ahead", ahead),
        ("going", Out::B(x.going)),
        ("reading", Out::B(x.reading)),
        ("ready", Out::B(x.ready)),
        ("say", Out::S(x.say)),
        ("word", x.word.map_or(Out::Null, Out::S)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const ME: &str = "0x00000000000000000000000000000000000000a1";

    fn u(x: u64) -> U256 {
        U256::from_u64(x)
    }

    fn wire() -> Wire {
        let table = eravon_chain::endpoints::Table::new(8453, vec!["http://127.0.0.1:9".to_string()]).expect("a table");
        Wire { t: eravon_chain::transport::Auto::web_roots().expect("roots"), table, source: eravon_cli::home::Source::Inline, chain_id: 8453, logic: String::new(), registries: Vec::new() }
    }

    struct Fake {
        log: RefCell<Vec<String>>,
        usdc: u64,
        by_want: bool,
        ends: RefCell<Vec<Result<bool, Said>>>,
    }

    fn offer(sell: u64, least: u64) -> gl::Offer {
        gl::Offer { chain: 8453, sell: u(sell), buy: u(least + 1), least: u(least), fee: u(1), cap: u(3), valid_to: 9 }
    }

    impl Till for Fake {
        fn quote(&self, _w: &Wire, s: &Short, want: Option<&U256>) -> Fuel {
            let n = need_of(s, want.copied().unwrap_or(u(100)));
            self.log.borrow_mut().push(format!("quote {}", n.path.to_dec()));
            Fuel { chain: s.chain, on: true, typed: None, need: n.need, have: n.have, path: n.path, want: n.path, goods: n.goods, usdc: u(self.usdc), deposit: None, got: Ok(offer(if self.by_want { n.path.0[0] } else { 5 }, n.path.0[0])) }
        }

        fn begin(&self, _w: &Wire, _s: &Short, f: &Fuel) -> Result<String, Said> {
            self.log.borrow_mut().push(format!("swap {}", f.got.as_ref().expect("an offer").least.to_dec()));
            Ok("f1".into())
        }

        fn turn(&self, _s: &Short, _id: &str) -> Result<bool, Said> {
            self.ends.borrow_mut().pop().unwrap_or(Ok(true))
        }

        fn nap(&self) {
            self.log.borrow_mut().push("nap".into());
        }
    }

    fn filler(usdc: u64, agreed: Option<Fuel>, ends: Vec<Result<bool, Said>>) -> Filler<Fake> {
        Filler { till: Fake { log: Default::default(), usdc, by_want: false, ends: RefCell::new(ends) }, agreed, stage: Default::default(), done: Default::default() }
    }

    fn short(need: u64, moves: u64) -> Short {
        let coin = gl::usdc_on(8453).expect("USDC on Base").to_ascii_lowercase();
        Short { chain: 8453, who: ME.into(), have: "0".into(), need: need.to_string(), moves: if moves == 0 { Vec::new() } else { vec![(coin, moves.to_string())] } }
    }

    fn agreed(least: u64) -> Fuel {
        Fuel { chain: 8453, on: true, typed: None, need: u(9), have: u(0), path: u(9), want: u(least), goods: u(0), usdc: u(1_000), deposit: None, got: Ok(offer(5, least)) }
    }

    fn names(r: R<()>) -> String {
        r.map_or_else(
            |f| match &f {
                Cf::Down { token, .. } => token.clone(),
                other => other.name().to_string(),
            },
            |()| "ok".into(),
        )
    }

    #[test]
    fn what_the_person_agreed_to_is_swapped_once_and_never_more() {
        use eravon_cli::topup::Fill;
        let w = wire();
        let f = filler(1_000, Some(agreed(50)), vec![Ok(true), Ok(false)]);
        assert_eq!(names(f.fill(&w, &short(40, 0))), "ok");
        assert_eq!(*f.till.log.borrow(), ["swap 50", "nap"], "no second price is asked behind the card");
        assert!(f.fill(&w, &short(60, 0)).is_err(), "victim: a person who agreed to one swap and whose step made two");
        assert_eq!(f.till.log.borrow().len(), 2);
        assert_eq!(f.stage.load(SeqCst), ah::STAGE_SWAPPED);
        let f = filler(1_000, Some(agreed(50)), vec![]);
        assert!(f.fill(&w, &short(51, 0)).is_err() && f.till.log.borrow().is_empty(), "victim: a person whose swap fills and whose step still cannot be paid");
        let f = filler(1_000, Some(Fuel { chain: 1, ..agreed(50) }), vec![]);
        assert!(f.fill(&w, &short(40, 0)).is_err() && f.till.log.borrow().is_empty(), "agreed on mainnet, not on Base");
    }

    #[test]
    fn asked_to_pay_the_fee_in_usdc_on_a_chain_without_it_the_answer_says_so_and_not_only_that_eth_is_short() {
        use eravon_cli::topup::Fill;
        let w = wire();
        let f = filler(1_000, None, vec![]);
        let refused = f.fill(&w, &Short { chain: 84_532, ..short(1_039_329_264_904, 0) }).expect_err("no such swap on Base Sepolia");
        assert_eq!(names(Err(refused.clone())), gl::E_GL_CHAIN, "victim: a buyer who asked to pay gas-free and is told they have no ETH");
        assert!(refused.detail().contains("Ethereum and Base only") && refused.detail().contains("1039329264904"), "{}", refused.detail());
        assert!(f.till.log.borrow().is_empty(), "nothing asked of the third party");
    }

    #[test]
    fn usdc_that_does_not_reach_for_the_steps_ahead_still_pays_for_this_one() {
        use eravon_cli::topup::Fill;
        let w = wire();
        let mut f = filler(70, None, vec![]);
        f.till.by_want = true;
        assert_eq!(names(f.fill(&w, &short(40, 0))), "ok", "victim: one whose agent holds five dollars, needs thirty cents and sends nothing");
        assert_eq!(*f.till.log.borrow(), ["quote 100", "quote 60", "swap 60"]);
        let mut f = filler(50, None, vec![]);
        f.till.by_want = true;
        assert_eq!(names(f.fill(&w, &short(40, 0))), eravon_wallet::swap::E_SWAP_OVER, "not enough for this step either");
    }

    #[test]
    fn the_usdc_the_step_itself_moves_is_kept_for_it() {
        use eravon_cli::topup::Fill;
        let w = wire();
        let f = filler(1_000, Some(agreed(50)), vec![]);
        assert_eq!(names(f.fill(&w, &short(40, 996))), eravon_wallet::swap::E_SWAP_OVER, "victim: a buyer whose USDC is swapped away and who then cannot pay the order");
        assert!(f.till.log.borrow().is_empty());
        let f = filler(1_000, Some(agreed(50)), vec![]);
        assert_eq!(names(f.fill(&w, &short(40, 995))), "ok");
    }

    #[test]
    fn a_swap_that_does_not_fill_refuses_the_step_by_its_own_name() {
        use eravon_cli::topup::Fill;
        let w = wire();
        for (name, said, state) in [(wa::E_AHEAD_EXPIRED, wa::E_AHEAD_EXPIRED, "expired"), (gl::E_GL_REFUSED, gl::E_GL_REFUSED, "refused"), (wa::E_AHEAD_STOPPED, wa::E_AHEAD_LEFT, "open")] {
            let f = filler(1_000, None, vec![Err(Said::bad(name, String::new()))]);
            assert_eq!(names(f.fill(&w, &short(40, 0))), said, "victim: a buyer told a dispute goes on by itself once unlocked, whose time to open it runs out");
            assert_eq!(f.done.lock().expect("held")[0].state, state);
            assert_eq!(f.stage.load(SeqCst), ah::STAGE_NONE);
        }
    }

    #[test]
    fn a_command_with_many_sends_gets_twice_as_much_each_time_and_stops_after_three() {
        use eravon_cli::topup::Fill;
        let w = wire();
        let f = filler(1_000, None, vec![]);
        for _ in 0..3 {
            assert_eq!(names(f.fill(&w, &short(40, 0))), "ok");
        }
        assert_eq!(f.till.log.borrow().iter().filter(|x| x.starts_with("swap")).cloned().collect::<Vec<_>>(), ["swap 100", "swap 200", "swap 400"]);
        assert!(f.fill(&w, &short(40, 0)).is_err(), "victim: a seller whose script swaps without end");
        assert!(matches!(f.told(), Some(Out::A(a)) if a.len() == 3));
    }

    fn shell() -> Shell {
        Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() })
    }

    #[test]
    fn a_refused_step_offers_the_swap_only_when_a_person_pressed_it() {
        let mut sh = shell();
        let seen = |sh: &Shell| *sh.desk.topup_seen.lock().expect("held") = Some((Kind::BoConfirm, short(40, 0)));
        seen(&sh);
        landed(&mut sh, Kind::BoConfirm, false, false);
        assert!(sh.desk.topup.is_none(), "a read pressed by nobody");
        landed(&mut sh, Kind::BoConfirm, true, false);
        assert!(sh.desk.topup.is_none(), "victim: a seller offered a swap for a case the app opens by itself, with no step to go on with");
        for step in [Step::BoConfirm, Step::BoDispute, Step::BoCancel, Step::BoPay, Step::BoSettle, Step::SetRotateGo, Step::OrderDeploy, Step::DeliverSend, Step::RefundSend, Step::WlVaultSetup, Step::WlSend] {
            assert!(offered(step), "victim: one with USDC alone whose {step:?} only says there is no ETH");
        }
        for step in [Step::Refresh, Step::Tick, Step::HomeRefresh, Step::OrderScan, Step::OrderPoll, Step::OrderPaste, Step::Unlock, Step::BoReload, Step::PlPay] {
            assert!(!offered(step), "{step:?} opens cases by itself, or has its own card: only a reminder there");
        }
        assert!(close(&mut sh).is_ok() && go(&mut sh).is_err());
    }
}
