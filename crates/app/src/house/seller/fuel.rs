use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

use eravon_literals::json::{Out, Raw};
use eravon_terms::u256::U256;

use super::{Goods, Said, Tone};
use crate::house::ahead::{self as ah, Fuel, Need, Swaps};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    Post(Vec<(u64, String)>),
    Restock(String),
    Revoke(Vec<(u64, String)>),
    Relist(Vec<(u64, String)>),
}

impl Job {
    pub fn kind(&self) -> &'static str {
        match self {
            Job::Post(_) => ah::FOR_POST,
            Job::Restock(_) => ah::FOR_RESTOCK,
            Job::Revoke(_) => ah::FOR_REVOKE,
            Job::Relist(_) => ah::FOR_RELIST,
        }
    }

    pub fn ids(&self, chain: u64) -> Vec<String> {
        match self {
            Job::Restock(_) => Vec::new(),
            Job::Post(v) | Job::Revoke(v) | Job::Relist(v) => v.iter().filter(|(c, _)| *c == chain).map(|(_, id)| id.clone()).collect(),
        }
    }

    pub fn body(&self, chain: u64) -> Out {
        match self {
            Job::Restock(fp) => Out::O(vec![("fingerprint", Out::S(fp.clone()))]),
            _ => Out::O(vec![("ids", Out::A(self.ids(chain).into_iter().map(Out::S).collect()))]),
        }
    }

    pub fn read(kind: &str, body: &str, chain: u64) -> Option<Job> {
        let v = eravon_literals::json::read_raw(body.as_bytes()).ok()?;
        let ids = || match v.get("ids") {
            Some(Raw::Arr(a)) => a.iter().filter_map(Raw::as_str).map(|x| (chain, x.to_string())).collect(),
            _ => Vec::new(),
        };
        match kind {
            ah::FOR_POST => Some(Job::Post(ids())),
            ah::FOR_REVOKE => Some(Job::Revoke(ids())),
            ah::FOR_RELIST => Some(Job::Relist(ids())),
            ah::FOR_RESTOCK => Some(Job::Restock(v.get("fingerprint")?.as_str()?.to_string())),
            _ => None,
        }
    }
}

pub struct Go<'a> {
    pub c: &'a ah::Ctx<'a>,
    pub stage: &'a AtomicU64,
    pub done: &'a AtomicU64,
}

fn dec(s: &str) -> U256 {
    U256::from_dec(s).unwrap_or(U256::ZERO)
}

fn need_of(chain: u64, need: &str, have: &str, deposit: Option<U256>) -> Need {
    Need { chain, need: dec(need), have: dec(have), path: dec(need), goods: U256::ZERO, deposit }
}

fn landed(job: &Job) -> u64 {
    if matches!(job, Job::Revoke(_)) { ah::STAGE_GOING } else { ah::STAGE_SWAPPED }
}

pub fn run(sw: &dyn Swaps, job: &Job, chains: &[(u64, Option<Fuel>)], stage: &AtomicU64, send: &mut dyn FnMut(u64) -> Option<Said>) -> Vec<(u64, Said)> {
    let mut out = Vec::new();
    let fuelled = chains.iter().any(|(_, f)| f.is_some());
    if fuelled {
        stage.store(ah::STAGE_SWAP, SeqCst);
    }
    let begun: Vec<(u64, Result<String, Said>)> = chains.iter().filter_map(|(c, f)| f.as_ref().map(|f| (*c, sw.begin(f, job.kind(), job.body(*c))))).collect();
    for (chain, _) in chains.iter().filter(|(_, f)| f.is_none()) {
        out.extend(send(*chain).map(|s| (*chain, s)));
    }
    let mut waiting: Vec<(u64, String)> = Vec::new();
    for (chain, got) in begun {
        match got {
            Ok(id) => waiting.push((chain, id)),
            Err(e) => out.push((chain, e)),
        }
    }
    while !waiting.is_empty() {
        stage.store(ah::STAGE_SWAP, SeqCst);
        let round = waiting.len();
        for (chain, id) in std::mem::take(&mut waiting) {
            match sw.turn(&id) {
                Ok(false) => waiting.push((chain, id)),
                Ok(true) => {
                    stage.store(landed(job), SeqCst);
                    out.extend(send(chain).map(|s| (chain, s)));
                    sw.done(&id);
                }
                Err(e) => out.push((chain, e)),
            }
        }
        if waiting.len() == round {
            sw.nap();
        }
    }
    out
}

