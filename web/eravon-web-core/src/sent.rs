use crate::safe::{buyer_of, opened, sealed, Lack};
use crate::say::{arr_of, num_of, obj, str_of, text};
use crate::shelf::Change;
use crate::web::Web;
use eravon_buyer::fault::Fault;
use eravon_buyer::page::check::On;
use eravon_buyer::page::out::{Leg, Went};
use eravon_buyer::page::send::{self, Ask, Ended, Key, Said, Sending, Try};
use eravon_literals::json::{read_raw, write, Out};
use std::collections::{BTreeSet, VecDeque};
use std::rc::Rc;

pub const SENT: &str = "sent/";

const SETTLED_SECS: u64 = 90;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rec {
    pub chain: u64,
    pub from: String,
    pub to: String,
    pub data: String,
    pub value: String,
    pub at: u64,
    pub act: String,
    pub case: String,
    pub tries: Vec<Try>,
}

impl Rec {
    fn bytes(&self) -> Vec<u8> {
        let s = |x: &str| text(x);
        let one = |t: &Try| obj(vec![("gasLimit", Out::N(t.gas_limit)), ("maxFee", s(&t.max_fee)), ("nonce", Out::N(t.nonce)), ("priorityFee", s(&t.priority_fee)), ("tx", s(&t.tx))]);
        write(&obj(vec![
            ("act", obj(vec![("case", s(&self.case)), ("kind", s(&self.act))])),
            ("at", Out::N(self.at)),
            ("chain", Out::N(self.chain)),
            ("data", s(&self.data)),
            ("from", s(&self.from)),
            ("to", s(&self.to)),
            ("tries", Out::A(self.tries.iter().map(one).collect())),
            ("v", Out::N(1)),
            ("value", s(&self.value)),
        ]))
    }

    fn read(b: &[u8]) -> Option<Rec> {
        let v = read_raw(b).ok()?;
        let tries = arr_of(&v, "tries").iter().map(|t| Some(Try { nonce: num_of(t, "nonce")?, tx: str_of(t, "tx")?, max_fee: str_of(t, "maxFee")?, priority_fee: str_of(t, "priorityFee")?, gas_limit: num_of(t, "gasLimit")? })).collect::<Option<Vec<Try>>>()?;
        let act = v.get("act")?;
        Some(Rec { chain: num_of(&v, "chain")?, from: str_of(&v, "from")?, to: str_of(&v, "to")?, data: str_of(&v, "data")?, value: str_of(&v, "value")?, at: num_of(&v, "at")?, act: str_of(act, "kind")?, case: str_of(act, "case")?, tries })
    }
}

type Then = Box<dyn FnOnce(&mut Web, Ended)>;

struct Going {
    name: String,
    rec: Rec,
    sending: Sending,
    then: Then,
}

struct Waiting {
    on: On,
    leg: Leg,
    act: String,
    case: String,
    then: Then,
}

#[derive(Default)]
pub(crate) struct Outgoing {
    busy: BTreeSet<u64>,
    waiting: VecDeque<Waiting>,
}

fn stopped(f: Fault) -> Ended {
    Ended { went: Went::Not(f), this: None, short: None }
}

impl Web {
    pub(crate) fn buyer_key(&self) -> Option<Key> {
        let (safe, open) = (self.safe.as_ref()?, self.open.as_ref()?);
        let buyer = safe.entropy(&open.master).and_then(|e| buyer_of(&e))?;
        Some(Key::new(*buyer.key))
    }

    pub(crate) fn sents(&self) -> Vec<(String, Rec)> {
        let Some(open) = self.open.as_ref() else { return Vec::new() };
        self.shelf.under(SENT).filter_map(|n| {
            let name = format!("{SENT}{n}");
            Some((n.to_string(), Rec::read(&opened(&open.master, self.shelf.get(&name)?, &name)?)?))
        }).collect()
    }

    fn sent_change(&self, name: &str, rec: &Rec) -> Result<Change, Lack> {
        let name = format!("{SENT}{name}");
        if rec.tries.is_empty() {
            return Ok((name, None));
        }
        let master = self.open.as_ref().map(|o| o.master.clone()).ok_or(Lack::Memory)?;
        Ok((name.clone(), Some(sealed(&self.host, &master, &rec.bytes(), &name)?)))
    }

