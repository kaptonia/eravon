use std::collections::{BTreeMap, VecDeque};

use zikaron_webread::{Action, Came, Machine, Outcome, Request};

use crate::book::{Book, Fetch, Fetched, Want};

pub const AT_ONCE: usize = 8;

pub const PASSES_MOST: usize = 1_024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endless;

#[derive(Clone, Default)]
pub struct Reader(zikaron_webread::Reader);

struct Out {
    want: Want,
    machine: Machine<Outcome>,
    wake_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Errand {
    pub ticket: u64,
    pub url: String,
    pub body: Option<Vec<u8>>,
    pub within_ms: u64,
}

const FETCHES_FROM: u64 = 1 << 48;

thread_local! {
    static PACED: std::cell::RefCell<BTreeMap<String, u64>> = const { std::cell::RefCell::new(BTreeMap::new()) };
}

fn paced(w: &Fetch, now_ms: u64) -> u64 {
    PACED.with(|p| {
        let mut p = p.borrow_mut();
        let at = p.get(&w.lane).map_or(now_ms, |next| (*next).max(now_ms));
        p.insert(w.lane.clone(), at.saturating_add(w.gap_ms));
        at
    })
}

pub struct Reading<T> {
    reader: Reader,
    action: Action,
    book: Book,
    work: Box<dyn FnMut() -> T>,
    queue: VecDeque<(u64, Want)>,
    out: BTreeMap<u64, Out>,
    by_ticket: BTreeMap<u64, u64>,
    began: bool,
    ids: u64,
    passes: usize,
    errands: VecDeque<(u64, Fetch)>,
    away: BTreeMap<u64, Fetch>,
}

pub struct Beat<T> {
    pub ask: Vec<Request>,
    pub fetch: Vec<Errand>,
    pub drop: Vec<u64>,
    pub wake_ms: Option<u64>,
    pub done: Option<Result<T, Endless>>,
}

fn brought(came: Came) -> Fetched {
    match came {
        Came::Answer { status, body } => Ok((status, body)),
        Came::Late => Err("no answer in time"),
        Came::Cut(_) => Err("the line was cut"),
    }
}

impl<T> Reading<T> {
    pub fn new(reader: &Reader, work: impl FnMut() -> T + 'static) -> Reading<T> {
        Reading { reader: reader.clone(), action: reader.0.action(None), book: Book::default(), work: Box::new(work), queue: VecDeque::new(), out: BTreeMap::new(), by_ticket: BTreeMap::new(), began: false, ids: 0, passes: 0, errands: VecDeque::new(), away: BTreeMap::new() }
    }

    pub fn resumed(reader: &Reader, book: Book, work: impl FnMut() -> T + 'static) -> Reading<T> {
        Reading { book, ..Reading::new(reader, work) }
    }

    pub fn into_book(self) -> Book {
        self.book
    }

    pub fn is_mine(&self, ticket: u64) -> bool {
        self.by_ticket.contains_key(&ticket) || self.away.contains_key(&ticket)
    }

    pub fn leave(self) -> Vec<u64> {
        self.by_ticket.into_keys().chain(self.away.into_keys()).collect()
    }

    pub fn beat(&mut self, now_ms: u64, answer: Option<(u64, Came)>) -> Beat<T> {
        let mut beat = Beat { ask: Vec::new(), fetch: Vec::new(), drop: Vec::new(), wake_ms: None, done: None };
        let mut landed = !std::mem::replace(&mut self.began, true);
        let answer = match answer {
            Some((t, came)) if self.away.contains_key(&t) => {
                if let Some(w) = self.away.remove(&t) {
                    self.book.brought(&w, brought(came));
                    landed = true;
                }
                None
            }
            other => other,
        };
        let mut answer = answer.and_then(|(t, came)| self.by_ticket.remove(&t).map(|id| (id, t, came)));
        if let Some((id, ticket, came)) = answer.take() {
            landed |= self.moved(id, now_ms, Some((ticket, came)), &mut beat);
        }
        loop {
            while self.out.keys().copied().collect::<Vec<u64>>().into_iter().fold(false, |any, id| self.moved(id, now_ms, None, &mut beat) || any) {
                landed = true;
            }
            let mut fresh = false;
            while self.out.len() < AT_ONCE {
                let Some(at) = self.queue.iter().position(|(at, _)| *at <= now_ms) else { break };
                let Some((_, want)) = self.queue.remove(at) else { break };
                self.ids += 1;
                let machine = if want.anew { self.reader.0.action(None).ask(&want.table, want.question.clone()) } else { self.action.ask(&want.table, want.question.clone()) };
                self.out.insert(self.ids, Out { want, machine, wake_ms: None });
                fresh = true;
            }
            while let Some(at) = self.errands.iter().position(|(at, _)| *at <= now_ms) {
                let Some((_, want)) = self.errands.remove(at) else { break };
                self.ids += 1;
                let ticket = FETCHES_FROM + self.ids;
                beat.fetch.push(Errand { ticket, url: want.url.clone(), body: want.body.clone(), within_ms: want.within_ms });
                self.away.insert(ticket, want);
            }
            if fresh {
                continue;
            }
            if !std::mem::take(&mut landed) {
                break;
            }
            self.passes += 1;
            crate::cow::at(now_ms);
            let said = self.book.pass(&mut self.work);
            match said {
                Ok(t) => beat.done = Some(Ok(t)),
                Err(_) if self.passes >= PASSES_MOST => beat.done = Some(Err(Endless)),
                Err(wants) => {
                    self.queue.extend(wants.chain.into_iter().map(|w| (now_ms.saturating_add(w.after_ms), w)));
                    self.errands.extend(wants.fetch.into_iter().map(|w| (paced(&w, now_ms), w)));
                }
            }
            if beat.done.is_some() {
                let unsent: Vec<u64> = std::mem::take(&mut beat.ask).iter().map(|r| r.ticket).chain(std::mem::take(&mut beat.fetch).iter().map(|r| r.ticket)).collect();
                beat.drop.extend(std::mem::take(&mut self.by_ticket).into_keys().chain(std::mem::take(&mut self.away).into_keys()));
                beat.drop.retain(|t| !unsent.contains(t));
                self.out.clear();
                self.queue.clear();
                self.errands.clear();
                return beat;
            }
        }
        beat.wake_ms = self.out.values().filter_map(|o| o.wake_ms).chain(self.queue.iter().map(|(at, _)| *at)).chain(self.errands.iter().map(|(at, _)| *at)).min();
        beat
    }

    fn moved(&mut self, id: u64, now_ms: u64, given: Option<(u64, Came)>, beat: &mut Beat<T>) -> bool {
        let Some(o) = self.out.get_mut(&id) else { return false };
        let turn = match given {
            Some((ticket, came)) => o.machine.answer(ticket, came, now_ms),
            None => o.machine.tick(now_ms),
        };
        self.by_ticket.extend(turn.ask.iter().map(|r| (r.ticket, id)));
        for t in &turn.drop {
            self.by_ticket.remove(t);
        }
        beat.ask.extend(turn.ask);
        beat.drop.extend(turn.drop);
        o.wake_ms = turn.wake_ms;
        let Some(said) = turn.done else { return false };
        if let Some(o) = self.out.remove(&id) {
            self.book.land(&o.want, said);
        }
        true
    }
}
