use crate::shell::Shell;
use eravon_cli::agent as ag;
use eravon_literals::constants as k7;
use eravon_vault::derive;
use eravon_store::vault::Seat;
use eravon_vault::session::Session;
use eravon_vault::vfault::{Fault, R};
use std::sync::{Arc, Mutex};

pub const LABEL: &str = "Grok Bot";

#[derive(Clone, Debug, Default)]
pub struct Seeking {
    pub busy: bool,
    pub main: String,
    pub left: Vec<u64>,
    pub changed: bool,
    pub asked: bool,
}

pub type Found = Arc<Mutex<Seeking>>;

pub struct Line {
    pub busy: bool,
    pub said: String,
}

fn chains_of(data: &str, me: &str) -> (Vec<u64>, bool) {
    let h = eravon_vault::store::home_settings(data, me).ok().flatten().unwrap_or_default();
    (eravon_vault::chains::trade_chains(&h), h.testing)
}

fn wires(s: &Session, data: &str, me: &str, seat: Seat, now: u64) -> (Vec<(u64, eravon_cli::shared::Wire)>, Vec<u64>) {
    let (own, testing) = chains_of(data, me);
    let Ok(s) = s.fork() else { return (Vec::new(), own) };
    let c = eravon_cli::home::session_ctx(data.to_string(), now, "eravon".into(), seat, s);
    let more = k7::factory_set(testing).iter().filter(|n| n.kind.trades() && !own.contains(&n.chain_id)).map(|n| (n.chain_id, k7::factory_of(n).iter().map(|u| (*u).to_string()).collect::<Vec<_>>()));
    let asked: Vec<(u64, Vec<String>)> = own.iter().map(|c| (*c, Vec::new())).chain(more).collect();
    let all: Vec<u64> = asked.iter().map(|(c, _)| *c).collect();
    let on: Vec<_> = asked.into_iter().filter_map(|(chain, nodes)| {
        let mut pairs: Vec<(&str, &str)> = vec![("address", me)];
        pairs.extend(nodes.iter().map(|u| ("endpoint", u.as_str())));
        let w = eravon_cli::shared::wire_on(&eravon_cli::shared::Flags::named(&pairs), &c, Some(me), chain).ok()?;
        eravon_chain::read::height(&w.t, &w.table).is_ok().then_some((chain, w))
    }).collect();
    let left = all.into_iter().filter(|c| !on.iter().any(|(x, _)| x == c)).collect();
    (on, left)
}

fn keys_at(seed: &[u8], seat: Seat, i: u32) -> Option<(String, [u8; 32])> {
    let key = derive::at(seed, &derive::path_of(ag::role_of(seat), i).ok()?).ok()?;
    Some((derive::address(&key).ok()?.to_ascii_lowercase(), key))
}

pub struct Sought {
    pub keys: Vec<(Seat, String)>,
    pub left: Vec<u64>,
}

enum Stopped {
    Chain(u64),
    Seed,
}

pub fn found(s: &Session, data: &str, main: &str, now: u64) -> R<Sought> {
    let phrase = s.phrase_for(main)?;
    let seed = eravon_vault::words::seed(&phrase)?;
    let (mut out, mut missed) = (Vec::new(), std::collections::BTreeSet::new());
    for seat in [Seat::Seller, Seat::Buyer] {
        let (mut on, left) = wires(s, data, main, seat, now);
        missed.extend(left);
        let live = loop {
            let got = ag::walked(|i| {
                let (a, _) = keys_at(&seed, seat, i).ok_or(Stopped::Seed)?;
                let mut blank = true;
                for (c, w) in &on {
                    blank &= ag::trace(w, seat, &a).map_err(|_| Stopped::Chain(*c))?.blank();
                }
                Ok::<bool, Stopped>(blank)
            });
            match got {
                Ok(live) => break live,
                Err(Stopped::Seed) => return Err(Fault::Path(String::new())),
                Err(Stopped::Chain(c)) => {
                    on.retain(|(x, _)| *x != c);
                    missed.insert(c);
                }
            }
        };
        let held: Vec<String> = s.vault()?.identities.iter().map(|x| x.address.to_ascii_lowercase()).collect();
        for i in live {
            let Some((a, key)) = keys_at(&seed, seat, i).filter(|(a, _)| !held.contains(a)) else { continue };
            let gone = on.iter().all(|(_, w)| ag::trace(w, seat, &a).is_ok_and(|t| t.blank() || t.handed_to.is_some()));
            if gone {
                continue;
            }
            let label = (1..).map(|n| if n == 1 { LABEL.to_string() } else { format!("{LABEL} {n}") }).find(|l| s.vault().is_ok_and(|v| !v.identities.iter().any(|x| x.label == *l))).unwrap_or_else(|| LABEL.to_string());
            let at = eravon_vault::agent::add_beside(s, seat, &label, key)?;
            eravon_vault::onboard::seat(data, seat, &at, eravon_vault::chains::Ground::Factory, now)?;
            let _ = eravon_vault::store::home_settings(data, main).ok().flatten().map(|from| eravon_vault::store::change_home(data, &at, |h| {
                eravon_vault::chains::copy_from(h, &from);
                (h.testing, h.rest_on, h.log_asks) = (from.testing, from.rest_on, from.log_asks);
            }));
            out.push((seat, at));
        }
    }
    Ok(Sought { keys: out, left: missed.into_iter().collect() })
}

