use crate::reads::Heard;
use crate::say::{arr_of, bool_of, list, maybe, num_of, obj, str_of, text};
use crate::web::{Args, Go, How, Standing, Web};
use eravon_buyer::page::orders::rebuilt;
use eravon_literals::json::{read_raw, write, Out, Raw};
use eravon_literals::literals as lit;
use std::collections::BTreeSet;

const WITHIN_MS: u64 = 15_000;
const PAGES_MOST: usize = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fetched {
    #[default]
    No,
    Asking,
    Got,
    Failed,
}

type Told = Box<dyn FnOnce(&mut Web, bool)>;

#[derive(Default)]
pub struct Restore {
    pub words: bool,
    pub fetched: Fetched,
    missing: BTreeSet<String>,
    read: BTreeSet<String>,
    queue: Vec<String>,
    whole: bool,
    short: bool,
    round: u64,
    job: Option<u64>,
    saving: bool,
    tells: Vec<(String, Told)>,
}

struct Round {
    id: u64,
    who: String,
    url: String,
    nonce: String,
    expires: u64,
    sig: String,
    found: Vec<(u64, String)>,
    pages: usize,
}

pub fn text_to_sign(site: &str, address: &str, nonce: &str, expires: u64) -> String {
    format!("{}\nsite:{site}\naddress:{}\nnonce:{nonce}\nexpires:{expires}", lit::TEXT_RECEIPTS, address.to_ascii_lowercase())
}

pub fn signed_text(key: &[u8; 32], text: &str) -> Option<String> {
    let mut b = format!("\x19Ethereum Signed Message:\n{}", text.len()).into_bytes();
    b.extend_from_slice(text.as_bytes());
    eravon_order_form::order::sign(key, &eravon_galeed::hash::keccak256(&b)).ok()
}

fn site_of(url: &str) -> String {
    let h = crate::checkout::host_of(url);
    h.split(':').next().unwrap_or_default().to_ascii_lowercase()
}

