use crate::purse::{Move, Said};
use crate::safe::{opened, sealed, Lack};
use crate::say::{arr_of, num_of, obj, str_of, text};
use crate::shelf::Change;
use crate::web::{unstored, Trouble, Web};
use eravon_buyer::page::check::On;
use eravon_literals::json::{read_raw, write, Out};
use eravon_terms::u256::U256;

pub const ASKED: &str = "asked/";
const QUIET_SECS: u64 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    Asking,
    Sent,
    Silent,
    Refused,
    Chain,
    Account,
}

impl Stand {
    pub fn word(self) -> &'static str {
        match self {
            Stand::Asking => "asking",
            Stand::Sent => "sent",
            Stand::Silent => "silent",
            Stand::Refused => "refused",
            Stand::Chain => "chain",
            Stand::Account => "account",
        }
    }

    fn of(w: &str) -> Stand {
        [Stand::Sent, Stand::Silent, Stand::Refused, Stand::Chain, Stand::Account].into_iter().find(|s| s.word() == w).unwrap_or(Stand::Asking)
    }

    fn free(self) -> bool {
        matches!(self, Stand::Refused | Stand::Chain | Stand::Account)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub at: u64,
    pub base: U256,
    pub sent: Vec<String>,
    pub stand: Stand,
}

impl Ask {
    fn bytes(&self) -> Vec<u8> {
        write(&obj(vec![("at", Out::N(self.at)), ("base", text(self.base.to_dec())), ("sent", Out::A(self.sent.iter().map(|x| text(x.clone())).collect())), ("stand", text(self.stand.word())), ("v", Out::N(1))]))
    }