pub(crate) fn seeks(sh: &mut Shell, row: &crate::identity::Row) {
    let main = row.address(crate::roles::Role::ALL[0]).or_else(|| crate::roles::Role::ALL.iter().find_map(|r| row.address(*r))).map(|a| a.hex());
    if let Some(main) = main {
        starts(sh, main);
    }
}

fn starts(sh: &mut Shell, main: String) {
    let data = if sh.desk.data.is_empty() { crate::house::data().unwrap_or_default() } else { sh.desk.data.clone() };
    let (Ok(s), put, now) = (sh.desk.session.fork(), sh.desk.agents_found.clone(), crate::house::desk::Desk::now(&sh.desk)) else { return };
    if data.is_empty() || s.phrase_for(&main).is_err() {
        return;
    }
    {
        let mut l = held(&put);
        if l.busy {
            return;
        }
        (l.busy, l.asked, l.main) = (true, true, main.clone());
    }
    let done = put.clone();
    let started = crate::task::start_named("agent-keys", move || {
        let got = found(&s, &data, &main, now);
        let mut l = held(&done);
        l.busy = false;
        if let Ok(x) = got {
            let _ = eravon_vault::agent::keep_unread(&data, &main, &x.left);
            (l.left, l.changed) = (x.left, l.changed || !x.keys.is_empty());
        }
        drop(l);
        crate::house::post::listen::poke();
    });
    if let Err(e) = started {
        held(&put).busy = false;
        sh.faults.push(crate::fault::classify(&e, "agent-keys"));
    }
}

fn held(x: &Found) -> std::sync::MutexGuard<'_, Seeking> {
    x.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn again(sh: &mut Shell) -> Result<(), String> {
    let main = held(&sh.desk.agents_found).main.clone();
    if main.is_empty() {
        return Err("E_ARGS: nothing is left to look for".into());
    }
    starts(sh, main);
    Ok(())
}

pub(crate) fn busy(sh: &Shell) -> bool {
    let l = held(&sh.desk.agents_found);
    l.busy || l.changed
}

pub(crate) fn turn(sh: &mut Shell) {
    let changed = {
        let mut l = held(&sh.desk.agents_found);
        if !l.asked && !sh.desk.data.is_empty() {
            l.asked = true;
            if let Ok(Some((main, left))) = eravon_vault::agent::unread(&sh.desk.data) {
                (l.main, l.left) = (main, left);
            }
        }
        std::mem::take(&mut l.changed)
    };
    if !changed {
        return;
    }
    if let Ok(reg) = crate::register::view() {
        sh.seat_identities(Some(reg));
    }
    sh.reread_vault();
}

pub(crate) fn line(sh: &Shell, lang: crate::lang::Lang) -> Option<Line> {
    use crate::house::i18n::{get, Key};
    let l = held(&sh.desk.agents_found).clone();
    if l.busy {
        return Some(Line { busy: true, said: get(lang, Key::IdAgentsSeeking).0.to_string() });
    }
    if l.left.is_empty() {
        return None;
    }
    let names: Vec<String> = l.left.iter().map(|c| crate::house::consent::chain_name(sh, *c)).collect();
    Some(Line { busy: false, said: crate::fill_in!(lang, Key::IdAgentsUnread; names.join(if lang == crate::lang::Lang::Zh { "、" } else { ", " })) })
}

pub(crate) fn out(sh: &Shell) -> Option<eravon_literals::json::Out> {
    use eravon_literals::json::Out;
    line(sh, crate::lang::lang()).map(|l| Out::O(vec![("again", Out::B(!l.busy)), ("said", Out::S(l.said))]))
}