pub fn joined(got: Vec<(u64, Said)>) -> Option<Said> {
    let one = got.len() == 1;
    let line = |c: u64, s: &Said| if one { s.detail.clone() } else { format!("{} · {}", crate::house::coin::chain_name(c, None), s.detail) };
    if let Some((c, s)) = got.iter().find(|(_, s)| s.tone == Tone::Bad) {
        return Some(if one { s.clone() } else { super::goods::piece_word(s, *c) });
    }
    let (_, first) = got.first()?;
    Some(Said { detail: got.iter().map(|(c, s)| line(*c, s)).collect::<Vec<_>>().join("\n"), ..first.clone() })
}

impl Goods {
    pub fn go_on(&mut self, go: &Go<'_>, jobs: &[(String, u64, Job, bool)], send: &mut dyn FnMut(&mut Goods, u64, &Job)) {
        let mut waiting: Vec<&(String, u64, Job, bool)> = jobs.iter().collect();
        let mut out = Vec::new();
        go.stage.store(ah::STAGE_SWAP, SeqCst);
        while !waiting.is_empty() {
            let round = waiting.len();
            for j in std::mem::take(&mut waiting) {
                let (id, chain, job, fresh) = j;
                match Swaps::turn(go.c, id) {
                    Ok(false) => waiting.push(j),
                    Ok(true) => {
                        if *fresh {
                            go.stage.store(landed(job), SeqCst);
                            self.said = None;
                            send(self, *chain, job);
                            out.extend(self.said.take().map(|s| (*chain, s)));
                        }
                        Swaps::done(go.c, id);
                    }
                    Err(e) => out.push((*chain, e)),
                }
            }
            if waiting.len() == round {
                Swaps::nap(go.c);
            }
        }
        self.said = joined(out);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn finish(&mut self, data: &str, addr: &str, f: &super::Field, now: u64, signer: &eravon_goods::sign::Signer, key: &crate::house::orders::Key, chain: u64, job: &Job, (ok, gone): (&str, &str), done: &AtomicU64) {
        let live = || signer.live();
        match job {
            Job::Post(_) => self.post_ids(data, addr, f, now, signer, key, chain, &job.ids(chain), ok, done),
            Job::Revoke(_) => {
                let k = eravon_goods::sign::Signer::locked();
                let ids = job.ids(chain);
                let many = ids.len() > 1;
                let (mut bad, mut last, mut n) = (None, None, 0);
                for id in ids {
                    let seen = eravon_goods::goods::view(data, addr, &id, now).ok();
                    if seen.as_ref().is_some_and(|v| v.revoked.is_some()) {
                        n += 1;
                        continue;
                    }
                    let got = super::goods::revoke_piece(&super::goods::local_ctx(data, addr, now, &k, chain), key, &live, &id);
                    let name = seen.map(|v| v.row.name).unwrap_or_default();
                    if many {
                        let down = super::goods::Down { chain, id: id.clone(), group: id.clone(), name: name.clone() };
                        self.took.push(super::goods::Took { down, company: false, got: Some(got.clone().map(|_| None)) });
                    }
                    match got {
                        Ok(tx) => {
                            n += 1;
                            last = Some(Said::ok(&format!("{gone} · {tx}")));
                        }
                        Err(e) if many => {
                            let why = crate::house::refusal::line(crate::lang::lang(), &e.name, &e.detail);
                            bad.get_or_insert(Said::bad(&e.name, format!("{name} · {why}")));
                        }
                        Err(e) => bad = Some(e),
                    }
                }
                if !self.took.iter().any(|x| matches!(x.got, Some(Err(_)))) {
                    self.took.clear();
                }
                if many {
                    last = Some(Said::ok(&crate::house::i18n::filln(crate::house::i18n::Key::GoodsDownN, &[&n.to_string()])));
                }
                self.said = bad.or(last);
                self.reload(data, addr, now);
            }
            Job::Relist(_) => {
                let ids = job.ids(chain);
                self.updates_open(data, addr, eravon_cli::deskops::relist::Filter { ids, ..Default::default() });
                self.updates_send(data, addr, f, now, signer, key, Some(chain));
                self.said = self.updates.as_ref().and_then(|u| u.said.clone());
            }
            Job::Restock(fp) => {
                self.bundle_open(data, addr, f, now, signer, fp);
                self.restock_send(data, addr, f, now, signer, key, Some(chain));
            }
        }
    }

    pub fn needs(&self) -> Vec<Need> {
        let owed = |short: &[super::goods::Short], chain: u64| {
            let usdc = eravon_wallet::gasless::usdc_on(chain)?;
            short.iter().find(|s| s.chain == chain && s.token.eq_ignore_ascii_case(usdc)).map(|s| dec(&s.deposit))
        };
        let relist = |g: &[eravon_cli::deskops::relist::Gas]| g.iter().filter(|g| g.unread.is_none()).map(|g| need_of(g.chain, &g.need, &g.have, None)).collect();
        let rows = |r: &[super::goods::GasRow], short: &[super::goods::Short]| super::goods::gas_by_chain(r).iter().filter(|c| c.failed.is_none()).map(|c| need_of(c.chain, &c.need, &c.balance, owed(short, c.chain))).collect();
        match (&self.pass, self.updates.as_ref().filter(|u| u.asking), &self.revoke_gas) {
            (Some(super::Pass::Gas { rows: r, short }), ..) => rows(r, short),
            (Some(super::Pass::Restock { gas, .. }), ..) => relist(gas),
            (None, Some(u), _) => relist(&u.gas),
            (None, None, Some(r)) => rows(r, &[]),
            _ => Vec::new(),
        }
    }

    pub fn fuels_read(&mut self, data: &str, addr: &str, only: Option<(u64, bool, Option<String>)>) {
        let needs = self.needs();
        if let Some((chain, on, typed)) = only {
            let Some(n) = needs.iter().find(|n| n.chain == chain) else { return };
            let got = fuel_on(data, addr, n, typed.as_deref(), on);
            self.fuel.retain(|f| f.chain != chain);
            self.fuel.extend(got);
            self.fuel.sort_by_key(|f| f.chain);
            return;
        }
        self.fuel = needs.iter().filter(|n| n.short()).filter_map(|n| fuel_on(data, addr, n, None, true)).collect();
    }

    pub fn able(&self) -> Vec<(u64, Option<Fuel>)> {
        self.needs()
            .iter()
            .filter_map(|n| match (n.short(), self.fuel.iter().find(|f| f.chain == n.chain && f.ready())) {
                (false, _) => Some((n.chain, None)),
                (true, Some(f)) => Some((n.chain, Some(f.clone()))),
                (true, None) => None,
            })
            .collect()
    }

    pub fn may_send(&self) -> bool {
        !self.able().is_empty() && !self.fuel.iter().any(Fuel::stops)
    }

    pub fn tops_up(&self) -> bool {
        self.needs().iter().any(|n| n.short() && !self.fuel.iter().any(|f| f.chain == n.chain && f.ready()))
    }

    pub fn whole(&self) -> bool {
        let n = self.needs();
        n.is_empty() || n.iter().all(|x| !x.short())
    }

    pub fn ahead(&mut self, go: &Go<'_>, job: &Job, send: &mut dyn FnMut(&mut Goods, u64)) {
        self.said = joined(self.ahead_told(go, job, send));
    }

    pub fn ahead_told(&mut self, go: &Go<'_>, job: &Job, send: &mut dyn FnMut(&mut Goods, u64)) -> Vec<(u64, Said)> {
        let chains = self.able();
        go.done.store(0, SeqCst);
        let got = run(go.c, job, &chains, go.stage, &mut |chain| {
            self.said = None;
            send(self, chain);
            self.said.take()
        });
        self.fuel = Vec::new();
        got
    }
}

fn fuel_on(data: &str, addr: &str, n: &Need, typed: Option<&str>, on: bool) -> Option<Fuel> {
    let w = crate::house::orders::wire_on(data, addr, n.chain).ok()?;
    let held = eravon_wallet::gasless::usdc_on(n.chain).map_or(Ok(U256::ZERO), |u| crate::house::swap::held_on(data, addr, n.chain, Some(u), true));
    match held {
        Ok(h) => Some(ah::read(&w, addr, n, &h, typed, on)),
        Err(e) => Some(ah::unread(n, typed, on, e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Till {
        log: RefCell<Vec<String>>,
        slow: std::cell::Cell<usize>,
        ends: Vec<(&'static str, Result<bool, Said>)>,
    }

    impl Swaps for Till {
        fn begin(&self, f: &Fuel, kind: &str, body: Out) -> Result<String, Said> {
            self.log.borrow_mut().push(format!("swap {} {kind} {}", f.chain, String::from_utf8_lossy(&eravon_literals::json::write(&body))));
            Ok(format!("f{}", f.chain))
        }

        fn turn(&self, id: &str) -> Result<bool, Said> {
            if id == "f1" && self.slow.get() > 0 {
                self.slow.set(self.slow.get() - 1);
                return Ok(false);
            }
            self.ends.iter().find(|(x, _)| *x == id).map_or(Ok(true), |(_, r)| r.clone())
        }

        fn nap(&self) {
            self.log.borrow_mut().push("nap".into());
        }

        fn hand(&self, _id: &str) -> Result<bool, Said> {
            Ok(true)
        }

        fn done(&self, id: &str) {
            self.log.borrow_mut().push(format!("done {id}"));
        }
    }

    fn fuel(chain: u64) -> Fuel {
        let u = U256::from_u64;
        Fuel { chain, on: true, typed: None, need: u(9), have: u(0), path: u(9), want: u(9), goods: u(0), usdc: u(9), deposit: None, got: Err(Said::bad("E_TEST", String::new())) }
    }

    #[test]
    fn taking_one_version_down_taken_up_again_after_a_restart_is_still_that_version() {
        let job = Job::Revoke(vec![(1, "terms-p1-v2".into())]);
        let body = String::from_utf8(eravon_literals::json::write(&job.body(1))).expect("text");
        let again = Job::read(job.kind(), &body, 1).expect("reads back");
        let ids = again.ids(1);
        assert_eq!(ids, ["terms-p1-v2"]);
        assert_eq!(eravon_goods::goods::product_of_terms(&ids[0]), Some("p1"), "victim: a seller whose whole product goes off sale when the app comes back up");
        assert_eq!(eravon_goods::goods::product_of_terms("p1"), None, "a product is taken down whole");
    }

    fn went(slow: usize, ends: Vec<(&'static str, Result<bool, Said>)>) -> (Vec<String>, Vec<(u64, Said)>) {
        let t = Till { log: RefCell::new(Vec::new()), slow: std::cell::Cell::new(slow), ends };
        let job = Job::Post(vec![(1, "a".into()), (8453, "b".into()), (8453, "c".into()), (10, "d".into())]);
        let stage = AtomicU64::new(0);
        let got = run(&t, &job, &[(1, Some(fuel(1))), (10, None), (8453, Some(fuel(8453)))], &stage, &mut |c| {
            t.log.borrow_mut().push(format!("post {c}"));
            Some(Said::ok("ok"))
        });
        (t.log.into_inner(), got)
    }

    #[test]
    fn each_chain_is_swapped_once_and_published_only_after_its_own_fill() {
        let (log, got) = went(2, vec![]);
        assert_eq!(log, ["swap 1 post {\"ids\":[\"a\"]}", "swap 8453 post {\"ids\":[\"b\",\"c\"]}", "post 10", "post 8453", "done f8453", "nap", "post 1", "done f1"], "victim: a seller whose Base listings wait behind a slow mainnet swap");
        assert_eq!(got.len(), 3);
    }

    #[test]
    fn several_products_taken_down_on_one_chain_pay_for_one_swap_and_a_chain_that_needs_none_does_not_wait() {
        let t = Till { log: RefCell::new(Vec::new()), slow: std::cell::Cell::new(1), ends: vec![] };
        let job = Job::Revoke(vec![(1, "a".into()), (1, "b".into()), (10, "c".into())]);
        let stage = AtomicU64::new(0);
        let got = run(&t, &job, &[(1, Some(fuel(1))), (10, None)], &stage, &mut |c| {
            t.log.borrow_mut().push(format!("down {c} {}", stage.load(SeqCst)));
            None
        });
        assert_eq!(t.log.into_inner(), ["swap 1 revoke {\"ids\":[\"a\",\"b\"]}".to_string(), format!("down 10 {}", ah::STAGE_SWAP), "nap".into(), format!("down 1 {}", ah::STAGE_GOING), "done f1".into()], "victim: a seller charged one exchange for each product");
        assert!(got.is_empty());
        assert_eq!(ah::stage_word(ah::STAGE_GOING, false), Some(crate::house::i18n::Key::AheadGoing), "victim: a seller taking products down and told they are being published");
    }

    #[test]
    fn a_swap_that_lapses_publishes_nothing_there_and_holds_back_no_other_chain() {
        let (log, got) = went(0, vec![("f1", Err(Said::bad(eravon_wallet::ahead::E_AHEAD_EXPIRED, String::new())))]);
        assert!(!log.contains(&"post 1".to_string()) && log.contains(&"post 8453".to_string()) && log.contains(&"post 10".to_string()), "victim: a seller whose listing went out for fees that never came: {log:?}");
        assert!(joined(got).is_some_and(|s| s.tone == Tone::Bad), "the chain that failed is the one told");
    }

    #[test]
    fn a_job_reads_back_from_its_record() {
        for j in [Job::Post(vec![(1, "a".into())]), Job::Revoke(vec![(1, "a".into())]), Job::Relist(vec![(1, "a".into()), (1, "b".into())]), Job::Restock("fp".into())] {
            let body = String::from_utf8(eravon_literals::json::write(&j.body(1))).expect("text");
            assert_eq!(Job::read(j.kind(), &body, 1), Some(j));
        }
        assert_eq!(Job::read("pay", "{}", 1), None);
    }
}