    fn read(b: &[u8]) -> Option<Ask> {
        let v = read_raw(b).ok()?;
        Some(Ask { at: num_of(&v, "at")?, base: U256::from_dec(&str_of(&v, "base")?)?, sent: arr_of(&v, "sent").iter().filter_map(|x| x.as_str().map(str::to_string)).collect(), stand: Stand::of(&str_of(&v, "stand")?) })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Want {
    pub name: String,
    pub token: String,
    pub to: String,
    pub amount: U256,
}

impl Want {
    fn as_move(&self) -> Option<Move> {
        let c = eravon_standard::call::erc20_transfer(&self.token, &self.to, &self.amount.to_be()).ok()?;
        let data = c.hex();
        Some(Move { to: c.to, value: "0".into(), data })
    }
}

fn holds(on: &On, w: &Want) -> Option<U256> {
    let x = on.wire();
    Some(U256::from_be(&eravon_standard::chain::erc20_balance(&x.t, &x.table, &w.token, &w.to).ok()?.value))
}

fn let_go(on: &On, sent: &[String]) -> bool {
    let w = on.wire();
    let turned_back = |tx: &String| matches!(eravon_chain_page::sending::receipt(&w.t, &w.table, tx), Ok(Some(r)) if r.status == 0);
    let rest: Vec<String> = sent.iter().filter(|tx| !turned_back(tx)).cloned().collect();
    rest.is_empty() || eravon_chain_page::sending::unheld(&w.t, &w.table, &rest).unwrap_or(false)
}

impl Web {
    pub(crate) fn asked_of(&self, name: &str) -> Option<Ask> {
        let key = format!("{ASKED}{name}");
        let mut a = Ask::read(&opened(&self.open.as_ref()?.master, self.shelf.get(&key)?, &key)?)?;
        if a.stand == Stand::Asking && !self.asking.contains(name) {
            a.stand = Stand::Silent;
        }
        Some(a)
    }

    pub(crate) fn asked_word(&self, name: &str) -> &'static str {
        if self.asking.contains(name) {
            return "asking";
        }
        self.asked_of(name).map_or("idle", |a| a.stand.word())
    }

    fn ask_change(&self, name: &str, a: &Ask) -> Result<Change, Lack> {
        let key = format!("{ASKED}{name}");
        let master = self.open.as_ref().map(|o| o.master.clone()).ok_or(Lack::Memory)?;
        Ok((key.clone(), Some(sealed(&self.host, &master, &a.bytes(), &key)?)))
    }

    pub(crate) fn forgets_ask(name: &str) -> Change {
        (format!("{ASKED}{name}"), None)
    }

    pub(crate) fn asks_for(&mut self, on: On, wants: Vec<Want>, then: impl FnOnce(&mut Web, Result<(), Trouble>) + 'static) {
        if wants.is_empty() || wants.iter().any(|w| self.asking.contains(&w.name)) {
            return then(self, Err(Trouble::new("E_WEB_ASKED", "the wallet has been asked already")));
        }
        let now = self.secs();
        let old: Vec<Option<Ask>> = wants.iter().map(|w| self.asked_of(&w.name)).collect();
        if old.iter().flatten().any(|a| !a.stand.free() && now < a.at + QUIET_SECS) {
            return then(self, Err(Trouble::new("E_WEB_ASKED", "the wallet has not answered; the balances are read before it is asked again")));
        }
        self.asking.extend(wants.iter().map(|w| w.name.clone()));
        let (ground, sought, before) = (on.clone(), wants.clone(), old.clone());
        self.read(
            move || {
                let have: Vec<Option<U256>> = sought.iter().map(|w| holds(&ground, w)).collect();
                let clear = before.iter().zip(&have).all(|(a, h)| a.as_ref().is_none_or(|a| a.stand.free() || (*h == Some(a.base) && let_go(&ground, &a.sent))));
                (have, clear)
            },
            move |w, said| {
                let (have, clear) = said.unwrap_or((Vec::new(), false));
                let bases: Option<Vec<U256>> = have.into_iter().collect();
                let Some(bases) = bases.filter(|b| clear && b.len() == wants.len()) else {
                    wants.iter().for_each(|x| {
                        w.asking.remove(&x.name);
                    });
                    return then(w, Err(Trouble::new("E_WEB_ASKED", "what was asked before may still arrive")));
                };
                w.asks_now(on.table.on, wants.into_iter().zip(bases).collect(), then);
            },
        );
    }

    fn asks_now(&mut self, chain: u64, all: Vec<(Want, U256)>, then: impl FnOnce(&mut Web, Result<(), Trouble>) + 'static) {
        let at = self.secs();
        let names: Vec<String> = all.iter().map(|(w, _)| w.name.clone()).collect();
        let free = |w: &mut Web, names: &[String]| {
            for n in names {
                w.asking.remove(n);
            }
        };
        let moves: Option<Vec<Move>> = all.iter().map(|(w, _)| w.as_move()).collect();
        let changes: Result<Vec<Change>, Lack> = all.iter().map(|(w, base)| self.ask_change(&w.name, &Ask { at, base: *base, sent: Vec::new(), stand: Stand::Asking })).collect();
        let (Some(moves), Ok(changes)) = (moves, changes) else {
            free(self, &names);
            return then(self, Err(unstored()));
        };
        self.later(changes, move |w, took| {
            if !took {
                free(w, &names);
                return then(w, Err(unstored()));
            }
            then(w, Ok(()));
            if w.purse_whole(chain) || moves.len() == 1 {
                let ours: Vec<(String, U256)> = all.into_iter().map(|(x, b)| (x.name, b)).collect();
                w.asks_purse(chain, moves, move |w, said| w.answered(&ours, at, &said));
                return;
            }
            w.one_by_one(chain, all.into_iter().zip(moves).collect(), at);
        });
    }

    fn one_by_one(&mut self, chain: u64, mut all: Vec<((Want, U256), Move)>, at: u64) {
        if all.is_empty() {
            return;
        }
        let ((want, base), mv) = all.remove(0);
        self.asks_purse(chain, vec![mv], move |w, said| {
            w.answered(&[(want.name, base)], at, &said);
            if matches!(said, Said::Sent(_)) {
                return w.one_by_one(chain, all, at);
            }
            for ((x, _), _) in all {
                w.asking.remove(&x.name);
                w.stores(vec![Web::forgets_ask(&x.name)]);
            }
        });
    }

    fn answered(&mut self, names: &[(String, U256)], at: u64, said: &Said) {
        let (stand, sent) = match said {
            Said::Sent(x) => (Stand::Sent, x.clone()),
            Said::Refused => (Stand::Refused, Vec::new()),
            Said::WrongChain => (Stand::Chain, Vec::new()),
            Said::Account => (Stand::Account, Vec::new()),
            Said::Silent => (Stand::Silent, Vec::new()),
        };
        let mut changes = Vec::new();
        for (name, base) in names {
            self.asking.remove(name);
            changes.extend(self.ask_change(name, &Ask { at, base: *base, sent: sent.clone(), stand }).ok());
        }
        if !changes.is_empty() {
            self.stores(changes);
        }
        self.stir = true;
    }
}