fn hex32(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn answer(h: Heard) -> Option<Raw> {
    match h {
        Heard::Said(200..=299, b) => read_raw(&b).ok(),
        _ => None,
    }
}

impl Web {
    fn receipts_url(&self) -> Option<String> {
        self.site.as_ref()?.orders.as_ref().map(|u| u.trim_end_matches('/').to_string())
    }

    pub(crate) fn fetching(&self) -> bool {
        !self.restore.queue.is_empty()
    }

    pub(crate) fn receipts_told(&self, who: &str) -> bool {
        self.receipts_url().is_none() || self.restore.read.contains(&who.to_ascii_lowercase())
    }

    pub(crate) fn fetch_receipts(&mut self) {
        let all = self.buyers();
        if all.is_empty() || self.receipts_url().is_none() {
            self.restore.fetched = Fetched::Failed;
            return;
        }
        let r = &mut self.restore;
        (r.whole, r.short, r.fetched) = (true, false, Fetched::Asking);
        r.missing.clear();
        self.fetch_more(all);
    }

    pub(crate) fn fetch_more(&mut self, keys: Vec<String>) {
        if self.receipts_url().is_none() {
            return;
        }
        for k in keys.into_iter().map(|k| k.to_ascii_lowercase()) {
            if !self.restore.queue.contains(&k) {
                self.restore.queue.push(k);
            }
        }
        self.fetch_goes_on();
    }

    pub(crate) fn fetch_agents(&mut self) {
        let all = self.agents.keys.iter().filter(|k| k.buys()).map(|k| k.address.clone()).collect();
        self.fetch_more(all);
    }

    pub(crate) fn fetch_then(&mut self, who: &str, told: impl FnOnce(&mut Web, bool) + 'static) {
        if self.receipts_url().is_none() {
            return told(self, true);
        }
        let who = who.to_ascii_lowercase();
        let late = self.restore.queue.first() == Some(&who);
        self.restore.tells.push((who.clone(), Box::new(told)));
        if late {
            self.restore.round += 1;
            if let Some(j) = self.restore.job.take() {
                self.drop_job(j);
            }
        }
        self.fetch_more(vec![who]);
    }

    pub(crate) fn fetch_goes_on(&mut self) {
        if self.restore.saving || self.runs(self.restore.job) {
            return;
        }
        let (Some(me), Some(url)) = (self.restore.queue.first().cloned(), self.receipts_url()) else { return };
        self.restore.round += 1;
        let id = self.restore.round;
        let ask = write(&obj(vec![("address", text(me.clone()))]));
        let job = self.post(&format!("{url}/challenge"), ask, WITHIN_MS, move |w, h| {
            if w.restore.round != id {
                return;
            }
            let said = answer(h).and_then(|v| Some((str_of(&v, "nonce").filter(|n| hex32(n))?, num_of(&v, "expires")?)));
            let round = said.and_then(|(nonce, expires)| {
                let key = w.key_of(&me)?;
                let sig = signed_text(&key.bytes(), &text_to_sign(&site_of(&url), &me, &nonce, expires))?;
                Some(Round { id, who: me, url, nonce, expires, sig, found: Vec::new(), pages: 0 })
            });
            match round {
                Some(r) => w.next_page(r, None),
                None => w.fetched_one(false),
            }
        });
        self.restore.job = Some(job);
    }

    fn next_page(&mut self, mut r: Round, after: Option<Out>) {
        let mut ask = vec![("address", text(r.who.clone())), ("expires", Out::N(r.expires)), ("nonce", text(r.nonce.clone())), ("sig", text(r.sig.clone()))];
        if let Some(a) = after {
            ask.insert(1, ("after", a));
        }
        let url = format!("{}/fetch", r.url);
        let job = self.post(&url, write(&obj(ask)), WITHIN_MS, move |w, h| {
            if w.restore.round != r.id {
                return;
            }
            let Some(v) = answer(h).filter(|v| matches!(v.get("receipts"), Some(Raw::Arr(_)))) else {
                return w.fetched_one(false);
            };
            r.found.extend(arr_of(&v, "receipts").iter().filter_map(|x| Some((num_of(x, "chain")?, str_of(x, "receipt")?))));
            r.pages += 1;
            let after = v.get("after").and_then(|a| match a {
                Raw::Str(s) => Some(Out::S(s.clone())),
                a => a.as_u64().map(Out::N),
            });
            match after.filter(|_| bool_of(&v, "more") == Some(true) && r.pages < PAGES_MOST) {
                Some(a) => w.next_page(r, Some(a)),
                None => w.takes_receipts(r),
            }
        });
        self.restore.job = Some(job);
    }

    fn takes_receipts(&mut self, r: Round) {
        let mut found = r.found;
        found.retain(|(_, x)| !self.restore.missing.contains(x) && eravon_link::transport::decode_receipt(x.as_bytes()).is_ok_and(|(b, x)| x.buyer_key.eq_ignore_ascii_case(&r.who) && !self.book.iter().any(|o| o.pack.receipt.bytes == b)));
        self.takes_next(r.id, found, false);
    }

    fn takes_next(&mut self, id: u64, mut found: Vec<(u64, String)>, unread: bool) {
        let Some((chain, receipt)) = found.pop() else { return self.fetched_one(!unread) };
        let Some(on) = self.on(chain) else {
            self.restore.missing.insert(receipt);
            return self.takes_next(id, found, unread);
        };
        let asked = receipt.clone();
        let job = self.read(move || rebuilt(&on, asked.as_bytes()), move |w, said| {
            if w.restore.round != id {
                return;
            }
            let pack = match said {
                Some(Ok(Some(pack))) => w.order_change(&pack),
                Some(Err(s)) if eravon_watch::act::unread(&s.name) => return w.takes_next(id, found, true),
                None => return w.takes_next(id, found, true),
                _ => {
                    w.restore.missing.insert(receipt);
                    return w.takes_next(id, found, unread);
                }
            };
            match pack {
                Ok(Some(c)) => {
                    w.restore.saving = true;
                    w.later(vec![c], move |w, took| {
                        w.restore.saving = false;
                        if w.restore.round == id {
                            return w.takes_next(id, found, unread || !took);
                        }
                        w.fetch_goes_on();
                    });
                }
                Ok(None) => w.takes_next(id, found, unread),
                Err(_) => {
                    w.restore.missing.insert(receipt);
                    w.takes_next(id, found, unread);
                }
            }
        });
        self.restore.job = Some(job);
    }

    fn fetched_one(&mut self, whole: bool) {
        let r = &mut self.restore;
        r.job = None;
        if r.queue.is_empty() {
            return;
        }
        let me = r.queue.remove(0);
        if whole {
            r.read.insert(me.clone());
        } else {
            r.read.remove(&me);
            r.short = true;
        }
        let (tells, rest) = std::mem::take(&mut r.tells).into_iter().partition(|(k, _)| *k == me);
        r.tells = rest;
        if r.queue.is_empty() {
            let short = std::mem::take(&mut r.short);
            if std::mem::take(&mut r.whole) {
                r.fetched = if short { Fetched::Failed } else { Fetched::Got };
            }
            self.sync(true);
        }
        let tells: Vec<(String, Told)> = tells;
        for (_, told) in tells {
            told(self, whole);
        }
        self.stir = true;
        self.fetch_goes_on();
    }

    fn scan_state(&self) -> &'static str {
        let on = &self.lists.on;
        let all = self.sells();
        let bad = all.iter().filter(|c| on.get(c).is_some_and(|s| s.said.is_some())).count();
        if self.scanning() {
            "scanning"
        } else if bad > 0 && bad == all.len() {
            "fail"
        } else if on.values().any(|s| s.said.as_ref().is_some_and(|x| x.name == "E_CHAIN_UNREAD")) {
            "single"
        } else if bad > 0 {
            "partial"
        } else if self.entries().is_empty() {
            "none"
        } else {
            "done"
        }
    }

    fn scanning(&self) -> bool {
        let on = &self.lists.on;
        self.sells().iter().any(|c| on.get(c).is_none_or(|s| self.runs(s.job) || (s.read.is_none() && s.said.is_none())))
    }

    pub(crate) fn restore_sub(&self) -> &'static str {
        match (self.scan_state(), self.restore.fetched) {
            ("scanning", _) => "scanning",
            (_, Fetched::Asking) => "receipts",
            (_, Fetched::Failed) if self.site.as_ref().is_some_and(|s| s.orders.is_some()) => "receipts-fail",
            (s, _) => s,
        }
    }

    pub(crate) fn settle_restore(&mut self, with: &Args) {
        self.restore.words = with.is("words");
        self.sync(false);
        if self.restore.words && self.restore.fetched == Fetched::No && self.site.as_ref().is_some_and(|s| s.orders.is_some()) {
            self.fetch_receipts();
        }
        if self.restore.words {
            self.seeks_agents();
        }
    }

    pub(crate) fn restoring(&mut self, here: &str, name: &str, with: &Args) -> Option<Go> {
        if self.standing() != Standing::Open {
            return None;
        }
        match (here, name) {
            ("restore-scan", "ScanOrders") => {
                self.sync(!self.scanning());
                self.seeks_agents();
                let sub = self.restore_sub();
                Some(Go::Done(self.go("restore-scan", sub, How::Replace, with.carried())))
            }
            ("restore-scan", "FetchReceipts") => {
                self.fetch_receipts();
                let sub = self.restore_sub();
                Some(Go::Done(self.go("restore-scan", sub, How::Replace, with.carried())))
            }
            ("order", "web-receipt-fetch") => {
                let e = self.entry_at(with)?;
                let (at, chain) = (e.instance(), e.chain());
                self.fetch_receipts();
                self.set("order", "read-only");
                Some(Go::Wait(Box::new(move |w| {
                    if w.fetching() || !w.quiet.is_empty() || w.syncs(chain) {
                        return None;
                    }
                    let e = w.entries().into_iter().find(|e| e.instance() == at)?;
                    let (n, had) = (e.n, e.order.is_some());
                    w.order_n = n;
                    let sub = w.order_sub("order");
                    let r = w.go("order", sub, How::Replace, Args { n: (n > 0).then_some(n as u64), ..Args::default() });
                    Some(Go::Done(if had { r } else { r.failed() }))
                })))
            }
            _ => None,
        }
    }

    pub(crate) fn restore_fields(&self) -> Vec<(&'static str, Out)> {
        let entries = self.entries();
        let count = |c: u64| entries.iter().filter(|e| e.chain() == c && e.row.is_some()).count() as u64;
        let site = self.site.as_ref().and_then(|s| s.orders.as_deref()).map(crate::checkout::host_of).unwrap_or_default();
        let receipts = match self.restore_sub() {
            "receipts" => Some("asking"),
            "receipts-fail" => Some("fail"),
            _ => None,
        };
        let chains = list(self.sells(), |c| {
            let s = self.lists.on.get(&c);
            let state = match s {
                Some(s) if self.runs(s.job) => "reading",
                Some(s) if s.said.as_ref().is_some_and(|x| x.name == "E_CHAIN_UNREAD") => "single",
                Some(s) if s.said.is_some() => "failed",
                Some(s) if s.read.is_some() => "agreed",
                _ => "reading",
            };
            let index = self.site.as_ref().and_then(|s| s.chain(c)).is_some_and(|x| x.logs.is_some());
            obj(vec![("found", Out::N(count(c))), ("from", text(if index { "index" } else { "nodes" })), ("name", text(self.name_on(c))), ("state", text(state))])
        });
        let found = entries.iter().filter(|e| e.row.is_some()).count() as u64;
        let only = entries.iter().filter(|e| e.read_only()).count() + self.restore.missing.len();
        vec![("scan", obj(vec![
            ("chains", chains),
            ("found", Out::N(found)),
            ("receipts", maybe(receipts, |s| obj(vec![("site", text(site)), ("state", text(s))]))),
            ("state", text(self.scan_state())),
            ("viewOnly", Out::N(only as u64)),
        ]))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_that_fetches_receipts_and_its_signature_are_the_agreed_bytes() {
        let t = text_to_sign("shop.example", "0x19E7E376E7C213B7E7E7E46CC70A5DD086DAFF2A", "0123456789abcdef0123456789abcdef", 1_800_000_000);
        assert_eq!(t, "eravon.receipts/1\nsite:shop.example\naddress:0x19e7e376e7c213b7e7e7e46cc70a5dd086daff2a\nnonce:0123456789abcdef0123456789abcdef\nexpires:1800000000");
        assert_eq!(signed_text(&[0x11; 32], &t).as_deref(), Some("0x28e74c225643b83ffc59317fcabb0ef0bca48223e64a53e12ebf001a1d21f47268096bfb377d5226dea821d6308ab70e12059fd3ecd1b8c6e34630af466081701b"), "victim: a buyer who has only the words and whom the shop answers with nothing");
        assert_eq!(site_of("https://Shop.example:8443/api/receipts"), "shop.example");
    }
}