    pub(crate) fn sends_leg(&mut self, on: On, leg: Leg, act: &str, case: &str, then: impl FnOnce(&mut Web, Ended) + 'static) {
        let w = Waiting { on, leg, act: act.to_string(), case: case.to_string(), then: Box::new(then) };
        if self.outgoing.busy.contains(&w.on.table.on) {
            self.outgoing.waiting.push_back(w);
            return;
        }
        self.sends_now(w);
    }

    fn sends_now(&mut self, w: Waiting) {
        let chain = w.on.table.on;
        let Some(key) = self.key_of(&w.leg.from) else { return (w.then)(self, stopped(Fault::Named { name: "E_VAULT_LOCKED", why: String::new() })) };
        let name = match send::name_of(chain, &w.leg.from, &w.leg.call, &w.leg.value) {
            Ok(n) => n,
            Err(f) => return (w.then)(self, stopped(f)),
        };
        let all = self.sents();
        let rec = all.iter().find(|(n, _)| *n == name).map(|(_, r)| r.clone()).unwrap_or_else(|| Rec { chain, from: w.leg.from.to_ascii_lowercase(), to: w.leg.call.to.to_ascii_lowercase(), data: w.leg.call.hex(), value: w.leg.value.clone(), at: self.secs(), act: w.act, case: w.case, tries: Vec::new() });
        let own: Vec<(u64, String)> = all.iter().filter(|(_, r)| r.chain == chain && r.from.eq_ignore_ascii_case(&w.leg.from)).flat_map(|(_, r)| r.tries.iter().map(|t| (t.nonce, t.tx.clone()))).collect();
        self.outgoing.busy.insert(chain);
        let mut sending = Sending::new(w.on, w.leg, key, rec.tries.clone(), None, Rc::new(move || own.clone()));
        let ask = sending.first();
        self.sending_goes(Going { name, rec, sending, then: w.then }, ask);
    }

    fn sending_goes(&mut self, mut g: Going, ask: Ask) {
        match ask {
            Ask::Read(work) => {
                self.read(work, move |w, said| {
                    let said = said.unwrap_or_else(|| Said::Went { went: Went::Not(Fault::Named { name: "E_CHAIN_UNREAD", why: String::new() }), this: None, over: false });
                    let ask = g.sending.said(said);
                    w.sending_goes(g, ask);
                });
            }
            Ask::Save(tries) => {
                g.rec.tries = tries;
                match self.sent_change(&g.name, &g.rec) {
                    Ok(c) => self.later(vec![c], move |w, took| {
                        let ask = g.sending.saved(took);
                        w.sending_goes(g, ask);
                    }),
                    Err(_) => {
                        let ask = g.sending.saved(false);
                        self.sending_goes(g, ask);
                    }
                }
            }
            Ask::Done(ended) => {
                let chain = g.rec.chain;
                self.outgoing.busy.remove(&chain);
                (g.then)(self, ended);
                if let Some(at) = self.outgoing.waiting.iter().position(|w| w.on.table.on == chain).filter(|_| !self.outgoing.busy.contains(&chain))
                    && let Some(next) = self.outgoing.waiting.remove(at)
                {
                    self.sends_now(next);
                }
            }
        }
    }

    pub(crate) fn clears_sent(&mut self, chain: u64) {
        let now = self.secs();
        if self.outgoing.busy.contains(&chain) {
            return;
        }
        let Some(on) = self.on(chain) else { return };
        for (name, rec) in self.sents().into_iter().filter(|(_, r)| r.chain == chain && r.at + SETTLED_SECS < now) {
            let (on, tries, from) = (on.clone(), rec.tries.clone(), rec.from.clone());
            self.read(move || send::over(&on, &from, &tries), move |w, over| {
                if over == Some(true) && !w.outgoing.busy.contains(&chain) {
                    w.later(vec![(format!("{SENT}{name}"), None)], |_, _| {});
                }
            });
        }
    }
}
